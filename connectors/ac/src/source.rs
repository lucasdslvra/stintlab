use crate::layout::{text, Graphics, Physics, Static};
use stintlab_core::{CarLook, Flag, Frame, GameStatus, SessionInfo, SessionKind, Tyre};

#[cfg_attr(not(windows), allow(dead_code))]
fn frame(p: &Physics, g: &Graphics, s: &Static) -> Frame {
    let positive = |v: i32| v.max(0) as u32;
    let tyre = |i: usize| Tyre {
        pressure: p.wheels_pressure[i],
        core: p.tyre_core_temperature[i],
        inner: p.tyre_temp_i[i],
        middle: p.tyre_temp_m[i],
        outer: p.tyre_temp_o[i],
        life: p.tyre_wear[i],
        load: p.wheel_load[i],
        slip: p.wheel_slip[i],
        travel: p.suspension_travel[i],
        travel_max: s.suspension_max_travel[i],
        brake_temp: p.brake_temp[i],
        spin: p.wheel_angular_speed[i],
    };
    Frame {
        status: match g.status {
            1 => GameStatus::Replay,
            2 => GameStatus::Live,
            3 => GameStatus::Pause,
            _ => GameStatus::Off,
        },
        kind: match g.session {
            0 => SessionKind::Practice,
            1 => SessionKind::Qualify,
            2 => SessionKind::Race,
            3 => SessionKind::Hotlap,
            4 => SessionKind::TimeAttack,
            5 => SessionKind::Drift,
            6 => SessionKind::Drag,
            _ => SessionKind::Unknown,
        },
        completed_laps: positive(g.completed_laps),
        current_ms: g.i_current_time,
        last_ms: g.i_last_time,
        sector: positive(g.current_sector_index),
        last_sector_ms: g.last_sector_time,
        pos: g.normalized_car_position,
        world: g.car_coordinates,
        in_pit: g.is_in_pit != 0 || g.is_in_pit_lane != 0,
        tyres_out: positive(p.number_of_tyres_out),
        gas: p.gas,
        brake: p.brake,
        clutch: p.clutch,
        steer: p.steer_angle,
        // Le jeu compte 0 = marche arrière, 1 = point mort, 2 = première.
        gear: p.gear - 1,
        rpm: positive(p.rpms),
        speed: p.speed_kmh,
        fuel: p.fuel,
        acc_g: p.acc_g,
        yaw_rate: p.local_angular_vel[1],
        ride_height: p.ride_height,
        tyres: [tyre(0), tyre(1), tyre(2), tyre(3)],
        air_temp: p.air_temp,
        road_temp: p.road_temp,
        grip: g.surface_grip,
        wind_speed: g.wind_speed,
        wind_direction: g.wind_direction,
        race_laps: positive(g.number_of_laps),
        time_left: g.session_time_left,
        timed_race: s.is_timed_race != 0,
        extra_lap: s.has_extra_lap != 0,
        pit_window: (positive(s.pit_window_start), positive(s.pit_window_end)),
        pit_done: g.mandatory_pit_done != 0,
        position: positive(g.position),
        cars: positive(s.num_cars),
        flag: match g.flag {
            1 => Flag::Blue,
            2 => Flag::Yellow,
            3 => Flag::Black,
            4 => Flag::White,
            5 => Flag::Chequered,
            6 => Flag::Penalty,
            _ => Flag::None,
        },
        penalty_s: g.penalty_time.max(0.0),
        damage: p.car_damage,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn session_info(s: &Static) -> SessionInfo {
    SessionInfo {
        game: "ac".into(),
        car: text(&s.car_model),
        track: text(&s.track),
        layout: text(&s.track_configuration),
        max_rpm: s.max_rpm.max(0) as u32,
        sector_count: s.sector_count.max(0) as u32,
        tank: s.max_fuel.max(0.0),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn look(g: &Graphics, s: &Static) -> CarLook {
    CarLook {
        skin: text(&s.car_skin),
        compound: text(&g.tyre_compound),
    }
}

pub use imp::AcSource;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::spotter::{traffic, Page as SpotterPage};
    use crate::supplies::{supplies, Page as SuppliesPage};
    use std::marker::PhantomData;
    use std::ptr::read_volatile;
    use std::time::{Duration, Instant};
    use stintlab_core::{Source, Supplies, Traffic};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS,
    };

    /// Sans nouvelle image pendant ce délai, on vérifie que le jeu est toujours là.
    const STALE: Duration = Duration::from_secs(2);
    const RETRY: Duration = Duration::from_secs(1);

    struct Page<T> {
        handle: HANDLE,
        view: MEMORY_MAPPED_VIEW_ADDRESS,
        _type: PhantomData<T>,
    }

    // SAFETY: la page est en lecture seule et n'appartient qu'à un seul thread.
    unsafe impl<T> Send for Page<T> {}

    impl<T: Copy> Page<T> {
        fn open(name: &str) -> Option<Self> {
            let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            // SAFETY: `name` est terminé par un zéro et vit pendant l'appel.
            let handle = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr()) };
            if handle.is_null() {
                return None;
            }
            // SAFETY: `handle` vient d'être ouvert avec succès. Demander la
            // taille exacte garantit que toute la structure est lisible.
            let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, size_of::<T>()) };
            if view.Value.is_null() {
                // SAFETY: `handle` est valide et n'est plus utilisé ensuite.
                unsafe { CloseHandle(handle) };
                return None;
            }
            Some(Page {
                handle,
                view,
                _type: PhantomData,
            })
        }

        fn read(&self) -> T {
            // SAFETY: la vue couvre `size_of::<T>()` octets, commence sur une
            // page mémoire, et tout contenu est valide pour ces structures.
            unsafe { read_volatile(self.view.Value.cast::<T>()) }
        }
    }

    impl<T> Drop for Page<T> {
        fn drop(&mut self) {
            // SAFETY: vue et handle ont été créés par `open`.
            unsafe {
                UnmapViewOfFile(self.view);
                CloseHandle(self.handle);
            }
        }
    }

    struct Pages {
        physics: Page<Physics>,
        graphics: Page<Graphics>,
        info: Page<Static>,
    }

    impl Pages {
        fn open() -> Option<Self> {
            Some(Pages {
                physics: Page::open("Local\\acpmf_physics")?,
                graphics: Page::open("Local\\acpmf_graphics")?,
                info: Page::open("Local\\acpmf_static")?,
            })
        }

        /// Relit la physique tant que le jeu l'écrit pendant la copie.
        fn physics(&self) -> Physics {
            let mut a = self.physics.read();
            for _ in 0..3 {
                let b = self.physics.read();
                if a.packet_id == b.packet_id {
                    break;
                }
                a = b;
            }
            a
        }
    }

    /// Une page numérotée à chaque écriture.
    trait Numbered: Copy {
        const NAME: &str;
        fn number(&self) -> u32;
    }

    impl Numbered for SpotterPage {
        const NAME: &str = "Local\\StintLabSpotter.v1";
        fn number(&self) -> u32 {
            self.number
        }
    }

    impl Numbered for SuppliesPage {
        const NAME: &str = "Local\\StintLabSupplies.v1";
        fn number(&self) -> u32 {
            self.number as u32
        }
    }

    /// Une page de notre module, présente seulement s'il est installé.
    struct Module<T> {
        page: Option<Page<T>>,
        next_try: Instant,
        last: u32,
        last_change: Instant,
    }

    impl<T: Numbered> Module<T> {
        fn new(now: Instant) -> Self {
            Module {
                page: None,
                next_try: now,
                last: 0,
                last_change: now,
            }
        }

        fn poll<R>(&mut self, read: impl Fn(&T) -> Option<R>) -> Option<R> {
            let now = Instant::now();
            if now >= self.next_try && now - self.last_change > RETRY {
                // Pas encore là, en pause, ou jeu fermé : on redemande la page.
                self.next_try = now + RETRY;
                self.page = None;
                self.page = Page::open(T::NAME);
            }
            let page = self.page.as_ref()?;
            let copy = page.read();
            // Une copie prise pendant une écriture ne vaut rien.
            if copy.number() == self.last || page.read().number() != copy.number() {
                return None;
            }
            let found = read(&copy)?;
            self.last = copy.number();
            self.last_change = now;
            Some(found)
        }
    }

    pub struct AcSource {
        pages: Option<Pages>,
        spotter: Module<SpotterPage>,
        supplies: Module<SuppliesPage>,
        next_try: Instant,
        last_ids: (i32, i32),
        last_change: Instant,
    }

    impl Default for AcSource {
        fn default() -> Self {
            let now = Instant::now();
            AcSource {
                pages: None,
                spotter: Module::new(now),
                supplies: Module::new(now),
                next_try: now,
                last_ids: (0, 0),
                last_change: now,
            }
        }
    }

    impl Source for AcSource {
        fn poll(&mut self) -> Option<Frame> {
            let now = Instant::now();
            if self.pages.is_none() && now >= self.next_try {
                self.next_try = now + RETRY;
                self.pages = Pages::open();
            }
            let pages = self.pages.as_ref()?;
            let (p, g) = (pages.physics(), pages.graphics.read());
            let ids = (p.packet_id, g.packet_id);
            if ids == self.last_ids {
                if now - self.last_change > STALE && now >= self.next_try {
                    // Pause, ou jeu fermé ? Tant qu'on tient les pages elles
                    // survivent au jeu : on les lâche, puis on les redemande.
                    self.next_try = now + RETRY;
                    self.pages = None;
                    self.pages = Pages::open();
                }
                return None;
            }
            self.last_ids = ids;
            self.last_change = now;
            Some(frame(&p, &g, &pages.info.read()))
        }

        fn session(&mut self) -> Option<SessionInfo> {
            let info = session_info(&self.pages.as_ref()?.info.read());
            (!info.car.is_empty() && !info.track.is_empty()).then_some(info)
        }

        fn look(&mut self) -> CarLook {
            self.pages.as_ref().map_or_else(CarLook::default, |p| {
                super::look(&p.graphics.read(), &p.info.read())
            })
        }

        fn traffic(&mut self) -> Option<Traffic> {
            self.spotter.poll(traffic)
        }

        fn supplies(&mut self) -> Vec<Supplies> {
            self.supplies.poll(supplies).unwrap_or_default()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, PAGE_READWRITE,
        };

        /// Joue le rôle du jeu : crée une page et permet d'y écrire.
        fn publish<T>(name: &str) -> (HANDLE, *mut T) {
            let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            // SAFETY: page anonyme de la bonne taille, gardée jusqu'à la fin du test.
            unsafe {
                let h = CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    null(),
                    PAGE_READWRITE,
                    0,
                    size_of::<T>() as u32,
                    name.as_ptr(),
                );
                assert_ne!(h, null_mut());
                let view = MapViewOfFile(h, FILE_MAP_WRITE, 0, 0, size_of::<T>());
                (h, view.Value.cast())
            }
        }

        #[test]
        fn lit_la_page_du_spotter() {
            let mut source = AcSource::default();
            let (h, page) = publish::<SpotterPage>("Local\\StintLabSpotter.v1");
            // SAFETY: la page vient d'être créée.
            unsafe {
                *page = crate::spotter::sample();
            }
            source.spotter.last_change = Instant::now() - RETRY * 2;
            let found = source.traffic().expect("des voitures");
            assert_eq!(found.others.len(), 1);
            assert!(source.traffic().is_none(), "rien de nouveau");
            // SAFETY: la page n'est plus utilisée ensuite.
            unsafe {
                (*page).number = 5;
                assert!(source.traffic().is_none(), "écriture en cours");
                (*page).number = 6;
                assert!(source.traffic().is_some());
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: page.cast() });
                CloseHandle(h);
            }
        }

        #[test]
        fn lit_l_essence_et_les_pneus() {
            let mut source = AcSource::default();
            let (h, page) = publish::<SuppliesPage>(SuppliesPage::NAME);
            // SAFETY: la page vient d'être créée.
            unsafe {
                *page = crate::supplies::sample();
            }
            source.supplies.last_change = Instant::now() - RETRY * 2;
            assert_eq!(source.supplies().len(), 2);
            assert!(source.supplies().is_empty(), "rien de nouveau");
            // SAFETY: la page n'est plus utilisée ensuite.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: page.cast() });
                CloseHandle(h);
            }
        }

        #[test]
        fn lit_la_memoire_partagee() {
            let mut source = AcSource::default();
            assert!(source.poll().is_none());

            let (hp, p) = publish::<Physics>("Local\\acpmf_physics");
            let (hg, g) = publish::<Graphics>("Local\\acpmf_graphics");
            let (hs, s) = publish::<Static>("Local\\acpmf_static");
            // SAFETY: les trois pages viennent d'être créées.
            unsafe {
                (*p).packet_id = 7;
                (*p).speed_kmh = 212.5;
                (*p).gear = 5;
                (*p).wheels_pressure = [27.1, 27.2, 26.3, 26.4];
                (*g).packet_id = 3;
                (*g).status = 2;
                (*g).i_current_time = 1_234;
                (*s).max_rpm = 8_800;
                for (i, c) in "bmw_m3_gt2".encode_utf16().enumerate() {
                    (*s).car_model[i] = c;
                }
                for (i, c) in "mugello".encode_utf16().enumerate() {
                    (*s).track[i] = c;
                }
                for (i, c) in "0_rouge".encode_utf16().enumerate() {
                    (*s).car_skin[i] = c;
                }
                for (i, c) in "Slick Soft (S)".encode_utf16().enumerate() {
                    (*g).tyre_compound[i] = c;
                }
            }
            source.next_try = Instant::now();
            let f = source.poll().expect("une image");
            assert_eq!((f.speed, f.gear, f.current_ms), (212.5, 4, 1_234));
            assert_eq!(f.status, GameStatus::Live);
            assert_eq!(f.tyres[3].pressure, 26.4);
            let info = source.session().expect("une séance");
            assert_eq!(
                (info.car.as_str(), info.track.as_str()),
                ("bmw_m3_gt2", "mugello")
            );
            let look = source.look();
            assert_eq!(
                (look.skin.as_str(), look.compound.as_str()),
                ("0_rouge", "Slick Soft (S)")
            );

            assert!(source.poll().is_none(), "rien de nouveau");
            let stale = |source: &mut AcSource| {
                source.last_change = Instant::now() - STALE * 2;
                source.next_try = Instant::now();
                source.poll();
            };
            stale(&mut source);
            assert!(source.session().is_some(), "jeu en pause, toujours là");

            // SAFETY: le jeu se ferme, ses vues et handles ne servent plus.
            unsafe {
                for (h, view) in [(hp, p.cast()), (hg, g.cast()), (hs, s.cast())] {
                    UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: view });
                    CloseHandle(h);
                }
            }
            stale(&mut source);
            assert!(source.session().is_none(), "jeu fermé");
        }
    }
}

/// Assetto Corsa n'existe que sous Windows : ailleurs, le jeu est toujours absent.
#[cfg(not(windows))]
mod imp {
    use super::*;

    #[derive(Default)]
    pub struct AcSource {
        _private: (),
    }

    impl stintlab_core::Source for AcSource {
        fn poll(&mut self) -> Option<Frame> {
            None
        }
        fn session(&mut self) -> Option<SessionInfo> {
            None
        }
    }
}

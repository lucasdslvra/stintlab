//! Démonstration : un circuit et une voiture inventés, pour découvrir l'app
//! sans lancer le jeu. Rien de ce qu'elle produit n'est enregistré.

use std::f32::consts::TAU;
use std::sync::LazyLock;
use std::time::Instant;
use stintlab_core::{
    CarLook, Frame, GameStatus, Physics, Point, Rival, Section, SessionInfo, SessionKind, Setup,
    Source, Supplies, TrackMap, Traffic, Tyre,
};

/// Le temps passe plus vite que dans la réalité, pour voir un stint entier.
const SPEED_UP: f32 = 3.0;
const POINTS: usize = 600;
const G: f32 = 9.81;
/// Accélération latérale maximale, en G.
const GRIP: f32 = 1.5;
const MAX_RPM: f32 = 8_800.0;
/// Rythme de chaque tour ; le premier sort des stands, le quatrième déborde.
const PACE: [f32; 7] = [1.12, 1.006, 1.002, 1.018, 1.0, 1.0035, 1.0015];
const WIDE_LAP: usize = 3;

struct Track {
    points: Vec<Point>,
    /// Vitesse en m/s, durée de chaque portion en s, courbure signée en 1/m.
    speed: Vec<f32>,
    step: Vec<f32>,
    curve: Vec<f32>,
}

/// Points de passage du circuit, en mètres. Le départ est dans la ligne droite.
const SHAPE: [(f32, f32); 16] = [
    (0.0, 300.0),
    (200.0, 300.0),
    (400.0, 298.0),
    (520.0, 260.0),
    (530.0, 160.0),
    (430.0, 120.0),
    (320.0, 130.0),
    (250.0, 50.0),
    (160.0, -40.0),
    (20.0, -50.0),
    (-70.0, 30.0),
    (-180.0, 20.0),
    (-320.0, -40.0),
    (-450.0, 0.0),
    (-440.0, 140.0),
    (-250.0, 290.0),
];

/// Courbe lisse qui passe par `SHAPE`, en points espacés régulièrement.
fn outline() -> Vec<Point> {
    const FINE: usize = 200;
    let n = SHAPE.len();
    let fine: Vec<Point> = (0..n * FINE)
        .map(|i| {
            let (k, t) = (i / FINE, (i % FINE) as f32 / FINE as f32);
            let p = |d: usize| SHAPE[(k + n + d - 1) % n];
            let spline = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            Point {
                x: spline(p(0).0, p(1).0, p(2).0, p(3).0),
                z: spline(p(0).1, p(1).1, p(2).1, p(3).1),
            }
        })
        .collect();
    let step = |i: usize| {
        let (a, b) = (fine[i], fine[(i + 1) % fine.len()]);
        (b.x - a.x).hypot(b.z - a.z)
    };
    let length: f32 = (0..fine.len()).map(step).sum();
    let mut out = Vec::with_capacity(POINTS);
    let mut run = 0.0;
    for (i, p) in fine.iter().enumerate() {
        if out.len() < POINTS && run >= out.len() as f32 * length / POINTS as f32 {
            out.push(*p);
        }
        run += step(i);
    }
    out
}

static TRACK: LazyLock<Track> = LazyLock::new(|| {
    let points = outline();
    let next = |i: usize| (i + 1) % POINTS;
    let prev = |i: usize| (i + POINTS - 1) % POINTS;
    let dist = |i: usize| {
        let (a, b) = (points[i], points[next(i)]);
        (b.x - a.x).hypot(b.z - a.z)
    };
    let curve: Vec<f32> = (0..POINTS)
        .map(|i| {
            let (a, b, c) = (points[prev(i)], points[i], points[next(i)]);
            let turn = ((b.x - a.x) * (c.z - b.z) - (b.z - a.z) * (c.x - b.x))
                .atan2((b.x - a.x) * (c.x - b.x) + (b.z - a.z) * (c.z - b.z));
            turn / dist(i)
        })
        .collect();
    // Vitesse limite en virage, puis ce que permettent moteur et freins.
    let mut speed: Vec<f32> = curve
        .iter()
        .map(|c| (GRIP * G / c.abs().max(1e-4)).sqrt().min(72.0))
        .collect();
    for _ in 0..2 {
        for i in 0..POINTS {
            let push = 2.0 * dist(i) * (6.5 - speed[i] * 0.07);
            speed[next(i)] = speed[next(i)].min((speed[i].powi(2) + push).sqrt());
        }
        for i in (0..POINTS).rev() {
            let brake = 2.0 * dist(i) * 12.0;
            speed[i] = speed[i].min((speed[next(i)].powi(2) + brake).sqrt());
        }
    }
    let step = (0..POINTS)
        .map(|i| dist(i) / ((speed[i] + speed[next(i)]) / 2.0))
        .collect();
    Track {
        points,
        speed,
        step,
        curve,
    }
});

enum Clock {
    Real(Instant),
    /// Avance d'un pas fixe à chaque lecture, pour les tests.
    #[cfg_attr(not(test), allow(dead_code))]
    Step(u32),
}

pub struct DemoSource {
    clock: Clock,
    car: Car,
    last: f32,
    lap: usize,
    lap_time: f32,
    total: f32,
    last_ms: i32,
    last_sector_ms: i32,
    sector: u32,
    sector_start: f32,
    /// Position et vitesse de la dernière image.
    seen: (f32, f32),
}

impl Default for DemoSource {
    fn default() -> Self {
        DemoSource::with(Clock::Real(Instant::now()))
    }
}

impl DemoSource {
    fn with(clock: Clock) -> Self {
        DemoSource {
            clock,
            car: Car::new([1.0; 3], 0.0, 0.0),
            last: 0.0,
            lap: 0,
            lap_time: 0.0,
            total: 0.0,
            last_ms: 0,
            last_sector_ms: 0,
            sector: 0,
            sector_start: 0.0,
            seen: (0.0, 0.0),
        }
    }

    #[cfg(test)]
    pub fn stepped(ms: u32) -> Self {
        DemoSource::with(Clock::Step(ms))
    }

    pub fn track_map() -> TrackMap {
        let corner = |name: &str, start, end| Section {
            name: name.into(),
            start,
            end,
        };
        TrackMap {
            outline: TRACK.points.clone(),
            sections: vec![
                corner("Virage 1", 0.19, 0.31),
                corner("Virage 2", 0.34, 0.375),
                corner("Virage 3", 0.43, 0.54),
                corner("Virage 4", 0.546, 0.59),
                corner("Virage 5", 0.66, 0.80),
                corner("Virage 6", 0.885, 0.925),
            ],
        }
    }

    /// Avance ou retard qui se rattrape dans le tour : aucun tour n'est le
    /// meilleur partout.
    fn wobble(&self) -> f32 {
        let phase = TAU * self.lap_time / (self.car.lap * self.pace());
        0.09 * ((phase * 2.0 + self.lap as f32 * 2.1).sin() - (self.lap as f32 * 2.1).sin())
    }

    fn pace(&self) -> f32 {
        // Le tour de sortie des stands ne se présente qu'une fois.
        PACE.get(self.lap)
            .copied()
            .unwrap_or_else(|| PACE[1 + self.lap % (PACE.len() - 1)])
    }
}

/// Avance de chaque adversaire, en secondes.
const FIELD: [f32; 7] = [9.4, 5.2, 0.6, -1.4, -12.0, -27.5, -34.0];
/// Numéro du retardataire, après eux.
const LAPPED: u32 = 8;

/// Défauts de la voiture : (début, fin, braquage par rapport au
/// nécessaire). Au-dessus de 1 l'avant glisse, en dessous l'arrière glisse.
const DEFECTS: [(f32, f32, f32); 3] = [(0.24, 0.30, 1.30), (0.71, 0.76, 1.24), (0.90, 0.95, 0.70)];
/// Une compression de la piste.
const DIP: std::ops::Range<f32> = 0.565..0.575;
/// Ce qu'un défaut entier coûte en vitesse.
const DEFECT_COST: f32 = 0.05;

/// La voiture telle que son setup la rend.
struct Car {
    /// Ce qu'il reste de chaque défaut, 1 étant le setup de départ.
    defects: [f32; 3],
    /// Pression ajoutée aux pneus avant, en psi.
    front_pressure: f32,
    /// Hauteur gagnée à l'avant, en mètres.
    front_height: f32,
    /// Temps de passage de chaque point, en s, et durée du tour.
    time: Vec<f32>,
    lap: f32,
}

impl Car {
    fn new(defects: [f32; 3], front_pressure: f32, front_height: f32) -> Self {
        let mut car = Car {
            defects,
            front_pressure,
            front_height,
            time: Vec::with_capacity(POINTS),
            lap: 0.0,
        };
        for (i, step) in TRACK.step.iter().enumerate() {
            car.time.push(car.lap);
            car.lap += step * car.slowness(i as f32 / POINTS as f32);
        }
        car
    }

    /// Le défaut présent à cet endroit : braquage en trop, et ce qu'il en reste.
    fn defect(&self, pos: f32) -> Option<(f32, f32)> {
        let i = DEFECTS
            .iter()
            .position(|(a, b, _)| (*a..*b).contains(&pos))?;
        Some((DEFECTS[i].2 - 1.0, self.defects[i]))
    }

    fn slowness(&self, pos: f32) -> f32 {
        1.0 + DEFECT_COST * self.defect(pos).map_or(0.0, |(_, left)| left)
    }

    /// Roue avant gauche qui bloque au virage 1, arrière qui patine au 6.
    fn wheel_spin(&self, wheel: usize, pos: f32, long: f32) -> f32 {
        match wheel {
            0 if long < -6.0 && (0.10..0.24).contains(&pos) => 0.5,
            2 if long > 0.5 && (0.92..0.96).contains(&pos) => 1.35,
            _ => 1.0,
        }
    }

    /// La glisse n'apparaît qu'en appui, `load` allant de 0 à 1.
    fn slide(&self, pos: f32, load: f32) -> f32 {
        let limit = ((load - 0.5) / 0.15).clamp(0.0, 1.0);
        1.0 + limit * self.defect(pos).map_or(0.0, |(size, left)| size * left)
    }
}

/// Fichiers de la voiture inventée, au format du jeu.
pub fn car_file(name: &str) -> Option<String> {
    let wheels =
        |id: &str, body: &str| ["LF", "RF", "LR", "RR"].map(|w| format!("[{id}_{w}]\n{body}\n"));
    match name {
        "setup.ini" => {
            let mut all: Vec<String> = Vec::new();
            for (id, clicks, min, max, step) in [
                ("PRESSURE", 0, 15.0, 35.0, 1.0),
                ("CAMBER", 0, -5.0, 0.0, 1.0),
                ("TOE_OUT", 2, -50.0, 50.0, 5.0),
                ("SPRING_RATE", 0, 100.0, 240.0, 10.0),
                ("ROD_LENGTH", 2, 0.0, 40.0, 2.0),
                ("DAMP_BUMP", 1, 0.0, 3_000.0, 200.0),
                ("DAMP_FAST_BUMP", 1, 0.0, 1_500.0, 100.0),
                ("DAMP_REBOUND", 1, 0.0, 6_000.0, 400.0),
                ("DAMP_FAST_REBOUND", 1, 0.0, 3_000.0, 200.0),
            ] {
                let body = format!("SHOW_CLICKS={clicks}\nMIN={min}\nMAX={max}\nSTEP={step}");
                all.extend(wheels(id, &body));
            }
            for (id, clicks, max, step, extra) in [
                ("ARB_FRONT", 2, 40_000, 4_000, ""),
                ("ARB_REAR", 2, 40_000, 4_000, ""),
                ("DIFF_POWER", 0, 100, 5, ""),
                ("DIFF_COAST", 0, 100, 5, ""),
                ("DIFF_PRELOAD", 2, 120, 10, ""),
                ("WING_1", 0, 5, 1, "NAME=Front splitter"),
                ("WING_2", 0, 12, 1, "NAME=Rear wing"),
                ("FUEL", 0, 110, 1, ""),
                ("BRAKE_POWER_MULT", 0, 100, 1, ""),
            ] {
                all.push(format!(
                    "[{id}]\nSHOW_CLICKS={clicks}\nMIN=0\nMAX={max}\nSTEP={step}\n{extra}\n"
                ));
            }
            all.push("[FRONT_BIAS]\nMIN=50\nMAX=70\nSTEP=1\n".into());
            Some(all.concat())
        }
        "tyres.ini" => Some(format!(
            "[FRONT]\nNAME={COMPOUND}\nPRESSURE_IDEAL=26\n[REAR]\nPRESSURE_IDEAL=27\n\
             [THERMAL_FRONT]\nPERFORMANCE_CURVE=gum.lut\n[THERMAL_REAR]\nPERFORMANCE_CURVE=gum.lut\n"
        )),
        "gum.lut" => Some("20|0.8\n80|1\n105|1\n140|0.9\n".into()),
        _ => None,
    }
}

const COMPOUND: &str = "Slick Medium (M)";
const FRONT_HEIGHT: i32 = 8;
const FRONT_PRESSURE: i32 = 23;
const FRONT_BAR: i32 = 5;
const REAR_BAR: i32 = 5;
const REAR_WING: i32 = 6;

/// Le setup de départ de la démonstration.
pub fn base_setup() -> String {
    let mut out = format!("[CAR]\nMODEL={CAR}\n[TYRES]\nVALUE=0\n");
    let wheels = [
        ("PRESSURE", FRONT_PRESSURE, 23),
        ("CAMBER", -35, -28),
        ("TOE_OUT", 8, 14),
        ("SPRING_RATE", 180, 160),
        ("ROD_LENGTH", 8, 12),
        ("DAMP_BUMP", 6, 5),
        ("DAMP_FAST_BUMP", 5, 5),
        ("DAMP_REBOUND", 7, 6),
        ("DAMP_FAST_REBOUND", 5, 5),
    ];
    for (id, front, rear) in wheels {
        for (wheel, value) in [("LF", front), ("RF", front), ("LR", rear), ("RR", rear)] {
            out += &format!("[{id}_{wheel}]\nVALUE={value}\n");
        }
    }
    for (id, value) in [
        ("ARB_FRONT", FRONT_BAR),
        ("ARB_REAR", REAR_BAR),
        ("DIFF_POWER", 45),
        ("DIFF_COAST", 30),
        ("DIFF_PRELOAD", 4),
        ("WING_1", 3),
        ("WING_2", REAR_WING),
        ("FRONT_BIAS", 58),
        ("BRAKE_POWER_MULT", 95),
        ("FUEL", 40),
    ] {
        out += &format!("[{id}]\nVALUE={value}\n");
    }
    out
}

pub const CAR: &str = "Voiture de démonstration";
pub const TRACK_NAME: &str = "Circuit de démonstration";

impl Source for DemoSource {
    fn poll(&mut self) -> Option<Frame> {
        let step = match &self.clock {
            Clock::Real(start) => {
                let now = start.elapsed().as_secs_f32() * SPEED_UP;
                let step = now - self.last;
                self.last = now;
                step
            }
            Clock::Step(ms) => *ms as f32 / 1_000.0,
        };
        let t = &*TRACK;
        self.total += step;
        self.lap_time += step;
        let length = self.car.lap * self.pace();
        if self.lap_time >= length {
            self.last_ms = (length * 1_000.0) as i32;
            self.last_sector_ms = ((length - self.sector_start) * 1_000.0) as i32;
            self.lap_time -= length;
            self.lap += 1;
            self.sector = 0;
            self.sector_start = 0.0;
        }

        // Position sur le tour, interpolée entre deux points.
        let pace = self.pace();
        let ideal = (self.lap_time / pace + self.wobble()).clamp(0.0, self.car.lap);
        let time = &self.car.time;
        let i = time.partition_point(|v| *v <= ideal).saturating_sub(1);
        let j = (i + 1) % POINTS;
        let end = time.get(i + 1).copied().unwrap_or(self.car.lap);
        let k = ((ideal - time[i]) / (end - time[i])).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let pos = (i as f32 + k) / POINTS as f32;
        let speed = mix(t.speed[i], t.speed[j]) / (pace * self.car.slowness(pos));
        let long = (t.speed[j].powi(2) - t.speed[i].powi(2))
            / (2.0 * (t.points[j].x - t.points[i].x).hypot(t.points[j].z - t.points[i].z));
        let curve = mix(t.curve[i], t.curve[j]);

        self.seen = (pos, speed * 3.6);

        let sector = ((pos * 3.0) as u32).min(2);
        if sector > self.sector {
            self.last_sector_ms = ((self.lap_time - self.sector_start) * 1_000.0) as i32;
            self.sector_start = self.lap_time;
            self.sector = sector;
        }

        let tops = [22.0, 31.0, 41.0, 52.0, 63.0, 76.0];
        let gear = tops.iter().position(|v| speed < *v).unwrap_or(5);
        let warm = 1.0 - (-self.total / 90.0).exp();
        let load = curve.abs().min(0.03) * 300.0;
        // Enfoncement de chaque roue : freinage, roulis et petites bosses.
        let lateral = speed * speed * curve / G;
        let sink = |n: usize| {
            let nose = if n < 2 { -long / G } else { long / G };
            let roll = if n.is_multiple_of(2) {
                lateral
            } else {
                -lateral
            };
            let bumps = (pos * 700.0 + n as f32).sin() + 0.6 * (pos * 1_900.0).sin();
            0.010 * nose + 0.007 * roll + 0.0012 * bumps
        };
        let tyre = |n: usize| {
            let front = n < 2;
            // Le circuit tourne toujours plus du même côté.
            let outside = [1.0, 0.0, 1.0, 0.0][n];
            let core = 62.0 + warm * (22.0 + 6.0 * outside + if front { 4.0 } else { 0.0 });
            Tyre {
                pressure: 23.5
                    + warm * (3.4 + outside * 0.7 + if front { 0.4 } else { 0.0 })
                    + if front { self.car.front_pressure } else { 0.0 },
                core,
                inner: core + 5.0 + load * 0.4,
                middle: core + 1.0,
                outer: core - 6.0 + load * 0.2,
                life: worn_state(self.total, outside),
                spin: speed / 0.33 * self.car.wheel_spin(n, pos, long),
                load: 3_200.0 + sink(n) * 120_000.0,
                slip: load * 0.1,
                travel: 0.05 + sink(n),
                travel_max: 0.09,
                brake_temp: 350.0 + if long < -1.0 { 120.0 } else { 0.0 },
            }
        };
        Some(Frame {
            status: GameStatus::Live,
            kind: SessionKind::Practice,
            completed_laps: self.lap as u32,
            current_ms: (self.lap_time * 1_000.0) as i32,
            last_ms: self.last_ms,
            sector: self.sector,
            last_sector_ms: self.last_sector_ms,
            pos,
            world: [
                mix(t.points[i].x, t.points[j].x),
                0.0,
                mix(t.points[i].z, t.points[j].z),
            ],
            in_pit: self.lap == 0 && pos < 0.04,
            tyres_out: if self.lap == WIDE_LAP && (0.68..0.70).contains(&pos) {
                3
            } else {
                0
            },
            gas: if long < -0.5 {
                0.0
            } else {
                (0.25 + long / 5.0).clamp(0.2, 1.0)
            },
            brake: (-(long + 0.5) / 11.0).clamp(0.0, 1.0),
            clutch: 1.0,
            steer: (curve
                * 14.0
                * self
                    .car
                    .slide(pos, speed * speed * curve.abs() / (GRIP * G)))
            .clamp(-1.0, 1.0),
            gear: gear as i32 + 1,
            rpm: (MAX_RPM * (0.35 + 0.63 * (speed / tops[gear]).min(1.0))) as u32,
            speed: speed * 3.6,
            fuel: 40.0 - self.total * 0.02,
            acc_g: [lateral, 1.0, long / G],
            yaw_rate: speed * curve,
            ride_height: [
                // Une compression au virage 4 plaque l'avant au sol.
                (0.06 - (sink(0) + sink(1)) / 2.0 + self.car.front_height
                    - if DIP.contains(&pos) { 0.068 } else { 0.0 })
                .max(0.0),
                0.07 - (sink(2) + sink(3)) / 2.0,
            ],
            tyres: [tyre(0), tyre(1), tyre(2), tyre(3)],
            air_temp: 24.0,
            road_temp: 31.0,
            grip: 0.98,
            wind_speed: 6.0,
            wind_direction: 45.0,
            ..Default::default()
        })
    }

    fn session(&mut self) -> Option<SessionInfo> {
        Some(SessionInfo {
            game: "demo".into(),
            car: CAR.into(),
            track: TRACK_NAME.into(),
            layout: String::new(),
            max_rpm: MAX_RPM as u32,
            sector_count: 3,
            tank: 110.0,
        })
    }

    fn look(&mut self) -> CarLook {
        CarLook {
            skin: String::new(),
            compound: COMPOUND.into(),
        }
    }

    /// Des adversaires inventés à écart constant, ceux de devant un peu plus
    /// lents. Et un retardataire qui se laisse dépasser puis revient, une fois
    /// par tour, d'un côté puis de l'autre.
    fn traffic(&mut self) -> Option<Traffic> {
        let points = &TRACK.points;
        let step = (points[1].x - points[0].x).hypot(points[1].z - points[0].z);
        let car = |id: u32, lead: f32| {
            let pace = self.pace();
            let length = self.car.lap * pace;
            let mut at = self.lap_time + lead;
            let mut laps = self.lap as i32;
            if at < 0.0 {
                (at, laps) = (at + length, laps - 1);
            } else if at >= length {
                (at, laps) = (at - length, laps + 1);
            }
            let i = self.car.time.partition_point(|t| *t <= at / pace);
            let place = &points[i.saturating_sub(1).min(POINTS - 1)];
            Rival {
                id,
                world: [place.x, 0.0, place.z],
                speed: TRACK.speed[i.min(POINTS - 1)] * 3.6,
                pos: i.saturating_sub(1) as f32 / POINTS as f32,
                laps: laps.max(0) as u32,
                last_ms: self.last_ms + if lead > 0.0 { 250 } else { 0 },
                in_pit: false,
            }
        };
        let near = |pos: f32, right: f32| {
            let pos = pos.rem_euclid(1.0);
            let at = pos * POINTS as f32;
            let i = at as usize % POINTS;
            let (a, b) = (points[i], points[(i + 1) % POINTS]);
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let (k, aside) = (at.fract(), right / dx.hypot(dz));
            Rival {
                id: LAPPED,
                world: [a.x + dx * k - dz * aside, 0.0, a.z + dz * k + dx * aside],
                speed: self.seen.1,
                pos,
                laps: (self.lap as u32).saturating_sub(2),
                last_ms: self.last_ms,
                in_pit: false,
            }
        };
        let length = step * POINTS as f32;
        let me = self.seen.0;
        let ahead = 40.0 * (TAU * me).cos();
        let side = if self.lap.is_multiple_of(2) {
            3.0
        } else {
            -3.0
        };
        // Personne pendant le tour de sortie des stands.
        let there = (self.lap > 0).then(|| near(me + ahead / length, side));
        let field = FIELD.iter().zip(1..).map(|(lead, id)| car(id, *lead));
        Some(Traffic {
            me: Rival {
                id: 0,
                laps: self.lap as u32,
                ..near(me, 0.0)
            },
            others: field.chain(there).collect(),
            length,
        })
    }

    /// Des réservoirs plus ou moins pleins. La démonstration n'use pas ses pneus.
    fn supplies(&mut self) -> Vec<Supplies> {
        let gone = self.lap as f32 + self.lap_time / (self.car.lap * self.pace());
        (0..=FIELD.len() as u32)
            .map(|id| Supplies {
                id,
                physics: Some(Physics {
                    fuel: (28.0 + 2.5 * (id * 3 % 7) as f32 - 2.7 * gone).rem_euclid(45.0),
                    wear: 0.0,
                    km: gone * 5.0,
                }),
                tyres: ["M", "S", "H"][id as usize % 3].into(),
            })
            .collect()
    }

    /// Repart des stands avec la voiture réglée autrement.
    fn setup_changed(&mut self, setup: &Setup) {
        let value = |id: &str, base: i32| {
            let found = setup.settings.iter().find(|s| s.id == id);
            (found.map_or(base, |s| s.value) - base) as f32
        };
        let left = |cure: f32| (1.0 - cure).clamp(0.0, 1.6);
        let bars = 0.5 * value("ARB_REAR", REAR_BAR) - 0.7 * value("ARB_FRONT", FRONT_BAR);
        let pressure = value("PRESSURE_LF", FRONT_PRESSURE);
        let height = value("ROD_LENGTH_LF", FRONT_HEIGHT);
        let front = left(bars - 0.1 * pressure);
        let rear = left(0.6 * value("WING_2", REAR_WING) - 0.3 * bars);
        let clock = match self.clock {
            Clock::Real(_) => Clock::Real(Instant::now()),
            Clock::Step(ms) => Clock::Step(ms),
        };
        *self = DemoSource {
            car: Car::new([front, front, rear], pressure, height * 0.004),
            ..DemoSource::with(clock)
        };
    }
}

/// État d'un pneu comme le donne AC1 : 99 neuf, il monte pendant la chauffe
/// puis baisse. Le côté extérieur s'use plus.
fn worn_state(seconds: f32, outside: f32) -> f32 {
    let warm = 1.0 - (-seconds / 40.0).exp();
    99.0 + warm - seconds * (0.0008 + 0.0006 * outside)
}

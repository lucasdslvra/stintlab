//! L'essence et les pneus de chaque voiture, montrés par la partie CSP du module.

use stintlab_core::{Physics, Supplies};

const MAGIC: i32 = 0x504D_4C53;
const VERSION: i32 = 1;
const MAX_CARS: usize = 64;
const CONNECTED: i32 = 1;
const PHYSICS: i32 = 2;

/// Ce que le module écrit. Tous les champs acceptent n'importe quels bits.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Page {
    magic: i32,
    version: i32,
    /// Change à chaque écriture, impair tant qu'elle n'est pas finie.
    pub number: i32,
    count: i32,
    flags: [i32; MAX_CARS],
    fuel: [f32; MAX_CARS],
    wear: [f32; MAX_CARS],
    km: [f32; MAX_CARS],
    name: [[u8; 16]; MAX_CARS],
}

/// `None` si la page n'est pas prête ou vient d'une autre version.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn supplies(page: &Page) -> Option<Vec<Supplies>> {
    if page.magic != MAGIC || page.version != VERSION || page.number % 2 != 0 {
        return None;
    }
    let count = (page.count.max(0) as usize).min(MAX_CARS);
    let cars = (0..count).filter(|i| page.flags[*i] & CONNECTED != 0);
    Some(cars.map(|i| car(page, i)).collect())
}

fn car(page: &Page, i: usize) -> Supplies {
    let (fuel, wear, km) = (page.fuel[i], page.wear[i], page.km[i]);
    let sound = [fuel, wear, km].iter().all(|v| v.is_finite() && *v >= 0.0);
    let known = page.flags[i] & PHYSICS != 0 && sound;
    let name = page.name[i].split(|b| *b == 0).next().unwrap_or_default();
    Supplies {
        id: i as u32,
        physics: known.then_some(Physics {
            fuel,
            wear: wear.min(1.0),
            km,
        }),
        tyres: String::from_utf8_lossy(name).trim().into(),
    }
}

/// Le joueur, un pilote en ligne et une place vide.
#[cfg(test)]
pub fn sample() -> Page {
    let mut page = Page {
        magic: MAGIC,
        version: VERSION,
        number: 4,
        count: 3,
        flags: [0; MAX_CARS],
        fuel: [0.0; MAX_CARS],
        wear: [0.0; MAX_CARS],
        km: [0.0; MAX_CARS],
        name: [[0; 16]; MAX_CARS],
    };
    page.flags[..2].copy_from_slice(&[CONNECTED | PHYSICS, CONNECTED]);
    (page.fuel[0], page.wear[0], page.km[0]) = (41.5, 0.12, 20.0);
    page.name[0] = *b"Slick Medium GT3";
    page.name[1][0] = b'S';
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn la_page_est_celle_du_module() {
        let script = include_str!("../module/StintLabSpotter.lua");
        let line = format!("local MAGIC, VERSION, MAX_CARS = 0x{MAGIC:X}, {VERSION}, {MAX_CARS}\n");
        assert!(script.contains(&line));
        assert!(script.contains("local CONNECTED, PHYSICS = 1, 2\n"));
        let fields = "  int magic;\n  int version;\n  int number;\n  int count;\n  \
            int flags[64];\n  float fuel[64];\n  float wear[64];\n  float km[64];\n  \
            int name[256];\n";
        assert!(script.contains(fields));
        assert_eq!(offset_of!(Page, flags), 16);
        assert_eq!(size_of::<Page>(), 2_064);
    }

    #[test]
    fn sans_physique_il_ne_reste_que_le_type_de_pneus() {
        let page = sample();
        let [me, other] = &supplies(&page).unwrap()[..] else {
            panic!("deux voitures")
        };
        let mine = me.physics.unwrap();
        assert_eq!((mine.fuel, mine.wear, mine.km), (41.5, 0.12, 20.0));
        assert_eq!(me.tyres, "Slick Medium GT3");
        assert_eq!((other.physics, other.tyres.as_str()), (None, "S"));
        assert!(supplies(&Page { number: 5, ..page }).is_none());
        assert!(supplies(&Page { version: 2, ..page }).is_none());
        let mut broken = page;
        broken.fuel[0] = f32::NAN;
        assert_eq!(supplies(&broken).unwrap()[0].physics, None);
    }
}

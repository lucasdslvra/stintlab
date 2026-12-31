//! Les boutons du volant, lus même quand le jeu est au premier plan. Seuls les
//! volants, manettes et boîtiers sont écoutés, jamais la souris. Du clavier,
//! Windows ne signale que les touches F13 à F24 données à une question : aucun
//! clavier courant ne les a, mais Macro Deck et d'autres boîtiers les envoient.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

#[cfg(windows)]
mod windows;

/// Les directions de la croix sont numérotées à la suite des vrais boutons.
const HAT: u16 = 1_000;
/// Les touches F13 à F24 du clavier.
const KEYS: RangeInclusive<u16> = 13..=24;
const KEYBOARD: &str = "keyboard";

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Button {
    /// Constructeur et modèle : le même après l'avoir débranché. `keyboard`
    /// pour une touche F13 à F24.
    pub device: String,
    /// À partir de 1. Pour la croix : 1000 en haut, puis droite, bas et gauche.
    /// Pour une touche, 13 à 24.
    pub number: u16,
}

/// L'écoute de tous les volants branchés.
#[derive(Debug, Default)]
pub struct Wheel {
    pressed: Option<Receiver<Button>>,
    keys: Keys,
}

/// Les touches à écouter, un bit chacune à partir de F13. Les autres programmes
/// ne les reçoivent plus.
type Keys = Arc<AtomicU16>;

fn bit(key: u16) -> u16 {
    1 << (key - KEYS.start())
}

impl Wheel {
    /// N'entend rien, pour les tests.
    pub fn silent() -> Self {
        Self::default()
    }

    pub fn listen() -> Self {
        let (send, receive) = channel();
        let keys = Keys::default();
        #[cfg(windows)]
        {
            let keys = keys.clone();
            std::thread::spawn(move || windows::listen(send, keys));
        }
        #[cfg(not(windows))]
        drop(send);
        Wheel {
            pressed: Some(receive),
            keys,
        }
    }

    /// Les boutons enfoncés depuis le dernier appel.
    pub fn pressed(&self) -> Vec<Button> {
        self.pressed.iter().flat_map(Receiver::try_iter).collect()
    }

    /// Écoute seulement les touches de ces boutons.
    pub fn keep_keys<'a>(&self, buttons: impl Iterator<Item = &'a Button>) {
        let ours = |b: &&Button| b.device == KEYBOARD && KEYS.contains(&b.number);
        let wanted = buttons.filter(ours).fold(0, |all, b| all | bit(b.number));
        self.keys.store(wanted, Ordering::Relaxed);
    }

    /// Écoute toutes les touches, le temps que le pilote en choisisse une.
    pub fn all_keys(&self) {
        let all = KEYS.fold(0, |all, key| all | bit(key));
        self.keys.store(all, Ordering::Relaxed);
    }
}

/// Les boutons tenus, pour ne voir que ceux qui viennent d'être enfoncés.
#[derive(Debug, Default)]
#[cfg_attr(not(any(windows, test)), expect(dead_code))]
struct Held(HashMap<u8, Vec<u16>>);

#[cfg_attr(not(any(windows, test)), expect(dead_code))]
impl Held {
    /// `report` : un volant peut répartir ses boutons sur plusieurs messages.
    fn fresh(&mut self, report: u8, now: Vec<u16>) -> Vec<u16> {
        // Un sélecteur garde un bouton enfoncé : au premier message, rien n'est
        // nouveau.
        let before = self.0.insert(report, now.clone());
        let new = |b: &u16| before.as_ref().is_some_and(|old| !old.contains(b));
        now.into_iter().filter(new).collect()
    }
}

/// Direction de la croix, d'après ses bornes. Les diagonales ne comptent pas :
/// on y passe en visant autre chose.
#[cfg_attr(not(any(windows, test)), expect(dead_code))]
fn hat(value: i32, min: i32, max: i32) -> Option<u16> {
    let at = value
        .checked_sub(min)
        .filter(|_| (min..=max).contains(&value))?;
    let quarter = match max - min {
        3 => at,
        7 if at % 2 == 0 => at / 2,
        _ => return None,
    };
    Some(HAT + quarter as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ne_voit_que_les_nouveaux_appuis() {
        let mut held = Held::default();
        assert!(held.fresh(1, vec![40]).is_empty(), "un sélecteur tenu");
        assert_eq!(held.fresh(1, vec![40, 3]), [3]);
        assert!(held.fresh(1, vec![40, 3]).is_empty());
        assert!(held.fresh(2, vec![]).is_empty());
        assert!(held.fresh(1, vec![40]).is_empty());
        assert_eq!(held.fresh(1, vec![3, 40]), [3]);
    }

    #[test]
    fn n_ecoute_que_les_touches_choisies() {
        let wheel = Wheel::silent();
        let button = |device: &str, number| Button {
            device: device.into(),
            number,
        };
        let buttons = [
            button(KEYBOARD, 13),
            button(KEYBOARD, 24),
            button(KEYBOARD, 65),
            button("046d:c24f", 14),
        ];
        wheel.keep_keys(buttons.iter());
        assert_eq!(wheel.keys.load(Ordering::Relaxed), 0b1000_0000_0001);
        wheel.all_keys();
        assert_eq!(wheel.keys.load(Ordering::Relaxed), 0xfff);
        wheel.keep_keys([].iter());
        assert_eq!(wheel.keys.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn lit_la_croix() {
        let read = |value| hat(value, 0, 7);
        assert_eq!([0, 2, 4, 6].map(read), [1000, 1001, 1002, 1003].map(Some));
        assert_eq!([1, 8, 15, -1].map(read), [None; 4]);
        assert_eq!(hat(1, 1, 4), Some(1000));
        assert_eq!(hat(0, 1, 8), None);
    }
}

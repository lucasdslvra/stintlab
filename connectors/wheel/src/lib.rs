//! Les boutons du volant, lus même quand le jeu est au premier plan. Seuls les
//! volants, manettes et boîtiers sont écoutés, jamais le clavier ni la souris.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};

#[cfg(windows)]
mod windows;

/// Les directions de la croix sont numérotées à la suite des vrais boutons.
const HAT: u16 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Button {
    /// Constructeur et modèle : le même après l'avoir débranché.
    pub device: String,
    /// À partir de 1. Pour la croix : 1000 en haut, puis droite, bas et gauche.
    pub number: u16,
}

/// L'écoute de tous les volants branchés.
#[derive(Debug, Default)]
pub struct Wheel(Option<Receiver<Button>>);

impl Wheel {
    /// N'entend rien, pour les tests.
    pub fn silent() -> Self {
        Self::default()
    }

    pub fn listen() -> Self {
        let (send, receive) = channel();
        #[cfg(windows)]
        std::thread::spawn(move || windows::listen(send));
        #[cfg(not(windows))]
        drop(send);
        Wheel(Some(receive))
    }

    /// Les boutons enfoncés depuis le dernier appel.
    pub fn pressed(&self) -> Vec<Button> {
        self.0.iter().flat_map(Receiver::try_iter).collect()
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
    fn lit_la_croix() {
        let read = |value| hat(value, 0, 7);
        assert_eq!([0, 2, 4, 6].map(read), [1000, 1001, 1002, 1003].map(Some));
        assert_eq!([1, 8, 15, -1].map(read), [None; 4]);
        assert_eq!(hat(1, 1, 4), Some(1000));
        assert_eq!(hat(0, 1, 8), None);
    }
}

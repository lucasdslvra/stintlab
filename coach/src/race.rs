//! La course : la place, ce qu'il reste à faire, l'arrivée. Et ce que dit la
//! direction de course.

use crate::words::ordinal;
use crate::Phrase;
use stintlab_core::{Flag, Frame};

/// Une place compte quand elle tient depuis ce temps, en ms.
const HELD: u64 = 5_000;
/// Tours restants annoncés.
const MARKS: [u32; 4] = [10, 5, 3, 2];
/// Une course plus courte n'a pas besoin de mi-course.
const LONG: u32 = 8;
/// Le drapeau doit durer au moins ce temps, en ms.
const FLAGGED: u64 = 300;
/// Hausse de dégâts qui n'est pas du bruit, et pause entre deux annonces.
const DAMAGE: f32 = 0.5;
const DAMAGE_REST: u64 = 10_000;

#[derive(Debug, Default)]
pub struct Race {
    /// Dernière place annoncée.
    known: Option<u32>,
    /// Place vue, et depuis combien de temps.
    seen: (u32, u64),
    /// Il sort des stands : sa place n'est ni gagnée ni perdue.
    pitted: bool,
    pub finished: bool,
}

impl Race {
    pub fn frame(&mut self, f: &Frame, dt: u64) -> Option<Phrase> {
        let place = place(f)?;
        self.seen = match self.seen {
            (p, ms) if p == place && !f.in_pit => (p, ms + dt),
            _ => (place, 0),
        };
        self.pitted |= f.in_pit;
        let known = self.known.filter(|_| !self.finished)?;
        if self.seen.1 < HELD {
            return None;
        }
        let pitted = std::mem::take(&mut self.pitted);
        if place == known {
            return None;
        }
        self.known = Some(place);
        Some(match place {
            1 => ("R5", vec![]),
            _ if pitted || place < known => ("R3", vec![ordinal(place)]),
            _ => ("R4", vec![ordinal(place)]),
        })
    }

    pub fn lap_done(&mut self, f: &Frame, best: Option<String>) -> Vec<Phrase> {
        if self.finished {
            return Vec::new();
        }
        let place = place(f);
        let named = |id| place.map(|p| (id, vec![ordinal(p)]));
        let mut out: Vec<Option<Phrase>> = Vec::new();
        if f.race_laps > 0 && !f.timed_race {
            let left = f.race_laps.saturating_sub(f.completed_laps);
            let half = f.race_laps >= LONG && f.completed_laps == f.race_laps.div_ceil(2);
            match left {
                0 => {
                    self.finished = true;
                    out.push(named("R22"));
                    out.push(best.map(|b| ("R23", vec![b])));
                    return out.into_iter().flatten().collect();
                }
                1 if f.race_laps > 1 => out.push(Some(("R9", vec![]))),
                _ if half && place.is_some() => out.push(named("R6")),
                n if MARKS.contains(&n) && f.race_laps > n + 1 => {
                    out.push(Some(("R7", vec![n.to_string()])));
                }
                _ => {}
            }
        }
        if self.known.is_none() {
            self.known = place;
            out.push(named("R2"));
        }
        out.into_iter().flatten().collect()
    }
}

/// `None` si le jeu ne donne pas une place crédible, ou s'il est seul.
pub fn place(f: &Frame) -> Option<u32> {
    (f.cars > 1 && (1..=f.cars).contains(&f.position)).then_some(f.position)
}

/// Drapeaux, pénalités et dégâts, tels que le jeu les annonce.
#[derive(Debug, Default)]
pub struct Marshal {
    shown: Flag,
    next: (Flag, u64),
    penalty: f32,
    damage: Option<[f32; 5]>,
    hit_ms: u64,
}

impl Marshal {
    pub fn frame(&mut self, f: &Frame, dt: u64) -> Option<Phrase> {
        self.next = match self.next {
            (flag, ms) if flag == f.flag => (flag, ms + dt),
            _ => (f.flag, 0),
        };
        if self.next.1 >= FLAGGED && f.flag != self.shown {
            let before = std::mem::replace(&mut self.shown, f.flag);
            let id = match f.flag {
                Flag::Yellow => "A1",
                Flag::Blue => "A3",
                Flag::Black => "A4",
                Flag::Chequered => "A5",
                Flag::Penalty => "A6",
                Flag::None if before == Flag::Yellow => "A2",
                _ => "",
            };
            if !id.is_empty() {
                return Some((id, vec![]));
            }
        }
        let more = f.penalty_s - std::mem::replace(&mut self.penalty, f.penalty_s);
        if more >= 1.0 {
            return Some(("A7", vec![format!("{:.0}", f.penalty_s)]));
        }
        self.hit_ms = self.hit_ms.saturating_sub(dt);
        let old = *self.damage.get_or_insert(f.damage);
        if (0..5).any(|i| f.damage[i] < old[i]) {
            // Réparé.
            self.damage = Some(f.damage);
        }
        let zone =
            (0..4).max_by(|a, b| (f.damage[*a] - old[*a]).total_cmp(&(f.damage[*b] - old[*b])))?;
        if f.damage[zone] - old[zone] < DAMAGE || self.hit_ms > 0 {
            return None;
        }
        self.damage = Some(f.damage);
        self.hit_ms = DAMAGE_REST;
        let side = ["à l'avant", "à l'arrière", "à gauche", "à droite"][zone];
        Some(("A8", vec![side.into()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(position: u32) -> Frame {
        Frame {
            position,
            cars: 20,
            race_laps: 10,
            ..Default::default()
        }
    }

    #[test]
    fn annonce_une_place_seulement_si_elle_tient() {
        let mut r = Race::default();
        let mut hold = |position, ms: u64| {
            (0..ms / 100)
                .filter_map(|_| r.frame(&field(position), 100))
                .map(|(id, v)| format!("{id} {}", v.concat()))
                .collect::<Vec<_>>()
        };
        assert!(hold(5, 9_000).is_empty(), "avant la fin du premier tour");
        assert_eq!(
            r.lap_done(&field(5), None),
            [("R2", vec!["cinquième".into()])]
        );
        let mut hold = |position, ms: u64| {
            (0..ms / 100)
                .filter_map(|_| r.frame(&field(position), 100))
                .map(|(id, v)| format!("{id} {}", v.concat()))
                .collect::<Vec<_>>()
        };
        assert!(hold(4, 3_000).is_empty());
        assert!(hold(5, 9_000).is_empty());
        assert_eq!(hold(4, 9_000), ["R3 quatrième"]);
        assert_eq!(hold(6, 9_000), ["R4 sixième"]);
        assert_eq!(hold(1, 9_000), ["R5 "]);
        assert!(hold(0, 9_000).is_empty());
    }

    #[test]
    fn compte_les_tours_jusqu_a_l_arrivee() {
        let mut r = Race::default();
        let said: Vec<_> = (1..=11)
            .flat_map(|n| {
                let f = Frame {
                    completed_laps: n,
                    ..field(4)
                };
                r.lap_done(&f, Some("une 48, 6".into()))
            })
            .map(|p| p.0)
            .collect();
        assert_eq!(said, ["R2", "R6", "R7", "R7", "R9", "R22", "R23"]);
    }

    #[test]
    fn relaie_la_direction_de_course() {
        let mut m = Marshal::default();
        let mut see = |f: Frame| (0..10).filter_map(|_| m.frame(&f, 100)).collect::<Vec<_>>();
        let flag = |flag| Frame {
            flag,
            ..Default::default()
        };
        assert!(see(flag(Flag::None)).is_empty());
        assert_eq!(see(flag(Flag::Yellow)), [("A1", vec![])]);
        assert_eq!(see(flag(Flag::None)), [("A2", vec![])]);
        let hit = Frame {
            damage: [4.0, 0.0, 1.0, 0.0, 0.0],
            ..Default::default()
        };
        assert_eq!(see(hit), [("A8", vec!["à l'avant".into()])]);
    }
}

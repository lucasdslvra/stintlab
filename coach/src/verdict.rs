//! Le verdict d'un essai de setup, avec les mêmes règles que l'écran Comparer :
//! `app/src/compare.ts`, `trials.ts` et `weather.ts`.

use crate::driving::{Place, MIN_LAPS};
use crate::words::gap;
use crate::Phrase;
use stintlab_core::Weather;
use stintlab_engine::{Analysis, Behaviour, Comparison, Origin};

/// En dessous, un écart de chrono ne veut rien dire, en ms par tour.
const MIN_GAIN: f32 = 50.0;
/// Gain que l'ancien setup doit confirmer à chaque fois, en ms par tour.
const PROOF: i32 = 100;
/// Une voiture plus légère va plus vite, quel que soit le setup, en litres.
const SAME_FUEL: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Temps gagné ou perdu par tour, en ms.
    Better(i32),
    Worse(i32),
    /// L'écart se noie dans les variations d'un tour à l'autre.
    Unclear,
    /// La piste ou l'essence ont trop changé entre les deux.
    Unlike,
    /// L'ancien setup, repris après le nouveau, dit la même chose.
    Confirmed,
    Rejected,
    Doubtful,
}

/// Ce que donne l'essai en cours.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    pub verdict: Verdict,
    /// Un virage où l'ancien setup posait problème.
    pub(crate) corner: Option<Phrase>,
}

/// Des conditions assez proches pour comparer deux stints.
pub fn alike(a: &Weather, b: &Weather) -> bool {
    let near = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
    // Une adhérence à 0 n'a pas été enregistrée.
    let known = a.grip > 0.0 && b.grip > 0.0;
    near(a.road_temp, b.road_temp, 5.0)
        && near(a.air_temp, b.air_temp, 5.0)
        && (!known || (near(a.grip, b.grip, 0.005 + 1e-4) && near(a.wind, b.wind, 10.0)))
}

impl Trial {
    /// Compare un stint à celui roulé avant avec un autre setup.
    pub fn new(c: &Comparison) -> Self {
        let verdict = judge(&c.before, &c.after);
        let fair = verdict != Verdict::Unlike;
        Trial {
            verdict,
            corner: fair.then(|| corner(&c.before, &c.after)).flatten(),
        }
    }

    /// L'ancien setup, le nouveau, puis l'ancien encore : temps moyens en ms.
    pub fn back(old: i32, new: i32, again: i32) -> Self {
        let gains = [old - new, again - new];
        Trial {
            verdict: match gains {
                g if g.iter().all(|g| *g >= PROOF) => Verdict::Confirmed,
                g if g.iter().all(|g| *g <= -PROOF) => Verdict::Rejected,
                _ => Verdict::Doubtful,
            },
            corner: None,
        }
    }

    /// Pendant que le pilote roule encore.
    pub(crate) fn news(&self) -> Vec<Phrase> {
        let first = match self.verdict {
            Verdict::Better(ms) => ("S5", vec![gap(ms)]),
            Verdict::Worse(ms) => ("S10", vec![gap(ms)]),
            Verdict::Unclear => ("S6", vec![]),
            // Le reste attend le stand.
            _ => return Vec::new(),
        };
        std::iter::once(first).chain(self.corner.clone()).collect()
    }

    /// Une fois à l'arrêt.
    pub(crate) fn result(&self) -> Vec<Phrase> {
        match self.verdict {
            Verdict::Better(ms) => vec![("T35", vec![gap(ms)]), ("T38", vec![])],
            Verdict::Worse(ms) => vec![("T36", vec![gap(ms)])],
            Verdict::Unclear => vec![("T37", vec![])],
            Verdict::Unlike => vec![("T44", vec![])],
            Verdict::Confirmed => vec![("T39", vec![])],
            Verdict::Rejected => vec![("T43", vec![])],
            Verdict::Doubtful => vec![("T40", vec![])],
        }
    }
}

fn judge(before: &Analysis, after: &Analysis) -> Verdict {
    let fuel = (before.fuel_start - after.fuel_start).abs();
    if !alike(&before.weather, &after.weather) || fuel > SAME_FUEL {
        return Verdict::Unlike;
    }
    let times = |a: &Analysis| a.laps.iter().map(|l| l.time_ms as f32).collect::<Vec<_>>();
    let (b, a) = (times(before), times(after));
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    // Incertitude de la moyenne, d'après les variations d'un tour à l'autre.
    let noise = |v: &[f32]| {
        let m = mean(v);
        let spread: f32 = v.iter().map(|x| (x - m).powi(2)).sum();
        spread / v.len().saturating_sub(1).max(1) as f32 / v.len().max(1) as f32
    };
    let gain = mean(&b) - mean(&a);
    let doubt = 2.0 * (noise(&b) + noise(&a)).sqrt();
    if a.len().min(b.len()) < MIN_LAPS || gain.abs() < doubt.max(MIN_GAIN) {
        return Verdict::Unclear;
    }
    match gain > 0.0 {
        true => Verdict::Better(gain as i32),
        false => Verdict::Worse(-gain as i32),
    }
}

/// Le plus gros défaut que l'ancien setup donnait à la voiture : parti, ou
/// toujours là ?
fn corner(before: &Analysis, after: &Analysis) -> Option<Phrase> {
    if !before.balance_known || !after.balance_known {
        return None;
    }
    let (old, new) = before
        .corners
        .iter()
        .zip(&after.corners)
        .filter(|(b, _)| b.defect.is_some_and(|d| d.origin == Origin::Setup))
        .max_by(|(x, _), (y, _)| x.loss_ms.total_cmp(&y.loss_ms))?;
    let behaviour = old.defect?.behaviour;
    let name = match behaviour {
        Behaviour::Understeer => "Le sous-virage",
        Behaviour::Oversteer => "Le survirage",
    };
    let id = match new.defect {
        None => "S7",
        Some(d) if d.behaviour == behaviour => "S8",
        Some(_) => return None,
    };
    Some((id, vec![name.into(), Place::new(&new.corner).at]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifie_un_gain_en_revenant_a_l_ancien_setup() {
        let back = |old, new, again| Trial::back(old, new, again).verdict;
        assert_eq!(back(90_000, 89_600, 90_100), Verdict::Confirmed);
        assert_eq!(back(90_000, 89_600, 89_500), Verdict::Doubtful);
        assert_eq!(back(90_000, 90_400, 89_900), Verdict::Rejected);
    }

    #[test]
    fn compare_seulement_des_conditions_proches() {
        let day = Weather {
            air_temp: 22.0,
            road_temp: 30.0,
            grip: 0.98,
            wind: 5.0,
        };
        let with = |change: fn(&mut Weather)| {
            let mut other = day;
            change(&mut other);
            alike(&day, &other)
        };
        assert!(with(|w| w.road_temp = 34.0));
        assert!(!with(|w| w.road_temp = 36.0));
        assert!(!with(|w| w.grip = 0.97));
        assert!(with(|w| w.grip = 0.0), "pas enregistrée");
    }
}

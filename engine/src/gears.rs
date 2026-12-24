//! Étagement de la boîte : à quel régime chaque rapport monte, et si le
//! dernier est trop court ou trop long pour la plus longue ligne droite.

use serde::Serialize;
use stintlab_core::{Lap, LapStatus, Sample};

/// À partir de cette part du régime maxi, le moteur est au rupteur.
const LIMITER: f32 = 0.99;
/// En ligne droite, un dernier rapport bien choisi atteint au moins ceci.
const REACHED: f32 = 0.93;
/// Un régime maxi que ses autres rapports n'approchent pas est faux, ou le
/// pilote passe ses vitesses trop tôt : dans les deux cas, on ne juge pas.
const CREDIBLE: f32 = 0.96;
/// Temps au rupteur par tour qui vaut d'être signalé, en ms.
const TOO_LONG_MS: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TopGear {
    Fine,
    /// Le moteur bute au rupteur avant la fin de la ligne droite.
    TooShort,
    /// Le moteur n'atteint jamais son régime maxi.
    TooLong,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gearing {
    pub max_rpm: u32,
    pub gears: Vec<GearReport>,
    /// `None` si le régime maxi annoncé par le jeu ne colle pas aux mesures.
    pub top: Option<TopGear>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GearReport {
    pub gear: u32,
    /// Vitesse la plus haute atteinte dans ce rapport, en km/h.
    pub top_speed: f32,
    pub top_rpm: u32,
    /// Régime juste après le passage au rapport supérieur. `None` pour le dernier.
    pub next_rpm: Option<u32>,
    /// Temps passé au rupteur par tour, en ms.
    pub limiter_ms: f32,
}

/// Rend `None` si le régime maxi de la voiture est inconnu ou s'il n'y a aucun
/// tour valide.
pub fn gearing<'a>(
    laps: impl IntoIterator<Item = (&'a Lap, LapStatus)>,
    max_rpm: u32,
) -> Option<Gearing> {
    let laps = crate::valid(laps);
    if max_rpm < 1_000 || laps.is_empty() {
        return None;
    }
    let max = max_rpm as f32;
    let all = || laps.iter().flat_map(|l| &l.samples);
    let in_gear = |s: &Sample, n: u32| s.gear.round() as i32 == n as i32;
    let last = all().map(|s| s.gear.round() as i32).max()?;
    let gears: Vec<GearReport> = (1..=u32::try_from(last).ok()?)
        .filter(|n| all().any(|s| in_gear(s, *n)))
        .map(|n| {
            let top = |f: fn(&Sample) -> f32| {
                all()
                    .filter(|s| in_gear(s, n))
                    .map(f)
                    .fold(0.0f32, f32::max)
            };
            let pairs = || laps.iter().flat_map(|l| l.samples.windows(2));
            let limiter: f32 = pairs()
                .filter(|p| in_gear(&p[0], n) && p[0].gas > 0.8 && p[0].rpm >= LIMITER * max)
                .map(|p| (p[1].time_ms - p[0].time_ms).clamp(0.0, 100.0))
                .sum();
            GearReport {
                gear: n,
                top_speed: top(|s| s.speed),
                top_rpm: top(|s| s.rpm) as u32,
                next_rpm: after_shift(&laps, n as f32),
                limiter_ms: limiter / laps.len() as f32,
            }
        })
        .collect();
    let end = gears.last()?;
    let shifts = gears.iter().rev().skip(1).map(|g| g.top_rpm).max();
    let credible = shifts.is_some_and(|rpm| rpm as f32 >= CREDIBLE * max);
    let top = if end.limiter_ms >= TOO_LONG_MS {
        TopGear::TooShort
    } else if (end.top_rpm as f32) < REACHED * max {
        TopGear::TooLong
    } else {
        TopGear::Fine
    };
    Some(Gearing {
        max_rpm,
        gears,
        top: credible.then_some(top),
    })
}

/// Régime le plus bas dans les 300 ms qui suivent le passage du rapport, en
/// moyenne : juste après, l'embrayage n'est pas encore recollé.
fn after_shift(laps: &[&Lap], gear: f32) -> Option<u32> {
    let mut seen = Vec::new();
    for lap in laps {
        let samples = &lap.samples;
        for (i, s) in samples.iter().enumerate().skip(1) {
            if s.gear != gear + 1.0 || samples[i - 1].gear != gear && samples[i - 1].gear != 0.0 {
                continue;
            }
            // Par le point mort, on vérifie d'où l'on vient.
            let from = samples[..i].iter().rev().find(|p| p.gear != 0.0);
            if from.is_none_or(|p| p.gear != gear) {
                continue;
            }
            let after = samples[i..]
                .iter()
                .take_while(|n| n.gear == s.gear && n.time_ms - s.time_ms <= 300.0);
            let low = after.map(|n| n.rpm).fold(f32::INFINITY, f32::min);
            if low.is_finite() {
                seen.push(low);
            }
        }
    }
    crate::mean(&seen).map(|rpm| rpm as u32)
}

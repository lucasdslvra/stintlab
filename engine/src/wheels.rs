//! Roues bloquées au freinage et roues qui patinent, à partir de leur vitesse
//! de rotation comparée à celle de la voiture.

use crate::Corner;
use serde::Serialize;
use stintlab_core::setup::Axle;
use stintlab_core::{Lap, Sample};

/// Une roue qui tourne à moins de 70 % de la vitesse de la voiture est bloquée.
const LOCKED: f32 = 0.7;
const SPINNING: f32 = 1.2;
/// Trop court, c'est une bosse ou un vibreur. En ms.
const MIN_MS: f32 = 100.0;
/// En dessous, en km/h, la comparaison n'a plus de sens.
const MIN_SPEED: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlipKind {
    /// Roue bloquée au freinage.
    Lock,
    /// Roue qui patine à l'accélération.
    Spin,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Slip {
    pub kind: SlipKind,
    pub axle: Axle,
    /// Nombre de tours touchés.
    pub laps: usize,
    /// Durée moyenne dans les tours touchés, en ms.
    pub ms: f32,
    /// Les deux roues de l'essieu à la fois, pas seulement une.
    pub both: bool,
}

type Read = fn(&Sample) -> f32;
const WHEELS: [Read; 4] = [|s| s.spin_fl, |s| s.spin_fr, |s| s.spin_rl, |s| s.spin_rr];

/// Vitesse de rotation de chaque roue pour 1 km/h, quand elle roule librement.
/// Rend `None` si le jeu ne donne pas la rotation des roues.
pub fn free_rolling(laps: &[&Lap]) -> Option<[f32; 4]> {
    let mut out = [0.0; 4];
    for (wheel, ratio) in WHEELS.iter().zip(&mut out) {
        let mut seen: Vec<f32> = laps
            .iter()
            .flat_map(|l| &l.samples)
            .filter(|s| s.speed > 60.0 && s.brake < 0.02 && s.g_lat.abs() < 0.5)
            .map(|s| wheel(s).abs() / s.speed)
            .collect();
        seen.sort_by(f32::total_cmp);
        *ratio = *seen.get(seen.len() / 2)?;
        if *ratio <= 0.01 {
            return None;
        }
    }
    Some(out)
}

/// Blocages et patinages d'un virage.
pub fn slips(corner: &Corner, laps: &[&Lap], free: &[f32; 4]) -> Vec<Slip> {
    let mut out = Vec::new();
    for kind in [SlipKind::Lock, SlipKind::Spin] {
        for (axle, wheels) in [(Axle::Front, [0, 1]), (Axle::Rear, [2, 3])] {
            let slipping = |s: &Sample, w: usize| {
                let ratio = WHEELS[w](s).abs() / (s.speed * free[w]);
                corner.contains(s.pos)
                    && s.speed > MIN_SPEED
                    && match kind {
                        SlipKind::Lock => s.brake > 0.1 && ratio < LOCKED,
                        SlipKind::Spin => s.gas > 0.2 && ratio > SPINNING,
                    }
            };
            let durations = |hit: &dyn Fn(&Sample) -> bool| -> Vec<f32> {
                let each = laps.iter().map(|l| longest(l, hit));
                each.filter(|ms| *ms >= MIN_MS).collect()
            };
            let times = durations(&|s| wheels.iter().any(|&w| slipping(s, w)));
            let together = durations(&|s| wheels.iter().all(|&w| slipping(s, w)));
            if let Some(ms) = crate::mean(&times) {
                let laps = times.len();
                out.push(Slip {
                    kind,
                    axle,
                    laps,
                    ms,
                    both: together.len() * 2 >= laps,
                });
            }
        }
    }
    out
}

/// Durée du plus long passage qui remplit la condition, en ms.
pub fn longest(lap: &Lap, hit: impl Fn(&Sample) -> bool) -> f32 {
    let (mut best, mut run) = (0.0f32, 0.0);
    for pair in lap.samples.windows(2) {
        let dt = pair[1].time_ms - pair[0].time_ms;
        run = if hit(&pair[0]) && (0.0..100.0).contains(&dt) {
            run + dt
        } else {
            0.0
        };
        best = best.max(run);
    }
    best
}

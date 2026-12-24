//! Sous-virage et survirage, mesurés en comparant le volant à la trajectoire.
//!
//! Loin de la limite, le braquage nécessaire dépend simplement de la courbure
//! et de l'accélération latérale. On apprend ce lien sur le stint lui-même,
//! dans les portions tranquilles : aucune donnée de la voiture n'est requise,
//! et l'unité du volant n'a pas d'importance. Près de la limite, braquer plus
//! que prévu veut dire que l'avant glisse, et moins, que l'arrière glisse.

use crate::grid::Grid;
use crate::{mean, Phase};
use serde::Serialize;
use stintlab_core::Sample;

/// Écart de braquage à partir duquel on parle de glisse.
const THRESHOLD: f32 = 0.15;
/// Part des tours où le défaut doit revenir pour accuser la voiture.
const SETUP_SHARE: f32 = 0.6;
pub const MIN_LAPS: usize = 3;
/// En dessous, les mesures au volant n'ont pas de sens, en km/h.
const MIN_SPEED: f32 = 40.0;
/// Zone « tranquille », en part de l'accélération latérale maximale.
const CALM: std::ops::Range<f32> = 0.10..0.50;
/// Part à partir de laquelle la voiture est vraiment en appui.
const LOADED: f32 = 0.55;
/// Part du braquage que le lien appris doit expliquer dans les portions
/// tranquilles. En dessous, un écart de 15 % près de la limite ne prouve rien.
const EXPLAINED: f64 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Behaviour {
    Understeer,
    Oversteer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Le défaut revient tour après tour.
    Setup,
    /// Le défaut n'apparaît que dans certains tours.
    Driver,
    /// Pas assez de tours pour trancher.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Defect {
    pub behaviour: Behaviour,
    pub phase: Phase,
    /// Écart moyen dans les tours touchés.
    pub excess: f32,
    /// Nombre de tours touchés.
    pub laps: usize,
    pub origin: Origin,
    pub confidence: Confidence,
}

/// Braquage nécessaire = `curve` × courbure + `grip` × accélération latérale.
pub struct Steering {
    curve: f64,
    grip: f64,
    peak: f32,
}

/// Courbure de la trajectoire vue par la rotation de la voiture, en 1/m.
fn curvature(s: &Sample) -> f64 {
    f64::from(s.yaw_rate) / f64::from(s.speed / 3.6)
}

impl Steering {
    /// Rend `None` si le volant n'explique pas assez bien la trajectoire.
    pub fn learn(grids: &[&Grid]) -> Option<Self> {
        let all = || {
            grids
                .iter()
                .flat_map(|g| g.samples())
                .filter(|s| s.speed > MIN_SPEED && s.tyres_out < 1.0)
        };
        let mut g: Vec<f32> = all().map(|s| s.g_lat.abs()).collect();
        g.sort_by(f32::total_cmp);
        let peak = *g.get(g.len() * 98 / 100)?;
        if peak < 0.3 {
            return None;
        }

        let calm: Vec<(f64, f64, f64)> = all()
            .filter(|s| CALM.contains(&(s.g_lat.abs() / peak)))
            .map(|s| (curvature(s), f64::from(s.g_lat), f64::from(s.steer)))
            .collect();
        if calm.len() < 20 {
            return None;
        }
        let sum = |f: &dyn Fn(&(f64, f64, f64)) -> f64| calm.iter().map(f).sum::<f64>();
        let (cc, gg, cg) = (
            sum(&|p| p.0 * p.0),
            sum(&|p| p.1 * p.1),
            sum(&|p| p.0 * p.1),
        );
        let (cs, gs, ss) = (
            sum(&|p| p.0 * p.2),
            sum(&|p| p.1 * p.2),
            sum(&|p| p.2 * p.2),
        );
        let det = cc * gg - cg * cg;
        // Vitesses trop semblables : les deux termes sont indissociables, la
        // courbure suffit.
        let (curve, grip) = if det > 0.02 * cc * gg {
            ((cs * gg - gs * cg) / det, (gs * cc - cs * cg) / det)
        } else {
            (cs / cc, 0.0)
        };
        let explained = (curve * cs + grip * gs) / ss;
        (explained > EXPLAINED).then_some(Steering { curve, grip, peak })
    }

    /// Braquage en trop, en part du nécessaire, là où la voiture est en appui.
    pub fn excess(&self, grid: &Grid, from: f32, to: f32) -> Option<f32> {
        let (mut extra, mut needed, mut count) = (0.0, 0.0, 0);
        for s in grid.range(from, to) {
            if s.speed <= MIN_SPEED || s.g_lat.abs() < LOADED * self.peak {
                continue;
            }
            let need = self.curve * curvature(s) + self.grip * f64::from(s.g_lat);
            extra += (f64::from(s.steer) - need) * need.signum();
            needed += need.abs();
            count += 1;
        }
        (count >= 3 && needed > 0.0).then(|| (extra / needed) as f32)
    }
}

/// Garde le défaut qui revient dans le plus de tours, puis le plus marqué.
pub fn find_defect(measures: &[(Phase, Vec<Option<f32>>)], laps: usize) -> Option<Defect> {
    let mut found: Vec<Defect> = Vec::new();
    for (phase, values) in measures {
        for behaviour in [Behaviour::Understeer, Behaviour::Oversteer] {
            let hit: Vec<f32> = values
                .iter()
                .flatten()
                .copied()
                .filter(|v| match behaviour {
                    Behaviour::Understeer => *v >= THRESHOLD,
                    Behaviour::Oversteer => *v <= -THRESHOLD,
                })
                .collect();
            let Some(excess) = mean(&hit) else { continue };
            let share = hit.len() as f32 / laps as f32;
            found.push(Defect {
                behaviour,
                phase: *phase,
                excess,
                laps: hit.len(),
                origin: if laps < MIN_LAPS {
                    Origin::Unknown
                } else if share >= SETUP_SHARE {
                    Origin::Setup
                } else {
                    Origin::Driver
                },
                confidence: if laps > MIN_LAPS && share >= 0.8 && excess.abs() >= 0.2 {
                    Confidence::High
                } else if laps >= MIN_LAPS && share >= SETUP_SHARE {
                    Confidence::Medium
                } else {
                    Confidence::Low
                },
            });
        }
    }
    found.into_iter().max_by(|a, b| {
        a.laps
            .cmp(&b.laps)
            .then(a.excess.abs().total_cmp(&b.excess.abs()))
    })
}

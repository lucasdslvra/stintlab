use crate::grid::Grid;
use serde::Serialize;
use stintlab_core::{Lap, Section};

/// Pas de la grille visé, en mètres.
const STEP: f32 = 4.0;
/// Un virage a un rayon plus petit que ça, en mètres…
const MAX_RADIUS: f32 = 300.0;
/// … et tourne au moins de cet angle.
const MIN_ANGLE: f32 = 12.0 * std::f32::consts::PI / 180.0;
/// Deux morceaux du même côté plus proches que ça font un seul virage.
const MERGE: f32 = 25.0;
/// Demi-largeur du lissage de la courbure, en mètres.
const SMOOTH: f32 = 12.0;
/// On cherche le début du freinage jusqu'à cette distance avant le virage.
const BRAKE_SEARCH: f32 = 300.0;
const BRAKE_ON: f32 = 0.05;
/// Avance maximale d'un freinage sur celui du meilleur tour.
const BRAKE_LEAD: f32 = 60.0;
/// La sortie se prolonge de cette distance après le virage.
const EXIT_RUN: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Braking,
    Entry,
    Middle,
    Exit,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Corner {
    pub number: u32,
    pub name: Option<String>,
    pub side: Side,
    /// Point le plus lent du meilleur tour, de 0 à 1.
    pub apex: f32,
    #[serde(skip)]
    marks: Marks,
}

/// Limites des phases. Elles se suivent toujours dans l'ordre, quitte à être
/// négatives ou à dépasser 1 autour de la ligne.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Marks {
    /// Distance où chercher un freinage plus précoce, sans toucher au virage d'avant.
    lead: f32,
    braking: f32,
    entry: f32,
    middle: f32,
    /// Point le plus lent.
    low: f32,
    exit: f32,
    end: f32,
}

/// Au-delà, le pilote a vraiment remis les gaz.
const THROTTLE_ON: f32 = 0.5;

impl Corner {
    /// Vrai si cette position du tour, de 0 à 1, est dans le virage.
    pub fn contains(&self, pos: f32) -> bool {
        (-1..=1).any(|turn| (self.start()..self.end()).contains(&(pos + turn as f32)))
    }

    /// Distance entre le début du freinage et le point le plus lent, en part
    /// du tour. `None` si le pilote ne freine pas.
    pub fn brake_point(&self, grid: &Grid) -> Option<f32> {
        // Un autre tour peut freiner avant le meilleur.
        let from = (self.marks.braking - self.marks.lead).min(self.marks.entry);
        let apex = self.marks.middle.max(self.marks.entry);
        let brakes: Vec<f32> = grid.range(from, apex).map(|s| s.brake).collect();
        let last = brakes.iter().rposition(|b| *b > BRAKE_ON)?;
        let first = brakes[..=last]
            .iter()
            .rposition(|b| *b <= BRAKE_ON)
            .map_or(0, |i| i + 1);
        let at = from + (apex - from) * first as f32 / brakes.len() as f32;
        Some(self.marks.low - at)
    }

    /// Distance entre le point le plus lent et la remise des gaz, en part du tour.
    pub fn throttle_point(&self, grid: &Grid) -> Option<f32> {
        let apex = self.marks.low;
        let gas: Vec<f32> = grid.range(apex, self.marks.end).map(|s| s.gas).collect();
        let first = gas.iter().position(|g| *g >= THROTTLE_ON)?;
        Some((self.marks.end - apex) * first as f32 / gas.len() as f32)
    }

    pub fn start(&self) -> f32 {
        self.marks.braking
    }

    pub fn end(&self) -> f32 {
        self.marks.end
    }

    pub fn phases(&self) -> impl Iterator<Item = (Phase, f32, f32)> {
        let m = self.marks;
        [
            (Phase::Braking, m.braking, m.entry),
            (Phase::Entry, m.entry, m.middle),
            (Phase::Middle, m.middle, m.exit),
            (Phase::Exit, m.exit, m.end),
        ]
        .into_iter()
        .filter(|(_, a, b)| b > a)
    }
}

/// La géométrie du circuit, tirée de la trajectoire du meilleur tour.
pub struct Shape {
    length: f32,
    points: usize,
}

impl Shape {
    pub fn new(lap: &Lap) -> Option<Self> {
        let grid = Grid::new(lap, 500)?;
        let path = grid.path();
        let length: f32 = (0..path.len())
            .map(|i| {
                let (a, b) = (path[i], path[(i + 1) % path.len()]);
                (b.x - a.x).hypot(b.z - a.z)
            })
            .sum();
        (length > 200.0).then(|| Shape {
            length,
            points: ((length / STEP) as usize).clamp(400, 3_000),
        })
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    pub fn points(&self) -> usize {
        self.points
    }

    /// Nombre de pas pour une distance en mètres.
    fn steps(&self, metres: f32) -> i64 {
        (metres * self.points as f32 / self.length).round().max(1.0) as i64
    }

    pub fn corners(&self, best: &Grid, sections: &[Section]) -> Vec<Corner> {
        let n = self.points as i64;
        let curve = self.curvature(best);
        let at = |i: i64| i.rem_euclid(n) as usize;
        let spans = self.spans(&curve);
        let speed = |i: i64| best.samples()[at(i)].speed;

        let mut out: Vec<Corner> = Vec::new();
        for (k, &(a, b)) in spans.iter().enumerate() {
            let apex = (a..b)
                .min_by(|i, j| speed(*i).total_cmp(&speed(*j)))
                .unwrap_or(a);
            // On ne déborde jamais sur les virages voisins.
            let before = if k > 0 {
                spans[k - 1].1
            } else {
                spans[spans.len() - 1].1 - n
            };
            let after = if k + 1 < spans.len() {
                spans[k + 1].0
            } else {
                spans[0].0 + n
            };
            let floor = before.max(a - self.steps(BRAKE_SEARCH));
            let braking = brake_start(floor, a, |i| best.samples()[at(i)].brake);
            let pos = |i: i64| i as f32 / n as f32;
            let marks = Marks {
                lead: pos((braking - before).clamp(0, self.steps(BRAKE_LEAD))),
                braking: pos(braking),
                entry: pos(a),
                middle: pos(apex - (apex - a) / 4),
                low: pos(apex),
                exit: pos(apex + (b - apex) / 4),
                end: pos((b + self.steps(EXIT_RUN)).min(after)),
            };
            let apex = pos(apex).rem_euclid(1.0);
            let turn: f32 = (a..b).map(|i| curve[at(i)]).sum();
            out.push(Corner {
                number: 0,
                name: name_at(sections, apex),
                // x vers la droite et z vers le bas : positif = vers la droite.
                side: if turn > 0.0 { Side::Right } else { Side::Left },
                apex,
                marks,
            });
        }
        out.sort_by(|a, b| a.apex.total_cmp(&b.apex));
        for (i, c) in out.iter_mut().enumerate() {
            c.number = i as u32 + 1;
        }
        out
    }

    /// Courbure signée et lissée en chaque point, en 1/m.
    fn curvature(&self, grid: &Grid) -> Vec<f32> {
        let path = grid.path();
        let n = path.len();
        let k = self.steps(SMOOTH) as usize;
        let raw: Vec<f32> = (0..n)
            .map(|i| {
                let (a, b, c) = (path[(i + n - k) % n], path[i], path[(i + k) % n]);
                let (ux, uz, vx, vz) = (b.x - a.x, b.z - a.z, c.x - b.x, c.z - b.z);
                let run = (ux.hypot(uz) + vx.hypot(vz)) / 2.0;
                if run < 0.1 {
                    return 0.0;
                }
                (ux * vz - uz * vx).atan2(ux * vx + uz * vz) / run
            })
            .collect();
        (0..n)
            .map(|i| {
                (0..=2 * k).map(|j| raw[(i + n + j - k) % n]).sum::<f32>() / (2 * k + 1) as f32
            })
            .collect()
    }

    /// Portions qui tournent assez pour être des virages, dans l'ordre du tour.
    /// La dernière peut finir après `points` si elle traverse la ligne.
    fn spans(&self, curve: &[f32]) -> Vec<(i64, i64)> {
        let n = curve.len() as i64;
        let turning = |i: i64| {
            let c = curve[i.rem_euclid(n) as usize];
            if c.abs() < 1.0 / MAX_RADIUS {
                0
            } else {
                c.signum() as i32
            }
        };
        // On part d'un endroit droit pour ne couper aucun virage en deux.
        let Some(origin) = (0..n).find(|i| turning(*i) == 0) else {
            return Vec::new();
        };
        let mut spans: Vec<(i64, i64, i32)> = Vec::new();
        for i in origin..origin + n {
            let side = turning(i);
            if side == 0 {
                continue;
            }
            match spans.last_mut() {
                Some((_, end, s)) if *s == side && i - *end <= self.steps(MERGE) => *end = i + 1,
                _ => spans.push((i, i + 1, side)),
            }
        }
        let step = self.length / self.points as f32;
        spans
            .into_iter()
            .filter(|(a, b, _)| {
                let angle: f32 = (*a..*b)
                    .map(|i| curve[i.rem_euclid(n) as usize] * step)
                    .sum();
                angle.abs() >= MIN_ANGLE
            })
            .map(|(a, b, _)| (a, b))
            .collect()
    }
}

/// Remonte du virage jusqu'au début du freinage qui le précède.
fn brake_start(floor: i64, corner: i64, brake: impl Fn(i64) -> f32) -> i64 {
    let on = |i: &i64| brake(*i) > BRAKE_ON;
    match (floor..corner).rev().find(on) {
        Some(last) => (floor..=last).rev().take_while(on).last().unwrap_or(last),
        None => corner,
    }
}

fn name_at(sections: &[Section], pos: f32) -> Option<String> {
    // Un peu de marge : l'app et le jeu ne placent pas le virage au mètre près.
    let distance = |s: &Section| {
        let inside = if s.start <= s.end {
            (s.start..=s.end).contains(&pos)
        } else {
            pos >= s.start || pos <= s.end
        };
        let gap = |a: f32| (a - pos).abs().min(1.0 - (a - pos).abs());
        if inside {
            0.0
        } else {
            gap(s.start).min(gap(s.end))
        }
    };
    sections
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .filter(|s| distance(s) < 0.01)
        .map(|s| s.name.clone())
}

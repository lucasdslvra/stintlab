use crate::grid::Grid;
use serde::Serialize;
use stintlab_core::{Lap, Point, Section, TrackMap};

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
/// Le tour passe à moins de cette distance du tracé du circuit, en mètres…
const ASIDE: f32 = 30.0;
/// … et à peu près à la même position, en part du tour.
const SHIFT: f32 = 0.04;
/// Un tracé plus ouvert que ça n'est pas une boucle, en mètres.
const OPEN: f32 = 50.0;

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

/// Une portion qui tourne, en pas de la grille.
#[derive(Debug, Clone, Copy)]
struct Span {
    from: i64,
    /// Peut dépasser la fin du tour si la portion traverse la ligne.
    to: i64,
    side: Side,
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
        Self::around(&path)
    }

    /// `path` : une boucle, sans répéter le premier point à la fin.
    fn around(path: &[Point]) -> Option<Self> {
        let next = |i: usize| path[(i + 1) % path.len()];
        let length: f32 = (0..path.len()).map(|i| apart(path[i], next(i))).sum();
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

    /// Les virages, toujours les mêmes et avec les mêmes numéros si le tracé du
    /// circuit est connu. Sinon, ceux que dessine ce tour.
    pub fn corners(&self, best: &Grid, track: &TrackMap) -> Vec<Corner> {
        let path = best.path();
        let fixed = fixed_spans(&track.outline).and_then(|s| place(&s, &path));
        let spans = fixed.unwrap_or_else(|| self.spans(&self.curvature(&path)));
        let n = self.points as i64;
        let at = |i: i64| i.rem_euclid(n) as usize;
        let speed = |i: i64| best.samples()[at(i)].speed;

        let mut out: Vec<Corner> = Vec::new();
        for (
            k,
            &Span {
                from: a,
                to: b,
                side,
            },
        ) in spans.iter().enumerate()
        {
            let apex = (a..b)
                .min_by(|i, j| speed(*i).total_cmp(&speed(*j)))
                .unwrap_or(a);
            // On ne déborde jamais sur les virages voisins.
            let before = if k > 0 {
                spans[k - 1].to
            } else {
                spans[spans.len() - 1].to - n
            };
            let after = if k + 1 < spans.len() {
                spans[k + 1].from
            } else {
                spans[0].from + n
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
            out.push(Corner {
                number: k as u32 + 1,
                name: name_at(&track.sections, apex),
                side,
                apex,
                marks,
            });
        }
        out
    }

    /// Courbure signée et lissée en chaque point, en 1/m.
    fn curvature(&self, path: &[Point]) -> Vec<f32> {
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
    fn spans(&self, curve: &[f32]) -> Vec<Span> {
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
        let mut spans: Vec<Span> = spans
            .into_iter()
            .filter_map(|(from, to, _)| {
                let angle: f32 = (from..to)
                    .map(|i| curve[i.rem_euclid(n) as usize] * step)
                    .sum();
                // x vers la droite et z vers le bas : positif = vers la droite.
                let side = if angle > 0.0 { Side::Right } else { Side::Left };
                (angle.abs() >= MIN_ANGLE).then_some(Span { from, to, side })
            })
            .collect();
        // Numérotés d'après leur milieu, à partir de la ligne.
        for s in &mut spans {
            let turns = ((s.from + s.to) / 2).div_euclid(n);
            (s.from, s.to) = (s.from - turns * n, s.to - turns * n);
        }
        spans.sort_by_key(|s| s.from + s.to);
        spans
    }
}

fn apart(a: Point, b: Point) -> f32 {
    (b.x - a.x).hypot(b.z - a.z)
}

/// Les virages du tracé, en part du tour. `None` si ce n'est pas une boucle.
fn fixed_spans(outline: &[Point]) -> Option<Vec<Fixed>> {
    let (first, last) = (outline.first()?, outline.last()?);
    if apart(*first, *last) > OPEN {
        return None;
    }
    let shape = Shape::around(outline)?;
    let path = even(outline, shape.points);
    let n = shape.points as f32;
    let spans = shape.spans(&shape.curvature(&path));
    let at = |i: i64| (i as f32 / n, path[i.rem_euclid(path.len() as i64) as usize]);
    let fixed = |s: Span| Fixed {
        from: at(s.from),
        to: at(s.to),
        side: s.side,
    };
    (!spans.is_empty()).then(|| spans.into_iter().map(fixed).collect())
}

/// Un virage du tracé : ses deux bouts, en part du tour et dans le monde.
struct Fixed {
    from: (f32, Point),
    to: (f32, Point),
    side: Side,
}

/// `count` points à distance égale le long de la boucle.
fn even(outline: &[Point], count: usize) -> Vec<Point> {
    let mut ends: Vec<f32> = Vec::with_capacity(outline.len());
    let mut run = 0.0;
    for (i, a) in outline.iter().enumerate() {
        run += apart(*a, outline[(i + 1) % outline.len()]);
        ends.push(run);
    }
    (0..count)
        .map(|i| {
            let d = run * i as f32 / count as f32;
            let k = ends.partition_point(|e| *e <= d).min(outline.len() - 1);
            let start = if k > 0 { ends[k - 1] } else { 0.0 };
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let part = (d - start) / (ends[k] - start).max(1e-6);
            Point {
                x: a.x + (b.x - a.x) * part,
                z: a.z + (b.z - a.z) * part,
            }
        })
        .collect()
}

/// Retrouve les virages du tracé sur un tour roulé. `None` si le tour passe
/// ailleurs : ce n'est pas le bon tracé.
fn place(fixed: &[Fixed], path: &[Point]) -> Option<Vec<Span>> {
    let n = path.len() as i64;
    let reach = (SHIFT * n as f32) as i64;
    let find = |(pos, point): (f32, Point)| {
        let near = (pos * n as f32).round() as i64;
        let gap = |i: i64| apart(path[i.rem_euclid(n) as usize], point);
        let found = (near - reach..=near + reach).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))?;
        (gap(found) <= ASIDE).then_some(found)
    };
    let spans: Vec<Span> = fixed
        .iter()
        .map(|f| {
            let (from, to) = (find(f.from)?, find(f.to)?);
            let side = f.side;
            Some(Span { from, to, side })
        })
        .collect::<Option<_>>()?;
    let ordered = spans.iter().all(|s| s.from < s.to)
        && spans.windows(2).all(|w| w[0].to <= w[1].from)
        && spans.last()?.to - n <= spans.first()?.from;
    ordered.then_some(spans)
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

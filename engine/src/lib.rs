//! Analyse d'un stint : virages, temps perdu et équilibre de la voiture.

mod advice;
mod balance;
mod contact;
mod corners;
mod gears;
mod grid;
mod ideal;
mod race;
mod suspension;
mod wheels;

pub use advice::{advise, Advice, Change, Move, Reason};
pub use balance::{Behaviour, Confidence, Defect, Origin};
pub use contact::{Contact, ContactKind, Contacts};
pub use corners::{Corner, Phase, Side};
pub use gears::{gearing, GearReport, Gearing, TopGear};
pub use ideal::{Ideal, IdealSector};
pub use race::{CarView, Race, RaceView, StockView};
pub use suspension::{Suspension, WheelTravel};
pub use wheels::{Slip, SlipKind};

use balance::Steering;
use corners::Shape;
use grid::Grid;
use serde::Serialize;
use stintlab_core::{Lap, LapStatus, Point, Section, Weather, MAX_TYRES_OUT};

#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    /// Longueur du tour en mètres.
    pub length: f32,
    /// Tracé suivi dans le meilleur tour, un point par pas de la grille.
    pub path: Vec<Point>,
    /// Tours valides seulement, dans l'ordre du stint.
    pub laps: Vec<LapTrace>,
    /// Les autres tours complets, à montrer seulement : ils ne comptent dans
    /// aucune mesure.
    pub others: Vec<OtherLap>,
    pub corners: Vec<CornerReport>,
    /// Équilibre moyen par type de virage.
    pub balance: Vec<BalanceRow>,
    /// Pneus dans l'ordre AVG, AVD, ARG, ARD, en moyenne sur le stint.
    pub tyres: Vec<TyreReport>,
    /// Absent si le jeu ne donne pas le débattement.
    pub suspension: Option<Suspension>,
    /// Châssis qui touche le sol, suspensions en butée.
    pub contacts: Contacts,
    /// Faux si le lien entre volant et trajectoire n'a pas pu être mesuré :
    /// l'équilibre est alors inconnu, et non « neutre ».
    pub balance_known: bool,
    /// Absent avec un seul tour, ou si les secteurs manquent.
    pub ideal: Option<Ideal>,
    /// Essence au début du premier tour valide, en litres.
    pub fuel_start: f32,
    /// Consommation moyenne d'un tour valide, en litres.
    pub fuel_per_lap: f32,
    /// Conditions moyennes du stint.
    #[serde(flatten)]
    pub weather: Weather,
}

/// Les courbes d'un tour, une valeur par pas de la grille.
#[derive(Debug, Clone, Serialize)]
pub struct LapTrace {
    pub number: u32,
    pub time_ms: i32,
    pub time: Vec<f32>,
    pub speed: Vec<f32>,
    pub gas: Vec<f32>,
    pub brake: Vec<f32>,
    pub steer: Vec<f32>,
    pub gear: Vec<f32>,
    pub rpm: Vec<f32>,
    pub g_lat: Vec<f32>,
    pub off: Vec<Excursion>,
}

/// Un tour écarté, et pourquoi.
#[derive(Debug, Clone, Serialize)]
pub struct OtherLap {
    #[serde(flatten)]
    pub trace: LapTrace,
    pub status: LapStatus,
}

/// Un passage hors piste, de 0 à 1 sur le tour. `to` est avant `from` si la
/// voiture a reculé.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Excursion {
    pub from: f32,
    pub to: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CornerReport {
    #[serde(flatten)]
    pub corner: Corner,
    /// Un passage par tour valide, dans le même ordre que `Analysis::laps`.
    pub passes: Vec<Pass>,
    /// Temps perdu en moyenne par rapport au meilleur passage, en ms.
    pub loss_ms: f32,
    pub phases: Vec<PhaseReport>,
    pub defect: Option<Defect>,
    /// Blocages et patinages. Vide aussi quand le jeu ne les donne pas.
    pub slips: Vec<Slip>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Pass {
    pub min_speed: f32,
    pub time_ms: f32,
    pub loss_ms: f32,
    /// Début du freinage, en mètres avant le point le plus lent.
    pub brake_m: Option<f32>,
    /// Remise des gaz, en mètres après le point le plus lent.
    pub throttle_m: Option<f32>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct PhaseReport {
    pub phase: Phase,
    /// Bornes sur le tour, de 0 à 1. `end` dépasse 1 si la phase coupe la ligne.
    pub start: f32,
    pub end: f32,
    /// Braquage en trop par rapport au nécessaire : 0,2 = 20 % de trop, donc
    /// l'avant glisse. Négatif si l'arrière glisse.
    pub excess: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BalanceKind {
    Slow,
    Medium,
    Fast,
    Entry,
    Exit,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct BalanceRow {
    pub kind: BalanceKind,
    pub excess: Option<f32>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct TyreReport {
    pub pressure: f32,
    pub core: f32,
    pub inner: f32,
    pub middle: f32,
    pub outer: f32,
    /// Baisse de l'état du pneu depuis son meilleur moment du stint, en points.
    /// `None` si le jeu ne le donne pas.
    pub worn: Option<f32>,
    /// Pression gagnée entre l'avant-dernier et le dernier tour, en psi. Loin de
    /// 0, le pneu n'a pas fini de chauffer ou de refroidir.
    pub rising: Option<f32>,
}

/// Limites entre virages lents, moyens et rapides, en km/h au point le plus lent.
const SLOW_BELOW: f32 = 110.0;
const FAST_ABOVE: f32 = 160.0;

/// Revenir en piste moins longtemps que ça, c'est la même sortie. En ms.
const SAME_EXCURSION: f32 = 500.0;

/// Analyse les tours valides d'un stint. Rend `None` s'il n'y en a aucun.
pub fn analyse<'a>(
    laps: impl IntoIterator<Item = (&'a Lap, LapStatus)>,
    sections: &[Section],
) -> Option<Analysis> {
    let all: Vec<_> = laps.into_iter().collect();
    let laps = valid(all.iter().copied());
    let shape = Shape::new(laps.iter().min_by_key(|l| l.time_ms)?)?;
    let kept = resample(&laps, &shape);
    let corners = shape.corners(quickest(&kept)?, sections);
    let mut analysis = study(&kept, &shape, &corners)?;
    analysis.others = all
        .iter()
        .filter(|(_, status)| *status != LapStatus::Valid)
        .filter_map(|(lap, status)| {
            Some(OtherLap {
                trace: trace(lap, &Grid::new(lap, shape.points())?),
                status: *status,
            })
        })
        .collect();
    Some(analysis)
}

/// Deux stints du même circuit, ramenés aux mêmes virages et à la même grille.
#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    pub before: Analysis,
    pub after: Analysis,
}

/// Rend `None` si l'un des deux stints n'a aucun tour valide.
pub fn compare<'a>(
    before: impl IntoIterator<Item = (&'a Lap, LapStatus)>,
    after: impl IntoIterator<Item = (&'a Lap, LapStatus)>,
    sections: &[Section],
) -> Option<Comparison> {
    let (before, after) = (valid(before), valid(after));
    let best = before.iter().chain(&after).min_by_key(|l| l.time_ms)?;
    let shape = Shape::new(best)?;
    let (before, after) = (resample(&before, &shape), resample(&after, &shape));
    let reference = [quickest(&before)?, quickest(&after)?]
        .into_iter()
        .min_by(|a, b| a.lap_ms().total_cmp(&b.lap_ms()))?;
    let corners = shape.corners(reference, sections);
    Some(Comparison {
        before: study(&before, &shape, &corners)?,
        after: study(&after, &shape, &corners)?,
    })
}

fn valid<'a>(laps: impl IntoIterator<Item = (&'a Lap, LapStatus)>) -> Vec<&'a Lap> {
    laps.into_iter()
        .filter(|(_, s)| *s == LapStatus::Valid)
        .map(|(l, _)| l)
        .collect()
}

fn resample<'a>(laps: &[&'a Lap], shape: &Shape) -> Vec<(&'a Lap, Grid)> {
    laps.iter()
        .filter_map(|l| Some((*l, Grid::new(l, shape.points())?)))
        .collect()
}

fn quickest<'a>(kept: &'a [(&Lap, Grid)]) -> Option<&'a Grid> {
    Some(&kept.iter().min_by_key(|(l, _)| l.time_ms)?.1)
}

fn study(kept: &[(&Lap, Grid)], shape: &Shape, corners: &[Corner]) -> Option<Analysis> {
    let reference = quickest(kept)?;
    let grids: Vec<&Grid> = kept.iter().map(|(_, g)| g).collect();
    let steering = Steering::learn(&grids);
    let corners: Vec<CornerReport> = corners
        .iter()
        .map(|c| report(c.clone(), &grids, steering.as_ref(), shape.length()))
        .collect();
    let laps = || kept.iter().map(|(l, _)| *l);
    let raw: Vec<&Lap> = laps().collect();
    let mut corners = corners;
    if let Some(free) = wheels::free_rolling(&raw) {
        for c in &mut corners {
            c.slips = wheels::slips(&c.corner, &raw, &free);
        }
    }
    Some(Analysis {
        length: shape.length(),
        path: reference.path(),
        balance: balance_rows(&corners),
        tyres: (0..4).map(|w| tyre_report(&grids, w)).collect(),
        suspension: suspension::suspension(&raw),
        balance_known: steering.is_some(),
        ideal: ideal::ideal(kept, &corners),
        laps: kept.iter().map(|(l, g)| trace(l, g)).collect(),
        others: Vec::new(),
        fuel_start: grids.first()?.samples().first()?.fuel,
        fuel_per_lap: mean(&fuel_used(&grids)).unwrap_or(0.0),
        contacts: contact::contacts(&raw, &corners.iter().map(|c| &c.corner).collect::<Vec<_>>()),
        weather: Weather {
            air_temp: mean(laps().map(|l| &l.weather.air_temp))?,
            road_temp: mean(laps().map(|l| &l.weather.road_temp))?,
            grip: mean(laps().map(|l| &l.weather.grip))?,
            wind: mean(laps().map(|l| &l.weather.wind))?,
        },
        corners,
    })
}

fn fuel_used(grids: &[&Grid]) -> Vec<f32> {
    grids
        .iter()
        .filter_map(|g| Some(g.samples().first()?.fuel - g.samples().last()?.fuel))
        .collect()
}

fn report(
    corner: Corner,
    grids: &[&Grid],
    steering: Option<&Steering>,
    length: f32,
) -> CornerReport {
    let (from, to) = (corner.start(), corner.end());
    let times: Vec<f32> = grids.iter().map(|g| g.time_between(from, to)).collect();
    let fastest = times.iter().copied().fold(f32::INFINITY, f32::min);
    let passes: Vec<Pass> = grids
        .iter()
        .zip(&times)
        .map(|(g, time)| Pass {
            min_speed: g
                .range(from, to)
                .map(|s| s.speed)
                .fold(f32::INFINITY, f32::min),
            time_ms: *time,
            loss_ms: time - fastest,
            brake_m: corner.brake_point(g).map(|m| m * length),
            throttle_m: corner.throttle_point(g).map(|m| m * length),
        })
        .collect();

    let mut phases = Vec::new();
    let mut measures = Vec::new();
    for (phase, start, end) in corner.phases() {
        let per_lap: Vec<Option<f32>> = grids
            .iter()
            .map(|g| steering?.excess(g, start, end))
            .collect();
        phases.push(PhaseReport {
            phase,
            start,
            end,
            excess: mean(per_lap.iter().flatten()),
        });
        measures.push((phase, per_lap));
    }
    CornerReport {
        loss_ms: mean(passes.iter().map(|p| &p.loss_ms)).unwrap_or(0.0),
        defect: balance::find_defect(&measures, grids.len()),
        corner,
        passes,
        phases,
        slips: Vec::new(),
    }
}

fn balance_rows(corners: &[CornerReport]) -> Vec<BalanceRow> {
    let row = |kind, phase, keep: &dyn Fn(f32) -> bool| {
        let values: Vec<f32> = corners
            .iter()
            .filter(|c| keep(mean(c.passes.iter().map(|p| &p.min_speed)).unwrap_or(0.0)))
            .flat_map(|c| &c.phases)
            .filter(|p| p.phase == phase)
            .filter_map(|p| p.excess)
            .collect();
        BalanceRow {
            kind,
            excess: mean(&values),
        }
    };
    vec![
        row(BalanceKind::Slow, Phase::Middle, &|v| v < SLOW_BELOW),
        row(BalanceKind::Medium, Phase::Middle, &|v| {
            (SLOW_BELOW..=FAST_ABOVE).contains(&v)
        }),
        row(BalanceKind::Fast, Phase::Middle, &|v| v > FAST_ABOVE),
        row(BalanceKind::Entry, Phase::Entry, &|_| true),
        row(BalanceKind::Exit, Phase::Exit, &|_| true),
    ]
}

/// AC1 ne donne pas une usure mais un état du pneu : autour de 99 neuf, il
/// monte vers 100 pendant la chauffe, puis baisse. On ne compte que la baisse.
fn worn(grids: &[&Grid], life: impl Fn(&stintlab_core::Sample) -> f32) -> Option<f32> {
    let values = || grids.iter().flat_map(|g| g.samples()).map(&life);
    let best = values().fold(0.0, f32::max);
    let last = values().last()?;
    (best > 0.0).then_some(best - last)
}

fn tyre_report(grids: &[&Grid], wheel: usize) -> TyreReport {
    let all = || grids.iter().flat_map(|g| g.samples());
    let average = |channel: fn(&stintlab_core::Sample) -> [f32; 4]| {
        let (sum, count) = all().fold((0.0f64, 0u32), |(s, n), x| {
            (s + f64::from(channel(x)[wheel]), n + 1)
        });
        (sum / f64::from(count.max(1))) as f32
    };
    let pressures = |s: &stintlab_core::Sample| {
        [s.pressure_fl, s.pressure_fr, s.pressure_rl, s.pressure_rr][wheel]
    };
    let lap_mean =
        |g: &Grid| mean(&g.samples().iter().map(pressures).collect::<Vec<_>>()).unwrap_or(0.0);
    let rising = match grids {
        [.., before, last] => Some(lap_mean(last) - lap_mean(before)),
        _ => None,
    };
    TyreReport {
        rising,
        pressure: average(|s| [s.pressure_fl, s.pressure_fr, s.pressure_rl, s.pressure_rr]),
        core: average(|s| [s.core_fl, s.core_fr, s.core_rl, s.core_rr]),
        inner: average(|s| [s.inner_fl, s.inner_fr, s.inner_rl, s.inner_rr]),
        middle: average(|s| [s.middle_fl, s.middle_fr, s.middle_rl, s.middle_rr]),
        outer: average(|s| [s.outer_fl, s.outer_fr, s.outer_rl, s.outer_rr]),
        worn: worn(grids, |s| {
            [s.life_fl, s.life_fr, s.life_rl, s.life_rr][wheel]
        }),
    }
}

fn trace(lap: &Lap, grid: &Grid) -> LapTrace {
    let pick = |f: fn(&stintlab_core::Sample) -> f32| grid.samples().iter().map(f).collect();
    LapTrace {
        number: lap.number,
        time_ms: lap.time_ms,
        time: pick(|s| s.time_ms),
        speed: pick(|s| s.speed),
        gas: pick(|s| s.gas),
        brake: pick(|s| s.brake),
        steer: pick(|s| s.steer),
        gear: pick(|s| s.gear.round()),
        rpm: pick(|s| s.rpm),
        g_lat: pick(|s| s.g_lat),
        off: excursions(lap),
    }
}

fn excursions(lap: &Lap) -> Vec<Excursion> {
    let mut found: Vec<Excursion> = Vec::new();
    let mut last_ms = 0.0;
    let out = |s: &&stintlab_core::Sample| s.tyres_out.round() as u32 > MAX_TYRES_OUT;
    for s in lap.samples.iter().filter(out) {
        match found.last_mut() {
            Some(e) if s.time_ms - last_ms < SAME_EXCURSION => e.to = s.pos,
            _ => found.push(Excursion {
                from: s.pos,
                to: s.pos,
            }),
        }
        last_ms = s.time_ms;
    }
    found
}

fn mean<'a>(values: impl IntoIterator<Item = &'a f32>) -> Option<f32> {
    let (sum, count) = values
        .into_iter()
        .fold((0.0, 0), |(s, n), v| (s + v, n + 1));
    (count > 0).then(|| sum / count as f32)
}

#[cfg(test)]
mod tests;

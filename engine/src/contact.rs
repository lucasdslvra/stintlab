//! Voiture qui talonne : le châssis touche le sol, ou une suspension arrive au
//! bout de sa course.

use crate::wheels::longest;
use crate::Corner;
use serde::Serialize;
use stintlab_core::setup::Axle;
use stintlab_core::{Lap, Sample};

/// Hauteur de caisse à partir de laquelle le châssis frotte, en mètres.
const TOUCHING: f32 = 0.0005;
/// Une hauteur normale plus petite que ça n'est pas une vraie mesure.
const REAL_HEIGHT: f32 = 0.01;
/// Part de la course maxi à partir de laquelle la suspension est en butée.
const END: f32 = 0.98;
/// Certains mods annoncent une course maxi fausse : la roue la dépasse.
const BROKEN: f32 = 1.05;
/// En course normale, une roue est loin de sa butée.
const RESTING: f32 = 0.9;
/// Plus court, c'est un vibreur ou une bosse. En ms.
const MIN_MS: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactKind {
    /// Le châssis frotte par terre.
    Floor,
    /// La suspension est au bout de sa course.
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Contact {
    pub kind: ContactKind,
    pub axle: Axle,
    /// Numéro du virage, `None` en dehors des virages.
    pub corner: Option<u32>,
    /// Nombre de tours touchés.
    pub laps: usize,
    /// Durée moyenne dans les tours touchés, en ms.
    pub ms: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Contacts {
    /// Faux si la mesure manque ou n'est pas crédible sur cette voiture : on ne
    /// sait pas, ce qui n'est pas « tout va bien ».
    pub floor_known: bool,
    pub stop_known: bool,
    pub found: Vec<Contact>,
}

type Read = fn(&Sample) -> f32;
const HEIGHTS: [Read; 2] = [|s| s.ride_front, |s| s.ride_rear];
/// Débattement et course maxi de chaque roue.
const WHEELS: [(Read, Read); 4] = [
    (|s| s.travel_fl, |s| s.stop_fl),
    (|s| s.travel_fr, |s| s.stop_fr),
    (|s| s.travel_rl, |s| s.stop_rl),
    (|s| s.travel_rr, |s| s.stop_rr),
];

pub fn contacts(laps: &[&Lap], corners: &[&Corner]) -> Contacts {
    let floor_known = HEIGHTS
        .iter()
        .all(|h| median(laps, h).is_some_and(|m| m > REAL_HEIGHT));
    let stop_known = WHEELS.iter().all(|(travel, stop)| {
        let share = |s: &Sample| travel(s) / stop(s);
        let mut all = laps.iter().flat_map(|l| &l.samples);
        all.all(|s| stop(s) > 0.0 && share(s) < BROKEN)
            && median(laps, &share).is_some_and(|m| m < RESTING)
    });

    let mut found = Vec::new();
    for (i, axle) in [Axle::Front, Axle::Rear].into_iter().enumerate() {
        if floor_known {
            let hit = |s: &Sample| HEIGHTS[i](s) <= TOUCHING;
            found.extend(places(laps, corners, ContactKind::Floor, axle, &hit));
        }
        if stop_known {
            let ends = &WHEELS[2 * i..2 * i + 2];
            let hit = |s: &Sample| ends.iter().any(|(t, stop)| t(s) >= END * stop(s));
            found.extend(places(laps, corners, ContactKind::Stop, axle, &hit));
        }
    }
    Contacts {
        floor_known,
        stop_known,
        found,
    }
}

/// Où cela arrive : virage par virage, puis en dehors des virages.
fn places(
    laps: &[&Lap],
    corners: &[&Corner],
    kind: ContactKind,
    axle: Axle,
    hit: &dyn Fn(&Sample) -> bool,
) -> Vec<Contact> {
    let spot = |corner: Option<&Corner>| {
        let here = |s: &Sample| match corner {
            Some(c) => c.contains(s.pos),
            None => !corners.iter().any(|c| c.contains(s.pos)),
        };
        let times: Vec<f32> = laps
            .iter()
            .map(|l| longest(l, |s| s.speed > 30.0 && hit(s) && here(s)))
            .filter(|ms| *ms >= MIN_MS)
            .collect();
        Some(Contact {
            kind,
            axle,
            corner: corner.map(|c| c.number),
            laps: times.len(),
            ms: crate::mean(&times)?,
        })
    };
    let all = corners.iter().map(|c| Some(*c)).chain([None]);
    all.filter_map(spot).collect()
}

fn median(laps: &[&Lap], read: &dyn Fn(&Sample) -> f32) -> Option<f32> {
    let mut values: Vec<f32> = laps
        .iter()
        .flat_map(|l| &l.samples)
        .map(read)
        .filter(|v| v.is_finite())
        .collect();
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

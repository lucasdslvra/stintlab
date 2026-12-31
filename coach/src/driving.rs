//! Le pilotage, virage par virage : le pilote est comparé à ses propres
//! meilleurs passages, jamais à un temps théorique.

use stintlab_core::setup::Axle;
use stintlab_core::{Lap, LapStatus, Section};
use stintlab_engine::{
    Behaviour, Confidence, ContactKind, Corner, CornerReport, Origin, Pass, Phase, TopGear,
};

/// Tours valides avant la première remarque.
pub const MIN_LAPS: usize = 3;
/// Tours gardés : assez pour une habitude, assez peu pour suivre les progrès.
pub const KEPT_LAPS: usize = 8;
/// Perte au dernier passage à partir de laquelle on en parle, en ms.
const COSTLY: f32 = 100.0;
/// Perte moyenne qui fait d'un virage une priorité, en ms.
const PRIORITY: f32 = 150.0;
/// Écarts qui valent une phrase, en mètres et en km/h.
const BRAKE_M: f32 = 5.0;
const LATE_BRAKE_M: f32 = 8.0;
const UNSTEADY_M: f32 = 10.0;
const THROTTLE_M: f32 = 8.0;
const SPEED_KMH: f32 = 2.0;
/// Avance d'un vrai meilleur passage sur les précédents, en ms.
const PROGRESS: f32 = 30.0;
/// Un défaut de la voiture se répète au moins sur cette part des tours.
const REPEATED: f32 = 0.6;
/// Poids d'une remarque qui ne se mesure pas en temps perdu.
const PLAIN: f32 = 80.0;

/// Un virage, tel qu'on en parle. Le numéro peut changer d'une analyse à
/// l'autre, le point de corde non.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// « au virage 7 » ou « à Casanova ».
    pub at: String,
    /// « Virage 7 » ou « Casanova ».
    pub name: String,
    pub apex: f32,
    pub start: f32,
    pub end: f32,
}

impl Place {
    pub fn new(corner: &Corner) -> Self {
        let number = match &corner.name {
            Some(name) => name.strip_prefix("Virage ").map(str::to_string),
            None => Some(corner.number.to_string()),
        };
        let (at, name) = match (number, &corner.name) {
            (None, Some(name)) => (format!("à {name}"), name.clone()),
            (n, _) => {
                let n = n.unwrap_or_default();
                (format!("au virage {n}"), format!("Virage {n}"))
            }
        };
        Place {
            at,
            name,
            apex: corner.apex,
            start: corner.start(),
            end: corner.end(),
        }
    }

    pub fn contains(&self, pos: f32) -> bool {
        (-1..=1).any(|turn| (self.start..self.end).contains(&(pos + turn as f32)))
    }

    pub fn same(&self, other: &Place) -> bool {
        let gap = (self.apex - other.apex).rem_euclid(1.0);
        gap.min(1.0 - gap) < 0.01
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub id: &'static str,
    pub values: Vec<String>,
    /// `None` : la remarque vaut pour tout le tour.
    pub place: Option<Place>,
    /// Ce qu'on ajoute derrière : la voiture ou le pilote.
    pub then: Option<&'static str>,
    /// Pour dire la plus utile, à peu près en ms perdues.
    pub weight: f32,
}

#[derive(Debug, Default)]
pub struct Driving {
    pub places: Vec<Place>,
    /// La plus utile d'abord.
    pub findings: Vec<Finding>,
    /// Virages où le dernier passage est le meilleur.
    pub improved: Vec<Place>,
    /// Ce que chaque virage coûte en moyenne, en ms, le pire d'abord.
    pub losses: Option<Vec<(Place, f32)>>,
}

/// `pace` est faux en course : le trafic explique alors les temps perdus.
pub fn drive(
    laps: &[impl AsRef<Lap>],
    sections: &[Section],
    max_rpm: u32,
    pace: bool,
) -> Option<Driving> {
    let valid = || laps.iter().map(|l| (l.as_ref(), LapStatus::Valid));
    let analysis = stintlab_engine::analyse(valid(), sections)?;
    let count = analysis.laps.len();
    let mut out = Driving {
        places: analysis
            .corners
            .iter()
            .map(|c| Place::new(&c.corner))
            .collect(),
        ..Default::default()
    };
    if count < MIN_LAPS {
        return Some(out);
    }
    let lost = analysis.corners.iter().map(|c| c.loss_ms);
    let mut losses: Vec<_> = out.places.iter().cloned().zip(lost).collect();
    losses.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.losses = Some(losses);

    for (c, place) in analysis.corners.iter().zip(&out.places) {
        let found = behaviour(c, place).or_else(|| {
            // Un défaut de la voiture n'est pas une faute du pilote.
            let car = c.defect.is_some_and(|d| d.origin == Origin::Setup);
            (pace && !car).then(|| habit(&c.passes, place)).flatten()
        });
        out.findings.extend(found);
        if pace && improved(&c.passes) {
            out.improved.push(place.clone());
        }
    }
    if pace {
        out.findings.extend(priority(&analysis.corners, &out));
    }

    let stop = analysis.contacts.found.iter().find(|c| {
        let enough = c.laps >= MIN_LAPS && c.laps as f32 >= REPEATED * count as f32;
        c.kind == ContactKind::Stop && enough && c.corner.is_some()
    });
    if let Some(c) = stop {
        let corner = analysis
            .corners
            .iter()
            .position(|r| Some(r.corner.number) == c.corner);
        out.findings.extend(corner.map(|i| Finding {
            id: "B9",
            values: vec![axle(c.axle).into(), out.places[i].at.clone()],
            place: Some(out.places[i].clone()),
            then: None,
            weight: PLAIN,
        }));
    }
    let top = stintlab_engine::gearing(valid(), max_rpm).and_then(|g| g.top);
    if top == Some(TopGear::TooShort) {
        out.findings.push(Finding {
            id: "V14",
            values: Vec::new(),
            place: None,
            then: None,
            weight: PLAIN,
        });
    }
    out.findings.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    Some(out)
}

pub fn axle(axle: Axle) -> &'static str {
    match axle {
        Axle::Front => "avant",
        Axle::Rear => "arrière",
    }
}

/// La voiture glisse au même endroit, sur assez de tours pour en être sûr.
fn behaviour(c: &CornerReport, place: &Place) -> Option<Finding> {
    let d = c
        .defect
        .filter(|d| d.laps >= MIN_LAPS && d.confidence != Confidence::Low)?;
    let id = match (d.behaviour, d.phase) {
        (Behaviour::Understeer, Phase::Entry) => "B1",
        (Behaviour::Understeer, Phase::Middle) => "B2",
        (Behaviour::Understeer, Phase::Exit) => "B3",
        (Behaviour::Oversteer, Phase::Braking) => "B4",
        (Behaviour::Oversteer, Phase::Exit) => "B5",
        _ => return None,
    };
    Some(Finding {
        id,
        values: vec![place.at.clone()],
        place: Some(place.clone()),
        then: match d.origin {
            Origin::Setup => Some("B6"),
            Origin::Driver => Some("B7"),
            Origin::Unknown => None,
        },
        weight: PLAIN.max(c.loss_ms),
    })
}

/// Ce que le pilote fait autrement que sur son meilleur passage. Il faut que
/// ce soit vrai au dernier tour et à l'un des deux d'avant.
fn habit(passes: &[Pass], place: &Place) -> Option<Finding> {
    let best = passes
        .iter()
        .min_by(|a, b| a.time_ms.total_cmp(&b.time_ms))?;
    let recent = &passes[passes.len().saturating_sub(3)..];
    let last = recent.last()?;
    if last.loss_ms < COSTLY {
        return None;
    }
    let twice = |by: &dyn Fn(&Pass) -> Option<f32>, least: f32| -> Option<f32> {
        let over = |p: &&Pass| p.loss_ms > 0.0 && by(p).is_some_and(|v| v >= least);
        let many = recent.iter().filter(over).count() >= 2;
        by(last).filter(|v| *v >= least && many)
    };
    let brake = |p: &Pass| Some(p.brake_m? - best.brake_m?);
    let early = twice(&brake, BRAKE_M);
    let late = twice(&|p| brake(p).map(|m| -m), LATE_BRAKE_M);
    let slow = twice(&|p| Some(best.min_speed - p.min_speed), SPEED_KMH);
    let gas = twice(&|p| Some(p.throttle_m? - best.throttle_m?), THROTTLE_M);
    let points: Vec<f32> = recent.iter().filter_map(|p| p.brake_m).collect();
    let spread = points.iter().copied().fold(f32::MIN, f32::max)
        - points.iter().copied().fold(f32::MAX, f32::min);

    let name = || place.name.clone();
    let round = |v: f32| format!("{v:.0}");
    let (id, values) = if let Some(m) = early {
        ("V7", vec![name(), round(m)])
    } else if late.is_some() {
        ("V8", vec![name()])
    } else if let Some(v) = slow {
        ("V10", vec![name(), round(v)])
    } else if gas.is_some() {
        ("V11", vec![name()])
    } else if points.len() >= MIN_LAPS && spread >= UNSTEADY_M {
        ("V9", vec![place.at.clone(), round(spread)])
    } else {
        return None;
    };
    Some(Finding {
        id,
        values,
        place: Some(place.clone()),
        then: None,
        weight: last.loss_ms,
    })
}

fn improved(passes: &[Pass]) -> bool {
    let Some((last, before)) = passes.split_last() else {
        return false;
    };
    let best = before.iter().map(|p| p.time_ms).fold(f32::MAX, f32::min);
    last.time_ms <= best - PROGRESS
}

/// Le virage qui coûte nettement plus que les autres, si rien ne l'explique.
fn priority(corners: &[CornerReport], known: &Driving) -> Option<Finding> {
    let mut order: Vec<usize> = (0..corners.len()).collect();
    order.sort_by(|a, b| corners[*b].loss_ms.total_cmp(&corners[*a].loss_ms));
    let loss = |i: usize| order.get(i).map_or(0.0, |i| corners[*i].loss_ms);
    if loss(0) < PRIORITY || loss(0) < 1.5 * loss(1) {
        return None;
    }
    let place = &known.places[order[0]];
    let explained = |f: &Finding| f.place.as_ref().is_some_and(|p| p.same(place));
    (!known.findings.iter().any(explained)).then(|| Finding {
        id: "V17",
        values: vec![place.at.clone()],
        place: Some(place.clone()),
        then: None,
        weight: loss(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place {
            at: "au virage 7".into(),
            name: "Virage 7".into(),
            apex: 0.5,
            start: 0.45,
            end: 0.55,
        }
    }

    /// (temps, freinage, remise des gaz, vitesse mini)
    fn passes(rows: &[(f32, f32, f32, f32)]) -> Vec<Pass> {
        let best = rows.iter().map(|r| r.0).fold(f32::MAX, f32::min);
        let pass = |r: &(f32, f32, f32, f32)| Pass {
            time_ms: r.0,
            loss_ms: r.0 - best,
            brake_m: Some(r.1),
            throttle_m: Some(r.2),
            min_speed: r.3,
        };
        rows.iter().map(pass).collect()
    }

    fn told(rows: &[(f32, f32, f32, f32)]) -> Option<&'static str> {
        habit(&passes(rows), &place()).map(|f| f.id)
    }

    #[test]
    fn nomme_l_habitude_qui_coute() {
        let best = (5_000.0, 80.0, 10.0, 100.0);
        assert_eq!(
            told(&[
                best,
                (5_150.0, 88.0, 10.0, 97.0),
                (5_200.0, 89.0, 10.0, 97.0)
            ]),
            Some("V7")
        );
        assert_eq!(
            told(&[
                best,
                (5_150.0, 70.0, 10.0, 97.0),
                (5_200.0, 70.0, 10.0, 97.0)
            ]),
            Some("V8")
        );
        assert_eq!(
            told(&[
                best,
                (5_150.0, 80.0, 10.0, 96.0),
                (5_200.0, 81.0, 10.0, 96.0)
            ]),
            Some("V10")
        );
        assert_eq!(
            told(&[
                best,
                (5_150.0, 80.0, 20.0, 100.0),
                (5_200.0, 81.0, 20.0, 100.0)
            ]),
            Some("V11")
        );
        assert_eq!(
            told(&[
                best,
                (5_150.0, 86.0, 10.0, 100.0),
                (5_200.0, 76.0, 10.0, 100.0)
            ]),
            Some("V9")
        );
    }

    #[test]
    fn une_seule_fois_n_est_pas_une_habitude() {
        let best = (5_000.0, 80.0, 10.0, 100.0);
        assert_eq!(
            told(&[
                best,
                (5_020.0, 81.0, 10.0, 100.0),
                (5_300.0, 88.0, 10.0, 90.0)
            ]),
            None
        );
        assert_eq!(
            told(&[
                best,
                (5_050.0, 88.0, 10.0, 96.0),
                (5_060.0, 88.0, 10.0, 96.0)
            ]),
            None,
            "ça ne coûte rien"
        );
    }

    #[test]
    fn reconnait_un_meilleur_passage() {
        let row = |t| (t, 80.0, 10.0, 100.0);
        assert!(improved(&passes(&[
            row(5_100.0),
            row(5_050.0),
            row(5_000.0)
        ])));
        assert!(!improved(&passes(&[
            row(5_100.0),
            row(5_010.0),
            row(5_000.0)
        ])));
    }
}

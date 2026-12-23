//! Des conseils à partir de règles de réglage connues, pesées par ce que
//! l'analyse a mesuré. Pas d'intelligence artificielle : chaque conseil
//! s'explique par une règle et des virages.

use crate::{mean, Analysis, Behaviour, Confidence, Origin, Phase};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use stintlab_core::setup::{Axle, Kind, Setting, Setup};
use stintlab_core::Feeling;

/// Un réglage et le sens dans lequel on le bouge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Move {
    pub kind: Kind,
    pub axle: Option<Axle>,
    pub up: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub id: String,
    pub from: i32,
    pub to: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Reason {
    /// La voiture glisse dans les virages cités.
    Slide { behaviour: Behaviour, phase: Phase },
    /// Pression moyenne à chaud, et celle qui donne le plus d'adhérence.
    Pressure { hot: f32, ideal: f32 },
    /// Écart moyen entre l'intérieur et l'extérieur des pneus, en °C.
    Camber { spread: f32 },
    /// Le pilote l'a senti, la mesure ne le voit pas.
    Feeling { feeling: Feeling },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Advice {
    #[serde(rename = "move")]
    pub step: Move,
    pub reason: Reason,
    /// Numéros des virages visés.
    pub corners: Vec<u32>,
    pub changes: Vec<Change>,
    /// Poids du conseil, seulement pour les classer.
    pub score: f32,
    /// Déjà essayé sans succès sur cette voiture et ce circuit.
    pub tried: bool,
}

/// Vitesse mini à partir de laquelle l'aéro compte, en km/h.
const AERO_SPEED: f32 = 150.0;
/// Écart de pression qui ne vaut pas un changement, en psi.
const PRESSURE_TOLERANCE: f32 = 0.7;
/// Un psi à froid en donne un peu plus d'un à chaud.
const HOT_PER_COLD: f32 = 1.1;
/// Écart de température normal entre l'intérieur et l'extérieur, en °C.
const CAMBER_SPREAD: std::ops::RangeInclusive<f32> = 3.0..=15.0;
/// Un changement vise cette part de la plage du réglage.
const STEP_SHARE: f32 = 0.08;

const FRONT: Option<Axle> = Some(Axle::Front);
const REAR: Option<Axle> = Some(Axle::Rear);

type Rule = (Kind, Option<Axle>, bool, f32);

/// Les remèdes à un défaut, du plus sûr au moins sûr.
fn remedies(behaviour: Behaviour, phase: Phase, fast: bool) -> Vec<Rule> {
    use Kind::*;
    let mut rules: Vec<Rule> = match (behaviour, phase) {
        (Behaviour::Understeer, Phase::Braking) => vec![
            (BrakeBias, None, false, 1.0),
            (DiffCoast, None, false, 0.7),
            (Spring, FRONT, true, 0.4),
        ],
        (Behaviour::Understeer, Phase::Entry) => vec![
            (AntiRoll, FRONT, false, 1.0),
            (DiffCoast, None, false, 0.8),
            (BrakeBias, None, false, 0.6),
            (SlowBump, FRONT, false, 0.5),
        ],
        (Behaviour::Understeer, Phase::Middle) => vec![
            (AntiRoll, FRONT, false, 1.0),
            (AntiRoll, REAR, true, 0.7),
            (Spring, FRONT, false, 0.6),
        ],
        (Behaviour::Understeer, Phase::Exit) => vec![
            (DiffPower, None, false, 0.9),
            (AntiRoll, FRONT, false, 0.8),
            (SlowRebound, FRONT, true, 0.5),
            (AntiRoll, REAR, true, 0.5),
        ],
        (Behaviour::Oversteer, Phase::Braking) => vec![
            (BrakeBias, None, true, 1.0),
            (DiffCoast, None, true, 0.8),
            (SlowRebound, REAR, false, 0.4),
        ],
        (Behaviour::Oversteer, Phase::Entry) => vec![
            (DiffCoast, None, true, 0.9),
            (AntiRoll, REAR, false, 0.8),
            (BrakeBias, None, true, 0.7),
            (SlowRebound, REAR, false, 0.5),
        ],
        (Behaviour::Oversteer, Phase::Middle) => vec![
            (AntiRoll, REAR, false, 1.0),
            (AntiRoll, FRONT, true, 0.7),
            (Spring, REAR, false, 0.6),
        ],
        (Behaviour::Oversteer, Phase::Exit) => vec![
            (AntiRoll, REAR, false, 0.9),
            (DiffPower, None, false, 0.8),
            (Spring, REAR, false, 0.6),
            (SlowBump, REAR, false, 0.4),
        ],
    };
    if fast && phase != Phase::Braking {
        // À haute vitesse, l'appui des ailerons passe avant la suspension.
        for rule in &mut rules {
            rule.3 *= 0.6;
        }
        rules.extend(match behaviour {
            Behaviour::Understeer => [(Wing, FRONT, true, 1.0), (Wing, REAR, false, 0.8)],
            Behaviour::Oversteer => [(Wing, REAR, true, 1.0), (Wing, FRONT, false, 0.7)],
        });
    }
    rules
}

/// Ce que le ressenti ajoute ou retire à une mesure.
fn agreement(behaviour: Behaviour, feeling: Option<Feeling>) -> f32 {
    match (behaviour, feeling) {
        (Behaviour::Understeer, Some(Feeling::FrontSlides))
        | (Behaviour::Oversteer, Some(Feeling::RearSlides)) => 1.4,
        (Behaviour::Understeer, Some(Feeling::RearSlides))
        | (Behaviour::Oversteer, Some(Feeling::FrontSlides)) => 0.4,
        (_, Some(Feeling::Nothing)) => 0.6,
        _ => 1.0,
    }
}

/// Les voix pour et contre un réglage, avant d'en faire un conseil.
#[derive(Default)]
struct Tally {
    /// Positif pour monter la valeur, négatif pour la baisser.
    votes: f32,
    voices: Vec<(f32, Reason, Option<u32>)>,
}

#[derive(Default)]
struct Votes(BTreeMap<(String, u8), (Kind, Option<Axle>, Tally)>);

impl Votes {
    fn add(&mut self, (kind, axle, up, weight): Rule, score: f32, why: Reason, at: Option<u32>) {
        let place = match axle {
            None => 0,
            Some(Axle::Front) => 1,
            Some(Axle::Rear) => 2,
        };
        let entry = self
            .0
            .entry((format!("{kind:?}"), place))
            .or_insert_with(|| (kind, axle, Tally::default()));
        let vote = if up { score * weight } else { -score * weight };
        entry.2.votes += vote;
        entry.2.voices.push((vote, why, at));
    }
}

/// Classe les réglages qui ont une chance d'aider, le meilleur d'abord.
pub fn advise(
    analysis: &Analysis,
    feelings: &HashMap<u32, Feeling>,
    setup: &Setup,
    tried: &[Move],
) -> Vec<Advice> {
    let mut votes = Votes::default();
    for c in &analysis.corners {
        let number = c.corner.number;
        let feeling = feelings.get(&number).copied();
        let speed = mean(c.passes.iter().map(|p| &p.min_speed)).unwrap_or(0.0);
        let fast = speed > AERO_SPEED;
        let defect = c.defect.filter(|d| d.origin == Origin::Setup);
        if let Some(d) = defect {
            let sure = match d.confidence {
                Confidence::Low => 0.6,
                Confidence::Medium => 0.85,
                Confidence::High => 1.0,
            };
            let size = (d.excess.abs() / 0.2).clamp(0.7, 1.5);
            let score = (30.0 + c.loss_ms) * sure * size * agreement(d.behaviour, feeling);
            let why = Reason::Slide {
                behaviour: d.behaviour,
                phase: d.phase,
            };
            for rule in remedies(d.behaviour, d.phase, fast) {
                votes.add(rule, score, why, Some(number));
            }
        }
        if let Some(feeling) = feeling {
            let why = Reason::Feeling { feeling };
            let felt = |behaviour, phase| match defect {
                // La mesure a déjà parlé pour ce virage.
                Some(_) => Vec::new(),
                None => remedies(behaviour, phase, fast),
            };
            let rules = match feeling {
                Feeling::FrontSlides => felt(Behaviour::Understeer, Phase::Middle),
                Feeling::RearSlides => felt(Behaviour::Oversteer, Phase::Exit),
                Feeling::LocksUp => vec![(Kind::BrakePower, None, false, 1.0)],
                Feeling::Spins => vec![(Kind::DiffPower, None, true, 0.8)],
                Feeling::Nothing => Vec::new(),
            };
            for rule in rules {
                votes.add(rule, 25.0, why, Some(number));
            }
        }
    }

    let mut out: Vec<Advice> = votes
        .0
        .into_values()
        .filter_map(|(kind, axle, tally)| {
            let step = Move {
                kind,
                axle,
                up: tally.votes > 0.0,
            };
            let mut voices: Vec<_> = tally
                .voices
                .into_iter()
                .filter(|(vote, ..)| (*vote > 0.0) == step.up)
                .collect();
            voices.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
            let changes = changes(setup, step, None)?;
            let (_, reason, _) = *voices.first()?;
            let mut corners: Vec<u32> = voices.iter().filter_map(|v| v.2).collect();
            corners.sort_unstable();
            corners.dedup();
            Some(Advice {
                step,
                reason,
                corners,
                changes,
                score: tally.votes.abs(),
                tried: false,
            })
        })
        // Des remèdes qui s'annulent ne valent pas un essai.
        .filter(|a| a.score > 5.0)
        .collect();
    out.extend(tyre_advice(analysis, setup));
    for a in &mut out {
        a.tried = tried.contains(&a.step);
    }
    out.sort_by(|a, b| a.tried.cmp(&b.tried).then(b.score.total_cmp(&a.score)));
    // Deux remèdes au même mal font doublon : le deuxième conseil vise autre
    // chose si possible.
    let other = |a: &Advice| !a.tried && !same_cause(&a.reason, &out[0].reason);
    if let Some(i) = out.iter().position(other) {
        out[1..=i].rotate_right(1);
    }
    out
}

fn same_cause(a: &Reason, b: &Reason) -> bool {
    match (a, b) {
        (Reason::Slide { behaviour: a, .. }, Reason::Slide { behaviour: b, .. }) => a == b,
        _ => a == b,
    }
}

fn tyre_advice(analysis: &Analysis, setup: &Setup) -> Vec<Advice> {
    let mut out = Vec::new();
    for (axle, wheels) in [(Axle::Front, 0..2), (Axle::Rear, 2..4)] {
        let Some(tyres) = analysis.tyres.get(wheels) else {
            continue;
        };
        let sliding = match axle {
            Axle::Front => Behaviour::Understeer,
            Axle::Rear => Behaviour::Oversteer,
        };
        let slides = analysis.corners.iter().any(|c| {
            c.defect
                .is_some_and(|d| d.origin == Origin::Setup && d.behaviour == sliding)
        });
        let mut push = |kind, up, steps, reason, score| {
            let step = Move {
                kind,
                axle: Some(axle),
                up,
            };
            if let Some(changes) = changes(setup, step, Some(steps)) {
                out.push(Advice {
                    step,
                    reason,
                    corners: Vec::new(),
                    changes,
                    score,
                    tried: false,
                });
            }
        };
        if let Some(ideal) = setup.ideal_pressure {
            let ideal = match axle {
                Axle::Front => ideal.front,
                Axle::Rear => ideal.rear,
            };
            let hot = mean(tyres.iter().map(|t| &t.pressure)).unwrap_or(ideal);
            let gap = hot - ideal;
            if hot > 1.0 && gap.abs() >= PRESSURE_TOLERANCE {
                // Un pneu qui glisse déjà gagne le plus à être à la bonne pression.
                let score = gap.abs() * if slides { 70.0 } else { 40.0 };
                let steps = (gap.abs() / HOT_PER_COLD).round().max(1.0) as i32;
                let reason = Reason::Pressure { hot, ideal };
                push(Kind::Pressure, gap < 0.0, steps, reason, score);
            }
        }
        let spread: Vec<f32> = tyres.iter().map(|t| t.inner - t.outer).collect();
        let spread = mean(&spread).unwrap_or(0.0);
        let warm = tyres.iter().all(|t| t.inner > 40.0);
        if warm && !CAMBER_SPREAD.contains(&spread) {
            // Intérieur trop chaud : trop de carrossage négatif, on remonte vers 0.
            let up = spread > *CAMBER_SPREAD.end();
            push(Kind::Camber, up, 3, Reason::Camber { spread }, 25.0);
        }
    }
    out
}

/// Les réglages à bouger, tous ou aucun : une voiture ne se règle pas d'un
/// seul côté.
fn changes(setup: &Setup, step: Move, steps: Option<i32>) -> Option<Vec<Change>> {
    let wheels: Vec<&Setting> = setup
        .settings
        .iter()
        .filter(|s| s.kind == step.kind && (s.axle == step.axle || drives_rear(s)))
        .collect();
    let mut out = Vec::new();
    for s in &wheels {
        let steps = match steps {
            // La pression et le carrossage se comptent dans l'unité du fichier.
            Some(n) => (n / s.step()).max(1),
            None => usual_steps(s)?,
        };
        out.push(Change {
            id: s.id.clone(),
            from: s.value,
            to: s.moved(if step.up { steps } else { -steps })?,
        });
    }
    (!out.is_empty()).then_some(out)
}

/// Sur une quatre roues motrices, les règles visent le différentiel arrière.
fn drives_rear(s: &Setting) -> bool {
    matches!(s.kind, Kind::DiffPower | Kind::DiffCoast) && s.axle == REAR
}

/// Nombre de crans d'un changement franc mais raisonnable. `None` si on ne
/// sait pas ce que vaut un cran.
fn usual_steps(s: &Setting) -> Option<i32> {
    let Some(range) = s.range else {
        let known = match s.kind {
            Kind::BrakeBias | Kind::BrakePower => true,
            // Peu de valeurs : ce sont des clics.
            Kind::AntiRoll | Kind::Wing => (0..=20).contains(&s.value),
            _ => false,
        };
        return known.then_some(1);
    };
    let span = (range.max - range.min) as f32 / s.step() as f32;
    let steps = (span * STEP_SHARE).round().max(1.0) as i32;
    Some(match s.kind {
        Kind::BrakeBias => steps.min(2),
        _ => steps,
    })
}

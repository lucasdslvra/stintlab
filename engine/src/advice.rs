//! Des conseils à partir de règles de réglage connues, pesées par ce que
//! l'analyse a mesuré. Pas d'intelligence artificielle : chaque conseil
//! s'explique par une règle et des virages.

use crate::balance::MIN_LAPS;
use crate::{
    mean, Analysis, Behaviour, Confidence, Contact, ContactKind, Origin, Phase, Slip, SlipKind,
};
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
    /// Des roues bloquent ou patinent dans les virages cités.
    Slip { kind: SlipKind, axle: Axle },
    /// Le châssis touche le sol ou une suspension arrive en butée. Sans virage
    /// cité, cela arrive en ligne droite.
    Contact { kind: ContactKind, axle: Axle },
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
    /// Vide si les limites de la voiture sont inconnues : le pilote fait alors
    /// le changement dans le jeu, qui les connaît.
    pub changes: Vec<Change>,
    /// À quel point les mesures soutiennent ce conseil.
    pub confidence: Confidence,
    /// Poids du conseil, seulement pour les classer.
    pub score: f32,
    /// Déjà essayé sans succès sur cette voiture et ce circuit.
    pub tried: bool,
}

/// Vitesse mini à partir de laquelle l'aéro compte, en km/h.
const AERO_SPEED: f32 = 150.0;
/// Écart de pression qui ne vaut pas un changement, en psi.
const PRESSURE_TOLERANCE: f32 = 0.7;
/// Écart de température normal entre l'intérieur et l'extérieur, en °C.
const CAMBER_SPREAD: std::ops::RangeInclusive<f32> = 3.0..=15.0;
/// Un changement vise cette part de la plage du réglage.
const STEP_SHARE: f32 = 0.08;

const FRONT: Option<Axle> = Some(Axle::Front);
const REAR: Option<Axle> = Some(Axle::Rear);

/// Poids à partir duquel un remède est le plus direct contre un défaut. Les
/// autres peuvent aider, mais on n'en est jamais sûr.
const DIRECT: f32 = 0.9;
/// Écart entre les tours, en part du chrono, au-delà duquel les mesures
/// deviennent moins sûres.
const REGULAR: f32 = 0.012;

/// Numéro qui remplace celui du virage en ligne droite.
const STRAIGHT: u32 = 0;
/// Au-delà, d'un tour à l'autre, un pneu n'a pas fini de chauffer. En psi.
const STEADY_PSI: f32 = 0.5;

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

/// Les remèdes à des roues qui bloquent ou qui patinent.
fn slip_remedies(slip: &Slip) -> Vec<Rule> {
    use Kind::*;
    match (slip.kind, slip.axle) {
        (SlipKind::Lock, Axle::Front) => {
            vec![
                (BrakeBias, None, false, 1.0),
                (BrakePower, None, false, 0.7),
            ]
        }
        (SlipKind::Lock, Axle::Rear) => {
            vec![(BrakeBias, None, true, 1.0), (DiffCoast, None, true, 0.5)]
        }
        (SlipKind::Spin, axle) => {
            let mut rules = vec![(Spring, Some(axle), false, 0.4)];
            // Fermer le différentiel aide une roue seule, pas les deux.
            if !slip.both {
                rules.push((DiffPower, None, true, 0.8));
            }
            rules
        }
    }
}

/// Les remèdes à une voiture qui talonne.
fn contact_remedies(c: &Contact) -> [Rule; 2] {
    let (height, spring) = match c.kind {
        ContactKind::Floor => (1.0, 0.6),
        // Des ressorts plus fermes prennent moins de course.
        ContactKind::Stop => (0.6, 0.9),
    };
    [
        (Kind::RideHeight, Some(c.axle), true, height),
        (Kind::Spring, Some(c.axle), true, spring),
    ]
}

/// Un défaut isolé vient du pilote ou d'un vibreur.
fn repeats(laps: usize, analysis: &Analysis) -> bool {
    laps >= MIN_LAPS && laps as f32 >= 0.6 * analysis.laps.len() as f32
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
    voices: Vec<Voice>,
}

struct Voice {
    vote: f32,
    why: Why,
}

#[derive(Clone, Copy)]
struct Why {
    reason: Reason,
    corner: u32,
    confidence: Confidence,
}

#[derive(Default)]
struct Votes(BTreeMap<(String, u8), (Kind, Option<Axle>, Tally)>);

impl Votes {
    fn add(&mut self, (kind, axle, up, weight): Rule, score: f32, why: Why) {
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
        let why = Why {
            confidence: if weight < DIRECT {
                lower(why.confidence)
            } else {
                why.confidence
            },
            ..why
        };
        entry.2.votes += vote;
        entry.2.voices.push(Voice { vote, why });
    }
}

/// Classe les réglages qui ont une chance d'aider, le meilleur d'abord.
pub fn advise(
    analysis: &Analysis,
    feelings: &HashMap<u32, Feeling>,
    setup: &Setup,
    tried: &[Move],
) -> Vec<Advice> {
    // Sur un ou deux tours, une faute de pilotage passerait pour un défaut.
    if analysis.laps.len() < MIN_LAPS {
        return Vec::new();
    }
    let mut votes = Votes::default();
    let steady = regular(analysis);
    let sure = |c: Confidence| if steady { c } else { lower(c) };
    for c in &analysis.corners {
        let number = c.corner.number;
        let feeling = feelings.get(&number).copied();
        let speed = mean(c.passes.iter().map(|p| &p.min_speed)).unwrap_or(0.0);
        let fast = speed > AERO_SPEED;
        let defect = c.defect.filter(|d| d.origin == Origin::Setup);
        if let Some(d) = defect {
            let weight = match d.confidence {
                Confidence::Low => 0.6,
                Confidence::Medium => 0.85,
                Confidence::High => 1.0,
            };
            let agree = agreement(d.behaviour, feeling);
            let size = (d.excess.abs() / 0.2).clamp(0.7, 1.5);
            let score = (30.0 + c.loss_ms) * weight * size * agree;
            let why = Why {
                reason: Reason::Slide {
                    behaviour: d.behaviour,
                    phase: d.phase,
                },
                corner: number,
                confidence: match agree {
                    a if a < 1.0 => lower(d.confidence),
                    a if a > 1.0 => raise(d.confidence),
                    _ => d.confidence,
                },
            };
            for rule in remedies(d.behaviour, d.phase, fast) {
                votes.add(rule, score, why);
            }
        }
        for slip in &c.slips {
            if !repeats(slip.laps, analysis) {
                continue;
            }
            let why = Why {
                reason: Reason::Slip {
                    kind: slip.kind,
                    axle: slip.axle,
                },
                corner: number,
                confidence: Confidence::Medium,
            };
            let score = 25.0 + (slip.ms / 10.0).min(40.0);
            for rule in slip_remedies(slip) {
                votes.add(rule, score, why);
            }
        }
        if let Some(feeling) = feeling {
            let why = Why {
                reason: Reason::Feeling { feeling },
                corner: number,
                confidence: Confidence::Low,
            };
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
                votes.add(rule, 25.0, why);
            }
        }
    }

    for c in &analysis.contacts.found {
        if !repeats(c.laps, analysis) {
            continue;
        }
        let why = Why {
            reason: Reason::Contact {
                kind: c.kind,
                axle: c.axle,
            },
            corner: c.corner.unwrap_or(STRAIGHT),
            confidence: Confidence::Medium,
        };
        // Un châssis qui frotte fausse tout le reste : ça passe avant le confort.
        let score = 60.0 + (c.ms / 10.0).min(60.0);
        for rule in contact_remedies(c) {
            votes.add(rule, score, why);
        }
    }

    // Assouplir ou abaisser un essieu qui touche déjà aggraverait les choses,
    // même si c'est bon pour l'adhérence.
    let touches = |axle| {
        let hit = |c: &Contact| Some(c.axle) == axle && repeats(c.laps, analysis);
        analysis.contacts.found.iter().any(hit)
    };
    let mut out: Vec<Advice> = votes
        .0
        .into_values()
        .filter_map(|(kind, axle, tally)| {
            let step = Move {
                kind,
                axle,
                up: tally.votes > 0.0,
            };
            if !step.up && matches!(kind, Kind::Spring | Kind::RideHeight) && touches(axle) {
                return None;
            }
            let mut voices: Vec<_> = tally
                .voices
                .into_iter()
                .filter(|v| (v.vote > 0.0) == step.up)
                .collect();
            voices.sort_by(|a, b| b.vote.abs().total_cmp(&a.vote.abs()));
            let changes = changes(setup, step, None)?;
            let first = voices.first()?.why;
            let mut corners: Vec<u32> = voices.iter().map(|v| v.why.corner).collect();
            corners.retain(|c| *c != STRAIGHT);
            corners.sort_unstable();
            corners.dedup();
            Some(Advice {
                step,
                reason: first.reason,
                confidence: sure(first.confidence),
                corners,
                changes,
                score: tally.votes.abs(),
                tried: false,
            })
        })
        // Des remèdes qui s'annulent ne valent pas un essai.
        .filter(|a| a.score > 5.0)
        .collect();
    out.extend(tyre_advice(analysis, setup, sure(Confidence::High)));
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

fn regular(analysis: &Analysis) -> bool {
    let times = || analysis.laps.iter().map(|l| l.time_ms as f32);
    let best = times().fold(f32::INFINITY, f32::min);
    times().fold(0.0, f32::max) - best <= REGULAR * best
}

fn lower(c: Confidence) -> Confidence {
    match c {
        Confidence::High => Confidence::Medium,
        _ => Confidence::Low,
    }
}

fn raise(c: Confidence) -> Confidence {
    match c {
        Confidence::Low => Confidence::Medium,
        _ => Confidence::High,
    }
}

fn same_cause(a: &Reason, b: &Reason) -> bool {
    match (a, b) {
        (Reason::Slide { behaviour: a, .. }, Reason::Slide { behaviour: b, .. }) => a == b,
        _ => a == b,
    }
}

fn tyre_advice(analysis: &Analysis, setup: &Setup, confidence: Confidence) -> Vec<Advice> {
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
                    // La pression idéale vient de la voiture. Le bon écart de
                    // température, lui, n'est qu'un usage courant.
                    confidence: match kind {
                        Kind::Camber => lower(confidence),
                        _ => confidence,
                    },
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
            // Un pneu qui chauffe encore n'a pas atteint sa vraie pression.
            let steady = tyres
                .iter()
                .all(|t| t.rising.unwrap_or(0.0).abs() <= STEADY_PSI);
            if hot > 1.0 && steady && gap.abs() >= PRESSURE_TOLERANCE {
                // Un pneu qui glisse déjà gagne le plus à être à la bonne pression.
                // Dans AC, un psi de moins au stand en fait un de moins à chaud.
                let score = gap.abs() * if slides { 70.0 } else { 40.0 };
                let steps = gap.abs().round().max(1.0) as i32;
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
    if wheels.iter().any(|s| s.range.is_none()) {
        return Some(Vec::new());
    }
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

/// Nombre de crans d'un changement franc mais raisonnable. `None` sans limites.
fn usual_steps(s: &Setting) -> Option<i32> {
    let range = s.range?;
    let span = (range.max - range.min) as f32 / s.step() as f32;
    let steps = (span * STEP_SHARE).round().max(1.0) as i32;
    Some(match s.kind {
        Kind::BrakeBias => steps.min(2),
        _ => steps,
    })
}

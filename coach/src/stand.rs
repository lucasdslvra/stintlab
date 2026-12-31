//! Le bilan et le conseil donnés à l'arrêt au stand. Ils reprennent l'analyse
//! de l'écran Analyser, pour que la voix et l'écran disent la même chose.

use crate::driving::{axle, Place, MIN_LAPS};
use crate::verdict::{Trial, Verdict};
use crate::words::{count, gap, lap_time};
use crate::Phrase;
use stintlab_core::setup::{Axle, Kind};
use stintlab_core::Feeling;
use stintlab_engine::{
    Advice, Analysis, Behaviour, Confidence, ContactKind, Gearing, Move, Origin, Phase, Reason,
    SlipKind, TopGear,
};

/// Perte moyenne par tour, dans un virage, qui vaut d'être dite, en ms.
const COSTLY: f32 = 100.0;
/// Écart entre le meilleur tour et le tour idéal, en ms.
const TO_GAIN: i32 = 200;

/// Ce que montre l'écran pour le stint en cours.
pub struct Debrief<'a> {
    pub analysis: Option<&'a Analysis>,
    /// Le meilleur d'abord. `None` si le setup du stint est inconnu.
    pub advice: Option<&'a [Advice]>,
    pub gearing: Option<&'a Gearing>,
    /// Comparé au setup d'avant, si le pilote en essaie un nouveau.
    pub trial: Option<&'a Trial>,
}

/// Les phrases du bilan, dans l'ordre où il faut les dire.
pub fn debrief(d: &Debrief) -> Vec<Phrase> {
    let Some(a) = d.analysis else {
        return vec![("T2", vec![])];
    };
    let mut out: Vec<Phrase> = Vec::new();
    let times = || a.laps.iter().map(|l| l.time_ms);
    let (n, best) = (a.laps.len(), times().min().unwrap_or(0));
    let mean = times().sum::<i32>() / n.max(1) as i32;
    let laps = count(n as i32, "tour valide", "tours valides");
    if n < MIN_LAPS {
        return vec![("T0", vec![laps, lap_time(best)]), ("T3", vec![])];
    }
    out.push(("T1", vec![laps, lap_time(best), lap_time(mean)]));
    if let Some(trial) = d.trial {
        out.extend(trial.result());
        // Inutile de régler un setup qu'il vaut mieux abandonner.
        if matches!(trial.verdict, Verdict::Worse(_)) {
            return out;
        }
    }
    let worst = a
        .corners
        .iter()
        .max_by(|x, y| x.loss_ms.total_cmp(&y.loss_ms));
    if let Some(c) = worst.filter(|c| c.loss_ms >= COSTLY) {
        out.push(("T4", vec![Place::new(&c.corner).at, gap(c.loss_ms as i32)]));
    }

    let origin = |o| {
        a.corners
            .iter()
            .filter_map(move |c| c.defect.filter(|d| d.origin == o))
    };
    let car = origin(Origin::Setup).count();
    let driver = origin(Origin::Driver).count();
    let advice = d
        .advice
        .into_iter()
        .flatten()
        .find_map(|a| Some((a, phrase(a)?)));
    let top = d.gearing.and_then(|g| g.top);
    let gears = match top {
        Some(TopGear::TooShort) => Some("T26"),
        Some(TopGear::TooLong) => Some("T27"),
        _ => None,
    };
    if !a.balance_known {
        out.push(("T9", vec![]));
    } else if car > 0 && driver > 0 {
        out.push(("T7", vec![]));
    } else if car > 0 {
        let front = origin(Origin::Setup)
            .filter(|d| d.behaviour == Behaviour::Understeer)
            .count();
        let end = if front * 2 >= car {
            "l'avant"
        } else {
            "l'arrière"
        };
        out.push(("T6", vec![end.into()]));
    } else if driver > 0 {
        out.push(("T5", vec![]));
    } else if a.corners.iter().all(|c| c.defect.is_none())
        && d.advice.is_some_and(|a| a.is_empty())
        && gears.is_none()
    {
        out.push(("T8", vec![]));
    }

    match advice {
        Some((a, _)) if a.tried => out.push(("T31", vec![])),
        Some((a, values)) => {
            out.push(("T12", values));
            out.push(match a.confidence {
                Confidence::High => ("T28", vec![]),
                Confidence::Medium => ("T29", vec![]),
                Confidence::Low => ("T30", vec![]),
            });
            if a.changes.is_empty() {
                out.push(("T34", vec![]));
            }
            out.push(("T32", vec![]));
        }
        None => {
            if let Some(c) = worst.filter(|_| !a.balance_known) {
                out.push(("T11", vec![Place::new(&c.corner).at]));
            }
        }
    }
    out.extend(gears.map(|id| (id, vec![])));
    if let Some(i) = a.ideal.as_ref().filter(|i| i.gain_ms >= TO_GAIN) {
        out.push(("T10", vec![lap_time(i.time_ms)]));
    }
    out
}

/// La raison, puis le geste. `None` si la voix n'a pas de mots pour ce conseil :
/// il reste à l'écran.
fn phrase(a: &Advice) -> Option<Vec<String>> {
    Some(vec![cause(&a.reason)?, action(&a.step)?])
}

fn cause(reason: &Reason) -> Option<String> {
    let end = |a: Axle| match a {
        Axle::Front => "à l'avant",
        Axle::Rear => "à l'arrière",
    };
    Some(match *reason {
        Reason::Slide { behaviour, phase } => {
            let who = match behaviour {
                Behaviour::Understeer => "L'avant",
                Behaviour::Oversteer => "L'arrière",
            };
            let when = match phase {
                Phase::Braking => "au freinage",
                Phase::Entry => "en entrée",
                Phase::Middle => "en milieu de virage",
                Phase::Exit => "en sortie",
            };
            format!("{who} glisse {when}")
        }
        Reason::Slip {
            kind: SlipKind::Lock,
            axle,
        } => format!("Ça bloque {}", end(axle)),
        Reason::Slip {
            kind: SlipKind::Spin,
            axle,
        } => format!("Ça patine {}", end(axle)),
        Reason::Contact {
            kind: ContactKind::Floor,
            axle,
        } => format!("Le châssis touche {}", end(axle)),
        Reason::Contact {
            kind: ContactKind::Stop,
            axle: a,
        } => {
            format!("La suspension {} arrive en butée", axle(a))
        }
        Reason::Pressure { hot, ideal } if hot > ideal => "Pneus trop gonflés à chaud".into(),
        Reason::Pressure { .. } => "Pneus pas assez gonflés à chaud".into(),
        Reason::Feeling { feeling } => match feeling {
            Feeling::FrontSlides => "Tu as senti l'avant glisser".into(),
            Feeling::RearSlides => "Tu as senti l'arrière glisser".into(),
            Feeling::LocksUp => "Tu as senti les roues bloquer".into(),
            Feeling::Spins => "Tu as senti les roues patiner".into(),
            Feeling::Nothing => return None,
        },
        // L'écart idéal est à confirmer en piste.
        Reason::Camber { .. } => return None,
    })
}

fn action(step: &Move) -> Option<String> {
    let up = step.up;
    let pick = |more: &'static str, less: &'static str| if up { more } else { less };
    let whole = match step.kind {
        Kind::DiffPower => pick("ferme", "ouvre").to_string() + " le différentiel à l'accélération",
        Kind::DiffCoast => pick("ferme", "ouvre").to_string() + " le différentiel au lever de pied",
        Kind::BrakeBias => pick("avance", "recule").to_string() + " la répartition des freins",
        Kind::BrakePower => pick("monte", "baisse").to_string() + " la puissance des freins",
        _ => String::new(),
    };
    if !whole.is_empty() {
        return Some(whole);
    }
    let end = axle(step.axle?);
    Some(match step.kind {
        Kind::AntiRoll => format!("{} la barre {end}", pick("durcis", "assouplis")),
        Kind::Spring => format!("{} les ressorts {end}", pick("durcis", "assouplis")),
        Kind::RideHeight => format!("{} l'{end} de la voiture", pick("monte", "baisse")),
        Kind::SlowBump => format!("{} la compression lente {end}", pick("augmente", "réduis")),
        Kind::SlowRebound => format!("{} la détente lente {end}", pick("augmente", "réduis")),
        Kind::Wing => format!("{} d'aileron {end}", pick("mets plus", "mets moins")),
        Kind::Pressure => format!("{} la pression des pneus {end}", pick("monte", "baisse")),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dit_le_geste_dans_le_bon_sens() {
        let step = |kind, axle, up| action(&Move { kind, axle, up });
        let front = Some(Axle::Front);
        let is = |s: &str| Some(s.to_string());
        assert_eq!(
            step(Kind::AntiRoll, front, false),
            is("assouplis la barre avant")
        );
        assert_eq!(
            step(Kind::BrakeBias, None, false),
            is("recule la répartition des freins")
        );
        assert_eq!(
            step(Kind::DiffPower, None, false),
            is("ouvre le différentiel à l'accélération")
        );
        assert_eq!(
            step(Kind::RideHeight, front, true),
            is("monte l'avant de la voiture")
        );
        assert_eq!(step(Kind::Gear, None, true), None);
    }

    #[test]
    fn sans_tour_valide_pas_de_conseil() {
        let d = Debrief {
            analysis: None,
            advice: None,
            gearing: None,
            trial: None,
        };
        assert_eq!(debrief(&d), [("T2", vec![])]);
    }
}

//! Ce que montrent les touches d'un Stream Deck : les réponses aux questions,
//! en deux mots et sans attendre qu'on les pose.

use super::answers::{axles, Ahead};
use super::*;
use crate::duel::{Chance, Missing, Window};
use crate::race::place;
use serde::Serialize;

/// En dessous de cette autonomie, l'essence se montre en alerte, en tours.
const LOW: f32 = 2.0;

/// La couleur d'une touche. `Now` : elle clignote, c'est le tour où rentrer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Plain,
    Alert,
    AlertNow,
    Good,
    GoodNow,
}

/// Une touche. Une question sans réponse n'en a pas : elle garde son icône.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Face {
    pub question: Question,
    pub value: String,
    /// L'unité ou un détail, en petit sous la valeur.
    pub note: String,
    pub tone: Tone,
}

/// 108312 → « 1:48,3 ».
fn clock(ms: i32) -> String {
    let tenths = (ms.max(0) + 50) / 100;
    let (minutes, seconds, tenth) = (tenths / 600, tenths / 10 % 60, tenths % 10);
    match minutes {
        0 => format!("{seconds},{tenth}"),
        _ => format!("{minutes}:{seconds:02},{tenth}"),
    }
}

/// 312 → « 0,3 ».
fn tenths(ms: i32) -> String {
    let tenths = (ms.abs() + 50) / 100;
    format!("{},{}", tenths / 10, tenths % 10)
}

fn laps(n: u32) -> String {
    count(n as i32, "tour", "tours")
}

fn unit(n: u32) -> &'static str {
    if n > 1 {
        "tours"
    } else {
        "tour"
    }
}

/// Une valeur de chaque essieu, si le jeu les donne.
fn pair(f: &Frame, value: impl Fn(&stintlab_core::Tyre) -> f32) -> Option<String> {
    let [front, rear] = axles(f, value);
    (front > 0.0 && rear > 0.0).then(|| format!("{front:.0} / {rear:.0}"))
}

/// `lap` : le tour en cours.
fn pit_window(window: Window, lap: u32) -> (String, String, Tone) {
    let threat = window.threat;
    let good = |now| if now { Tone::GoodNow } else { Tone::Good };
    let (value, note, tone) = match window.ahead {
        Some(Chance::Undercut { from, to, clear }) => {
            let value = match from == to {
                true => format!("T{from}"),
                false => format!("T{from}-{to}"),
            };
            let now = from == lap;
            // Rentrer maintenant me ferait perdre l'avantage des pneus neufs.
            if now && !clear {
                return (value, "trafic".into(), Tone::Alert);
            }
            let note = if threat { "menace derr." } else { "undercut" };
            return (value, note.into(), good(now));
        }
        Some(Chance::Overcut(at)) => {
            return (format!("T{at}"), "overcut".into(), good(at == lap));
        }
        Some(Chance::Rush) => ("Rentre", "pas d'overcut", Tone::AlertNow),
        _ if threat => ("Menace", "derrière", Tone::Alert),
        Some(Chance::Pitting) => ("Attends", "il est au stand", Tone::Plain),
        Some(Chance::Running) => ("Pousse", "undercut", Tone::Plain),
        Some(Chance::No) => ("Non", "undercut", Tone::Plain),
        None => ("Libre", "devant", Tone::Plain),
    };
    (value.into(), note.into(), tone)
}

impl Coach {
    /// Les touches qui ont quelque chose à montrer en ce moment.
    pub fn faces(&self, now: u64) -> Vec<Face> {
        let live = self.live(now);
        let face = |question| {
            let (value, note, tone) = match question {
                Question::Hush if self.config.hushed || !self.config.on => {
                    (String::new(), "Muet".into(), Tone::Alert)
                }
                _ => self.face(question, &live?)?,
            };
            Some(Face {
                question,
                value,
                note,
                tone,
            })
        };
        TOPICS.iter().filter_map(|t| face(t.question)).collect()
    }

    fn face(&self, question: Question, f: &Frame) -> Option<(String, String, Tone)> {
        let calm = |value: String, note: String| Some((value, note, Tone::Plain));
        match question {
            Question::LastLap => {
                let last = self.finished_lap()?;
                let behind = self.best.as_ref().map(|b| last.time_ms - b.time_ms);
                let note = match (last.status, behind) {
                    (LapStatus::OffTrack, _) => "non compté".into(),
                    (LapStatus::Valid, Some(0)) => "meilleur".into(),
                    (_, Some(ms)) if ms > 0 => format!("+{}", tenths(ms)),
                    _ => String::new(),
                };
                calm(clock(last.time_ms), note)
            }
            Question::BestLap => match (&self.best, self.opening.best_ms) {
                (Some(b), _) => calm(clock(b.time_ms), format!("tour {}", b.number)),
                (None, old) => calm(clock(old?), "avant".into()),
            },
            Question::Losing => {
                let (place, ms) = self.worst()?.next()?;
                calm(format!("+{}", tenths(*ms as i32)), place.name.clone())
            }
            Question::Tyres => calm(pair(f, |t| t.core)?, "°C av / ar".into()),
            Question::Brakes => calm(pair(f, |t| t.brake_temp)?, "°C av / ar".into()),
            Question::Fuel => {
                let range = self.range(f);
                if range.is_none() && f.fuel <= 0.0 {
                    return None;
                }
                let note = range.map_or(String::new(), |r| laps(r as u32));
                let low = range.is_some_and(|r| r < LOW);
                let tone = if low { Tone::Alert } else { Tone::Plain };
                Some((format!("{} L", decimal(f.fuel.max(0.0))), note, tone))
            }
            Question::Finish if self.racing() && !self.race.finished => {
                let spare = self.spare(f)?;
                Some(match self.missing(spare) {
                    None if spare < 1.0 => ("Oui".into(), "tout juste".into(), Tone::Plain),
                    None => (
                        "Oui".into(),
                        format!("+{}", laps(spare as u32)),
                        Tone::Plain,
                    ),
                    Some(litres) => ("Non".into(), format!("manque {litres} L"), Tone::Alert),
                })
            }
            Question::Left if !self.race.finished => match self.ahead(f)? {
                Ahead::Laps(n) => calm(n.to_string(), unit(n).into()),
                Ahead::Seconds(s @ 0..60) => calm(s.to_string(), "s".into()),
                Ahead::Seconds(s) => calm((s / 60).to_string(), "min".into()),
            },
            Question::Place => calm(place(f)?.to_string(), format!("sur {}", f.cars)),
            Question::Gaps => {
                let (ahead, behind) = self.spotter.gaps().filter(|_| self.racing())?;
                ahead.or(behind)?;
                let side = |ms: Option<i32>| ms.map_or("–".into(), tenths);
                let value = format!("{} / {}", side(ahead), side(behind));
                calm(value, "devant / derr.".into())
            }
            Question::Stop if self.racing() && !self.race.finished => {
                match self.stops.ahead(f.completed_laps)? {
                    None => calm("Aucun".into(), "arrêt".into()),
                    Some(stop) => match stop.after.saturating_sub(f.completed_laps) {
                        0 | 1 => Some(("Stand".into(), "ce tour".into(), Tone::AlertNow)),
                        n => calm(n.to_string(), unit(n).into()),
                    },
                }
            }
            Question::Window => Some(match self.window(f)? {
                Ok(window) => pit_window(window, f.completed_laps + 1),
                Err(Missing::Plan) => (String::new(), "Stratégie ?".into(), Tone::Plain),
                Err(Missing::Cars) => (String::new(), "Spotter ?".into(), Tone::Plain),
                Err(Missing::TyreAge) => (String::new(), "Pneus ?".into(), Tone::Plain),
            }),
            Question::Track if f.road_temp != 0.0 || f.air_temp != 0.0 => calm(
                format!("{:.0} °C", f.road_temp),
                format!("air {:.0} °C", f.air_temp),
            ),
            Question::Trial => {
                let Progress { valid, target, .. } = self.progress;
                (target > 0).then(|| (format!("{valid} / {target}"), "valides".into(), Tone::Plain))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montre_la_fenetre_d_arret() {
        let show = |ahead, threat| {
            let (value, note, tone) = pit_window(Window { ahead, threat }, 14);
            (format!("{value}|{note}"), tone)
        };
        let is = |text: &str, tone| (text.to_string(), tone);
        let under = |from, to, clear| Some(Chance::Undercut { from, to, clear });
        let over = |lap| Some(Chance::Overcut(lap));
        use Tone::*;
        assert_eq!(
            show(under(16, 19, false), false),
            is("T16-19|undercut", Good)
        );
        assert_eq!(
            show(under(14, 19, true), false),
            is("T14-19|undercut", GoodNow)
        );
        assert_eq!(show(under(14, 14, false), false), is("T14|trafic", Alert));
        assert_eq!(
            show(under(14, 19, true), true),
            is("T14-19|menace derr.", GoodNow)
        );
        assert_eq!(show(over(15), false), is("T15|overcut", Good));
        assert_eq!(show(over(14), false), is("T14|overcut", GoodNow));
        assert_eq!(
            show(Some(Chance::Rush), false),
            is("Rentre|pas d'overcut", AlertNow)
        );
        assert_eq!(show(Some(Chance::No), true), is("Menace|derrière", Alert));
        assert_eq!(show(None, false), is("Libre|devant", Plain));
    }
}

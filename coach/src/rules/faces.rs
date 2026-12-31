//! Ce que montrent les touches d'un Stream Deck : les réponses aux questions,
//! en deux mots et sans attendre qu'on les pose.

use super::answers::{axles, Ahead};
use super::*;
use crate::race::place;
use serde::Serialize;

/// En dessous de cette autonomie, l'essence se montre en alerte, en tours.
const LOW: f32 = 2.0;

/// Une touche. Une question sans réponse n'en a pas : elle garde son icône.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Face {
    pub question: Question,
    pub value: String,
    /// L'unité ou un détail, en petit sous la valeur.
    pub note: String,
    pub alert: bool,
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

impl Coach {
    /// Les touches qui ont quelque chose à montrer en ce moment.
    pub fn faces(&self, now: u64) -> Vec<Face> {
        let live = self.live(now);
        let face = |question| {
            let (value, note, alert) = match question {
                Question::Hush if self.config.hushed || !self.config.on => {
                    (String::new(), "Muet".into(), true)
                }
                _ => self.face(question, &live?)?,
            };
            Some(Face {
                question,
                value,
                note,
                alert,
            })
        };
        TOPICS.iter().filter_map(|t| face(t.question)).collect()
    }

    fn face(&self, question: Question, f: &Frame) -> Option<(String, String, bool)> {
        let calm = |value: String, note: String| Some((value, note, false));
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
                Some((format!("{} L", decimal(f.fuel.max(0.0))), note, low))
            }
            Question::Finish if self.racing() && !self.race.finished => {
                let spare = self.spare(f)?;
                Some(match self.missing(spare) {
                    None if spare < 1.0 => ("Oui".into(), "tout juste".into(), false),
                    None => ("Oui".into(), format!("+{}", laps(spare as u32)), false),
                    Some(litres) => ("Non".into(), format!("manque {litres} L"), true),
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
                        0 | 1 => Some(("Stand".into(), "ce tour".into(), true)),
                        n => calm(n.to_string(), unit(n).into()),
                    },
                }
            }
            Question::Track if f.road_temp != 0.0 || f.air_temp != 0.0 => calm(
                format!("{:.0} °C", f.road_temp),
                format!("air {:.0} °C", f.air_temp),
            ),
            Question::Trial => {
                let Progress { valid, target, .. } = self.progress;
                (target > 0).then(|| (format!("{valid} / {target}"), "valides".into(), false))
            }
            _ => None,
        }
    }
}

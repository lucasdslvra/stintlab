//! Les questions du pilote, posées avec un bouton du volant. Une réponse se dit
//! toujours pareil : on la reconnaît dès le premier mot.

use super::*;
use crate::duel::{Chance, Missing, Window};
use crate::race::place;
use crate::words::ordinal;
use serde::{Deserialize, Serialize};

/// Le pilote attend sa réponse jusque-là, en ms.
const PATIENCE: u64 = 10_000;
/// Une perte plus petite dans un virage ne veut rien dire, en ms.
const REAL_LOSS: f32 = 50.0;
/// Marge d'essence demandée à l'arrivée, en tours.
const SPARE: f32 = 0.5;
pub(super) const UNKNOWN: &str = "Je n'ai pas encore cette information.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    Summary,
    LastLap,
    BestLap,
    Losing,
    Tyres,
    Fuel,
    Finish,
    Left,
    Place,
    Gaps,
    Stop,
    /// Quand rentrer pour l'undercut ou l'overcut.
    Window,
    Brakes,
    Track,
    Trial,
    Repeat,
    /// Se taire, ou reparler.
    Hush,
    /// Retenir l'endroit pour y revenir après.
    Mark,
}

/// Une question, son numéro dans le document de conception et une réponse
/// d'exemple.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Topic {
    pub question: Question,
    pub id: &'static str,
    pub example: &'static str,
}

#[rustfmt::skip]
pub const TOPICS: [Topic; 18] = {
    use Question::*;
    const fn t(question: Question, id: &'static str, example: &'static str) -> Topic {
        Topic { question, id, example }
    }
    [
        t(Summary, "Q1", "Quatrième, encore 8 tours, essence pour 10 tours, pneus à bonne température."),
        t(LastLap, "Q2", "une 48, 9, à 6 dixièmes de ton meilleur."),
        t(BestLap, "Q3", "une 48, 3, au tour 6."),
        t(Losing, "Q4", "Virage 7, 3 dixièmes. Puis virage 2, 1 dixième."),
        t(Tyres, "Q5", "Avant 88 degrés, arrière 92. Pressions 27 et 26,5."),
        t(Fuel, "Q6", "21 litres, 7 tours."),
        t(Finish, "Q7", "Oui, avec 1 tour de marge."),
        t(Left, "Q8", "Encore 8 tours."),
        t(Place, "Q9", "Quatrième sur 20."),
        t(Gaps, "Q19", "Devant, 1 seconde 2. Derrière, 8 dixièmes."),
        t(Stop, "Q10", "Arrêt dans 3 tours, essence et pneus."),
        t(Window, "Q20", "Fenêtre d'undercut du tour 14 au tour 17."),
        t(Brakes, "Q11", "Freins avant 520 degrés, arrière 410."),
        t(Track, "Q12", "Piste 31 degrés, air 24, adhérence 98 pour cent."),
        t(Trial, "Q13", "2 tours valides sur 5."),
        t(Repeat, "Q14", "Virage 7, 3 dixièmes. Puis virage 2, 1 dixième."),
        t(Hush, "Q15", "D'accord, je me tais."),
        t(Mark, "Q17", "Noté, virage 5."),
    ]
};

impl Question {
    pub(super) fn id(self) -> &'static str {
        let found = TOPICS.iter().find(|t| t.question == self);
        found.map_or("Q18", |t| t.id)
    }
}

/// Ce qu'il reste à faire.
pub(super) enum Ahead {
    Laps(u32),
    Seconds(i32),
}

/// Met une majuscule au début d'une réponse.
fn start(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().into_iter().flat_map(char::to_uppercase);
    first.chain(chars).collect()
}

/// « Virage 7 » au milieu d'une phrase. Un nom propre garde sa majuscule.
fn within(name: &str) -> String {
    match name.strip_prefix("Virage ") {
        Some(rest) => format!("virage {rest}"),
        None => name.into(),
    }
}

fn laps(n: u32) -> String {
    count(n as i32, "tour", "tours")
}

impl Coach {
    /// Le pilote vient d'appuyer sur un bouton.
    pub fn ask(&mut self, now: u64, question: Question) {
        if question == Question::Mark {
            return self.mark(now, self.live(now).map(|f| f.pos));
        }
        self.asked = Some((question, now + PATIENCE));
    }

    /// Le pilote marque un endroit du tour. `None` si rien n'est enregistré en
    /// ce moment. Il appuie souvent après coup : c'est le dernier virage abordé.
    pub fn mark(&mut self, now: u64, pos: Option<f32>) {
        let since = |p: &&Place, pos: f32| (pos - p.start).rem_euclid(1.0);
        let near = |pos| {
            let places = self.places.iter();
            places.min_by(|a, b| since(a, pos).total_cmp(&since(b, pos)))
        };
        self.marked = match pos.map(|pos| (pos, near(pos))) {
            Some((_, Some(place))) => format!("Noté, {}.", within(&place.name)),
            Some((pos, None)) => format!("Noté, à {:.0} pour cent du tour.", 100.0 * pos),
            None => "Rien de noté, aucun tour n'est enregistré.".into(),
        };
        self.asked = Some((Question::Mark, now + PATIENCE));
    }

    /// La réponse à la dernière question, dès qu'il peut parler. Même coupé, il
    /// répond : c'est le pilote qui demande.
    pub fn answer(&mut self, now: u64) -> Option<Said> {
        let (question, until) = self.asked?;
        if now > until {
            self.asked = None;
        }
        if now > until || self.queue.talking(now) || self.spotter.busy() {
            return None;
        }
        self.asked = None;
        let live = self.live(now);
        let text = match question {
            Question::Repeat => self.last_said.clone(),
            Question::Hush => Some(self.hush()),
            Question::Mark => Some(self.marked.clone()),
            _ => live.and_then(|f| self.reply(question, &f)),
        };
        let text = text.unwrap_or_else(|| UNKNOWN.into());
        self.queue.reply(now, &text, self.pace);
        if text != UNKNOWN {
            self.last_said = Some(text.clone());
        }
        Some(Said {
            id: question.id(),
            text,
            lap: self.recorder.laps().len() as u32 + 1,
            urgent: false,
        })
    }

    /// La dernière image. `None` si le jeu est fermé : ce qu'on savait n'est
    /// plus vrai.
    pub(super) fn live(&self, now: u64) -> Option<Frame> {
        self.last.filter(|_| now < self.now + LOST)
    }

    fn hush(&mut self) -> String {
        self.config.hushed = !self.config.hushed;
        let text = match self.config.hushed {
            true => "D'accord, je me tais.",
            false => "Je suis là.",
        };
        text.into()
    }

    /// `None` si le jeu ne l'a pas encore dit.
    fn reply(&self, question: Question, f: &Frame) -> Option<String> {
        match question {
            Question::Summary => self.summary(f),
            Question::LastLap => self.last_lap(),
            Question::BestLap => self.best_lap(),
            Question::Losing => self.losing(),
            Question::Tyres => tyres(f),
            Question::Fuel => self.tank(f),
            Question::Finish => self.can_finish(f),
            Question::Left => self.to_go(f),
            Question::Place => place(f).map(|p| format!("{} sur {}.", start(&ordinal(p)), f.cars)),
            Question::Gaps => self.gaps(),
            Question::Stop => self.next_stop(f),
            Question::Window => self.pit_window(f),
            Question::Brakes => brakes(f),
            Question::Track => track(f),
            Question::Trial => self.stint(),
            Question::Repeat | Question::Hush | Question::Mark => None,
        }
    }

    fn summary(&self, f: &Frame) -> Option<String> {
        let place = place(f).filter(|_| self.racing()).map(ordinal);
        let fuel = self.range(f).map(|r| match r as u32 {
            0 => "essence pour finir ce tour".to_string(),
            n => format!("essence pour {}", laps(n)),
        });
        let parts = [
            place,
            self.remaining(f),
            fuel,
            self.gums.state(&f.tyres).map(str::to_string),
        ];
        let parts: Vec<_> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| start(&format!("{}.", parts.join(", "))))
    }

    /// Le dernier tour complet.
    pub(super) fn finished_lap(&self) -> Option<&LapView> {
        let done = |l: &&LapView| !matches!(l.status, LapStatus::Partial | LapStatus::OutLap);
        self.recorder.laps().iter().rfind(done)
    }

    fn last_lap(&self) -> Option<String> {
        let last = self.finished_lap()?;
        let time = lap_time(last.time_ms);
        let best = self.best.as_ref().map(|b| last.time_ms - b.time_ms);
        Some(match (last.status, best) {
            (LapStatus::OffTrack, _) => format!("{time}, non compté."),
            (LapStatus::Valid, Some(0)) => format!("{time}, ton meilleur tour."),
            (_, Some(d)) if d > 0 => format!("{time}, à {} de ton meilleur.", gap(d)),
            _ => format!("{time}."),
        })
    }

    fn best_lap(&self) -> Option<String> {
        if let Some(b) = &self.best {
            return Some(format!("{}, au tour {}.", lap_time(b.time_ms), b.number));
        }
        let old = self.opening.best_ms?;
        Some(format!("{}, avant aujourd'hui.", lap_time(old)))
    }

    /// Les virages qui coûtent vraiment du temps, le pire d'abord.
    pub(super) fn worst(&self) -> Option<impl Iterator<Item = &(Place, f32)>> {
        let losses = self.losses.as_ref()?;
        Some(losses.iter().filter(|(_, ms)| *ms >= REAL_LOSS))
    }

    /// Les deux virages qui coûtent le plus, d'après ses propres passages.
    fn losing(&self) -> Option<String> {
        let mut worst = self.worst()?;
        let named = |(place, ms): &(Place, f32)| format!("{}, {}.", place.name, gap(*ms as i32));
        let Some(first) = worst.next().map(named) else {
            return Some("Rien de net, tes passages se valent.".into());
        };
        Some(match worst.next().map(named) {
            Some(second) => format!("{first} Puis {}", within(&second)),
            None => first,
        })
    }

    /// Ce que l'essence permet encore, en tours.
    pub(super) fn range(&self, f: &Frame) -> Option<f32> {
        self.per_lap().map(|per_lap| f.fuel / per_lap)
    }

    fn tank(&self, f: &Frame) -> Option<String> {
        // Un réservoir vide ressemble à une donnée absente.
        let litres = count(f.fuel.max(0.0) as i32, "litre", "litres");
        Some(match self.range(f) {
            Some(range) if range < 1.0 => format!("{litres}, moins d'un tour."),
            Some(range) => format!("{litres}, {}.", laps(range as u32)),
            None if f.fuel > 0.0 => format!("{litres}."),
            None => return None,
        })
    }

    /// Distance qui reste jusqu'à l'arrivée, en tours.
    pub(super) fn distance(&self, f: &Frame) -> Option<f32> {
        if f.timed_race {
            // Le tour commencé quand le temps finit se termine.
            let run = self.left?.max(0) as f32 / self.mean_lap()? as f32;
            return Some((f.pos + run).ceil() - f.pos + f32::from(u8::from(f.extra_lap)));
        }
        let to_go = self.race_left(f, None)? as f32;
        // Sur la grille, il n'a pas encore franchi la ligne.
        let grid = f.completed_laps == 0 && f.pos > 0.9 && f.current_ms < 20_000;
        Some((to_go - if grid { 0.0 } else { f.pos }).max(0.0))
    }

    /// Essence en trop à l'arrivée, en tours. Négatif s'il en manque.
    pub(super) fn spare(&self, f: &Frame) -> Option<f32> {
        Some(self.range(f)? - self.distance(f)?)
    }

    /// Litres à ajouter pour garder une marge. `None` s'il y en a assez.
    pub(super) fn missing(&self, spare: f32) -> Option<i32> {
        let per_lap = self.per_lap().filter(|_| spare < SPARE)?;
        Some(((SPARE - spare) * per_lap).ceil() as i32)
    }

    fn can_finish(&self, f: &Frame) -> Option<String> {
        if self.race.finished {
            return Some("La course est finie.".into());
        }
        if !self.racing() {
            // Pas d'arrivée à atteindre : il reste l'autonomie.
            return self.tank(f);
        }
        let spare = self.spare(f)?;
        if spare >= 1.0 {
            return Some(format!("Oui, avec {} de marge.", laps(spare as u32)));
        }
        let Some(missing) = self.missing(spare) else {
            return Some("Oui, mais tout juste.".into());
        };
        let missing = count(missing, "litre", "litres");
        Some(match spare >= 0.0 {
            true => format!("C'est trop juste, il manque {missing}."),
            false => format!("Non, il manque {missing}."),
        })
    }

    pub(super) fn ahead(&self, f: &Frame) -> Option<Ahead> {
        if self.racing() && !f.timed_race {
            return self.race_left(f, None).map(Ahead::Laps);
        }
        Some(Ahead::Seconds((self.left? / 1000).max(0) as i32))
    }

    /// « encore 8 tours » ou « encore 12 minutes ».
    fn remaining(&self, f: &Frame) -> Option<String> {
        Some(match self.ahead(f)? {
            Ahead::Laps(0) => return None,
            Ahead::Laps(1) => "dernier tour".into(),
            Ahead::Laps(n) => format!("encore {}", laps(n)),
            Ahead::Seconds(0) => "temps écoulé".into(),
            Ahead::Seconds(s @ 1..60) => format!("encore {}", count(s, "seconde", "secondes")),
            Ahead::Seconds(s) => format!("encore {}", count(s / 60, "minute", "minutes")),
        })
    }

    fn to_go(&self, f: &Frame) -> Option<String> {
        if self.race.finished {
            return Some("La course est finie.".into());
        }
        Some(start(&format!("{}.", self.remaining(f)?)))
    }

    fn gaps(&self) -> Option<String> {
        let (ahead, behind) = self.spotter.gaps().filter(|_| self.racing())?;
        let parts = [("Devant", ahead), ("Derrière", behind)]
            .into_iter()
            .filter_map(|(side, ms)| Some(format!("{side}, {}.", gap(ms?))));
        let parts: Vec<_> = parts.collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    fn next_stop(&self, f: &Frame) -> Option<String> {
        if !self.racing() || self.race.finished {
            return None;
        }
        let Some(stop) = self.stops.ahead(f.completed_laps)? else {
            return Some("Aucun arrêt prévu.".into());
        };
        let when = match stop.after.saturating_sub(f.completed_laps) {
            0 | 1 => "à la fin de ce tour".to_string(),
            n => format!("dans {}", laps(n)),
        };
        Some(match (stop.fuel, stop.tyres) {
            (true, true) => format!("Arrêt {when}, essence et pneus."),
            (true, false) => format!("Arrêt {when}, essence."),
            (false, true) => format!("Arrêt {when}, pneus."),
            (false, false) => format!("Arrêt {when}."),
        })
    }

    /// `None` hors course, ou pendant mon arrêt.
    pub(super) fn window(&self, f: &Frame) -> Option<Result<Window, Missing>> {
        let running = self.racing() && !self.race.finished && !f.in_pit;
        (running && f.completed_laps > 0).then(|| self.duel.window(&self.stops))
    }

    fn pit_window(&self, f: &Frame) -> Option<String> {
        let window = match self.window(f)? {
            Ok(window) => window,
            Err(Missing::Plan) => {
                return Some("Choisis d'abord une stratégie, avec l'usure des pneus.".into())
            }
            Err(Missing::Cars) => return Some("Je ne vois pas les autres voitures.".into()),
            Err(Missing::TyreAge) => return Some("Je ne connais pas l'âge des pneus.".into()),
        };
        let mut text: String = match window.ahead {
            None => "Personne à passer devant.".into(),
            Some(Chance::Undercut { from, to, clear }) => {
                let now = from == f.completed_laps + 1;
                let mut text = match (now, from == to) {
                    (true, true) => "Undercut possible à la fin de ce tour.".into(),
                    (true, false) => format!("Undercut possible dès ce tour, jusqu'au tour {to}."),
                    (false, true) => format!("Undercut possible à la fin du tour {from}."),
                    (false, false) => format!("Fenêtre d'undercut du tour {from} au tour {to}."),
                };
                if now && !clear {
                    text += " Mais tu ressortirais dans le trafic.";
                }
                text
            }
            Some(Chance::Overcut(lap)) if lap == f.completed_laps + 1 => {
                "Overcut possible, rentre à la fin de ce tour.".into()
            }
            Some(Chance::Overcut(lap)) => {
                format!("Overcut possible, rentre à la fin du tour {lap}.")
            }
            Some(Chance::Rush) => "Pas d'overcut, rentre dès que possible.".into(),
            Some(Chance::Pitting) => "Il est au stand, réponse à sa sortie.".into(),
            Some(Chance::Running) => "Tu t'es arrêté avant lui, pousse.".into(),
            Some(Chance::No) => "Ni undercut ni overcut pour l'instant.".into(),
        };
        if window.threat {
            text += " Derrière, il peut te passer par les stands.";
        }
        Some(text)
    }

    fn stint(&self) -> Option<String> {
        let Progress {
            valid,
            target,
            done,
        } = self.progress;
        if done {
            return Some("Le stint est complet.".into());
        }
        let valid = count(valid as i32, "tour valide", "tours valides");
        (target > 0).then(|| format!("{valid} sur {target}."))
    }
}

/// Moyenne de chaque essieu.
pub(super) fn axles(f: &Frame, value: impl Fn(&stintlab_core::Tyre) -> f32) -> [f32; 2] {
    let [a, b, c, d] = f.tyres.each_ref().map(value);
    [(a + b) / 2.0, (c + d) / 2.0]
}

fn tyres(f: &Frame) -> Option<String> {
    let [front, rear] = axles(f, |t| t.core);
    if front <= 0.0 || rear <= 0.0 {
        return None;
    }
    let temps = format!("Avant {front:.0} degrés, arrière {rear:.0}.");
    let [front, rear] = axles(f, |t| t.pressure);
    if front <= 0.0 || rear <= 0.0 {
        return Some(temps);
    }
    let (front, rear) = (decimal(front), decimal(rear));
    Some(format!("{temps} Pressions {front} et {rear}."))
}

/// Beaucoup de voitures ne donnent pas la température des freins.
fn brakes(f: &Frame) -> Option<String> {
    let [front, rear] = axles(f, |t| t.brake_temp);
    (front > 0.0 && rear > 0.0)
        .then(|| format!("Freins avant {front:.0} degrés, arrière {rear:.0}."))
}

fn track(f: &Frame) -> Option<String> {
    if f.road_temp == 0.0 && f.air_temp == 0.0 {
        return None;
    }
    let temps = format!("Piste {:.0} degrés, air {:.0}", f.road_temp, f.air_temp);
    Some(match f.grip > 0.0 {
        true => format!("{temps}, adhérence {:.0} pour cent.", 100.0 * f.grip),
        false => format!("{temps}."),
    })
}

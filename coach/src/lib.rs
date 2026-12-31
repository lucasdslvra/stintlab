//! L'assistant vocal : décide quoi dire et quand, à partir de la télémétrie.
//! Des règles choisissent des phrases écrites d'avance, sans intelligence
//! artificielle. Dans le doute, il se tait.

mod clock;
mod driving;
mod duel;
mod lines;
mod quiet;
mod race;
mod rules;
mod spotter;
mod stand;
mod stops;
mod tyres;
mod verdict;
mod words;

pub use lines::{Family, Level, Line, LINES};
pub use rules::{Change, Coach, Face, Opening, Progress, Question, Tone, Topic, TOPICS};
pub use spotter::calls;
pub use stand::Debrief;
pub use stops::{Plan, Stop};
pub use verdict::{alike, Trial, Verdict};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use stintlab_core::SessionKind;

/// Numéro d'une phrase et ses valeurs.
type Phrase = (&'static str, Vec<String>);

/// Ce que l'assistant vient de dire.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Said {
    pub id: &'static str,
    pub text: String,
    /// Tour en cours à ce moment-là.
    pub lap: u32,
    /// À dire tout de suite, quitte à couper la phrase en cours.
    #[serde(skip)]
    pub urgent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Talk {
    /// Selon la séance.
    Auto,
    Essential,
    Normal,
    Full,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub on: bool,
    pub talk: Talk,
    /// Familles que le pilote ne veut pas entendre.
    pub muted: Vec<Family>,
    /// Dit aussi ce qui dépend d'un signal du jeu à confirmer en piste.
    pub unproven: bool,
    /// Le pilote a demandé le silence, pour cette fois.
    #[serde(skip)]
    pub hushed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            on: true,
            talk: Talk::Auto,
            muted: Vec::new(),
            unproven: false,
            hushed: false,
        }
    }
}

/// Ce qu'il dit encore quand le pilote lui a demandé de se taire, en plus des
/// drapeaux, de l'essence qui manque et des voitures à côté.
const STOPS: [&str; 8] = ["R11", "R12", "R13", "R14", "R15", "R16", "R17", "R19"];

/// Les chronos restent utiles en qualif, même quand tout le reste se tait.
const TIMES: [&str; 5] = ["C1", "C2", "C3", "C4", "C18"];

impl Config {
    fn allows(&self, line: &Line, kind: SessionKind, flying: bool) -> bool {
        if !self.on || self.muted.contains(&line.family) {
            return false;
        }
        if !line.proven() && !self.unproven {
            return false;
        }
        let vital = match line.family {
            Family::Flags => true,
            Family::Fuel => line.level == Level::Essential,
            Family::Spotter => line.rank == 0,
            _ => STOPS.contains(&line.id),
        };
        if self.hushed && !vital {
            return false;
        }
        let qualifying = kind == SessionKind::Qualify && flying;
        let level = match self.talk {
            Talk::Auto if qualifying => Level::Essential,
            Talk::Auto if kind == SessionKind::Race => Level::Normal,
            Talk::Auto | Talk::Full => Level::Full,
            Talk::Normal => Level::Normal,
            Talk::Essential => Level::Essential,
        };
        line.level <= level || (self.talk == Talk::Auto && qualifying && TIMES.contains(&line.id))
    }
}

/// Durée approximative d'une phrase à vitesse normale, en ms.
pub fn duration_ms(text: &str) -> u32 {
    const PER_CHAR: u32 = 62;
    // Un chiffre se lit bien plus long qu'il ne s'écrit.
    let digits = text.chars().filter(char::is_ascii_digit).count() as u32;
    300 + PER_CHAR * (text.chars().count() as u32 + 4 * digits)
}

#[derive(Debug)]
struct Waiting {
    line: &'static Line,
    text: String,
    until: u64,
    /// La voix a fini de la calculer.
    ready_at: u64,
}

/// Les phrases qui attendent leur moment.
#[derive(Debug, Default)]
struct Queue {
    waiting: Vec<Waiting>,
    /// Il parle encore jusque-là.
    busy_until: u64,
    /// Temps de calcul d'une phrase par la voix, en ms.
    render_ms: u32,
    /// Phrases que la voix peut calculer d'avance.
    drafts: Vec<String>,
    /// Dernière formulation de chaque phrase.
    variants: HashMap<&'static str, usize>,
}

/// Respiration entre deux phrases, en ms.
const BREATH: u64 = 400;

impl Queue {
    fn push(&mut self, now: u64, id: &str, values: &[String]) {
        let Some(line) = Line::find(id) else {
            debug_assert!(false, "phrase inconnue : {id}");
            return;
        };
        // Une autre formulation que la dernière fois, au hasard de l'heure.
        let variant = match self.variants.get(line.id) {
            Some(last) => (last + 1 + now as usize % 2) % 3,
            None => now as usize % 3,
        };
        self.variants.insert(line.id, variant);
        self.waiting.retain(|w| w.line.id != line.id);
        let text = line.fill(variant, values);
        self.drafts.push(text.clone());
        self.waiting.push(Waiting {
            line,
            text,
            until: now + u64::from(line.life_ms),
            ready_at: now + u64::from(self.render_ms),
        });
    }

    /// Oublie les phrases d'une famille qui n'ont plus lieu d'être.
    fn forget(&mut self, family: Family) {
        self.waiting.retain(|w| w.line.family != family);
    }

    /// Il est en train de parler.
    fn talking(&self, now: u64) -> bool {
        now < self.busy_until
    }

    /// Une phrase dite tout de suite, sans passer par la file.
    fn shout(&mut self, now: u64, text: &str, pace: f32) {
        self.busy_until = now + (duration_ms(text) as f32 / pace) as u64 + BREATH;
    }

    /// Une réponse au pilote : la voix la calcule, puis la dit.
    fn reply(&mut self, now: u64, text: &str, pace: f32) {
        self.shout(now + u64::from(self.render_ms), text, pace);
    }

    /// La phrase la plus importante qui tient dans le temps disponible.
    fn next(
        &mut self,
        now: u64,
        window: Option<u32>,
        pace: f32,
        allowed: impl Fn(&Line) -> bool,
    ) -> Option<(&'static Line, String)> {
        self.waiting.retain(|w| w.until > now && allowed(w.line));
        let window = window.filter(|_| now >= self.busy_until)?;
        let length = |w: &Waiting| {
            let wait = w.ready_at.saturating_sub(now) as u32;
            wait + (duration_ms(&w.text) as f32 / pace) as u32
        };
        let (i, _) = self
            .waiting
            .iter()
            .enumerate()
            .filter(|(_, w)| length(w) <= window)
            .min_by_key(|(_, w)| w.line.rank)?;
        let chosen = self.waiting.remove(i);
        self.busy_until = now + u64::from(length(&chosen)) + BREATH;
        Some((chosen.line, chosen.text))
    }
}

//! Les règles : quel événement mérite quelle phrase.

use crate::clock::SessionClock;
use crate::driving::{drive, Driving, Place, KEPT_LAPS, MIN_LAPS};
use crate::duel::{Costs, Duel};
use crate::quiet::Quiet;
use crate::race::{Marshal, Race};
use crate::spotter::Spotter;
use crate::stand::{debrief, Debrief};
use crate::stops::{Plan, Stops, Tank};
use crate::tyres::Gums;
use crate::verdict::Trial;
use crate::words::{count, decimal, gap, lap_time};
use crate::{Config, Family, Line, Phrase, Queue, Said};
use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;
use stintlab_core::setup::TyreTarget;
use stintlab_core::{
    Frame, GameStatus, Lap, LapStatus, LapView, Recorder, SessionKind, Supplies, TrackMap, Traffic,
};

mod answers;
mod faces;
pub use answers::{Question, Topic, TOPICS};
pub use faces::{Face, Tone};

/// Un écart plus petit ne vaut pas une phrase, en ms.
const NOTICEABLE: i32 = 100;
/// À partir de cette perte, on cherche le virage responsable, en ms.
const WORTH_A_LOOK: i32 = 300;
/// Part de la perte qu'un seul virage doit expliquer.
const CULPRIT: f32 = 0.5;
/// Une remarque ne revient pas avant ce nombre de tours.
const REST: u32 = 5;
/// Sans image depuis ce temps, le jeu ne répond plus, en ms.
const LOST: u64 = 10_000;
/// Tours laissés au pilote pour appliquer une remarque avant la suivante.
const DIGEST: u32 = 2;
/// À l'arrêt au stand depuis ce temps, le pilote écoute, en ms.
const PARKED: u64 = 1_500;
/// Arrêté en piste depuis ce temps, il a eu un problème, en ms.
const STUCK: u64 = 3_000;
/// Un demi-tour, tant qu'aucun tour n'est connu, en ms.
const HALF_LAP: u64 = 45_000;
/// On prévient d'un virage piégeux tant qu'il est à cette distance, en ms.
const WARNING: std::ops::Range<f32> = 3_000.0..8_000.0;

/// Ce qu'on sait en arrivant en piste.
#[derive(Debug, Clone, Default)]
pub struct Opening {
    pub car: String,
    pub track: String,
    pub map: TrackMap,
    /// Meilleur tour déjà enregistré avec cette voiture sur ce circuit.
    pub best_ms: Option<i32>,
    pub setup: Option<String>,
    pub warm_up: u32,
    /// Régime maxi annoncé par le jeu, 0 s'il est inconnu.
    pub max_rpm: u32,
    /// Contenance du réservoir en litres, 0 si elle est inconnue.
    pub tank: f32,
    /// Les arrêts que le pilote a prévus ici.
    pub plan: Plan,
}

/// Où en est le stint que StintLab enregistre.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub valid: u32,
    pub target: u32,
    pub done: bool,
}

/// Le setup d'un stint qui commence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Same,
    New,
    /// Déjà roulé avant le dernier.
    Back,
}

type Culprit = Option<String>;

pub struct Coach {
    config: Config,
    /// Vitesse de la voix, 1 étant la normale.
    pace: f32,
    queue: Queue,
    quiet: Quiet,
    clock: SessionClock,
    opening: Opening,
    /// Suit les tours sans jamais s'arrêter, à la différence du stint.
    recorder: Recorder,
    kind: SessionKind,
    /// Meilleur tour valide depuis l'arrivée en piste.
    best: Option<Arc<Lap>>,
    /// Étude de la perte du dernier tour, faite à part.
    study: Option<Receiver<Culprit>>,
    /// Derniers tours valides avec ce setup.
    recent: VecDeque<Arc<Lap>>,
    drive: Option<Receiver<Option<Driving>>>,
    /// Ce que chaque virage lui coûte, le pire d'abord. `None` tant qu'il n'a
    /// pas assez de tours.
    losses: Option<Vec<(Place, f32)>>,
    /// Les virages de la dernière analyse.
    places: Vec<Place>,
    /// Virages déjà commentés, et à quel tour.
    noted: Vec<(Place, u32)>,
    last_note: Option<u32>,
    /// Virages où le pilote est sorti, et à quel tour.
    exits: Vec<(Place, u32)>,
    /// Virage piégeux à rappeler à partir de ce tour.
    beware: Option<(Place, u32)>,
    /// À l'arrêt au stand depuis.
    parked: Option<u64>,
    /// Tours déjà couverts par un bilan.
    debriefed: usize,
    debrief_due: bool,
    /// Il roule avec un setup modifié, et assez pour le comparer.
    trying: bool,
    trial_due: bool,
    gums: Gums,
    race: Race,
    marshal: Marshal,
    stops: Stops,
    duel: Duel,
    spotter: Spotter,
    /// Les autres voitures, reçues depuis la dernière image.
    traffic: Option<Traffic>,
    /// Il a roulé vite depuis son dernier arrêt, et depuis quand il est arrêté.
    moving: bool,
    stuck: u64,
    now: u64,
    last: Option<Frame>,
    /// Temps restant dans la séance, en ms.
    left: Option<i64>,
    /// Question en attente, et jusqu'à quand.
    asked: Option<(Question, u64)>,
    /// La réponse au dernier « marque ce moment », choisie dès l'appui.
    marked: String,
    last_said: Option<String>,
    lost: bool,
    greeted: bool,
    lap: LapNotes,
    /// Consommation des derniers tours valides, en litres.
    burnt: Vec<f32>,
    fuel_said: Option<u32>,
    fuel_short: bool,
    fuel_checked: bool,
    since_pit: Option<u32>,
    /// Tours bouclés sans s'arrêter.
    streak: u32,
    minutes_said: Option<i64>,
    /// Températures de piste et adhérence de la dernière annonce.
    weather: Option<(f32, f32)>,
    progress: Progress,
    /// Tour où chaque remarque a été faite.
    remarks: Vec<(&'static str, u32)>,
    once: HashSet<&'static str>,
}

/// Ce qui a déjà été dit ou vu dans le tour en cours.
#[derive(Debug, Default)]
struct LapNotes {
    sectors: usize,
    wide: bool,
    ahead: bool,
    pitted: bool,
}

impl Coach {
    pub fn new(config: Config) -> Self {
        Coach {
            config,
            pace: 1.0,
            queue: Queue::default(),
            quiet: Quiet::default(),
            clock: SessionClock::default(),
            opening: Opening::default(),
            recorder: Recorder::new(u32::MAX, 0),
            kind: SessionKind::Unknown,
            best: None,
            study: None,
            recent: VecDeque::new(),
            drive: None,
            losses: None,
            places: Vec::new(),
            noted: Vec::new(),
            last_note: None,
            exits: Vec::new(),
            beware: None,
            parked: None,
            debriefed: 0,
            debrief_due: false,
            trying: false,
            trial_due: false,
            gums: Gums::default(),
            race: Race::default(),
            marshal: Marshal::default(),
            stops: Stops::default(),
            duel: Duel::default(),
            spotter: Spotter::default(),
            traffic: None,
            moving: false,
            stuck: 0,
            now: 0,
            last: None,
            left: None,
            asked: None,
            marked: String::new(),
            last_said: None,
            lost: false,
            greeted: true,
            lap: LapNotes::default(),
            burnt: Vec::new(),
            fuel_said: None,
            fuel_short: false,
            fuel_checked: false,
            since_pit: None,
            streak: 0,
            minutes_said: None,
            weather: None,
            progress: Progress::default(),
            remarks: Vec::new(),
            once: HashSet::new(),
        }
    }

    /// Tours suivis depuis le début de la sortie.
    pub fn laps(&self) -> usize {
        self.recorder.laps().len()
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// `pace` : vitesse de la voix. `render_ms` : le temps qu'elle met à
    /// calculer une phrase.
    pub fn configure(&mut self, config: Config, pace: f32, render_ms: u32) {
        // « Tais-toi » tient tant que le pilote ne rallume pas l'assistant.
        let hushed = self.config.hushed && (self.config.on || !config.on);
        self.config = Config { hushed, ..config };
        self.queue.render_ms = render_ms;
        self.pace = pace.clamp(0.5, 2.0);
    }

    /// Nouvelle séance : tout repart de zéro, sauf les réglages.
    pub fn open(&mut self, opening: Opening) {
        let mut fresh = Coach::new(self.config.clone());
        fresh.pace = self.pace;
        fresh.recorder = Recorder::new(u32::MAX, opening.warm_up);
        if same_track(&self.opening, &opening) {
            fresh.stops.entry = self.stops.entry;
        }
        fresh.follow(opening.plan.clone());
        fresh.opening = opening;
        fresh.greeted = false;
        fresh.now = self.now;
        fresh.asked = self.asked;
        fresh.marked = std::mem::take(&mut self.marked);
        fresh.last_said = self.last_said.take();
        fresh.queue.busy_until = self.queue.busy_until;
        fresh.queue.render_ms = self.queue.render_ms;
        fresh.queue.variants = std::mem::take(&mut self.queue.variants);
        *self = fresh;
    }

    /// Les arrêts prévus viennent de changer.
    pub fn follow(&mut self, plan: Plan) {
        self.duel.costs = Costs {
            wear: plan.wear_ms,
            cold: plan.cold_ms,
            usual: plan.usual_ms,
            next: 0.0,
        };
        self.stops.plan = plan;
    }

    /// Un nouveau stint commence.
    pub fn new_stint(&mut self, setup: Option<String>, change: Change) {
        let changed = change != Change::Same;
        self.opening.setup = setup;
        self.progress = Progress::default();
        // Le bilan du stint d'avant n'a plus lieu d'être.
        self.debriefed = self.laps();
        self.debrief_due = false;
        self.trial_due = false;
        self.trying |= changed;
        self.queue.forget(Family::Stand);
        self.queue.forget(Family::Trial);
        if changed {
            // La voiture n'est plus la même : les habitudes repartent de zéro.
            self.recent.clear();
            self.drive = None;
            self.losses = None;
            self.noted.clear();
        }
        if self.testing() {
            match change {
                Change::New => self.say("S1", &[]),
                Change::Back => self.say("T42", &[]),
                Change::Same => {}
            }
        }
    }

    /// L'app a quelque chose à dire : pause, erreur d'enregistrement.
    pub fn tell(&mut self, id: &str) {
        self.say(id, &[]);
    }

    /// Le tracé du circuit vient d'être appris.
    pub fn learn_map(&mut self, map: TrackMap) {
        self.opening.map = map;
    }

    /// La gomme montée et ce qu'elle demande. `None` si on ne le sait pas.
    pub fn fit_tyres(&mut self, target: Option<TyreTarget>) {
        self.gums.fit(target);
    }

    /// Où sont les autres voitures. À donner avant l'image du même instant.
    pub fn see(&mut self, traffic: Traffic) {
        self.traffic = Some(traffic);
    }

    /// L'essence et les pneus des voitures, quand le jeu les donne.
    pub fn stock(&mut self, supplies: Vec<Supplies>) {
        self.duel.supplies(supplies);
    }

    /// Un setup vient d'être créé.
    pub fn setup_saved(&mut self, name: &str) {
        self.say("T33", &[name.to_string()]);
    }

    /// Vrai une seule fois, quand le pilote vient de s'arrêter au stand.
    /// L'app lance alors l'analyse et la rend avec `debrief`.
    pub fn wants_debrief(&mut self) -> bool {
        std::mem::take(&mut self.debrief_due)
    }

    /// Vrai une seule fois, quand il y a assez de tours pour comparer le setup
    /// essayé au précédent. L'app rend le résultat avec `trial_news`.
    pub fn wants_trial(&mut self) -> bool {
        std::mem::take(&mut self.trial_due)
    }

    pub fn trial_news(&mut self, trial: &Trial) {
        // À l'arrêt, le bilan dira le verdict complet.
        if self.parked.is_none() && self.testing() {
            self.tell_all(trial.news());
        }
    }

    pub fn debrief(&mut self, d: &Debrief) {
        // Déjà reparti : ce serait trop tard.
        if self.parked.is_none() {
            return;
        }
        for (id, values) in debrief(d) {
            if id != "T32" || self.once.insert("T32") {
                self.say(id, &values);
            }
        }
    }

    /// Phrases qui viennent d'entrer dans la file, à calculer d'avance.
    pub fn drafts(&mut self) -> Vec<String> {
        let drafts = std::mem::take(&mut self.queue.drafts);
        if self.config.on {
            drafts
        } else {
            Vec::new()
        }
    }

    fn say(&mut self, id: &str, values: &[String]) {
        self.queue.push(self.now, id, values);
    }

    /// Vrai si la remarque n'a pas été faite récemment, et la note comme faite.
    fn fresh(&mut self, id: &'static str) -> bool {
        let lap = self.recorder.laps().len() as u32;
        if let Some((_, at)) = self.remarks.iter().find(|(i, _)| *i == id) {
            if lap < at + REST {
                return false;
            }
        }
        self.remarks.retain(|(i, _)| *i != id);
        self.remarks.push((id, lap));
        true
    }

    /// Les essais de setup n'ont pas de sens en course ni en qualif.
    fn testing(&self) -> bool {
        !matches!(self.kind, SessionKind::Race | SessionKind::Qualify)
    }

    fn racing(&self) -> bool {
        self.kind == SessionKind::Race
    }

    fn warming(&self) -> bool {
        !self.racing() && self.since_pit.is_some_and(|n| n < self.opening.warm_up)
    }

    /// Le tour en cours peut compter.
    fn flying(&self) -> bool {
        !self.lap.pitted && !self.lap.wide && !self.warming()
    }

    /// Avale une image et rend la phrase à dire maintenant, s'il y en a une.
    /// `now` est une horloge en ms qui ne recule jamais.
    pub fn frame(&mut self, now: u64, f: &Frame, progress: Progress) -> Option<Said> {
        // Après une pause, le temps passé ne compte pas.
        let dt = now.saturating_sub(self.now).min(100);
        self.now = now;
        if f.status != GameStatus::Live {
            self.last = Some(*f);
            self.traffic = None;
            self.spotter.pause(now);
            return self.answer(now);
        }
        self.kind = f.kind;
        if std::mem::take(&mut self.lost) {
            self.say("X3", &[]);
        }
        if !std::mem::replace(&mut self.greeted, true) {
            self.greet(f);
        }
        let before = self.last.map_or(0, |l| l.completed_laps);
        if self.racing() && f.completed_laps < before {
            self.race_again();
        }
        self.pits(f);
        self.around(f, dt);
        let left = self.clock.feed(now, f.time_left);
        self.left = left;
        if let Some(lap) = self.recorder.feed(f) {
            self.lap_done(lap, f, left, progress);
        } else {
            self.during(f, left);
        }
        self.progress = progress;
        self.culprit();
        self.driving();
        self.last = Some(*f);

        if let Some(said) = self.spot(f) {
            return Some(said);
        }
        if let Some(said) = self.answer(now) {
            return Some(said);
        }
        // Pendant qu'une voiture est à côté, seul le spotter parle.
        let alone = !self.spotter.busy() || self.config.muted.contains(&Family::Spotter);
        let window = self.quiet.window(now, f).filter(|_| alone);
        let (config, kind, flying) = (&self.config, self.kind, self.flying());
        let (line, text) = self
            .queue
            .next(now, window, self.pace, |l| config.allows(l, kind, flying))?;
        self.last_said = Some(text.clone());
        Some(Said {
            id: line.id,
            text,
            lap: self.recorder.laps().len() as u32 + 1,
            urgent: false,
        })
    }

    /// La course est relancée : les arrêts et les places repartent de zéro.
    fn race_again(&mut self) {
        let entry = self.stops.entry;
        let plan = std::mem::take(&mut self.stops.plan);
        self.stops = Stops::default();
        self.stops.entry = entry;
        self.duel = Duel::default();
        self.race = Race::default();
        self.follow(plan);
    }

    /// À appeler quand le jeu tourne mais n'envoie plus rien.
    pub fn silence(&mut self, now: u64) -> Option<Said> {
        let rolling = self
            .last
            .is_some_and(|f| f.status == GameStatus::Live && f.speed > 30.0);
        if self.lost || !rolling || now < self.now + LOST {
            return None;
        }
        self.lost = true;
        self.now = now;
        self.say("X2", &[]);
        let (config, kind) = (&self.config, self.kind);
        let (line, text) = self.queue.next(now, Some(u32::MAX), self.pace, |l| {
            config.allows(l, kind, false)
        })?;
        Some(Said {
            id: line.id,
            text,
            lap: self.recorder.laps().len() as u32 + 1,
            urgent: false,
        })
    }

    /// Le spotter parle à tout moment, même en plein virage.
    fn spot(&mut self, f: &Frame) -> Option<Said> {
        let racing = self.racing() && !self.race.finished;
        if racing {
            let said = self.duel.frame(f, self.traffic.clone(), &self.stops);
            self.tell_all(said);
        }
        let heard = self.spotter.frame(self.now, self.traffic.take(), racing);
        self.tell_all(heard.later);
        let (id, values) = heard.now?;
        let line = Line::find(id)?;
        // Un rappel ne vaut pas la peine de couper une phrase.
        if id == "G5" && self.queue.talking(self.now) {
            return None;
        }
        if !self.config.allows(line, self.kind, self.flying()) {
            return None;
        }
        let text = line.fill(0, &values);
        self.queue.shout(self.now, &text, self.pace);
        Some(Said {
            id: line.id,
            text,
            lap: self.recorder.laps().len() as u32 + 1,
            urgent: true,
        })
    }

    fn greet(&mut self, f: &Frame) {
        let o = &self.opening;
        let hello = [
            o.car.clone(),
            o.track.clone(),
            format!("{:.0}", f.road_temp),
        ];
        let (best, setup) = (o.best_ms, o.setup.clone());
        self.say("D1", &hello);
        match best {
            Some(ms) => self.say("D3", &[lap_time(ms)]),
            None => self.say("D2", &[]),
        }
        if let Some(name) = setup {
            self.say("D5", &[name]);
        }
        if f.wind_speed >= 20.0 {
            self.say("M4", &[format!("{:.0}", f.wind_speed)]);
        }
        self.weather = Some((f.road_temp, f.grip));
    }

    fn pits(&mut self, f: &Frame) {
        let was = self.last.is_some_and(|l| l.in_pit);
        if f.in_pit {
            self.lap.pitted = true;
            self.since_pit = Some(0);
            self.streak = 0;
            self.gums.pit();
        } else if was && self.warming() {
            self.say("D7", &[]);
        }
        if was && !f.in_pit {
            self.queue.forget(Family::Stand);
        }
        if !f.in_pit || f.speed > 5.0 || self.racing() {
            self.parked = None;
        } else if self.now >= *self.parked.get_or_insert(self.now) + PARKED {
            let laps = self.recorder.laps();
            let tried = |l: &LapView| {
                use LapStatus::*;
                !matches!(l.status, OutLap | WarmUp | Partial)
            };
            if laps[self.debriefed.min(laps.len())..].iter().any(tried) {
                self.debriefed = laps.len();
                self.debrief_due = true;
            }
        }
        // Le plein vient d'être fait.
        if self.last.is_some_and(|l| f.fuel > l.fuel + 1.0) {
            (self.fuel_said, self.fuel_short, self.fuel_checked) = (None, false, false);
        }
    }

    fn tell_all(&mut self, phrases: impl IntoIterator<Item = Phrase>) {
        for (id, values) in phrases {
            self.say(id, &values);
        }
    }

    /// Les pneus, la course et la piste autour de lui.
    fn around(&mut self, f: &Frame, dt: u64) {
        let racing = self.racing();
        let half = self.best.as_ref().map(|b| b.time_ms as u64 / 2);
        if !f.in_pit {
            let said = self.gums.frame(f, dt, half.unwrap_or(HALF_LAP), racing);
            self.tell_all(said);
        }
        let lap_ms = self.best.as_ref().map(|b| b.time_ms);
        let said = self
            .stops
            .frame(f, dt, racing && !self.race.finished, lap_ms);
        self.tell_all(said);
        if racing {
            let said = self.race.frame(f, dt);
            self.tell_all(said);
        }
        let said = self.marshal.frame(f, dt);
        self.tell_all(said);

        self.moving |= f.speed > 60.0;
        self.stuck = match f.speed < 5.0 && !f.in_pit && self.moving && !self.race.finished {
            true => self.stuck + dt,
            false => 0,
        };
        if self.stuck >= STUCK {
            self.moving = false;
            if self.fresh("A12") {
                self.say("A12", &[]);
            }
        }
    }

    /// Ce qui se passe pendant le tour.
    fn during(&mut self, f: &Frame, left: Option<i64>) {
        if f.tyres_out > 2 && !self.lap.wide {
            let counted = self.flying() && !self.racing() && f.speed > 30.0;
            self.lap.wide = true;
            if counted {
                self.say("C11", &[]);
            }
            if !self.lap.pitted && !self.warming() && f.speed > 30.0 {
                self.went_off(f.pos);
            }
        }
        self.warn(f);
        let sectors = self.recorder.sectors().to_vec();
        if sectors.len() > self.lap.sectors {
            self.lap.sectors = sectors.len();
            if self.flying() {
                self.sector(sectors.len() - 1, sectors[sectors.len() - 1]);
            }
        }
        if !self.lap.ahead && f.pos > 0.85 && f.pos < 0.97 && self.flying() {
            if let Some(d) = self.recorder.delta_ms().filter(|d| *d <= -NOTICEABLE) {
                self.lap.ahead = true;
                self.say("C10", &[gap(d)]);
            }
        }
        if let Some(left) = left.filter(|_| !self.racing() || f.timed_race) {
            self.time_left(left, f);
        }
    }

    fn time_left(&mut self, left: i64, f: &Frame) {
        // On n'annonce qu'un passage vu en direct, pas « 2 minutes » à 0:40.
        for minutes in [2, 5, 10] {
            let mark = minutes * 60_000;
            let passed = (mark - 5_000..=mark).contains(&left);
            if passed && self.minutes_said != Some(minutes) {
                self.minutes_said = Some(minutes);
                self.say("D11", &[minutes.to_string()]);
                if minutes == 2 && self.racing() && f.extra_lap {
                    self.say("R10", &[]);
                }
            }
        }
        let Some(best) = self
            .best
            .as_ref()
            .filter(|_| self.kind == SessionKind::Qualify)
        else {
            return;
        };
        let to_line = f64::from(best.time_ms) * f64::from(1.0 - f.pos);
        if to_line > left as f64 && f.pos > 0.02 && self.once.insert("D13") {
            self.say("D13", &[]);
        }
    }

    fn sector(&mut self, i: usize, time: i32) {
        let timed = |l: &&LapView| l.status == LapStatus::Valid && l.sectors.len() > i;
        let seen: Vec<i32> = self
            .recorder
            .laps()
            .iter()
            .filter(timed)
            .map(|l| l.sectors[i])
            .collect();
        let Some(reference) = self.best.as_ref().and_then(|b| b.sectors.get(i).copied()) else {
            return;
        };
        let name = (i + 1).to_string();
        let diff = time - reference;
        if seen.len() >= 2 && seen.iter().all(|t| time < *t) && diff > -NOTICEABLE {
            self.say("C9", &[name]);
        } else if diff <= -NOTICEABLE {
            self.say("C7", &[name, gap(diff)]);
        } else if diff >= NOTICEABLE {
            self.say("C8", &[name, gap(diff)]);
        }
    }

    fn lap_done(&mut self, lap: Lap, f: &Frame, left: Option<i64>, progress: Progress) {
        let whole = !self.lap.pitted && lap.status != LapStatus::Partial;
        self.lap = LapNotes {
            pitted: f.in_pit,
            ..LapNotes::default()
        };
        self.streak += 1;
        self.since_pit = match lap.status {
            LapStatus::OutLap => Some(1),
            LapStatus::InLap | LapStatus::Partial => None,
            _ => self.since_pit.map(|n| n + 1),
        };
        // En course, un tour lent est souvent dû au trafic : il reste un tour.
        let slow_in_race = lap.status == LapStatus::Slow && self.racing();
        match lap.status {
            LapStatus::Valid => self.valid_lap(lap),
            LapStatus::Slow if slow_in_race => self.say("C1", &[lap_time(lap.time_ms)]),
            LapStatus::Slow => self.say("C12", &[]),
            LapStatus::OutLap | LapStatus::WarmUp if !self.racing() => {
                let to_go = self
                    .opening
                    .warm_up
                    .saturating_sub(self.since_pit.unwrap_or(self.opening.warm_up));
                match to_go {
                    0 => self.say("D9", &[]),
                    n => self.say("D8", &[count(n as i32, "tour", "tours")]),
                }
            }
            LapStatus::OffTrack if !self.racing() => self.off_track(),
            _ => {}
        }
        let said = self.gums.lap_done(whole, self.racing());
        self.tell_all(said);
        if self.racing() {
            let best = self.best.as_ref().map(|b| lap_time(b.time_ms));
            let said = self.race.lap_done(f, best);
            self.tell_all(said);
        }
        self.trial(progress);
        if self.racing() && !self.race.finished {
            let tank = Tank {
                fuel: f.fuel,
                size: self.opening.tank,
                per_lap: self.per_lap(),
                to_go: self.race_left(f, left),
            };
            let said = self.stops.lap_done(f, tank);
            self.tell_all(said);
        }
        self.fuel(f, left);
        self.conditions(f);
        if let (Some(left), Some(best)) = (left, &self.best) {
            let last = self.kind == SessionKind::Qualify && left < i64::from(best.time_ms);
            if last && self.once.insert("D13") {
                self.say("D12", &[]);
            }
        }
        if !self.racing() && self.streak > 0 && self.streak.is_multiple_of(20) {
            self.say("H5", &[self.streak.to_string()]);
        }
    }

    fn valid_lap(&mut self, lap: Lap) {
        let time = lap.time_ms;
        if let (Some(a), Some(b)) = (lap.samples.first(), lap.samples.last()) {
            self.burnt.push(a.fuel - b.fuel);
        }
        let lap = Arc::new(lap);
        self.recent.push_back(lap.clone());
        if self.recent.len() > KEPT_LAPS {
            self.recent.pop_front();
        }
        self.look_at_driving();
        let before = self.best.clone();
        // Le record à battre : celui de l'historique, puis celui du jour.
        let record = self.opening.best_ms.map(|old| match &before {
            Some(b) => old.min(b.time_ms),
            None => old,
        });
        if before.as_ref().is_none_or(|b| time < b.time_ms) {
            self.quiet.learn(&lap);
            self.best = Some(lap.clone());
        }

        let said = lap_time(time);
        match (record, before) {
            (Some(old), _) if time < old => match milestone(old, time) {
                Some(mark) => self.say("C18", &[said, mark]),
                None => self.say("C3", &[said, gap(old - time)]),
            },
            (_, Some(best)) if time < best.time_ms => {
                self.say("C2", &[said]);
                if self.recorder.laps().len().is_multiple_of(2) {
                    self.say("H1", &[]);
                }
            }
            (_, Some(best)) if time - best.time_ms >= NOTICEABLE / 2 => {
                self.say("C4", &[said, gap(time - best.time_ms)]);
                if time - best.time_ms >= WORTH_A_LOOK {
                    let (send, receive) = channel();
                    let map = self.opening.map.clone();
                    // Le calcul prend plusieurs images : pas dans la lecture du jeu.
                    thread::spawn(move || send.send(culprit(&best, &lap, &map)));
                    self.study = Some(receive);
                }
            }
            _ => self.say("C1", &[said]),
        }
        self.trend();
    }

    /// Étudie les derniers tours à part, comme pour la perte du dernier.
    fn look_at_driving(&mut self) {
        let laps: Vec<Arc<Lap>> = self.recent.iter().cloned().collect();
        let (map, rpm) = (self.opening.map.clone(), self.opening.max_rpm);
        let pace = !self.racing();
        let (send, receive) = channel();
        thread::spawn(move || send.send(drive(&laps, &map, rpm, pace)));
        self.drive = Some(receive);
    }

    /// L'étude est prête : une seule remarque, la plus utile.
    fn driving(&mut self) {
        let Some(found) = self.drive.as_ref().and_then(|d| d.try_recv().ok()) else {
            return;
        };
        self.drive = None;
        let Some(found) = found else {
            return;
        };
        self.places = found.places;
        self.losses = found.losses;
        let lap = self.laps() as u32;
        // Il a écouté : ça se dit, et le virage peut être commenté à nouveau.
        let better = found
            .improved
            .iter()
            .find(|p| self.noted.iter().any(|(n, at)| n.same(p) && *at < lap));
        if let Some(place) = better {
            self.noted.retain(|(n, _)| !n.same(place));
            self.say("V12", std::slice::from_ref(&place.at));
            return;
        }
        if self.last_note.is_some_and(|at| lap < at + DIGEST) {
            return;
        }
        self.noted.retain(|(_, at)| lap < at + REST);
        for f in found.findings {
            let known = match &f.place {
                Some(place) => self.noted.iter().any(|(n, _)| n.same(place)),
                None => !self.fresh(f.id),
            };
            if known {
                continue;
            }
            self.noted.extend(f.place.map(|p| (p, lap)));
            self.last_note = Some(lap);
            self.say(f.id, &f.values);
            if let Some(id) = f.then {
                self.say(id, &[]);
            }
            return;
        }
    }

    /// Le pilote sort de la piste : est-ce toujours au même endroit ?
    fn went_off(&mut self, pos: f32) {
        let Some(place) = self.places.iter().find(|p| p.contains(pos)).cloned() else {
            return;
        };
        let lap = self.laps() as u32;
        self.exits.retain(|(_, at)| lap < at + REST);
        if self.exits.iter().any(|(p, _)| p.same(&place)) {
            self.say("V15", std::slice::from_ref(&place.at));
            self.beware = Some((place.clone(), lap + 1));
        }
        self.exits.push((place, lap));
    }

    /// Au tour suivant, rappelle le virage piégeux juste avant d'y arriver.
    fn warn(&mut self, f: &Frame) {
        let lap = self.laps() as u32;
        let (Some((place, from)), Some(best)) = (&self.beware, &self.best) else {
            return;
        };
        let ahead = (place.start - f.pos).rem_euclid(1.0) * best.time_ms as f32;
        if lap >= *from && WARNING.contains(&ahead) {
            let at = place.at.clone();
            self.beware = None;
            self.say("V16", &[at]);
        }
    }

    /// Une seule remarque sur l'ensemble des tours, la plus utile.
    fn trend(&mut self) {
        let laps = self.recorder.laps();
        let valid: Vec<&LapView> = laps
            .iter()
            .filter(|l| l.status == LapStatus::Valid)
            .collect();
        // Les derniers tours valides, s'ils se suivent.
        let row = |n: usize| -> Option<Vec<i32>> {
            let tail = &valid[valid.len().checked_sub(n)?..];
            let follow = tail.windows(2).all(|w| w[1].number == w[0].number + 1);
            follow.then(|| tail.iter().map(|l| l.time_ms).collect())
        };
        let steps =
            |times: Vec<i32>| -> Vec<i32> { times.windows(2).map(|w| w[1] - w[0]).collect() };
        let faster = row(4).is_some_and(|t| steps(t).iter().all(|d| *d <= -NOTICEABLE));
        let slower = row(5)
            .map(steps)
            .filter(|d| d.iter().all(|d| *d >= NOTICEABLE))
            .map(|d| d.iter().sum::<i32>() / d.len() as i32);
        let spread = row(MIN_LAPS).and_then(|t| Some(t.iter().max()? - t.iter().min()?));
        let ideal = ideal(&valid);
        let best = valid.iter().map(|l| l.time_ms).min();

        if faster && self.fresh("C16") {
            self.say("C16", &[]);
        } else if let Some(by) = slower.filter(|_| self.fresh("C17")) {
            let id = if self.gums.fading() { "P17" } else { "C17" };
            self.say(id, &[gap(by)]);
        } else if let Some(s) = spread.filter(|s| *s <= 300 && self.fresh("C13")) {
            self.say("C13", &[gap(s)]);
        } else if let Some(s) = spread.filter(|s| *s > 1_000 && !self.racing() && self.fresh("C14"))
        {
            self.say("C14", &[gap(s)]);
        } else if let (Some(ideal), Some(best)) = (ideal, best) {
            if best - ideal >= 2 * NOTICEABLE && !self.racing() && self.fresh("C15") {
                self.say("C15", &[lap_time(ideal)]);
            }
        }
    }

    fn off_track(&mut self) {
        let laps = self.recorder.laps();
        let wide = |l: &&LapView| l.status == LapStatus::OffTrack;
        let recent = laps.iter().rev().take(5).filter(wide).count();
        let good = laps
            .iter()
            .rev()
            .skip(1)
            .take_while(|l| l.status == LapStatus::Valid)
            .count();
        if recent >= 3 {
            if self.fresh("H4") {
                self.say("H4", &[recent.to_string()]);
            }
        } else if good >= MIN_LAPS {
            self.say("H3", &[]);
        }
    }

    fn trial(&mut self, now: Progress) {
        if !self.testing() || self.progress.done {
            return;
        }
        if self.trying && now.valid == MIN_LAPS as u32 && self.progress.valid < now.valid {
            self.trial_due = true;
        }
        let left = now.target.saturating_sub(now.valid);
        let laps = count(left as i32, "tour valide", "tours valides");
        let status = self.recorder.laps().last().map(|l| l.status);
        if now.done {
            if now.valid >= now.target {
                self.say("S4", &[]);
                if self.trying {
                    self.say("S9", &[]);
                }
            }
        } else if now.valid > self.progress.valid {
            self.say("S2", &[laps]);
        } else if now.valid > 0 && matches!(status, Some(LapStatus::OffTrack | LapStatus::Slow)) {
            self.say("S3", &[laps]);
        }
    }

    /// Consommation récente, en litres par tour.
    fn per_lap(&self) -> Option<f32> {
        let recent = &self.burnt[self.burnt.len().saturating_sub(5)..];
        let mean = recent.iter().sum::<f32>() / recent.len().max(1) as f32;
        // Presque rien : la consommation est coupée dans le jeu.
        (recent.len() >= 2 && mean >= 0.05).then_some(mean)
    }

    fn fuel(&mut self, f: &Frame, left: Option<i64>) {
        let Some(per_lap) = self.per_lap() else {
            return;
        };
        if self.once.insert("E1") {
            let unit = if per_lap < 1.95 { "litre" } else { "litres" };
            self.say("E1", &[format!("{} {unit}", decimal(per_lap))]);
        }
        let laps = f.fuel / per_lap;
        let to_go = self.race_left(f, left);
        if let Some(to_go) = to_go {
            if to_go == 0 {
                return;
            }
            // Un demi-tour de marge.
            let missing = (to_go as f32 + 0.5) * per_lap - f.fuel;
            if missing > 0.0 {
                if !std::mem::replace(&mut self.fuel_short, true) {
                    let litres = count(missing.ceil() as i32, "litre", "litres");
                    self.say("E6", &[litres]);
                    if missing < 0.08 * to_go as f32 * per_lap {
                        let save = (missing / to_go as f32).max(0.1);
                        self.say("E7", &[decimal(save)]);
                    }
                }
            } else {
                if std::mem::take(&mut self.fuel_short) {
                    self.say("E8", &[]);
                    self.fuel_checked = true;
                } else if self.half_done(f, to_go) && !self.fuel_checked {
                    self.fuel_checked = true;
                    self.say("E5", &[]);
                }
                // De quoi finir : le compte à rebours n'apporte rien.
                return;
            }
        }
        if self.stops.due() {
            // L'arrêt au stand est déjà annoncé.
            return;
        }
        let whole = laps as u32;
        let mark = [1, 2, 3, 5, 10].into_iter().find(|m| whole <= *m);
        let Some(mark) = mark.filter(|m| self.fuel_said.is_none_or(|s| *m < s)) else {
            return;
        };
        self.fuel_said = Some(mark);
        match whole {
            0 | 1 => self.say("E4", &[]),
            2 | 3 => self.say("E3", &[whole.to_string()]),
            _ => self.say("E2", &[whole.to_string()]),
        }
    }

    /// Durée moyenne d'un tour valide, en ms.
    fn mean_lap(&self) -> Option<f64> {
        let laps = self.recorder.laps().iter();
        let times: Vec<_> = laps
            .filter(|l| l.status == LapStatus::Valid)
            .map(|l| f64::from(l.time_ms))
            .collect();
        (!times.is_empty()).then(|| times.iter().sum::<f64>() / times.len() as f64)
    }

    /// Tours qu'il reste à faire en course, celui qui commence compris.
    fn race_left(&self, f: &Frame, left: Option<i64>) -> Option<u32> {
        if !self.racing() {
            return None;
        }
        if f.race_laps > 0 && !f.timed_race {
            return Some(f.race_laps.saturating_sub(f.completed_laps));
        }
        let left = left.filter(|_| f.timed_race)?;
        let mean = self.mean_lap()?;
        Some((left as f64 / mean).ceil() as u32 + u32::from(f.extra_lap))
    }

    fn half_done(&self, f: &Frame, to_go: u32) -> bool {
        f.completed_laps >= to_go
    }

    fn conditions(&mut self, f: &Frame) {
        let Some((road, grip)) = self.weather else {
            return;
        };
        let warmer = f.road_temp - road;
        if warmer.abs() >= 3.0 {
            self.weather = Some((f.road_temp, grip));
            let id = if warmer > 0.0 { "M1" } else { "M2" };
            self.say(id, &[format!("{:.0}", warmer.abs())]);
        } else if grip > 0.0 && f.grip - grip >= 0.0099 {
            self.weather = Some((road, f.grip));
            self.say("M3", &[format!("{:.0}", f.grip * 100.0)]);
        }
    }

    /// Le calcul est prêt : où est passé le temps du dernier tour ?
    fn culprit(&mut self) {
        let Some(found) = self.study.as_ref().and_then(|s| s.try_recv().ok()) else {
            return;
        };
        self.study = None;
        match found {
            Some(corner) => self.say("C5", &[corner]),
            None => self.say("C6", &[]),
        }
    }
}

/// Le virage qui explique à lui seul plus de la moitié de la perte.
fn culprit(best: &Lap, last: &Lap, map: &TrackMap) -> Culprit {
    let both = [best, last].map(|l| (l, LapStatus::Valid));
    let analysis = stintlab_engine::analyse(both, map)?;
    let lost = (last.time_ms - best.time_ms) as f32;
    let (corner, loss) = analysis
        .corners
        .iter()
        .filter_map(|c| match c.passes.as_slice() {
            [a, b] => Some((&c.corner, b.time_ms - a.time_ms)),
            _ => None,
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    (loss > CULPRIT * lost).then(|| Place::new(corner).at)
}

/// Le meilleur de chaque secteur, mis bout à bout.
fn ideal(valid: &[&LapView]) -> Option<i32> {
    let sectors = valid.first()?.sectors.len();
    if sectors < 2 || valid.len() < MIN_LAPS || valid.iter().any(|l| l.sectors.len() != sectors) {
        return None;
    }
    (0..sectors)
        .map(|i| valid.iter().map(|l| l.sectors[i]).min())
        .sum()
}

/// La seconde entière franchie par un record : « la minute 48 ».
fn milestone(old: i32, new: i32) -> Option<String> {
    let mark = (new / 1_000 + 1) * 1_000;
    if old < mark {
        return None;
    }
    let (minutes, seconds) = (mark / 60_000, mark / 1_000 % 60);
    Some(match (minutes, seconds) {
        (0, s) => format!("les {s} secondes"),
        (1, 0) => "la minute".into(),
        (1, s) => format!("la minute {s}"),
        (m, 0) => format!("les {m} minutes"),
        (m, s) => format!("les {m} minutes {s}"),
    })
}

/// La même piste : ce qu'on y a appris sert encore.
fn same_track(old: &Opening, new: &Opening) -> bool {
    !old.track.is_empty() && old.track == new.track
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

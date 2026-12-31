//! Relie la source de télémétrie, le découpage en tours et l'enregistrement.

use crate::demo::DemoSource;
use crate::setups::{DemoGarage, SetupRef, TrialJob};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use stintlab_coach::{
    calls, Change, Coach, Config, Debrief, Family, Level, Opening, Plan, Progress, Question, Said,
    Trial, LINES, TOPICS,
};
use stintlab_connector_ac::{
    read_setup, tyre_target, AcSource, CarSpec, Install, SetupDir, SpotterState,
};
use stintlab_core::setup::{IdealPressure, Kind};
use stintlab_core::{
    CarLook, Feeling, Frame, GameStatus, Lap, LapStatus, Point, Recorder, Sample, SessionInfo,
    SessionKind, Source, StintState, StintView, TrackMap, Tyre, Weather, DEFAULT_TARGET_LAPS,
    DEFAULT_WARM_UP,
};
use stintlab_engine::{Advice, Analysis, Gearing, Move, Race, RaceView};
use stintlab_storage::{read_samples, Mark, Place, StintRow, Storage, StoredLap, StoredSetup};
use stintlab_streamdeck::{Link, PluginState};
use stintlab_voice::{Tone, Voice};
use stintlab_wheel::{Button, Wheel};

const GAME_DIR: &str = "ac_dir";
const SETUPS_DIR: &str = "setups_dir";
const TARGET_LAPS: &str = "target_laps";
const SOUND: &str = "sound";
const WARM_UP: &str = "warm_up";
const ASSISTANT: &str = "assistant";
/// Temps laissé à la voix naturelle pour calculer une phrase pendant le jeu.
const RENDER_MS: u32 = 1_500;
/// Phrases gardées pour les relire après le stint.
const SAID_KEPT: usize = 200;

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Le réglage d'un bouton s'arrête si l'écran ne demande plus rien depuis.
const CATCHING: Duration = Duration::from_secs(1);

fn outline_key(track: &str, layout: &str) -> String {
    format!("outline:{track}:{layout}")
}

/// Sans image depuis ce délai, « en piste » n'est plus crédible.
const FRESH: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StintAction {
    Pause,
    Resume,
    Finish,
    New,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    /// Le jeu n'est pas lancé.
    Waiting,
    /// Le jeu est là, mais pas en piste.
    Menu,
    Replay,
    Pause,
    Live,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
    /// Dossiers de la voiture et de sa livrée : ils disent quel modèle montrer.
    pub car: String,
    pub skin: String,
    pub car_name: String,
    pub track_name: String,
    pub kind: SessionKind,
    pub max_rpm: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveView {
    pub current_ms: i32,
    pub pos: f32,
    pub x: f32,
    pub z: f32,
    pub in_pit: bool,
    pub speed: f32,
    pub gear: i32,
    pub rpm: u32,
    pub gas: f32,
    pub brake: f32,
    pub steer: f32,
    pub fuel: f32,
    pub tyres: [Tyre; 4],
    /// Nom de la gomme montée, tel que la voiture le donne.
    pub compound: String,
    pub air_temp: f32,
    pub road_temp: f32,
    pub grip: f32,
    pub wind_speed: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub connection: Connection,
    pub demo: bool,
    /// Faux si le dossier d'Assetto Corsa n'a pas été trouvé.
    pub game_found: bool,
    /// Setup déclaré pour le stint en cours.
    pub setup: Option<String>,
    pub session: Option<SessionView>,
    pub stint: StintView,
    pub live: Option<LiveView>,
    /// Change à chaque nouveau tracé : l'écran sait quand le redemander.
    pub map_version: u32,
    /// Dernier problème d'enregistrement.
    pub error: Option<String>,
    /// Absent hors course.
    pub race: Option<RaceView>,
    /// Dernière phrase de l'assistant vocal.
    pub said: Option<Said>,
    pub assistant_on: bool,
}

/// Une question posée avec un bouton du volant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub button: Button,
    pub question: Question,
}

/// Les choix du pilote pour l'assistant vocal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Assistant {
    #[serde(flatten)]
    pub config: Config,
    /// Sans choix, la première voix disponible.
    pub voice: Option<String>,
    pub rate: f32,
    pub volume: f32,
    /// La voix passe dans une radio de stand.
    pub radio: bool,
    pub buttons: Vec<Binding>,
}

impl Default for Assistant {
    fn default() -> Self {
        Assistant {
            config: Config::default(),
            voice: None,
            rate: 1.0,
            volume: 1.0,
            radio: true,
            buttons: Vec::new(),
        }
    }
}

impl Assistant {
    pub fn tone(&self) -> Tone {
        Tone {
            voice: self.voice.clone(),
            rate: self.rate,
            volume: self.volume,
            radio: self.radio,
        }
    }
}

/// Où en est le module spotter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SpotterView {
    /// `None` si le jeu est introuvable.
    pub state: Option<SpotterState>,
    /// Il voit les voitures en ce moment.
    pub seeing: bool,
}

/// Où en est l'extension Stream Deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StreamDeckView {
    pub state: PluginState,
    /// Ses touches suivent StintLab en ce moment.
    pub connected: bool,
}

/// Une phrase du catalogue, à écouter depuis les paramètres.
#[derive(Debug, Clone, Serialize)]
pub struct LineView {
    pub id: &'static str,
    pub family: Family,
    pub level: Level,
    /// Faux si elle dépend d'un signal du jeu à confirmer en piste.
    pub proven: bool,
    pub text: String,
}

pub fn line_views() -> Vec<LineView> {
    LINES
        .iter()
        .map(|l| LineView {
            id: l.id,
            family: l.family,
            level: l.level,
            proven: l.proven(),
            text: l.example(),
        })
        .collect()
}

/// Un stint analysé, prêt à afficher.
#[derive(Debug, Clone, Serialize)]
pub struct StintAnalysis {
    /// Absent tant que le stint n'est pas en base, ou en démonstration.
    pub stint_id: Option<i64>,
    pub car_name: String,
    pub track_name: String,
    /// `None` si le stint n'a aucun tour valide.
    pub analysis: Option<Analysis>,
    pub feelings: HashMap<u32, Feeling>,
    pub marks: Vec<Mark>,
    /// Setup utilisé pendant le stint.
    pub setup: Option<SetupRef>,
    pub ideal_pressure: Option<IdealPressure>,
    /// Le meilleur conseil d'abord. Vide si le setup du stint est inconnu.
    pub advice: Vec<Advice>,
    /// Absent si le régime maxi de la voiture est inconnu.
    pub gearing: Option<Gearing>,
    /// La boîte se règle-t-elle ? `None` si les limites de la voiture sont
    /// inconnues.
    pub gears_adjustable: Option<bool>,
    /// Contenance du réservoir en litres, 0 si inconnue.
    pub tank: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Settings {
    pub game_dir: Option<String>,
    pub setups_dir: String,
    pub setups_found: bool,
    pub target: u32,
    pub warm_up: u32,
    /// Un bip quand les tours valides sont atteints.
    pub sound: bool,
    /// Place prise par l'historique, en octets.
    pub used: u64,
}

/// Les données d'une analyse, réunies d'un coup pour que le calcul se fasse
/// sans bloquer la télémétrie.
pub struct AnalysisJob {
    stint_id: Option<i64>,
    car_name: String,
    track_name: String,
    pub(crate) map: TrackMap,
    laps: Laps,
    feelings: HashMap<u32, Feeling>,
    marks: Vec<Mark>,
    pub(crate) setup: Option<StoredSetup>,
    pub(crate) spec: Option<CarSpec>,
    tried: Vec<Move>,
    max_rpm: u32,
    tank: f32,
}

enum Laps {
    Memory(Vec<(Arc<Lap>, LapStatus)>),
    Files(Vec<StoredLap>),
}

impl AnalysisJob {
    /// Lit la télémétrie, sauf si elle est déjà en mémoire.
    pub(crate) fn laps(&self) -> Result<Vec<(Arc<Lap>, LapStatus)>, String> {
        let files = match &self.laps {
            Laps::Memory(laps) => return Ok(laps.clone()),
            Laps::Files(files) => files,
        };
        let valid = |l: &StoredLap| l.row.status == LapStatus::Valid;
        let kept: Vec<_> = files.iter().filter(|l| l.file.exists()).collect();
        if !kept.iter().any(|l| valid(l)) && files.iter().any(valid) {
            return Err(
                "La télémétrie de ce stint a été nettoyée, il n’en reste que les chronos.".into(),
            );
        }
        kept.into_iter()
            .filter_map(|l| match read_samples(&l.file) {
                // Un tour écarté se montre s'il est lisible, sans rien bloquer.
                Err(_) if !valid(l) => None,
                samples => Some((l, samples)),
            })
            .map(|(l, samples)| {
                let lap = Lap {
                    number: l.row.number,
                    time_ms: l.row.time_ms,
                    sectors: l.row.sectors.clone(),
                    status: l.row.status,
                    weather: l.row.weather,
                    samples: samples.map_err(text)?,
                };
                Ok((Arc::new(lap), l.row.status))
            })
            .collect()
    }

    pub fn run(self) -> Result<StintAnalysis, String> {
        let laps = self.laps()?;
        let laps = || laps.iter().map(|(lap, status)| (lap.as_ref(), *status));
        let analysis = stintlab_engine::analyse(laps(), &self.map);
        let gearing = stintlab_engine::gearing(laps(), self.max_rpm);
        let setup = self
            .setup
            .as_ref()
            .map(|s| read_setup(&s.text, self.spec.as_ref()));
        let gears_adjustable = setup.as_ref().filter(|s| s.limits_known).map(|s| {
            let gears = |k| matches!(k, Kind::Gear | Kind::FinalGear);
            s.settings.iter().any(|s| gears(s.kind))
        });
        let advice = match (&analysis, &setup) {
            (Some(a), Some(s)) => stintlab_engine::advise(a, &self.feelings, s, &self.tried),
            _ => Vec::new(),
        };
        Ok(StintAnalysis {
            stint_id: self.stint_id,
            car_name: self.car_name,
            track_name: self.track_name,
            analysis,
            feelings: self.feelings,
            marks: self.marks,
            ideal_pressure: setup.and_then(|s| s.ideal_pressure),
            setup: self.setup.as_ref().map(SetupRef::from),
            advice,
            gearing,
            gears_adjustable,
            tank: self.tank,
        })
    }
}

/// Un stint terminé de la démonstration, qui n'existe qu'en mémoire.
struct DemoStint {
    laps: Vec<(Arc<Lap>, LapStatus)>,
    feelings: HashMap<u32, Feeling>,
    marks: Vec<Mark>,
    setup: Option<StoredSetup>,
}

/// La session en cours et ses lignes en base, créées au premier tour bouclé.
pub(crate) struct Current {
    pub(crate) info: SessionInfo,
    kind: SessionKind,
    pub(crate) view: SessionView,
    session_id: Option<i64>,
    pub(crate) stint_id: Option<i64>,
    /// Setup du stint en cours, avec son contenu au début du stint.
    pub(crate) setup: Option<StoredSetup>,
}

pub struct Engine {
    pub(crate) source: Box<dyn Source>,
    pub(crate) demo: bool,
    pub(crate) install: Option<Install>,
    /// Dossier des setups du joueur.
    pub(crate) setups: SetupDir,
    pub(crate) demo_garage: Option<DemoGarage>,
    demo_past: Vec<DemoStint>,
    pub(crate) demo_tried: Vec<Move>,
    pub(crate) storage: Storage,
    target: u32,
    warm_up: u32,
    recorder: Recorder,
    /// Tours du stint en cours, avec leur télémétrie.
    laps: Vec<Arc<Lap>>,
    /// Ressentis du stint en cours, y compris ceux de la démonstration.
    feelings: HashMap<u32, Feeling>,
    /// Repères du stint en cours, avec le chrono au moment de l'appui.
    marks: Vec<(Mark, i32)>,
    pub(crate) current: Option<Current>,
    connected: bool,
    last: Option<(Frame, Instant)>,
    look: CarLook,
    race: Race,
    /// Dernière fois que le spotter a vu les voitures.
    spotted: Option<Instant>,
    map: TrackMap,
    map_version: u32,
    /// Tracé pris d'un tour qui n'était pas valide, à remplacer.
    map_rough: bool,
    error: Option<String>,
    pub(crate) assistant: Assistant,
    coach: Coach,
    /// Bilan du stint en cours, calculé à part.
    debrief: Option<Receiver<(StintAnalysis, Option<Trial>)>>,
    /// Le setup essayé, comparé au précédent pendant que le pilote roule.
    trial: Option<Receiver<Trial>>,
    /// Tours du stint au dernier bilan.
    debriefed: usize,
    voice: Voice,
    wheel: Wheel,
    stream_deck: Link,
    /// L'écran attend un bouton : depuis quand, et celui qu'il a eu.
    catching: Option<(Instant, Option<Button>)>,
    said: VecDeque<Said>,
    /// Origine des temps de l'assistant.
    started: Instant,
    /// Avance donnée au temps par les tests, qui roulent sans attendre.
    #[cfg(test)]
    ahead: Duration,
}

impl Engine {
    /// `setups` : là où Assetto Corsa range les setups par défaut.
    /// `voices` : le dossier des voix naturelles.
    /// `data` : celui de StintLab.
    pub fn new(storage: Storage, setups: PathBuf, voices: PathBuf, data: &Path) -> Self {
        let read = |key| storage.setting(key).ok().flatten();
        let install = read(GAME_DIR).and_then(Install::at).or_else(Install::find);
        let setups = read(SETUPS_DIR).map_or(setups, PathBuf::from);
        let mut engine = Engine::with_source(
            Box::new(AcSource::default()),
            storage,
            install,
            SetupDir::new(setups),
        );
        engine.voice = Voice::start(engine.assistant.tone(), voices);
        engine.wheel = Wheel::listen();
        engine.listen_keys();
        // Sans ce lien, seules les touches du Stream Deck ne marchent pas.
        engine.stream_deck = Link::open(data).unwrap_or_default();
        engine.ready_spotter();
        engine
    }

    fn with_source(
        source: Box<dyn Source>,
        storage: Storage,
        install: Option<Install>,
        setups: SetupDir,
    ) -> Self {
        let number = |key| storage.setting(key).ok().flatten()?.parse().ok();
        let target = number(TARGET_LAPS).unwrap_or(DEFAULT_TARGET_LAPS);
        let warm_up = number(WARM_UP).unwrap_or(DEFAULT_WARM_UP);
        let assistant: Assistant = storage
            .setting(ASSISTANT)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let mut coach = Coach::new(Config::default());
        coach.configure(assistant.config.clone(), assistant.rate, RENDER_MS);
        Engine {
            source,
            demo: false,
            install,
            setups,
            demo_garage: None,
            demo_past: Vec::new(),
            demo_tried: Vec::new(),
            storage,
            target,
            warm_up,
            recorder: Recorder::new(target, warm_up),
            laps: Vec::new(),
            feelings: HashMap::new(),
            marks: Vec::new(),
            current: None,
            connected: false,
            last: None,
            look: CarLook::default(),
            race: Race::default(),
            spotted: None,
            map: TrackMap::default(),
            map_version: 0,
            map_rough: false,
            error: None,
            assistant,
            coach,
            debrief: None,
            trial: None,
            debriefed: 0,
            voice: Voice::silent(),
            wheel: Wheel::silent(),
            stream_deck: Link::default(),
            catching: None,
            said: VecDeque::new(),
            started: Instant::now(),
            #[cfg(test)]
            ahead: Duration::ZERO,
        }
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    /// De quoi lire le modèle 3D de la voiture en cours ou de la dernière :
    /// le jeu, la voiture et sa livrée, vide si elle est inconnue.
    pub fn shown_car(&self) -> Option<(Install, String, String)> {
        let install = self.install.clone().filter(|_| !self.demo)?;
        let skin = self.current.as_ref().map(|c| c.view.skin.clone());
        Some((install, self.place().ok()?.car, skin.unwrap_or_default()))
    }

    pub fn track_map(&self) -> &TrackMap {
        &self.map
    }

    pub fn tick(&mut self) {
        for button in self.wheel.pressed() {
            self.press(button);
        }
        for question in self.stream_deck.asked() {
            self.ask(question);
        }
        if matches!(self.catching, Some((since, _)) if since.elapsed() >= CATCHING) {
            self.catching = None;
            self.listen_keys();
        }
        let frame = self.source.poll();
        let info = self.source.session();
        let supplies = self.source.supplies();
        self.connected = info.is_some();
        let traffic = self.source.traffic();
        if let Some(traffic) = &traffic {
            self.spotted = Some(Instant::now());
            self.coach.see(traffic.clone());
        }
        let (Some(frame), Some(info)) = (frame, info) else {
            if self.connected {
                let said = self.coach.silence(self.now());
                self.speak(said);
            }
            let said = self.coach.answer(self.now());
            self.speak(said);
            return;
        };
        self.last = Some((frame, Instant::now()));
        let look = self.source.look();
        let refit = look != self.look;
        self.look = look;
        if frame.status != GameStatus::Live {
            let said = self.coach.frame(self.now(), &frame, self.progress());
            self.speak(said);
            return;
        }
        let same = |c: &Current| c.info == info && c.kind == frame.kind;
        if !self.current.as_ref().is_some_and(same) {
            self.open_session(info, frame.kind);
        } else if refit {
            self.fit_tyres();
        }
        self.coach.stock(supplies.clone());
        self.race.supplies(supplies);
        self.race.frame(&frame, traffic);
        if let Some(lap) = self.recorder.feed(&frame) {
            self.learn_outline(&lap);
            self.place_marks(&lap);
            if !self.demo {
                self.error = self.save(&lap).err().map(|e| e.to_string());
                if self.error.is_some() {
                    self.coach.tell("X5");
                }
            }
            self.laps.push(Arc::new(lap));
        }
        let said = self.coach.frame(self.now(), &frame, self.progress());
        self.speak(said);
        if self.coach.wants_debrief() {
            self.start_debrief();
        }
        self.end_debrief();
        if self.coach.wants_trial() {
            self.start_trial();
        }
        if let Some(trial) = self.trial.as_ref().and_then(|t| t.try_recv().ok()) {
            self.trial = None;
            self.coach.trial_news(&trial);
        }
    }

    /// Un bouton du volant vient d'être enfoncé.
    fn press(&mut self, button: Button) {
        if let Some((_, caught)) = &mut self.catching {
            caught.get_or_insert(button);
            return;
        }
        let bound = self.assistant.buttons.iter().find(|b| b.button == button);
        if let Some(question) = bound.map(|b| b.question) {
            self.ask(question);
        }
    }

    fn ask(&mut self, question: Question) {
        match question {
            Question::Mark => {
                let pos = self.keep_mark();
                self.coach.mark(self.now(), pos);
            }
            _ => self.coach.ask(self.now(), question),
        }
    }

    /// Retient l'endroit où est la voiture, si le stint s'enregistre.
    fn keep_mark(&mut self) -> Option<f32> {
        let (frame, _) = self.last.filter(|(_, at)| at.elapsed() < FRESH)?;
        let rolling = matches!(frame.status, GameStatus::Live | GameStatus::Pause);
        let stint = self.current.as_ref()?.stint_id;
        if !rolling || self.recorder.state() != StintState::Running {
            return None;
        }
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let mark = Mark {
            id: since.ok()?.as_millis() as i64,
            lap: None,
            pos: frame.pos,
        };
        // Avant le premier tour bouclé, le stint n'est pas encore en base.
        if let Some(stint) = stint.filter(|_| !self.demo) {
            if let Err(e) = self.storage.set_mark(stint, &mark) {
                self.error = Some(e.to_string());
                return None;
            }
        }
        self.marks.push((mark, frame.current_ms));
        Some(frame.pos)
    }

    /// Donne leur tour aux repères posés pendant celui-ci. Un tour abandonné
    /// n'arrive jamais ici : ses repères restent sans tour.
    fn place_marks(&mut self, lap: &Lap) {
        for (mark, ms) in self.marks.iter_mut().filter(|(m, _)| m.lap.is_none()) {
            let here = |s: &Sample| s.time_ms == *ms as f32 && s.pos == mark.pos;
            if lap.samples.iter().any(here) {
                mark.lap = Some(lap.number);
            }
        }
    }

    fn live_marks(&self) -> Vec<Mark> {
        self.marks.iter().map(|(m, _)| *m).collect()
    }

    /// Sans numéro de stint, c'est celui en cours.
    pub fn delete_mark(&mut self, stint: Option<i64>, id: i64) -> Result<(), String> {
        let past = stint.and_then(Self::demo_index);
        if let Some(past) = past.and_then(|i| self.demo_past.get_mut(i)) {
            past.marks.retain(|m| m.id != id);
            return Ok(());
        }
        let stint = stint.filter(|id| *id != 0);
        let current = self.current.as_ref().and_then(|c| c.stint_id);
        if let Some(stint) = stint.or(current) {
            self.storage.delete_mark(stint, id).map_err(text)?;
        }
        if stint.is_none() || stint == current {
            self.marks.retain(|(m, _)| m.id != id);
        }
        Ok(())
    }

    /// Le bouton que le pilote veut choisir, dès qu'il l'enfonce. L'écran le
    /// redemande jusqu'à l'avoir.
    pub fn catch_button(&mut self) -> Option<Button> {
        let running = self.catching.take();
        let caught = running
            .filter(|(since, _)| since.elapsed() < CATCHING)
            .and_then(|(_, caught)| caught);
        if caught.is_none() {
            self.catching = Some((Instant::now(), None));
            self.wheel.all_keys();
        } else {
            self.listen_keys();
        }
        caught
    }

    fn listen_keys(&self) {
        let bound = self.assistant.buttons.iter().map(|b| &b.button);
        self.wheel.keep_keys(bound);
    }

    /// Met à jour les touches du Stream Deck.
    pub fn show_keys(&self) {
        self.stream_deck.show(&self.coach.faces(self.now()));
    }

    pub fn stream_deck_connected(&self) -> bool {
        self.stream_deck.connected()
    }

    fn start_trial(&mut self) {
        let Some(job) = self.trial_job() else {
            return;
        };
        let (send, receive) = channel();
        thread::spawn(move || job.run().map(|trial| send.send(trial)));
        self.trial = Some(receive);
    }

    /// Le pilote s'est arrêté au stand : analyse le stint comme le ferait
    /// l'écran Analyser, sans bloquer la lecture du jeu.
    fn start_debrief(&mut self) {
        if self.laps.is_empty() || self.laps.len() == self.debriefed {
            return;
        }
        self.debriefed = self.laps.len();
        let Ok(Some(job)) = self.analysis_job(None) else {
            return;
        };
        let trial = self.trial_job();
        let (send, receive) = channel();
        thread::spawn(move || {
            if let Ok(found) = job.run() {
                let _ = send.send((found, trial.and_then(TrialJob::run)));
            }
        });
        self.debrief = Some(receive);
    }

    fn end_debrief(&mut self) {
        let Some((found, trial)) = self.debrief.as_ref().and_then(|d| d.try_recv().ok()) else {
            return;
        };
        self.debrief = None;
        // Une boîte fixe ne se règle pas : inutile d'en parler.
        let fixed = found.gears_adjustable == Some(false);
        self.coach.debrief(&Debrief {
            analysis: found.analysis.as_ref(),
            advice: found.setup.is_some().then_some(&found.advice[..]),
            gearing: found.gearing.as_ref().filter(|_| !fixed),
            trial: trial.as_ref(),
        });
    }

    fn now(&self) -> u64 {
        let elapsed = self.started.elapsed();
        #[cfg(test)]
        let elapsed = elapsed + self.ahead;
        elapsed.as_millis() as u64
    }

    fn progress(&self) -> Progress {
        Progress {
            valid: self.recorder.valid(),
            target: self.target,
            done: self.recorder.state() == StintState::Done,
        }
    }

    fn speak(&mut self, said: Option<Said>) {
        for text in self.coach.drafts() {
            self.voice.prepare(text);
        }
        let Some(said) = said else {
            return;
        };
        match said.urgent {
            true => self.voice.call(&said.text),
            false => self.voice.say(&said.text),
        }
        if self.said.len() == SAID_KEPT {
            self.said.pop_front();
        }
        self.said.push_back(said);
    }

    /// Tout ce que l'assistant a dit, le plus récent d'abord.
    pub fn said(&self) -> Vec<Said> {
        self.said.iter().rev().cloned().collect()
    }

    pub fn set_assistant(&mut self, assistant: Assistant) -> Result<(), String> {
        let kept = serde_json::to_string(&assistant).map_err(text)?;
        self.storage.set_setting(ASSISTANT, &kept).map_err(text)?;
        self.coach
            .configure(assistant.config.clone(), assistant.rate, RENDER_MS);
        if !assistant.config.on {
            self.voice.hush();
        }
        self.voice.set_tone(assistant.tone());
        self.assistant = assistant;
        self.listen_keys();
        Ok(())
    }

    /// Fait calculer d'avance les appels du spotter, s'il peut servir.
    fn ready_spotter(&self) {
        let added = |i: &Install| i.spotter() == SpotterState::Installed;
        if self.demo || self.install.as_ref().is_some_and(added) {
            self.voice.keep(calls());
        }
    }

    pub fn spotter(&self) -> SpotterView {
        SpotterView {
            state: self.install.as_ref().map(Install::spotter),
            seeing: !self.demo && self.spotted.is_some_and(|at| at.elapsed() < FRESH),
        }
    }

    /// Ajoute le module spotter au jeu, ou l'enlève.
    pub fn set_spotter(&mut self, on: bool) -> Result<SpotterView, String> {
        let install = self.install.as_ref();
        let install = install.ok_or("Le dossier d’Assetto Corsa est introuvable.")?;
        match on {
            true => install.add_spotter(),
            false => install.remove_spotter(),
        }
        .map_err(text)?;
        self.ready_spotter();
        Ok(self.spotter())
    }

    /// Relit les voix installées.
    pub fn refresh_voices(&self) {
        self.voice.set_tone(self.assistant.tone());
    }

    /// Fait entendre une phrase, même si l'assistant est coupé.
    pub fn try_line(&self, id: &str) {
        let line = LINES.iter().find(|l| l.id == id).map(|l| l.example());
        let answer = TOPICS.iter().find(|t| t.id == id);
        if let Some(text) = line.or_else(|| Some(answer?.example.into())) {
            self.voice.say(&text);
        }
    }

    /// Le pilote garde le setup qu'il vient d'essayer.
    pub fn announce_kept(&mut self) {
        self.coach.tell("T41");
    }

    /// Les arrêts prévus pour cette voiture sur ce circuit.
    pub fn race_plan(&self) -> Option<Plan> {
        let kept = self.storage.setting(&self.plan_key()?).ok()??;
        serde_json::from_str(&kept).ok()
    }

    /// `None` : le pilote ne suit plus de plan.
    pub fn set_race_plan(&mut self, plan: Option<Plan>) -> Result<(), String> {
        let key = self.plan_key().ok_or("Roule d'abord quelques mètres.")?;
        let kept = serde_json::to_string(&plan).map_err(text)?;
        self.storage.set_setting(&key, &kept).map_err(text)?;
        self.coach.follow(plan.unwrap_or_default());
        Ok(())
    }

    fn plan_key(&self) -> Option<String> {
        let p = self.place().ok()?;
        Some(format!("plan:{}:{}:{}", p.car, p.track, p.layout))
    }

    /// Rappelle au pilote de charger dans le jeu le setup qu'il vient de créer.
    pub fn announce_setup(&mut self, name: &str) {
        self.coach.setup_saved(name);
    }

    /// Présente la séance à l'assistant.
    fn brief_coach(&mut self) {
        let Some(c) = &self.current else {
            return;
        };
        let place = Place {
            car: c.info.car.clone(),
            car_name: c.view.car_name.clone(),
            track: c.info.track.clone(),
            layout: c.info.layout.clone(),
            track_name: c.view.track_name.clone(),
        };
        let past = match self.demo {
            true => Vec::new(),
            false => self.storage.stints(&place).unwrap_or_default(),
        };
        self.coach.open(Opening {
            car: place.car_name,
            track: place.track_name,
            map: self.map.clone(),
            best_ms: past.iter().map(|s| s.best_ms).min(),
            setup: c.setup.as_ref().map(|s| s.name.clone()),
            warm_up: self.warm_up,
            max_rpm: c.info.max_rpm,
            tank: c.info.tank,
            plan: self.race_plan().unwrap_or_default(),
        });
        self.fit_tyres();
    }

    /// Dit à l'assistant ce que demande la gomme montée.
    fn fit_tyres(&mut self) {
        let mounted = &self.look.compound;
        let target = match (&self.current, &self.install) {
            _ if self.demo => tyre_target(&crate::demo::car_file, mounted),
            (Some(c), Some(install)) => install.tyre_target(&c.info.car, mounted),
            _ => None,
        };
        self.coach.fit_tyres(target);
    }

    fn open_session(&mut self, info: SessionInfo, kind: SessionKind) {
        self.race = Race::default();
        let install = self.install.as_ref().filter(|_| !self.demo);
        let car = install.and_then(|i| i.car_name(&info.car));
        let track = install.and_then(|i| i.track_name(&info.track, &info.layout));
        let same_track = self
            .current
            .as_ref()
            .is_some_and(|c| c.info.track == info.track && c.info.layout == info.layout);
        if !same_track {
            self.set_map(if self.demo {
                DemoSource::track_map()
            } else {
                self.known_map(&info.track, &info.layout)
            });
        }
        self.clear_stint();
        self.current = Some(Current {
            view: SessionView {
                car: info.car.clone(),
                skin: self.look.skin.clone(),
                car_name: car.unwrap_or_else(|| info.car.clone()),
                track_name: track.unwrap_or_else(|| info.track.clone()),
                kind,
                max_rpm: info.max_rpm,
            },
            info,
            kind,
            session_id: None,
            stint_id: None,
            setup: None,
        });
        self.load_setup();
        self.brief_coach();
    }

    /// Retient le setup actif pour le stint qui commence.
    fn load_setup(&mut self) {
        let setup = self.active_setup();
        if let Some(c) = self.current.as_mut() {
            c.setup = setup;
        }
    }

    fn set_map(&mut self, map: TrackMap) {
        self.map = map;
        self.map_rough = false;
        self.map_version += 1;
    }

    /// Le tracé du jeu, sinon celui appris en roulant.
    fn known_map(&self, track: &str, layout: &str) -> TrackMap {
        let install = self.install.as_ref();
        let mut map = install
            .and_then(|i| i.track_map(track, layout))
            .unwrap_or_default();
        if map.outline.is_empty() {
            let kept = self.storage.setting(&outline_key(track, layout));
            map.outline = kept
                .ok()
                .flatten()
                .and_then(|s| serde_json::from_str::<Vec<(f32, f32)>>(&s).ok())
                .unwrap_or_default()
                .into_iter()
                .map(|(x, z)| Point { x, z })
                .collect();
        }
        map
    }

    /// Certains circuits de mods n'ont pas de tracé : on prend celui du premier
    /// tour complet, puis on garde pour toujours celui du premier tour valide.
    fn learn_outline(&mut self, lap: &Lap) {
        let valid = lap.status == LapStatus::Valid;
        let wanted = self.map.outline.is_empty() || (self.map_rough && valid);
        if !wanted || lap.status == LapStatus::Partial {
            return;
        }
        let mut outline: Vec<Point> = Vec::new();
        for s in &lap.samples {
            if outline
                .last()
                .is_none_or(|p| (p.x - s.x).hypot(p.z - s.z) > 6.0)
            {
                outline.push(Point { x: s.x, z: s.z });
            }
        }
        if let Some(c) = self.current.as_ref().filter(|_| valid && !self.demo) {
            let points: Vec<_> = outline.iter().map(|p| (p.x, p.z)).collect();
            let kept = serde_json::to_string(&points).unwrap_or_default();
            let key = outline_key(&c.info.track, &c.info.layout);
            // Raté, il sera appris de nouveau à la prochaine séance.
            let _ = self.storage.set_setting(&key, &kept);
        }
        let sections = std::mem::take(&mut self.map.sections);
        self.set_map(TrackMap { outline, sections });
        self.map_rough = !valid;
        self.coach.learn_map(self.map.clone());
    }

    fn save(&mut self, lap: &Lap) -> stintlab_storage::Result<()> {
        let Some(c) = self.current.as_mut() else {
            return Ok(());
        };
        let session = match c.session_id {
            Some(id) => id,
            None => *c.session_id.insert(self.storage.add_session(
                &c.info,
                c.kind,
                &c.view.car_name,
                &c.view.track_name,
            )?),
        };
        let stint = match c.stint_id {
            Some(id) => id,
            None => *c
                .stint_id
                .insert(self.storage.add_stint(session, c.setup.as_ref())?),
        };
        self.storage.add_lap(stint, lap)?;
        for (mark, _) in &self.marks {
            self.storage.set_mark(stint, mark)?;
        }
        for (number, status) in self.recorder.statuses() {
            self.storage.set_lap_status(stint, number, status)?;
        }
        Ok(())
    }

    pub fn stint(&mut self, action: StintAction) {
        match action {
            StintAction::Pause => {
                self.recorder.pause();
                self.coach.tell("X4");
            }
            StintAction::Resume => self.recorder.resume(),
            StintAction::Finish => self.recorder.finish(),
            StintAction::New => {
                self.keep_demo_stint();
                self.clear_stint();
                if let Some(c) = self.current.as_mut() {
                    c.stint_id = None;
                }
                let content = |e: &Engine| Some(e.current.as_ref()?.setup.as_ref()?.text.clone());
                let before = content(self);
                self.load_setup();
                let change = match (before, content(self)) {
                    (Some(old), Some(new)) if old != new => self.change(&new),
                    _ => Change::Same,
                };
                let setup = self.current.as_ref().and_then(|c| c.setup.as_ref());
                self.coach.new_stint(setup.map(|s| s.name.clone()), change);
            }
        }
    }

    fn clear_stint(&mut self) {
        self.recorder = Recorder::new(self.target, self.warm_up);
        self.laps.clear();
        self.feelings.clear();
        self.marks.clear();
        self.debrief = None;
        self.trial = None;
        self.debriefed = 0;
    }

    /// Les tours du stint en cours avec leur statut du moment.
    fn live_laps(&self) -> Vec<(Arc<Lap>, LapStatus)> {
        self.laps
            .iter()
            .cloned()
            .zip(self.recorder.statuses().map(|(_, status)| status))
            .collect()
    }

    fn keep_demo_stint(&mut self) {
        let laps = self.live_laps();
        if self.demo && laps.iter().any(|(_, s)| *s == LapStatus::Valid) {
            self.demo_past.push(DemoStint {
                laps,
                feelings: self.feelings.clone(),
                marks: self.live_marks(),
                setup: self.current.as_ref().and_then(|c| c.setup.clone()),
            });
        }
    }

    /// En démonstration, le stint en cours porte le numéro 0 et les anciens
    /// des numéros négatifs : aucun ne peut se confondre avec ceux de la base.
    pub(crate) fn demo_stints(&self) -> Vec<StintRow> {
        let row = |id, laps: &[(Arc<Lap>, LapStatus)], setup: Option<&StoredSetup>| {
            let valid = || laps.iter().filter(|(_, s)| *s == LapStatus::Valid);
            let count = valid().count();
            let best_ms = valid().map(|(l, _)| l.time_ms).min()?;
            Some(StintRow {
                id,
                started_at: 0,
                setup_track: setup.map(|s| s.track.clone()),
                setup_name: setup.map(|s| s.name.clone()),
                setup_text: setup.map(|s| s.text.clone()),
                valid_laps: count as u32,
                best_ms,
                mean_ms: valid().map(|(l, _)| l.time_ms).sum::<i32>() / count as i32,
                weather: average(valid().map(|(l, _)| l.weather)),
            })
        };
        let now = self.current.as_ref().and_then(|c| c.setup.as_ref());
        let past = self.demo_past.iter().enumerate().rev();
        row(0, &self.live_laps(), now)
            .into_iter()
            .chain(past.filter_map(|(i, s)| row(-(i as i64) - 1, &s.laps, s.setup.as_ref())))
            .collect()
    }

    fn demo_index(id: i64) -> Option<usize> {
        usize::try_from(-id).ok()?.checked_sub(1)
    }

    /// Prépare l'analyse d'un stint enregistré, ou du stint en cours. Rend
    /// `None` s'il n'y a rien à analyser.
    pub fn analysis_job(&self, stint: Option<i64>) -> Result<Option<AnalysisJob>, String> {
        let Some(id) = stint.filter(|id| *id != 0) else {
            return Ok(self.current.as_ref().map(|c| AnalysisJob {
                stint_id: c.stint_id,
                car_name: c.view.car_name.clone(),
                track_name: c.view.track_name.clone(),
                map: self.map.clone(),
                laps: Laps::Memory(self.live_laps()),
                feelings: self.feelings.clone(),
                marks: self.live_marks(),
                setup: c.setup.clone(),
                spec: self.car_spec(&c.info.car),
                tried: self.tried(&c.info.car, &c.info.track, &c.info.layout),
                max_rpm: c.info.max_rpm,
                tank: c.info.tank,
            }));
        };
        if id < 0 {
            let past = Self::demo_index(id).and_then(|i| self.demo_past.get(i));
            return Ok(past.zip(self.current.as_ref()).map(|(s, c)| AnalysisJob {
                stint_id: Some(id),
                car_name: c.view.car_name.clone(),
                track_name: c.view.track_name.clone(),
                map: self.map.clone(),
                laps: Laps::Memory(s.laps.clone()),
                feelings: s.feelings.clone(),
                marks: s.marks.clone(),
                setup: s.setup.clone(),
                spec: self.car_spec(&c.info.car),
                tried: self.demo_tried.clone(),
                max_rpm: c.info.max_rpm,
                tank: c.info.tank,
            }));
        }
        let stored = self.storage.stint(id).map_err(text)?;
        let feelings = self.storage.feelings(id).map_err(text)?;
        let marks = self.storage.marks(id).map_err(text)?;
        let install = self.install.as_ref();
        Ok(stored.map(|s| AnalysisJob {
            stint_id: Some(id),
            map: self.known_map(&s.track, &s.layout),
            // La démonstration ne doit pas prêter ses limites aux vraies voitures.
            spec: install.and_then(|i| i.car_spec(&s.car)),
            tried: self.tried(&s.car, &s.track, &s.layout),
            car_name: s.car_name,
            track_name: s.track_name,
            laps: Laps::Files(s.laps),
            feelings,
            marks,
            setup: s.setup,
            max_rpm: s.max_rpm,
            tank: s.tank,
        }))
    }

    /// Enregistre ce que le pilote a senti dans un virage. Sans numéro de
    /// stint, c'est celui en cours.
    pub fn set_feeling(
        &mut self,
        stint: Option<i64>,
        corner: u32,
        value: Option<Feeling>,
    ) -> Result<(), String> {
        let past = stint.and_then(Self::demo_index);
        if let Some(past) = past.and_then(|i| self.demo_past.get_mut(i)) {
            match value {
                Some(value) => past.feelings.insert(corner, value),
                None => past.feelings.remove(&corner),
            };
            return Ok(());
        }
        let stint = stint.filter(|id| *id != 0);
        let current = self.current.as_ref().and_then(|c| c.stint_id);
        if stint.is_none() || stint == current {
            match value {
                Some(value) => self.feelings.insert(corner, value),
                None => self.feelings.remove(&corner),
            };
        }
        match stint.or(current) {
            Some(id) => self.storage.set_feeling(id, corner, value).map_err(text),
            None => Ok(()),
        }
    }

    fn on_track(&self) -> bool {
        matches!(self.connection(), Connection::Live | Connection::Pause)
    }

    /// Ces travaux bloquent la lecture du jeu : jamais pendant qu'on roule.
    fn parked(&self) -> Result<(), String> {
        match self.on_track() && !self.demo {
            true => Err("Quitte d'abord la piste : la télémétrie serait coupée.".into()),
            false => Ok(()),
        }
    }

    pub fn delete_session(&mut self, id: i64) -> Result<(), String> {
        if let Some(c) = self.current.as_mut().filter(|c| c.session_id == Some(id)) {
            // Les prochains tours ouvriront une nouvelle session.
            (c.session_id, c.stint_id) = (None, None);
            self.clear_stint();
        }
        self.storage.delete_session(id).map_err(text)
    }

    pub fn backup(&self, file: &Path) -> Result<(), String> {
        self.parked()?;
        self.storage.backup(file).map_err(text)
    }

    /// Rend le nombre de sessions ajoutées.
    pub fn restore(&mut self, file: &Path) -> Result<u32, String> {
        self.parked()?;
        self.storage.restore(file).map_err(text)
    }

    pub fn clean(&self, days: u32) -> Result<Settings, String> {
        self.parked()?;
        self.storage.clean(days).map_err(text)?;
        Ok(self.settings())
    }

    pub fn set_sound(&self, on: bool) -> Result<Settings, String> {
        self.storage
            .set_setting(SOUND, if on { "1" } else { "0" })
            .map_err(text)?;
        Ok(self.settings())
    }

    pub fn set_demo(&mut self, on: bool) -> Result<(), String> {
        if on == self.demo {
            return Ok(());
        }
        self.demo_garage = match on {
            true => Some(DemoGarage::new().map_err(text)?),
            false => None,
        };
        self.demo_past.clear();
        self.demo_tried.clear();
        self.source = if on {
            Box::new(DemoSource::default())
        } else {
            Box::new(AcSource::default())
        };
        self.demo = on;
        self.clear_stint();
        self.current = None;
        self.connected = false;
        self.last = None;
        self.race = Race::default();
        self.error = None;
        self.set_map(TrackMap::default());
        self.ready_spotter();
        Ok(())
    }

    pub fn set_game_dir(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim().trim_matches('"');
        let install = Install::at(path).ok_or(
            "Ce dossier ne contient pas Assetto Corsa. Choisis celui où se trouve « content ».",
        )?;
        self.storage
            .set_setting(GAME_DIR, &install.root().to_string_lossy())
            .map_err(text)?;
        self.install = Some(install);
        self.ready_spotter();
        Ok(())
    }

    pub fn set_setups_dir(&mut self, path: &str) -> Result<(), String> {
        let path = PathBuf::from(path.trim().trim_matches('"'));
        if !path.is_dir() {
            return Err("Ce dossier n'existe pas.".into());
        }
        self.storage
            .set_setting(SETUPS_DIR, &path.to_string_lossy())
            .map_err(text)?;
        self.setups = SetupDir::new(path);
        if self.laps.is_empty() {
            self.load_setup();
        }
        Ok(())
    }

    /// Prend effet au prochain stint.
    pub fn set_target(&mut self, laps: u32) -> Result<(), String> {
        self.target = laps.clamp(3, 30);
        self.storage
            .set_setting(TARGET_LAPS, &self.target.to_string())
            .map_err(text)?;
        if self.laps.is_empty() {
            self.clear_stint();
        }
        Ok(())
    }

    /// Prend effet au prochain stint.
    pub fn set_warm_up(&mut self, laps: u32) -> Result<(), String> {
        self.warm_up = laps.min(5);
        self.storage
            .set_setting(WARM_UP, &self.warm_up.to_string())
            .map_err(text)?;
        if self.laps.is_empty() {
            self.clear_stint();
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        let shown = |p: &Path| p.to_string_lossy().into_owned();
        Settings {
            game_dir: self.install.as_ref().map(|i| shown(i.root())),
            setups_dir: shown(self.setups.root()),
            setups_found: self.setups.root().is_dir(),
            target: self.target,
            warm_up: self.warm_up,
            sound: self.storage.setting(SOUND).ok().flatten().as_deref() == Some("1"),
            used: self.storage.used().unwrap_or_default(),
        }
    }

    fn connection(&self) -> Connection {
        let Some((frame, at)) = self.last.as_ref().filter(|_| self.connected) else {
            return Connection::Waiting;
        };
        match frame.status {
            GameStatus::Live if at.elapsed() < FRESH => Connection::Live,
            GameStatus::Live => Connection::Waiting,
            GameStatus::Pause => Connection::Pause,
            GameStatus::Replay => Connection::Replay,
            GameStatus::Off => Connection::Menu,
        }
    }

    /// La démonstration se joue comme une course.
    fn race_view(&self) -> Option<RaceView> {
        let racing = |c: &Current| c.kind == SessionKind::Race || self.demo;
        let shown = self.on_track() && self.current.as_ref().is_some_and(racing);
        shown.then(|| self.race.view())
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            connection: self.connection(),
            demo: self.demo,
            game_found: self.install.is_some(),
            setup: self
                .current
                .as_ref()
                .and_then(|c| Some(c.setup.as_ref()?.name.clone())),
            session: self.current.as_ref().map(|c| c.view.clone()),
            stint: self.recorder.view(),
            live: self
                .last
                .as_ref()
                .filter(|_| self.on_track())
                .map(|(f, _)| live(f, &self.look.compound)),
            map_version: self.map_version,
            error: self.error.clone(),
            said: self.said.back().cloned(),
            assistant_on: self.assistant.config.on,
            race: self.race_view(),
        }
    }
}

fn live(f: &Frame, compound: &str) -> LiveView {
    LiveView {
        current_ms: f.current_ms,
        pos: f.pos,
        x: f.world[0],
        z: f.world[2],
        in_pit: f.in_pit,
        speed: f.speed,
        gear: f.gear,
        rpm: f.rpm,
        gas: f.gas,
        brake: f.brake,
        steer: f.steer,
        fuel: f.fuel,
        tyres: f.tyres,
        compound: compound.into(),
        air_temp: f.air_temp,
        road_temp: f.road_temp,
        grip: f.grip,
        wind_speed: f.wind_speed,
    }
}

fn average(laps: impl Iterator<Item = Weather>) -> Weather {
    let (sum, count) = laps.fold((Weather::default(), 0.0), |(s, n), w| {
        let s = Weather {
            air_temp: s.air_temp + w.air_temp,
            road_temp: s.road_temp + w.road_temp,
            grip: s.grip + w.grip,
            wind: s.wind + w.wind,
        };
        (s, n + 1.0f32)
    });
    let count = count.max(1.0);
    Weather {
        air_temp: sum.air_temp / count,
        road_temp: sum.road_temp / count,
        grip: sum.grip / count,
        wind: sum.wind / count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stintlab_coach::Stop;

    /// Un faux jeu, piloté par la démonstration mais sans attendre.
    fn engine(dir: &std::path::Path, step_ms: u32) -> Engine {
        let storage = Storage::open(dir).unwrap();
        Engine::with_source(
            Box::new(DemoSource::stepped(step_ms)),
            storage,
            None,
            SetupDir::new(dir.join("setups")),
        )
    }

    impl Engine {
        fn coach_laps(&self) -> usize {
            self.coach.laps()
        }
    }

    fn run(e: &mut Engine, until: impl Fn(&Engine) -> bool) {
        for _ in 0..200_000 {
            e.ahead += Duration::from_millis(20);
            e.tick();
            if until(e) {
                return;
            }
        }
        panic!("la condition n'est jamais arrivée");
    }

    #[test]
    fn l_assistant_accompagne_le_stint() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        run(&mut e, |e| e.recorder.state() == StintState::Done);
        run(&mut e, |e| e.said.iter().any(|s| s.id == "S4"));
        let ids: Vec<_> = e.said.iter().map(|s| s.id).collect();
        assert_eq!(ids[0], "D1");
        assert!(ids.contains(&"C1"), "{ids:?}");
        assert_eq!(e.snapshot().said, e.said().first().cloned());

        // Il continue à suivre les tours une fois le stint terminé.
        let laps = e.coach_laps();
        run(&mut e, |e| e.coach_laps() > laps);

        let mut quiet = e.assistant.clone();
        quiet.config.on = false;
        quiet.rate = 1.15;
        e.set_assistant(quiet.clone()).unwrap();
        let count = e.said.len();
        let laps = e.coach_laps();
        run(&mut e, |e| e.coach_laps() > laps + 1);
        assert_eq!(e.said.len(), count, "coupé, il se tait");

        drop(e);
        assert_eq!(engine(dir.path(), 20).assistant, quiet);
    }

    /// La voiture à l'arrêt dans son stand.
    struct Parked(Frame, SessionInfo);

    impl Source for Parked {
        fn poll(&mut self) -> Option<Frame> {
            Some(self.0)
        }
        fn session(&mut self) -> Option<SessionInfo> {
            Some(self.1.clone())
        }
    }

    #[test]
    fn l_assistant_commente_le_pilotage_puis_conseille_au_stand() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.set_demo(true).unwrap();
        e.source = Box::new(DemoSource::stepped(20));
        run(&mut e, |e| e.recorder.state() == StintState::Done);
        // Laisse aux analyses le temps de finir : ici, un tour dure un instant.
        run(&mut e, |e| {
            thread::sleep(Duration::from_micros(200));
            e.said.iter().any(|s| s.id.starts_with(['V', 'B']))
        });

        let stopped = Frame {
            in_pit: true,
            speed: 0.0,
            ..e.last.unwrap().0
        };
        let info = e.current.as_ref().unwrap().info.clone();
        e.source = Box::new(Parked(stopped, info));
        run(&mut e, |e| {
            thread::sleep(Duration::from_micros(200));
            e.said.iter().any(|s| s.id == "T32")
        });
        let tyres = e.said.iter().any(|s| s.id.starts_with('P'));
        assert!(tyres, "la gomme de la démonstration est reconnue");
        let told: Vec<_> = e.said.iter().filter(|s| s.id.starts_with('T')).collect();
        assert_eq!(told[0].id, "T1");
        assert!(told.iter().any(|s| s.id == "T12"));
        for _ in 0..5_000 {
            e.ahead += Duration::from_millis(20);
            e.tick();
        }
        let summaries = e.said.iter().filter(|s| s.id == "T1").count();
        assert_eq!(summaries, 1, "un seul bilan par arrêt");
    }

    #[test]
    fn le_spotter_suit_la_voiture_de_la_demonstration() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.set_demo(true).unwrap();
        e.source = Box::new(DemoSource::stepped(20));
        run(&mut e, |e| {
            e.said.iter().filter(|s| s.id == "G7").count() == 4
        });
        let sides: Vec<_> = e
            .said
            .iter()
            .filter(|s| ["G1", "G2"].contains(&s.id))
            .map(|s| s.id)
            .collect();
        assert_eq!(sides, ["G1", "G1", "G2", "G2"], "un côté par tour");
        assert!(!e.said.iter().any(|s| s.id == "G24"));
    }

    #[test]
    fn enregistre_un_stint_complet() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        run(&mut e, |e| e.recorder.state() == StintState::Done);

        let snap = e.snapshot();
        assert_eq!(snap.error, None);
        assert_eq!(snap.stint.valid, 5);
        assert!(!e.track_map().outline.is_empty(), "tracé appris en roulant");
        assert_eq!(&e.known_map(crate::demo::TRACK_NAME, ""), e.track_map());

        let sessions = e.storage().sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].valid_laps, 5);
        let laps = e.storage().laps(sessions[0].id).unwrap();
        assert_eq!(laps.len(), snap.stint.laps.len());
        assert!(laps
            .iter()
            .zip(&snap.stint.laps)
            .all(|(a, b)| a.status == b.status));

        // L'analyse doit être la même en mémoire et relue depuis les fichiers.
        let id = laps[0].stint_id;
        e.set_feeling(None, 2, Some(Feeling::FrontSlides)).unwrap();
        let live = e.analysis_job(None).unwrap().unwrap().run().unwrap();
        let stored = e.analysis_job(Some(id)).unwrap().unwrap().run().unwrap();
        assert_eq!(live.stint_id, Some(id));
        assert_eq!(live.feelings, stored.feelings);
        let (live, stored) = (live.analysis.unwrap(), stored.analysis.unwrap());
        assert_eq!(live.laps.len(), 5);
        let others = |a: &Analysis| -> Vec<_> {
            let others = a.others.iter();
            others.map(|l| (l.trace.number, l.status)).collect()
        };
        assert!(others(&live).iter().any(|l| l.1 == LapStatus::OffTrack));
        assert_eq!(others(&live), others(&stored));
        let defects = |a: &Analysis| a.corners.iter().map(|c| c.defect).collect::<Vec<_>>();
        assert_eq!(defects(&live), defects(&stored));
        assert!(e.analysis_job(Some(999)).unwrap().is_none());

        e.stint(StintAction::New);
        run(&mut e, |e| e.recorder.view().laps.len() == 2);
        assert_eq!(e.storage().sessions().unwrap().len(), 1);
    }

    #[test]
    fn la_demonstration_montre_un_defaut_de_chaque_sorte() {
        use stintlab_engine::{Behaviour, Origin};
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.demo = true;
        e.set_map(DemoSource::track_map());
        run(&mut e, |e| e.recorder.state() == StintState::Done);
        let a = e
            .analysis_job(None)
            .unwrap()
            .unwrap()
            .run()
            .unwrap()
            .analysis
            .unwrap();
        for c in &a.corners {
            println!("{:?} {:?} {:?}", c.corner, c.defect, c.loss_ms);
        }
        let count = |b| {
            let hit = |c: &&stintlab_engine::CornerReport| {
                c.defect
                    .is_some_and(|d| d.behaviour == b && d.origin == Origin::Setup)
            };
            a.corners.iter().filter(hit).count()
        };
        assert_eq!(
            (count(Behaviour::Understeer), count(Behaviour::Oversteer)),
            (2, 1)
        );
        // L'avant talonne au même endroit à chaque tour.
        assert!(a.contacts.floor_known && a.contacts.stop_known);
        let hits: Vec<_> = a.contacts.found.iter().map(|c| (c.axle, c.laps)).collect();
        assert_eq!(hits, [(stintlab_core::setup::Axle::Front, 5)]);
        assert!((a.weather.grip - 0.98).abs() < 1e-4 && a.weather.wind > 5.0);
        assert!(a.corners.iter().all(|c| c.corner.name.is_some()));
    }

    #[test]
    fn la_demonstration_n_enregistre_rien() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.demo = true;
        run(&mut e, |e| e.recorder.view().laps.len() == 3);
        assert!(e.storage().sessions().unwrap().is_empty());
        e.set_feeling(None, 1, Some(Feeling::Nothing)).unwrap();
        let demo = e.analysis_job(None).unwrap().unwrap().run().unwrap();
        assert_eq!((demo.stint_id, demo.feelings.len()), (None, 1));
        e.set_demo(false).unwrap();
        assert_eq!(e.snapshot().connection, Connection::Waiting);
        assert!(e.snapshot().stint.laps.is_empty());
    }

    fn demo(dir: &std::path::Path) -> Engine {
        let mut e = engine(dir, 20);
        e.set_demo(true).unwrap();
        // `set_demo` branche la démonstration en temps réel.
        e.source = Box::new(DemoSource::stepped(20));
        e
    }

    #[test]
    fn suivre_un_conseil_de_la_demonstration_fait_gagner_du_temps() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = demo(dir.path());
        run(&mut e, |e| e.recorder.state() == StintState::Done);
        let report = e.analysis_job(None).unwrap().unwrap().run().unwrap();
        let base = report.setup.clone().unwrap();
        assert_eq!(base.name, "stint-01");
        for a in &report.advice {
            println!("{:?} {:?} {} {:?}", a.step, a.reason, a.score, a.changes);
        }
        let changes: Vec<(String, i32)> = report.advice[..2]
            .iter()
            .flat_map(|a| &a.changes)
            .map(|c| (c.id.clone(), c.to))
            .collect();

        let refused = e.create_setup(&base, "x", &[("ARB_FRONT".into(), 99)]);
        assert!(refused.is_err(), "hors limites");
        let next = e.create_setup(&base, "stint-02", &changes).unwrap();
        assert!(e.create_setup(&base, "stint-02", &changes).is_err());
        e.use_setup(next).unwrap();
        assert!(e.snapshot().stint.laps.is_empty(), "nouveau stint");
        assert_eq!(e.snapshot().setup.as_deref(), Some("stint-02"));
        run(&mut e, |e| e.recorder.state() == StintState::Done);

        let ids: Vec<i64> = e.stints().unwrap().iter().map(|s| s.id).collect();
        assert_eq!(ids, [0, -1]);
        let c = e.compare_job(-1, 0).unwrap().run().unwrap();
        assert_eq!(c.before.file.as_ref(), Some(&base));
        assert_ne!(c.before.setup, c.after.setup);
        let c = c.comparison.unwrap();
        let best = |a: &Analysis| a.laps.iter().map(|l| l.time_ms).min().unwrap();
        println!("{} puis {}", best(&c.before), best(&c.after));
        assert!(best(&c.after) < best(&c.before) - 100);

        // Même setup, puis retour à l'ancien.
        let rolled = e.stints().unwrap();
        let texts = [1, 0].map(|i: usize| rolled[i].setup_text.clone().unwrap());
        assert_eq!(e.change(&texts[1]), Change::Same);
        assert_eq!(e.change(&texts[0]), Change::Back);
        let verdict = e.trial_job().unwrap().run().unwrap().verdict;
        assert!(
            matches!(verdict, stintlab_coach::Verdict::Better(_)),
            "{verdict:?}"
        );
        let said: Vec<_> = e.said.iter().map(|s| s.id).collect();
        println!("{said:?}");
        e.use_setup(base.clone()).unwrap();
        run(&mut e, |e| e.recorder.state() == StintState::Done);
        assert!(matches!(e.trial_job(), Some(TrialJob::Back(_))));

        let plan = Plan {
            stops: vec![Stop {
                after: 5,
                tyres: true,
                lost_ms: 0.0,
            }],
            per_lap: 3.0,
            ..Plan::default()
        };
        e.set_race_plan(Some(plan.clone())).unwrap();
        assert_eq!(e.race_plan(), Some(plan));
        e.set_race_plan(None).unwrap();
        assert_eq!(e.race_plan(), None);

        let step = report.advice[0].step;
        e.set_tried(&[step], true).unwrap();
        let past = e.analysis_job(Some(-1)).unwrap().unwrap().run().unwrap();
        assert!(past.advice.last().unwrap().tried);
        e.set_demo(false).unwrap();
        assert!(e.storage().sessions().unwrap().is_empty());
    }

    #[test]
    fn retient_le_setup_de_chaque_stint() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        let base = crate::demo::base_setup();
        let (car, track) = (crate::demo::CAR, crate::demo::TRACK_NAME);
        for (track, name) in [("generic", "partout"), (track, "ici")] {
            e.setups.create(car, track, name, &base).unwrap();
        }
        run(&mut e, |e| e.recorder.view().valid == 1);
        assert_eq!(
            e.snapshot().setup.as_deref(),
            Some("ici"),
            "celui du circuit"
        );

        // Sans les limites de la voiture, on copie mais on ne modifie pas.
        let from = SetupRef {
            track: track.into(),
            name: "ici".into(),
        };
        assert!(!e.setup(&from).unwrap().limits_known);
        let change = [("PRESSURE_LF".into(), 22)];
        assert!(e.create_setup(&from, "essai", &change).is_err());
        let next = e.create_setup(&from, "essai", &[]).unwrap();
        e.use_setup(next.clone()).unwrap();
        run(&mut e, |e| e.recorder.view().valid == 1);
        let names: Vec<_> = e
            .stints()
            .unwrap()
            .into_iter()
            .map(|s| s.setup_name.unwrap())
            .collect();
        assert_eq!(names, ["essai", "ici"]);

        // Le choix du pilote tient jusqu'à la suppression du fichier.
        let garage = e.garage().unwrap();
        assert_eq!((garage.files.len(), garage.active), (3, Some(next.clone())));
        std::fs::remove_file(e.setups.path(car, track, "essai").unwrap()).unwrap();
        assert_eq!(e.garage().unwrap().active, Some(from.clone()));

        let out = dir.path().join("ici.ini");
        e.export_setup(&from, &out).unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), base);
        assert_eq!(e.import_setup(&out).unwrap().name, "ici (2)");
        std::fs::write(&out, "[CAR]\nMODEL=autre\n[FUEL]\nVALUE=1\n").unwrap();
        assert!(e.import_setup(&out).unwrap_err().contains("autre"));
    }

    #[test]
    fn la_demonstration_se_suit_comme_une_course() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.set_demo(true).unwrap();
        e.source = Box::new(DemoSource::stepped(20));
        run(&mut e, |e| e.race.view().laps == 4);
        let race = e.snapshot().race.expect("une course");
        assert_eq!((race.age, race.stops, race.cars.len()), (Some(4), 0, 8));
        assert!(race.ms.is_some() && race.pace_ms.is_some());
        let gap = |place| {
            let car = race.cars.iter().find(|c| c.place == place).unwrap();
            (car.gap_ms.unwrap(), car.age)
        };
        // Quatrième, à 0,6 s du troisième et 1,4 s devant le cinquième.
        let (ahead, behind) = (gap(3), gap(5));
        assert!((ahead.0 - 600).abs() < 400, "{ahead:?}");
        assert!((behind.0 + 1_400).abs() < 400, "{behind:?}");
        assert_eq!((ahead.1, behind.1), (Some(4), Some(4)));
        // Le module du jeu ne concerne pas la démonstration.
        assert!(!e.spotter().seeing && e.set_spotter(true).is_err());
    }

    #[test]
    fn repond_aux_boutons_du_volant() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        let button = |number| Button {
            device: "046d:c24f".into(),
            number,
        };
        assert_eq!(e.catch_button(), None);
        e.press(button(3));
        e.press(button(4));
        assert_eq!(e.catch_button(), Some(button(3)));

        let mut assistant = e.assistant.clone();
        assistant.buttons.push(Binding {
            button: button(3),
            question: Question::Track,
        });
        e.set_assistant(assistant).unwrap();
        run(&mut e, |e| e.laps.len() == 1);
        let heard = |e: &Engine| e.said.iter().any(|s| s.id == "Q12");
        e.press(button(4));
        run(&mut e, |e| e.laps.len() == 2);
        assert!(!heard(&e));
        e.press(button(3));
        run(&mut e, heard);
        drop(e);
        let kept = engine(dir.path(), 20).assistant.buttons;
        assert_eq!(kept[0].button, button(3));
    }

    #[test]
    fn enregistre_les_reperes_avec_leur_tour() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        let half = |e: &Engine| e.last.is_some_and(|(f, _)| f.pos > 0.5);
        let mark = |e: &mut Engine| {
            e.ask(Question::Mark);
            thread::sleep(Duration::from_millis(2));
        };
        mark(&mut e);
        assert!(e.marks.is_empty(), "aucun tour en cours");
        // Le premier repère précède le stint en base.
        run(&mut e, half);
        mark(&mut e);
        run(&mut e, |e| e.laps.len() == 1);
        // Juste après la ligne : il appartient déjà au tour suivant.
        mark(&mut e);
        run(&mut e, half);
        mark(&mut e);
        run(&mut e, |e| e.laps.len() == 2);
        mark(&mut e);
        let laps = |marks: Vec<Mark>| marks.iter().map(|m| m.lap).collect::<Vec<_>>();
        let expected = [Some(1), Some(2), Some(2), None];
        let stint = e.current.as_ref().unwrap().stint_id;
        let shown = e.analysis_job(None).unwrap().unwrap().marks;
        assert_eq!(laps(shown.clone()), expected);
        assert_eq!(e.analysis_job(stint).unwrap().unwrap().marks, shown);

        e.delete_mark(None, shown[1].id).unwrap();
        assert_eq!(e.storage.marks(stint.unwrap()).unwrap().len(), 3);
        run(&mut e, |e| e.laps.len() == 3);
        let kept = e.storage.marks(stint.unwrap()).unwrap();
        assert_eq!(laps(kept), [Some(1), Some(2), Some(3)]);

        e.stint(StintAction::Finish);
        mark(&mut e);
        assert_eq!(e.marks.len(), 3, "rien ne s'enregistre plus");
    }

    #[test]
    fn garde_le_nombre_de_tours_par_stint() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.set_target(3).unwrap();
        assert_eq!(e.snapshot().stint.target, 3);
        drop(e);
        assert_eq!(engine(dir.path(), 20).settings().target, 3);
    }

    #[test]
    fn repond_au_stream_deck() {
        use std::io::{BufRead, BufReader, Write};
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), 20);
        e.set_demo(true).unwrap();
        e.source = Box::new(DemoSource::stepped(20));
        e.stream_deck = Link::open(dir.path()).unwrap();
        run(&mut e, |e| e.laps.len() == 2);
        e.show_keys();

        let address = std::fs::read(dir.path().join("streamdeck.json")).unwrap();
        let address: serde_json::Value = serde_json::from_slice(&address).unwrap();
        let port = address["port"].as_u64().unwrap() as u16;
        let mut deck = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        writeln!(deck, "{}", address["token"].as_str().unwrap()).unwrap();
        let mut faces = String::new();
        let mut lines = BufReader::new(deck.try_clone().unwrap());
        lines.read_line(&mut faces).unwrap();
        for question in ["last_lap", "fuel", "tyres", "track"] {
            assert!(faces.contains(&format!("\"{question}\"")), "{faces}");
        }

        writeln!(deck, r#"{{"ask":"track"}}"#).unwrap();
        run(&mut e, |e| {
            thread::sleep(Duration::from_micros(200));
            e.said.iter().any(|s| s.id == "Q12")
        });
    }
}

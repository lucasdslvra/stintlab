//! Relie la source de télémétrie, le découpage en tours et l'enregistrement.

use crate::demo::DemoSource;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use stintlab_connector_ac::{AcSource, Install};
use stintlab_core::{
    Frame, GameStatus, Lap, LapStatus, Point, Recorder, Section, SessionInfo, SessionKind, Source,
    StintView, TrackMap, Tyre,
};
use stintlab_engine::Analysis;
use stintlab_storage::{read_samples, Feeling, Storage, StoredLap};

const GAME_DIR: &str = "ac_dir";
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
    pub session: Option<SessionView>,
    pub stint: StintView,
    pub live: Option<LiveView>,
    /// Change à chaque nouveau tracé : l'écran sait quand le redemander.
    pub map_version: u32,
    /// Dernier problème d'enregistrement.
    pub error: Option<String>,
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
}

/// Les données d'une analyse, réunies d'un coup pour que le calcul se fasse
/// sans bloquer la télémétrie.
pub struct AnalysisJob {
    stint_id: Option<i64>,
    car_name: String,
    track_name: String,
    sections: Vec<Section>,
    laps: Laps,
    feelings: HashMap<u32, Feeling>,
}

enum Laps {
    Memory(Vec<(Arc<Lap>, LapStatus)>),
    Files(Vec<StoredLap>),
}

impl AnalysisJob {
    pub fn run(self) -> Result<StintAnalysis, String> {
        let laps = match self.laps {
            Laps::Memory(laps) => laps,
            Laps::Files(files) => files
                .into_iter()
                // Les autres tours ne servent pas à l'analyse.
                .filter(|l| l.row.status == LapStatus::Valid)
                .map(|l| {
                    let samples = read_samples(&l.file).map_err(|e| e.to_string())?;
                    let lap = Lap {
                        number: l.row.number,
                        time_ms: l.row.time_ms,
                        sectors: l.row.sectors,
                        status: l.row.status,
                        air_temp: 0.0,
                        road_temp: 0.0,
                        samples,
                    };
                    Ok((Arc::new(lap), l.row.status))
                })
                .collect::<Result<_, String>>()?,
        };
        let laps = laps.iter().map(|(lap, status)| (lap.as_ref(), *status));
        Ok(StintAnalysis {
            stint_id: self.stint_id,
            car_name: self.car_name,
            track_name: self.track_name,
            analysis: stintlab_engine::analyse(laps, &self.sections),
            feelings: self.feelings,
        })
    }
}

/// La session en cours et ses lignes en base, créées au premier tour bouclé.
struct Current {
    info: SessionInfo,
    kind: SessionKind,
    view: SessionView,
    session_id: Option<i64>,
    stint_id: Option<i64>,
}

pub struct Engine {
    source: Box<dyn Source>,
    demo: bool,
    install: Option<Install>,
    storage: Storage,
    recorder: Recorder,
    /// Tours du stint en cours, avec leur télémétrie.
    laps: Vec<Arc<Lap>>,
    /// Ressentis du stint en cours, y compris ceux de la démonstration.
    feelings: HashMap<u32, Feeling>,
    current: Option<Current>,
    connected: bool,
    last: Option<(Frame, Instant)>,
    map: TrackMap,
    map_version: u32,
    error: Option<String>,
}

impl Engine {
    pub fn new(storage: Storage) -> Self {
        let saved = storage.setting(GAME_DIR).ok().flatten();
        let install = saved.and_then(Install::at).or_else(Install::find);
        Engine::with_source(Box::new(AcSource::default()), storage, install)
    }

    fn with_source(source: Box<dyn Source>, storage: Storage, install: Option<Install>) -> Self {
        Engine {
            source,
            demo: false,
            install,
            storage,
            recorder: Recorder::default(),
            laps: Vec::new(),
            feelings: HashMap::new(),
            current: None,
            connected: false,
            last: None,
            map: TrackMap::default(),
            map_version: 0,
            error: None,
        }
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn track_map(&self) -> &TrackMap {
        &self.map
    }

    pub fn tick(&mut self) {
        let frame = self.source.poll();
        let info = self.source.session();
        self.connected = info.is_some();
        let (Some(frame), Some(info)) = (frame, info) else {
            return;
        };
        self.last = Some((frame, Instant::now()));
        if frame.status != GameStatus::Live {
            return;
        }
        let same = |c: &Current| c.info == info && c.kind == frame.kind;
        if !self.current.as_ref().is_some_and(same) {
            self.open_session(info, frame.kind);
        }
        if let Some(lap) = self.recorder.feed(&frame) {
            self.learn_outline(&lap);
            if !self.demo {
                self.error = self.save(&lap).err().map(|e| e.to_string());
            }
            self.laps.push(Arc::new(lap));
        }
    }

    fn open_session(&mut self, info: SessionInfo, kind: SessionKind) {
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
                install
                    .and_then(|i| i.track_map(&info.track, &info.layout))
                    .unwrap_or_default()
            });
        }
        self.clear_stint();
        self.current = Some(Current {
            view: SessionView {
                car_name: car.unwrap_or_else(|| info.car.clone()),
                track_name: track.unwrap_or_else(|| info.track.clone()),
                kind,
                max_rpm: info.max_rpm,
            },
            info,
            kind,
            session_id: None,
            stint_id: None,
        });
    }

    fn set_map(&mut self, map: TrackMap) {
        self.map = map;
        self.map_version += 1;
    }

    /// Certains circuits de mods n'ont pas de tracé : on prend celui du
    /// premier tour complet.
    fn learn_outline(&mut self, lap: &Lap) {
        if !self.map.outline.is_empty() || lap.status == LapStatus::Partial {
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
        let sections = std::mem::take(&mut self.map.sections);
        self.set_map(TrackMap { outline, sections });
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
            None => *c.stint_id.insert(self.storage.add_stint(session)?),
        };
        self.storage.add_lap(stint, lap)?;
        for (number, status) in self.recorder.statuses() {
            self.storage.set_lap_status(stint, number, status)?;
        }
        Ok(())
    }

    pub fn stint(&mut self, action: StintAction) {
        match action {
            StintAction::Pause => self.recorder.pause(),
            StintAction::Resume => self.recorder.resume(),
            StintAction::Finish => self.recorder.finish(),
            StintAction::New => {
                self.clear_stint();
                if let Some(c) = self.current.as_mut() {
                    c.stint_id = None;
                }
            }
        }
    }

    fn clear_stint(&mut self) {
        self.recorder = Recorder::default();
        self.laps.clear();
        self.feelings.clear();
    }

    /// Prépare l'analyse d'un stint enregistré, ou du stint en cours. Rend
    /// `None` s'il n'y a rien à analyser.
    pub fn analysis_job(&self, stint: Option<i64>) -> Result<Option<AnalysisJob>, String> {
        let Some(id) = stint else {
            return Ok(self.current.as_ref().map(|c| AnalysisJob {
                stint_id: c.stint_id,
                car_name: c.view.car_name.clone(),
                track_name: c.view.track_name.clone(),
                sections: self.map.sections.clone(),
                laps: Laps::Memory(
                    self.laps
                        .iter()
                        .cloned()
                        .zip(self.recorder.statuses().map(|(_, status)| status))
                        .collect(),
                ),
                feelings: self.feelings.clone(),
            }));
        };
        let stored = self.storage.stint(id).map_err(|e| e.to_string())?;
        let feelings = self.storage.feelings(id).map_err(|e| e.to_string())?;
        Ok(stored.map(|s| AnalysisJob {
            stint_id: Some(id),
            sections: self
                .install
                .as_ref()
                .and_then(|i| i.track_map(&s.track, &s.layout))
                .map(|m| m.sections)
                .unwrap_or_default(),
            car_name: s.car_name,
            track_name: s.track_name,
            laps: Laps::Files(s.laps),
            feelings,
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
        let current = self.current.as_ref().and_then(|c| c.stint_id);
        if stint.is_none() || stint == current {
            match value {
                Some(value) => self.feelings.insert(corner, value),
                None => self.feelings.remove(&corner),
            };
        }
        match stint.or(current) {
            Some(id) => self
                .storage
                .set_feeling(id, corner, value)
                .map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    pub fn set_demo(&mut self, on: bool) {
        if on == self.demo {
            return;
        }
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
        self.error = None;
        self.set_map(TrackMap::default());
    }

    pub fn set_game_dir(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim().trim_matches('"');
        let install = Install::at(path).ok_or(
            "Ce dossier ne contient pas Assetto Corsa. Choisis celui où se trouve « content ».",
        )?;
        self.storage
            .set_setting(GAME_DIR, &install.root().to_string_lossy())
            .map_err(|e| e.to_string())?;
        self.install = Some(install);
        Ok(())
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

    pub fn snapshot(&self) -> Snapshot {
        let connection = self.connection();
        let on_track = matches!(connection, Connection::Live | Connection::Pause);
        Snapshot {
            connection,
            demo: self.demo,
            game_found: self.install.is_some(),
            session: self.current.as_ref().map(|c| c.view.clone()),
            stint: self.recorder.view(),
            live: self
                .last
                .as_ref()
                .filter(|_| on_track)
                .map(|(f, _)| live(f)),
            map_version: self.map_version,
            error: self.error.clone(),
        }
    }
}

fn live(f: &Frame) -> LiveView {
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
        air_temp: f.air_temp,
        road_temp: f.road_temp,
        grip: f.grip,
        wind_speed: f.wind_speed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stintlab_core::StintState;

    /// Un faux jeu, piloté par la démonstration mais sans attendre.
    fn engine(dir: &std::path::Path, step_ms: u32) -> Engine {
        let storage = Storage::open(dir).unwrap();
        Engine::with_source(Box::new(DemoSource::stepped(step_ms)), storage, None)
    }

    fn run(e: &mut Engine, until: impl Fn(&Engine) -> bool) {
        for _ in 0..200_000 {
            e.tick();
            if until(e) {
                return;
            }
        }
        panic!("la condition n'est jamais arrivée");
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
        e.set_demo(false);
        assert_eq!(e.snapshot().connection, Connection::Waiting);
        assert!(e.snapshot().stint.laps.is_empty());
    }
}

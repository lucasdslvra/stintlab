//! Sessions et tours en base SQLite, télémétrie brute dans un fichier
//! compressé par tour.

mod backup;
mod telemetry;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use stintlab_core::{Feeling, Lap, LapStatus, Sample, SessionInfo, SessionKind, Weather};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("base de données : {0}")]
    Database(#[from] rusqlite::Error),
    #[error("fichier : {0}")]
    File(#[from] std::io::Error),
    #[error("télémétrie illisible : {0}")]
    Telemetry(&'static str),
    #[error("ce fichier n'est pas une sauvegarde de StintLab")]
    NotABackup,
    #[error("cette base a été créée par une version plus récente de StintLab")]
    TooRecent,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Chaque étape fait passer la base d'une version à la suivante. On n'en
/// modifie jamais une déjà publiée, on en ajoute une.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE session (
        id INTEGER PRIMARY KEY,
        game TEXT NOT NULL,
        car TEXT NOT NULL,
        car_name TEXT NOT NULL,
        track TEXT NOT NULL,
        layout TEXT NOT NULL,
        track_name TEXT NOT NULL,
        kind TEXT NOT NULL,
        started_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE stint (
        id INTEGER PRIMARY KEY,
        session_id INTEGER NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        started_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE lap (
        id INTEGER PRIMARY KEY,
        stint_id INTEGER NOT NULL REFERENCES stint(id) ON DELETE CASCADE,
        number INTEGER NOT NULL,
        time_ms INTEGER NOT NULL,
        sectors TEXT NOT NULL,
        status TEXT NOT NULL,
        air_temp REAL NOT NULL,
        road_temp REAL NOT NULL,
        UNIQUE (stint_id, number)
    );
    CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE INDEX stint_session ON stint(session_id);
",
    // Ressenti du pilote, un par virage et par stint.
    "
    CREATE TABLE feeling (
        stint_id INTEGER NOT NULL REFERENCES stint(id) ON DELETE CASCADE,
        corner INTEGER NOT NULL,
        value TEXT NOT NULL,
        PRIMARY KEY (stint_id, corner)
    );
",
    // Setup utilisé pendant chaque stint, avec son contenu : le fichier peut
    // changer ensuite. Et réglages essayés sans succès.
    "
    ALTER TABLE stint ADD COLUMN setup_track TEXT;
    ALTER TABLE stint ADD COLUMN setup_name TEXT;
    ALTER TABLE stint ADD COLUMN setup_text TEXT;
    CREATE TABLE tried (
        car TEXT NOT NULL,
        track TEXT NOT NULL,
        layout TEXT NOT NULL,
        change TEXT NOT NULL,
        PRIMARY KEY (car, track, layout, change)
    );
",
    "ALTER TABLE session ADD COLUMN note TEXT NOT NULL DEFAULT '';",
    // Régime maxi et réservoir de la voiture, 0 si inconnus.
    "
    ALTER TABLE session ADD COLUMN max_rpm INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE session ADD COLUMN tank REAL NOT NULL DEFAULT 0;
",
    // Adhérence et vent. Une adhérence à 0 est inconnue.
    "
    ALTER TABLE lap ADD COLUMN grip REAL NOT NULL DEFAULT 0;
    ALTER TABLE lap ADD COLUMN wind REAL NOT NULL DEFAULT 0;
",
    // Repères posés par le pilote. Sans tour s'il ne l'a pas bouclé.
    "
    CREATE TABLE mark (
        stint_id INTEGER NOT NULL REFERENCES stint(id) ON DELETE CASCADE,
        id INTEGER NOT NULL,
        lap INTEGER,
        pos REAL NOT NULL,
        PRIMARY KEY (stint_id, id)
    );
",
];

pub struct Storage {
    db: Connection,
    laps_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionRow {
    pub id: i64,
    pub car_name: String,
    pub track_name: String,
    pub kind: SessionKind,
    /// Secondes depuis 1970, UTC.
    pub started_at: i64,
    pub laps: u32,
    pub valid_laps: u32,
    pub best_ms: Option<i32>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LapRow {
    pub id: i64,
    pub stint_id: i64,
    pub number: u32,
    pub time_ms: i32,
    pub sectors: Vec<i32>,
    pub status: LapStatus,
    #[serde(flatten)]
    pub weather: Weather,
}

/// Un tour en base et l'endroit où lire sa télémétrie.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredLap {
    pub row: LapRow,
    pub file: PathBuf,
}

/// Un endroit que le pilote a voulu retenir en roulant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Mark {
    /// Heure de l'appui, en ms depuis 1970.
    pub id: i64,
    /// Numéro du tour dans le stint. `None` s'il n'est pas bouclé.
    pub lap: Option<u32>,
    /// Place sur le tour, de 0 à 1.
    pub pos: f32,
}

/// Tout ce qu'il faut pour analyser un stint déjà enregistré. Les fichiers se
/// lisent ensuite avec [`read_samples`], sans bloquer la base.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredStint {
    pub car: String,
    pub setup: Option<StoredSetup>,
    pub car_name: String,
    pub track_name: String,
    pub track: String,
    pub layout: String,
    pub max_rpm: u32,
    pub tank: f32,
    pub laps: Vec<StoredLap>,
}

/// Le setup d'un stint, tel qu'il était à ce moment-là.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSetup {
    pub track: String,
    pub name: String,
    pub text: String,
}

/// Une voiture sur un circuit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub car: String,
    pub car_name: String,
    pub track: String,
    pub layout: String,
    pub track_name: String,
}

/// Un stint avec au moins un tour valide.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StintRow {
    pub id: i64,
    /// Secondes depuis 1970, UTC.
    pub started_at: i64,
    pub setup_track: Option<String>,
    pub setup_name: Option<String>,
    /// Contenu du setup pendant ce stint.
    #[serde(skip)]
    pub setup_text: Option<String>,
    pub valid_laps: u32,
    pub best_ms: i32,
    pub mean_ms: i32,
    /// Conditions moyennes des tours valides.
    #[serde(flatten)]
    pub weather: Weather,
}

pub fn read_samples(file: &Path) -> Result<Vec<Sample>> {
    telemetry::decode(&fs::read(file)?)
}

/// Lit quatre colonnes à partir de `at` : air, piste, adhérence, vent.
fn weather(r: &rusqlite::Row, at: usize) -> rusqlite::Result<Weather> {
    Ok(Weather {
        air_temp: r.get(at)?,
        road_temp: r.get(at + 1)?,
        grip: r.get(at + 2)?,
        wind: r.get(at + 3)?,
    })
}

fn migrate(db: &mut Connection) -> Result<()> {
    let version: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > MIGRATIONS.len() {
        return Err(Error::TooRecent);
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
    }
    Ok(())
}

impl Storage {
    pub fn open(dir: &Path) -> Result<Self> {
        let laps_dir = dir.join("laps");
        fs::create_dir_all(&laps_dir)?;
        let mut db = Connection::open(dir.join("stintlab.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", true)?;

        migrate(&mut db)?;
        Ok(Storage { db, laps_dir })
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        let mut q = self
            .db
            .prepare("SELECT value FROM setting WHERE key = ?1")?;
        Ok(q.query_row([key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn add_session(
        &self,
        info: &SessionInfo,
        kind: SessionKind,
        car_name: &str,
        track_name: &str,
    ) -> Result<i64> {
        self.db.execute(
            "INSERT INTO session (game, car, car_name, track, layout, track_name, kind, max_rpm, tank)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                info.game,
                info.car,
                car_name,
                info.track,
                info.layout,
                track_name,
                tag(&kind),
                info.max_rpm,
                info.tank
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn add_stint(&self, session_id: i64, setup: Option<&StoredSetup>) -> Result<i64> {
        self.db.execute(
            "INSERT INTO stint (session_id, setup_track, setup_name, setup_text)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                session_id,
                setup.map(|s| &s.track),
                setup.map(|s| &s.name),
                setup.map(|s| &s.text)
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    /// La ligne n'est validée qu'une fois la télémétrie écrite : un tour en
    /// base a toujours son fichier.
    pub fn add_lap(&mut self, stint_id: i64, lap: &Lap) -> Result<i64> {
        let sectors = serde_json::to_string(&lap.sectors).unwrap_or_else(|_| "[]".into());
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO lap (stint_id, number, time_ms, sectors, status, air_temp, road_temp,
                              grip, wind)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                stint_id,
                lap.number,
                lap.time_ms,
                sectors,
                tag(&lap.status),
                lap.weather.air_temp,
                lap.weather.road_temp,
                lap.weather.grip,
                lap.weather.wind
            ],
        )?;
        let id = tx.last_insert_rowid();
        fs::write(
            lap_file(&self.laps_dir, id),
            telemetry::encode(&lap.samples)?,
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn set_lap_status(&self, stint_id: i64, number: u32, status: LapStatus) -> Result<()> {
        self.db.execute(
            "UPDATE lap SET status = ?3 WHERE stint_id = ?1 AND number = ?2 AND status <> ?3",
            params![stint_id, number, tag(&status)],
        )?;
        Ok(())
    }

    /// Sessions avec au moins un tour, la plus récente d'abord.
    pub fn sessions(&self) -> Result<Vec<SessionRow>> {
        let mut q = self.db.prepare(
            "SELECT s.id, s.car_name, s.track_name, s.kind, s.started_at, COUNT(*),
                    COUNT(*) FILTER (WHERE l.status = 'valid'),
                    MIN(l.time_ms) FILTER (WHERE l.status = 'valid'), s.note
             FROM session s JOIN stint t ON t.session_id = s.id JOIN lap l ON l.stint_id = t.id
             GROUP BY s.id ORDER BY s.started_at DESC, s.id DESC",
        )?;
        let rows = q.query_map([], |r| {
            Ok(SessionRow {
                id: r.get(0)?,
                car_name: r.get(1)?,
                track_name: r.get(2)?,
                kind: untag(&r.get::<_, String>(3)?).unwrap_or_default(),
                started_at: r.get(4)?,
                laps: r.get(5)?,
                valid_laps: r.get(6)?,
                best_ms: r.get(7)?,
                note: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_note(&self, session_id: i64, note: &str) -> Result<()> {
        self.db.execute(
            "UPDATE session SET note = ?2 WHERE id = ?1",
            params![session_id, note],
        )?;
        Ok(())
    }

    /// Efface la session, ses tours et leur télémétrie.
    pub fn delete_session(&self, session_id: i64) -> Result<()> {
        let laps = self.laps(session_id)?;
        self.db
            .execute("DELETE FROM session WHERE id = ?1", [session_id])?;
        for lap in laps {
            remove(&lap_file(&self.laps_dir, lap.id))?;
        }
        Ok(())
    }

    /// Place prise par la base et la télémétrie, en octets.
    pub fn used(&self) -> Result<u64> {
        let pages: u64 = self.db.query_row(
            "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
            [],
            |r| r.get(0),
        )?;
        let laps = fs::read_dir(&self.laps_dir)?;
        Ok(pages
            + laps
                .flatten()
                .filter_map(|f| f.metadata().ok())
                .map(|m| m.len())
                .sum::<u64>())
    }

    /// Efface la télémétrie des stints plus vieux que `days` jours. Leurs
    /// chronos, setups et notes restent.
    pub fn clean(&self, days: u32) -> Result<()> {
        let mut q = self.db.prepare(
            "SELECT l.id FROM lap l JOIN stint t ON t.id = l.stint_id
             WHERE t.started_at < unixepoch() - ?1 * 86400",
        )?;
        for id in q.query_map([days], |r| r.get::<_, i64>(0))? {
            remove(&lap_file(&self.laps_dir, id?))?;
        }
        Ok(())
    }

    pub fn laps(&self, session_id: i64) -> Result<Vec<LapRow>> {
        let mut q = self.db.prepare(
            "SELECT l.id, l.stint_id, l.number, l.time_ms, l.sectors, l.status,
                    l.air_temp, l.road_temp, l.grip, l.wind
             FROM lap l JOIN stint t ON t.id = l.stint_id
             WHERE t.session_id = ?1 ORDER BY t.id, l.number",
        )?;
        let rows = q.query_map([session_id], |r| {
            Ok(LapRow {
                id: r.get(0)?,
                stint_id: r.get(1)?,
                number: r.get(2)?,
                time_ms: r.get(3)?,
                sectors: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
                status: untag(&r.get::<_, String>(5)?).unwrap_or(LapStatus::Partial),
                weather: weather(r, 6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn stint(&self, stint_id: i64) -> Result<Option<StoredStint>> {
        let found = self
            .db
            .query_row(
                "SELECT s.id, s.car_name, s.track_name, s.track, s.layout, s.car,
                        t.setup_track, t.setup_name, t.setup_text, s.max_rpm, s.tank
                 FROM session s JOIN stint t ON t.session_id = s.id WHERE t.id = ?1",
                [stint_id],
                |r| {
                    let setup = match r.get(8)? {
                        Some(text) => Some(StoredSetup {
                            track: r.get(6)?,
                            name: r.get(7)?,
                            text,
                        }),
                        None => None,
                    };
                    let stint = StoredStint {
                        car: r.get(5)?,
                        setup,
                        car_name: r.get(1)?,
                        track_name: r.get(2)?,
                        track: r.get(3)?,
                        layout: r.get(4)?,
                        max_rpm: r.get(9)?,
                        tank: r.get(10)?,
                        laps: Vec::new(),
                    };
                    Ok((r.get::<_, i64>(0)?, stint))
                },
            )
            .optional()?;
        let Some((session, mut stint)) = found else {
            return Ok(None);
        };
        stint.laps = self
            .laps(session)?
            .into_iter()
            .filter(|l| l.stint_id == stint_id)
            .map(|row| StoredLap {
                file: lap_file(&self.laps_dir, row.id),
                row,
            })
            .collect();
        Ok(Some(stint))
    }

    /// La voiture et le circuit de la dernière session.
    pub fn last_place(&self) -> Result<Option<Place>> {
        Ok(self
            .db
            .query_row(
                "SELECT car, car_name, track, layout, track_name
                 FROM session ORDER BY started_at DESC, id DESC LIMIT 1",
                [],
                |r| {
                    Ok(Place {
                        car: r.get(0)?,
                        car_name: r.get(1)?,
                        track: r.get(2)?,
                        layout: r.get(3)?,
                        track_name: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    /// Stints comparables entre eux, le plus récent d'abord.
    pub fn stints(&self, place: &Place) -> Result<Vec<StintRow>> {
        let mut q = self.db.prepare(
            "SELECT t.id, t.started_at, t.setup_name, COUNT(*), MIN(l.time_ms),
                    CAST(AVG(l.time_ms) AS INTEGER), t.setup_text, t.setup_track,
                    AVG(l.air_temp), AVG(l.road_temp), AVG(l.grip), AVG(l.wind)
             FROM stint t JOIN session s ON s.id = t.session_id JOIN lap l ON l.stint_id = t.id
             WHERE s.car = ?1 AND s.track = ?2 AND s.layout = ?3 AND l.status = 'valid'
             GROUP BY t.id ORDER BY t.id DESC",
        )?;
        let rows = q.query_map([&place.car, &place.track, &place.layout], |r| {
            Ok(StintRow {
                id: r.get(0)?,
                started_at: r.get(1)?,
                setup_name: r.get(2)?,
                valid_laps: r.get(3)?,
                best_ms: r.get(4)?,
                mean_ms: r.get(5)?,
                setup_text: r.get(6)?,
                setup_track: r.get(7)?,
                weather: weather(r, 8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Changements essayés sans succès, tels que [`Storage::add_tried`] les a reçus.
    pub fn tried(&self, car: &str, track: &str, layout: &str) -> Result<Vec<String>> {
        let mut q = self
            .db
            .prepare("SELECT change FROM tried WHERE car = ?1 AND track = ?2 AND layout = ?3")?;
        let rows = q.query_map([car, track, layout], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_tried(&self, place: &Place, change: &str) -> Result<()> {
        self.db.execute(
            "INSERT OR IGNORE INTO tried (car, track, layout, change) VALUES (?1, ?2, ?3, ?4)",
            [&place.car, &place.track, &place.layout, change],
        )?;
        Ok(())
    }

    pub fn remove_tried(&self, place: &Place, change: &str) -> Result<()> {
        self.db.execute(
            "DELETE FROM tried WHERE car = ?1 AND track = ?2 AND layout = ?3 AND change = ?4",
            [&place.car, &place.track, &place.layout, change],
        )?;
        Ok(())
    }

    pub fn feelings(&self, stint_id: i64) -> Result<HashMap<u32, Feeling>> {
        let mut q = self
            .db
            .prepare("SELECT corner, value FROM feeling WHERE stint_id = ?1")?;
        let rows = q.query_map([stint_id], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(c, v)| Some((c, untag(&v)?)))
            .collect())
    }

    /// `None` efface le ressenti de ce virage.
    pub fn set_feeling(&self, stint_id: i64, corner: u32, value: Option<Feeling>) -> Result<()> {
        match value {
            Some(value) => self.db.execute(
                "INSERT INTO feeling (stint_id, corner, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (stint_id, corner) DO UPDATE SET value = excluded.value",
                params![stint_id, corner, tag(&value)],
            )?,
            None => self.db.execute(
                "DELETE FROM feeling WHERE stint_id = ?1 AND corner = ?2",
                params![stint_id, corner],
            )?,
        };
        Ok(())
    }

    /// Repères du stint, dans l'ordre où ils ont été posés.
    pub fn marks(&self, stint_id: i64) -> Result<Vec<Mark>> {
        let mut q = self
            .db
            .prepare("SELECT id, lap, pos FROM mark WHERE stint_id = ?1 ORDER BY id")?;
        let rows = q.query_map([stint_id], |r| {
            Ok(Mark {
                id: r.get(0)?,
                lap: r.get(1)?,
                pos: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ajoute un repère, ou met à jour son tour.
    pub fn set_mark(&self, stint_id: i64, mark: &Mark) -> Result<()> {
        self.db.execute(
            "INSERT INTO mark (stint_id, id, lap, pos) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (stint_id, id) DO UPDATE SET lap = excluded.lap",
            params![stint_id, mark.id, mark.lap, mark.pos],
        )?;
        Ok(())
    }

    pub fn delete_mark(&self, stint_id: i64, id: i64) -> Result<()> {
        self.db.execute(
            "DELETE FROM mark WHERE stint_id = ?1 AND id = ?2",
            [stint_id, id],
        )?;
        Ok(())
    }
}

/// Un fichier déjà absent n'est pas un problème.
fn remove(file: &Path) -> std::io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn lap_file(dir: &Path, id: i64) -> PathBuf {
    dir.join(format!("{id}.slt"))
}

/// Les énumérations sont stockées sous leur nom serde (`off_track`).
fn tag<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

fn untag<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(s.into())).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn lap(number: u32, time_ms: i32, status: LapStatus) -> Lap {
        let samples = (0..500)
            .map(|i| Sample {
                time_ms: i as f32 * 20.0,
                speed: 100.0 + i as f32,
                ..Default::default()
            })
            .collect();
        Lap {
            number,
            time_ms,
            sectors: vec![1, 2, 3],
            status,
            weather: Weather {
                air_temp: 24.0,
                road_temp: 31.0,
                grip: 0.98,
                wind: 6.0,
            },
            samples,
        }
    }

    pub fn info() -> SessionInfo {
        SessionInfo {
            game: "ac".into(),
            car: "bmw_m3_gt2".into(),
            track: "mugello".into(),
            ..Default::default()
        }
    }

    #[test]
    fn enregistre_et_relit_une_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Storage::open(dir.path()).unwrap();
        let session = s
            .add_session(&info(), SessionKind::Qualify, "BMW M3 GT2", "Mugello")
            .unwrap();
        s.add_session(&info(), SessionKind::Race, "Sans tour", "Mugello")
            .unwrap();
        let stint = s.add_stint(session, None).unwrap();
        s.add_lap(stint, &lap(1, 95_000, LapStatus::Valid)).unwrap();
        let second = lap(2, 90_000, LapStatus::Valid);
        let id = s.add_lap(stint, &second).unwrap();
        s.set_lap_status(stint, 1, LapStatus::Slow).unwrap();
        drop(s);

        let s = Storage::open(dir.path()).unwrap();
        let sessions = s.sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].kind, SessionKind::Qualify);
        assert_eq!(
            (
                sessions[0].laps,
                sessions[0].valid_laps,
                sessions[0].best_ms
            ),
            (2, 1, Some(90_000))
        );
        let laps = s.laps(session).unwrap();
        assert_eq!(laps[0].status, LapStatus::Slow);
        assert_eq!(laps[1].sectors, [1, 2, 3]);

        let stored = s.stint(stint).unwrap().unwrap();
        assert_eq!((stored.track.as_str(), stored.laps.len()), ("mugello", 2));
        assert_eq!(stored.laps[1].row.id, id);
        assert_eq!(read_samples(&stored.laps[1].file).unwrap(), second.samples);
        assert_eq!(s.stint(999).unwrap(), None);
    }

    #[test]
    fn garde_le_ressenti() {
        let dir = tempfile::tempdir().unwrap();
        let s = Storage::open(dir.path()).unwrap();
        let session = s
            .add_session(&info(), SessionKind::Practice, "BMW", "Mugello")
            .unwrap();
        let stint = s.add_stint(session, None).unwrap();
        s.set_feeling(stint, 3, Some(Feeling::RearSlides)).unwrap();
        s.set_feeling(stint, 3, Some(Feeling::FrontSlides)).unwrap();
        s.set_feeling(stint, 4, Some(Feeling::Nothing)).unwrap();
        s.set_feeling(stint, 4, None).unwrap();
        assert_eq!(
            s.feelings(stint).unwrap(),
            HashMap::from([(3, Feeling::FrontSlides)])
        );
    }

    #[test]
    fn garde_les_reperes() {
        let dir = tempfile::tempdir().unwrap();
        let s = Storage::open(dir.path()).unwrap();
        let session = s
            .add_session(&info(), SessionKind::Practice, "BMW", "Mugello")
            .unwrap();
        let stint = s.add_stint(session, None).unwrap();
        let mark = |id, lap| Mark { id, lap, pos: 0.25 };
        for m in [mark(20, None), mark(10, Some(1)), mark(20, Some(2))] {
            s.set_mark(stint, &m).unwrap();
        }
        let kept = [mark(10, Some(1)), mark(20, Some(2))];
        assert_eq!(s.marks(stint).unwrap(), kept);
        s.delete_mark(stint, 10).unwrap();
        assert_eq!(s.marks(stint).unwrap(), kept[1..]);
        s.delete_session(session).unwrap();
        assert!(s.marks(stint).unwrap().is_empty());
    }

    #[test]
    fn garde_le_setup_de_chaque_stint_et_les_essais_rates() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Storage::open(dir.path()).unwrap();
        assert_eq!(s.last_place().unwrap(), None);
        let session = s
            .add_session(&info(), SessionKind::Practice, "BMW", "Mugello")
            .unwrap();
        let setup = StoredSetup {
            track: "mugello".into(),
            name: "stint-01".into(),
            text: "[FUEL]\nVALUE=40\n".into(),
        };
        let first = s.add_stint(session, Some(&setup)).unwrap();
        let second = s.add_stint(session, None).unwrap();
        s.add_stint(session, None).unwrap();
        for (stint, ms) in [(first, 90_500), (second, 90_000)] {
            s.add_lap(stint, &lap(1, ms, LapStatus::Valid)).unwrap();
        }
        assert_eq!(s.stint(first).unwrap().unwrap().setup, Some(setup));
        assert_eq!(s.stint(second).unwrap().unwrap().setup, None);

        let place = s.last_place().unwrap().unwrap();
        let rows = s.stints(&place).unwrap();
        let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids, [second, first]);
        assert_eq!(rows[1].setup_name.as_deref(), Some("stint-01"));

        s.add_tried(&place, "a").unwrap();
        s.add_tried(&place, "a").unwrap();
        s.add_tried(&place, "b").unwrap();
        s.remove_tried(&place, "b").unwrap();
        assert_eq!(s.tried("bmw_m3_gt2", "mugello", "").unwrap(), ["a"]);
        assert!(s.tried("bmw_m3_gt2", "imola", "").unwrap().is_empty());
    }

    #[test]
    fn met_a_jour_une_base_de_la_premiere_version() {
        let dir = tempfile::tempdir().unwrap();
        let db = Connection::open(dir.path().join("stintlab.db")).unwrap();
        db.execute_batch(MIGRATIONS[0]).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        db.execute("INSERT INTO setting VALUES ('ac_dir', 'x')", [])
            .unwrap();
        drop(db);
        let s = Storage::open(dir.path()).unwrap();
        assert_eq!(s.setting("ac_dir").unwrap().as_deref(), Some("x"));
        assert!(s.feelings(1).unwrap().is_empty());
    }

    #[test]
    fn garde_les_parametres() {
        let dir = tempfile::tempdir().unwrap();
        let s = Storage::open(dir.path()).unwrap();
        assert_eq!(s.setting("ac_dir").unwrap(), None);
        s.set_setting("ac_dir", "a").unwrap();
        s.set_setting("ac_dir", "b").unwrap();
        assert_eq!(s.setting("ac_dir").unwrap().as_deref(), Some("b"));
    }

    #[test]
    fn refuse_une_base_plus_recente() {
        let dir = tempfile::tempdir().unwrap();
        let s = Storage::open(dir.path()).unwrap();
        s.db.pragma_update(None, "user_version", 99).unwrap();
        drop(s);
        assert!(matches!(Storage::open(dir.path()), Err(Error::TooRecent)));
    }
}

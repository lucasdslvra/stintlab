//! Sessions et tours en base SQLite, télémétrie brute dans un fichier
//! compressé par tour.

mod telemetry;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use stintlab_core::{Lap, LapStatus, Sample, SessionInfo, SessionKind};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("base de données : {0}")]
    Database(#[from] rusqlite::Error),
    #[error("fichier : {0}")]
    File(#[from] std::io::Error),
    #[error("télémétrie illisible : {0}")]
    Telemetry(&'static str),
    #[error("cette base a été créée par une version plus récente de StintLab")]
    TooRecent,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Chaque étape fait passer la base d'une version à la suivante. On n'en
/// modifie jamais une déjà publiée, on en ajoute une.
const MIGRATIONS: &[&str] = &["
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
"];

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
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LapRow {
    pub id: i64,
    pub stint_id: i64,
    pub number: u32,
    pub time_ms: i32,
    pub sectors: Vec<i32>,
    pub status: LapStatus,
}

impl Storage {
    pub fn open(dir: &Path) -> Result<Self> {
        let laps_dir = dir.join("laps");
        fs::create_dir_all(&laps_dir)?;
        let mut db = Connection::open(dir.join("stintlab.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", true)?;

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
            "INSERT INTO session (game, car, car_name, track, layout, track_name, kind)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                info.game,
                info.car,
                car_name,
                info.track,
                info.layout,
                track_name,
                tag(&kind)
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn add_stint(&self, session_id: i64) -> Result<i64> {
        self.db
            .execute("INSERT INTO stint (session_id) VALUES (?1)", [session_id])?;
        Ok(self.db.last_insert_rowid())
    }

    /// La ligne n'est validée qu'une fois la télémétrie écrite : un tour en
    /// base a toujours son fichier.
    pub fn add_lap(&mut self, stint_id: i64, lap: &Lap) -> Result<i64> {
        let sectors = serde_json::to_string(&lap.sectors).unwrap_or_else(|_| "[]".into());
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO lap (stint_id, number, time_ms, sectors, status, air_temp, road_temp)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                stint_id,
                lap.number,
                lap.time_ms,
                sectors,
                tag(&lap.status),
                lap.air_temp,
                lap.road_temp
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
                    MIN(l.time_ms) FILTER (WHERE l.status = 'valid')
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
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn laps(&self, session_id: i64) -> Result<Vec<LapRow>> {
        let mut q = self.db.prepare(
            "SELECT l.id, l.stint_id, l.number, l.time_ms, l.sectors, l.status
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
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn samples(&self, lap_id: i64) -> Result<Option<Vec<Sample>>> {
        let known: Option<i64> = self
            .db
            .query_row("SELECT id FROM lap WHERE id = ?1", [lap_id], |r| r.get(0))
            .optional()?;
        known
            .map(|id| telemetry::decode(&fs::read(lap_file(&self.laps_dir, id))?))
            .transpose()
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

    fn lap(number: u32, time_ms: i32, status: LapStatus) -> Lap {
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
            air_temp: 24.0,
            road_temp: 31.0,
            samples,
        }
    }

    fn info() -> SessionInfo {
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
        let stint = s.add_stint(session).unwrap();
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
        assert_eq!(s.samples(id).unwrap().unwrap(), second.samples);
        assert_eq!(s.samples(999).unwrap(), None);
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

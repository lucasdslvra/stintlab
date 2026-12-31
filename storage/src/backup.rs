//! Sauvegarde de tout l'historique dans un seul fichier : une copie de la base
//! avec la télémétrie rangée dans une table de plus.

use crate::{lap_file, migrate, remove, Error, Result, Storage};
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};

/// Colonnes recopiées telles quelles, sans les numéros qui changent d'un PC à
/// l'autre.
const SESSION: &str =
    "game, car, car_name, track, layout, track_name, kind, started_at, note, max_rpm, tank";
const STINT: &str = "started_at, setup_track, setup_name, setup_text";
const LAP: &str = "number, time_ms, sectors, status, air_temp, road_temp, grip, wind";

impl Storage {
    /// Remplace `file` seulement une fois la sauvegarde complète.
    pub fn backup(&self, file: &Path) -> Result<()> {
        let partial = beside(file, "partiel");
        remove(&partial)?;
        let done = self
            .write_backup(&partial)
            .and_then(|()| Ok(fs::rename(&partial, file)?));
        if done.is_err() {
            let _ = remove(&partial);
        }
        done
    }

    fn write_backup(&self, file: &Path) -> Result<()> {
        self.db
            .execute("VACUUM INTO ?1", [file.to_string_lossy()])?;
        let mut copy = Connection::open(file)?;
        let tx = copy.transaction()?;
        tx.execute_batch(
            "CREATE TABLE telemetry (lap_id INTEGER PRIMARY KEY, data BLOB NOT NULL)",
        )?;
        for id in ids(&tx, "SELECT id FROM lap", [])? {
            let lap = lap_file(&self.laps_dir, id);
            // La télémétrie des vieux tours a pu être nettoyée.
            if lap.exists() {
                tx.execute(
                    "INSERT INTO telemetry VALUES (?1, ?2)",
                    params![id, fs::read(lap)?],
                )?;
            }
        }
        Ok(tx.commit()?)
    }

    /// Ajoute les sessions de la sauvegarde qui manquent ici, sans toucher aux
    /// autres. Rend leur nombre.
    pub fn restore(&mut self, file: &Path) -> Result<u32> {
        // Une sauvegarde ancienne est mise à jour sur une copie.
        let copy = self.laps_dir.with_file_name("restauration.db");
        remove(&copy)?;
        fs::copy(file, &copy)?;
        let done = open_backup(&copy).and_then(|()| {
            self.db
                .execute("ATTACH ?1 AS old", [copy.to_string_lossy()])?;
            let mut written = Vec::new();
            let added = self.merge(&mut written);
            if added.is_err() {
                written.iter().for_each(|f| drop(remove(f)));
            }
            self.db.execute("DETACH old", [])?;
            added
        });
        remove(&copy)?;
        done
    }

    fn merge(&mut self, written: &mut Vec<PathBuf>) -> Result<u32> {
        let tx = self.db.transaction()?;
        let missing = ids(
            &tx,
            "SELECT id FROM old.session o WHERE NOT EXISTS (
                SELECT 1 FROM main.session s WHERE s.car = o.car AND s.track = o.track
                AND s.layout = o.layout AND s.started_at = o.started_at)
             ORDER BY started_at, id",
            [],
        )?;
        for &old in &missing {
            let session = copy_row(&tx, "session", SESSION, old, None)?;
            for old in ids(&tx, "SELECT id FROM old.stint WHERE session_id = ?1", [old])? {
                let stint = copy_row(&tx, "stint", STINT, old, Some(("session_id", session)))?;
                tx.execute(
                    "INSERT INTO main.feeling (stint_id, corner, value)
                     SELECT ?1, corner, value FROM old.feeling WHERE stint_id = ?2",
                    [stint, old],
                )?;
                tx.execute(
                    "INSERT INTO main.mark (stint_id, id, lap, pos)
                     SELECT ?1, id, lap, pos FROM old.mark WHERE stint_id = ?2",
                    [stint, old],
                )?;
                for old in ids(&tx, "SELECT id FROM old.lap WHERE stint_id = ?1", [old])? {
                    let lap = copy_row(&tx, "lap", LAP, old, Some(("stint_id", stint)))?;
                    let data: Option<Vec<u8>> = tx
                        .query_row(
                            "SELECT data FROM old.telemetry WHERE lap_id = ?1",
                            [old],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if let Some(data) = data {
                        let file = lap_file(&self.laps_dir, lap);
                        written.push(file.clone());
                        fs::write(file, data)?;
                    }
                }
            }
        }
        tx.execute(
            "INSERT OR IGNORE INTO main.tried SELECT * FROM old.tried",
            [],
        )?;
        tx.commit()?;
        Ok(missing.len() as u32)
    }
}

/// Vérifie que c'est bien une sauvegarde et la met au format actuel.
fn open_backup(file: &Path) -> Result<()> {
    let mut db = Connection::open(file)?;
    let tables = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE name IN ('session', 'telemetry')",
        [],
        |r| r.get::<_, i64>(0),
    );
    // Un fichier qui n'est pas une base échoue ici.
    if tables.ok() != Some(2) {
        return Err(Error::NotABackup);
    }
    migrate(&mut db)
}

fn copy_row(
    db: &Connection,
    table: &str,
    columns: &str,
    old: i64,
    parent: Option<(&str, i64)>,
) -> Result<i64> {
    match parent {
        Some((key, id)) => db.execute(
            &format!(
                "INSERT INTO main.{table} ({key}, {columns})
                 SELECT ?2, {columns} FROM old.{table} WHERE id = ?1"
            ),
            [old, id],
        ),
        None => db.execute(
            &format!(
                "INSERT INTO main.{table} ({columns}) SELECT {columns} FROM old.{table} WHERE id = ?1"
            ),
            [old],
        ),
    }?;
    Ok(db.last_insert_rowid())
}

fn ids(db: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Vec<i64>> {
    let mut q = db.prepare(sql)?;
    let rows = q.query_map(params, |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn beside(file: &Path, extension: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".");
    name.push(extension);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{info, lap};
    use crate::{read_samples, Mark, StoredSetup};
    use stintlab_core::{Feeling, LapStatus, SessionKind};

    const MARK: Mark = Mark {
        id: 5,
        lap: Some(1),
        pos: 0.5,
    };

    fn fill(s: &mut Storage) -> (i64, i64) {
        let session = s
            .add_session(&info(), SessionKind::Practice, "BMW", "Mugello")
            .unwrap();
        let setup = StoredSetup {
            track: "mugello".into(),
            name: "stint-01".into(),
            text: "[FUEL]\nVALUE=40".into(),
        };
        let stint = s.add_stint(session, Some(&setup)).unwrap();
        s.add_lap(stint, &lap(1, 90_000, LapStatus::Valid)).unwrap();
        s.set_feeling(stint, 3, Some(Feeling::FrontSlides)).unwrap();
        s.set_mark(stint, &MARK).unwrap();
        s.set_note(session, "piste froide").unwrap();
        (session, stint)
    }

    #[test]
    fn sauvegarde_puis_restaure_ailleurs() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut from = Storage::open(a.path()).unwrap();
        let (_, stint) = fill(&mut from);
        let file = a.path().join("historique.stintlab");
        from.backup(&file).unwrap();
        from.backup(&file).unwrap();
        assert_eq!(from.restore(&file).unwrap(), 0, "déjà tout ici");

        let mut to = Storage::open(b.path()).unwrap();
        // Un autre numéro de tour et de stint que dans la sauvegarde.
        let (other, _) = fill(&mut to);
        to.db
            .execute("UPDATE session SET started_at = 1", [])
            .unwrap();
        assert_eq!(to.restore(&file).unwrap(), 1);
        let sessions = to.sessions().unwrap();
        assert_eq!(sessions.len(), 2);
        let new = sessions.iter().find(|s| s.id != other).unwrap();
        assert_eq!(new.note, "piste froide");
        let id = to.laps(new.id).unwrap()[0].stint_id;
        let (old, new) = (
            from.stint(stint).unwrap().unwrap(),
            to.stint(id).unwrap().unwrap(),
        );
        assert_eq!(old.setup, new.setup);
        assert_eq!(
            read_samples(&old.laps[0].file).unwrap(),
            read_samples(&new.laps[0].file).unwrap()
        );
        assert_eq!(to.feelings(id).unwrap()[&3], Feeling::FrontSlides);
        assert_eq!(to.marks(id).unwrap(), [MARK]);
        assert_eq!(to.restore(&file).unwrap(), 0);
    }

    #[test]
    fn refuse_un_autre_fichier() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Storage::open(dir.path()).unwrap();
        let file = dir.path().join("photo.png");
        fs::write(&file, "pas une base").unwrap();
        assert!(matches!(s.restore(&file), Err(Error::NotABackup)));
        assert!(s.restore(&dir.path().join("absent")).is_err());
    }

    #[test]
    fn supprime_et_nettoie() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Storage::open(dir.path()).unwrap();
        let (session, stint) = fill(&mut s);
        let file = s.stint(stint).unwrap().unwrap().laps[0].file.clone();
        s.clean(1).unwrap();
        assert!(file.exists(), "trop récent");
        s.db.execute("UPDATE stint SET started_at = 1", []).unwrap();
        let used = s.used().unwrap();
        s.clean(1).unwrap();
        assert!(!file.exists() && s.used().unwrap() < used);
        assert_eq!(s.laps(session).unwrap().len(), 1);
        s.delete_session(session).unwrap();
        assert!(s.sessions().unwrap().is_empty());
        assert_eq!(s.stint(stint).unwrap(), None);
    }
}

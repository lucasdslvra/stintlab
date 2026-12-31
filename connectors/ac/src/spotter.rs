//! Le module spotter : un petit script que le jeu exécute et qui montre les
//! autres voitures. StintLab ne l'ajoute ou ne l'enlève que si le pilote le
//! demande, et ne touche à aucun autre fichier du jeu.

use crate::Install;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use stintlab_core::{Rival, Traffic};

const NAME: &str = "StintLabSpotter";
const SCRIPT: &str = include_str!("../module/StintLabSpotter.py");
/// La première ligne de toutes les versions de nos fichiers contient ces mots :
/// ils disent qu'ils sont à nous.
const SIGNATURE: &str = "Module spotter de StintLab";

/// Un dossier du module : où il va dans le jeu, et ses fichiers.
struct Part {
    apps: &'static str,
    files: &'static [(&'static str, &'static str)],
}

const PARTS: [Part; 2] = [
    // Où sont les voitures : le Python du jeu suffit.
    Part {
        apps: "python",
        files: &[("StintLabSpotter.py", SCRIPT)],
    },
    // Leur essence et leurs pneus : il faut Custom Shaders Patch. Sans lui, le
    // jeu ignore ce dossier.
    Part {
        apps: "lua",
        files: &[
            (
                "StintLabSpotter.lua",
                include_str!("../module/StintLabSpotter.lua"),
            ),
            ("manifest.ini", include_str!("../module/manifest.ini")),
        ],
    },
];

const MAGIC: u32 = 0x5053_4C53;
const VERSION: u32 = 1;
const MAX_CARS: usize = 64;
const CONNECTED: i32 = 1;
const IN_PIT: i32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Car {
    flags: i32,
    laps: i32,
    world: [f32; 3],
    speed: f32,
    pos: f32,
    last_ms: i32,
}

/// Ce que le script écrit. Tous les champs acceptent n'importe quels bits.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Page {
    magic: u32,
    version: u32,
    /// Change à chaque écriture, impair tant qu'elle n'est pas finie.
    pub number: u32,
    count: u32,
    length: f32,
    cars: [Car; MAX_CARS],
}

/// `None` si la page n'est pas prête ou vient d'une autre version. Le jeu donne
/// toujours le numéro 0 à la voiture du joueur.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn traffic(page: &Page) -> Option<Traffic> {
    let ready = page.magic == MAGIC && page.version == VERSION && page.number.is_multiple_of(2);
    if !ready {
        return None;
    }
    let count = (page.count as usize).min(MAX_CARS);
    let mut cars = page.cars[..count].iter().zip(0..).filter_map(|(c, id)| {
        let sound = [c.world[0], c.world[1], c.world[2], c.speed, c.pos];
        let there = c.flags & CONNECTED != 0 && sound.iter().all(|v| v.is_finite());
        there.then(|| Rival {
            id,
            world: c.world,
            speed: c.speed,
            pos: c.pos.clamp(0.0, 1.0),
            laps: c.laps.max(0) as u32,
            last_ms: c.last_ms.max(0),
            in_pit: c.flags & IN_PIT != 0,
        })
    });
    let me = cars.next().filter(|c| c.id == 0)?;
    Some(Traffic {
        me,
        others: cars.collect(),
        length: if page.length.is_finite() {
            page.length.max(0.0)
        } else {
            0.0
        },
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpotterState {
    Missing,
    Installed,
    /// Incomplet, ou laissé par une autre version de StintLab.
    Outdated,
    /// Ce nom est déjà pris par des fichiers qui ne sont pas à nous.
    Foreign,
}

use SpotterState::{Foreign, Installed, Missing, Outdated};

/// L'état d'un ensemble, d'après celui de ses morceaux.
fn all(states: &[SpotterState]) -> SpotterState {
    match states {
        s if s.contains(&Foreign) => Foreign,
        [first, rest @ ..] if rest.iter().all(|s| s == first) => *first,
        _ => Outdated,
    }
}

impl Part {
    fn state(&self, dir: &Path) -> SpotterState {
        let states: Vec<_> = self
            .files
            .iter()
            .map(|(name, text)| match fs::read_to_string(dir.join(name)) {
                Ok(found) if found == *text => Installed,
                Ok(found) if found.lines().next().is_some_and(|l| l.contains(SIGNATURE)) => {
                    Outdated
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Missing,
                _ => Foreign,
            })
            .collect();
        match all(&states) {
            Missing if !is_free(dir) => Foreign,
            state => state,
        }
    }
}

/// Absent, ou dossier vide.
fn is_free(dir: &Path) -> bool {
    fs::read_dir(dir).map_or(!dir.exists(), |mut d| d.next().is_none())
}

impl Install {
    fn spotter_dir(&self, part: &Part) -> PathBuf {
        self.root().join("apps").join(part.apps).join(NAME)
    }

    pub fn spotter(&self) -> SpotterState {
        all(&PARTS.map(|p| p.state(&self.spotter_dir(&p))))
    }

    /// Ajoute le module, ou le met à jour. Ne remplace rien d'autre.
    pub fn add_spotter(&self) -> io::Result<()> {
        for part in &PARTS {
            let dir = self.spotter_dir(part);
            if part.state(&dir) == Foreign {
                return Err(io::Error::other(format!(
                    "Le dossier {} existe déjà et ne vient pas de StintLab.",
                    dir.display()
                )));
            }
        }
        for part in &PARTS {
            let dir = self.spotter_dir(part);
            fs::create_dir_all(&dir)?;
            for (name, text) in part.files {
                fs::write(dir.join(name), text)?;
            }
        }
        Ok(())
    }

    /// Enlève le module et ce que Python en a tiré, rien d'autre.
    pub fn remove_spotter(&self) -> io::Result<()> {
        for part in &PARTS {
            let dir = self.spotter_dir(part);
            if !matches!(part.state(&dir), Installed | Outdated) {
                continue;
            }
            for (name, _) in part.files {
                match fs::remove_file(dir.join(name)) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
            let cache = dir.join("__pycache__");
            for file in fs::read_dir(&cache).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.starts_with(&format!("{NAME}.")) && name.ends_with(".pyc") {
                    fs::remove_file(file.path())?;
                }
            }
            // Un dossier où il reste quelque chose n'est pas enlevé.
            let _ = fs::remove_dir(&cache);
            let _ = fs::remove_dir(&dir);
        }
        Ok(())
    }
}

/// Le joueur, une voiture à côté et une place vide.
#[cfg(test)]
pub fn sample() -> Page {
    let car = |flags, x| Car {
        flags,
        laps: 3,
        world: [x, 0.0, 20.0],
        speed: 180.0,
        pos: 0.4,
        last_ms: 108_300,
    };
    let mut cars = [car(0, 0.0); MAX_CARS];
    cars[0] = car(CONNECTED, 0.0);
    cars[2] = car(CONNECTED | IN_PIT, 3.0);
    Page {
        magic: MAGIC,
        version: VERSION,
        number: 4,
        count: 3,
        length: 5_245.0,
        cars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn la_page_est_celle_du_script() {
        // `HEADER` et `CAR` dans le script.
        assert!(SCRIPT.contains(r#"struct.Struct("<IIIIf")"#));
        assert!(SCRIPT.contains(r#"struct.Struct("<ii5fi")"#));
        assert_eq!(offset_of!(Page, cars), 20);
        assert_eq!(size_of::<Car>(), 32);
        assert!(SCRIPT.contains(&format!("MAGIC = {MAGIC:#X}").replace("0X", "0x")));
        assert!(SCRIPT.contains(&format!("\nVERSION = {VERSION}\nMAX_CARS = {MAX_CARS}\n")));
        for (name, text) in PARTS.iter().flat_map(|p| p.files) {
            assert!(text.lines().next().unwrap().contains(SIGNATURE), "{name}");
            assert!(text.is_ascii(), "{name}");
        }
    }

    #[test]
    fn ne_garde_que_les_voitures_presentes() {
        let page = sample();
        let found = traffic(&page).unwrap();
        assert_eq!((found.me.id, found.me.laps), (0, 3));
        assert_eq!(found.others.len(), 1);
        assert!(found.others[0].in_pit && found.others[0].id == 2);
        assert_eq!(found.length, 5_245.0);
        assert!(traffic(&Page { number: 5, ..page }).is_none());
        assert!(traffic(&Page { version: 2, ..page }).is_none());
        assert!(traffic(&Page { count: 0, ..page }).is_none());
    }

    #[test]
    fn s_installe_et_s_enleve_sans_toucher_au_reste() {
        let root = tempfile::tempdir().unwrap();
        for dir in ["content/cars", "content/tracks", "apps/python/Autre"] {
            fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        let install = Install::at(root.path()).unwrap();
        let [dir, csp] = PARTS.map(|p| install.spotter_dir(&p));
        let script = dir.join("StintLabSpotter.py");
        assert_eq!(install.spotter(), Missing);
        install.add_spotter().unwrap();
        assert_eq!(install.spotter(), Installed);
        assert!(csp.join("StintLabSpotter.lua").is_file() && csp.join("manifest.ini").is_file());

        fs::write(&script, format!("# {SIGNATURE}\n# ancien")).unwrap();
        assert_eq!(install.spotter(), Outdated);
        install.add_spotter().unwrap();
        assert_eq!(install.spotter(), Installed);
        // Une version d'avant n'avait que la partie Python.
        fs::remove_dir_all(&csp).unwrap();
        assert_eq!(install.spotter(), Outdated);
        install.add_spotter().unwrap();

        let cache = dir.join("__pycache__");
        fs::create_dir(&cache).unwrap();
        fs::write(cache.join("StintLabSpotter.cpython-33.pyc"), "x").unwrap();
        install.remove_spotter().unwrap();
        assert!(!dir.exists() && !csp.exists());
        assert!(root.path().join("apps/python/Autre").is_dir());

        // Un fichier du même nom qui n'est pas à nous reste intact, et rien
        // n'est installé à côté.
        fs::create_dir(&dir).unwrap();
        fs::write(&script, "import ac").unwrap();
        assert_eq!(install.spotter(), Foreign);
        assert!(install.add_spotter().is_err() && !csp.exists());
        install.remove_spotter().unwrap();
        assert_eq!(fs::read_to_string(&script).unwrap(), "import ac");
    }
}

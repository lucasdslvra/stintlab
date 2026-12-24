//! Lecture des fichiers du jeu : noms, tracés et virages.

use crate::acd::Archive;
use std::fs;
use std::path::{Component, Path, PathBuf};
use stintlab_core::{Point, Section, TrackMap};

/// Distance minimale entre deux points du tracé affiché, en mètres.
const OUTLINE_STEP: f32 = 6.0;

/// Le dossier d'installation d'Assetto Corsa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    root: PathBuf,
}

impl Install {
    /// Accepte un dossier seulement s'il ressemble bien à Assetto Corsa.
    pub fn at(root: impl Into<PathBuf>) -> Option<Self> {
        let root = root.into();
        let known = root.join("content/cars").is_dir() && root.join("content/tracks").is_dir();
        known.then_some(Install { root })
    }

    /// Cherche le jeu dans toutes les bibliothèques Steam.
    pub fn find() -> Option<Self> {
        let steam = steam_dir()?;
        let libraries = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf"))
            .map(|t| library_paths(&t))
            .unwrap_or_default();
        std::iter::once(steam)
            .chain(libraries)
            .find_map(|lib| Install::at(lib.join("steamapps/common/assettocorsa")))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Les données de la voiture. Avec une archive et un dossier `data`, c'est
    /// l'archive qui compte : le dossier peut être une vieille copie.
    pub(crate) fn car_data(&self, car: &str) -> Option<CarData> {
        let dir = child(&self.root.join("content/cars"), car)?;
        let archive = dir.join("data.acd");
        if archive.is_file() {
            return Archive::open(&archive, car).map(CarData::Archive);
        }
        let data = dir.join("data");
        data.is_dir().then_some(CarData::Folder(data))
    }

    /// Nombre de voitures installées, et combien laissent lire les limites de
    /// leurs réglages.
    pub fn car_counts(&self) -> (u32, u32) {
        let cars = fs::read_dir(self.root.join("content").join("cars"));
        let names = cars.into_iter().flatten().flatten().filter_map(|car| {
            let folder = car.file_type().ok()?.is_dir();
            folder.then(|| car.file_name().into_string().ok())?
        });
        names.fold((0, 0), |(all, open), car| {
            let readable = self.car_spec(&car).is_some();
            (all + 1, open + u32::from(readable))
        })
    }

    pub fn car_name(&self, car: &str) -> Option<String> {
        let dir = child(&self.root.join("content/cars"), car)?;
        ui_name(&dir.join("ui/ui_car.json"))
    }

    pub fn track_name(&self, track: &str, layout: &str) -> Option<String> {
        let ui = child(&self.root.join("content/tracks"), track)?.join("ui");
        let ui = if layout.is_empty() {
            ui
        } else {
            child(&ui, layout)?
        };
        ui_name(&ui.join("ui_track.json"))
    }

    pub fn track_map(&self, track: &str, layout: &str) -> Option<TrackMap> {
        let dir = child(&self.root.join("content/tracks"), track)?;
        let dir = if layout.is_empty() {
            dir
        } else {
            child(&dir, layout)?
        };
        let outline = fs::read(dir.join("ai/fast_lane.ai"))
            .ok()
            .and_then(|b| parse_ai_line(&b))
            .unwrap_or_default();
        let sections = read_text(&dir.join("data/sections.ini"))
            .map(|t| parse_sections(&t))
            .unwrap_or_default();
        Some(TrackMap { outline, sections })
    }
}

pub(crate) enum CarData {
    Folder(PathBuf),
    Archive(Archive),
}

impl CarData {
    pub fn read(&self, name: &str) -> Option<String> {
        match self {
            CarData::Folder(dir) => read_text(&child(dir, name)?),
            CarData::Archive(archive) => archive.read(name).map(str::to_string),
        }
    }
}

/// Descend dans un sous-dossier dont le nom vient du jeu, sans jamais sortir
/// du dossier parent.
pub(crate) fn child(parent: &Path, name: &str) -> Option<PathBuf> {
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(_)), None) => Some(parent.join(name)),
        _ => None,
    }
}

pub(crate) fn read_text(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| decode(&b))
}

/// Les mods mélangent UTF-8, UTF-8 avec BOM et ANSI.
pub(crate) fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
        Err(_) => bytes.iter().map(|b| char::from(*b)).collect(),
    }
}

fn ui_name(path: &Path) -> Option<String> {
    parse_ui_name(&read_text(path)?)
}

fn parse_ui_name(text: &str) -> Option<String> {
    // Les fichiers officiels contiennent des retours à la ligne au milieu des
    // descriptions, ce que JSON interdit.
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let json: serde_json::Value = serde_json::from_str(&clean).ok()?;
    let name = json.get("name")?.as_str()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `fast_lane.ai`, version 7 : quatre entiers (version, nombre de points, deux
/// réservés), puis pour chaque point x, y, z, distance et numéro.
fn parse_ai_line(bytes: &[u8]) -> Option<Vec<Point>> {
    const HEADER: usize = 16;
    const RECORD: usize = 20;
    let int = |at: usize| Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if int(0)? != 7 {
        return None;
    }
    let count = usize::try_from(int(4)?).ok()?;
    let records = bytes.get(HEADER..HEADER.checked_add(count.checked_mul(RECORD)?)?)?;
    let mut out: Vec<Point> = Vec::new();
    for r in records.as_chunks::<RECORD>().0 {
        let float = |at: usize| f32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
        let p = Point {
            x: float(0),
            z: float(8),
        };
        if !p.x.is_finite() || !p.z.is_finite() {
            return None;
        }
        if out
            .last()
            .is_none_or(|q| (p.x - q.x).hypot(p.z - q.z) >= OUTLINE_STEP)
        {
            out.push(p);
        }
    }
    (out.len() > 2).then_some(out)
}

fn parse_sections(text: &str) -> Vec<Section> {
    let mut out = Vec::new();
    let (mut start, mut end, mut name) = (None, None, None);
    let mut flush = |start: &mut Option<f32>, end: &mut Option<f32>, name: &mut Option<String>| {
        if let (Some(start), Some(end), Some(name)) = (start.take(), end.take(), name.take()) {
            out.push(Section { name, start, end });
        }
    };
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            flush(&mut start, &mut end, &mut name);
        } else if let Some((key, value)) = line.split_once('=') {
            let value = value.trim();
            match key.trim() {
                "IN" => start = value.parse().ok(),
                "OUT" => end = value.parse().ok(),
                "TEXT" if !value.is_empty() => name = Some(value.to_string()),
                _ => {}
            }
        }
    }
    flush(&mut start, &mut end, &mut name);
    out
}

/// Extrait les chemins de `libraryfolders.vdf`.
fn library_paths(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|l| {
            let mut parts = l.split('"').filter(|p| !p.trim().is_empty());
            (parts.next()? == "path").then(|| parts.next())?
        })
        .map(|p| PathBuf::from(p.replace("\\\\", "\\")))
        .collect()
}

#[cfg(windows)]
fn steam_dir() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam")
        .ok()?;
    key.get_value::<String, _>("SteamPath")
        .ok()
        .map(PathBuf::from)
}

#[cfg(not(windows))]
fn steam_dir() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acd::pack;

    fn ai_line(points: &[(f32, f32)]) -> Vec<u8> {
        let mut b = Vec::new();
        for v in [7, points.len() as i32, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        for (i, (x, z)) in points.iter().enumerate() {
            for v in [*x, 0.5, *z, i as f32 * 10.0] {
                b.extend(v.to_le_bytes());
            }
            b.extend((i as i32).to_le_bytes());
        }
        b.extend([0; 32]);
        b
    }

    #[test]
    fn lit_le_trace() {
        let line = parse_ai_line(&ai_line(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
        ]));
        let xz: Vec<_> = line.unwrap().iter().map(|p| (p.x, p.z)).collect();
        assert_eq!(xz, [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
    }

    #[test]
    fn refuse_un_trace_abime() {
        let mut b = ai_line(&[(0.0, 0.0); 4]);
        assert_eq!(parse_ai_line(&b), None, "tous les points au même endroit");
        b.truncate(40);
        assert_eq!(parse_ai_line(&b), None);
        assert_eq!(parse_ai_line(&[]), None);
        b[4..8].copy_from_slice(&(-1i32).to_le_bytes());
        assert_eq!(parse_ai_line(&b), None);
    }

    #[test]
    fn lit_les_virages() {
        let s = parse_sections(
            "[SECTION_0]\r\nIN=0.912\r\nOUT=0.087\r\nTEXT=Rettilineo\r\n\r\n[SECTION_1]\nIN=0.107 ; a\nOUT=0.157\nTEXT=San Donato\n[SECTION_2]\nIN=x\nOUT=1\nTEXT=?",
        );
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].start, s[0].end), (0.912, 0.087));
        assert_eq!(s[1].name, "San Donato");
    }

    #[test]
    fn lit_un_nom_malgre_les_retours_a_la_ligne() {
        let json = "{\n\t\"name\": \"BMW M3 GT2\",\n\t\"description\": \"Une ligne\nune autre\"\n}";
        assert_eq!(parse_ui_name(json).as_deref(), Some("BMW M3 GT2"));
        assert_eq!(parse_ui_name("{\"name\": \" \"}"), None);
    }

    #[test]
    fn lit_les_bibliotheques_steam() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t\t\"label\"\t\t\"\"\n\t}\n}";
        assert_eq!(library_paths(vdf), [PathBuf::from("D:\\SteamLibrary")]);
    }

    #[test]
    fn compte_les_voitures_lisibles() {
        let dir = tempfile::tempdir().unwrap();
        let cars = dir.path().join("content/cars");
        for car in ["ouverte", "archive", "incomplete"] {
            fs::create_dir_all(cars.join(car)).unwrap();
        }
        for car in ["ouverte", "incomplete"] {
            fs::create_dir(cars.join(car).join("data")).unwrap();
        }
        let limits = "[FUEL]\nMIN=0\nMAX=90\n";
        fs::write(cars.join("ouverte/data/setup.ini"), limits).unwrap();
        let packed = pack("archive", &[("setup.ini", limits)]);
        fs::write(cars.join("archive/data.acd"), packed).unwrap();
        // Protégée par son auteur : la copie du dossier `data` ne compte pas.
        fs::create_dir_all(cars.join("protegee/data")).unwrap();
        fs::write(cars.join("protegee/data/setup.ini"), limits).unwrap();
        let packed = pack("autre", &[("setup.ini", limits)]);
        fs::write(cars.join("protegee/data.acd"), packed).unwrap();
        fs::write(cars.join("lisezmoi.txt"), "").unwrap();
        let install = Install {
            root: dir.path().into(),
        };
        assert_eq!(install.car_counts(), (4, 2));
    }

    #[test]
    fn ne_sort_pas_du_dossier_du_jeu() {
        let p = Path::new("cars");
        assert!(child(p, "bmw_m3_gt2").is_some());
        for bad in ["..", "../x", "a/b", "", "/etc"] {
            assert!(child(p, bad).is_none(), "{bad}");
        }
    }

    /// À lancer à la main sur un PC où le jeu est installé :
    /// `cargo test -p stintlab-connector-ac -- --ignored`
    /// (`STINTLAB_AC_DIR` remplace la recherche dans Steam).
    #[test]
    #[ignore = "demande Assetto Corsa"]
    fn lit_les_vrais_fichiers() {
        let install = match std::env::var_os("STINTLAB_AC_DIR") {
            Some(dir) => Install::at(dir),
            None => Install::find(),
        }
        .expect("Assetto Corsa introuvable");
        assert_eq!(
            install.car_name("bmw_m3_gt2").as_deref(),
            Some("BMW M3 GT2")
        );
        assert_eq!(
            install.track_name("mugello", "").as_deref(),
            Some("Mugello")
        );
        let map = install.track_map("mugello", "").unwrap();
        assert!(map.sections.iter().any(|s| s.name == "San Donato"));
        let length: f32 = map
            .outline
            .windows(2)
            .map(|p| (p[1].x - p[0].x).hypot(p[1].z - p[0].z))
            .sum();
        assert!((5_100.0..5_300.0).contains(&length), "{length} m");
    }
}

//! L'extension elle-même, contenue dans StintLab. C'est le logiciel d'Elgato
//! qui l'installe, après avoir demandé au pilote.

use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const FOLDER: &str = "fr.lucasdslvra.stintlab.sdPlugin";

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_bytes!(concat!("../fr.lucasdslvra.stintlab.sdPlugin/", $name)).as_slice())),*]
    };
}

const MANIFEST: &[u8] = include_bytes!("../fr.lucasdslvra.stintlab.sdPlugin/manifest.json");
const FILES: [(&str, &[u8]); 24] = files![
    "manifest.json",
    "plugin.mjs",
    "key.mjs",
    "stintlab.png",
    "stintlab@2x.png",
    "icons/stintlab.svg",
    "icons/summary.svg",
    "icons/last-lap.svg",
    "icons/best-lap.svg",
    "icons/losing.svg",
    "icons/tyres.svg",
    "icons/fuel.svg",
    "icons/finish.svg",
    "icons/left.svg",
    "icons/place.svg",
    "icons/gaps.svg",
    "icons/stop.svg",
    "icons/window.svg",
    "icons/brakes.svg",
    "icons/track.svg",
    "icons/trial.svg",
    "icons/repeat.svg",
    "icons/hush.svg",
    "icons/mark.svg",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginState {
    /// Le logiciel Stream Deck n'est pas sur ce PC.
    NoSoftware,
    Missing,
    /// Une autre version que celle de StintLab.
    Outdated,
    Installed,
}

#[derive(Deserialize)]
struct Manifest {
    #[serde(rename = "Version")]
    version: String,
}

fn version(manifest: &[u8]) -> Option<String> {
    let manifest: Manifest = serde_json::from_slice(manifest).ok()?;
    Some(manifest.version)
}

/// `roaming` : le dossier `AppData\Roaming` du pilote.
pub fn state(roaming: &Path) -> PluginState {
    let software = roaming.join("Elgato").join("StreamDeck");
    if !software.is_dir() {
        return PluginState::NoSoftware;
    }
    let manifest = software.join("Plugins").join(FOLDER).join("manifest.json");
    match fs::read(manifest) {
        Ok(found) if version(&found) == version(MANIFEST) => PluginState::Installed,
        Ok(_) => PluginState::Outdated,
        Err(_) => PluginState::Missing,
    }
}

/// Confie l'extension au logiciel Stream Deck, qui demande au pilote de
/// confirmer.
pub fn install() -> io::Result<()> {
    let file = pack(&env::temp_dir())?;
    // L'explorateur ouvre un fichier comme un double-clic.
    let open = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    Command::new(open).arg(file).spawn().map(drop)
}

/// Un fichier `.streamDeckPlugin` est un zip du dossier de l'extension.
fn pack(dir: &Path) -> io::Result<PathBuf> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, bytes) in FILES {
        zip.start_file(format!("{FOLDER}/{name}"), options)?;
        zip.write_all(bytes)?;
    }
    let file = dir.join("StintLab.streamDeckPlugin");
    fs::write(&file, zip.finish()?.into_inner())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use stintlab_coach::TOPICS;

    #[test]
    fn a_une_touche_par_question() {
        let manifest: Value = serde_json::from_slice(MANIFEST).unwrap();
        let id = manifest["UUID"].as_str().unwrap();
        assert_eq!(format!("{id}.sdPlugin"), FOLDER);
        let actions = manifest["Actions"].as_array().unwrap();
        let has = |name: &str| FILES.iter().any(|(n, _)| *n == name);
        let mut keys = Vec::new();
        for action in actions {
            let key = action["UUID"].as_str().unwrap().strip_prefix(id).unwrap();
            let icon = format!("icons/{}", &key[1..]);
            assert!(has(&format!("{icon}.svg")), "{icon}");
            assert_eq!(action["Icon"], icon);
            assert_eq!(action["States"][0]["Image"], icon);
            keys.push(key[1..].replace('-', "_"));
        }
        let topic = |t: &stintlab_coach::Topic| match serde_json::to_value(t.question) {
            Ok(Value::String(name)) => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(keys, TOPICS.each_ref().map(topic));
    }

    #[test]
    fn reconnait_la_version_installee() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(state(dir.path()), PluginState::NoSoftware);
        let plugins = dir.path().join("Elgato/StreamDeck/Plugins");
        fs::create_dir_all(&plugins).unwrap();
        assert_eq!(state(dir.path()), PluginState::Missing);

        let file = pack(dir.path()).unwrap();
        let mut zip = zip::ZipArchive::new(fs::File::open(file).unwrap()).unwrap();
        assert_eq!(zip.len(), FILES.len());
        zip.extract(&plugins).unwrap();
        assert_eq!(state(dir.path()), PluginState::Installed);

        let manifest = plugins.join(FOLDER).join("manifest.json");
        fs::write(manifest, r#"{"Version":"0.0.1.0"}"#).unwrap();
        assert_eq!(state(dir.path()), PluginState::Outdated);
    }
}

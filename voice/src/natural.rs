//! Voix naturelles : le modèle Supertonic 3, calculé sur le PC, sans connexion.

use crate::{Clip, VoiceInfo};
use sha2::{Digest, Sha256};
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig,
    OfflineTtsSupertonicModelConfig,
};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const NAME: &str = "sherpa-onnx-supertonic-3-tts-int8-2026-05-11";
pub const URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2";
const SHA256: &str = "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427";

/// Nom, et rang dans le modèle. La première est la voix par défaut.
const VOICES: [(&str, i32); 10] = [
    ("Homme 1", 5),
    ("Homme 2", 6),
    ("Homme 3", 7),
    ("Homme 4", 8),
    ("Homme 5", 9),
    ("Femme 1", 0),
    ("Femme 2", 1),
    ("Femme 3", 2),
    ("Femme 4", 3),
    ("Femme 5", 4),
];
/// Finesse du calcul : moins d'étapes va plus vite, mais s'entend.
const STEPS: i32 = 8;
/// Le modèle parle lentement pour un ingénieur de course.
const SPEED: f32 = 1.1;
/// Laisse le reste du processeur au jeu.
const THREADS: i32 = 2;

fn id(rank: i32) -> String {
    format!("supertonic-{rank}")
}

fn folder(dir: &Path) -> PathBuf {
    dir.join(NAME)
}

pub fn installed(dir: &Path) -> bool {
    folder(dir).is_dir()
}

pub fn voices(dir: &Path) -> Vec<VoiceInfo> {
    if !installed(dir) {
        return Vec::new();
    }
    VOICES
        .iter()
        .map(|(name, rank)| VoiceInfo {
            id: id(*rank),
            name: (*name).into(),
            natural: true,
        })
        .collect()
}

/// Installe l'archive téléchargée, si c'est bien celle attendue.
pub fn install(archive: &Path, dir: &Path) -> io::Result<()> {
    let mut hash = Sha256::new();
    let mut file = File::open(archive)?;
    let mut buffer = vec![0; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if found != SHA256 {
        return Err(io::Error::other("le fichier reçu n'est pas celui attendu"));
    }
    unpack(archive, dir)
}

/// Passe par un dossier provisoire : une installation coupée en route ne doit
/// pas ressembler à une installation finie.
fn unpack(archive: &Path, dir: &Path) -> io::Result<()> {
    let partial = dir.join("en-cours");
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    let files = bzip2::read::BzDecoder::new(File::open(archive)?);
    tar::Archive::new(files).unpack(&partial)?;
    if installed(dir) {
        fs::remove_dir_all(folder(dir))?;
    }
    fs::rename(folder(&partial), folder(dir))?;
    fs::remove_dir_all(partial)
}

pub struct Natural {
    tts: OfflineTts,
    rank: i32,
}

impl Natural {
    /// `None` si cette voix n'est pas une voix naturelle installée.
    pub fn load(dir: &Path, voice: &str) -> Option<Self> {
        let rank = VOICES.iter().find(|(_, r)| id(*r) == voice)?.1;
        let dir = folder(dir);
        let file = |name: &str| Some(dir.join(name).to_str()?.to_string());
        let model = OfflineTtsSupertonicModelConfig {
            duration_predictor: Some(file("duration_predictor.int8.onnx")?),
            text_encoder: Some(file("text_encoder.int8.onnx")?),
            vector_estimator: Some(file("vector_estimator.int8.onnx")?),
            vocoder: Some(file("vocoder.int8.onnx")?),
            tts_json: Some(file("tts.json")?),
            unicode_indexer: Some(file("unicode_indexer.bin")?),
            voice_style: Some(file("voice.bin")?),
        };
        let tts = OfflineTts::create(&OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                supertonic: model,
                num_threads: THREADS,
                ..Default::default()
            },
            ..Default::default()
        })?;
        Some(Natural { tts, rank })
    }

    pub fn set_voice(&mut self, voice: &str) -> bool {
        match VOICES.iter().find(|(_, r)| id(*r) == voice) {
            Some((_, rank)) => {
                self.rank = *rank;
                true
            }
            None => false,
        }
    }

    pub fn render(&self, text: &str, rate: f32) -> Option<Clip> {
        let config = GenerationConfig {
            sid: self.rank,
            speed: SPEED * rate,
            num_steps: STEPS,
            extra: Some([("lang".to_string(), "fr".into())].into()),
            ..Default::default()
        };
        let audio = self.tts.generate_with_config(
            &readable(text),
            &config,
            None::<fn(&[f32], f32) -> bool>,
        )?;
        Some(Clip {
            rate: audio.sample_rate() as u32,
            samples: audio.samples().to_vec(),
        })
    }
}

/// Le modèle bute sur « 2,9 » et marque une pause dans « 47, 6 ».
fn readable(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let mut out = String::with_capacity(text.len());
    for (i, c) in chars.iter().enumerate() {
        let after_two = i >= 2 && digit(i - 1) && digit(i - 2);
        // « secteur 2, 3 dixièmes » garde sa virgule : un seul chiffre avant.
        let tenth = after_two
            && chars.get(i + 1) == Some(&' ')
            && digit(i + 2)
            && chars.get(i + 3).is_none_or(|c| ",.!?".contains(*c));
        match c {
            ',' if i > 0 && digit(i - 1) && digit(i + 1) => out.push_str(" virgule "),
            ',' if tenth => {}
            c => out.push(*c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecrit_les_nombres_comme_ils_se_disent() {
        let cases = [
            ("Une 47, 6, meilleur tour.", "Une 47 6, meilleur tour."),
            ("58, 4.", "58 4."),
            (
                "Secteur 2, 3 dixièmes de retard.",
                "Secteur 2, 3 dixièmes de retard.",
            ),
            (
                "Tu consommes 2,9 litres au tour.",
                "Tu consommes 2 virgule 9 litres au tour.",
            ),
            ("BMW, Mugello.", "BMW, Mugello."),
        ];
        for (text, expected) in cases {
            assert_eq!(readable(text), expected);
        }
    }

    #[test]
    fn refuse_un_fichier_inattendu() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("archive");
        fs::write(&archive, "autre chose").unwrap();
        assert!(install(&archive, dir.path()).is_err());
        assert!(!installed(dir.path()));
        assert!(voices(dir.path()).is_empty());
    }

    /// Avec le vrai modèle : STINTLAB_VOIX donne l'archive téléchargée, et
    /// STINTLAB_EXTRAITS un dossier où écouter le résultat.
    #[test]
    #[ignore = "demande le modèle, 129 Mo"]
    fn parle_avec_le_vrai_modele() {
        let dir = tempfile::tempdir().unwrap();
        install(
            Path::new(&std::env::var("STINTLAB_VOIX").unwrap()),
            dir.path(),
        )
        .unwrap();
        let voices = voices(dir.path());
        assert_eq!(voices[0].name, "Homme 1");
        let voice = Natural::load(dir.path(), &voices[0].id).unwrap();
        for (i, text) in [
            "Une 47, 6, meilleur tour.",
            "Secteur 2, 3 dixièmes de retard.",
            "Tu consommes 2,9 litres au tour.",
            "Trop de roues dehors, je ne compte pas ce tour.",
        ]
        .iter()
        .enumerate()
        {
            let clip = crate::radio::radio(voice.render(text, 1.0).unwrap().trim());
            println!("{} ms : {text}", clip.duration_ms());
            assert!((1_000..4_500).contains(&clip.duration_ms()));
            if let Ok(out) = std::env::var("STINTLAB_EXTRAITS") {
                fs::write(Path::new(&out).join(format!("{i}.wav")), clip.to_wav()).unwrap();
            }
        }
    }
}

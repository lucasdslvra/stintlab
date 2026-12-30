//! Téléchargement des voix naturelles, seulement quand le pilote le demande.

use crate::engine::text;
use crate::{lock, Answer, Shared};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use stintlab_voice::{natural, VoiceInfo};
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct PackView {
    installed: bool,
    /// Téléchargement en cours, de 0 à 100.
    percent: Option<u8>,
}

pub struct VoicePack {
    pub dir: PathBuf,
    percent: Mutex<Option<u8>>,
}

impl VoicePack {
    pub fn new(dir: PathBuf) -> Self {
        VoicePack {
            dir,
            percent: Mutex::new(None),
        }
    }

    fn view(&self) -> PackView {
        PackView {
            installed: natural::installed(&self.dir),
            percent: *self.percent.lock().unwrap_or_else(PoisonError::into_inner),
        }
    }

    /// Rend l'ancienne valeur, et prévient l'écran si elle change.
    fn set(&self, app: &AppHandle, percent: Option<u8>) -> Option<u8> {
        let old = std::mem::replace(
            &mut *self.percent.lock().unwrap_or_else(PoisonError::into_inner),
            percent,
        );
        if old != percent {
            let _ = app.emit("voice-pack", self.view());
        }
        old
    }

    async fn download(&self, app: &AppHandle) -> Answer<()> {
        fs::create_dir_all(&self.dir).map_err(text)?;
        let answer = reqwest::get(natural::URL).await.map_err(text)?;
        let mut answer = answer.error_for_status().map_err(text)?;
        let total = answer.content_length().unwrap_or(u64::MAX).max(1);
        // Effacé tout seul à la fin, réussie ou non.
        let mut archive = tempfile::NamedTempFile::new_in(&self.dir).map_err(text)?;
        let mut done = 0;
        while let Some(chunk) = answer.chunk().await.map_err(text)? {
            archive.write_all(&chunk).map_err(text)?;
            done += chunk.len() as u64;
            self.set(app, Some((done * 100 / total).min(100) as u8));
        }
        let dir = self.dir.clone();
        tauri::async_runtime::spawn_blocking(move || natural::install(archive.path(), &dir))
            .await
            .map_err(text)?
            .map_err(text)
    }
}

/// Voix françaises utilisables, la meilleure d'abord.
#[tauri::command(async)]
pub fn voices(pack: State<VoicePack>) -> Vec<VoiceInfo> {
    stintlab_voice::voices(&pack.dir)
}

#[tauri::command]
pub fn voice_pack(pack: State<VoicePack>) -> PackView {
    pack.view()
}

#[tauri::command]
pub async fn download_voices(
    app: AppHandle,
    pack: State<'_, VoicePack>,
    engine: State<'_, Shared>,
) -> Answer<PackView> {
    if pack.set(&app, Some(0)).is_some() {
        return Err("Les voix sont déjà en cours de téléchargement.".into());
    }
    let result = pack.download(&app).await;
    pack.set(&app, None);
    result?;
    lock(&engine).refresh_voices();
    Ok(pack.view())
}

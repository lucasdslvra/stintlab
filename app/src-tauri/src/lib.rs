mod demo;
mod engine;

use engine::{Engine, Snapshot, StintAction, StintAnalysis};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use stintlab_core::TrackMap;
use stintlab_storage::{Feeling, LapRow, SessionRow, Storage};
use tauri::{AppHandle, Emitter, Manager, State};

/// Rythme de lecture du jeu.
const TICK: Duration = Duration::from_millis(10);
/// L'écran est rafraîchi une fois toutes les `SCREEN_EVERY` lectures.
const SCREEN_EVERY: u32 = 5;

type Shared = Arc<Mutex<Engine>>;
type Answer<T> = Result<T, String>;

/// Un thread qui a paniqué ne doit pas bloquer toute l'app.
fn lock(engine: &Shared) -> MutexGuard<'_, Engine> {
    engine.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
fn snapshot(engine: State<Shared>) -> Snapshot {
    lock(&engine).snapshot()
}

#[tauri::command]
fn track_map(engine: State<Shared>) -> TrackMap {
    lock(&engine).track_map().clone()
}

#[tauri::command]
fn stint(engine: State<Shared>, action: StintAction) -> Snapshot {
    let mut engine = lock(&engine);
    engine.stint(action);
    engine.snapshot()
}

#[tauri::command]
fn set_demo(engine: State<Shared>, on: bool) -> Snapshot {
    let mut engine = lock(&engine);
    engine.set_demo(on);
    engine.snapshot()
}

#[tauri::command]
fn set_game_dir(engine: State<Shared>, path: String) -> Answer<Snapshot> {
    let mut engine = lock(&engine);
    engine.set_game_dir(&path)?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn sessions(engine: State<Shared>) -> Answer<Vec<SessionRow>> {
    lock(&engine)
        .storage()
        .sessions()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn laps(engine: State<Shared>, session: i64) -> Answer<Vec<LapRow>> {
    lock(&engine)
        .storage()
        .laps(session)
        .map_err(|e| e.to_string())
}

/// Le calcul se fait hors du verrou, pour ne pas manquer de télémétrie.
#[tauri::command(async)]
fn analyse(engine: State<Shared>, stint: Option<i64>) -> Answer<Option<StintAnalysis>> {
    let job = lock(&engine).analysis_job(stint)?;
    job.map(|job| job.run()).transpose()
}

#[tauri::command]
fn set_feeling(
    engine: State<Shared>,
    stint: Option<i64>,
    corner: u32,
    value: Option<Feeling>,
) -> Answer<()> {
    lock(&engine).set_feeling(stint, corner, value)
}

fn read_game(app: AppHandle, engine: Shared) {
    let mut count = 0;
    loop {
        let snapshot = {
            let mut engine = lock(&engine);
            engine.tick();
            count = (count + 1) % SCREEN_EVERY;
            (count == 0).then(|| engine.snapshot())
        };
        if let Some(snapshot) = snapshot {
            // Échoue seulement pendant la fermeture de la fenêtre.
            let _ = app.emit("snapshot", snapshot);
        }
        thread::sleep(TICK);
    }
}

pub fn run() {
    tauri::Builder::default()
        // Deux StintLab ouverts enregistreraient chaque tour en double.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let storage = Storage::open(&app.path().app_local_data_dir()?)?;
            let engine: Shared = Arc::new(Mutex::new(Engine::new(storage)));
            app.manage(engine.clone());
            let handle = app.handle().clone();
            thread::Builder::new()
                .name("telemetrie".into())
                .spawn(move || read_game(handle, engine))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            track_map,
            stint,
            set_demo,
            set_game_dir,
            sessions,
            laps,
            analyse,
            set_feeling
        ])
        .run(tauri::generate_context!())
        .expect("StintLab n'a pas pu démarrer");
}

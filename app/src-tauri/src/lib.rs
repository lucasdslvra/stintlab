mod demo;
mod engine;
mod setups;

use engine::{text, Engine, Settings, Snapshot, SpotterView, StintAction, StintAnalysis};
use setups::{Garage, SetupRef, StintComparison, Trial};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use stintlab_connector_ac::CarFile;
use stintlab_core::{Feeling, Setup, TrackMap};
use stintlab_engine::Move;
use stintlab_storage::{LapRow, SessionRow, StintRow, Storage};
use tauri::ipc::Response;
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
fn set_demo(engine: State<Shared>, on: bool) -> Answer<Snapshot> {
    let mut engine = lock(&engine);
    engine.set_demo(on)?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn set_game_dir(engine: State<Shared>, path: String) -> Answer<Snapshot> {
    let mut engine = lock(&engine);
    engine.set_game_dir(&path)?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn sessions(engine: State<Shared>) -> Answer<Vec<SessionRow>> {
    lock(&engine).storage().sessions().map_err(text)
}

#[tauri::command]
fn set_note(engine: State<Shared>, session: i64, note: String) -> Answer<()> {
    lock(&engine)
        .storage()
        .set_note(session, &note)
        .map_err(text)
}

#[tauri::command]
fn delete_session(engine: State<Shared>, session: i64) -> Answer<()> {
    lock(&engine).delete_session(session)
}

#[tauri::command]
fn laps(engine: State<Shared>, session: i64) -> Answer<Vec<LapRow>> {
    lock(&engine).storage().laps(session).map_err(text)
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

#[tauri::command]
fn garage(engine: State<Shared>) -> Answer<Garage> {
    lock(&engine).garage()
}

#[tauri::command]
fn setup(engine: State<Shared>, setup: SetupRef) -> Answer<Setup> {
    lock(&engine).setup(&setup)
}

#[tauri::command]
fn use_setup(engine: State<Shared>, setup: SetupRef) -> Answer<()> {
    lock(&engine).use_setup(setup)
}

#[tauri::command]
fn create_setup(
    engine: State<Shared>,
    base: SetupRef,
    name: String,
    changes: Vec<(String, i32)>,
) -> Answer<SetupRef> {
    lock(&engine).create_setup(&base, &name, &changes)
}

#[tauri::command]
fn import_setup(engine: State<Shared>, path: PathBuf) -> Answer<SetupRef> {
    lock(&engine).import_setup(&path)
}

#[tauri::command]
fn export_setup(engine: State<Shared>, setup: SetupRef, path: PathBuf) -> Answer<()> {
    lock(&engine).export_setup(&setup, &path)
}

#[tauri::command]
fn delete_setup(engine: State<Shared>, setup: SetupRef) -> Answer<()> {
    lock(&engine).delete_setup(&setup)
}

#[tauri::command]
fn stints(engine: State<Shared>) -> Answer<Vec<StintRow>> {
    lock(&engine).stints()
}

#[tauri::command]
fn trials(engine: State<Shared>) -> Answer<Vec<Trial>> {
    lock(&engine).trials()
}

#[tauri::command(async)]
fn compare(engine: State<Shared>, before: i64, after: i64) -> Answer<StintComparison> {
    let job = lock(&engine).compare_job(before, after)?;
    job.run()
}

#[tauri::command]
fn set_tried(engine: State<Shared>, moves: Vec<Move>, on: bool) -> Answer<()> {
    lock(&engine).set_tried(&moves, on)
}

#[tauri::command]
fn settings(engine: State<Shared>) -> Settings {
    lock(&engine).settings()
}

/// Voitures installées, et celles dont les limites de réglage sont lisibles.
#[tauri::command(async)]
fn cars(engine: State<Shared>) -> Option<(u32, u32)> {
    // Des centaines de dossiers à parcourir : hors du verrou.
    let install = lock(&engine).install.clone();
    install.map(|i| i.car_counts())
}

/// Le modèle 3D de la voiture et sa livrée, lus dans le jeu sans rien écrire.
/// Pour chaque fichier : longueur du nom, nom, longueur du contenu, contenu.
/// Vide si le modèle est introuvable.
#[tauri::command(async)]
fn car_model(engine: State<Shared>) -> Response {
    // Des dizaines de mégaoctets à lire : hors du verrou.
    let shown = lock(&engine).shown_car();
    let files = shown.map(|(install, car, skin)| install.car_model(&car, &skin));
    Response::new(pack(&files.unwrap_or_default()))
}

fn pack(files: &[CarFile]) -> Vec<u8> {
    let size = files.iter().map(|f| 8 + f.name.len() + f.data.len()).sum();
    let mut out = Vec::with_capacity(size);
    for file in files {
        for part in [file.name.as_bytes(), &file.data] {
            // Bien moins de 4 Go : `Install::car_model` limite les tailles.
            out.extend((part.len() as u32).to_le_bytes());
            out.extend(part);
        }
    }
    out
}

#[tauri::command]
fn set_setups_dir(engine: State<Shared>, path: String) -> Answer<Settings> {
    let mut engine = lock(&engine);
    engine.set_setups_dir(&path)?;
    Ok(engine.settings())
}

#[tauri::command]
fn set_target(engine: State<Shared>, laps: u32) -> Answer<Settings> {
    let mut engine = lock(&engine);
    engine.set_target(laps)?;
    Ok(engine.settings())
}

#[tauri::command]
fn set_warm_up(engine: State<Shared>, laps: u32) -> Answer<Settings> {
    let mut engine = lock(&engine);
    engine.set_warm_up(laps)?;
    Ok(engine.settings())
}

#[tauri::command]
fn set_sound(engine: State<Shared>, on: bool) -> Answer<Settings> {
    lock(&engine).set_sound(on)
}

#[tauri::command(async)]
fn backup(engine: State<Shared>, path: PathBuf) -> Answer<()> {
    lock(&engine).backup(&path)
}

#[tauri::command(async)]
fn restore(engine: State<Shared>, path: PathBuf) -> Answer<u32> {
    lock(&engine).restore(&path)
}

#[tauri::command(async)]
fn clean(engine: State<Shared>, days: u32) -> Answer<Settings> {
    lock(&engine).clean(days)
}

#[tauri::command]
fn spotter(engine: State<Shared>) -> SpotterView {
    lock(&engine).spotter()
}

#[tauri::command]
fn set_spotter(engine: State<Shared>, on: bool) -> Answer<SpotterView> {
    lock(&engine).set_spotter(on)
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let storage = Storage::open(&app.path().app_local_data_dir()?)?;
            let setups = app
                .path()
                .document_dir()
                .unwrap_or_default()
                .join("Assetto Corsa")
                .join("setups");
            let engine: Shared = Arc::new(Mutex::new(Engine::new(storage, setups)));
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
            set_note,
            delete_session,
            analyse,
            set_feeling,
            garage,
            setup,
            use_setup,
            create_setup,
            import_setup,
            export_setup,
            delete_setup,
            stints,
            trials,
            compare,
            set_tried,
            settings,
            cars,
            car_model,
            set_setups_dir,
            set_target,
            set_warm_up,
            set_sound,
            backup,
            restore,
            clean,
            spotter,
            set_spotter
        ])
        .run(tauri::generate_context!())
        .expect("StintLab n'a pas pu démarrer");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn met_les_fichiers_bout_a_bout() {
        let file = |name: &str, data: &[u8]| CarFile {
            name: name.into(),
            data: data.into(),
        };
        let out = pack(&[file("ab", &[7, 8, 9]), file("c", &[])]);
        // Le même exemple que dans `look.test.ts`.
        let expected = [
            2, 0, 0, 0, 97, 98, 3, 0, 0, 0, 7, 8, 9, 1, 0, 0, 0, 99, 0, 0, 0, 0,
        ];
        assert_eq!(out, expected);
        assert!(pack(&[]).is_empty());
    }
}

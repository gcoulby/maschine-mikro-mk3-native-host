//! Tauri shell: runs the mikro-core runtime and bridges it to the UI.
//! UI events go out on the "mikro" channel; config edits come in via commands.

use std::sync::Arc;

use mikro_core::config::{bindable_names, Config, MASCHINE_FUNCTIONS};
use mikro_core::perform::PerformCmd;
use mikro_core::session::Session;
use mikro_core::protocol::BUTTON_NAMES;
use mikro_core::{midi, Runtime, StatusInfo, UiEvent};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{Emitter, Manager, RunEvent, State};

struct AppState {
    rt: Mutex<Runtime>,
}

#[derive(Serialize)]
struct Controls {
    /// Button name by input bit index (protocol.md 3.1a).
    buttons: Vec<&'static str>,
    /// Names valid as binding keys.
    bindable: Vec<&'static str>,
    /// Controls with a Maschine function: name -> description.
    maschine: Vec<(&'static str, &'static str)>,
}

#[derive(Serialize)]
struct Saved {
    config: Config,
    warnings: Vec<String>,
}

#[tauri::command]
fn get_status(s: State<AppState>) -> StatusInfo {
    s.rt.lock().status()
}

#[tauri::command]
fn get_config(s: State<AppState>) -> Config {
    s.rt.lock().config()
}

#[tauri::command]
fn default_config() -> Config {
    Config::default()
}

#[tauri::command]
fn save_config(s: State<AppState>, config: Config) -> Result<Saved, String> {
    let (config, warnings) = s.rt.lock().save_config(config).map_err(|e| e.to_string())?;
    Ok(Saved { config, warnings })
}

#[tauri::command]
fn list_midi_ports() -> Vec<String> {
    midi::list_ports()
}

/// Validate a key combo ("Ctrl+Shift+S"). Ok(()) or the reason it's invalid.
#[tauri::command]
fn check_keys(combo: String) -> Result<(), String> {
    mikro_core::keys::parse(&combo).map(|_| ())
}

#[derive(Serialize)]
struct About {
    version: &'static str,
    tauri: &'static str,
    config_path: String,
}

#[tauri::command]
fn about() -> About {
    About { version: env!("CARGO_PKG_VERSION"), tauri: tauri::VERSION, config_path: Config::path().display().to_string() }
}

/// Show the config file in Explorer (Finder on macOS).
#[tauri::command]
fn reveal_config() -> Result<(), String> {
    let path = Config::path();
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(&path);
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer.exe");
        c.arg(format!("/select,{}", path.display()));
        c
    };
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct MusicTables {
    scales: Vec<&'static str>,
    chords_chromatic: Vec<&'static str>,
    chords_scale: Vec<&'static str>,
    chord_sets: Vec<&'static str>,
    rates: Vec<&'static str>,
    grids: Vec<&'static str>,
}

#[tauri::command]
fn music_tables() -> MusicTables {
    use mikro_core::music::*;
    MusicTables {
        scales: SCALES.iter().map(|s| s.name).collect(),
        chords_chromatic: CHORDS_CHROMATIC.iter().map(|c| c.name).collect(),
        chords_scale: CHORDS_SCALE.iter().map(|c| c.name).collect(),
        chord_sets: CHORD_SETS.iter().map(|c| c.name).collect(),
        rates: RATES.iter().map(|r| r.name).collect(),
        grids: GRIDS.iter().map(|r| r.name).collect(),
    }
}

#[tauri::command]
fn led_test(s: State<AppState>, base: Option<u8>, bright: Option<u8>) {
    s.rt.lock().led_test(base.map(|b| (b.min(64), bright.unwrap_or(3).min(3))));
}

#[tauri::command]
fn get_session(s: State<AppState>) -> Session {
    s.rt.lock().session()
}

#[tauri::command]
fn perform(s: State<AppState>, cmd: PerformCmd) {
    s.rt.lock().perform(cmd);
}

#[tauri::command]
fn test_midi(s: State<AppState>) {
    s.rt.lock().test_note();
}

#[tauri::command]
fn controls() -> Controls {
    Controls { buttons: BUTTON_NAMES.to_vec(), bindable: bindable_names(), maschine: MASCHINE_FUNCTIONS.to_vec() }
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let (cfg, warnings) = match Config::load_or_create() {
                Ok(x) => x,
                Err(e) => (Config::default(), vec![format!("config could not be loaded, using defaults: {e}")]),
            };
            let handle = app.handle().clone();
            let emit: mikro_core::Emit = Arc::new(move |ev: UiEvent| {
                let _ = handle.emit("mikro", ev);
            });
            app.manage(AppState { rt: Mutex::new(Runtime::start(cfg, warnings, emit)) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            get_config,
            default_config,
            save_config,
            list_midi_ports,
            check_keys,
            controls,
            about,
            reveal_config,
            test_midi,
            get_session,
            perform,
            music_tables,
            led_test
        ])
        .on_window_event(|window, event| {
            // While the app is in front, don't type key bindings into it.
            // MIDI keeps flowing. Pressing a control selects it in the UI instead.
            if let tauri::WindowEvent::Focused(focused) = event {
                window.state::<AppState>().rt.lock().pause_keys(*focused);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building the app");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            // Release held notes/keys and blank the device before exiting.
            handle.state::<AppState>().rt.lock().shutdown();
        }
    });
}

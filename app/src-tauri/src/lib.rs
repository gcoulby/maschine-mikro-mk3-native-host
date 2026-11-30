//! Tauri shell: runs the mikro-core runtime and bridges it to the UI.
//! UI events go out on the "mikro" channel; config edits come in via commands.

use std::sync::Arc;

use mikro_core::config::{bindable_names, Config};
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

/// Show the config file in Explorer.
#[tauri::command]
fn reveal_config() -> Result<(), String> {
    let path = Config::path();
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn test_midi(s: State<AppState>) {
    s.rt.lock().test_note();
}

#[tauri::command]
fn controls() -> Controls {
    Controls { buttons: BUTTON_NAMES.to_vec(), bindable: bindable_names() }
}

pub fn run() {
    let app = tauri::Builder::default()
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
            test_midi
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

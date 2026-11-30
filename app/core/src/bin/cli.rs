//! Headless runner: same runtime as the app, prints events to stdout.
//!   mikro-cli            run until Ctrl+C (or --seconds N)
//!   mikro-cli --ports    list MIDI output ports
//!   mikro-cli --config   print the config path and current file

use std::sync::Arc;
use std::time::Duration;

use mikro_core::{midi, Config, Runtime, UiEvent};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--ports") {
        for p in midi::list_ports() {
            println!("{p}");
        }
        return Ok(());
    }
    let (cfg, warnings) = Config::load_or_create()?;
    if args.iter().any(|a| a == "--config") {
        println!("{}", Config::path().display());
        println!("{}", toml::to_string_pretty(&cfg)?);
        return Ok(());
    }
    for w in &warnings {
        eprintln!("config: {w}");
    }
    let seconds: Option<u64> = args.iter().position(|a| a == "--seconds").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());

    let emit: mikro_core::Emit = Arc::new(|ev: UiEvent| match ev {
        UiEvent::Snapshot(_) | UiEvent::Session(_) => {}
        UiEvent::Status(s) => println!("[status] {}", serde_json_like(&s)),
        UiEvent::Log { text } => println!("[action] {text}"),
        UiEvent::ConfigChanged => println!("[config] reloaded"),
    });
    let mut rt = Runtime::start(cfg, warnings, emit);
    println!("running; config at {}", Config::path().display());
    match seconds {
        Some(s) => std::thread::sleep(Duration::from_secs(s)),
        None => loop {
            std::thread::sleep(Duration::from_secs(3600));
        },
    }
    rt.shutdown();
    Ok(())
}

fn serde_json_like(s: &mikro_core::StatusInfo) -> String {
    format!(
        "device={:?} midi={:?} midi_error={:?} ni_apps={:?}",
        s.device, s.midi_port, s.midi_error, s.ni_apps
    )
}

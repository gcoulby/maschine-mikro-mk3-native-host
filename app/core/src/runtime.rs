//! Runtime: owns the device, the engine thread, MIDI and key output.
//!
//! Threads: device supervisor/reader -> channel -> engine thread (MIDI and keys
//! sent here immediately) -> desired LED/display state -> device writer thread.
//! Nothing on the input path ever waits on device output.

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{select, unbounded, Sender};
use parking_lot::Mutex;
use serde::Serialize;

use crate::config::Config;
use crate::device::{Device, DeviceMsg, DeviceStatus};
use crate::engine::{Effect, Engine, LastHit};
use crate::perform::{PerformCmd, PerformView};
use crate::session::Session;
use crate::midi::{self, MidiOut};
use crate::{keys, procs};

#[derive(Debug, Clone, Serialize)]
pub struct StatusInfo {
    pub device: DeviceStatus,
    pub midi_port: Option<String>,
    pub midi_error: Option<String>,
    pub ni_apps: Vec<String>,
    pub config_path: String,
    pub config_warnings: Vec<String>,
    /// Key output is paused (the app window has focus).
    pub keys_paused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    /// 48-bit button mask (bit index = protocol.md 3.1a); fits a JS number.
    pub buttons: u64,
    pub pads: [u16; 16],
    pub pads_on: [bool; 16],
    pub strip: u16,
    pub encoder: i32,
    pub shift: bool,
    pub last_hit: Option<LastHit>,
    pub transport: PerformView,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UiEvent {
    Status(StatusInfo),
    Snapshot(Snapshot),
    Log { text: String },
    /// The config file changed on disk; the UI should re-fetch it.
    ConfigChanged,
    /// Performance session (mode, scale, tempo, patterns) changed.
    Session(Session),
}

pub type Emit = Arc<dyn Fn(UiEvent) + Send + Sync>;

enum Cmd {
    SetConfig(Config, Vec<String>),
    PauseKeys(bool),
    TestNote,
    Perform(PerformCmd),
    LedTest(Option<(u8, u8)>),
    Shutdown,
}

pub struct Runtime {
    tx: Sender<Cmd>,
    status: Arc<Mutex<StatusInfo>>,
    current: Arc<Mutex<Config>>,
    session: Arc<Mutex<Session>>,
    thread: Option<JoinHandle<()>>,
}

impl Runtime {
    pub fn start(cfg: Config, warnings: Vec<String>, emit: Emit) -> Runtime {
        let status = Arc::new(Mutex::new(StatusInfo {
            device: DeviceStatus::Searching,
            midi_port: None,
            midi_error: None,
            ni_apps: vec![],
            config_path: Config::path().display().to_string(),
            config_warnings: warnings,
            keys_paused: false,
        }));
        let current = Arc::new(Mutex::new(cfg.clone()));
        let sess = Session::load();
        let session = Arc::new(Mutex::new(sess.clone()));
        let (tx, rx) = unbounded();
        let st = status.clone();
        let cur = current.clone();
        let se = session.clone();
        let thread = std::thread::Builder::new()
            .name("mikro-engine".into())
            .spawn(move || engine_thread(cfg, sess, rx, st, cur, se, emit))
            .expect("spawn engine thread");
        Runtime { tx, status, current, session, thread: Some(thread) }
    }

    pub fn set_config(&self, cfg: Config, warnings: Vec<String>) {
        let _ = self.tx.send(Cmd::SetConfig(cfg, warnings));
    }

    /// Pause key output (MIDI keeps flowing). Held keys are released first.
    /// Used while the app window has focus, so pressing a bound button to
    /// select it in the UI doesn't type into the UI.
    pub fn pause_keys(&self, paused: bool) {
        let _ = self.tx.send(Cmd::PauseKeys(paused));
    }

    /// A command from the UI for the performance layer.
    pub fn perform(&self, c: PerformCmd) {
        let _ = self.tx.send(Cmd::Perform(c));
    }

    /// LED colour test on the pads (None = off).
    pub fn led_test(&self, t: Option<(u8, u8)>) {
        let _ = self.tx.send(Cmd::LedTest(t));
    }

    /// The current performance session.
    pub fn session(&self) -> Session {
        self.session.lock().clone()
    }

    /// Send a short middle-C note on the configured channel.
    pub fn test_note(&self) {
        let _ = self.tx.send(Cmd::TestNote);
    }

    /// Sanitize, write to disk, and apply. Returns the config actually applied
    /// plus any warnings from sanitizing.
    pub fn save_config(&self, mut cfg: Config) -> anyhow::Result<(Config, Vec<String>)> {
        let warnings = cfg.sanitize();
        cfg.save()?;
        self.set_config(cfg.clone(), warnings.clone());
        Ok((cfg, warnings))
    }

    /// The config the engine is currently running.
    pub fn config(&self) -> Config {
        self.current.lock().clone()
    }

    pub fn status(&self) -> StatusInfo {
        self.status.lock().clone()
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(Cmd::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct Ctx {
    midi: Option<Box<dyn MidiOut>>,
    midi_retry_at: Instant,
    status: Arc<Mutex<StatusInfo>>,
    emit: Emit,
    status_dirty: bool,
    current: Arc<Mutex<Config>>,
    keys_paused: bool,
    /// Combos currently held down by us, so pausing can release them.
    keys_down: Vec<String>,
    /// Note-off for the test note, and when to send it.
    pending_off: Option<(Instant, Vec<u8>)>,
    midi_warning: Option<String>,
    ni_warning: Option<String>,
}

impl Ctx {
    fn apply(&mut self, fx: Vec<Effect>) {
        for e in fx {
            match e {
                Effect::Midi(m) => {
                    if let Some(out) = self.midi.as_mut() {
                        if let Err(err) = out.send(&m) {
                            let mut s = self.status.lock();
                            s.midi_error = Some(err.to_string());
                            s.midi_port = None;
                            drop(s);
                            self.midi = None;
                            self.midi_retry_at = Instant::now() + Duration::from_secs(2);
                            self.status_dirty = true;
                        }
                    }
                }
                Effect::KeyDown(k) | Effect::KeyUp(k) if k.is_empty() => {}
                Effect::KeyDown(k) => self.key(&k, true),
                Effect::KeyUp(k) => self.key(&k, false),
                Effect::Log(text) => (self.emit)(UiEvent::Log { text }),
            }
        }
    }

    fn key(&mut self, combo: &str, down: bool) {
        if down {
            if self.keys_paused {
                return;
            }
            self.keys_down.push(combo.to_string());
        } else {
            match self.keys_down.iter().position(|k| k == combo) {
                Some(i) => {
                    self.keys_down.remove(i);
                }
                None => return, // pressed while paused, never sent
            }
        }
        if let Err(e) = keys::send(combo, down) {
            (self.emit)(UiEvent::Log { text: format!("key \"{combo}\": {e}") });
        }
    }

    fn set_keys_paused(&mut self, paused: bool) {
        if paused == self.keys_paused {
            return;
        }
        if paused {
            for k in std::mem::take(&mut self.keys_down) {
                let _ = keys::send(&k, false);
            }
        }
        self.keys_paused = paused;
        self.status.lock().keys_paused = paused;
        self.status_dirty = true;
    }

    fn try_midi(&mut self, port: &str, _engine: &mut Engine) {
        if self.midi.is_some() || Instant::now() < self.midi_retry_at {
            return;
        }
        self.midi_retry_at = Instant::now() + Duration::from_secs(2);
        let (name, err) = match midi::open(port) {
            Ok(out) => {
                let name = out.name();
                self.midi = Some(Box::new(out));
                (Some(name), None)
            }
            Err(e) => (None, Some(e.to_string())),
        };
        let mut s = self.status.lock();
        if s.midi_port != name || s.midi_error != err {
            s.midi_port = name.clone();
            s.midi_error = err;
            self.status_dirty = true;
        }
        drop(s);
        self.midi_warning = if name.is_some() { None } else { Some("NO MIDI PORT".into()) };
    }
}

fn file_mtime() -> Option<std::time::SystemTime> {
    std::fs::metadata(Config::path()).and_then(|m| m.modified()).ok()
}

fn apply_config(engine: &mut Engine, ctx: &mut Ctx, c: Config, w: Vec<String>, now: Instant) -> Vec<Effect> {
    ctx.status.lock().config_warnings = w;
    ctx.status_dirty = true;
    if c == *engine.config() {
        return vec![];
    }
    if c.midi.port != engine.config().midi.port {
        ctx.midi = None;
        ctx.midi_retry_at = now;
    }
    *ctx.current.lock() = c.clone();
    engine.set_config(c)
}

fn engine_thread(
    cfg: Config,
    sess: Session,
    rx: crossbeam_channel::Receiver<Cmd>,
    status: Arc<Mutex<StatusInfo>>,
    current: Arc<Mutex<Config>>,
    session: Arc<Mutex<Session>>,
    emit: Emit,
) {
    let (dtx, drx) = unbounded();
    let device = Device::spawn(dtx);
    let mut engine = Engine::new(cfg, sess);
    let mut session_seen = engine.perform.version;
    let mut session_emit_at = Instant::now();
    let mut session_saved = engine.perform.version;
    let mut session_save_at = Instant::now();
    let mut ctx = Ctx { midi: None, midi_retry_at: Instant::now(), status, emit, status_dirty: true, current, keys_paused: false, keys_down: vec![], pending_off: None, midi_warning: None, ni_warning: None };

    let mut last_ni_check = Instant::now() - Duration::from_secs(10);
    let mut last_snapshot: Option<Snapshot> = None;
    let mut last_snapshot_at = Instant::now();
    let mut feedback_dirty = true;
    let mut last_feedback = Instant::now();
    let mut config_mtime = file_mtime();
    let mut last_config_check = Instant::now();

    loop {
        let now = Instant::now();
        let mut fx = Vec::new();
        select! {
            recv(drx) -> m => match m {
                Ok(DeviceMsg::Input(ev)) => {
                    fx = engine.handle(ev, now);
                    // Drain whatever else is already queued before doing any feedback work.
                    while let Ok(DeviceMsg::Input(ev)) = drx.try_recv() {
                        fx.extend(engine.handle(ev, now));
                    }
                    feedback_dirty = true;
                }
                Ok(DeviceMsg::Status(s)) => {
                    if !matches!(s, DeviceStatus::Connected { .. }) {
                        fx = engine.release_all();
                    }
                    ctx.status.lock().device = s;
                    ctx.status_dirty = true;
                    feedback_dirty = true;
                }
                Err(_) => break,
            },
            recv(rx) -> c => match c {
                Ok(Cmd::SetConfig(c, w)) => {
                    config_mtime = file_mtime();
                    fx = apply_config(&mut engine, &mut ctx, c, w, now);
                    feedback_dirty = true;
                }
                Ok(Cmd::PauseKeys(p)) => ctx.set_keys_paused(p),
                Ok(Cmd::LedTest(t)) => {
                    engine.set_led_test(t);
                    feedback_dirty = true;
                }
                Ok(Cmd::Perform(c)) => {
                    fx = engine.command(c);
                    feedback_dirty = true;
                }
                Ok(Cmd::TestNote) => {
                    let ch = engine.channel();
                    match ctx.midi.as_ref().map(|m| m.name()) {
                        Some(name) => {
                            fx.push(Effect::Midi(vec![0x90 | ch, 60, 100]));
                            fx.push(Effect::Log(format!("test note C3 sent to {name} (channel {})", ch + 1)));
                            ctx.pending_off = Some((now + Duration::from_millis(300), vec![0x80 | ch, 60, 0]));
                        }
                        None => fx.push(Effect::Log("test note not sent: no MIDI port open".into())),
                    }
                }
                Ok(Cmd::Shutdown) | Err(_) => {
                    let mut fx = engine.release_all();
                    if let Some((_, m)) = ctx.pending_off.take() {
                        fx.push(Effect::Midi(m));
                    }
                    ctx.apply(fx);
                    break;
                }
            },
            default(Duration::from_millis(2)) => {}
        }
        fx.extend(engine.tick(now));
        if ctx.pending_off.as_ref().is_some_and(|(at, _)| now >= *at) {
            let (_, m) = ctx.pending_off.take().unwrap();
            fx.push(Effect::Midi(m));
        }
        if !fx.is_empty() {
            feedback_dirty = true;
        }
        ctx.apply(fx);

        let port = engine.config().midi.port.clone();
        ctx.try_midi(&port, &mut engine);

        // Hand edits: reload when the file's mtime changes.
        if now.duration_since(last_config_check) >= Duration::from_secs(1) {
            last_config_check = now;
            let m = file_mtime();
            if m.is_some() && m != config_mtime {
                config_mtime = m;
                match Config::load_or_create() {
                    Ok((c, w)) => {
                        if c != *engine.config() {
                            let fx = apply_config(&mut engine, &mut ctx, c, w, now);
                            ctx.apply(fx);
                            (ctx.emit)(UiEvent::Log { text: "config reloaded from disk".into() });
                            (ctx.emit)(UiEvent::ConfigChanged);
                            feedback_dirty = true;
                        }
                    }
                    Err(e) => {
                        ctx.status.lock().config_warnings = vec![format!("config not reloaded: {e}")];
                        ctx.status_dirty = true;
                    }
                }
            }
        }

        if now.duration_since(last_ni_check) >= Duration::from_secs(3) {
            last_ni_check = now;
            let apps = procs::conflicting_ni_apps();
            let mut s = ctx.status.lock();
            if s.ni_apps != apps {
                s.ni_apps = apps.clone();
                ctx.status_dirty = true;
                feedback_dirty = true;
            }
            drop(s);
            ctx.ni_warning = apps.first().map(|a| format!("CLOSE {}", a.to_uppercase()));
        }

        engine.set_warning(ctx.ni_warning.clone().or(ctx.midi_warning.clone()));

        // Session: tell the UI (max 10 Hz) and save (2 s after the last change).
        let v = engine.perform.version;
        if v != session_seen && now.duration_since(session_emit_at) >= Duration::from_millis(100) {
            session_seen = v;
            session_emit_at = now;
            session_save_at = now;
            let s = engine.perform.s.clone();
            *session.lock() = s.clone();
            (ctx.emit)(UiEvent::Session(s));
            feedback_dirty = true;
        }
        if session_seen != session_saved && now.duration_since(session_save_at) >= Duration::from_secs(2) {
            session_saved = session_seen;
            if let Err(e) = engine.perform.s.save() {
                (ctx.emit)(UiEvent::Log { text: format!("session not saved: {e}") });
            }
        }

        // The sequencer animates the LEDs; refresh at ~30 Hz while running.
        let anim = engine.view().playing || engine.view().count_in;
        if feedback_dirty || now.duration_since(last_feedback) >= Duration::from_millis(if anim { 30 } else { 250 }) {
            device.set_leds(engine.leds());
            device.set_display(&engine.display());
            feedback_dirty = false;
            last_feedback = now;
        }

        if ctx.status_dirty {
            ctx.status_dirty = false;
            let s = ctx.status.lock().clone();
            (ctx.emit)(UiEvent::Status(s));
        }

        // UI snapshot at most ~30 Hz, only when something changed.
        if now.duration_since(last_snapshot_at) >= Duration::from_millis(33) {
            let snap = Snapshot {
                buttons: engine.buttons(),
                pads: engine.pad_values(),
                pads_on: engine.pads_on(),
                strip: engine.strip_pos(),
                encoder: engine.encoder_count(),
                shift: engine.shift(),
                last_hit: engine.last_hit(),
                transport: engine.view(),
            };
            if last_snapshot.as_ref() != Some(&snap) {
                (ctx.emit)(UiEvent::Snapshot(snap.clone()));
                last_snapshot = Some(snap);
            }
            last_snapshot_at = now;
        }
    }
    let _ = engine.perform.s.save();
    device.shutdown();
}

//! Maschine-style performance layer: pad input modes (Pad, Keyboard, Chords,
//! Step), groups and scenes, the step sequencer and pattern recording, note
//! repeat / arp, Control mode, automation, Lock, Variation, Events, the
//! SHIFT + pad edit functions, and what the screen and LEDs show.
//!
//! Behaviour follows the Maschine Mikro MK3 manual (Quick Reference "Pad
//! Section", "Transport Section", "Performance Section", "Playing on the
//! Controller", "Step Mode Basics"). Pure logic: the engine feeds it events
//! and a clock, it returns MIDI effects.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::config::{Config, Routing};
use crate::display::Framebuffer;
use crate::engine::Effect;
use crate::music::*;
use crate::protocol::{STRIP_LED_COUNT, STRIP_MAX};
use crate::session::*;

const GATE: f64 = 0.9;
const LATCH_HOLD: Duration = Duration::from_millis(400);
const MESSAGE_TIME: Duration = Duration::from_millis(1200);
const FLASH: Duration = Duration::from_millis(110);
const TOUCH: Duration = Duration::from_millis(300);

/// Pad colour indices (protocol.md 3.2, from the LED colour test).
pub const MAX_COLOUR: u8 = 16;
const C_WHITE: u8 = 0;
const C_RED: u8 = 1;
const C_ORANGE: u8 = 2;
const C_YELLOW: u8 = 5;
const C_GREEN: u8 = 7;
const C_CYAN: u8 = 9;
const C_BLUE: u8 = 11;
const C_VIOLET: u8 = 13;

/// What the encoder edits on a selected step (LEFT/RIGHT to change).
const STEP_PARAMS: [Param; 4] = [Param::EvTune, Param::EvVel, Param::EvPos, Param::EvLen];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lv {
    Off,
    Dim,
    Mid,
    Bright,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PadFn {
    Select,
    Mute,
    Solo,
    Pattern,
    Scene,
    Duplicate,
    Events,
    Variation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quick {
    Volume,
    Swing,
    Tempo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Param {
    Transpose,
    FixedVel,
    Root,
    Scale,
    ChordMode,
    ChordType,
    Position,
    Page,
    Length,
    Grid,
    StepEdit,
    Rate,
    Arp,
    Control(usize),
    EvPos,
    EvTune,
    EvVel,
    EvLen,
    Humanize,
    Random,
}

struct Latch {
    f: PadFn,
    since: Instant,
    used: bool,
    latched: bool,
}

#[derive(Debug, Clone, Default)]
enum Hold {
    #[default]
    None,
    /// Sounding live notes: (sound, pitched note, channel, note).
    Notes(Vec<(u8, Option<u8>, u8, u8)>),
    /// Held under note repeat / arp: (sound, pitched note) it contributes.
    Repeat(Vec<(u8, Option<u8>)>),
    /// Held step in step mode (tick).
    Step(u32),
    Consumed,
}

struct RecOpen {
    group: usize,
    sound: u8,
    note: Option<u8>,
    tick: u32,
    start_abs: f64,
}

#[derive(Clone)]
struct LockSnap {
    controls: [[u8; 8]; 2],
    strip_vals: [u8; 2],
    volume: u8,
}

/// What the UI needs about transport and modifiers (sent with snapshots).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PerformView {
    pub playing: bool,
    pub recording: bool,
    pub count_in: bool,
    /// Position in the focused group's pattern, ticks.
    pub position: Option<u32>,
    pub step: Option<u32>,
    pub pad_fn: Option<PadFn>,
    pub quick: Option<Quick>,
    pub note_repeat: bool,
    pub erase: bool,
    pub group_held: bool,
    /// Control mode bank (0 = parameters, 1 = macros).
    pub control: Option<usize>,
    pub lock: bool,
    pub midi_mode: bool,
    /// The device screen, page format (128 x 4 bytes, bit 0 = top, 1 = lit).
    pub screen: Vec<u8>,
    /// What each pad (sound 0..16) plays right now, transpose included.
    pub pad_labels: Vec<String>,
}

/// Commands from the UI.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "cmd", content = "value", rename_all = "snake_case")]
pub enum PerformCmd {
    SetMode(PadMode),
    SetRoot(u8),
    SetScale(usize),
    SetChordMode(ChordMode),
    SetChordType(usize),
    SetChordSet(usize),
    SetPosition(i8),
    SetChordAuto(bool),
    SetBpm(f32),
    SetSwing(u8),
    SetFixedVel(bool),
    SetFixedVelocity(u8),
    SetRepeatRate(usize),
    SetArpType(ArpType),
    SetStrip(StripFn),
    SetMetronome(bool),
    SetFollow(bool),
    SetStepEdit(bool),
    SetGrid(usize),
    SetLength(u32),
    SetTranspose(i8),
    SetHumanize(u8),
    SetRandom(u8),
    SetControl { bank: usize, index: usize, value: u8 },
    SetGroupChannels { group: usize, channel: u8, keys_channel: u8 },
    SelectSound(u8),
    SelectPattern(usize),
    SelectGroup(usize),
    SelectScene(usize),
    ClearScene(usize),
    ToggleStep { sound: u8, step: u32 },
    ToggleMute(u8),
    ToggleSolo(u8),
    ToggleGroupMute(usize),
    ToggleGroupSolo(usize),
    Play,
    Stop,
    Record,
    Restart,
    ClearPattern,
    ClearAuto,
    Undo,
    Redo,
}

pub struct Perform {
    pub s: Session,
    /// Bumped on every session change (UI sync and saving).
    pub version: u64,
    /// MIDI mode (SHIFT + MASCHINE): plain notes and CCs, no Maschine functions.
    pub midi_mode: bool,

    // clock
    abs: f64,
    last: Option<Instant>,
    running: bool,
    start_abs: u64,
    paused_at: Option<u64>,
    recording: bool,
    count_in: bool,

    // input state
    shift: bool,
    holds: [Hold; 16],
    latch: Option<Latch>,
    erase: bool,
    dup_held: bool,
    group_held: bool,
    auto_held: bool,
    rec_down: Option<(Instant, bool, bool)>,
    repeat_held: bool,
    repeat_latched: bool,
    quick: Option<Quick>,
    focus: Option<Param>,
    control: Option<usize>,
    /// Step selected for editing in Step mode (tick), and what the encoder edits.
    step_sel: Option<u32>,
    step_param: usize,
    /// Pad notes (with transpose) cached from the config for the screen.
    pad_notes_cache: [u8; 16],
    page: usize,
    dup_src: Option<u8>,
    arp_idx: usize,
    arp_order: Vec<(u8, Option<u8>)>,
    rng: u32,
    last_chord: Vec<u8>,
    tap: Vec<Instant>,
    lock: Option<LockSnap>,

    // output state
    pending_offs: Vec<(f64, u8, u8)>,
    rec_open: Vec<RecOpen>,
    skip: Vec<(usize, u32, u8, Option<u8>)>,
    flash_sound: [Option<Instant>; 16],
    flash_note: Vec<(u8, Instant)>,
    strip_vals: [u8; 2],
    strum: Option<(usize, u8, u8)>,
    bend_active: bool,
    touched: Vec<(u8, u8, Instant)>,

    // undo
    undo: Vec<(usize, Vec<Pattern>)>,
    redo: Vec<(usize, Vec<Pattern>)>,
    clipboard: Option<Pattern>,

    message: Option<(String, String, Instant)>,
    /// Messages for the UI activity log, drained by the engine.
    logs: Vec<String>,
    pub warning: Option<String>,
}

fn clamp7(v: i32) -> u8 {
    v.clamp(0, 127) as u8
}

impl Perform {
    pub fn new(s: Session) -> Self {
        Self {
            s,
            version: 1,
            midi_mode: false,
            abs: 0.0,
            last: None,
            running: false,
            start_abs: 0,
            paused_at: None,
            recording: false,
            count_in: false,
            shift: false,
            holds: Default::default(),
            latch: None,
            erase: false,
            dup_held: false,
            group_held: false,
            auto_held: false,
            rec_down: None,
            repeat_held: false,
            repeat_latched: false,
            quick: None,
            focus: None,
            control: None,
            step_sel: None,
            step_param: 0,
            pad_notes_cache: [36; 16],
            page: 0,
            dup_src: None,
            arp_idx: 0,
            arp_order: vec![],
            rng: 0x1234_5678,
            last_chord: vec![],
            tap: vec![],
            lock: None,
            pending_offs: vec![],
            rec_open: vec![],
            skip: vec![],
            flash_sound: [None; 16],
            flash_note: vec![],
            strip_vals: [0, 0],
            strum: None,
            bend_active: false,
            touched: vec![],
            undo: vec![],
            redo: vec![],
            clipboard: None,
            message: None,
            logs: vec![],
            warning: None,
        }
    }

    fn changed(&mut self) {
        self.version += 1;
    }

    fn msg(&mut self, big: impl Into<String>, small: impl Into<String>) {
        let (big, small) = (big.into(), small.into());
        self.logs.push(if small.is_empty() { big.clone() } else { format!("{big}: {small}") });
        self.message = Some((big, small, Instant::now()));
    }

    /// Activity-log lines since the last call.
    pub fn take_logs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.logs)
    }

    pub fn set_shift(&mut self, down: bool) {
        self.shift = down;
    }

    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    fn sel(&self) -> u8 {
        self.s.g().selected_sound
    }

    // ---- channels / notes -------------------------------------------------
    fn out_g(&self, cfg: &Config, g: usize, sound: u8, note: Option<u8>, keys: bool) -> (u8, u8) {
        let grp = &self.s.groups[g];
        let ch = match cfg.midi.routing {
            Routing::Split => {
                if !keys {
                    grp.channel
                } else {
                    grp.keys_channel
                }
            }
            Routing::PerSound => (sound & 15) + 1,
            Routing::PerGroup => grp.channel,
        };
        let n = note.unwrap_or_else(|| self.pad_note(cfg, sound));
        (ch.clamp(1, 16) - 1, n)
    }
    fn out(&self, cfg: &Config, sound: u8, note: Option<u8>) -> (u8, u8) {
        self.out_g(cfg, self.s.group, sound, note, note.is_some())
    }
    fn pad_note(&self, cfg: &Config, sound: u8) -> u8 {
        clamp7(cfg.pads.notes[sound as usize & 15] as i32 + self.s.pad_transpose as i32)
    }
    /// Channel the strip and volume go to: what the pads are playing now.
    fn current_ch(&self, cfg: &Config) -> u8 {
        let pitched = matches!(self.s.mode, PadMode::Keyboard | PadMode::Chords);
        self.out(cfg, self.sel(), if pitched { Some(60) } else { None }).0
    }
    fn control_ch(&self, cfg: &Config) -> u8 {
        cfg.midi.channel.clamp(1, 16) - 1
    }
    fn grid(&self) -> u32 {
        GRIDS[self.s.step_grid].ticks
    }
    fn length(&self) -> u32 {
        self.s.current().length
    }

    // ---- low-level note output -------------------------------------------
    fn raw_on(&mut self, ch: u8, n: u8, vel: u8, fx: &mut Vec<Effect>) {
        if let Some(i) = self.pending_offs.iter().position(|&(_, c, m)| c == ch && m == n) {
            self.pending_offs.remove(i);
            fx.push(Effect::Midi(vec![0x80 | ch, n, 0]));
        }
        fx.push(Effect::Midi(vec![0x90 | ch, n, vel.clamp(1, 127)]));
        self.flash_note.retain(|(m, _)| *m != n);
        self.flash_note.push((n, Instant::now()));
    }
    fn raw_off(&mut self, ch: u8, n: u8, fx: &mut Vec<Effect>) {
        fx.push(Effect::Midi(vec![0x80 | ch, n, 0]));
    }
    /// Note with a scheduled off after `len` ticks.
    #[allow(clippy::too_many_arguments)]
    fn timed(&mut self, cfg: &Config, g: usize, sound: u8, note: Option<u8>, keys: bool, vel: u8, len: f64, fx: &mut Vec<Effect>) {
        let (ch, n) = self.out_g(cfg, g, sound, note, keys);
        self.raw_on(ch, n, vel, fx);
        self.pending_offs.push((self.abs + len.max(1.0), ch, n));
        if g == self.s.group {
            self.flash_sound[sound as usize & 15] = Some(Instant::now());
        }
    }

    fn velocity(&self, hit: u8) -> u8 {
        if self.s.fixed_vel { self.s.fixed_velocity } else { hit }
    }

    // ---- live playing ------------------------------------------------------
    fn live_on(&mut self, cfg: &Config, sound: u8, note: Option<u8>, vel: u8, fx: &mut Vec<Effect>) -> (u8, Option<u8>, u8, u8) {
        let (ch, n) = self.out(cfg, sound, note);
        self.raw_on(ch, n, vel, fx);
        self.flash_sound[sound as usize & 15] = Some(Instant::now());
        self.record_on(cfg, sound, note, vel);
        (sound, note, ch, n)
    }

    fn live_off(&mut self, notes: &[(u8, Option<u8>, u8, u8)], fx: &mut Vec<Effect>) {
        for &(sound, note, ch, n) in notes {
            self.raw_off(ch, n, fx);
            self.record_off(sound, note);
        }
    }

    // ---- recording ---------------------------------------------------------
    fn since_start(&self) -> Option<f64> {
        if !self.running || self.count_in {
            return None;
        }
        let rel = self.abs - self.start_abs as f64;
        (rel >= 0.0).then_some(rel)
    }

    fn rel_pos(&self) -> Option<f64> {
        self.since_start().map(|r| r % self.length() as f64)
    }

    fn record_on(&mut self, cfg: &Config, sound: u8, note: Option<u8>, vel: u8) {
        if !self.recording {
            return;
        }
        let Some(pos) = self.rel_pos() else { return };
        let len = self.length();
        let tick = if cfg.transport.record_quantize {
            let g = self.grid() as f64;
            ((pos / g).round() * g) as u32 % len
        } else {
            pos as u32 % len
        };
        // Quantized ahead of the playhead in this pass: don't also play it now.
        let ahead = (tick as f64 - pos).rem_euclid(len as f64);
        let group = self.s.group;
        if ahead > 0.0 && ahead < len as f64 / 2.0 {
            self.skip.push((group, tick, sound, note));
        }
        self.s.current_mut().events.push(Event { tick, len: 0, sound, note, vel, keys: note.is_some() });
        self.rec_open.push(RecOpen { group, sound, note, tick, start_abs: self.abs });
        self.changed();
    }

    fn record_off(&mut self, sound: u8, note: Option<u8>) {
        let Some(i) = self.rec_open.iter().position(|r| r.sound == sound && r.note == note) else { return };
        let r = self.rec_open.remove(i);
        let grp = &mut self.s.groups[r.group];
        let pi = grp.pattern;
        let pat = &mut grp.patterns[pi];
        let len = ((self.abs - r.start_abs).round() as u32).clamp(1, pat.length);
        if let Some(e) = pat.events.iter_mut().find(|e| e.len == 0 && e.tick == r.tick && e.sound == r.sound && e.note == r.note) {
            e.len = len;
        }
        self.changed();
    }

    fn close_recording(&mut self) {
        let grid = self.grid();
        for g in &mut self.s.groups {
            for p in &mut g.patterns {
                for e in p.events.iter_mut().filter(|e| e.len == 0) {
                    e.len = grid;
                }
            }
        }
        self.rec_open.clear();
    }

    fn record_timed(&mut self, cfg: &Config, sound: u8, note: Option<u8>, vel: u8, len: u32) {
        if !self.recording || self.rel_pos().is_none() {
            return;
        }
        self.record_on(cfg, sound, note, vel);
        if let Some(r) = self.rec_open.pop() {
            if let Some(e) =
                self.s.current_mut().events.iter_mut().find(|e| e.len == 0 && e.tick == r.tick && e.sound == r.sound && e.note == r.note)
            {
                e.len = len.max(1);
            }
        }
    }

    /// Record a controller move (AUTO held, or while recording).
    fn record_auto(&mut self, ch: u8, cc: u8, value: u16) {
        self.touched.retain(|(c, k, _)| !(*c == ch && *k == cc));
        self.touched.push((ch, cc, Instant::now()));
        if !(self.recording || self.auto_held) {
            return;
        }
        let Some(pos) = self.rel_pos() else { return };
        let tick = pos as u32;
        let p = self.s.current_mut();
        p.auto.retain(|a| !(a.tick == tick && a.ch == ch && a.cc == cc));
        p.auto.push(AutoEvent { tick, ch, cc, value });
        self.changed();
    }

    fn is_touched(&self, ch: u8, cc: u8) -> bool {
        let now = Instant::now();
        self.touched.iter().any(|(c, k, t)| *c == ch && *k == cc && now.duration_since(*t) < TOUCH)
    }

    // ---- undo --------------------------------------------------------------
    fn checkpoint(&mut self) {
        let g = self.s.group;
        self.undo.push((g, self.s.groups[g].patterns.clone()));
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn do_undo(&mut self) {
        if let Some((g, p)) = self.undo.pop() {
            self.redo.push((g, std::mem::replace(&mut self.s.groups[g].patterns, p)));
            self.msg("UNDO", "");
            self.changed();
        } else {
            self.msg("UNDO", "NOTHING TO UNDO");
        }
    }

    fn do_redo(&mut self) {
        if let Some((g, p)) = self.redo.pop() {
            self.undo.push((g, std::mem::replace(&mut self.s.groups[g].patterns, p)));
            self.msg("REDO", "");
            self.changed();
        } else {
            self.msg("REDO", "NOTHING TO REDO");
        }
    }

    // ---- transport ---------------------------------------------------------
    fn start(&mut self, cfg: &Config, from: u64, fx: &mut Vec<Effect>) {
        self.running = true;
        self.start_abs = (self.abs.floor() as u64 + 1).saturating_sub(from);
        if cfg.transport.send_start_stop {
            fx.push(Effect::Midi(vec![if from == 0 { 0xFA } else { 0xFB }]));
        }
    }

    fn stop(&mut self, cfg: &Config, reset: bool, fx: &mut Vec<Effect>) {
        if self.running && cfg.transport.send_start_stop {
            fx.push(Effect::Midi(vec![0xFC]));
        }
        self.paused_at = if self.running && !reset { self.since_start().map(|p| p as u64) } else { None };
        self.running = false;
        self.count_in = false;
        if self.recording {
            self.recording = false;
            self.close_recording();
        }
        self.flush_offs(fx);
        self.changed();
    }

    fn flush_offs(&mut self, fx: &mut Vec<Effect>) {
        for (_, ch, n) in std::mem::take(&mut self.pending_offs) {
            fx.push(Effect::Midi(vec![0x80 | ch, n, 0]));
        }
    }

    fn play_toggle(&mut self, cfg: &Config, fx: &mut Vec<Effect>) {
        if self.running {
            self.stop(cfg, false, fx);
        } else {
            let from = self.paused_at.take().unwrap_or(0);
            self.start(cfg, from, fx);
            self.changed();
        }
    }

    fn rec_press(&mut self, cfg: &Config, shift: bool, fx: &mut Vec<Effect>) {
        if !self.running {
            self.checkpoint();
            if shift {
                // One-bar count-in, then record from the top.
                self.running = true;
                self.count_in = true;
                self.start_abs = self.abs.floor() as u64 + 1 + BAR as u64;
                self.paused_at = None;
                self.msg("COUNT-IN", "1 BAR");
            } else {
                self.recording = true;
                let from = self.paused_at.take().unwrap_or(0);
                self.start(cfg, from, fx);
            }
        } else if self.recording {
            self.recording = false;
            self.close_recording();
        } else {
            self.checkpoint();
            self.recording = true;
        }
        self.changed();
    }

    fn restart(&mut self, cfg: &Config, fx: &mut Vec<Effect>) {
        self.flush_offs(fx);
        self.paused_at = None;
        self.start(cfg, 0, fx);
        self.changed();
    }

    fn tap_tempo(&mut self, now: Instant) {
        self.tap.retain(|t| now.duration_since(*t) < Duration::from_secs(2));
        self.tap.push(now);
        if self.tap.len() >= 2 {
            let n = self.tap.len().min(5);
            let span = now.duration_since(self.tap[self.tap.len() - n]).as_secs_f32() / (n - 1) as f32;
            if span > 0.0 {
                self.s.bpm = (60.0 / span).clamp(20.0, 300.0);
                self.changed();
            }
        }
        let bpm = self.s.bpm;
        self.msg(format!("{bpm:.1}"), "TAP TEMPO");
    }

    // ---- clock -------------------------------------------------------------
    pub fn tick(&mut self, cfg: &Config, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        for i in 0..16 {
            self.pad_notes_cache[i] = self.pad_note(cfg, i as u8);
        }
        let dt = self.last.map_or(0.0, |l| now.duration_since(l).as_secs_f64()).min(0.25);
        self.last = Some(now);
        let prev = self.abs;
        self.abs += dt * self.s.bpm as f64 / 60.0 * PPQN as f64;
        let (a, b) = (prev.floor() as u64, self.abs.floor() as u64);
        for t in a + 1..=b {
            self.on_tick(cfg, t, &mut fx);
        }
        let abs = self.abs;
        let mut i = 0;
        while i < self.pending_offs.len() {
            if self.pending_offs[i].0 <= abs {
                let (_, ch, n) = self.pending_offs.remove(i);
                fx.push(Effect::Midi(vec![0x80 | ch, n, 0]));
            } else {
                i += 1;
            }
        }
        if let Some((_, _, at)) = &self.message {
            if now.duration_since(*at) > MESSAGE_TIME {
                self.message = None;
            }
        }
        if let Some((at, used, _)) = self.rec_down {
            if !used && now.duration_since(at) > LATCH_HOLD && self.message.is_none() {
                let b = self.length() / BAR;
                self.msg(format!("{b} BAR{}", if b == 1 { "" } else { "S" }), "TURN: PATTERN LENGTH");
            }
        }
        fx
    }

    fn on_tick(&mut self, cfg: &Config, t: u64, fx: &mut Vec<Effect>) {
        if cfg.transport.send_clock && t % (PPQN as u64 / 24) == 0 {
            fx.push(Effect::Midi(vec![0xF8]));
        }
        let grid_t = if self.running { t as i64 - self.start_abs as i64 } else { t as i64 };

        if self.running {
            if t < self.start_abs {
                let to_go = self.start_abs - t;
                if to_go % PPQN as u64 == 0 {
                    self.click(cfg, to_go % BAR as u64 == 0, fx);
                }
            } else {
                if t == self.start_abs && self.count_in {
                    self.count_in = false;
                    self.recording = true;
                    if cfg.transport.send_start_stop {
                        fx.push(Effect::Midi(vec![0xFA]));
                    }
                    self.changed();
                }
                let since = t - self.start_abs;
                if self.s.metronome && since % PPQN as u64 == 0 {
                    self.click(cfg, since % BAR as u64 == 0, fx);
                }
                self.play_step(cfg, since, fx);
                let rel = (since % self.length() as u64) as u32;
                if self.s.follow && self.s.mode == PadMode::Step && rel % self.grid() == 0 {
                    let page = (rel / self.grid() / 16) as u8;
                    if page != self.s.step_page {
                        self.s.step_page = page;
                        self.changed();
                    }
                }
            }
        }

        if self.repeat_on() && grid_t >= 0 {
            let rate = RATES[self.s.repeat_rate].ticks as i64;
            if grid_t % rate == 0 {
                self.repeat_fire(cfg, fx);
            }
        }
    }

    fn click(&mut self, cfg: &Config, accent: bool, fx: &mut Vec<Effect>) {
        let ch = cfg.transport.metronome_channel.clamp(1, 16) - 1;
        let n = cfg.transport.metronome_note.saturating_add(if accent { 12 } else { 0 }).min(127);
        fx.push(Effect::Midi(vec![0x90 | ch, n, if accent { 120 } else { 90 }]));
        self.pending_offs.push((self.abs + (PPQN / 8) as f64, ch, n));
    }

    fn swing_off(&self, tick: u32) -> u32 {
        let half = PPQN / 4;
        if tick % (half * 2) == half { self.s.swing as u32 * (half / 2) / 100 } else { 0 }
    }

    /// Play every group's current pattern at `since` ticks after the start.
    fn play_step(&mut self, cfg: &Config, since: u64, fx: &mut Vec<Effect>) {
        let grid = self.grid();
        let any_group_solo = self.s.groups.iter().any(|g| g.soloed);
        for gi in 0..GROUPS {
            let grp = &self.s.groups[gi];
            if grp.muted || (any_group_solo && !grp.soloed) {
                continue;
            }
            let pat = grp.current();
            let len = pat.length;
            let rel = (since % len as u64) as u32;
            let any_solo = grp.solos.iter().any(|s| *s);
            let hits: Vec<Event> = pat
                .events
                .iter()
                .filter(|e| (e.tick + self.swing_off(e.tick)) % len == rel)
                .filter(|e| !grp.mutes[e.sound as usize] && (!any_solo || grp.solos[e.sound as usize]))
                .cloned()
                .collect();
            let autos: Vec<AutoEvent> = pat.auto.iter().filter(|a| a.tick == rel).cloned().collect();
            for e in hits {
                if let Some(i) = self.skip.iter().position(|&(g, t, s, n)| g == gi && t == e.tick && s == e.sound && n == e.note) {
                    self.skip.remove(i);
                    continue;
                }
                if e.len == 0 && self.rec_open.iter().any(|r| r.group == gi && r.tick == e.tick && r.sound == e.sound) {
                    continue;
                }
                let l = if e.len == 0 { grid } else { e.len };
                self.timed(cfg, gi, e.sound, e.note, e.keys, e.vel, l as f64 * GATE, fx);
            }
            for a in autos {
                if self.is_touched(a.ch, a.cc) {
                    // Being moved right now: overwrite instead of playing back.
                    if (self.recording || self.auto_held) && gi == self.s.group {
                        self.s.current_mut().auto.retain(|x| x != &a);
                    }
                    continue;
                }
                if a.cc == AUTO_BEND {
                    fx.push(Effect::Midi(vec![0xE0 | a.ch, (a.value & 0x7F) as u8, (a.value >> 7) as u8 & 0x7F]));
                } else {
                    fx.push(Effect::Midi(vec![0xB0 | a.ch, a.cc, a.value.min(127) as u8]));
                }
            }
        }
    }

    // ---- note repeat / arp ---------------------------------------------------
    fn repeat_on(&self) -> bool {
        self.repeat_held || self.repeat_latched
    }

    fn repeat_pool(&self) -> Vec<(u8, Option<u8>)> {
        let mut v = vec![];
        for h in &self.holds {
            if let Hold::Repeat(notes) = h {
                v.extend(notes.iter().copied());
            }
        }
        v
    }

    fn repeat_fire(&mut self, cfg: &Config, fx: &mut Vec<Effect>) {
        let pool = self.repeat_pool();
        if pool.is_empty() {
            return;
        }
        let rate = RATES[self.s.repeat_rate].ticks as f64;
        let vel = self.velocity(100);
        let g = self.s.group;
        let pitched = pool.iter().any(|(_, n)| n.is_some());
        if !pitched {
            for (s, n) in pool {
                self.timed(cfg, g, s, n, n.is_some(), vel, rate * GATE, fx);
                self.record_timed(cfg, s, n, vel, (rate * GATE) as u32);
            }
            return;
        }
        let mut sorted = pool.clone();
        sorted.sort_by_key(|(_, n)| n.unwrap_or(0));
        sorted.dedup();
        let pick: Vec<(u8, Option<u8>)> = match self.s.arp_type {
            ArpType::Chord => sorted.clone(),
            ArpType::Up => vec![sorted[self.arp_idx % sorted.len()]],
            ArpType::Down => vec![sorted[sorted.len() - 1 - self.arp_idx % sorted.len()]],
            ArpType::UpDown => {
                let n = sorted.len();
                let cycle = if n > 1 { 2 * n - 2 } else { 1 };
                let k = self.arp_idx % cycle;
                vec![sorted[if k < n { k } else { cycle - k }]]
            }
            ArpType::Played => {
                let order: Vec<_> = self.arp_order.iter().filter(|x| pool.contains(x)).copied().collect();
                if order.is_empty() { vec![sorted[0]] } else { vec![order[self.arp_idx % order.len()]] }
            }
            ArpType::Random => {
                let r = self.rand() as usize;
                vec![sorted[r % sorted.len()]]
            }
        };
        self.arp_idx = self.arp_idx.wrapping_add(1);
        for (s, n) in pick {
            self.timed(cfg, g, s, n, n.is_some(), vel, rate * GATE, fx);
            self.record_timed(cfg, s, n, vel, (rate * GATE) as u32);
        }
    }

    // ---- pads ----------------------------------------------------------------
    fn consume(&mut self, i: usize) {
        self.holds[i] = Hold::Consumed;
    }

    /// Pad `i` (0 = pad 1, bottom-left) pressed with velocity `hit`.
    pub fn pad_down(&mut self, cfg: &Config, i: usize, hit: u8, fx: &mut Vec<Effect>) {
        let sound = i as u8;
        if self.midi_mode {
            let ch = self.control_ch(cfg);
            let n = cfg.pads.notes[i];
            self.raw_on(ch, n, hit, fx);
            self.holds[i] = Hold::Notes(vec![(sound, None, ch, n)]);
            return;
        }
        if let Some(l) = self.latch.as_mut() {
            l.used = true;
        }
        if let Some(r) = self.rec_down.as_mut() {
            r.1 = true;
        }
        if self.shift {
            self.shift_pad(i);
            return self.consume(i);
        }
        if self.group_held {
            if i >= 8 {
                self.group_pad(i - 8);
            }
            return self.consume(i);
        }
        match self.latch.as_ref().map(|l| l.f) {
            Some(PadFn::Pattern) => {
                self.pattern_pad(i);
                return self.consume(i);
            }
            Some(PadFn::Scene) => {
                self.scene_pad(i);
                return self.consume(i);
            }
            _ if self.erase => {
                self.erase_pad(i);
                return self.consume(i);
            }
            Some(PadFn::Select) | Some(PadFn::Events) => {
                self.s.gm().selected_sound = sound;
                let n = self.s.current().events.iter().filter(|e| e.sound == sound).count();
                self.msg(format!("SOUND {}", i + 1), if self.latch_is(PadFn::Events) { format!("{n} NOTES") } else { "SELECTED".into() });
                self.changed();
                return self.consume(i);
            }
            Some(PadFn::Mute) => {
                let m = !self.s.g().mutes[i];
                self.s.gm().mutes[i] = m;
                self.msg(format!("SOUND {}", i + 1), if m { "MUTED" } else { "UNMUTED" });
                self.changed();
                return self.consume(i);
            }
            Some(PadFn::Solo) => {
                let m = !self.s.g().solos[i];
                self.s.gm().solos[i] = m;
                self.msg(format!("SOUND {}", i + 1), if m { "SOLO" } else { "SOLO OFF" });
                self.changed();
                return self.consume(i);
            }
            Some(PadFn::Variation) => {
                self.variation_pad(i);
                return self.consume(i);
            }
            Some(PadFn::Duplicate) => {
                match self.dup_src.take() {
                    None => {
                        self.dup_src = Some(sound);
                        self.msg(format!("SOUND {}", i + 1), "COPY TO WHICH PAD?");
                    }
                    Some(src) if src != sound => {
                        self.checkpoint();
                        let p = self.s.current_mut();
                        p.events.retain(|e| e.sound != sound);
                        let copies: Vec<Event> = p.events.iter().filter(|e| e.sound == src).map(|e| Event { sound, ..e.clone() }).collect();
                        p.events.extend(copies);
                        self.msg(format!("{} > {}", src + 1, i + 1), "NOTES COPIED");
                        self.changed();
                    }
                    Some(_) => {}
                }
                return self.consume(i);
            }
            None => {}
        }

        let vel = self.velocity(hit);
        let mode = self.s.mode;
        if self.repeat_on() && mode != PadMode::Step {
            let notes = self.pad_notes(i);
            if notes.is_empty() {
                return self.consume(i);
            }
            let was_empty = self.repeat_pool().is_empty();
            for n in &notes {
                self.arp_order.retain(|x| x != n);
                self.arp_order.push(*n);
            }
            if mode == PadMode::Pad && !self.s.sixteen_vel {
                self.s.gm().selected_sound = sound;
            }
            self.holds[i] = Hold::Repeat(notes);
            if was_empty {
                self.arp_idx = 0;
                self.repeat_fire(cfg, fx);
            }
            return;
        }

        match mode {
            PadMode::Pad => {
                let (s, v) = if self.s.sixteen_vel {
                    (self.sel(), ((i as u32 + 1) * 8 - 1) as u8)
                } else {
                    if self.sel() != sound {
                        self.s.gm().selected_sound = sound;
                        self.changed();
                    }
                    (sound, vel)
                };
                let n = self.live_on(cfg, s, None, v, fx);
                self.holds[i] = Hold::Notes(vec![n]);
            }
            PadMode::Keyboard => {
                let sel = self.sel();
                match scale_note(self.s.root, self.s.scale, i) {
                    Some(note) => {
                        let n = self.live_on(cfg, sel, Some(note), vel, fx);
                        self.holds[i] = Hold::Notes(vec![n]);
                    }
                    None => self.consume(i),
                }
            }
            PadMode::Chords => {
                let notes = self.chord_for(i);
                let sel = self.sel();
                let v: Vec<_> = notes.iter().map(|&n| self.live_on(cfg, sel, Some(n), vel, fx)).collect();
                self.holds[i] = if v.is_empty() { Hold::Consumed } else { Hold::Notes(v) };
            }
            PadMode::Step => {
                let tick = (self.s.step_page as u32 * 16 + i as u32) * self.grid();
                if tick >= self.length() {
                    return self.consume(i);
                }
                let sel = self.sel();
                self.toggle_step(sel, tick, vel);
                self.holds[i] = Hold::Step(tick);
            }
        }
    }

    pub fn pad_up(&mut self, i: usize, fx: &mut Vec<Effect>) {
        if let Hold::Notes(v) = std::mem::take(&mut self.holds[i]) {
            if self.midi_mode {
                for &(_, _, ch, n) in &v {
                    self.raw_off(ch, n, fx);
                }
            } else {
                self.live_off(&v, fx);
            }
        }
    }

    /// Pressure while held: poly aftertouch for sounding notes.
    pub fn pad_pressure(&mut self, i: usize, pressure: u8, fx: &mut Vec<Effect>) {
        if let Hold::Notes(v) = &self.holds[i] {
            for &(_, _, ch, n) in v {
                fx.push(Effect::Midi(vec![0xA0 | ch, n, pressure]));
            }
        }
    }

    /// The notes pad `i` stands for in the current mode (for repeat / strum).
    fn pad_notes(&mut self, i: usize) -> Vec<(u8, Option<u8>)> {
        let sel = self.sel();
        match self.s.mode {
            PadMode::Pad | PadMode::Step => vec![(if self.s.sixteen_vel { sel } else { i as u8 }, None)],
            PadMode::Keyboard => scale_note(self.s.root, self.s.scale, i).map(|n| vec![(sel, Some(n))]).unwrap_or_default(),
            PadMode::Chords => self.chord_for(i).into_iter().map(|n| (sel, Some(n))).collect(),
        }
    }

    fn chord_for(&mut self, i: usize) -> Vec<u8> {
        let s = &self.s;
        let raw = chord_notes(s.root, s.scale, s.chord_mode, s.chord_type, s.chord_set, i);
        if raw.is_empty() {
            return raw;
        }
        let v = voice(raw, s.chord_position, s.chord_auto, &self.last_chord);
        self.last_chord = v.clone();
        v
    }

    fn toggle_step(&mut self, sound: u8, tick: u32, vel: u8) {
        self.checkpoint();
        let grid = self.grid();
        let p = self.s.current_mut();
        let before = p.events.len();
        p.events.retain(|e| !(e.sound == sound && e.tick >= tick && e.tick < tick + grid));
        if p.events.len() == before {
            p.events.push(Event { tick, len: grid, sound, note: None, vel, keys: false });
            self.step_sel = self.s.step_edit.then_some(tick);
        } else if self.step_sel == Some(tick) {
            self.step_sel = None;
        }
        self.changed();
    }

    fn erase_pad(&mut self, i: usize) {
        self.checkpoint();
        let sel = self.sel();
        let grid = self.grid();
        let what = match self.s.mode {
            PadMode::Pad => {
                self.s.current_mut().events.retain(|e| e.sound != i as u8);
                format!("SOUND {}", i + 1)
            }
            PadMode::Keyboard | PadMode::Chords => {
                let note = if self.s.mode == PadMode::Keyboard || self.s.chord_mode == ChordMode::Harmonizer {
                    scale_note(self.s.root, self.s.scale, i)
                } else {
                    None
                };
                match note {
                    Some(n) => {
                        self.s.current_mut().events.retain(|e| !(e.sound == sel && e.note == Some(n)));
                        note_name(n)
                    }
                    None => "NOTHING".into(),
                }
            }
            PadMode::Step => {
                let tick = (self.s.step_page as u32 * 16 + i as u32) * grid;
                self.s.current_mut().events.retain(|e| !(e.sound == sel && e.tick >= tick && e.tick < tick + grid));
                format!("STEP {}", self.s.step_page as usize * 16 + i + 1)
            }
        };
        self.msg("ERASED", what);
        self.changed();
    }

    fn pattern_pad(&mut self, i: usize) {
        if self.erase {
            self.checkpoint();
            self.s.gm().patterns[i] = Pattern::default();
            self.msg(format!("PATTERN {}", i + 1), "CLEARED");
        } else if self.dup_held {
            self.checkpoint();
            let cur = self.s.current().clone();
            self.s.gm().patterns[i] = cur;
            self.msg(format!("PATTERN {}", i + 1), "DUPLICATED");
        } else {
            self.close_recording();
            self.s.gm().pattern = i;
            self.s.scene = None;
            let empty = self.s.g().patterns[i].is_empty();
            self.msg(format!("PATTERN {}", i + 1), if empty { "EMPTY" } else { "" });
        }
        self.changed();
    }

    fn scene_pad(&mut self, i: usize) {
        if self.erase {
            self.s.scenes[i] = None;
            if self.s.scene == Some(i) {
                self.s.scene = None;
            }
            self.msg(format!("SCENE {}", i + 1), "DELETED");
        } else if self.dup_held {
            let cur: Vec<usize> = self.s.groups.iter().map(|g| g.pattern).collect();
            self.s.scenes[i] = Some(cur);
            self.msg(format!("SCENE {}", i + 1), "DUPLICATED");
        } else if let Some(sc) = self.s.scenes[i].clone() {
            self.close_recording();
            for (g, p) in self.s.groups.iter_mut().zip(sc) {
                g.pattern = p;
            }
            self.s.scene = Some(i);
            self.msg(format!("SCENE {}", i + 1), "");
        } else {
            let cur: Vec<usize> = self.s.groups.iter().map(|g| g.pattern).collect();
            self.s.scenes[i] = Some(cur);
            self.s.scene = Some(i);
            self.msg(format!("SCENE {}", i + 1), "STORED");
        }
        self.changed();
    }

    fn group_pad(&mut self, g: usize) {
        match self.latch.as_ref().map(|l| l.f) {
            Some(PadFn::Mute) => {
                let m = !self.s.groups[g].muted;
                self.s.groups[g].muted = m;
                self.msg(format!("GROUP {}", group_name(g)), if m { "MUTED" } else { "UNMUTED" });
            }
            Some(PadFn::Solo) => {
                let m = !self.s.groups[g].soloed;
                self.s.groups[g].soloed = m;
                self.msg(format!("GROUP {}", group_name(g)), if m { "SOLO" } else { "SOLO OFF" });
            }
            _ => {
                self.close_recording();
                self.s.group = g;
                let ch = self.s.groups[g].channel;
                self.msg(format!("GROUP {}", group_name(g)), format!("CHANNEL {ch}"));
            }
        }
        self.changed();
    }

    fn variation_pad(&mut self, i: usize) {
        self.checkpoint();
        let sound = i as u8;
        let grid = self.grid();
        let len = self.length();
        if self.page == 0 {
            let a = self.s.humanize as i64;
            let dt_max = (grid as i64 / 2) * a / 100;
            let dv_max = 30 * a / 100;
            let n = self.s.current().events.len();
            for k in 0..n {
                if self.s.current().events[k].sound != sound {
                    continue;
                }
                let r1 = self.rand() as i64;
                let r2 = self.rand() as i64;
                let e = &mut self.s.current_mut().events[k];
                if dt_max > 0 {
                    e.tick = (e.tick as i64 + r1 % (2 * dt_max + 1) - dt_max).rem_euclid(len as i64) as u32;
                }
                if dv_max > 0 {
                    e.vel = (e.vel as i64 + r2 % (2 * dv_max + 1) - dv_max).clamp(1, 127) as u8;
                }
            }
            self.msg(format!("SOUND {}", i + 1), format!("HUMANIZED {}%", self.s.humanize));
        } else {
            let density = self.s.random as u32;
            self.s.current_mut().events.retain(|e| e.sound != sound);
            let steps = len / grid;
            let mut added = vec![];
            for k in 0..steps {
                if self.rand() % 100 < density {
                    let vel = 70 + (self.rand() % 58) as u8;
                    added.push(Event { tick: k * grid, len: grid, sound, note: None, vel, keys: false });
                }
            }
            self.s.current_mut().events.extend(added);
            self.msg(format!("SOUND {}", i + 1), format!("RANDOM {}%", self.s.random));
        }
        self.changed();
    }

    fn latch_is(&self, f: PadFn) -> bool {
        self.latch.as_ref().is_some_and(|l| l.f == f)
    }

    fn shift_pad(&mut self, i: usize) {
        self.flash_sound[i] = Some(Instant::now());
        let step_scope = self.s.mode == PadMode::Step;
        let sel = self.sel();
        let in_scope = move |e: &Event| !step_scope || e.sound == sel;
        let grid = self.grid();
        let scope = if step_scope { "SELECTED SOUND" } else { "PATTERN" };
        match i + 1 {
            1 | 3 => self.do_undo(),
            2 | 4 => self.do_redo(),
            5 | 6 => {
                self.checkpoint();
                let amount = if i + 1 == 5 { 1.0 } else { 0.5 };
                let len = self.length();
                for e in self.s.current_mut().events.iter_mut().filter(|e| in_scope(e)) {
                    let target = ((e.tick as f64 / grid as f64).round() * grid as f64) as i64;
                    let t = e.tick as i64 + ((target - e.tick as i64) as f64 * amount).round() as i64;
                    e.tick = t.rem_euclid(len as i64) as u32;
                }
                self.msg(if i + 1 == 5 { "QUANTIZE" } else { "QUANTIZE 50%" }, scope);
                self.changed();
            }
            7 | 8 => {
                self.checkpoint();
                let d: i64 = if i + 1 == 7 { -(grid as i64 / 2) } else { grid as i64 / 2 };
                let len = self.length() as i64;
                for e in self.s.current_mut().events.iter_mut().filter(|e| in_scope(e)) {
                    e.tick = (e.tick as i64 + d).rem_euclid(len) as u32;
                }
                self.msg(if d < 0 { "NUDGE <" } else { "NUDGE >" }, scope);
                self.changed();
            }
            9 => {
                self.checkpoint();
                self.s.current_mut().events.retain(|e| !in_scope(e));
                self.msg("CLEAR", scope);
                self.changed();
            }
            10 => {
                self.checkpoint();
                self.s.current_mut().auto.clear();
                self.msg("CLEAR AUTO", "PATTERN AUTOMATION");
                self.changed();
            }
            11 => {
                self.clipboard = Some(self.s.current().clone());
                self.msg("COPY", format!("PATTERN {}", self.s.g().pattern + 1));
            }
            12 => match self.clipboard.clone() {
                Some(p) => {
                    self.checkpoint();
                    *self.s.current_mut() = p;
                    self.msg("PASTE", format!("PATTERN {}", self.s.g().pattern + 1));
                    self.changed();
                }
                None => self.msg("PASTE", "CLIPBOARD EMPTY"),
            },
            13..=16 => {
                let d: i32 = match i + 1 {
                    13 => -1,
                    14 => 1,
                    15 => -12,
                    _ => 12,
                };
                self.shift_pitch(d);
            }
            _ => {}
        }
    }

    fn shift_pitch(&mut self, d: i32) {
        match self.s.mode {
            PadMode::Keyboard | PadMode::Chords => {
                self.s.root = (self.s.root as i32 + d).clamp(0, 115) as u8;
                let r = self.s.root;
                self.msg(note_name(r), if d.abs() == 12 { "ROOT NOTE (OCTAVE)" } else { "ROOT NOTE" });
            }
            _ => {
                self.s.pad_transpose = (self.s.pad_transpose as i32 + d).clamp(-48, 48) as i8;
                let t = self.s.pad_transpose;
                self.msg(format!("{t:+}"), "PAD TRANSPOSE");
            }
        }
        self.changed();
    }

    // ---- buttons ---------------------------------------------------------------
    /// A button bound to its Maschine function. Returns true if handled.
    pub fn button(&mut self, cfg: &Config, name: &str, down: bool, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if down && name != "follow" {
            self.focus = None;
        }
        if name == "maschine" {
            let bit = crate::protocol::button_index("maschine").unwrap_or(0);
            if down {
                if self.shift {
                    self.midi_mode = !self.midi_mode;
                    self.release_live(fx);
                    self.msg("MIDI MODE", if self.midi_mode { "ON: PLAIN NOTES + CC" } else { "OFF" });
                } else {
                    fx.push(Effect::Midi(vec![0xB0 | self.control_ch(cfg), 20 + bit, 127]));
                }
            } else if !self.shift {
                fx.push(Effect::Midi(vec![0xB0 | self.control_ch(cfg), 20 + bit, 0]));
            }
            return true;
        }
        let pad_fn = match name {
            "select" => Some(PadFn::Select),
            "mute" => Some(PadFn::Mute),
            "solo" => Some(PadFn::Solo),
            "pattern" => Some(PadFn::Pattern),
            "scene" => Some(PadFn::Scene),
            "duplicate" => Some(PadFn::Duplicate),
            "events" => Some(PadFn::Events),
            "variation" => Some(PadFn::Variation),
            _ => None,
        };
        if let Some(f) = pad_fn {
            if f == PadFn::Duplicate {
                self.dup_held = down;
                if down && self.shift {
                    self.double_pattern();
                    return true;
                }
                // In Pattern/Scene mode DUPLICATE is a modifier, not a mode.
                if self.latch_is(PadFn::Pattern) || self.latch_is(PadFn::Scene) {
                    return true;
                }
            }
            if down && self.shift {
                match f {
                    PadFn::Scene => self.msg("SONG VIEW", "NOT AVAILABLE"),
                    PadFn::Variation => self.msg("NAVIGATE", "NOT AVAILABLE"),
                    _ => self.latch_button(f, down, now),
                }
                return true;
            }
            self.latch_button(f, down, now);
            return true;
        }
        match (name, down) {
            ("note_repeat", true) => {
                if self.shift {
                    self.repeat_latched = !self.repeat_latched;
                    if self.repeat_latched && self.s.mode == PadMode::Pad {
                        // SHIFT + NOTE REPEAT (Arp) switches the pads to Keyboard mode.
                        self.set_mode(PadMode::Keyboard);
                    }
                    self.msg(if self.is_pitched_mode() { "ARP" } else { "NOTE REPEAT" }, if self.repeat_latched { "LATCHED" } else { "OFF" });
                } else {
                    self.repeat_held = true;
                }
            }
            ("note_repeat", false) => self.repeat_held = false,
            ("erase", d) => self.erase = d,
            ("group", d) => {
                if d && self.shift {
                    self.set_mode(PadMode::Step);
                } else {
                    self.group_held = d;
                }
            }
            ("auto", d) => self.auto_held = d,
            ("rec", true) => self.rec_down = Some((now, false, self.shift)),
            ("rec", false) => {
                if let Some((_, used, shift)) = self.rec_down.take() {
                    if !used {
                        self.rec_press(cfg, shift, fx);
                    } else {
                        self.message = None;
                    }
                }
            }
            (_, false) => {}
            ("pad_mode", _) => self.set_mode(PadMode::Pad),
            ("keyboard", _) => self.set_mode(PadMode::Keyboard),
            ("chords", _) => self.set_mode(PadMode::Chords),
            ("step", _) if self.s.mode == PadMode::Step && self.step_sel.is_some() => self.step_sel = None,
            ("step", _) => self.set_mode(PadMode::Step),
            ("fixed_vel", _) => {
                if self.shift {
                    self.s.sixteen_vel = !self.s.sixteen_vel;
                    if self.s.sixteen_vel {
                        self.s.mode = PadMode::Pad;
                    }
                    self.msg("16 VELOCITIES", if self.s.sixteen_vel { "ON" } else { "OFF" });
                } else {
                    self.s.fixed_vel = !self.s.fixed_vel;
                    let v = self.s.fixed_velocity;
                    self.msg("FIXED VEL", if self.s.fixed_vel { format!("ON  {v}") } else { "OFF".into() });
                }
                self.changed();
            }
            ("play", _) => self.play_toggle(cfg, fx),
            ("stop", _) => self.stop(cfg, true, fx),
            ("restart", _) => {
                if self.shift {
                    self.msg("LOOP", "PATTERNS ALWAYS LOOP");
                } else {
                    self.restart(cfg, fx);
                }
            }
            ("tap", _) => {
                if self.shift {
                    self.s.metronome = !self.s.metronome;
                    self.msg("METRONOME", if self.s.metronome { "ON" } else { "OFF" });
                    self.changed();
                } else {
                    self.tap_tempo(now);
                }
            }
            ("follow", _) => {
                if self.shift {
                    self.focus = Some(Param::Grid);
                    self.msg(GRIDS[self.s.step_grid].name, "STEP GRID (TURN)");
                } else {
                    self.s.follow = !self.s.follow;
                    self.msg("FOLLOW", if self.s.follow { "ON" } else { "OFF" });
                    self.changed();
                }
            }
            ("volume", _) => self.toggle_quick(Quick::Volume),
            ("swing", _) => self.toggle_quick(Quick::Swing),
            ("tempo", _) => self.toggle_quick(Quick::Tempo),
            ("left", _) if self.editing_step() => self.step_param = self.step_param.saturating_sub(1),
            ("right", _) if self.editing_step() => self.step_param = (self.step_param + 1).min(3),
            ("left", _) => self.page = self.page.saturating_sub(1),
            ("right", _) => self.page = (self.page + 1).min(self.pages().len().saturating_sub(1)),
            ("pitch", _) => self.set_strip(cfg, StripFn::Pitch, fx),
            ("mod", _) => self.set_strip(cfg, StripFn::Mod, fx),
            ("perform", _) => self.set_strip(cfg, StripFn::Perform, fx),
            ("notes", _) => self.set_strip(cfg, StripFn::Notes, fx),
            ("plugin", _) => {
                let bank = if self.shift { 1 } else { 0 };
                self.control = if self.control == Some(bank) { None } else { Some(bank) };
                self.page = 0;
                self.msg(if bank == 0 { "CONTROL" } else { "MACRO" }, if self.control.is_some() { "ENCODER SENDS CC" } else { "OFF" });
            }
            ("lock", _) => {
                if self.shift {
                    self.lock = None;
                    self.msg("LOCK", "SNAPSHOT CLEARED");
                } else if let Some(snap) = self.lock.clone() {
                    self.recall(cfg, &snap, fx);
                    self.msg("LOCK", "SNAPSHOT RECALLED");
                } else {
                    self.lock = Some(LockSnap { controls: self.s.controls, strip_vals: self.strip_vals, volume: self.s.volume });
                    self.msg("LOCK", "SNAPSHOT STORED");
                }
            }
            _ => return false,
        }
        true
    }

    fn recall(&mut self, cfg: &Config, snap: &LockSnap, fx: &mut Vec<Effect>) {
        let ch = self.control_ch(cfg);
        for (bank, ccs) in [(0, cfg.control.ccs), (1, cfg.control.macro_ccs)] {
            for (k, cc) in ccs.iter().enumerate() {
                if snap.controls[bank][k] != self.s.controls[bank][k] {
                    fx.push(Effect::Midi(vec![0xB0 | ch, *cc, snap.controls[bank][k]]));
                }
            }
        }
        let cur = self.current_ch(cfg);
        fx.push(Effect::Midi(vec![0xB0 | cur, cfg.strip.mod_cc, snap.strip_vals[0]]));
        fx.push(Effect::Midi(vec![0xB0 | cur, cfg.strip.perform_cc, snap.strip_vals[1]]));
        fx.push(Effect::Midi(vec![0xB0 | cur, 7, snap.volume]));
        self.s.controls = snap.controls;
        self.strip_vals = snap.strip_vals;
        self.s.volume = snap.volume;
        self.changed();
    }

    fn release_live(&mut self, fx: &mut Vec<Effect>) {
        for i in 0..16 {
            if let Hold::Notes(v) = std::mem::take(&mut self.holds[i]) {
                for &(_, _, ch, n) in &v {
                    self.raw_off(ch, n, fx);
                }
            }
        }
    }

    fn latch_button(&mut self, f: PadFn, down: bool, now: Instant) {
        if down {
            if self.latch.as_ref().is_some_and(|l| l.f == f && l.latched) {
                self.latch = None;
            } else {
                self.latch = Some(Latch { f, since: now, used: false, latched: false });
                self.dup_src = None;
            }
            self.page = 0;
        } else if let Some(l) = self.latch.as_mut() {
            if l.f == f && !l.latched {
                if l.used || now.duration_since(l.since) > LATCH_HOLD {
                    self.latch = None;
                    self.page = 0;
                } else {
                    l.latched = true;
                }
            }
        }
    }

    fn double_pattern(&mut self) {
        let len = self.length();
        if len * 2 > MAX_LENGTH {
            self.msg("DOUBLE", "ALREADY 8 BARS");
            return;
        }
        self.checkpoint();
        let p = self.s.current_mut();
        let copies: Vec<Event> = p.events.iter().map(|e| Event { tick: e.tick + len, ..e.clone() }).collect();
        let autos: Vec<AutoEvent> = p.auto.iter().map(|a| AutoEvent { tick: a.tick + len, ..a.clone() }).collect();
        p.events.extend(copies);
        p.auto.extend(autos);
        p.length = len * 2;
        self.msg("DOUBLE", format!("{} BARS", len * 2 / BAR));
        self.changed();
    }

    fn is_pitched_mode(&self) -> bool {
        matches!(self.s.mode, PadMode::Keyboard | PadMode::Chords)
    }

    fn set_mode(&mut self, m: PadMode) {
        self.step_sel = None;
        self.s.mode = m;
        if m != PadMode::Pad {
            self.s.sixteen_vel = false;
        }
        self.page = 0;
        self.quick = None;
        self.control = None;
        self.changed();
    }

    fn toggle_quick(&mut self, q: Quick) {
        self.quick = if self.quick == Some(q) { None } else { Some(q) };
    }

    fn set_strip(&mut self, cfg: &Config, f: StripFn, fx: &mut Vec<Effect>) {
        let new = if self.s.strip == f { StripFn::Off } else { f };
        if self.s.strip == StripFn::Pitch && self.bend_active {
            fx.push(Effect::Midi(vec![0xE0 | self.current_ch(cfg), 0x00, 0x40]));
            self.bend_active = false;
        }
        self.s.strip = new;
        self.changed();
    }

    // ---- strip ------------------------------------------------------------------
    pub fn strip(&mut self, cfg: &Config, pos: u16, fx: &mut Vec<Effect>) {
        let ch = self.current_ch(cfg);
        let unit = |pos: u16| (pos.saturating_sub(1) as u32 * 127 / (STRIP_MAX as u32 - 1)) as u8;
        if let Some(r) = self.rec_down.as_mut() {
            r.1 = true;
        }
        match self.s.strip {
            StripFn::Off => {}
            StripFn::Pitch => {
                let v: u16 = if pos == 0 { 8192 } else { ((pos - 1) as u32 * 16383 / (STRIP_MAX as u32 - 1)) as u16 };
                fx.push(Effect::Midi(vec![0xE0 | ch, (v & 0x7F) as u8, (v >> 7) as u8]));
                self.bend_active = pos != 0;
                self.record_auto(ch, AUTO_BEND, v);
            }
            StripFn::Mod | StripFn::Perform => {
                if pos > 0 {
                    let (k, cc) = if self.s.strip == StripFn::Mod { (0, cfg.strip.mod_cc) } else { (1, cfg.strip.perform_cc) };
                    let v = unit(pos);
                    self.strip_vals[k] = v;
                    fx.push(Effect::Midi(vec![0xB0 | ch, cc.min(127), v]));
                    self.record_auto(ch, cc.min(127), v as u16);
                }
            }
            StripFn::Notes => {
                if pos == 0 {
                    if let Some((_, c, n)) = self.strum.take() {
                        self.raw_off(c, n, fx);
                    }
                    return;
                }
                let notes = self.strum_notes();
                if notes.is_empty() {
                    return;
                }
                let idx = ((pos - 1) as usize * notes.len() / STRIP_MAX as usize).min(notes.len() - 1);
                if self.strum.map(|(i, _, _)| i) == Some(idx) {
                    return;
                }
                if let Some((_, c, n)) = self.strum.take() {
                    self.raw_off(c, n, fx);
                }
                let (sound, note) = notes[idx];
                let vel = self.velocity(100);
                let (_, _, c, n) = self.live_on(cfg, sound, note, vel, fx);
                self.record_off(sound, note);
                self.strum = Some((idx, c, n));
            }
        }
    }

    fn strum_notes(&mut self) -> Vec<(u8, Option<u8>)> {
        let held: Vec<usize> = (0..16).filter(|&i| matches!(self.holds[i], Hold::Notes(_) | Hold::Repeat(_))).collect();
        let pads: Vec<usize> = if held.is_empty() { (0..16).collect() } else { held };
        let mut v = vec![];
        if self.s.mode == PadMode::Chords && !self.last_chord.is_empty() && pads.len() == 16 {
            let sel = self.sel();
            let chord = self.last_chord.clone();
            for oct in 0..3u8 {
                v.extend(chord.iter().filter_map(|&n| n.checked_add(oct * 12).filter(|n| *n <= 127)).map(|n| (sel, Some(n))));
            }
            return v;
        }
        for i in pads {
            for n in self.pad_notes(i) {
                if !v.contains(&n) {
                    v.push(n);
                }
            }
        }
        v
    }

    // ---- encoder ----------------------------------------------------------------
    pub fn encoder(&mut self, cfg: &Config, delta: i8, fx: &mut Vec<Effect>) {
        let d = delta as i32;
        if let Some(r) = self.rec_down.as_mut() {
            r.1 = true;
            self.edit_param(Param::Length, d);
            let b = self.length() / BAR;
            self.msg(format!("{b} BAR{}", if b == 1 { "" } else { "S" }), "PATTERN LENGTH");
            self.changed();
            return;
        }
        let held_steps: Vec<u32> = self.holds.iter().filter_map(|h| if let Hold::Step(t) = h { Some(*t) } else { None }).collect();
        let step_targets = if !held_steps.is_empty() {
            held_steps
        } else if self.editing_step() && self.quick.is_none() && !self.repeat_held && !self.erase {
            vec![self.step_sel.unwrap_or(0)]
        } else {
            vec![]
        };
        if !step_targets.is_empty() {
            let grid = self.grid();
            let kind = match self.quick {
                Some(Quick::Volume) => Param::EvVel,
                Some(Quick::Swing) => Param::EvPos,
                Some(Quick::Tempo) => Param::EvTune,
                None => STEP_PARAMS[self.step_param.min(3)],
            };
            let sel = self.sel();
            let base = self.pad_note(cfg, sel);
            self.edit_events(&move |e: &Event| e.sound == sel && step_targets.iter().any(|&t| e.tick >= t && e.tick < t + grid), kind, d, base);
            return;
        }
        if self.repeat_held {
            if self.shift && self.is_pitched_mode() {
                self.edit_param(Param::Arp, d);
                self.msg(self.s.arp_type.short(), "ARP TYPE");
            } else {
                self.edit_param(Param::Rate, d);
                self.msg(RATES[self.s.repeat_rate].name, if self.is_pitched_mode() { "ARP RATE" } else { "REPEAT RATE" });
            }
            self.changed();
            return;
        }
        if self.erase {
            // ERASE + encoder: erase automation (of the control on screen, or all).
            self.checkpoint();
            let ch = self.control_ch(cfg);
            let target = self.control.map(|b| if b == 0 { cfg.control.ccs[self.page.min(7)] } else { cfg.control.macro_ccs[self.page.min(7)] });
            self.s.current_mut().auto.retain(|a| match target {
                Some(cc) => !(a.cc == cc && a.ch == ch),
                None => false,
            });
            self.msg("ERASED", if target.is_some() { "AUTOMATION (THIS CC)" } else { "ALL AUTOMATION" });
            self.changed();
            return;
        }
        if let Some(q) = self.quick {
            match q {
                Quick::Tempo => {
                    let step = if self.shift { 0.1 } else { 1.0 };
                    self.s.bpm = (((self.s.bpm + d as f32 * step) * 10.0).round() / 10.0).clamp(20.0, 300.0);
                }
                Quick::Swing => self.s.swing = (self.s.swing as i32 + d).clamp(0, 100) as u8,
                Quick::Volume => {
                    self.s.volume = (self.s.volume as i32 + d * if self.shift { 1 } else { 2 }).clamp(0, 127) as u8;
                    let ch = self.current_ch(cfg);
                    fx.push(Effect::Midi(vec![0xB0 | ch, 7, self.s.volume]));
                    self.record_auto(ch, 7, self.s.volume as u16);
                }
            }
            self.changed();
            return;
        }
        if let Some(p) = self.focus {
            self.edit_param(p, d);
            let (v, l) = self.param_text(p);
            self.msg(v, l);
            self.changed();
            return;
        }
        let pages = self.pages();
        let Some(&p) = pages.get(self.page.min(pages.len().saturating_sub(1))) else { return };
        if let Param::Control(k) = p {
            let bank = self.control.unwrap_or(0);
            let v = (self.s.controls[bank][k] as i32 + d * if self.shift { 1 } else { 2 }).clamp(0, 127) as u8;
            self.s.controls[bank][k] = v;
            let cc = if bank == 0 { cfg.control.ccs[k] } else { cfg.control.macro_ccs[k] };
            let ch = self.control_ch(cfg);
            fx.push(Effect::Midi(vec![0xB0 | ch, cc, v]));
            self.record_auto(ch, cc, v as u16);
            self.changed();
            return;
        }
        if matches!(p, Param::EvPos | Param::EvTune | Param::EvVel | Param::EvLen) {
            let sel = self.sel();
            let base = self.pad_note(cfg, sel);
            self.edit_events(&move |e: &Event| e.sound == sel, p, d, base);
            return;
        }
        self.edit_param(p, d);
        self.changed();
    }

    fn edit_events(&mut self, filter: &dyn Fn(&Event) -> bool, kind: Param, d: i32, base: u8) {
        let grid = self.grid() as i32;
        let len = self.length() as i32;
        let fine = self.shift;
        let mut shown = String::new();
        let mut count = 0;
        for e in self.s.current_mut().events.iter_mut().filter(|e| filter(e)) {
            count += 1;
            match kind {
                Param::EvPos => {
                    let step = if fine { 1 } else { (grid / 8).max(1) };
                    e.tick = (e.tick as i32 + d * step).rem_euclid(len) as u32;
                    shown = format!("{:+}", e.tick as i32 % grid);
                }
                Param::EvTune => {
                    let n = (e.note.unwrap_or(base) as i32 + d).clamp(0, 127) as u8;
                    e.note = Some(n);
                    shown = note_name(n);
                }
                Param::EvLen => {
                    let step = if fine { 1 } else { (grid / 4).max(1) };
                    e.len = (e.len as i32 + d * step).clamp(1, len) as u32;
                    shown = Self::len_text(e.len, grid as u32);
                }
                _ => {
                    e.vel = (e.vel as i32 + d * 2).clamp(1, 127) as u8;
                    shown = e.vel.to_string();
                }
            }
        }
        let label = match kind {
            Param::EvPos => "POSITION",
            Param::EvTune => "TUNE",
            Param::EvLen => "LENGTH",
            _ => "VELOCITY",
        };
        if count > 0 {
            self.msg(shown, format!("{label} ({count} NOTES)"));
            self.changed();
        } else {
            self.msg("NO NOTES", label);
        }
    }

    /// A step is selected in Step mode and still exists.
    fn editing_step(&self) -> bool {
        let Some(t) = self.step_sel else { return false };
        if self.s.mode != PadMode::Step || self.control.is_some() || self.latch.is_some() {
            return false;
        }
        let grid = self.grid();
        let sel = self.sel();
        self.s.current().events.iter().any(|e| e.sound == sel && e.tick >= t && e.tick < t + grid)
    }

    fn len_text(len: u32, grid: u32) -> String {
        if len % grid == 0 {
            let n = len / grid;
            format!("{n} STEP{}", if n == 1 { "" } else { "S" })
        } else {
            format!("{:.2} STEPS", len as f32 / grid as f32)
        }
    }

    /// Screen text for the selected step: (value, "< STEP n PARAM >").
    fn step_text(&self) -> (String, String) {
        let t = self.step_sel.unwrap_or(0);
        let grid = self.grid();
        let sel = self.sel();
        let e = self.s.current().events.iter().find(|e| e.sound == sel && e.tick >= t && e.tick < t + grid);
        let Some(e) = e else { return (String::new(), String::new()) };
        let k = self.step_param.min(3);
        let (v, name) = match k {
            0 => {
                // Pad note without config here: show the stored note, or "PAD" for the sound's own note.
                (note_name(e.note.unwrap_or(self.pad_notes_cache[sel as usize & 15])), "NOTE")
            }
            1 => (e.vel.to_string(), "VELOCITY"),
            2 => (format!("{:+}", e.tick as i32 - t as i32), "POSITION"),
            _ => (Self::len_text(e.len, grid), "LENGTH"),
        };
        let label = format!("{}STEP {} {name}{}", if k > 0 { "< " } else { "" }, t / grid + 1, if k < 3 { " >" } else { "" });
        (v, label)
    }

    fn pages(&self) -> Vec<Param> {
        use Param::*;
        if self.control.is_some() {
            return (0..8).map(Control).collect();
        }
        match self.latch.as_ref().map(|l| l.f) {
            Some(PadFn::Events) => return vec![EvPos, EvTune, EvVel, EvLen],
            Some(PadFn::Variation) => return vec![Humanize, Random],
            _ => {}
        }
        match self.s.mode {
            PadMode::Pad => vec![Transpose, FixedVel],
            PadMode::Keyboard => vec![Root, Scale, FixedVel, Rate, Arp],
            PadMode::Chords => {
                if self.s.chord_mode == crate::music::ChordMode::Harmonizer {
                    vec![Root, Scale, ChordMode, ChordType, Position, FixedVel, Rate, Arp]
                } else {
                    vec![Root, ChordMode, ChordType, Position, FixedVel, Rate, Arp]
                }
            }
            PadMode::Step => vec![Page, Length, Grid, StepEdit, FixedVel],
        }
    }

    fn edit_param(&mut self, p: Param, d: i32) {
        let shift = self.shift;
        let s = &mut self.s;
        match p {
            Param::Transpose => s.pad_transpose = (s.pad_transpose as i32 + d * if shift { 12 } else { 1 }).clamp(-48, 48) as i8,
            Param::FixedVel => s.fixed_velocity = (s.fixed_velocity as i32 + d * if shift { 1 } else { 4 }).clamp(1, 127) as u8,
            Param::Root => s.root = (s.root as i32 + d * if shift { 12 } else { 1 }).clamp(0, 115) as u8,
            Param::Scale => {
                s.scale = (s.scale as i32 + d).rem_euclid(SCALES.len() as i32) as usize;
                s.chord_type = s.chord_type.min(chord_type_count(s.scale) - 1);
            }
            Param::ChordMode => {
                s.chord_mode = if s.chord_mode == ChordMode::Harmonizer { ChordMode::ChordSet } else { ChordMode::Harmonizer };
                self.page = self.page.min(self.pages().len() - 1);
            }
            Param::ChordType => {
                if s.chord_mode == ChordMode::Harmonizer {
                    s.chord_type = (s.chord_type as i32 + d).rem_euclid(chord_type_count(s.scale) as i32) as usize;
                } else {
                    s.chord_set = (s.chord_set as i32 + d).rem_euclid(CHORD_SETS.len() as i32) as usize;
                }
            }
            Param::Position => {
                let cur = if s.chord_auto { 9 } else { s.chord_position as i32 + 4 };
                let next = (cur + d).clamp(0, 9);
                s.chord_auto = next == 9;
                if next < 9 {
                    s.chord_position = (next - 4) as i8;
                }
            }
            Param::Page => {
                let pages = (s.current().length / GRIDS[s.step_grid].ticks).div_ceil(16).max(1);
                s.step_page = (s.step_page as i32 + d).clamp(0, pages as i32 - 1) as u8;
            }
            Param::Length => {
                let bars = (s.current().length / BAR) as i32;
                let new = (bars + d).clamp(1, (MAX_LENGTH / BAR) as i32) as u32 * BAR;
                if new != s.current().length {
                    self.checkpoint();
                    let p = self.s.current_mut();
                    p.length = new;
                    p.events.retain(|e| e.tick < new);
                    p.auto.retain(|a| a.tick < new);
                    let pages = (new / GRIDS[self.s.step_grid].ticks).div_ceil(16).max(1);
                    self.s.step_page = self.s.step_page.min(pages as u8 - 1);
                }
            }
            Param::Grid => {
                s.step_grid = (s.step_grid as i32 + d).clamp(0, GRIDS.len() as i32 - 1) as usize;
                s.step_page = 0;
            }
            Param::Rate => s.repeat_rate = (s.repeat_rate as i32 + d).clamp(0, RATES.len() as i32 - 1) as usize,
            Param::Arp => {
                let i = ARP_TYPES.iter().position(|a| *a == s.arp_type).unwrap_or(0) as i32;
                s.arp_type = ARP_TYPES[(i + d).rem_euclid(ARP_TYPES.len() as i32) as usize];
            }
            Param::StepEdit => {
                s.step_edit = d > 0;
                if !s.step_edit {
                    self.step_sel = None;
                }
            }
            Param::Humanize => s.humanize = (s.humanize as i32 + d * 2).clamp(0, 100) as u8,
            Param::Random => s.random = (s.random as i32 + d * 2).clamp(0, 100) as u8,
            Param::Control(_) | Param::EvPos | Param::EvTune | Param::EvVel | Param::EvLen => {}
        }
    }

    fn param_text(&self, p: Param) -> (String, String) {
        let s = &self.s;
        match p {
            Param::Transpose => (format!("{:+}", s.pad_transpose), "PAD TRANSPOSE".into()),
            Param::StepEdit => (if s.step_edit { "ON" } else { "OFF" }.into(), "STEP NOTE EDIT".into()),
            Param::FixedVel => (s.fixed_velocity.to_string(), format!("FIXED VEL {}", if s.fixed_vel { "ON" } else { "OFF" })),
            Param::Root => (note_name(s.root), "ROOT NOTE".into()),
            Param::Scale => (SCALES[s.scale].short.into(), "SCALE".into()),
            Param::ChordMode => (if s.chord_mode == ChordMode::Harmonizer { "HARMONIZER" } else { "CHORD SET" }.into(), "CHORD MODE".into()),
            Param::ChordType => {
                if s.chord_mode == ChordMode::Harmonizer {
                    (chord_type_name(s.scale, s.chord_type).into(), "CHORD TYPE".into())
                } else {
                    (CHORD_SETS[s.chord_set].short.into(), "CHORD SET".into())
                }
            }
            Param::Position => (
                if s.chord_auto { "AUTO".into() } else if s.chord_position == 0 { "ROOT".into() } else { format!("{:+}", s.chord_position) },
                "POSITION".into(),
            ),
            Param::Page => {
                let a = s.step_page as u32 * 16 + 1;
                let total = s.current().length / GRIDS[s.step_grid].ticks;
                (format!("{a}-{}", (a + 15).min(total)), format!("STEPS OF {total}"))
            }
            Param::Length => {
                let b = s.current().length / BAR;
                (format!("{b} BAR{}", if b == 1 { "" } else { "S" }), "PATTERN LENGTH".into())
            }
            Param::Grid => (GRIDS[s.step_grid].name.into(), "STEP GRID".into()),
            Param::Rate => (RATES[s.repeat_rate].name.into(), "REPEAT / ARP RATE".into()),
            Param::Arp => (s.arp_type.short().into(), "ARP TYPE".into()),
            Param::Control(k) => {
                let bank = self.control.unwrap_or(0);
                (s.controls[bank][k].to_string(), format!("{} {}", if bank == 0 { "PARAM" } else { "MACRO" }, k + 1))
            }
            Param::EvPos => ("TURN".into(), "MOVE NOTES".into()),
            Param::EvTune => ("TURN".into(), "TUNE NOTES".into()),
            Param::EvVel => ("TURN".into(), "NOTE VELOCITY".into()),
            Param::EvLen => ("TURN".into(), "NOTE LENGTH".into()),
            Param::Humanize => (format!("{}%", s.humanize), "HUMANIZE: TAP PAD".into()),
            Param::Random => (format!("{}%", s.random), "RANDOM: TAP PAD".into()),
        }
    }

    // ---- UI commands --------------------------------------------------------------
    pub fn command(&mut self, cfg: &Config, c: PerformCmd) -> Vec<Effect> {
        let mut fx = vec![];
        let s = &mut self.s;
        match c {
            PerformCmd::SetMode(m) => self.set_mode(m),
            PerformCmd::SetRoot(v) => s.root = v.min(115),
            PerformCmd::SetScale(v) => {
                s.scale = v.min(SCALES.len() - 1);
                s.chord_type = s.chord_type.min(chord_type_count(s.scale) - 1);
            }
            PerformCmd::SetChordMode(m) => s.chord_mode = m,
            PerformCmd::SetChordType(v) => s.chord_type = v.min(chord_type_count(s.scale) - 1),
            PerformCmd::SetChordSet(v) => s.chord_set = v.min(CHORD_SETS.len() - 1),
            PerformCmd::SetPosition(v) => s.chord_position = v.clamp(-4, 4),
            PerformCmd::SetChordAuto(v) => s.chord_auto = v,
            PerformCmd::SetBpm(v) => s.bpm = if v.is_finite() { v.clamp(20.0, 300.0) } else { 120.0 },
            PerformCmd::SetSwing(v) => s.swing = v.min(100),
            PerformCmd::SetFixedVel(v) => s.fixed_vel = v,
            PerformCmd::SetFixedVelocity(v) => s.fixed_velocity = v.clamp(1, 127),
            PerformCmd::SetRepeatRate(v) => s.repeat_rate = v.min(RATES.len() - 1),
            PerformCmd::SetArpType(v) => s.arp_type = v,
            PerformCmd::SetStrip(f) => {
                if s.strip != f {
                    self.set_strip(cfg, f, &mut fx);
                }
            }
            PerformCmd::SetMetronome(v) => s.metronome = v,
            PerformCmd::SetFollow(v) => s.follow = v,
            PerformCmd::SetStepEdit(v) => {
                s.step_edit = v;
                if !v {
                    self.step_sel = None;
                }
            }
            PerformCmd::SetGrid(v) => {
                s.step_grid = v.min(GRIDS.len() - 1);
                s.step_page = 0;
            }
            PerformCmd::SetLength(bars) => {
                let new = bars.clamp(1, MAX_LENGTH / BAR) * BAR;
                self.checkpoint();
                let p = self.s.current_mut();
                p.length = new;
                p.events.retain(|e| e.tick < new);
                p.auto.retain(|a| a.tick < new);
                self.s.step_page = 0;
            }
            PerformCmd::SetTranspose(v) => s.pad_transpose = v.clamp(-48, 48),
            PerformCmd::SetHumanize(v) => s.humanize = v.min(100),
            PerformCmd::SetRandom(v) => s.random = v.min(100),
            PerformCmd::SetControl { bank, index, value } => {
                if bank < 2 && index < 8 {
                    let v = value.min(127);
                    s.controls[bank][index] = v;
                    let cc = if bank == 0 { cfg.control.ccs[index] } else { cfg.control.macro_ccs[index] };
                    fx.push(Effect::Midi(vec![0xB0 | self.control_ch(cfg), cc, v]));
                }
            }
            PerformCmd::SetGroupChannels { group, channel, keys_channel } => {
                if let Some(g) = s.groups.get_mut(group) {
                    g.channel = channel.clamp(1, 16);
                    g.keys_channel = keys_channel.clamp(1, 16);
                }
            }
            PerformCmd::SelectSound(v) => s.gm().selected_sound = v.min(15),
            PerformCmd::SelectPattern(v) => {
                self.close_recording();
                self.s.gm().pattern = v.min(PATTERN_SLOTS - 1);
                self.s.scene = None;
            }
            PerformCmd::SelectGroup(v) => {
                self.close_recording();
                self.s.group = v.min(GROUPS - 1);
            }
            PerformCmd::SelectScene(i) => {
                if i < SCENE_SLOTS {
                    self.scene_pad(i);
                }
            }
            PerformCmd::ClearScene(i) => {
                if i < SCENE_SLOTS {
                    self.s.scenes[i] = None;
                    if self.s.scene == Some(i) {
                        self.s.scene = None;
                    }
                }
            }
            PerformCmd::ToggleStep { sound, step } => {
                let tick = step * self.grid();
                if tick < self.length() && sound < 16 {
                    let v = self.velocity(100);
                    self.toggle_step(sound, tick, v);
                }
            }
            PerformCmd::ToggleMute(i) => {
                if let Some(m) = s.gm().mutes.get_mut(i as usize) {
                    *m = !*m;
                }
            }
            PerformCmd::ToggleSolo(i) => {
                if let Some(m) = s.gm().solos.get_mut(i as usize) {
                    *m = !*m;
                }
            }
            PerformCmd::ToggleGroupMute(g) => {
                if let Some(x) = s.groups.get_mut(g) {
                    x.muted = !x.muted;
                }
            }
            PerformCmd::ToggleGroupSolo(g) => {
                if let Some(x) = s.groups.get_mut(g) {
                    x.soloed = !x.soloed;
                }
            }
            PerformCmd::Play => self.play_toggle(cfg, &mut fx),
            PerformCmd::Stop => self.stop(cfg, true, &mut fx),
            PerformCmd::Record => self.rec_press(cfg, false, &mut fx),
            PerformCmd::Restart => self.restart(cfg, &mut fx),
            PerformCmd::ClearPattern => {
                self.checkpoint();
                let p = self.s.current_mut();
                p.events.clear();
                p.auto.clear();
            }
            PerformCmd::ClearAuto => {
                self.checkpoint();
                self.s.current_mut().auto.clear();
            }
            PerformCmd::Undo => self.do_undo(),
            PerformCmd::Redo => self.do_redo(),
        }
        self.changed();
        fx
    }

    // ---- release / view -----------------------------------------------------------
    pub fn release_all(&mut self, cfg: &Config) -> Vec<Effect> {
        let mut fx = vec![];
        for i in 0..16 {
            self.pad_up(i, &mut fx);
        }
        if let Some((_, c, n)) = self.strum.take() {
            fx.push(Effect::Midi(vec![0x80 | c, n, 0]));
        }
        if self.bend_active {
            fx.push(Effect::Midi(vec![0xE0 | self.current_ch(cfg), 0x00, 0x40]));
            self.bend_active = false;
        }
        self.stop(cfg, false, &mut fx);
        self.repeat_held = false;
        self.erase = false;
        self.dup_held = false;
        self.group_held = false;
        self.auto_held = false;
        self.rec_down = None;
        self.shift = false;
        self.latch = None;
        fx
    }

    pub fn view(&self) -> PerformView {
        let pos = self.rel_pos().map(|p| p as u32);
        PerformView {
            playing: self.running,
            recording: self.recording,
            count_in: self.count_in,
            position: pos,
            step: pos.map(|p| p / self.grid()),
            pad_fn: self.latch.as_ref().map(|l| l.f),
            quick: self.quick,
            note_repeat: self.repeat_on(),
            erase: self.erase,
            group_held: self.group_held,
            control: self.control,
            lock: self.lock.is_some(),
            midi_mode: self.midi_mode,
            screen: self.display().pages.to_vec(),
            pad_labels: (0..16).map(|i| self.pad_label(i)).collect(),
        }
    }

    /// Note name pad `i` plays in the current mode (chords: the chord root).
    fn pad_label(&self, i: usize) -> String {
        let s = &self.s;
        let n = match s.mode {
            PadMode::Pad | PadMode::Step => Some(self.pad_notes_cache[if s.sixteen_vel { self.sel() as usize & 15 } else { i }]),
            PadMode::Keyboard => scale_note(s.root, s.scale, i),
            PadMode::Chords => chord_notes(s.root, s.scale, s.chord_mode, s.chord_type, s.chord_set, i).first().copied(),
        };
        n.map(note_name).unwrap_or_default()
    }

    // ---- LEDs ---------------------------------------------------------------------
    /// LED value for a button bound to its Maschine function.
    pub fn button_led(&self, cfg: &Config, name: &str, pressed: bool) -> u8 {
        let l = &cfg.leds;
        let (on, dim) = (l.button_on, l.button_bound);
        let lit = |b: bool| if b || pressed { on } else { dim };
        if self.midi_mode {
            return if name == "maschine" { on } else { lit(false) };
        }
        match name {
            "pad_mode" => lit(self.s.mode == PadMode::Pad),
            "keyboard" => lit(self.s.mode == PadMode::Keyboard),
            "chords" => lit(self.s.mode == PadMode::Chords),
            "step" => lit(self.s.mode == PadMode::Step),
            "fixed_vel" => lit(self.s.fixed_vel || self.s.sixteen_vel),
            "note_repeat" => lit(self.repeat_on()),
            "play" => lit(self.running && !self.count_in),
            "rec" => {
                if self.count_in {
                    if (self.abs as u64 / (PPQN as u64 / 2)) % 2 == 0 { on } else { dim }
                } else {
                    lit(self.recording)
                }
            }
            "erase" => lit(self.erase),
            "follow" => lit(self.s.follow),
            "tap" => {
                // Blinks on the beat only while the metronome is on.
                if !self.s.metronome {
                    return lit(false);
                }
                let beat = if self.running { (self.abs - self.start_abs as f64).rem_euclid(PPQN as f64) } else { self.abs % PPQN as f64 };
                if beat < (PPQN / 8) as f64 { on } else { dim }
            }
            "volume" => lit(self.quick == Some(Quick::Volume)),
            "swing" => lit(self.quick == Some(Quick::Swing)),
            "tempo" => lit(self.quick == Some(Quick::Tempo)),
            "left" => {
                if self.page > 0 { dim } else { l.button_off }
            }
            "right" => {
                if self.page + 1 < self.pages().len() { dim } else { l.button_off }
            }
            "pitch" => lit(self.s.strip == StripFn::Pitch),
            "mod" => lit(self.s.strip == StripFn::Mod),
            "perform" => lit(self.s.strip == StripFn::Perform),
            "notes" => lit(self.s.strip == StripFn::Notes),
            "select" => lit(self.latch_is(PadFn::Select)),
            "mute" => lit(self.latch_is(PadFn::Mute)),
            "solo" => lit(self.latch_is(PadFn::Solo)),
            "pattern" => lit(self.latch_is(PadFn::Pattern)),
            "scene" => lit(self.latch_is(PadFn::Scene)),
            "duplicate" => lit(self.latch_is(PadFn::Duplicate) || self.dup_held),
            "events" => lit(self.latch_is(PadFn::Events)),
            "variation" => lit(self.latch_is(PadFn::Variation)),
            "group" => lit(self.group_held),
            "plugin" => lit(self.control.is_some()),
            "auto" => lit(self.auto_held || !self.s.current().auto.is_empty()),
            "lock" => lit(self.lock.is_some()),
            _ => lit(false),
        }
    }

    fn flashing_sound(&self, s: usize, now: Instant) -> bool {
        self.flash_sound[s].is_some_and(|t| now.duration_since(t) < FLASH)
    }

    fn flashing_note(&self, n: u8, now: Instant) -> bool {
        self.flash_note.iter().any(|(m, t)| *m == n && now.duration_since(*t) < FLASH)
    }

    /// Pad LED value for a colour index and level (protocol.md 3.2:
    /// value = colour * 4 + brightness).
    fn pv(cfg: &Config, colour: u8, lv: Lv) -> u8 {
        let b = &cfg.leds.pad_brightness;
        let step = match lv {
            Lv::Off => return cfg.leds.pad_idle,
            Lv::Dim => b[0],
            Lv::Mid => b[1],
            Lv::Bright => b[2],
        };
        // Colour 0 brightness 0 is value 0, which is off; keep dim white visible.
        let step = if colour == 0 { step.max(1) } else { step };
        colour.min(MAX_COLOUR) * 4 + step.min(3)
    }

    /// Colour for an octave offset: green at 0, warmer up to red at +3,
    /// cooler down to violet at -3.
    fn octave_colour(oct: i32) -> u8 {
        match oct.clamp(-3, 3) {
            -3 => C_VIOLET,
            -2 => C_BLUE,
            -1 => C_CYAN,
            0 => C_GREEN,
            1 => C_YELLOW,
            2 => C_ORANGE,
            _ => C_RED,
        }
    }

    /// Pad LEDs by pad number - 1 (0 = pad 1).
    pub fn pad_leds(&self, cfg: &Config) -> [u8; 16] {
        let now = Instant::now();
        let held = |i: usize| !matches!(self.holds[i], Hold::None | Hold::Consumed);
        let g = self.s.g();
        let pat = g.current();
        let gc = cfg.leds.group_colours[self.s.group.min(7)];
        let mut px = [(0u8, Lv::Off); 16];

        if self.midi_mode {
            for (i, p) in px.iter_mut().enumerate() {
                *p = (C_WHITE, if held(i) { Lv::Bright } else { Lv::Dim });
            }
        } else if self.shift {
            // Colour-coded like the printed labels: history, quantize, nudge, edit, pitch.
            for (i, p) in px.iter_mut().enumerate() {
                let c = match i {
                    0..=3 => C_BLUE,
                    4 | 5 => C_YELLOW,
                    6 | 7 => C_CYAN,
                    8..=11 => C_ORANGE,
                    _ => self.pitch_colour(),
                };
                *p = (c, if self.flashing_sound(i, now) || held(i) { Lv::Bright } else { Lv::Mid });
            }
        } else if self.group_held {
            let mute_view = self.latch_is(PadFn::Mute) || self.latch_is(PadFn::Solo);
            for gi in 0..GROUPS {
                let grp = &self.s.groups[gi];
                let c = cfg.leds.group_colours[gi];
                px[8 + gi] = (
                    c,
                    if mute_view {
                        if grp.muted { Lv::Dim } else if grp.soloed { Lv::Bright } else { Lv::Mid }
                    } else if gi == self.s.group {
                        Lv::Bright
                    } else if grp.has_content() {
                        Lv::Mid
                    } else {
                        Lv::Dim
                    },
                );
            }
        } else if let Some(f) = self.latch.as_ref().map(|x| x.f) {
            for (i, p) in px.iter_mut().enumerate() {
                *p = match f {
                    PadFn::Pattern => {
                        if i == g.pattern {
                            (gc, Lv::Bright)
                        } else if g.patterns[i].is_empty() {
                            (gc, Lv::Off)
                        } else {
                            (gc, Lv::Dim)
                        }
                    }
                    PadFn::Scene => {
                        if self.s.scene == Some(i) {
                            (C_WHITE, Lv::Bright)
                        } else if self.s.scenes[i].is_some() {
                            (C_WHITE, Lv::Dim)
                        } else {
                            (C_WHITE, Lv::Off)
                        }
                    }
                    PadFn::Mute => {
                        if self.flashing_sound(i, now) {
                            (gc, Lv::Bright)
                        } else if g.mutes[i] {
                            (gc, Lv::Dim)
                        } else {
                            (gc, Lv::Mid)
                        }
                    }
                    PadFn::Solo => {
                        let any = g.solos.iter().any(|x| *x);
                        (gc, if g.solos[i] { Lv::Bright } else if any { Lv::Dim } else { Lv::Mid })
                    }
                    _ => {
                        let has = pat.events.iter().any(|e| e.sound == i as u8);
                        let sel = i as u8 == g.selected_sound || self.dup_src == Some(i as u8);
                        (gc, if sel { Lv::Bright } else if has { Lv::Mid } else { Lv::Dim })
                    }
                };
            }
        } else {
            match self.s.mode {
                PadMode::Pad => {
                    let c = if self.s.pad_transpose != 0 { self.pitch_colour() } else { gc };
                    for (i, p) in px.iter_mut().enumerate() {
                        *p = if self.s.sixteen_vel {
                            (c, [Lv::Dim, Lv::Dim, Lv::Mid, Lv::Bright][i / 4])
                        } else if held(i) || self.flashing_sound(i, now) {
                            (c, Lv::Bright)
                        } else if i as u8 == g.selected_sound {
                            // Only the selected sound stays lit; sounds with notes
                            // light when the sequencer plays them (flashing_sound).
                            (c, Lv::Mid)
                        } else {
                            (c, Lv::Off)
                        };
                    }
                }
                PadMode::Keyboard => {
                    let c = self.pitch_colour();
                    for (i, p) in px.iter_mut().enumerate() {
                        *p = match scale_note(self.s.root, self.s.scale, i) {
                            Some(n) if held(i) || self.flashing_note(n, now) => (C_WHITE, Lv::Bright),
                            Some(n) if is_root(self.s.root, n) => (c, Lv::Bright),
                            Some(_) => (c, Lv::Dim),
                            None => (c, Lv::Off),
                        };
                    }
                }
                PadMode::Chords => {
                    let c = self.pitch_colour();
                    for (i, p) in px.iter_mut().enumerate() {
                        let base = if self.s.chord_mode == ChordMode::ChordSet {
                            if i >= CHORD_SETS[self.s.chord_set].chords.len() { None } else { Some(i == 0) }
                        } else {
                            scale_note(self.s.root, self.s.scale, i).map(|n| is_root(self.s.root, n))
                        };
                        *p = match base {
                            None => (c, Lv::Off),
                            Some(_) if held(i) => (C_WHITE, Lv::Bright),
                            Some(true) => (c, Lv::Bright),
                            Some(false) => (c, Lv::Dim),
                        };
                    }
                }
                PadMode::Step => {
                    let grid = self.grid();
                    let len = pat.length;
                    let sel = g.selected_sound;
                    let play_step = self.rel_pos().map(|p| p as u32 / grid);
                    for (i, p) in px.iter_mut().enumerate() {
                        let step = self.s.step_page as u32 * 16 + i as u32;
                        let tick = step * grid;
                        *p = if tick >= len {
                            (gc, Lv::Off)
                        } else if play_step == Some(step) {
                            (C_WHITE, Lv::Bright)
                        } else if pat.events.iter().any(|e| e.sound == sel && e.tick >= tick && e.tick < tick + grid) {
                            (gc, Lv::Bright)
                        } else if step % 4 == 0 {
                            (C_WHITE, Lv::Dim)
                        } else {
                            (gc, Lv::Off)
                        };
                    }
                }
            }
        }
        px.map(|(c, lv)| Self::pv(cfg, c, lv))
    }

    /// Colour for the current pitch offset: pad transpose in Pad/Step mode,
    /// root octave relative to C3 in Keyboard/Chords.
    fn pitch_colour(&self) -> u8 {
        let semis = match self.s.mode {
            PadMode::Keyboard | PadMode::Chords => self.s.root as i32 - 60,
            _ => self.s.pad_transpose as i32,
        };
        Self::octave_colour((semis as f32 / 12.0).round() as i32)
    }

    /// Strip LEDs (25), left to right.
    pub fn strip_leds(&self, cfg: &Config, pos: u16) -> [u8; STRIP_LED_COUNT] {
        let l = &cfg.leds;
        let mut out = [0u8; STRIP_LED_COUNT];
        let k_of = |pos: u16| {
            (((pos.max(1) - 1) as usize * (STRIP_LED_COUNT - 1) + (STRIP_MAX as usize - 1) / 2) / (STRIP_MAX as usize - 1)).min(STRIP_LED_COUNT - 1)
        };
        match self.s.strip {
            StripFn::Off => {}
            StripFn::Pitch => {
                let c = STRIP_LED_COUNT / 2;
                if pos == 0 {
                    out[c] = l.strip_idle;
                } else {
                    let k = k_of(pos);
                    let (a, b) = if k < c { (k, c) } else { (c, k) };
                    for o in &mut out[a..=b] {
                        *o = l.strip_idle;
                    }
                    out[k] = l.strip_on;
                }
            }
            StripFn::Mod | StripFn::Perform => {
                let v = self.strip_vals[if self.s.strip == StripFn::Mod { 0 } else { 1 }] as usize;
                let n = v * STRIP_LED_COUNT / 128;
                for o in &mut out[..n.max(1)] {
                    *o = if pos > 0 { l.strip_on } else { l.strip_idle };
                }
            }
            StripFn::Notes => {
                if pos > 0 {
                    out[k_of(pos)] = l.strip_on;
                } else {
                    for o in out.iter_mut().step_by(6) {
                        *o = l.strip_idle;
                    }
                }
            }
        }
        out
    }

    // ---- display -------------------------------------------------------------------
    pub fn display(&self) -> Framebuffer {
        let mut fb = Framebuffer::default();
        if self.midi_mode {
            fb.fill_rect(0, 0, 128, 9, true);
            fb.text5(2, 1, "MIDI MODE", 1, false);
            fb.text5(0, 12, "PADS: NOTES  BTNS: CC", 1, true);
            fb.text5(0, 25, "SHIFT+MASCHINE: EXIT", 1, true);
            return fb;
        }
        if self.shift && self.message.is_none() {
            fb.text5(0, 0, "1UNDO 2REDO 5QUANT", 1, true);
            fb.text5(0, 8, "7/8 NUDGE  9 CLEAR", 1, true);
            fb.text5(0, 16, "10CLR AUTO 11/12C/P", 1, true);
            fb.text5(0, 24, "13/14SEMI 15/16OCT", 1, true);
            return fb;
        }

        let tag: String = if self.shift {
            "SHIFT".into()
        } else if self.group_held {
            "GROUP".into()
        } else if self.erase {
            "ERASE".into()
        } else if self.auto_held {
            "AUTO".into()
        } else if let Some(f) = self.latch.as_ref().map(|l| l.f) {
            match f {
                PadFn::Select => "SELECT",
                PadFn::Mute => "MUTE",
                PadFn::Solo => "SOLO",
                PadFn::Pattern => "PATTERN",
                PadFn::Scene => "SCENE",
                PadFn::Duplicate => "DUPLICATE",
                PadFn::Events => "EVENTS",
                PadFn::Variation => "VARIATION",
            }
            .into()
        } else if let Some(b) = self.control {
            if b == 0 { "CONTROL" } else { "MACRO" }.into()
        } else if self.repeat_on() {
            if self.is_pitched_mode() { "ARP" } else { "REPEAT" }.into()
        } else {
            match self.s.mode {
                PadMode::Pad => {
                    if self.s.sixteen_vel {
                        "16 VEL"
                    } else {
                        "PADS"
                    }
                }
                PadMode::Keyboard => "KEYS",
                PadMode::Chords => "CHORDS",
                PadMode::Step => "STEP",
            }
            .into()
        };
        let w = Framebuffer::text5_width(&tag, 1) + 4;
        fb.fill_rect(0, 0, w, 9, true);
        fb.text5(2, 1, &tag, 1, false);
        let sym = if self.count_in || self.recording { '●' } else if self.running { '▶' } else { '■' };
        let metro = if self.s.metronome { "♩ " } else { "" };
        let right = format!("{}{} {metro}{} {:.0}", group_name(self.s.group), self.s.g().pattern + 1, sym, self.s.bpm);
        fb.text5_right(128, 1, &right, 1, true);

        let (big, small) = if let Some((b, s, _)) = &self.message {
            (b.clone(), s.clone())
        } else if self.group_held {
            (format!("GROUP {}", group_name(self.s.group)), "PADS 9-16: PICK GROUP".into())
        } else if let Some(q) = self.quick {
            match q {
                Quick::Tempo => (format!("{:.1}", self.s.bpm), "TEMPO (SHIFT: FINE)".into()),
                Quick::Swing => (format!("{}%", self.s.swing), "SWING".into()),
                Quick::Volume => (self.s.volume.to_string(), "VOLUME (CC 7)".into()),
            }
        } else if self.repeat_held {
            (
                RATES[self.s.repeat_rate].name.into(),
                if self.is_pitched_mode() { format!("ARP {}", self.s.arp_type.short()) } else { "REPEAT RATE".into() },
            )
        } else if self.latch_is(PadFn::Duplicate) {
            (if self.dup_src.is_some() { "TARGET?" } else { "SOURCE?" }.into(), "PRESS A PAD".into())
        } else if self.latch_is(PadFn::Pattern) {
            (format!("PATTERN {}", self.s.g().pattern + 1), "ERASE/DUPLICATE + PAD".into())
        } else if self.latch_is(PadFn::Scene) {
            (self.s.scene.map(|s| format!("SCENE {}", s + 1)).unwrap_or("NO SCENE".into()), "EMPTY PAD: STORE".into())
        } else if let Some(p) = self.focus {
            self.param_text(p)
        } else if self.editing_step() {
            self.step_text()
        } else {
            let pages = self.pages();
            let i = self.page.min(pages.len().saturating_sub(1));
            let (v, label) = pages.get(i).map(|p| self.param_text(*p)).unwrap_or_default();
            let nav = format!("{}{label}{}", if i > 0 { "< " } else { "" }, if i + 1 < pages.len() { " >" } else { "" });
            (v, nav)
        };
        let scale = if Framebuffer::text5_width(&big, 2) <= 128 { 2 } else { 1 };
        let y = if scale == 2 { 10 } else { 14 };
        fb.text5(0, y, &big, scale, true);
        let bottom = self.warning.clone().unwrap_or(small);
        fb.text5(0, 25, &bottom.chars().take(21).collect::<String>(), 1, true);
        fb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midi(fx: &[Effect]) -> Vec<Vec<u8>> {
        fx.iter().filter_map(|e| if let Effect::Midi(m) = e { Some(m.clone()) } else { None }).filter(|m| m[0] != 0xF8).collect()
    }

    fn p() -> (Perform, Config) {
        (Perform::new(Session::default()), Config::default())
    }

    fn press(p: &mut Perform, c: &Config, name: &str) {
        let mut fx = vec![];
        let t = Instant::now();
        p.button(c, name, true, t, &mut fx);
        p.button(c, name, false, t, &mut fx);
    }

    #[test]
    fn keyboard_mode_plays_scale_on_group_keys_channel() {
        let (mut p, c) = p();
        press(&mut p, &c, "keyboard");
        let mut fx = vec![];
        p.pad_down(&c, 2, 100, &mut fx);
        assert_eq!(midi(&fx), vec![vec![0x98, 62, 100]]); // group A keys channel 9
    }

    #[test]
    fn per_sound_routing_plays_selected_sound_channel() {
        let (mut p, mut c) = p();
        c.midi.routing = Routing::PerSound;
        let mut fx = vec![];
        p.pad_down(&c, 4, 90, &mut fx); // pad 5 in pad mode: selects sound 5
        p.pad_up(4, &mut fx);
        fx.clear();
        press(&mut p, &c, "keyboard");
        p.pad_down(&c, 0, 90, &mut fx);
        assert_eq!(midi(&fx), vec![vec![0x94, 60, 90]]);
    }

    #[test]
    fn group_pads_switch_group_and_channel() {
        let (mut p, c) = p();
        let mut fx = vec![];
        let t = Instant::now();
        p.button(&c, "group", true, t, &mut fx);
        p.pad_down(&c, 9, 100, &mut fx); // pad 10 -> group B
        p.pad_up(9, &mut fx);
        p.button(&c, "group", false, t, &mut fx);
        assert_eq!(p.s.group, 1);
        assert!(midi(&fx).is_empty());
        p.pad_down(&c, 0, 100, &mut fx);
        assert_eq!(midi(&fx), vec![vec![0x91, 36, 100]]);
    }

    #[test]
    fn shift_pads_15_16_shift_octave() {
        let (mut p, c) = p();
        press(&mut p, &c, "keyboard");
        let mut fx = vec![];
        p.set_shift(true);
        p.pad_down(&c, 15, 100, &mut fx);
        p.pad_up(15, &mut fx);
        assert_eq!(p.s.root, 72);
        p.pad_down(&c, 14, 100, &mut fx);
        p.pad_down(&c, 14, 100, &mut fx);
        assert_eq!(p.s.root, 48);
        assert!(midi(&fx).is_empty(), "shift pads make no sound");
    }

    #[test]
    fn step_mode_toggles_and_plays() {
        let (mut p, c) = p();
        let mut fx = vec![];
        let t0 = Instant::now();
        press(&mut p, &c, "step");
        p.pad_down(&c, 0, 100, &mut fx);
        p.pad_up(0, &mut fx);
        assert_eq!(p.s.current().events.len(), 1);
        p.tick(&c, t0);
        p.button(&c, "play", true, t0, &mut fx);
        let fx = p.tick(&c, t0 + Duration::from_millis(20));
        assert!(midi(&fx).contains(&vec![0x90, 36, 100]), "{:?}", midi(&fx));
        let mut fx = vec![];
        p.pad_down(&c, 0, 100, &mut fx);
        assert!(p.s.current().events.is_empty());
    }

    #[test]
    fn recording_quantizes_to_grid() {
        let (mut p, c) = p();
        let t0 = Instant::now();
        let mut fx = vec![];
        p.tick(&c, t0);
        p.button(&c, "rec", true, t0, &mut fx);
        p.button(&c, "rec", false, t0, &mut fx);
        assert!(p.recording && p.running);
        // 120 bpm: 1/16 = 125 ms. Hit at ~130 ms -> step 2 (tick 24).
        p.tick(&c, t0 + Duration::from_millis(130));
        p.pad_down(&c, 3, 80, &mut fx);
        p.tick(&c, t0 + Duration::from_millis(200));
        p.pad_up(3, &mut fx);
        let e = &p.s.current().events[0];
        assert_eq!((e.tick, e.sound, e.vel), (24, 3, 80));
        assert!(e.len > 0);
    }

    #[test]
    fn rec_hold_with_encoder_sets_length_without_recording() {
        let (mut p, c) = p();
        let mut fx = vec![];
        let t = Instant::now();
        p.button(&c, "rec", true, t, &mut fx);
        p.encoder(&c, 1, &mut fx);
        p.button(&c, "rec", false, t, &mut fx);
        assert_eq!(p.s.current().length, 2 * BAR);
        assert!(!p.recording);
    }

    #[test]
    fn chords_harmonizer_plays_triad() {
        let (mut p, c) = p();
        p.s.chord_auto = false;
        press(&mut p, &c, "chords");
        let mut fx = vec![];
        p.pad_down(&c, 0, 100, &mut fx);
        assert_eq!(midi(&fx), vec![vec![0x98, 60, 100], vec![0x98, 64, 100], vec![0x98, 67, 100]]);
        let mut off = vec![];
        p.pad_up(0, &mut off);
        assert_eq!(midi(&off).len(), 3);
    }

    #[test]
    fn mute_latch_and_momentary() {
        let (mut p, c) = p();
        let t = Instant::now();
        let mut fx = vec![];
        p.button(&c, "mute", true, t, &mut fx);
        p.button(&c, "mute", false, t + Duration::from_millis(100), &mut fx);
        assert!(p.latch_is(PadFn::Mute), "short tap latches");
        p.pad_down(&c, 2, 100, &mut fx);
        assert!(p.s.g().mutes[2]);
        assert!(midi(&fx).is_empty());
        p.button(&c, "mute", true, t, &mut fx);
        assert!(p.latch.is_none(), "second press unlatches");
    }

    #[test]
    fn scenes_store_and_recall_patterns() {
        let (mut p, c) = p();
        press(&mut p, &c, "scene");
        let mut fx = vec![];
        p.pad_down(&c, 0, 100, &mut fx); // store scene 1 (all pattern 1)
        p.pad_up(0, &mut fx);
        p.s.groups[0].pattern = 5;
        p.pad_down(&c, 0, 100, &mut fx); // recall
        assert_eq!(p.s.groups[0].pattern, 0);
    }

    #[test]
    fn control_mode_sends_cc_and_auto_records() {
        let (mut p, c) = p();
        press(&mut p, &c, "plugin");
        let mut fx = vec![];
        p.encoder(&c, 3, &mut fx);
        assert_eq!(midi(&fx), vec![vec![0xB0, 70, 70]]);
        let t0 = Instant::now();
        p.tick(&c, t0);
        p.button(&c, "play", true, t0, &mut fx);
        p.tick(&c, t0 + Duration::from_millis(50));
        p.button(&c, "auto", true, t0, &mut fx);
        p.encoder(&c, 1, &mut fx);
        assert_eq!(p.s.current().auto.len(), 1);
    }

    #[test]
    fn lock_recalls_snapshot() {
        let (mut p, c) = p();
        press(&mut p, &c, "lock");
        press(&mut p, &c, "plugin");
        let mut fx = vec![];
        p.encoder(&c, 10, &mut fx);
        assert_ne!(p.s.controls[0][0], 64);
        press(&mut p, &c, "lock");
        assert_eq!(p.s.controls[0][0], 64);
    }

    #[test]
    fn undo_restores_pattern() {
        let (mut p, c) = p();
        press(&mut p, &c, "step");
        let mut fx = vec![];
        p.pad_down(&c, 0, 100, &mut fx);
        p.pad_up(0, &mut fx);
        p.set_shift(true);
        p.pad_down(&c, 0, 100, &mut fx);
        assert!(p.s.current().events.is_empty());
        p.pad_down(&c, 1, 100, &mut fx);
        assert_eq!(p.s.current().events.len(), 1);
    }

    #[test]
    fn midi_mode_plays_plain_notes() {
        let (mut p, c) = p();
        press(&mut p, &c, "keyboard");
        p.set_shift(true);
        press(&mut p, &c, "maschine");
        p.set_shift(false);
        assert!(p.midi_mode);
        let mut fx = vec![];
        p.pad_down(&c, 0, 99, &mut fx);
        assert_eq!(midi(&fx), vec![vec![0x90, 36, 99]]);
    }

    #[test]
    fn shift_function_is_logged_and_shown_while_shift_held() {
        let (mut p, c) = p();
        let mut fx = vec![];
        p.set_shift(true);
        p.pad_down(&c, 15, 100, &mut fx); // octave +
        let logs = p.take_logs();
        assert_eq!(logs, vec!["+12: PAD TRANSPOSE".to_string()]);
        let legend = {
            let mut q = Perform::new(Session::default());
            q.set_shift(true);
            q.display()
        };
        assert!(p.display() != legend, "result replaces the legend while SHIFT is held");
    }

    #[test]
    fn tap_led_only_blinks_with_metronome() {
        let (mut p, c) = p();
        let t0 = Instant::now();
        p.tick(&c, t0);
        let dim = c.leds.button_bound;
        for k in 0..40 {
            p.tick(&c, t0 + Duration::from_millis(k * 13));
            assert_eq!(p.button_led(&c, "tap", false), dim);
        }
        p.s.metronome = true;
        let lit = (0..80).any(|k| {
            p.tick(&c, t0 + Duration::from_millis(600 + k * 13));
            p.button_led(&c, "tap", false) == c.leds.button_on
        });
        assert!(lit);
    }

    #[test]
    fn step_tap_then_encoder_tunes_on_drum_channel() {
        let (mut p, c) = p();
        press(&mut p, &c, "step");
        let mut fx = vec![];
        p.pad_down(&c, 4, 100, &mut fx); // step 5
        p.pad_up(4, &mut fx);
        p.encoder(&c, 3, &mut fx); // note +3
        let e = &p.s.current().events[0];
        assert_eq!((e.note, e.keys), (Some(39), false));
        assert_eq!(p.step_text().1, "STEP 5 NOTE >");
        // plays on the drum channel (group A channel 1), not keys channel 9
        let t0 = Instant::now();
        p.tick(&c, t0);
        let mut fx = vec![];
        p.button(&c, "play", true, t0, &mut fx);
        let mut fx = vec![];
        for k in 1..=70 {
            fx.extend(p.tick(&c, t0 + Duration::from_millis(k * 10)));
        }
        assert!(midi(&fx).contains(&vec![0x90, 39, 100]), "{:?}", midi(&fx));
        // RIGHT -> velocity
        let mut fx = vec![];
        p.button(&c, "right", true, t0, &mut fx);
        p.encoder(&c, -5, &mut fx);
        assert_eq!(p.s.current().events[0].vel, 90);
    }

    #[test]
    fn step_edit_off_taps_only_toggle_and_steps_light_in_group_colour() {
        let (mut p, c) = p();
        press(&mut p, &c, "step");
        p.command(&c, PerformCmd::SetStepEdit(false));
        let mut fx = vec![];
        p.pad_down(&c, 4, 100, &mut fx);
        p.pad_up(4, &mut fx);
        assert_eq!(p.s.current().events.len(), 1);
        assert!(!p.editing_step());
        // encoder goes to the Step pages, not the step's note
        p.encoder(&c, 3, &mut fx);
        assert_eq!(p.s.current().events[0].note, None);
        // the new step lights bright in group A's colour (with edit on too)
        let lit = Perform::pv(&c, c.leds.group_colours[0], Lv::Bright);
        assert_eq!(p.pad_leds(&c)[4], lit);
        p.command(&c, PerformCmd::SetStepEdit(true));
        p.pad_down(&c, 5, 100, &mut fx);
        p.pad_up(5, &mut fx);
        assert!(p.editing_step());
        assert_eq!(p.pad_leds(&c)[5], lit);
        // tapping it again removes it
        p.pad_down(&c, 5, 100, &mut fx);
        p.pad_up(5, &mut fx);
        assert_eq!(p.s.current().events.len(), 1);
    }

    #[test]
    fn pad_mode_only_selected_pad_stays_lit() {
        let (mut p, c) = p();
        // pad 1 has notes in the pattern (e.g. from Step mode)
        p.s.current_mut().events.push(Event { tick: 0, len: 24, sound: 0, note: None, vel: 100, keys: false });
        let mut fx = vec![];
        p.pad_down(&c, 4, 100, &mut fx);
        p.pad_up(4, &mut fx);
        let leds = p.pad_leds(&c);
        assert_eq!(leds[0], 0, "pad 1 goes dark once another pad is selected");
        assert_ne!(leds[4], 0, "the pad just played is the selected one");
        assert_eq!(leds.iter().filter(|v| **v != 0).count(), 1);
    }

    #[test]
    fn display_renders_without_panicking() {
        let (mut p, c) = p();
        let mut fx = vec![];
        for m in ["pad_mode", "keyboard", "chords", "step", "plugin", "events", "variation", "pattern", "scene"] {
            press(&mut p, &c, m);
            for _ in 0..10 {
                p.encoder(&c, 1, &mut fx);
                p.button(&c, "right", true, Instant::now(), &mut fx);
                let _ = p.display();
                let _ = p.pad_leds(&c);
            }
        }
        p.set_shift(true);
        let _ = p.display();
    }
}

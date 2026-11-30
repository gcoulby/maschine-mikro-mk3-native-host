//! Mapping engine: input events -> effects (MIDI, keys) plus desired LED and
//! display state. Pure logic, no I/O, so it is unit-testable.

use std::time::{Duration, Instant};

use crate::config::{Action, Config, EncoderMode, StripMode};
use crate::display::Framebuffer;
use crate::protocol::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Midi(Vec<u8>),
    KeyDown(String),
    KeyUp(String),
    /// Human-readable description of something that happened (for the UI log).
    Log(String),
}

/// The last pad hit: pad number (1..16), raw peak pressure, MIDI velocity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct LastHit {
    pub pad: u8,
    pub peak: u16,
    pub velocity: u8,
    pub note: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum PadPhase {
    #[default]
    Idle,
    Attack { since: Instant, peak: u16 },
    Held { note: u8, velocity: u8, last_at: u8 },
}

pub struct Engine {
    cfg: Config,
    shift: bool,
    buttons: u64,
    /// Action used on press, so release goes to the same action even if
    /// SHIFT changed in between. Indexed by bit.
    held: Vec<Option<Action>>,
    pad_phase: [PadPhase; 16],
    pad_value: [u16; 16],
    strip: u16,
    encoder_count: i32,
    last_action: String,
    /// Most recent pad hit, for tuning in the UI.
    last_hit: Option<LastHit>,
    status_line: String,
    warning: Option<String>,
}

impl Engine {
    pub fn new(cfg: Config) -> Self {
        Self {
            cfg,
            shift: false,
            buttons: 0,
            held: vec![None; 48],
            pad_phase: [PadPhase::Idle; 16],
            pad_value: [0; 16],
            strip: 0,
            encoder_count: 0,
            last_action: "READY".into(),
            last_hit: None,
            status_line: String::new(),
            warning: None,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Swap config. Releases anything held first so nothing gets stuck.
    pub fn set_config(&mut self, cfg: Config) -> Vec<Effect> {
        let fx = self.release_all();
        self.cfg = cfg;
        fx
    }

    pub fn set_status_line(&mut self, s: impl Into<String>) {
        self.status_line = s.into();
    }

    pub fn set_warning(&mut self, w: Option<String>) {
        self.warning = w;
    }

    fn ch(&self) -> u8 {
        self.cfg.midi.channel.clamp(1, 16) - 1
    }

    fn lookup(&self, name: &str) -> Option<&Action> {
        if self.shift {
            self.cfg.bindings_shift.get(name)
        } else {
            self.cfg.bindings.get(name)
        }
    }

    pub fn handle(&mut self, ev: InputEvent, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        match ev {
            InputEvent::Button { bit, down } => self.button(bit, down, &mut fx),
            InputEvent::Encoder { delta, .. } => self.encoder(delta, &mut fx),
            InputEvent::Strip { pos } => self.strip(pos, &mut fx),
            InputEvent::Pad { idx, value } => self.pad(idx as usize, value, now, &mut fx),
        }
        fx
    }

    /// Call often (every few ms): fires notes whose velocity window elapsed.
    pub fn tick(&mut self, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        let window = Duration::from_millis(self.cfg.pads.velocity_window_ms as u64);
        for i in 0..16 {
            if let PadPhase::Attack { since, peak } = self.pad_phase[i] {
                if now.duration_since(since) >= window {
                    self.note_on(i, peak, &mut fx);
                }
            }
        }
        fx
    }

    /// Note-offs for held pads, key-ups / releases for held buttons, bend reset.
    pub fn release_all(&mut self) -> Vec<Effect> {
        let mut fx = Vec::new();
        for i in 0..16 {
            if let PadPhase::Held { .. } = self.pad_phase[i] {
                self.note_off(i, &mut fx);
            }
            self.pad_phase[i] = PadPhase::Idle;
            self.pad_value[i] = 0;
        }
        for bit in 0..48 {
            if let Some(a) = self.held[bit].take() {
                Self::exec(self.ch(), &a, false, &mut fx);
            }
        }
        if self.strip != 0 && self.cfg.strip.mode == StripMode::PitchBend {
            fx.push(Effect::Midi(vec![0xE0 | self.ch(), 0x00, 0x40]));
        }
        self.strip = 0;
        self.buttons = 0;
        self.shift = false;
        fx
    }

    // ---- buttons ----------------------------------------------------------
    fn button(&mut self, bit: u8, down: bool, fx: &mut Vec<Effect>) {
        if bit >= 48 {
            return;
        }
        if down {
            self.buttons |= 1 << bit;
        } else {
            self.buttons &= !(1 << bit);
        }
        if bit == SHIFT_BIT {
            self.shift = down;
            return;
        }
        let name = button_name(bit);
        if down {
            if let Some(a) = self.lookup(name).cloned() {
                Self::exec(self.ch(), &a, true, fx);
                let label = format!("{}{} > {}", if self.shift { "SHIFT+" } else { "" }, name.to_uppercase(), a.describe());
                fx.push(Effect::Log(label.clone()));
                self.last_action = label;
                self.held[bit as usize] = Some(a);
            }
        } else if let Some(a) = self.held[bit as usize].take() {
            Self::exec(self.ch(), &a, false, fx);
        }
    }

    fn exec(ch: u8, a: &Action, down: bool, fx: &mut Vec<Effect>) {
        match a {
            Action::Key { keys } => fx.push(if down { Effect::KeyDown(keys.clone()) } else { Effect::KeyUp(keys.clone()) }),
            Action::Cc { cc, on, off } => {
                if down {
                    fx.push(Effect::Midi(vec![0xB0 | ch, (*cc).min(127), (*on).min(127)]));
                } else if let Some(off) = off {
                    fx.push(Effect::Midi(vec![0xB0 | ch, (*cc).min(127), (*off).min(127)]));
                }
            }
            Action::Note { note, velocity } => {
                if down {
                    fx.push(Effect::Midi(vec![0x90 | ch, (*note).min(127), (*velocity).clamp(1, 127)]));
                } else {
                    fx.push(Effect::Midi(vec![0x80 | ch, (*note).min(127), 0]));
                }
            }
        }
    }

    // ---- encoder ----------------------------------------------------------
    fn encoder(&mut self, delta: i8, fx: &mut Vec<Effect>) {
        self.encoder_count += delta as i32;
        // SHIFT layer encoder bindings take priority in any mode.
        let shift_bound = self.shift
            && (self.cfg.bindings_shift.contains_key("encoder_cw") || self.cfg.bindings_shift.contains_key("encoder_ccw"));
        let mode = if shift_bound { EncoderMode::Bindings } else { self.cfg.encoder.mode };
        match mode {
            EncoderMode::Off => {}
            EncoderMode::CcRelative => {
                let v = (64 + delta as i16).clamp(0, 127) as u8;
                fx.push(Effect::Midi(vec![0xB0 | self.ch(), self.cfg.encoder.cc.min(127), v]));
                self.last_action = format!("ENCODER {:+}", self.encoder_count);
            }
            EncoderMode::Bindings => {
                let name = if delta > 0 { "encoder_cw" } else { "encoder_ccw" };
                if let Some(a) = self.lookup(name).cloned() {
                    for _ in 0..delta.unsigned_abs() {
                        Self::exec(self.ch(), &a, true, fx);
                        Self::exec(self.ch(), &a, false, fx);
                    }
                    self.last_action = format!("{} > {}", name.to_uppercase().replace('_', " "), a.describe());
                }
            }
        }
    }

    // ---- touch strip ------------------------------------------------------
    fn strip(&mut self, pos: u16, fx: &mut Vec<Effect>) {
        self.strip = pos;
        let ch = self.ch();
        match self.cfg.strip.mode {
            StripMode::Off => {}
            StripMode::PitchBend => {
                let v: u16 = if pos == 0 { 8192 } else { ((pos - 1) as u32 * 16383 / (STRIP_MAX as u32 - 1)) as u16 };
                fx.push(Effect::Midi(vec![0xE0 | ch, (v & 0x7F) as u8, (v >> 7) as u8]));
            }
            StripMode::Cc => {
                if pos > 0 {
                    let v = ((pos - 1) as u32 * 127 / (STRIP_MAX as u32 - 1)) as u8;
                    fx.push(Effect::Midi(vec![0xB0 | ch, self.cfg.strip.cc.min(127), v]));
                }
            }
        }
    }

    // ---- pads -------------------------------------------------------------
    fn pad(&mut self, i: usize, v: u16, now: Instant, fx: &mut Vec<Effect>) {
        self.pad_value[i] = v;
        let (on_t, off_t, window, at) = {
            let p = &self.cfg.pads;
            (p.on_threshold, p.off_threshold, p.velocity_window_ms, p.aftertouch)
        };
        match self.pad_phase[i] {
            PadPhase::Idle => {
                if v >= on_t {
                    if window == 0 {
                        self.note_on(i, v, fx);
                    } else {
                        self.pad_phase[i] = PadPhase::Attack { since: now, peak: v };
                    }
                }
            }
            PadPhase::Attack { since, peak } => {
                let peak = peak.max(v);
                if v < off_t {
                    self.note_on(i, peak, fx);
                    self.note_off(i, fx);
                } else if now.duration_since(since) >= Duration::from_millis(window as u64) {
                    self.note_on(i, peak, fx);
                } else {
                    self.pad_phase[i] = PadPhase::Attack { since, peak };
                }
            }
            PadPhase::Held { note, velocity, last_at } => {
                if v < off_t {
                    self.note_off(i, fx);
                } else if at {
                    let span = (PAD_MAX - off_t).max(1) as u32;
                    let pr = ((v.saturating_sub(off_t)) as u32 * 127 / span).min(127) as u8;
                    if pr != last_at {
                        fx.push(Effect::Midi(vec![0xA0 | self.ch(), note, pr]));
                        self.pad_phase[i] = PadPhase::Held { note, velocity, last_at: pr };
                    }
                }
            }
        }
    }

    pub fn velocity(&self, v: u16) -> u8 {
        let p = &self.cfg.pads;
        let lo = p.on_threshold as f32;
        let x = ((v as f32 - lo) / (PAD_MAX as f32 - lo)).clamp(0.0, 1.0);
        let y = x.powf(p.velocity_curve);
        let vel = p.velocity_min as f32 + y * (p.velocity_max as f32 - p.velocity_min as f32);
        vel.round().clamp(1.0, 127.0) as u8
    }

    fn note_on(&mut self, i: usize, peak: u16, fx: &mut Vec<Effect>) {
        let number = pad_number(i as u8);
        let note = self.cfg.pads.notes[(number - 1) as usize].min(127);
        let velocity = self.velocity(peak);
        fx.push(Effect::Midi(vec![0x90 | self.ch(), note, velocity]));
        self.pad_phase[i] = PadPhase::Held { note, velocity, last_at: 0 };
        self.last_action = format!("PAD {number} > NOTE {note} V{velocity}");
        self.last_hit = Some(LastHit { pad: number, peak, velocity, note });
    }

    fn note_off(&mut self, i: usize, fx: &mut Vec<Effect>) {
        if let PadPhase::Held { note, .. } = self.pad_phase[i] {
            fx.push(Effect::Midi(vec![0x80 | self.ch(), note, 0]));
        }
        self.pad_phase[i] = PadPhase::Idle;
    }

    // ---- feedback ---------------------------------------------------------
    pub fn leds(&self) -> [u8; LED_COUNT] {
        let l = &self.cfg.leds;
        let mut out = [0u8; LED_COUNT];
        for bit in 0..BUTTON_LED_COUNT as u8 {
            let pressed = self.buttons >> bit & 1 == 1;
            let bound = bit != SHIFT_BIT && self.lookup(button_name(bit)).is_some();
            out[bit as usize] = if pressed || (bit == SHIFT_BIT && self.shift) {
                l.button_on
            } else if bound {
                l.button_bound
            } else {
                l.button_off
            };
        }
        for idx in 0..16 {
            out[PAD_LED_BASE + idx] = match self.pad_phase[idx] {
                PadPhase::Held { velocity, .. } => l.pad_levels[(velocity as usize * 4 / 128).min(3)],
                _ => l.pad_idle,
            };
        }
        match (self.cfg.strip.mode, self.strip) {
            (StripMode::Off, _) => {}
            (_, 0) => {
                if self.cfg.strip.mode == StripMode::PitchBend {
                    out[STRIP_LED_BASE + STRIP_LED_COUNT / 2] = l.strip_idle;
                }
            }
            (_, pos) => {
                let k = ((pos - 1) as usize * (STRIP_LED_COUNT - 1) + (STRIP_MAX as usize - 1) / 2) / (STRIP_MAX as usize - 1);
                out[STRIP_LED_BASE + k.min(STRIP_LED_COUNT - 1)] = l.strip_on;
            }
        }
        out
    }

    pub fn display(&self) -> Framebuffer {
        let mut fb = Framebuffer::default();
        if self.shift {
            fb.fill_rect(0, 0, 128, 12, true);
            fb.text(2, 1, "SHIFT", 2, false);
        } else {
            fb.text(2, 1, "MIKRO MK3", 2, true);
        }
        fb.text(2, 15, &clip(&self.last_action, 31), 1, true);
        let bottom = self.warning.as_deref().unwrap_or(&self.status_line);
        fb.text(2, 24, &clip(bottom, 31), 1, true);
        fb
    }

    // ---- state for the UI -------------------------------------------------
    pub fn shift(&self) -> bool {
        self.shift
    }
    pub fn buttons(&self) -> u64 {
        self.buttons
    }
    pub fn pad_values(&self) -> [u16; 16] {
        self.pad_value
    }
    pub fn pads_on(&self) -> [bool; 16] {
        let mut o = [false; 16];
        for (i, p) in self.pad_phase.iter().enumerate() {
            o[i] = matches!(p, PadPhase::Held { .. });
        }
        o
    }
    pub fn strip_pos(&self) -> u16 {
        self.strip
    }
    pub fn encoder_count(&self) -> i32 {
        self.encoder_count
    }
    pub fn last_hit(&self) -> Option<LastHit> {
        self.last_hit
    }
    /// MIDI channel byte (0..15).
    pub fn channel(&self) -> u8 {
        self.ch()
    }
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eng() -> Engine {
        Engine::new(Config::default())
    }

    fn midi(fx: &[Effect]) -> Vec<Vec<u8>> {
        fx.iter().filter_map(|e| if let Effect::Midi(m) = e { Some(m.clone()) } else { None }).collect()
    }

    #[test]
    fn pad_one_plays_note_36_and_releases() {
        let mut e = eng();
        let t = Instant::now();
        let on = e.handle(InputEvent::Pad { idx: 12, value: 4095 }, t);
        assert_eq!(midi(&on), vec![vec![0x90, 36, 127]]);
        let held = e.handle(InputEvent::Pad { idx: 12, value: 3000 }, t);
        assert!(midi(&held).is_empty());
        let off = e.handle(InputEvent::Pad { idx: 12, value: 50 }, t);
        assert_eq!(midi(&off), vec![vec![0x80, 36, 0]]);
    }

    #[test]
    fn resting_noise_below_threshold_is_ignored() {
        // pads 2/6 rest at 5..40 (protocol.md 3.1b)
        let mut e = eng();
        let fx = e.handle(InputEvent::Pad { idx: 13, value: 40 }, Instant::now());
        assert!(midi(&fx).is_empty());
    }

    #[test]
    fn velocity_window_uses_peak() {
        let mut c = Config::default();
        c.pads.velocity_window_ms = 5;
        let mut e = Engine::new(c);
        let t = Instant::now();
        assert!(midi(&e.handle(InputEvent::Pad { idx: 3, value: 1000 }, t)).is_empty());
        assert!(midi(&e.handle(InputEvent::Pad { idx: 3, value: 4095 }, t + Duration::from_millis(2))).is_empty());
        let fx = e.tick(t + Duration::from_millis(6));
        assert_eq!(midi(&fx), vec![vec![0x90, 51, 127]]); // pad 16 = idx 3 -> note 36+15
    }

    #[test]
    fn shift_layer_and_release_symmetry() {
        let mut e = eng();
        let t = Instant::now();
        e.handle(InputEvent::Button { bit: SHIFT_BIT, down: true }, t);
        let fx = e.handle(InputEvent::Button { bit: 8, down: true }, t); // LEFT
        assert!(fx.contains(&Effect::KeyDown("Ctrl+Z".into())));
        e.handle(InputEvent::Button { bit: SHIFT_BIT, down: false }, t);
        let fx = e.handle(InputEvent::Button { bit: 8, down: false }, t);
        assert!(fx.contains(&Effect::KeyUp("Ctrl+Z".into())), "release goes to the action used on press");
    }

    #[test]
    fn default_button_sends_momentary_cc() {
        let mut e = eng();
        let t = Instant::now();
        let down = e.handle(InputEvent::Button { bit: 23, down: true }, t); // REC
        let up = e.handle(InputEvent::Button { bit: 23, down: false }, t);
        assert_eq!(midi(&down), vec![vec![0xB0, 43, 127]]);
        assert_eq!(midi(&up), vec![vec![0xB0, 43, 0]]);
    }

    #[test]
    fn strip_pitch_bend_springs_back() {
        let mut e = eng();
        let t = Instant::now();
        assert_eq!(midi(&e.handle(InputEvent::Strip { pos: 200 }, t)), vec![vec![0xE0, 0x7F, 0x7F]]);
        assert_eq!(midi(&e.handle(InputEvent::Strip { pos: 0 }, t)), vec![vec![0xE0, 0x00, 0x40]]);
    }

    #[test]
    fn encoder_relative_cc() {
        let mut e = eng();
        let fx = e.handle(InputEvent::Encoder { delta: -1, pos: 3 }, Instant::now());
        assert_eq!(midi(&fx), vec![vec![0xB0, 14, 63]]);
    }

    #[test]
    fn release_all_unsticks_everything() {
        let mut e = eng();
        let t = Instant::now();
        e.handle(InputEvent::Pad { idx: 0, value: 3000 }, t);
        e.handle(InputEvent::Button { bit: 22, down: true }, t); // PLAY -> Space
        let fx = e.release_all();
        assert!(fx.contains(&Effect::KeyUp("Space".into())));
        assert!(midi(&fx).contains(&vec![0x80, 48, 0])); // idx 0 = pad 13 -> note 48
    }

    #[test]
    fn leds_reflect_state() {
        let mut e = eng();
        let t = Instant::now();
        e.handle(InputEvent::Pad { idx: 12, value: 4095 }, t);
        let l = e.leds();
        assert_eq!(l[PAD_LED_BASE + 12], 127);
        assert_eq!(l[22], 125, "bound PLAY is dim");
        assert_eq!(l[STRIP_LED_BASE + 12], 125, "pitch bend centre marker");
    }
}

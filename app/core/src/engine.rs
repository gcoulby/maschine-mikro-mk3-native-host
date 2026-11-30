//! Mapping engine: input events -> effects (MIDI, keys) plus desired LED and
//! display state. Pure logic, no I/O, so it is unit-testable.
//!
//! Pad velocity detection and user bindings live here. Buttons bound to their
//! Maschine function, the pads and the encoder (in Maschine mode) go to
//! `perform::Perform`.

use std::time::{Duration, Instant};

use crate::config::{Action, Config, EncoderMode};
use crate::display::Framebuffer;
use crate::perform::{Perform, PerformCmd, PerformView};
use crate::protocol::*;
use crate::session::Session;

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
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum PadPhase {
    #[default]
    Idle,
    Attack { since: Instant, peak: u16 },
    Held { last_at: u8 },
}

pub struct Engine {
    cfg: Config,
    pub perform: Perform,
    shift: bool,
    buttons: u64,
    /// Action used on press, so release goes to the same action even if
    /// SHIFT changed in between. Indexed by bit.
    held: Vec<Option<Action>>,
    pad_phase: [PadPhase; 16],
    pad_value: [u16; 16],
    strip: u16,
    encoder_count: i32,
    last_hit: Option<LastHit>,
    /// LED colour test: pad N shows `base + (N-1)*4 + bright` (protocol.md 3.2 HYPOTHESIS test).
    led_test: Option<(u8, u8)>,
}

impl Engine {
    pub fn new(cfg: Config, session: Session) -> Self {
        Self {
            cfg,
            perform: Perform::new(session),
            shift: false,
            buttons: 0,
            held: vec![None; 48],
            pad_phase: [PadPhase::Idle; 16],
            pad_value: [0; 16],
            strip: 0,
            encoder_count: 0,
            last_hit: None,
            led_test: None,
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

    /// Start/stop the LED colour test. `base` 0 or 64, `bright` 0..=3.
    pub fn set_led_test(&mut self, t: Option<(u8, u8)>) {
        self.led_test = t;
    }

    /// Bottom line of the screen, overriding hints (e.g. "NO MIDI PORT").
    pub fn set_warning(&mut self, w: Option<String>) {
        self.perform.warning = w;
    }

    fn ch(&self) -> u8 {
        self.cfg.midi.channel.clamp(1, 16) - 1
    }

    /// The action for `name` in the current layer. In the SHIFT layer, a
    /// button whose normal binding is its Maschine function keeps it (its
    /// SHIFT variant) unless the SHIFT layer binds something else.
    fn resolve(&self, name: &str) -> Option<Action> {
        let a = self.resolve_layer(name);
        // MIDI mode: Maschine functions become plain momentary CCs.
        if self.perform.midi_mode && a == Some(Action::Maschine) && name != "maschine" {
            let bit = button_index(name).unwrap_or(0);
            return Some(Action::Cc { cc: 20 + bit, on: 127, off: Some(0) });
        }
        a
    }

    fn resolve_layer(&self, name: &str) -> Option<Action> {
        if self.shift {
            if let Some(a) = self.cfg.bindings_shift.get(name) {
                return Some(a.clone());
            }
            return (self.cfg.bindings.get(name) == Some(&Action::Maschine)).then_some(Action::Maschine);
        }
        self.cfg.bindings.get(name).cloned()
    }

    pub fn handle(&mut self, ev: InputEvent, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        match ev {
            InputEvent::Button { bit, down } => self.button(bit, down, now, &mut fx),
            InputEvent::Encoder { delta, .. } => self.encoder(delta, &mut fx),
            InputEvent::Strip { pos } => {
                self.strip = pos;
                self.perform.strip(&self.cfg, pos, &mut fx);
            }
            InputEvent::Pad { idx, value } => self.pad(idx as usize, value, now, &mut fx),
        }
        fx.extend(self.perform.take_logs().into_iter().map(Effect::Log));
        fx
    }

    /// Call often (every few ms): pad velocity windows and the sequencer clock.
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
        fx.extend(self.perform.tick(&self.cfg, now));
        fx.extend(self.perform.take_logs().into_iter().map(Effect::Log));
        fx
    }

    pub fn command(&mut self, c: PerformCmd) -> Vec<Effect> {
        let mut fx = self.perform.command(&self.cfg, c);
        fx.extend(self.perform.take_logs().into_iter().map(Effect::Log));
        fx
    }

    /// Note-offs, key-ups, bend reset, transport stop.
    pub fn release_all(&mut self) -> Vec<Effect> {
        let mut fx = Vec::new();
        for i in 0..16 {
            self.pad_phase[i] = PadPhase::Idle;
            self.pad_value[i] = 0;
        }
        for bit in 0..48 {
            if let Some(a) = self.held[bit].take() {
                Self::exec(self.ch(), &a, false, &mut fx);
            }
        }
        fx.extend(self.perform.release_all(&self.cfg));
        self.strip = 0;
        self.buttons = 0;
        self.shift = false;
        fx
    }

    // ---- buttons ----------------------------------------------------------
    fn button(&mut self, bit: u8, down: bool, now: Instant, fx: &mut Vec<Effect>) {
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
            self.perform.set_shift(down);
            return;
        }
        let name = button_name(bit);
        if down {
            if let Some(a) = self.resolve(name) {
                if a == Action::Maschine {
                    self.perform.button(&self.cfg, name, true, now, fx);
                } else {
                    Self::exec(self.ch(), &a, true, fx);
                    fx.push(Effect::Log(format!("{}{} > {}", if self.shift { "SHIFT+" } else { "" }, name.to_uppercase(), a.describe())));
                }
                self.held[bit as usize] = Some(a);
            }
        } else if let Some(a) = self.held[bit as usize].take() {
            if a == Action::Maschine {
                self.perform.button(&self.cfg, name, false, now, fx);
            } else {
                Self::exec(self.ch(), &a, false, fx);
            }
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
            Action::Maschine => {}
        }
    }

    // ---- encoder ----------------------------------------------------------
    fn encoder(&mut self, delta: i8, fx: &mut Vec<Effect>) {
        self.encoder_count += delta as i32;
        // SHIFT layer encoder bindings take priority in any mode.
        let shift_bound = self.shift
            && (self.cfg.bindings_shift.contains_key("encoder_cw") || self.cfg.bindings_shift.contains_key("encoder_ccw"));
        let mut mode = if shift_bound { EncoderMode::Bindings } else { self.cfg.encoder.mode };
        if self.perform.midi_mode && mode == EncoderMode::Maschine {
            mode = EncoderMode::CcRelative;
        }
        match mode {
            EncoderMode::Off => {}
            EncoderMode::Maschine => self.perform.encoder(&self.cfg, delta, fx),
            EncoderMode::CcRelative => {
                let v = (64 + delta as i16).clamp(0, 127) as u8;
                fx.push(Effect::Midi(vec![0xB0 | self.ch(), self.cfg.encoder.cc.min(127), v]));
            }
            EncoderMode::Bindings => {
                let name = if delta > 0 { "encoder_cw" } else { "encoder_ccw" };
                if let Some(a) = self.resolve(name) {
                    for _ in 0..delta.unsigned_abs() {
                        Self::exec(self.ch(), &a, true, fx);
                        Self::exec(self.ch(), &a, false, fx);
                    }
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
            PadPhase::Held { last_at } => {
                if v < off_t {
                    self.note_off(i, fx);
                } else if at {
                    let span = (PAD_MAX - off_t).max(1) as u32;
                    let pr = ((v.saturating_sub(off_t)) as u32 * 127 / span).min(127) as u8;
                    if pr != last_at {
                        let n = pad_number(i as u8) as usize - 1;
                        self.perform.pad_pressure(n, pr, fx);
                        self.pad_phase[i] = PadPhase::Held { last_at: pr };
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
        let velocity = self.velocity(peak);
        self.pad_phase[i] = PadPhase::Held { last_at: 0 };
        self.last_hit = Some(LastHit { pad: number, peak, velocity });
        self.perform.pad_down(&self.cfg, number as usize - 1, velocity, fx);
    }

    fn note_off(&mut self, i: usize, fx: &mut Vec<Effect>) {
        if let PadPhase::Held { .. } = self.pad_phase[i] {
            self.perform.pad_up(pad_number(i as u8) as usize - 1, fx);
        }
        self.pad_phase[i] = PadPhase::Idle;
    }

    // ---- feedback ---------------------------------------------------------
    pub fn leds(&self) -> [u8; LED_COUNT] {
        let l = &self.cfg.leds;
        let mut out = [0u8; LED_COUNT];
        for bit in 0..BUTTON_LED_COUNT as u8 {
            let pressed = self.buttons >> bit & 1 == 1;
            let name = button_name(bit);
            out[bit as usize] = if bit == SHIFT_BIT {
                if self.shift { l.button_on } else { l.button_bound }
            } else {
                match self.resolve(name) {
                    Some(Action::Maschine) => self.perform.button_led(&self.cfg, name, pressed),
                    Some(_) if pressed => l.button_on,
                    Some(_) => l.button_bound,
                    None if pressed => l.button_on,
                    None => l.button_off,
                }
            };
        }
        let mut pads = self.perform.pad_leds(&self.cfg);
        if let Some((base, bright)) = self.led_test {
            for (n, p) in pads.iter_mut().enumerate() {
                *p = (base as usize + n * 4 + bright as usize).min(127) as u8;
            }
        }
        for idx in 0..16u8 {
            out[PAD_LED_BASE + idx as usize] = pads[pad_number(idx) as usize - 1];
        }
        let strip = self.perform.strip_leds(&self.cfg, self.strip);
        out[STRIP_LED_BASE..STRIP_LED_BASE + STRIP_LED_COUNT].copy_from_slice(&strip);
        out
    }

    pub fn display(&self) -> Framebuffer {
        if let Some((base, bright)) = self.led_test {
            let mut fb = Framebuffer::default();
            fb.fill_rect(0, 0, 128, 9, true);
            fb.text5(2, 1, "LED COLOUR TEST", 1, false);
            fb.text5(0, 12, &format!("PAD N = {}+(N-1)*4+{}", base, bright), 1, true);
            fb.text5(0, 24, &format!("PAD 1={} PAD 16={}", base as u32 + bright as u32, (base as u32 + 60 + bright as u32).min(127)), 1, true);
            return fb;
        }
        self.perform.display()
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
    pub fn view(&self) -> PerformView {
        self.perform.view()
    }
    /// Main MIDI channel byte (0..15).
    pub fn channel(&self) -> u8 {
        self.ch()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eng() -> Engine {
        Engine::new(Config::default(), Session::default())
    }

    fn midi(fx: &[Effect]) -> Vec<Vec<u8>> {
        fx.iter().filter_map(|e| if let Effect::Midi(m) = e { Some(m.clone()) } else { None }).filter(|m| m[0] != 0xF8).collect()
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
        let mut e = Engine::new(c, Session::default());
        let t = Instant::now();
        assert!(midi(&e.handle(InputEvent::Pad { idx: 3, value: 1000 }, t)).is_empty());
        assert!(midi(&e.handle(InputEvent::Pad { idx: 3, value: 4095 }, t + Duration::from_millis(2))).is_empty());
        let fx = e.tick(t + Duration::from_millis(6));
        assert!(midi(&fx).contains(&vec![0x90, 51, 127])); // pad 16 = idx 3 -> note 36+15
    }

    #[test]
    fn user_binding_and_release_symmetry() {
        let mut c = Config::default();
        c.bindings_shift.insert("search".into(), Action::Key { keys: "Ctrl+F".into() });
        let mut e = Engine::new(c, Session::default());
        let t = Instant::now();
        let search = button_index("search").unwrap();
        e.handle(InputEvent::Button { bit: SHIFT_BIT, down: true }, t);
        let fx = e.handle(InputEvent::Button { bit: search, down: true }, t);
        assert!(fx.contains(&Effect::KeyDown("Ctrl+F".into())));
        e.handle(InputEvent::Button { bit: SHIFT_BIT, down: false }, t);
        let fx = e.handle(InputEvent::Button { bit: search, down: false }, t);
        assert!(fx.contains(&Effect::KeyUp("Ctrl+F".into())), "release goes to the action used on press");
    }

    #[test]
    fn default_unmapped_button_sends_momentary_cc() {
        let mut e = eng();
        let t = Instant::now();
        let bit = button_index("search").unwrap();
        let down = e.handle(InputEvent::Button { bit, down: true }, t);
        let up = e.handle(InputEvent::Button { bit, down: false }, t);
        assert_eq!(midi(&down), vec![vec![0xB0, 20 + bit, 127]]);
        assert_eq!(midi(&up), vec![vec![0xB0, 20 + bit, 0]]);
    }

    #[test]
    fn maschine_buttons_reach_perform() {
        let mut e = eng();
        let t = Instant::now();
        let kb = button_index("keyboard").unwrap();
        e.handle(InputEvent::Button { bit: kb, down: true }, t);
        e.handle(InputEvent::Button { bit: kb, down: false }, t);
        assert_eq!(e.perform.s.mode, crate::session::PadMode::Keyboard);
    }

    #[test]
    fn shift_plus_pad16_is_octave_up_through_engine() {
        let mut e = eng();
        let t = Instant::now();
        e.handle(InputEvent::Button { bit: SHIFT_BIT, down: true }, t);
        let fx = e.handle(InputEvent::Pad { idx: 3, value: 4095 }, t); // pad 16
        assert!(midi(&fx).is_empty(), "{:?}", midi(&fx));
        assert_eq!(e.perform.s.pad_transpose, 12);
    }

    #[test]
    fn strip_pitch_bend_springs_back() {
        let mut e = eng();
        let t = Instant::now();
        assert_eq!(midi(&e.handle(InputEvent::Strip { pos: 200 }, t)), vec![vec![0xE0, 0x7F, 0x7F]]);
        assert_eq!(midi(&e.handle(InputEvent::Strip { pos: 0 }, t)), vec![vec![0xE0, 0x00, 0x40]]);
    }

    #[test]
    fn encoder_relative_cc_mode_still_works() {
        let mut c = Config::default();
        c.encoder.mode = EncoderMode::CcRelative;
        let mut e = Engine::new(c, Session::default());
        let fx = e.handle(InputEvent::Encoder { delta: -1, pos: 3 }, Instant::now());
        assert_eq!(midi(&fx), vec![vec![0xB0, 14, 63]]);
    }

    #[test]
    fn release_all_unsticks_everything() {
        let mut c = Config::default();
        c.bindings.insert("search".into(), Action::Key { keys: "Space".into() });
        let mut e = Engine::new(c, Session::default());
        let t = Instant::now();
        e.handle(InputEvent::Pad { idx: 0, value: 3000 }, t);
        e.handle(InputEvent::Button { bit: button_index("search").unwrap(), down: true }, t);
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
        assert_eq!(l[PAD_LED_BASE + 12], 7, "held pad: group A red (1) at brightness 3");
        let pad_mode = button_index("pad_mode").unwrap() as usize;
        assert_eq!(l[pad_mode], 127, "active pad mode lit");
        assert_eq!(l[STRIP_LED_BASE + 12], 125, "pitch bend centre marker");
    }
}

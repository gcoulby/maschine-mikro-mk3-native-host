//! User configuration (TOML). Lives in %APPDATA%\mikro-mk3\config.toml.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::protocol::{BUTTON_NAMES, ENCODER_TOUCH_BIT, SHIFT_BIT};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Key combo, e.g. "Space", "Ctrl+Shift+S". Held while the button is held.
    Key { keys: String },
    /// MIDI CC. `off` = value on release (None = send nothing on release).
    Cc { cc: u8, on: u8, off: Option<u8> },
    /// MIDI note, on while held.
    Note { note: u8, velocity: u8 },
    /// The button's Maschine function (see `MASCHINE_FUNCTIONS`).
    Maschine,
}

impl Action {
    pub fn describe(&self) -> String {
        match self {
            Action::Key { keys } => format!("KEY {keys}"),
            Action::Cc { cc, .. } => format!("CC {cc}"),
            Action::Note { note, .. } => format!("NOTE {note}"),
            Action::Maschine => "MASCHINE".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiConfig {
    /// Case-insensitive substring of the output port name ("" = no MIDI).
    pub port: String,
    /// MIDI channel 1..=16 for CC/note bindings and Control mode.
    pub channel: u8,
    /// How notes are spread over channels. Group channels are set per group.
    pub routing: Routing,
}

/// Note routing. Maschine plays samples; over MIDI a "sound" is a channel and
/// a note, so this picks which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Routing {
    /// Pad mode on the group channel, keyboard/chords on the group keys channel.
    #[default]
    Split,
    /// Sound (pad) N on channel N; keyboard/chords play the selected sound's channel.
    PerSound,
    /// Everything a group plays on its channel.
    PerGroup,
}

impl Default for MidiConfig {
    fn default() -> Self {
        Self { port: "loopMIDI".into(), channel: 1, routing: Routing::Split }
    }
}

/// Control mode (PLUG-IN): CC numbers for the 8 parameters and 8 macros.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlConfig {
    pub ccs: [u8; 8],
    pub macro_ccs: [u8; 8],
}

impl Default for ControlConfig {
    fn default() -> Self {
        Self { ccs: [70, 71, 72, 73, 74, 75, 76, 77], macro_ccs: [102, 103, 104, 105, 106, 107, 108, 109] }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransportConfig {
    /// Send MIDI clock (24 ppqn) so other apps can follow the tempo.
    pub send_clock: bool,
    /// Send MIDI Start/Stop with PLAY/STOP.
    pub send_start_stop: bool,
    /// Metronome output: notes on this channel (accent = note + 12).
    pub metronome_channel: u8,
    pub metronome_note: u8,
    /// Snap recorded notes to the step grid.
    pub record_quantize: bool,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self { send_clock: true, send_start_stop: true, metronome_channel: 16, metronome_note: 60, record_quantize: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadConfig {
    /// MIDI note per pad number 1..=16 (1 = bottom-left, row by row upward).
    pub notes: [u8; 16],
    /// Raw pressure (0..=4095) that starts a note. Pads 2/6 rest at ~5-40 on
    /// the reference unit (protocol.md 3.1b), so keep this well above that.
    pub on_threshold: u16,
    /// Pressure below which the note ends (hysteresis; must be < on_threshold).
    pub off_threshold: u16,
    /// Curve exponent: 1 = linear, <1 = more sensitive, >1 = harder.
    pub velocity_curve: f32,
    pub velocity_min: u8,
    pub velocity_max: u8,
    /// Wait this long after onset and use the peak (0 = first value, lowest latency).
    pub velocity_window_ms: u16,
    /// Send polyphonic aftertouch while held.
    pub aftertouch: bool,
}

impl Default for PadConfig {
    fn default() -> Self {
        let mut notes = [0u8; 16];
        for (i, n) in notes.iter_mut().enumerate() {
            *n = 36 + i as u8;
        }
        Self {
            notes,
            on_threshold: 200,
            off_threshold: 120,
            velocity_curve: 1.0,
            velocity_min: 1,
            velocity_max: 127,
            velocity_window_ms: 0,
            aftertouch: false,
        }
    }
}

/// What the strip sends is chosen live with PITCH / MOD / PERFORM / NOTES
/// (session state). These are the CC numbers for MOD and PERFORM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StripConfig {
    pub mod_cc: u8,
    pub perform_cc: u8,
}

impl Default for StripConfig {
    fn default() -> Self {
        Self { mod_cc: 1, perform_cc: 11 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncoderMode {
    Off,
    /// Edit the parameter on the Mikro's screen (Maschine behaviour).
    Maschine,
    /// Relative CC, binary offset: 64 + delta.
    CcRelative,
    /// Use the `encoder_cw` / `encoder_ccw` bindings (one tap per detent).
    Bindings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EncoderConfig {
    pub mode: EncoderMode,
    pub cc: u8,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self { mode: EncoderMode::Maschine, cc: 14 }
    }
}

/// Raw LED values (0..=127). The colour/brightness encoding is still a
/// HYPOTHESIS (protocol.md 3.2), so these are tunable. Defaults are values NI
/// itself was seen sending.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LedConfig {
    pub button_off: u8,
    pub button_bound: u8,
    pub button_on: u8,
    /// Pad off (also unlit steps).
    pub pad_idle: u8,
    /// Colour index (0..=16, protocol.md 3.2) for each group A..H.
    pub group_colours: [u8; 8],
    /// Brightness step (0..=3) for dim / medium / bright pads.
    pub pad_brightness: [u8; 3],
    /// Pad LED value by velocity quarter (soft .. hard).
    pub pad_levels: [u8; 4],
    pub strip_on: u8,
    pub strip_idle: u8,
}

impl Default for LedConfig {
    fn default() -> Self {
        Self {
            button_off: 0,
            button_bound: 125,
            button_on: 127,
            pad_idle: 0,
            group_colours: [1, 3, 5, 7, 9, 11, 13, 15],
            pad_brightness: [0, 1, 3],
            pad_levels: [124, 125, 126, 127],
            strip_on: 127,
            strip_idle: 125,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// File format version (2 = Maschine functions). Missing = 1.
    #[serde(default = "v1")]
    pub version: u32,
    pub midi: MidiConfig,
    pub transport: TransportConfig,
    pub control: ControlConfig,
    pub pads: PadConfig,
    pub strip: StripConfig,
    pub encoder: EncoderConfig,
    pub leds: LedConfig,
    /// Normal layer: control name -> action. Names: see `bindable_names()`.
    pub bindings: BTreeMap<String, Action>,
    /// Used while SHIFT is held. Falls back to nothing (not to `bindings`).
    pub bindings_shift: BTreeMap<String, Action>,
}

impl Default for Config {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        // Every button sends a momentary CC (20 + bit index) so a DAW can MIDI-learn it.
        for (bit, name) in BUTTON_NAMES.iter().enumerate() {
            let bit = bit as u8;
            if bit == SHIFT_BIT || bit == ENCODER_TOUCH_BIT {
                continue;
            }
            bindings.insert(name.to_string(), Action::Cc { cc: 20 + bit, on: 127, off: Some(0) });
        }
        // Buttons with a Maschine function use it.
        for (name, _) in MASCHINE_FUNCTIONS {
            bindings.insert(name.to_string(), Action::Maschine);
        }
        let bindings_shift = BTreeMap::new();

        Self {
            version: CONFIG_VERSION,
            midi: MidiConfig::default(),
            transport: TransportConfig::default(),
            control: ControlConfig::default(),
            pads: PadConfig::default(),
            strip: StripConfig::default(),
            encoder: EncoderConfig::default(),
            leds: LedConfig::default(),
            bindings,
            bindings_shift,
        }
    }
}

pub const CONFIG_VERSION: u32 = 2;

fn v1() -> u32 {
    1
}

/// Controls with a built-in Maschine function, and what it does.
pub const MASCHINE_FUNCTIONS: &[(&str, &str)] = &[
    ("pad_mode", "Pad mode: each pad plays one sound."),
    ("keyboard", "Keyboard mode: the selected sound across the pads, in the chosen scale from the root note."),
    ("chords", "Chords mode: each pad plays a chord (Harmonizer in the scale, or a Chord Set)."),
    ("step", "Step mode: the pads become 16 steps of the selected sound."),
    ("fixed_vel", "Fixed velocity on/off. SHIFT: 16 velocities of the selected sound (pad mode)."),
    ("note_repeat", "Hold with pads for note repeat (pad mode) or arpeggio (keyboard/chords). Turn the encoder for the rate. SHIFT: latch."),
    ("play", "Start / stop the sequencer."),
    ("rec", "Record into the pattern (starts playback if stopped). SHIFT: one-bar count-in."),
    ("stop", "Stop and go back to the start."),
    ("restart", "Restart the pattern from the top."),
    ("erase", "Hold with a pad to erase that sound's notes. On pattern pads: clear the pattern."),
    ("tap", "Tap the tempo. SHIFT: metronome on/off."),
    ("follow", "Step pages follow the playhead."),
    ("volume", "Encoder edits volume (CC 7), or the velocity of held steps."),
    ("swing", "Encoder edits swing, or nudges held steps."),
    ("tempo", "Encoder edits tempo, or tunes held steps."),
    ("left", "Previous parameter on the screen."),
    ("right", "Next parameter on the screen."),
    ("pitch", "Strip sends pitch bend."),
    ("mod", "Strip sends the mod wheel."),
    ("perform", "Strip sends the perform CC."),
    ("notes", "Strip strums the notes on the pads."),
    ("select", "Hold with a pad to select that sound without playing it."),
    ("mute", "Pads mute sounds in the sequencer. Tap to latch, hold for momentary."),
    ("solo", "Pads solo sounds in the sequencer. Tap to latch, hold for momentary."),
    ("pattern", "Pads pick one of 16 patterns. With ERASE: clear it. With DUPLICATE: copy the current pattern there."),
    ("duplicate", "Press a pad, then another, to copy a sound's notes. In Pattern/Scene mode, copies there. SHIFT: double the pattern."),
    ("group", "Hold and press pads 9-16 to pick group A-H. With MUTE/SOLO: mute/solo groups. SHIFT: Step mode."),
    ("scene", "Pads pick one of 16 scenes (which pattern each group plays). An empty pad stores the current one."),
    ("events", "Pads pick a sound; the encoder moves, tunes, re-velocities or lengthens all its notes."),
    ("variation", "Pads apply Humanize or Random (choose with the arrows) to that sound's notes."),
    ("plugin", "Control mode: the encoder sends 8 CC parameters (arrows to page). SHIFT: 8 macros."),
    ("auto", "Hold and move the strip or encoder to record automation while playing."),
    ("lock", "Store a snapshot of the control values; press again to recall it. SHIFT: forget it."),
    ("maschine", "Sends its CC. SHIFT: MIDI mode (pads and buttons send plain notes and CCs)."),
];

pub fn maschine_function(name: &str) -> Option<&'static str> {
    MASCHINE_FUNCTIONS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d)
}

/// Names usable as binding keys: all buttons except SHIFT (the layer key) and
/// encoder touch, plus the two virtual encoder directions.
pub fn bindable_names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = BUTTON_NAMES
        .iter()
        .enumerate()
        .filter(|(i, _)| *i as u8 != SHIFT_BIT && *i as u8 != ENCODER_TOUCH_BIT)
        .map(|(_, n)| *n)
        .collect();
    v.push("encoder_cw");
    v.push("encoder_ccw");
    v
}

impl Config {
    /// Fix values a hand-edited file may get wrong. Returns warnings.
    pub fn sanitize(&mut self) -> Vec<String> {
        let mut w = vec![];
        if !(1..=16).contains(&self.midi.channel) {
            w.push(format!("midi.channel {} out of range, using 1", self.midi.channel));
            self.midi.channel = 1;
        }
        let p = &mut self.pads;
        p.on_threshold = p.on_threshold.clamp(1, 4000);
        if p.off_threshold >= p.on_threshold {
            w.push("pads.off_threshold must be below on_threshold; adjusted".into());
            p.off_threshold = p.on_threshold / 2;
        }
        if !(0.1..=5.0).contains(&p.velocity_curve) || p.velocity_curve.is_nan() {
            w.push("pads.velocity_curve out of 0.1..5.0, using 1.0".into());
            p.velocity_curve = 1.0;
        }
        p.velocity_min = p.velocity_min.clamp(1, 127);
        p.velocity_max = p.velocity_max.clamp(p.velocity_min, 127);
        p.velocity_window_ms = p.velocity_window_ms.min(50);
        for n in p.notes.iter_mut() {
            *n = (*n).min(127);
        }
        for v in self.control.ccs.iter_mut().chain(self.control.macro_ccs.iter_mut()) {
            *v = (*v).min(127);
        }
        for c in self.leds.group_colours.iter_mut() {
            *c = (*c).min(crate::perform::MAX_COLOUR);
        }
        for b in self.leds.pad_brightness.iter_mut() {
            *b = (*b).min(3);
        }
        self.transport.metronome_channel = self.transport.metronome_channel.clamp(1, 16);
        self.transport.metronome_note = self.transport.metronome_note.min(115);
        let valid = bindable_names();
        for (layer, map) in [("bindings", &mut self.bindings), ("bindings_shift", &mut self.bindings_shift)] {
            let bad: Vec<String> = map.keys().filter(|k| !valid.contains(&k.as_str())).cloned().collect();
            for k in bad {
                w.push(format!("{layer}.{k}: unknown control, ignored"));
                map.remove(&k);
            }
            let no_fn: Vec<String> =
                map.iter().filter(|(k, a)| **a == Action::Maschine && maschine_function(k).is_none()).map(|(k, _)| k.clone()).collect();
            for k in no_fn {
                w.push(format!("{layer}.{k}: has no Maschine function, ignored"));
                map.remove(&k);
            }
        }
        w
    }

    /// Upgrade a v1 file: buttons still on their v1 default binding get their
    /// Maschine function. Anything the user changed is kept.
    pub fn migrate(&mut self) -> Option<String> {
        if self.version >= CONFIG_VERSION {
            return None;
        }
        let mut changed = 0;
        for (name, _) in MASCHINE_FUNCTIONS {
            let Some(bit) = crate::protocol::button_index(name) else { continue };
            let v1 = match *name {
                "play" => Action::Key { keys: "Space".into() },
                "left" => Action::Key { keys: "Left".into() },
                "right" => Action::Key { keys: "Right".into() },
                _ => Action::Cc { cc: 20 + bit, on: 127, off: Some(0) },
            };
            if self.bindings.get(*name).map_or(true, |a| *a == v1) {
                self.bindings.insert(name.to_string(), Action::Maschine);
                changed += 1;
            }
        }
        for (name, keys) in [("left", "Ctrl+Z"), ("right", "Ctrl+Y"), ("encoder_cw", "Right"), ("encoder_ccw", "Left")] {
            if self.bindings_shift.get(name) == Some(&Action::Key { keys: keys.into() }) {
                self.bindings_shift.remove(name);
            }
        }
        if self.encoder.mode == EncoderMode::CcRelative && self.encoder.cc == 14 {
            self.encoder.mode = EncoderMode::Maschine;
        }
        self.version = CONFIG_VERSION;
        Some(format!("config upgraded: {changed} buttons now use their Maschine function"))
    }

    pub fn path() -> PathBuf {
        // Windows: %APPDATA%\mikro-mk3. macOS: ~/Library/Application Support/mikro-mk3.
        #[cfg(target_os = "macos")]
        let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
        #[cfg(not(target_os = "macos"))]
        let base = std::env::var_os("APPDATA").map(PathBuf::from);
        base.unwrap_or_else(|| PathBuf::from(".")).join("mikro-mk3").join("config.toml")
    }

    /// Load from disk, creating the file with defaults if it does not exist.
    pub fn load_or_create() -> anyhow::Result<(Config, Vec<String>)> {
        let path = Self::path();
        if !path.exists() {
            let cfg = Config::default();
            cfg.save()?;
            return Ok((cfg, vec![format!("created default config at {}", path.display())]));
        }
        let text = std::fs::read_to_string(&path)?;
        let mut cfg: Config = toml::from_str(&text)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        let mut w = vec![];
        if let Some(m) = cfg.migrate() {
            w.push(m);
            cfg.sanitize();
            cfg.save()?;
        }
        w.extend(cfg.sanitize());
        Ok((cfg, w))
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let header = "# Maschine Mikro MK3 app config. Edit freely; the app reloads on save.\n\
                      # Binding names: see the Controls tab, or docs/protocol.md 3.1a.\n\n";
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, format!("{header}{}", toml::to_string(self)?))?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_roundtrips_through_toml() {
        let c = Config::default();
        let s = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&s).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let c: Config = toml::from_str("[midi]\nchannel = 10\n").unwrap();
        assert_eq!(c.midi.channel, 10);
        assert_eq!(c.pads.notes[0], 36);
    }

    #[test]
    fn v1_file_migrates_untouched_buttons_only() {
        let mut c: Config = toml::from_str(
            "[bindings.play]\ntype = \"key\"\nkeys = \"Space\"\n[bindings.rec]\ntype = \"key\"\nkeys = \"R\"\n",
        )
        .unwrap();
        assert_eq!(c.version, 1);
        assert!(c.migrate().is_some());
        assert_eq!(c.bindings["play"], Action::Maschine);
        assert_eq!(c.bindings["rec"], Action::Key { keys: "R".into() }, "user change kept");
        assert_eq!(c.version, CONFIG_VERSION);
    }

    #[test]
    fn sanitize_fixes_bad_values() {
        let mut c = Config::default();
        c.pads.off_threshold = 500;
        c.bindings.insert("nonsense".into(), Action::Key { keys: "A".into() });
        let w = c.sanitize();
        assert!(c.pads.off_threshold < c.pads.on_threshold);
        assert!(!c.bindings.contains_key("nonsense"));
        assert_eq!(w.len(), 2);
    }
}

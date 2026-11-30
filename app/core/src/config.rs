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
}

impl Action {
    pub fn describe(&self) -> String {
        match self {
            Action::Key { keys } => format!("KEY {keys}"),
            Action::Cc { cc, .. } => format!("CC {cc}"),
            Action::Note { note, .. } => format!("NOTE {note}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiConfig {
    /// Case-insensitive substring of the output port name ("" = no MIDI).
    pub port: String,
    /// MIDI channel 1..=16.
    pub channel: u8,
}

impl Default for MidiConfig {
    fn default() -> Self {
        Self { port: "loopMIDI".into(), channel: 1 }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripMode {
    Off,
    /// Pitch bend, springs back to centre on release.
    PitchBend,
    /// Control change, holds the last value.
    Cc,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StripConfig {
    pub mode: StripMode,
    pub cc: u8,
}

impl Default for StripConfig {
    fn default() -> Self {
        Self { mode: StripMode::PitchBend, cc: 1 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncoderMode {
    Off,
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
        Self { mode: EncoderMode::CcRelative, cc: 14 }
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
    pub pad_idle: u8,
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
            pad_levels: [124, 125, 126, 127],
            strip_on: 127,
            strip_idle: 125,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub midi: MidiConfig,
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
        // A few universal keyboard shortcuts.
        bindings.insert("play".into(), Action::Key { keys: "Space".into() });
        bindings.insert("left".into(), Action::Key { keys: "Left".into() });
        bindings.insert("right".into(), Action::Key { keys: "Right".into() });

        let mut bindings_shift = BTreeMap::new();
        bindings_shift.insert("left".into(), Action::Key { keys: "Ctrl+Z".into() });
        bindings_shift.insert("right".into(), Action::Key { keys: "Ctrl+Y".into() });
        bindings_shift.insert("encoder_cw".into(), Action::Key { keys: "Right".into() });
        bindings_shift.insert("encoder_ccw".into(), Action::Key { keys: "Left".into() });

        Self {
            midi: MidiConfig::default(),
            pads: PadConfig::default(),
            strip: StripConfig::default(),
            encoder: EncoderConfig::default(),
            leds: LedConfig::default(),
            bindings,
            bindings_shift,
        }
    }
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
        let valid = bindable_names();
        for (layer, map) in [("bindings", &mut self.bindings), ("bindings_shift", &mut self.bindings_shift)] {
            let bad: Vec<String> = map.keys().filter(|k| !valid.contains(&k.as_str())).cloned().collect();
            for k in bad {
                w.push(format!("{layer}.{k}: unknown control, ignored"));
                map.remove(&k);
            }
        }
        w
    }

    pub fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("mikro-mk3").join("config.toml")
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
        let w = cfg.sanitize();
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

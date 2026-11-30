//! Performance session: pad mode, scale/chord settings, tempo, groups,
//! patterns and scenes. Changed live from the hardware (and the UI), so it
//! lives apart from the user config. Saved to %APPDATA%\mikro-mk3\session.json.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::music::{ArpType, ChordMode, BAR};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PadMode {
    /// Each pad is one sound (drum kit).
    #[default]
    Pad,
    /// Pads play the selected sound chromatically / in a scale from the root.
    Keyboard,
    /// Each pad plays a chord.
    Chords,
    /// Pads are 16 steps of the selected sound.
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StripFn {
    Off,
    #[default]
    Pitch,
    Mod,
    Perform,
    /// Strum the notes on the pads.
    Notes,
}

/// One note event in a pattern. Times are in ticks (music::PPQN per quarter).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub tick: u32,
    pub len: u32,
    /// Sound (pad) 0..16 the event belongs to.
    pub sound: u8,
    /// Pitched note (keyboard/chords). None = the sound's own note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<u8>,
    pub vel: u8,
    /// Played in Keyboard/Chords (goes to the keys channel in split routing).
    /// A tuned drum step has a note but stays on the drum channel.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keys: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Recorded controller movement (AUTO). `cc` 128 = pitch bend (value 0..16383).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoEvent {
    pub tick: u32,
    pub ch: u8,
    pub cc: u8,
    pub value: u16,
}

pub const AUTO_BEND: u8 = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    /// Length in ticks.
    pub length: u32,
    pub events: Vec<Event>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto: Vec<AutoEvent>,
}

impl Default for Pattern {
    fn default() -> Self {
        Self { length: BAR, events: vec![], auto: vec![] }
    }
}

impl Pattern {
    pub fn is_empty(&self) -> bool {
        self.events.is_empty() && self.auto.is_empty()
    }
}

pub const PATTERN_SLOTS: usize = 16;
pub const GROUPS: usize = 8;
pub const SCENE_SLOTS: usize = 16;
pub const MAX_LENGTH: u32 = BAR * 8;

/// A group: an instrument with its own sounds, patterns and MIDI channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    /// MIDI channel 1..=16 for pad-mode notes (and everything, in per-group routing).
    pub channel: u8,
    /// MIDI channel 1..=16 for keyboard/chords notes in split routing.
    pub keys_channel: u8,
    pub pattern: usize,
    pub patterns: Vec<Pattern>,
    pub selected_sound: u8,
    pub mutes: [bool; 16],
    pub solos: [bool; 16],
    pub muted: bool,
    pub soloed: bool,
}

impl Group {
    fn new(i: usize) -> Self {
        Self {
            channel: i as u8 + 1,
            keys_channel: i as u8 + 9,
            pattern: 0,
            patterns: vec![Pattern::default(); PATTERN_SLOTS],
            selected_sound: 0,
            mutes: [false; 16],
            solos: [false; 16],
            muted: false,
            soloed: false,
        }
    }

    pub fn current(&self) -> &Pattern {
        &self.patterns[self.pattern]
    }

    pub fn has_content(&self) -> bool {
        self.patterns.iter().any(|p| !p.is_empty())
    }
}

impl Default for Group {
    fn default() -> Self {
        Group::new(0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub mode: PadMode,
    pub fixed_vel: bool,
    pub fixed_velocity: u8,
    /// 16 Velocities (pad mode): every pad plays the selected sound at a different velocity.
    pub sixteen_vel: bool,
    /// Pad mode transpose in semitones (SHIFT + pads 13-16).
    pub pad_transpose: i8,
    /// Keyboard/chords root note (pad 1). NI default C3 = 60.
    pub root: u8,
    pub scale: usize,
    pub chord_mode: ChordMode,
    pub chord_type: usize,
    pub chord_set: usize,
    /// Chord position: 0 root, +n / -n inversions.
    pub chord_position: i8,
    pub chord_auto: bool,
    pub repeat_rate: usize,
    pub arp_type: ArpType,
    pub bpm: f32,
    /// 0..=100 %. Delays every second 16th by up to half a 16th.
    pub swing: u8,
    pub strip: StripFn,
    pub metronome: bool,
    pub follow: bool,
    pub step_grid: usize,
    pub step_page: u8,
    /// Step mode: a new step is selected so the encoder edits its note.
    /// Off: tapping a pad only adds or removes the step.
    pub step_edit: bool,
    /// Main volume (CC 7) last sent with the VOLUME quick edit.
    pub volume: u8,
    /// Control mode (PLUG-IN) values: bank 0 = parameters, bank 1 = macros.
    pub controls: [[u8; 8]; 2],
    /// Variation amounts, 0..=100.
    pub humanize: u8,
    pub random: u8,
    /// Focused group 0..8 (A..H).
    pub group: usize,
    pub groups: Vec<Group>,
    /// Scenes: the pattern each group plays.
    pub scenes: Vec<Option<Vec<usize>>>,
    pub scene: Option<usize>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            mode: PadMode::Pad,
            fixed_vel: false,
            fixed_velocity: 100,
            sixteen_vel: false,
            pad_transpose: 0,
            root: 60,
            scale: 0,
            chord_mode: ChordMode::Harmonizer,
            chord_type: 0,
            chord_set: 0,
            chord_position: 0,
            chord_auto: true,
            repeat_rate: 4,
            arp_type: ArpType::Up,
            bpm: 120.0,
            swing: 0,
            strip: StripFn::Pitch,
            metronome: false,
            follow: true,
            step_grid: 1,
            step_page: 0,
            step_edit: true,
            volume: 100,
            controls: [[64; 8]; 2],
            humanize: 30,
            random: 40,
            group: 0,
            groups: (0..GROUPS).map(Group::new).collect(),
            scenes: vec![None; SCENE_SLOTS],
            scene: None,
        }
    }
}

impl Session {
    pub fn sanitize(&mut self) {
        let n = self.groups.len();
        for i in n..GROUPS {
            self.groups.push(Group::new(i));
        }
        self.groups.truncate(GROUPS);
        self.group = self.group.min(GROUPS - 1);
        self.scenes.resize(SCENE_SLOTS, None);
        for sc in self.scenes.iter_mut().flatten() {
            sc.resize(GROUPS, 0);
            for p in sc.iter_mut() {
                *p = (*p).min(PATTERN_SLOTS - 1);
            }
        }
        self.scene = self.scene.filter(|s| *s < SCENE_SLOTS);
        self.scale = self.scale.min(crate::music::SCALES.len() - 1);
        self.chord_set = self.chord_set.min(crate::music::CHORD_SETS.len() - 1);
        self.chord_type = self.chord_type.min(crate::music::chord_type_count(self.scale) - 1);
        self.chord_position = self.chord_position.clamp(-4, 4);
        self.repeat_rate = self.repeat_rate.min(crate::music::RATES.len() - 1);
        self.step_grid = self.step_grid.min(crate::music::GRIDS.len() - 1);
        self.bpm = if self.bpm.is_finite() { self.bpm.clamp(20.0, 300.0) } else { 120.0 };
        self.swing = self.swing.min(100);
        self.root = self.root.min(115);
        self.fixed_velocity = self.fixed_velocity.clamp(1, 127);
        self.volume = self.volume.min(127);
        self.pad_transpose = self.pad_transpose.clamp(-48, 48);
        self.humanize = self.humanize.min(100);
        self.random = self.random.min(100);
        for b in self.controls.iter_mut() {
            for v in b.iter_mut() {
                *v = (*v).min(127);
            }
        }
        for g in &mut self.groups {
            g.channel = g.channel.clamp(1, 16);
            g.keys_channel = g.keys_channel.clamp(1, 16);
            g.patterns.resize(PATTERN_SLOTS, Pattern::default());
            g.pattern = g.pattern.min(PATTERN_SLOTS - 1);
            g.selected_sound = g.selected_sound.min(15);
            for p in &mut g.patterns {
                p.length = p.length.clamp(crate::music::PPQN, MAX_LENGTH);
                let len = p.length;
                p.events.retain(|e| e.tick < len && e.sound < 16 && e.note.map_or(true, |n| n <= 127));
                for e in &mut p.events {
                    e.vel = e.vel.clamp(1, 127);
                    e.len = e.len.max(1);
                }
                p.auto.retain(|a| a.tick < len && a.ch < 16 && (a.cc <= AUTO_BEND));
            }
        }
    }

    /// The focused group.
    pub fn g(&self) -> &Group {
        &self.groups[self.group]
    }

    pub fn gm(&mut self) -> &mut Group {
        let i = self.group;
        &mut self.groups[i]
    }

    /// The focused group's current pattern.
    pub fn current(&self) -> &Pattern {
        self.g().current()
    }

    pub fn current_mut(&mut self) -> &mut Pattern {
        let g = self.gm();
        let i = g.pattern;
        &mut g.patterns[i]
    }

    pub fn path() -> PathBuf {
        crate::config::Config::path().with_file_name("session.json")
    }

    pub fn load() -> Session {
        let mut s = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|t| serde_json::from_str::<Session>(&t).ok())
            .unwrap_or_default();
        s.sanitize();
        s
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string(self)?)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

pub fn group_name(i: usize) -> char {
    (b'A' + i as u8) as char
}

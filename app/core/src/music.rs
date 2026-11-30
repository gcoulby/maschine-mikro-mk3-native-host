//! Music theory tables: scales, chords, note values.
//!
//! The behaviour (pad 1 = root, scale degrees across the pads, Harmonizer and
//! Chord Set modes, chord positions) follows the Maschine Mikro MK3 manual,
//! "Scale and Chord Parameters". The scale and chord interval tables are
//! standard theory, not copied data.

/// Internal sequencer resolution, ticks per quarter note.
pub const PPQN: u32 = 96;
/// One 4/4 bar.
pub const BAR: u32 = PPQN * 4;

pub struct Scale {
    pub name: &'static str,
    /// Short name for the 128 px display.
    pub short: &'static str,
    pub steps: &'static [u8],
}

pub const SCALES: &[Scale] = &[
    Scale { name: "Chromatic", short: "CHROMATIC", steps: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] },
    Scale { name: "Major", short: "MAJOR", steps: &[0, 2, 4, 5, 7, 9, 11] },
    Scale { name: "Minor", short: "MINOR", steps: &[0, 2, 3, 5, 7, 8, 10] },
    Scale { name: "Harmonic minor", short: "HARM MIN", steps: &[0, 2, 3, 5, 7, 8, 11] },
    Scale { name: "Melodic minor", short: "MEL MIN", steps: &[0, 2, 3, 5, 7, 9, 11] },
    Scale { name: "Major pentatonic", short: "MAJ PENT", steps: &[0, 2, 4, 7, 9] },
    Scale { name: "Minor pentatonic", short: "MIN PENT", steps: &[0, 3, 5, 7, 10] },
    Scale { name: "Blues", short: "BLUES", steps: &[0, 3, 5, 6, 7, 10] },
    Scale { name: "Dorian", short: "DORIAN", steps: &[0, 2, 3, 5, 7, 9, 10] },
    Scale { name: "Phrygian", short: "PHRYGIAN", steps: &[0, 1, 3, 5, 7, 8, 10] },
    Scale { name: "Lydian", short: "LYDIAN", steps: &[0, 2, 4, 6, 7, 9, 11] },
    Scale { name: "Mixolydian", short: "MIXOLYD", steps: &[0, 2, 4, 5, 7, 9, 10] },
    Scale { name: "Locrian", short: "LOCRIAN", steps: &[0, 1, 3, 5, 6, 8, 10] },
    Scale { name: "Phrygian dominant", short: "PHRYG DOM", steps: &[0, 1, 4, 5, 7, 8, 10] },
    Scale { name: "Double harmonic", short: "DBL HARM", steps: &[0, 1, 4, 5, 7, 8, 11] },
    Scale { name: "Hungarian minor", short: "HUNG MIN", steps: &[0, 2, 3, 6, 7, 8, 11] },
    Scale { name: "Whole tone", short: "WHOLE TN", steps: &[0, 2, 4, 6, 8, 10] },
    Scale { name: "Diminished (H-W)", short: "DIM H-W", steps: &[0, 1, 3, 4, 6, 7, 9, 10] },
    Scale { name: "Diminished (W-H)", short: "DIM W-H", steps: &[0, 2, 3, 5, 6, 8, 9, 11] },
    Scale { name: "Bebop major", short: "BEBOP MAJ", steps: &[0, 2, 4, 5, 7, 8, 9, 11] },
    Scale { name: "Japanese (In)", short: "JAPANESE", steps: &[0, 1, 5, 7, 8] },
    Scale { name: "Hirajoshi", short: "HIRAJOSHI", steps: &[0, 2, 3, 7, 8] },
];

/// Note for pad `i` (0..16) in keyboard mode: pad 1 = root, then up the scale.
pub fn scale_note(root: u8, scale: usize, i: usize) -> Option<u8> {
    let s = SCALES.get(scale).unwrap_or(&SCALES[0]).steps;
    let n = root as i32 + 12 * (i / s.len()) as i32 + s[i % s.len()] as i32;
    (0..=127).contains(&n).then_some(n as u8)
}

/// Is `note` the scale root (any octave)?
pub fn is_root(root: u8, note: u8) -> bool {
    note % 12 == root % 12
}

pub struct ChordType {
    pub name: &'static str,
    pub short: &'static str,
    /// Chromatic: semitones above the played note. Scale: scale degrees above it.
    pub add: &'static [u8],
}

/// Harmonizer with the Chromatic scale: semitones above the played note.
pub const CHORDS_CHROMATIC: &[ChordType] = &[
    ChordType { name: "Major", short: "MAJOR", add: &[4, 7] },
    ChordType { name: "Minor", short: "MINOR", add: &[3, 7] },
    ChordType { name: "Octave", short: "OCTAVE", add: &[12] },
    ChordType { name: "Perfect 4th", short: "PERFECT 4", add: &[5] },
    ChordType { name: "Perfect 5th", short: "PERFECT 5", add: &[7] },
    ChordType { name: "Suspended 4th", short: "SUS 4", add: &[5, 7] },
    ChordType { name: "Major 7th", short: "MAJ 7", add: &[4, 7, 11] },
    ChordType { name: "Minor 7th", short: "MIN 7", add: &[3, 7, 10] },
    ChordType { name: "Dominant 7th", short: "DOM 7", add: &[4, 7, 10] },
    ChordType { name: "Dominant 9th", short: "DOM 9", add: &[4, 7, 10, 14] },
    ChordType { name: "Minor 7th flat 5", short: "MIN7 B5", add: &[3, 6, 10] },
    ChordType { name: "Diminished 7th", short: "DIM 7", add: &[3, 6, 9] },
    ChordType { name: "Augmented", short: "AUGMENTED", add: &[4, 8] },
    ChordType { name: "Quartal", short: "QUARTAL", add: &[5, 10, 15] },
    ChordType { name: "Trichord", short: "TRICHORD", add: &[5, 11] },
];

/// Harmonizer with any other scale: scale degrees above the played note
/// (2 = a third, 4 = a fifth). 7 is the octave and is handled as +12.
pub const CHORDS_SCALE: &[ChordType] = &[
    ChordType { name: "1-3-5", short: "1-3-5", add: &[2, 4] },
    ChordType { name: "1-3-5-7", short: "1-3-5-7", add: &[2, 4, 6] },
    ChordType { name: "Octave", short: "OCTAVE", add: &[7] },
    ChordType { name: "1-3", short: "1-3", add: &[2] },
    ChordType { name: "1-5", short: "1-5", add: &[4] },
    ChordType { name: "1-4-5", short: "1-4-5", add: &[3, 4] },
    ChordType { name: "1-4-7", short: "1-4-7", add: &[3, 6] },
];

/// A chord in a chord set: semitone offset from the root plus intervals.
pub type SetChord = (u8, &'static [u8]);

const MAJ: &[u8] = &[0, 4, 7];
const MIN: &[u8] = &[0, 3, 7];
const DIM: &[u8] = &[0, 3, 6];
const MAJ7: &[u8] = &[0, 4, 7, 11];
const MIN7: &[u8] = &[0, 3, 7, 10];
const DOM7: &[u8] = &[0, 4, 7, 10];
const HDIM7: &[u8] = &[0, 3, 6, 10];
const SUS2: &[u8] = &[0, 2, 7];
const SUS4: &[u8] = &[0, 5, 7];
const ADD9: &[u8] = &[0, 4, 7, 14];
const MIN9: &[u8] = &[0, 3, 7, 10, 14];

pub struct ChordSet {
    pub name: &'static str,
    pub short: &'static str,
    /// Up to 12 chords, on pads 1..12. Pads 13..16 are unused, as in the manual.
    pub chords: &'static [SetChord],
}

/// Our own sets (the manual's Major 1-8 / Minor 1-8 contents aren't reproduced).
pub const CHORD_SETS: &[ChordSet] = &[
    ChordSet {
        name: "Major triads",
        short: "MAJ TRIADS",
        chords: &[(0, MAJ), (2, MIN), (4, MIN), (5, MAJ), (7, MAJ), (9, MIN), (11, DIM), (12, MAJ), (14, MIN), (16, MIN), (17, MAJ), (19, MAJ)],
    },
    ChordSet {
        name: "Major sevenths",
        short: "MAJ 7THS",
        chords: &[(0, MAJ7), (2, MIN7), (4, MIN7), (5, MAJ7), (7, DOM7), (9, MIN7), (11, HDIM7), (12, MAJ7), (14, MIN7), (16, MIN7), (17, MAJ7), (19, DOM7)],
    },
    ChordSet {
        name: "Minor triads",
        short: "MIN TRIADS",
        chords: &[(0, MIN), (2, DIM), (3, MAJ), (5, MIN), (7, MIN), (8, MAJ), (10, MAJ), (12, MIN), (14, DIM), (15, MAJ), (17, MIN), (19, MIN)],
    },
    ChordSet {
        name: "Minor sevenths",
        short: "MIN 7THS",
        chords: &[(0, MIN7), (2, HDIM7), (3, MAJ7), (5, MIN7), (7, MIN7), (8, MAJ7), (10, DOM7), (12, MIN7), (14, HDIM7), (15, MAJ7), (17, MIN7), (19, DOM7)],
    },
    ChordSet {
        name: "Pop progressions",
        short: "POP",
        chords: &[(0, MAJ), (7, MAJ), (9, MIN), (5, MAJ), (9, MIN), (5, MAJ), (0, MAJ), (7, MAJ), (0, MAJ), (9, MIN), (5, MAJ), (7, MAJ)],
    },
    ChordSet {
        name: "Neo soul",
        short: "NEO SOUL",
        chords: &[(0, MAJ7), (2, MIN9), (4, MIN7), (5, MAJ7), (7, ADD9), (9, MIN9), (10, DOM7), (3, MAJ7), (5, SUS2), (7, SUS4), (8, MAJ7), (10, ADD9)],
    },
    ChordSet {
        name: "Jazz ii-V-I",
        short: "JAZZ II-V-I",
        chords: &[(2, MIN7), (7, DOM7), (0, MAJ7), (9, DOM7), (4, HDIM7), (9, DOM7), (2, MIN7), (7, DOM7), (5, MAJ7), (10, DOM7), (3, MAJ7), (8, DOM7)],
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChordMode {
    #[default]
    Harmonizer,
    ChordSet,
}

/// Root-position notes of the chord for pad `i` in chords mode.
pub fn chord_notes(root: u8, scale: usize, mode: ChordMode, chord_type: usize, chord_set: usize, i: usize) -> Vec<u8> {
    let clamp = |n: i32| (0..=127).contains(&n).then_some(n as u8);
    match mode {
        ChordMode::ChordSet => {
            let set = CHORD_SETS.get(chord_set).unwrap_or(&CHORD_SETS[0]);
            let Some(&(off, ivs)) = set.chords.get(i) else { return vec![] };
            ivs.iter().filter_map(|iv| clamp(root as i32 + off as i32 + *iv as i32)).collect()
        }
        ChordMode::Harmonizer => {
            let Some(base) = scale_note(root, scale, i) else { return vec![] };
            let mut v = vec![base];
            if scale == 0 {
                let ct = CHORDS_CHROMATIC.get(chord_type).unwrap_or(&CHORDS_CHROMATIC[0]);
                v.extend(ct.add.iter().filter_map(|a| clamp(base as i32 + *a as i32)));
            } else {
                let ct = CHORDS_SCALE.get(chord_type).unwrap_or(&CHORDS_SCALE[0]);
                for a in ct.add {
                    let n = if *a == 7 { Some(base.saturating_add(12)) } else { scale_note(root, scale, i + *a as usize) };
                    v.extend(n.filter(|n| *n <= 127));
                }
            }
            v
        }
    }
}

/// Number of chord types for the current mode/scale (for the encoder).
pub fn chord_type_count(scale: usize) -> usize {
    if scale == 0 { CHORDS_CHROMATIC.len() } else { CHORDS_SCALE.len() }
}

pub fn chord_type_name(scale: usize, t: usize) -> &'static str {
    if scale == 0 {
        CHORDS_CHROMATIC.get(t).map(|c| c.short).unwrap_or("?")
    } else {
        CHORDS_SCALE.get(t).map(|c| c.short).unwrap_or("?")
    }
}

/// Apply a chord position. `pos` = 0 root, +n moves the lowest note up an
/// octave n times, -n moves the highest down. `auto` picks the inversion
/// closest to `prev` (smoother movement between chords).
pub fn voice(mut notes: Vec<u8>, pos: i8, auto: bool, prev: &[u8]) -> Vec<u8> {
    notes.sort_unstable();
    let invert = |mut v: Vec<u8>, p: i8| -> Vec<u8> {
        for _ in 0..p.unsigned_abs() {
            v.sort_unstable();
            if p > 0 {
                if let Some(lo) = v.first_mut() {
                    if *lo <= 115 {
                        *lo += 12;
                    }
                }
            } else if let Some(hi) = v.last_mut() {
                if *hi >= 12 {
                    *hi -= 12;
                }
            }
        }
        v.sort_unstable();
        v
    };
    if auto && !prev.is_empty() && notes.len() > 1 {
        let centre = |v: &[u8]| v.iter().map(|&n| n as f32).sum::<f32>() / v.len() as f32;
        let target = centre(prev);
        let n = notes.len() as i8;
        return (-n..=n)
            .map(|p| invert(notes.clone(), p))
            .min_by(|a, b| (centre(a) - target).abs().total_cmp(&(centre(b) - target).abs()))
            .unwrap_or(notes);
    }
    invert(notes, pos)
}

/// Note repeat / arp rates.
pub struct Rate {
    pub name: &'static str,
    pub ticks: u32,
}

pub const RATES: &[Rate] = &[
    Rate { name: "1/4", ticks: PPQN },
    Rate { name: "1/4T", ticks: PPQN * 2 / 3 },
    Rate { name: "1/8", ticks: PPQN / 2 },
    Rate { name: "1/8T", ticks: PPQN / 3 },
    Rate { name: "1/16", ticks: PPQN / 4 },
    Rate { name: "1/16T", ticks: PPQN / 6 },
    Rate { name: "1/32", ticks: PPQN / 8 },
    Rate { name: "1/32T", ticks: PPQN / 12 },
];

/// Step sequencer grid sizes.
pub const GRIDS: &[Rate] = &[
    Rate { name: "1/8", ticks: PPQN / 2 },
    Rate { name: "1/16", ticks: PPQN / 4 },
    Rate { name: "1/32", ticks: PPQN / 8 },
    Rate { name: "1/8T", ticks: PPQN / 3 },
    Rate { name: "1/16T", ticks: PPQN / 6 },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ArpType {
    #[default]
    Up,
    Down,
    UpDown,
    Played,
    Chord,
    Random,
}

pub const ARP_TYPES: [ArpType; 6] = [ArpType::Up, ArpType::Down, ArpType::UpDown, ArpType::Played, ArpType::Chord, ArpType::Random];

impl ArpType {
    pub fn short(self) -> &'static str {
        match self {
            ArpType::Up => "UP",
            ArpType::Down => "DOWN",
            ArpType::UpDown => "UP-DOWN",
            ArpType::Played => "PLAYED",
            ArpType::Chord => "CHORD",
            ArpType::Random => "RANDOM",
        }
    }
}

const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// Note name, DAW/NI convention 60 = C3.
pub fn note_name(n: u8) -> String {
    format!("{}{}", NAMES[n as usize % 12], n as i32 / 12 - 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_pad_one_is_root_and_scale_wraps() {
        assert_eq!(scale_note(60, 0, 0), Some(60));
        assert_eq!(scale_note(60, 0, 15), Some(75));
        // C major: pad 8 (i=7) is the next C
        assert_eq!(scale_note(60, 1, 7), Some(72));
        // minor pentatonic, 5 notes: pad 6 = C4
        assert_eq!(scale_note(60, 6, 5), Some(72));
    }

    #[test]
    fn harmonizer_builds_diatonic_triads() {
        // C major, 1-3-5 on pad 2 (D) = D F A
        assert_eq!(chord_notes(60, 1, ChordMode::Harmonizer, 0, 0, 1), vec![62, 65, 69]);
        // chromatic major on pad 1 = C E G
        assert_eq!(chord_notes(60, 0, ChordMode::Harmonizer, 0, 0, 0), vec![60, 64, 67]);
    }

    #[test]
    fn chord_set_uses_only_twelve_pads() {
        assert!(!chord_notes(60, 0, ChordMode::ChordSet, 0, 0, 11).is_empty());
        assert!(chord_notes(60, 0, ChordMode::ChordSet, 0, 0, 12).is_empty());
    }

    #[test]
    fn positions_invert() {
        assert_eq!(voice(vec![60, 64, 67], 1, false, &[]), vec![64, 67, 72]);
        assert_eq!(voice(vec![60, 64, 67], -1, false, &[]), vec![55, 60, 64]);
        // auto: F major after C major should move little
        let f = voice(vec![65, 69, 72], 0, true, &[60, 64, 67]);
        assert_eq!(f, vec![60, 65, 69]);
    }

    #[test]
    fn note_names() {
        assert_eq!(note_name(60), "C3");
        assert_eq!(note_name(36), "C1");
    }
}

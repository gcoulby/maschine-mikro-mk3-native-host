//! Maschine Mikro MK3 native-mode HID protocol.
//!
//! Every constant and layout here comes from `docs/protocol.md`; section
//! numbers are given next to each item. Only output reports 0x80 and 0xE0 are
//! ever built: the device code refuses anything else.

/// USB IDs (protocol.md section 1).
pub const VID: u16 = 0x17CC;
pub const PID: u16 = 0x1700;
/// Vendor usage page of the HID interface (protocol.md section 3).
pub const USAGE_PAGE: u16 = 0xFF01;

/// Output report IDs we are allowed to send (protocol.md 3.1, 3.2).
pub const REPORT_LEDS: u8 = 0x80;
pub const REPORT_DISPLAY: u8 = 0xE0;
pub const ALLOWED_OUTPUT_REPORTS: [u8; 2] = [REPORT_LEDS, REPORT_DISPLAY];

/// LED array: index i = report offset i+1 (protocol.md 3.2).
pub const LED_COUNT: usize = 80;
pub const BUTTON_LED_COUNT: usize = 39; // offsets 1..=39, LED index = input bit index
pub const PAD_LED_BASE: usize = 39; // offset 40 + pad idx  -> index 39 + idx
pub const STRIP_LED_BASE: usize = 55; // offsets 56..=80    -> index 55..=79
pub const STRIP_LED_COUNT: usize = 25;

pub const STRIP_MAX: u16 = 200; // protocol.md 3.1a: 1..=200, 0 = not touched
pub const PAD_MAX: u16 = 4095; // protocol.md 3.1b: 12-bit pressure

pub const DISPLAY_W: usize = 128;
pub const DISPLAY_H: usize = 32;
pub const DISPLAY_PAGES: usize = DISPLAY_H / 8;

/// Input report 0x01 bit index -> stable config name (protocol.md 3.1a).
/// Bit index = (byte - 1) * 8 + bit. Indices 0..=38 have an LED at index = bit.
pub const BUTTON_NAMES: [&str; 41] = [
    "maschine", "favorites", "search", "volume", "swing", "tempo", "plugin", "sample", // b1
    "left", "right", "pitch", "mod", "perform", "notes", "group", "auto", // b2
    "lock", "note_repeat", "restart", "erase", "tap", "follow", "play", "rec", // b3
    "stop", "shift", "fixed_vel", "pad_mode", "keyboard", "chords", "step", "scene", // b4
    "pattern", "events", "variation", "duplicate", "select", "solo", "mute", "encoder_push", // b5
    "encoder_touch", // b6.0
];
pub const SHIFT_BIT: u8 = 25;
pub const ENCODER_PUSH_BIT: u8 = 39;
pub const ENCODER_TOUCH_BIT: u8 = 40;

pub fn button_index(name: &str) -> Option<u8> {
    BUTTON_NAMES.iter().position(|n| *n == name).map(|i| i as u8)
}

pub fn button_name(bit: u8) -> &'static str {
    BUTTON_NAMES.get(bit as usize).copied().unwrap_or("unknown")
}

/// Pad index in report 0x02 is row-major from the top-left (protocol.md 3.1b).
/// Pad numbers are 1..=16 from the bottom-left, row by row upward.
pub fn pad_number(idx: u8) -> u8 {
    let (row, col) = (idx / 4, idx % 4);
    (3 - row) * 4 + col + 1
}

pub fn pad_idx(number: u8) -> u8 {
    let n = number - 1;
    let (row_from_bottom, col) = (n / 4, n % 4);
    (3 - row_from_bottom) * 4 + col
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Button { bit: u8, down: bool },
    /// Encoder moved by `delta` detents (CW positive); `pos` is the raw 0..=15 counter.
    Encoder { delta: i8, pos: u8 },
    /// Touch strip position 1..=200, 0 when released.
    Strip { pos: u16 },
    /// Pad pressure 0..=4095 for pad index `idx` (0..=15).
    Pad { idx: u8, value: u16 },
}

/// Raw fields of input report 0x01 (14 bytes, protocol.md 3.1a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report01 {
    pub buttons: u64,
    pub encoder: u8,
    pub strip_ts: u16,
    pub strip: u16,
}

pub fn decode_01(r: &[u8]) -> Option<Report01> {
    if r.len() < 14 || r[0] != 0x01 {
        return None;
    }
    let mut buttons = 0u64;
    for i in 0..6 {
        buttons |= (r[1 + i] as u64) << (8 * i);
    }
    Some(Report01 {
        buttons,
        encoder: r[7] & 0x0F,
        strip_ts: u16::from_le_bytes([r[8], r[9]]),
        strip: u16::from_le_bytes([r[10], r[11]]),
    })
}

/// Entries of input report 0x02: (idx, flag nibble, value). Up to 21 entries of
/// 3 bytes, terminated by 00 00 00 (protocol.md 3.1b).
pub fn decode_02(r: &[u8]) -> Vec<(u8, u8, u16)> {
    let mut out = Vec::new();
    if r.first() != Some(&0x02) {
        return out;
    }
    let mut o = 1;
    while o + 2 < r.len() {
        let (idx, a, b) = (r[o], r[o + 1], r[o + 2]);
        if idx == 0 && a == 0 && b == 0 {
            break;
        }
        out.push((idx, a >> 4, (((a & 0x0F) as u16) << 8) | b as u16));
        o += 3;
    }
    out
}

/// Turns raw reports into change events. Keeps the last report-0x01 state.
#[derive(Debug, Default)]
pub struct InputDecoder {
    last: Option<Report01>,
}

impl InputDecoder {
    pub fn reset(&mut self) {
        self.last = None;
    }

    pub fn feed(&mut self, r: &[u8], out: &mut Vec<InputEvent>) {
        match r.first() {
            Some(0x01) => {
                let Some(now) = decode_01(r) else { return };
                // First report after connect: assume all buttons were up and the
                // encoder did not move, so held buttons still produce a "down".
                let prev = self.last.unwrap_or(Report01 { buttons: 0, encoder: now.encoder, strip_ts: 0, strip: 0 });
                let changed = now.buttons ^ prev.buttons;
                for bit in 0..48u8 {
                    if changed >> bit & 1 == 1 {
                        out.push(InputEvent::Button { bit, down: now.buttons >> bit & 1 == 1 });
                    }
                }
                if now.encoder != prev.encoder {
                    let delta = ((now.encoder as i16 - prev.encoder as i16 + 8).rem_euclid(16) - 8) as i8;
                    out.push(InputEvent::Encoder { delta, pos: now.encoder });
                }
                if now.strip != prev.strip {
                    out.push(InputEvent::Strip { pos: now.strip.min(STRIP_MAX) });
                }
                self.last = Some(now);
            }
            Some(0x02) => {
                for (idx, _flag, value) in decode_02(r) {
                    if idx < 16 {
                        out.push(InputEvent::Pad { idx, value });
                    }
                }
            }
            _ => {}
        }
    }
}

/// Build output report 0x80 (81 bytes) from the 80 LED values (0..=127).
pub fn led_report(leds: &[u8; LED_COUNT]) -> [u8; 1 + LED_COUNT] {
    let mut r = [0u8; 1 + LED_COUNT];
    r[0] = REPORT_LEDS;
    for (i, v) in leds.iter().enumerate() {
        r[1 + i] = (*v).min(127);
    }
    r
}

/// Build one output report 0xE0 (265 bytes) for half `half` (0 = pages 0-1,
/// 1 = pages 2-3) of a page-format framebuffer where bit 1 = lit.
/// The device uses bit 0 = lit (protocol.md 3.1), so bits are inverted here.
pub fn display_report(pages: &[u8; DISPLAY_W * DISPLAY_PAGES], half: usize) -> [u8; 265] {
    let mut r = [0xFFu8; 265];
    let y = (half * 2) as u16;
    r[0] = REPORT_DISPLAY;
    r[1..3].copy_from_slice(&0u16.to_le_bytes()); // x
    r[3..5].copy_from_slice(&y.to_le_bytes()); // y (pages)
    r[5..7].copy_from_slice(&(DISPLAY_W as u16).to_le_bytes()); // w (px)
    r[7..9].copy_from_slice(&2u16.to_le_bytes()); // h (pages)
    let src = &pages[half * 2 * DISPLAY_W..(half * 2 + 2) * DISPLAY_W];
    for (i, b) in src.iter().enumerate() {
        r[9 + i] = !b;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    #[test]
    fn play_button_from_capture() {
        // session_20261130_094655.log t=168.825 (protocol.md 3.1a)
        let r = hex("01 00 00 40 00 00 00 00 74 6e 00 00 00 00");
        let mut d = InputDecoder::default();
        let mut ev = vec![];
        d.feed(&r, &mut ev);
        assert_eq!(ev, vec![InputEvent::Button { bit: 22, down: true }]);
        assert_eq!(button_name(22), "play");
    }

    #[test]
    fn strip_from_capture() {
        // t=172.459: strip 39
        let r = hex("01 00 00 00 00 00 00 00 84 3a 27 00 00 00");
        let x = decode_01(&r).unwrap();
        assert_eq!(x.strip, 39);
        assert_eq!(x.strip_ts, 0x3a84);
    }

    #[test]
    fn encoder_wraps() {
        let mut d = InputDecoder::default();
        let mut ev = vec![];
        let mut r = hex("01 00 00 00 00 00 00 0f 00 00 00 00 00 00");
        d.feed(&r, &mut ev);
        r[7] = 0x00;
        d.feed(&r, &mut ev);
        r[7] = 0x0f;
        d.feed(&r, &mut ev);
        assert_eq!(ev, vec![
            InputEvent::Encoder { delta: 1, pos: 0 },
            InputEvent::Encoder { delta: -1, pos: 15 },
        ]);
    }

    #[test]
    fn pad_entries_from_capture() {
        // t≈165.66: idx 12 flag 1 value 0xC67, then a two-entry report
        let mut r = vec![0u8; 64];
        r[..4].copy_from_slice(&[0x02, 0x0c, 0x1c, 0x67]);
        assert_eq!(decode_02(&r), vec![(12, 1, 0xC67)]);
        let mut r2 = vec![0u8; 64];
        r2[..7].copy_from_slice(&[0x02, 0x09, 0x40, 0x06, 0x0d, 0x40, 0x17]);
        assert_eq!(decode_02(&r2), vec![(9, 4, 6), (13, 4, 0x17)]);
    }

    #[test]
    fn pad_numbering() {
        // protocol.md 3.1b: pad 1 = idx 12, pad 16 = idx 3
        assert_eq!(pad_number(12), 1);
        assert_eq!(pad_number(3), 16);
        for n in 1..=16 {
            assert_eq!(pad_number(pad_idx(n)), n);
        }
    }

    #[test]
    fn display_report_layout() {
        // all-unlit framebuffer must produce NI's "clear" report (all FF payload)
        let pages = [0u8; 512];
        let r = display_report(&pages, 1);
        assert_eq!(&r[..9], &[0xE0, 0, 0, 2, 0, 0x80, 0, 2, 0]);
        assert!(r[9..].iter().all(|b| *b == 0xFF));
    }
}

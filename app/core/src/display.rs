//! 128x32 monochrome framebuffer with a tiny 3x5 font.
//! Stored in the device's page format (protocol.md 3.1): byte = 8 vertical
//! pixels, bit 0 = top. Here bit 1 = lit; `protocol::display_report` inverts.

use crate::protocol::{DISPLAY_H, DISPLAY_PAGES, DISPLAY_W};

#[derive(Clone, PartialEq, Eq)]
pub struct Framebuffer {
    pub pages: [u8; DISPLAY_W * DISPLAY_PAGES],
}

impl Default for Framebuffer {
    fn default() -> Self {
        Self { pages: [0; DISPLAY_W * DISPLAY_PAGES] }
    }
}

impl Framebuffer {
    pub fn clear(&mut self) {
        self.pages = [0; DISPLAY_W * DISPLAY_PAGES];
    }

    pub fn set(&mut self, x: i32, y: i32, on: bool) {
        if x < 0 || y < 0 || x >= DISPLAY_W as i32 || y >= DISPLAY_H as i32 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let i = (y / 8) * DISPLAY_W + x;
        let m = 1u8 << (y % 8);
        if on {
            self.pages[i] |= m;
        } else {
            self.pages[i] &= !m;
        }
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        self.pages[(y / 8) * DISPLAY_W + x] >> (y % 8) & 1 == 1
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, on);
            }
        }
    }

    /// Draw text with the 3x5 font. Returns the x after the last glyph.
    /// `scale` 1 = 4 px per char, 2 = 8 px per char.
    pub fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, on: bool) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let g = glyph(ch.to_ascii_uppercase());
            for (r, row) in g.iter().enumerate() {
                for c in 0..3 {
                    if row >> (2 - c) & 1 == 1 {
                        self.fill_rect(cx + c * scale, y + r as i32 * scale, scale, scale, on);
                    }
                }
            }
            cx += 4 * scale;
        }
        cx
    }

    pub fn text_width(s: &str, scale: i32) -> i32 {
        s.chars().count() as i32 * 4 * scale - scale
    }

    /// Draw text with the 5x7 font (6 px advance at scale 1). Returns the end x.
    pub fn text5(&mut self, x: i32, y: i32, s: &str, scale: i32, on: bool) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let g = crate::font5x7::glyph(ch);
            for (c, col) in g.iter().enumerate() {
                for r in 0..7 {
                    if col >> r & 1 == 1 {
                        self.fill_rect(cx + c as i32 * scale, y + r * scale, scale, scale, on);
                    }
                }
            }
            cx += 6 * scale;
        }
        cx
    }

    pub fn text5_width(s: &str, scale: i32) -> i32 {
        (s.chars().count() as i32 * 6 - 1).max(0) * scale
    }

    /// 5x7 text right-aligned so it ends at `right`.
    pub fn text5_right(&mut self, right: i32, y: i32, s: &str, scale: i32, on: bool) {
        let w = Self::text5_width(s, scale);
        self.text5(right - w, y, s, scale, on);
    }
}

/// 3x5 glyphs, one u8 per row, low 3 bits = pixels (bit 2 = left).
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7], '1' => [2, 6, 2, 2, 7], '2' => [7, 1, 7, 4, 7], '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1], '5' => [7, 4, 7, 1, 7], '6' => [7, 4, 7, 5, 7], '7' => [7, 1, 1, 1, 1],
        '8' => [7, 5, 7, 5, 7], '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5], 'B' => [6, 5, 6, 5, 6], 'C' => [3, 4, 4, 4, 3], 'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7], 'F' => [7, 4, 6, 4, 4], 'G' => [3, 4, 5, 5, 3], 'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7], 'J' => [1, 1, 1, 5, 2], 'K' => [5, 5, 6, 5, 5], 'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5], 'N' => [6, 5, 5, 5, 5], 'O' => [2, 5, 5, 5, 2], 'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3], 'R' => [6, 5, 6, 5, 5], 'S' => [3, 4, 2, 1, 6], 'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7], 'V' => [5, 5, 5, 5, 2], 'W' => [5, 5, 7, 7, 5], 'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2], 'Z' => [7, 1, 2, 4, 7],
        '-' => [0, 0, 7, 0, 0], '_' => [0, 0, 0, 0, 7], '=' => [0, 7, 0, 7, 0], ':' => [0, 2, 0, 2, 0],
        '.' => [0, 0, 0, 0, 2], ',' => [0, 0, 0, 2, 4], '/' => [1, 1, 2, 4, 4], '+' => [0, 2, 7, 2, 0],
        '>' => [4, 2, 1, 2, 4], '<' => [1, 2, 4, 2, 1], '!' => [2, 2, 2, 0, 2], '?' => [7, 1, 2, 0, 2],
        '#' => [5, 7, 5, 7, 5], '%' => [5, 1, 2, 4, 5], '(' => [1, 2, 2, 2, 1], ')' => [4, 2, 2, 2, 4],
        '\'' => [2, 2, 0, 0, 0], '*' => [0, 5, 2, 5, 0],
        _ => [0, 0, 0, 0, 0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_page_format() {
        let mut fb = Framebuffer::default();
        fb.set(5, 9, true); // page 1, bit 1
        assert_eq!(fb.pages[DISPLAY_W + 5], 0b10);
        assert!(fb.get(5, 9));
    }

    #[test]
    fn text_advances() {
        let mut fb = Framebuffer::default();
        assert_eq!(fb.text(0, 0, "AB", 2, true), 16);
        assert!(fb.get(2, 0)); // top row of 'A' (row 0b010, scale 2 -> x 2..3)
    }
}

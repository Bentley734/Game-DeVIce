//! A small picture made of the Game Boy's 8x8 characters, for the save editor on the phone and the Pokémon
//! Center on the cash machine: text and boxes in the cartridge's own letters.

use crate::font;
use crate::pk::rom::{Picture, Rom, code};

pub type Colour = [u8; 3];

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// RGBA.
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, px: vec![255; width * height * 4] }
    }

    pub fn set(&mut self, x: i32, y: i32, c: Colour) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let at = (y as usize * self.width + x as usize) * 4;
            self.px[at..at + 3].copy_from_slice(&c);
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: Colour) {
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, c);
            }
        }
    }

    fn glyph(&mut self, x: i32, y: i32, rows: [u8; 8], ink: Colour) {
        for (j, row) in rows.iter().enumerate() {
            for i in 0..8 {
                if row >> (7 - i) & 1 != 0 {
                    self.set(x + i, y + j as i32, ink);
                }
            }
        }
    }

    /// One line of text; gives where it ends.
    pub fn text(&mut self, rom: &Rom, x: i32, y: i32, s: &str, ink: Colour) -> i32 {
        let mut at = x;
        for c in s.chars() {
            self.glyph(at, y, rom.glyph(code(c), 0), ink);
            at += 8;
        }
        at
    }

    /// Text in the handheld's own letters, which need no cartridge.
    pub fn plain(&mut self, x: i32, y: i32, s: &str, ink: Colour) {
        for (i, ch) in s.chars().enumerate() {
            for (row, bits) in font::glyph(ch).iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        self.set(x + i as i32 * 6 + col, y + row as i32, ink);
                    }
                }
            }
        }
    }

    pub fn text_right(&mut self, rom: &Rom, right: i32, y: i32, s: &str, ink: Colour) {
        self.text(rom, right - s.chars().count() as i32 * 8, y, s, ink);
    }

    /// Text broken between words into lines of `columns`; gives the line after the last.
    pub fn wrapped(&mut self, rom: &Rom, x: i32, y: i32, columns: usize, step: i32, s: &str, ink: Colour) -> i32 {
        let mut y = y;
        for line in wrap(s, columns) {
            self.text(rom, x, y, &line, ink);
            y += step;
        }
        y
    }

    /// A text box with one of the game's frames, in characters.
    pub fn frame(&mut self, rom: &Rom, x: i32, y: i32, columns: i32, rows: i32, style: usize, ink: Colour, paper: Colour) {
        self.fill(x, y, columns * 8, rows * 8, paper);
        for r in 0..rows {
            for c in 0..columns {
                let (first, last) = (c == 0, c == columns - 1);
                let code = match (r == 0, r == rows - 1) {
                    (true, _) => if first { 0xf8 } else if last { 0xfa } else { 0xf9 },
                    (_, true) => if first { 0xfd } else if last { 0xff } else { 0xfe },
                    _ => if first { 0xfb } else if last { 0xfc } else { continue },
                };
                self.glyph(x + c * 8, y + r * 8, rom.glyph(code, style), ink);
            }
        }
    }

    /// A Pokémon's picture; the background shade stays clear. `clip`: rows left out at the bottom.
    pub fn picture(&mut self, x: i32, y: i32, p: &Picture, mirrored: bool) {
        for (i, &shade) in p.shades.iter().enumerate() {
            let (px, py) = ((i % p.side) as i32, (i / p.side) as i32);
            let px = if mirrored { p.side as i32 - 1 - px } else { px };
            let c = match shade {
                0 => continue,
                3 => [0, 0, 0],
                n => p.colours[usize::from(n) - 1],
            };
            self.set(x + px, y + py, c);
        }
    }

    /// Only the outline's inside is known by the flood from outside: paints what the picture encloses.
    pub fn backed(&mut self, x: i32, y: i32, p: &Picture, mirrored: bool, paper: Colour) {
        let n = p.side;
        let mut outside = vec![false; n * n];
        let mut todo: Vec<usize> = (0..n).flat_map(|i| [i, (n - 1) * n + i, i * n, i * n + n - 1]).collect();
        while let Some(i) = todo.pop() {
            if outside[i] || p.shades[i] != 0 {
                continue;
            }
            outside[i] = true;
            let (cx, cy) = (i % n, i / n);
            if cx > 0 { todo.push(i - 1) }
            if cx + 1 < n { todo.push(i + 1) }
            if cy > 0 { todo.push(i - n) }
            if cy + 1 < n { todo.push(i + n) }
        }
        for i in (0..n * n).filter(|&i| !outside[i] && p.shades[i] == 0) {
            let px = (i % n) as i32;
            self.set(x + if mirrored { n as i32 - 1 - px } else { px }, y + (i / n) as i32, paper);
        }
        self.picture(x, y, p, mirrored);
    }

    /// The whole canvas at another size: whole pixels, softened only where they don't fit.
    pub fn stretched(&self, width: usize, height: usize, out: &mut Vec<u8>) {
        out.resize(width * height * 4, 255);
        let spread = |n: usize, from: usize| -> Vec<(usize, usize, u32)> {
            let k = from as f32 / n as f32;
            (0..n)
                .map(|i| {
                    let (a, b) = (i as f32 * k, (i + 1) as f32 * k);
                    let (first, second) = (a as usize, (b as usize).min(from - 1));
                    let part = if second > first { ((b - second as f32) / (b - a) * 256.0) as u32 } else { 0 };
                    (first.min(from - 1), second, part.min(256))
                })
                .collect()
        };
        let (cols, rows) = (spread(width, self.width), spread(height, self.height));
        let mut line = vec![0u8; width * 4];
        let mut done: Option<usize> = None;
        let across = |y: usize, line: &mut [u8]| {
            let row = &self.px[y * self.width * 4..(y + 1) * self.width * 4];
            for (o, &(a, b, part)) in line.chunks_exact_mut(4).zip(&cols) {
                for k in 0..3 {
                    let (p, q) = (u32::from(row[a * 4 + k]), u32::from(row[b * 4 + k]));
                    o[k] = ((p * (256 - part) + q * part) >> 8) as u8;
                }
                o[3] = 255;
            }
        };
        let mut below = vec![0u8; width * 4];
        for (o, &(a, b, part)) in out.chunks_exact_mut(width * 4).zip(&rows) {
            if done != Some(a) {
                across(a, &mut line);
                done = Some(a);
            }
            if part == 0 {
                o.copy_from_slice(&line);
            } else {
                across(b, &mut below);
                for (o, (p, q)) in o.iter_mut().zip(line.iter().zip(&below)) {
                    *o = ((u32::from(*p) * (256 - part) + u32::from(*q) * part) >> 8) as u8;
                }
            }
        }
    }
}

/// Lines of at most `columns` characters; a line break in the text stays one.
pub fn wrap(s: &str, columns: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for part in s.split('\n') {
        lines.push(String::new());
        for word in part.split_whitespace() {
            let line = lines.last_mut().unwrap();
            let n = line.chars().count();
            if n > 0 && n + 1 + word.chars().count() > columns {
                lines.push(word.to_owned());
            } else {
                if n > 0 {
                    line.push(' ');
                }
                line.push_str(word);
            }
        }
    }
    lines
}

/// 12345678 -> 12,345,678
pub fn grouped(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_and_numbers_group() {
        assert_eq!(wrap("one two three four", 9), ["one two", "three", "four"]);
        assert_eq!(wrap("one\ntwo three", 9), ["one", "two three"]);
        assert_eq!((grouped(999).as_str(), grouped(1000).as_str(), grouped(9_999_999).as_str()), ("999", "1,000", "9,999,999"));
    }

    #[test]
    fn whole_multiples_stay_sharp() {
        let mut c = Canvas::new(2, 2);
        c.set(1, 0, [10, 20, 30]);
        let mut out = Vec::new();
        c.stretched(6, 4, &mut out);
        assert_eq!(out.len(), 96);
        assert_eq!((&out[2 * 4..2 * 4 + 4], &out[3 * 4..3 * 4 + 4]), (&[255u8; 4][..], &[10u8, 20, 30, 255][..]));
    }
}

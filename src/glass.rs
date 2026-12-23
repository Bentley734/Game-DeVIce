//! The picture on the phone's glass while it is the Game Boy: the black lens with the LCD in it, the
//! power light and the print around it. The model's screen quad is the lens (`phoneswap::LENS_*`).

use pengvin_mod::phone::{SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::app::App;
use crate::art;
use crate::filter;
use crate::phoneswap::{LENS_H, LENS_W};
use crate::screen::{self, Lcd};

/// The picture's size.
pub const W: usize = SCREEN_WIDTH as usize;
pub const H: usize = SCREEN_HEIGHT as usize;
/// The LCD on the lens, in metres from the lens's top left corner: left, top, width, height.
pub const LCD: [f32; 4] = [0.0085, 0.0030, 0.0500, 0.0450];

#[derive(Default)]
pub struct Glass {
    lcd: Lcd,
    rgba: Vec<u8>,
    filter: u32,
    /// The last picture didn't get onto the glass.
    again: bool,
}

/// Lens metres to picture pixels.
fn px(x: f32) -> usize {
    (x / LENS_W * W as f32).round() as usize
}
fn py(y: f32) -> usize {
    (y / LENS_H * H as f32).round() as usize
}

impl Glass {
    /// Asks for a whole new picture next time (the glass went dark in between).
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// The last picture didn't arrive: make it once more.
    pub fn again(&mut self) {
        self.again = true;
    }

    /// The new picture, or None when nothing changed.
    pub fn compose(&mut self, app: &App, filter: u32) -> Option<&[u8]> {
        let fresh = self.lcd.compose(app);
        if !std::mem::take(&mut self.again) && !fresh && std::mem::replace(&mut self.filter, filter) == filter {
            return None;
        }
        self.filter = filter;
        if self.rgba.is_empty() {
            self.rgba = lens();
        }
        let (x0, y0, x1, y1) = (px(LCD[0]), py(LCD[1]), px(LCD[0] + LCD[2]), py(LCD[1] + LCD[3]));
        let at = (x0, y0, x1 - x0, y1 - y0);
        shrink(&self.lcd.rgba, (screen::WIDTH as usize, screen::HEIGHT as usize), &mut self.rgba, W, at);
        if filter != 0 {
            tint(&mut self.rgba, W, at, filter, self.lcd.dots);
        }
        crate::glow::drawn(&self.rgba, W, at);
        Some(&self.rgba)
    }
}

/// The lens with its print and the power light, without the LCD.
pub fn lens() -> Vec<u8> {
    let mut rgba = art::lens();
    // Left of the three waves.
    let (cx, cy, r) = (0.0020, 0.0184, 0.0009);
    for y in py(cy - r)..=py(cy + r) {
        for x in px(cx - r)..=px(cx + r) {
            let (dx, dy) = (x as f32 / W as f32 * LENS_W - cx, y as f32 / H as f32 * LENS_H - cy);
            if dx * dx + dy * dy <= r * r {
                rgba[(y * W + x) * 4..][..3].copy_from_slice(&[255, 48, 36]);
            }
        }
    }
    rgba
}

/// Fits `src` into `at` (x, y, width, height) of a picture `wide` pixels across: the average of the pixels each texel covers,
/// so that no line of the game's picture gets lost or doubled.
pub fn shrink(src: &[u8], (sw, sh): (usize, usize), out: &mut [u8], wide: usize, (x0, y0, w, h): (usize, usize, usize, usize)) {
    let spans = |n: usize, full: usize| -> Vec<(usize, usize, u32, u32)> {
        // First and last source pixel and their weights in 1/256.
        (0..n)
            .map(|i| {
                let (a, b) = (i * full * 256 / n, (i + 1) * full * 256 / n);
                let (p, q) = (a / 256, ((b - 1) / 256).min(full - 1));
                if p == q { (p, q, 256, 0) } else { (p, q, (256 - a % 256) as u32, (b - q * 256) as u32) }
            })
            .collect()
    };
    let (cols, rows) = (spans(w, sw), spans(h, sh));
    for (y, &(r0, r1, v0, v1)) in rows.iter().enumerate() {
        let line = &mut out[((y0 + y) * wide + x0) * 4..][..w * 4];
        for (px, &(c0, c1, u0, u1)) in line.chunks_exact_mut(4).zip(&cols) {
            let mut sum = [0u32; 3];
            let mut all = 0;
            for r in r0..=r1 {
                let v = if r == r0 { v0 } else if r == r1 { v1 } else { 256 };
                for c in c0..=c1 {
                    let k = v * if c == c0 { u0 } else if c == c1 { u1 } else { 256 } / 256;
                    let s = &src[(r * sw + c) * 4..][..3];
                    all += k;
                    for i in 0..3 {
                        sum[i] += k * u32::from(s[i]);
                    }
                }
            }
            for i in 0..3 {
                px[i] = (sum[i] / all.max(1)) as u8;
            }
        }
    }
}

/// Lays a display filter over the LCD at `at` of a picture `wide` pixels across; `dots` = its picture's dots across and down.
pub fn tint(out: &mut [u8], wide: usize, (x0, y0, w, h): (usize, usize, usize, usize), filter: u32, dots: [f32; 2]) {
    let (across, down) = filter::gaps(filter);
    // How much light a texel keeps, by how much of it the gaps between the dots cover.
    let keep = |n: usize, dots: f32, k: f32| -> Vec<f32> {
        // The gaps' total width from 0 to `t` dots.
        let until = |t: f32| t.floor() * filter::GAP + (t.fract() - (1.0 - filter::GAP)).max(0.0);
        (0..n)
            .map(|i| {
                let (a, b) = (i as f32 * dots / n as f32, (i + 1) as f32 * dots / n as f32);
                1.0 - k * (until(b) - until(a)) / (b - a)
            })
            .collect()
    };
    let (cols, rows) = (keep(w, dots[0], across), keep(h, dots[1], down));
    for (y, row) in rows.iter().enumerate() {
        for (x, px) in out[((y0 + y) * wide + x0) * 4..][..w * 4].chunks_exact_mut(4).enumerate() {
            let c = filter::colour(filter, [f32::from(px[0]), f32::from(px[1]), f32::from(px[2])]);
            for k in 0..3 {
                px[k] = (c[k] * row * cols[x]) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_keeps_a_flat_colour_and_stays_inside() {
        let src = [10, 20, 30, 255].repeat(640 * 576);
        let mut out = vec![0; W * H * 4];
        shrink(&src, (640, 576), &mut out, W, (7, 9, 400, 800));
        assert_eq!(out[(9 * W + 7) * 4..][..3], [10, 20, 30]);
        assert_eq!(out[(808 * W + 406) * 4..][..3], [10, 20, 30]);
        assert_eq!(out[(809 * W + 406) * 4], 0);
        assert_eq!(out[(808 * W + 407) * 4], 0);
    }

    #[test]
    fn the_lcd_lies_on_the_lens() {
        assert!(px(LCD[0] + LCD[2]) <= W && py(LCD[1] + LCD[3]) <= H);
    }
}

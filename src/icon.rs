//! The apps' icons on the phone: the Game Boy Color, and Bill's PC, each on a round tile.

use crate::art;

pub const SIDE: u32 = 128;

/// How far inside a rounded rectangle (centre, half size, corner radius) a point is, 0 to 1 at its edge.
fn inside(p: [f32; 2], c: [f32; 2], half: [f32; 2], r: f32) -> f32 {
    let d: [f32; 2] = std::array::from_fn(|k| ((p[k] - c[k]).abs() - (half[k] - r)).max(0.0));
    (r - d[0].hypot(d[1]) + 0.5).clamp(0.0, 1.0)
}

/// The tile with the handheld in this shell.
pub fn draw(shell: u32) -> Vec<u8> {
    let s = SIDE as f32;
    let tall = 104;
    let (wide, front) = art::front(shell, tall);
    let (left, top) = ((SIDE as usize - wide) / 2, (SIDE as usize - tall) / 2);
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for i in 0..SIDE * SIDE {
        let p = [(i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5];
        let mut c = [250.0 - p[1] * 0.2, 214.0 - p[1] * 0.35, 92.0];
        let (x, y) = ((i % SIDE) as usize, (i / SIDE) as usize);
        if (left..left + wide).contains(&x) && (top..top + tall).contains(&y) {
            let px = &front[((y - top) * wide + x - left) * 4..][..4];
            let k = f32::from(px[3]) / 255.0;
            // The LCD, on.
            let lit = inside(p, [64.0, top as f32 + tall as f32 * 0.234], [19.0, 17.0], 1.0);
            for j in 0..3 {
                let colour = f32::from(px[j]);
                let colour = colour + ([158.0, 200.0, 96.0][j] - colour) * lit;
                c[j] += (colour - c[j]) * k;
            }
        }
        let a = inside(p, [s / 2.0; 2], [s / 2.0; 2], s / 2.0);
        out.extend([c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0) as u8]);
    }
    out
}

/// Lays `colour` over `c` by `k`.
fn over(c: &mut [f32; 3], colour: [f32; 3], k: f32) {
    for j in 0..3 {
        c[j] += (colour[j] - c[j]) * k;
    }
}

/// A computer with a ball on its screen.
pub fn pc() -> Vec<u8> {
    let s = SIDE as f32;
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for i in 0..SIDE * SIDE {
        let p = [(i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5];
        let mut c = [96.0 - p[1] * 0.25, 178.0 - p[1] * 0.45, 236.0 - p[1] * 0.3];
        // The case, its foot and the keyboard.
        for (at, half, r, colour) in [
            ([64.0, 88.0], [14.0, 8.0], 2.0, [176.0, 170.0, 150.0]),
            ([64.0, 98.0], [38.0, 7.0], 3.0, [226.0, 220.0, 200.0]),
            ([64.0, 98.0], [32.0, 3.0], 1.5, [150.0, 146.0, 132.0]),
            ([64.0, 53.0], [40.0, 32.0], 7.0, [234.0, 228.0, 210.0]),
            ([64.0, 51.0], [33.0, 24.0], 4.0, [28.0, 40.0, 58.0]),
        ] {
            over(&mut c, colour, inside(p, at, half, r));
        }
        // The ball: red over white, a black belt with a button.
        let ball = [64.0, 51.0];
        let disc = |r: f32| inside(p, ball, [r; 2], r);
        over(&mut c, [16.0, 18.0, 28.0], disc(19.0));
        let half = if p[1] < ball[1] { [222.0, 52.0, 48.0] } else { [246.0, 246.0, 246.0] };
        over(&mut c, half, disc(16.5));
        over(&mut c, [16.0, 18.0, 28.0], inside(p, ball, [16.5, 1.7], 0.0) * disc(16.5));
        over(&mut c, [16.0, 18.0, 28.0], disc(6.2));
        over(&mut c, [246.0, 246.0, 246.0], disc(3.9));
        let a = inside(p, [s / 2.0; 2], [s / 2.0; 2], s / 2.0);
        out.extend([c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0) as u8]);
    }
    out
}

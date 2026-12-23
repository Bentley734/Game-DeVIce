//! Looks for the handheld's display (mod setting "Display filter").

pub const NAMES: [&str; 10] = [
    "Crisp",
    "Game Boy Color LCD",
    "Pixel grid",
    "Vivid",
    "Classic green (DMG)",
    "Pocket grey",
    "Light (teal glow)",
    "Virtual red",
    "CRT scanlines",
    "Warm night",
];

/// Colour ramps for the one-colour screens: darkest and lightest.
fn ramp(filter: u32) -> Option<([f32; 3], [f32; 3])> {
    Some(match filter {
        4 => ([15.0, 56.0, 15.0], [172.0, 196.0, 32.0]),
        5 => ([24.0, 26.0, 22.0], [206.0, 210.0, 192.0]),
        6 => ([0.0, 40.0, 48.0], [86.0, 244.0, 214.0]),
        7 => ([10.0, 0.0, 0.0], [255.0, 28.0, 20.0]),
        _ => return None,
    })
}

/// How much of the light the gaps between the dots take, across and down.
pub fn gaps(filter: u32) -> (f32, f32) {
    match filter {
        1 => (0.30, 0.30),
        2 => (0.60, 0.60),
        4..=6 => (0.35, 0.35),
        7 => (0.25, 0.45),
        8 => (0.0, 0.75),
        _ => (0.0, 0.0),
    }
}

/// The share of a dot that its gap to the next one takes.
pub const GAP: f32 = 0.22;

pub fn colour(filter: u32, [r, g, b]: [f32; 3]) -> [f32; 3] {
    if let Some((dark, light)) = ramp(filter) {
        let y = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
        // The green and grey handhelds knew four shades: lean toward them, keeping some in-between.
        let y = if filter == 6 { y } else { (y + (y * 3.0).round() / 3.0) / 2.0 };
        return std::array::from_fn(|k| dark[k] + (light[k] - dark[k]) * y);
    }
    match filter {
        // The real panel's colours bleed into each other and look soft.
        1 => {
            let m = |a: f32, c: f32, d: f32| ((a * r + c * g + d * b) / 32.0).min(255.0);
            let c = [m(26.0, 4.0, 2.0), m(0.0, 24.0, 8.0), m(6.0, 4.0, 22.0)];
            c.map(|v| 12.0 + v * 0.95)
        }
        3 => {
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            [r, g, b].map(|v| (y + (v - y) * 1.35).clamp(0.0, 255.0))
        }
        8 => [r, g, b].map(|v| (v * 1.12).min(255.0)),
        9 => [r, g * 0.86, b * 0.58],
        _ => [r, g, b],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_filter_keeps_dark_darker_than_light() {
        for f in 0..NAMES.len() as u32 {
            let sum = |v: f32| colour(f, [v; 3]).iter().sum::<f32>();
            assert!(sum(0.0) < sum(128.0) && sum(128.0) < sum(255.0), "{}", NAMES[f as usize]);
            assert!(colour(f, [255.0; 3]).iter().all(|v| (0.0..=255.0).contains(v)));
        }
    }
}

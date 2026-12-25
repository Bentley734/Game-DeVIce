//! Compiled from the supplied Slate SP export by src/art/slate.py.
//! Geometry, normals and UVs belong to the same mount and live texture.
use crate::{
    body::{Mesh, Pad, Vertex},
    emu, glass, grip,
};

const DATA: &[u8] = include_bytes!("../art/slate.mesh");
const STRIDE: usize = 33; // position, normal, UV (eight f32s), control ID
pub(crate) const LCD: (usize, usize, usize, usize) = (46, 40, 420, 280);
const TOP: f32 = 0.044555;
const MIDDLE: f32 = 0.024241;

// Measured centres in this export's front plane. The hand solver uses
// the same positions as the mesh, even when a cartridge is resumed.
pub(crate) const PAD: [f32; 2] = [-0.01933, -0.02252];
pub(crate) const A: [f32; 2] = [0.02571, -0.01983];
pub(crate) const B: [f32; 2] = [0.01328, -0.02342];
pub(crate) const SELECT: [f32; 2] = [-0.00643, -0.05717];
pub(crate) const START: [f32; 2] = [0.00673, -0.05717];

pub(crate) fn camera_up(half: f32, margin: f32) -> f32 {
    (TOP + margin - half).clamp(0., MIDDLE)
}

pub(crate) fn paint() -> Vec<u8> {
    let surface: &[u8; glass::W * glass::H * 4] = include_bytes!("../art/slate.rgba");
    surface.to_vec()
}

fn word(bytes: &[u8]) -> usize {
    u16::from_le_bytes([bytes[0], bytes[1]]) as usize
}

fn vertices() -> &'static [u8] {
    &DATA[4..4 + STRIDE * word(DATA)]
}

pub(crate) fn mesh(pad: Pad, keys: u16) -> Mesh {
    let data = vertices();
    let mut mesh = Mesh::default();
    mesh.v.reserve_exact(word(DATA));
    mesh.t.reserve_exact(word(&DATA[2..]));
    let keys = crate::model::steady(keys) & pad.keys();
    let held = |bit| keys & bit != 0;
    let way = |pos, neg| f32::from(i8::from(held(pos)) - i8::from(held(neg)));
    let dx = way(emu::RIGHT, emu::LEFT) * (0.00078 / 0.00867);
    let dz = way(emu::UP, emu::DOWN) * (0.00078 / 0.00867);
    for b in data.chunks_exact(STRIDE) {
        let float = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let mut p = [float(0), float(4), float(8)];
        let mut n = [float(12), float(16), float(20)];
        // Move complete pieces, including the sides of the caps. The shell
        // and the aperture stay fixed, even at the full D-pad travel.
        match b[32] {
            1 if held(emu::A) => p[1] += 0.00075,
            2 if held(emu::B) => p[1] += 0.00075,
            3 if held(emu::SELECT) => p[1] += 0.00057,
            4 if held(emu::START) => p[1] += 0.00057,
            5 if dx != 0. || dz != 0. => {
                p[1] += dx * (p[0] - PAD[0]) + dz * (p[2] - PAD[1]);
                n = grip::unit([n[0] - dx * n[1], n[1], n[2] - dz * n[1]]);
            }
            6 if pad.shoulders() && held(emu::L2) => p[2] -= 0.0008,
            7 if pad.shoulders() && held(emu::R2) => p[2] -= 0.0008,
            // 8 and 9 are the charge and power LEDs. 10 is the LCD.
            _ => {}
        }
        mesh.v.push(Vertex {
            p,
            n,
            uv: [float(24), float(28)],
            t: [0.; 4],
        });
    }
    for b in DATA[4 + data.len()..].chunks_exact(6) {
        mesh.t.push([0, 2, 4].map(|i| word(&b[i..]) as u32));
    }
    mesh.same = mesh.t.len();
    mesh.tangents();
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aperture_tracks_the_real_panel_through_zoom() {
        let m = mesh(Pad::Shoulders, 0);
        assert!(m.v.len() <= 1024 && m.t.len() <= 1200);
        assert_eq!(m.t.len(), word(&DATA[2..]));
        assert!(m.t.iter().flatten().all(|&i| (i as usize) < m.v.len()));
        let mut corners = 0;
        let (x, y, w, h) = LCD;
        for (b, v) in vertices().chunks_exact(STRIDE).zip(&m.v) {
            assert!(v.uv.iter().all(|c| (0.0..=1.0).contains(c)));
            assert!(v.n.iter().chain(&v.t).all(|x| x.is_finite()));
            if b[32] == 10 {
                let right = usize::from(v.p[0] > 0.);
                let bottom = usize::from(v.p[2] < MIDDLE);
                corners |= 1 << (2 * bottom + right);
                assert_eq!(
                    v.uv,
                    [
                        (x + w * right) as f32 / 512.,
                        (y + h * bottom) as f32 / 1024.
                    ]
                );
                for z in crate::zoom::STEPS {
                    let half = crate::zoom::view(z).0;
                    assert!((v.p[2] - camera_up(half, 0.0006)).abs() < half);
                }
            }
        }
        assert_eq!(corners, 15);
    }

    #[test]
    fn grip_targets_are_centred_on_the_compiled_caps() {
        let m = mesh(Pad::Shoulders, 0);
        for (part, centre) in [A, B, SELECT, START, PAD].into_iter().enumerate() {
            let mut lo = [f32::INFINITY; 2];
            let mut hi = [f32::NEG_INFINITY; 2];
            for (v, b) in m.v.iter().zip(vertices().chunks_exact(STRIDE)) {
                if usize::from(b[32]) == part + 1 {
                    for (i, value) in [v.p[0], v.p[2]].into_iter().enumerate() {
                        lo[i] = lo[i].min(value);
                        hi[i] = hi[i].max(value);
                    }
                }
            }
            for i in 0..2 {
                assert!(((lo[i] + hi[i]) * 0.5 - centre[i]).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn each_control_moves_only_its_own_piece() {
        let idle = mesh(Pad::Shoulders, 0);
        for (i, key) in [
            emu::A,
            emu::B,
            emu::SELECT,
            emu::START,
            emu::LEFT,
            emu::L2,
            emu::R2,
        ]
        .into_iter()
        .enumerate()
        {
            let hit = mesh(Pad::Shoulders, key);
            let mut changes = 0;
            for (j, (v, w)) in idle.v.iter().zip(&hit.v).enumerate() {
                if v.p != w.p {
                    assert_eq!(usize::from(vertices()[j * STRIDE + 32]), i + 1);
                    changes += 1;
                }
            }
            assert!(changes >= 4);
            assert_eq!(idle.t, hit.t);
        }
    }

    #[test]
    fn live_material_switch_on_paused_settings_and_fallback() {
        use crate::{app::App, keeper::Keeper, windows::settings::Settings};
        let data = emu::tests::folder("win-slate-material");
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut machine = emu::Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        prefs.open(&mut app);
        for key in [emu::DOWN, emu::RIGHT] {
            prefs.turn(&mut app, &mut machine, &mut keeper, key, false);
        }
        assert!(prefs.slate);
        let mut lens = glass::Glass::default();
        let mut frame = vec![0; glass::W * glass::H * 4];
        let render = |l: &mut glass::Glass, f: &mut [u8]| {
            assert!(l.render(&app, 0, 0, 1., 0, f));
        };
        lens.set_model(true);
        render(&mut lens, &mut frame);
        let color = frame.clone();
        lens.set_slate(true);
        render(&mut lens, &mut frame);
        assert!(color != frame);
        let material = paint();
        let (x, y, w, h) = LCD;
        let mut changed = 0;
        for (i, (a, b)) in material
            .chunks_exact(4)
            .zip(frame.chunks_exact(4))
            .enumerate()
        {
            if a != b {
                assert!(
                    (x..x + w).contains(&(i % glass::W)) && (y..y + h).contains(&(i / glass::W))
                );
                changed += 1;
            }
        }
        assert!(changed > w * h / 2);
        if let Some(file) = std::env::var_os("GD_SLATE_PREVIEW") {
            std::fs::write(file, &frame).unwrap();
        }
        let day = frame.clone();
        lens.set_shade(crate::windows::atlas::shade_for_gain(28.));
        render(&mut lens, &mut frame);
        let mut lit = 0;
        for (i, (a, b)) in day.chunks_exact(4).zip(frame.chunks_exact(4)).enumerate() {
            let (u, v) = (i % glass::W, i / glass::W);
            if (x..x + w).contains(&u) && (y..y + h).contains(&v) {
                assert_eq!(a, b);
            } else if (427..438).contains(&u) && (955..997).contains(&v) && a[1] > 175 && a[2] < 65
            {
                assert_eq!(a, b);
                lit += 1;
            } else if (386..888).contains(&v) && u < 342 && a[1] > 35 {
                assert!(b[1] < a[1], "metal should dim with ambient light");
            }
        }
        assert!(lit > 8 && frame != day);
        lens.set_shade(0);
        lens.set_slate(false);
        render(&mut lens, &mut frame);
        assert!(color == frame);
        lens.set_model(false);
        render(&mut lens, &mut frame);
        let fallback = frame.clone();
        lens.set_slate(true);
        render(&mut lens, &mut frame);
        assert!(fallback == frame);
        std::fs::remove_dir_all(data).unwrap();
    }
}

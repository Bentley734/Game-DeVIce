//! Artwork on the held Game Boy: replaces the phone body's own BC7 textures while the handheld is out.
//! The host asks [`patch`] for the pixels each time such a texture streams in or is bumped; with no art set
//! the phone's own picture stays.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard};

use pengvin_mod::Host;

/// The phone body's BC7 textures (title 1.0.2.1), by name hash.
pub const COLOUR: u64 = 0x311d_c3dc_8c24_cf97;
pub const MASK: u64 = 0xa008_ffd3_98aa_1534;
pub const NORMAL: u64 = 0x1623_7e7f_a8e3_39bc;

pub struct Art {
    pub w: usize,
    pub h: usize,
    /// `w * h` RGBA texels, top row first.
    pub rgba: Vec<u8>,
}

#[derive(Default)]
struct State {
    art: HashMap<u64, Art>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Host callback: `rgba` is `w * h` texels of a level whose full size is `uv_w * uv_h`, from row `y0` on.
unsafe extern "C" fn patch(rgba: *mut u8, w: usize, h: usize, y0: usize, uv_w: usize, uv_h: usize, name: u64, _: usize) {
    if rgba.is_null() || uv_w == 0 || uv_h == 0 {
        return;
    }
    // SAFETY: the host lends `w * h` RGBA texels for this call.
    let px = unsafe { std::slice::from_raw_parts_mut(rgba, w * h * 4) };
    let s = state();
    let Some(art) = s.art.get(&name) else { return };
    // Box filter: smaller levels average the texels they cover.
    let span = |i: usize, n: usize, full: usize| {
        let a = (i * full / n).min(full - 1);
        (a, ((i + 1) * full / n).clamp(a + 1, full))
    };
    for y in 0..h {
        let (v0, v1) = span((y + y0).min(uv_h - 1), uv_h, art.h);
        for x in 0..w {
            let (u0, u1) = span(x.min(uv_w - 1), uv_w, art.w);
            let mut sum = [0u32; 4];
            for v in v0..v1 {
                for u in u0..u1 {
                    let o = (v * art.w + u) * 4;
                    for k in 0..4 {
                        sum[k] += u32::from(art.rgba[o + k]);
                    }
                }
            }
            let n = ((v1 - v0) * (u1 - u0)) as u32;
            let o = (y * w + x) * 4;
            for k in 0..4 {
                px[o + k] = (sum[k] / n) as u8;
            }
        }
    }
}

/// At mod start, before the phone's textures stream in.
pub fn register(h: &Host) {
    let g = h.gpu_ext();
    g.tex_set_enabled(true);
    for name in [COLOUR, MASK, NORMAL] {
        // SAFETY: `patch` is a plain function in this library and uses no user data; the host drops it on shutdown.
        unsafe { g.tex_register_custom_bc7(name, 0.0, 1.0, patch, 0) };
    }
}

/// Sets or removes the art of one texture and has the host apply it. False if the host refused.
pub fn set(h: &Host, name: u64, art: Option<Art>) -> bool {
    {
        let mut s = state();
        match art {
            Some(a) if a.w > 0 && a.h > 0 && a.rgba.len() >= a.w * a.h * 4 => s.art.insert(name, a),
            Some(_) => return false,
            None => s.art.remove(&name),
        };
    }
    h.gpu_ext().tex_bump_custom_bc7(name)
}

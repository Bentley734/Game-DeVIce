//! The Digamma tile uses the phone screen only. Its C front end borrows
//! the worker's one Machine until close. Never call it from a script tick.
use super::*;
use input::Gamepad;
use std::{
    ffi::{CString, c_char},
    path::Path,
    ptr,
};

unsafe extern "C" {
    fn dg_ui_open(dir: *const c_char, machine: *mut std::ffi::c_void) -> i32;
    #[cfg(not(test))]
    fn dg_ui_tick(now: f64, pad: *const Gamepad, frame: *mut *const u8) -> i32;
    #[cfg(test)]
    #[link_name = "dg_ui_tick_simulated"]
    fn dg_ui_tick(now: f64, pad: *const Gamepad, frame: *mut *const u8) -> i32;
    fn dg_ui_sticks() -> i32;
    fn dg_ui_close();
}

// Embedded resources have static lifetimes. No file or module lookup needed,
// even in ASI tests where the host executable has its own resource table.
#[unsafe(no_mangle)]
unsafe extern "C" fn gd_skin(id: u32, length: *mut u32) -> *const u8 {
    if length.is_null() {
        return ptr::null();
    }
    macro_rules! skin {
        ($file:literal) => {
            include_bytes!(concat!("../../windows/digamma/art/", $file, ".bgra"))
        };
    }
    let data: &[u8] = match id {
        10 => skin!("pocket-black"),
        11 => skin!("atomic-pink"),
        13 => skin!("pikachu"),
        14 => skin!("bulbasaur"),
        15 => skin!("charmander"),
        16 => skin!("squirtle"),
        17 => skin!("rayquaza-sp"),
        _ => return ptr::null(),
    };
    unsafe {
        *length = data.len() as u32;
    }
    data.as_ptr()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn gd_digamma_icon(out: *mut u8, len: usize) -> i32 {
    const ICON: &[u8; 256 * 256 * 4] = include_bytes!("../../windows/digamma/art/iphone.rgba");
    if out.is_null() || len < 128 * 128 * 4 {
        return 0;
    }
    // The bridge supplies a writable RGBA8 buffer, 128 pixels square.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, 128 * 128 * 4) };
    for (i, pixel) in dst.chunks_exact_mut(4).enumerate() {
        let src = ((i / 128) * 512 + (i % 128) * 2) * 4;
        for (c, channel) in pixel.iter_mut().enumerate() {
            let p = src + c;
            *channel = ((ICON[p] as u16
                + ICON[p + 4] as u16
                + ICON[p + 1024] as u16
                + ICON[p + 1028] as u16
                + 2)
                / 4) as u8;
        }
    }
    1
}

// The phone maps its whole 512 x 1024 texture onto a 9:16 display.
// Filter in pixel-center coordinates and convert top-down BGRX to RGBA.
fn picture(src: &[u8], dst: &mut [u8]) {
    fn sample(i: usize, source: usize, dest: usize) -> (usize, u32) {
        let pos = (2 * i + 1) * source * 128 / dest - 128;
        (pos >> 8, (pos & 255) as u32)
    }
    let cols: [_; 512] = std::array::from_fn(|x| sample(x, 864, 512));
    for (y, row) in dst.chunks_exact_mut(512 * 4).enumerate() {
        let (top, fy) = sample(y, 1536, 1024);
        let pair = &src[top * 864 * 4..(top + 2) * 864 * 4];
        for (p, &(x, fx)) in row.chunks_exact_mut(4).zip(&cols) {
            let mix = |j: usize| (256 - fx) * pair[j] as u32 + fx * pair[j + 4] as u32;
            for c in 0..3 {
                let j = 4 * x + 2 - c;
                p[c] = (((256 - fy) * mix(j) + fy * mix(j + 864 * 4) + 32768) >> 16) as u8;
            }
            p[3] = 255;
        }
    }
}

struct Ui<'a>(std::marker::PhantomData<&'a mut Machine>);
impl<'a> Ui<'a> {
    fn open(data: &Path, machine: &'a mut Machine) -> Option<Self> {
        let dir = CString::new(data.to_str()?).ok()?;
        // dg_ui_open copies the path. The worker owns the native singleton,
        // and this borrow prevents any other use of Machine until Drop.
        if unsafe { dg_ui_open(dir.as_ptr(), ptr::from_mut(machine).cast()) } == 1 {
            Some(Self(std::marker::PhantomData))
        } else {
            None
        }
    }
    fn tick(&mut self, now: f64, pad: Option<&Gamepad>, out: &mut [u8]) -> i32 {
        let mut frame = ptr::null();
        let status = unsafe { dg_ui_tick(now, pad.map_or(ptr::null(), ptr::from_ref), &mut frame) };
        if status > 0 {
            if frame.is_null() {
                return -1;
            }
            // The native view owns this DIB until the next tick or close.
            picture(
                unsafe { std::slice::from_raw_parts(frame, 864 * 1536 * 4) },
                out,
            );
        }
        status
    }
}
impl Drop for Ui<'_> {
    fn drop(&mut self) {
        unsafe {
            dg_ui_close();
        }
    }
}

pub(super) fn run(data: &Path, session: u64, machine: &mut Machine, out: &mut Vec<u8>) {
    let mut input = input::Input::default();
    if let Some(mut ui) = Ui::open(data, machine) {
        let start = Instant::now();
        while RUNNING.load(Acquire) && SESSION.load(Acquire) == session {
            let focus = cfg!(test) || input::focused();
            let raw = (focus && !cfg!(test)).then(|| input.sample());
            if input.sony_connected() {
                SONY_SESSION.store(session, Release);
            }
            let pad = raw
                .as_ref()
                .map(|r| Gamepad::from(&r.pad))
                .unwrap_or_default();
            let status = ui.tick(
                1. + start.elapsed().as_secs_f64(),
                focus.then_some(&pad),
                out,
            );
            let free = focus && unsafe { dg_ui_sticks() } != 0;
            STICKS_SESSION.store(if free { session } else { 0 }, Release);
            if status < 0 {
                if raw.as_ref().is_some_and(confirm_held) {
                    EXIT_CONFIRM.store(session, Release);
                }
                break;
            }
            if status > 0 {
                let mut frame = lock(&LAST);
                frame.rgba.clone_from(out);
                frame.serial = frame.serial.wrapping_add(1).max(1);
                frame.session = session;
                frame.phone_hud = false;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    let _ = SESSION.compare_exchange(session, session & !255, AcqRel, Acquire);
    wait_release(session, &mut input);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn phone_ui_can_start_a_cart_then_resume_after_the_handheld() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("digamma-phone");
        let mut app = App::new(data.clone());
        fs::copy("tests/demo.gbc", data.join("roms/GBC/demo.gbc")).unwrap();
        let mut m = Machine::silent(data.clone());
        let mut pixels = vec![0; BYTES];
        let state = data.join("states/GBC/demo.gbc.state");
        let recent = data.join("last");
        for pass in 0..2 {
            let mut ui = Ui::open(&data, &mut m).expect("open phone");
            let mut pad = Gamepad::default();
            assert_eq!(ui.tick(1., Some(&pad), &mut pixels), 1);
            let library = pixels.clone();
            assert!(library.chunks_exact(4).all(|p| p[3] == 255));
            // Home > GBC > demo, then on second launch choose the resume row.
            let mut input = vec![];
            if pass == 0 {
                input.extend([2, 0, 0x1000, 0]);
            }
            input.extend([0x1000, 0]);
            input.extend([0; 24]);
            let mut frames = 0;
            for (n, buttons) in input.into_iter().enumerate() {
                pad.buttons = buttons;
                let status = ui.tick(1. + (n + 1) as f64 * 0.018, Some(&pad), &mut pixels);
                assert!(status >= 0);
                frames += status;
            }
            assert!(frames > 10, "expected live gameplay, got {frames} frames");
            assert!(pixels != library);
            assert_eq!(fs::read_to_string(&recent).unwrap(), "GBC/demo.gbc");
            if pass == 1 {
                // Quick Resume > shortcut mode > Back > home > close.
                for (i, buttons) in [0xc0, 0, 0x80, 0, 0, 0x2000].into_iter().enumerate() {
                    pad.buttons = buttons;
                    let status = ui.tick(1.7 + i as f64 * 0.02, Some(&pad), &mut pixels);
                    assert_eq!(status < 0, buttons == 0x2000);
                }
            }
            assert_eq!(ui.tick(2., None, &mut pixels), 0);
            drop(ui);
            assert!(!m.is_loaded());
            assert_eq!(&fs::read(&state).unwrap()[..4], b"DGS1");
            app.open(&mut m);
            assert!(m.is_loaded());
            assert!(app.screen == Screen::Playing);
            m.frames(emu::A, 10);
            app.close(&mut m);
        }
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn digamma_preferences_and_game_tools_survive_reopening() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("digamma-profile");
        let _app = App::new(data.clone());
        fs::copy("tests/demo.gbc", data.join("roms/GBC/demo.gbc")).unwrap();
        fs::write(data.join("last"), "GBC/demo.gbc").unwrap();
        // A synthetic Digamma profile starts with GTA sticks enabled.
        // A supplied fixture can also exercise the original PNG renderer.
        let mut expected_skins = 8;
        if let Some(src) = std::env::var_os("GD_DIGAMMA_PROFILE").map(PathBuf::from) {
            fs::copy(src.join("preferences.bin"), data.join("preferences.bin")).unwrap();
            fs::create_dir_all(data.join("skins")).unwrap();
            for file in fs::read_dir(src.join("skins")).unwrap().flatten() {
                if file
                    .path()
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("png"))
                {
                    fs::copy(file.path(), data.join("skins").join(file.file_name())).unwrap();
                    expected_skins += 1;
                }
            }
        } else {
            fs::write(
                data.join("preferences.bin"),
                [0u8, 0, 0, 0, 0, 0, 3, 1, 129, 5],
            )
            .unwrap();
        }
        let prefs = fs::read(data.join("preferences.bin")).unwrap();
        let mut pixels = vec![0; BYTES];
        let mut m = Machine::silent(data.clone());
        unsafe extern "C" {
            fn pc_skins_scan(force: i32) -> i32;
            fn pc_skin_count() -> i32;
        }
        for _ in 0..2 {
            let mut ui = Ui::open(&data, &mut m).unwrap();
            unsafe {
                pc_skins_scan(0);
                assert_eq!(pc_skin_count(), expected_skins);
            }
            let mut pad = Gamepad::default();
            for (i, b) in [0, 0x1000, 0, 0, 0].into_iter().enumerate() {
                pad.buttons = b;
                assert!(ui.tick(1. + i as f64 * 0.02, Some(&pad), &mut pixels) >= 0);
            }
            assert_eq!(
                unsafe { dg_ui_sticks() },
                i32::from(prefs.get(7) == Some(&1))
            );
            // L3 + L2 in the GTA profile opens tools and recaptures the sticks.
            let mut raw = pad::Pad::default();
            raw.buttons = pad::PAD_LEFT_THUMB;
            raw.left_trigger = 1.;
            assert_eq!(ui.tick(1.15, Some(&Gamepad::from(&raw)), &mut pixels), 1);
            assert_eq!(unsafe { dg_ui_sticks() }, 0);
            drop(ui);
            assert_eq!(fs::read(data.join("preferences.bin")).unwrap(), prefs);
        }
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn phone_scaler_preserves_channel_order_and_orientation() {
        let mut frame = vec![0; 864 * 1536 * 4];
        frame[..864 * 2 * 4]
            .chunks_exact_mut(4)
            .for_each(|px| px.copy_from_slice(&[1, 2, 3, 0]));
        frame[864 * 1534 * 4..]
            .chunks_exact_mut(4)
            .for_each(|px| px.copy_from_slice(&[90, 80, 70, 9]));
        let mut dest = vec![0; BYTES];
        picture(&frame, &mut dest);
        assert_eq!(&dest[..4], &[3, 2, 1, 255]);
        assert_eq!(&dest[BYTES - 4..], &[70, 80, 90, 255]);
    }
}

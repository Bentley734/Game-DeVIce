//! The Windows Digamma UI borrows the same emulator as the in-hand player.
//! All callbacks run synchronously on the emulator worker. C must give each
//! call exclusive access to the live Machine and valid, disjoint C buffers.
//! Nothing borrowed here is kept after a callback returns.

use super::*;
use std::fs;
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::panic::{AssertUnwindSafe, catch_unwind};

const WIDTH: usize = 120;
const HEIGHT: usize = 80;
const STAMP: usize = 17; // YYYY-MM-DD HH:MM and a terminating zero
const PIXELS: usize = WIDTH * HEIGHT * 4;

// A thumbnail is optional. Only display it alongside the exact file write
// it was made for, even if the user has restored an older DGS1 by hand.
pub(super) fn save_preview(path: &Path) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let mut image = vec![0u8; 8 + STAMP + PIXELS];
    image[..8].copy_from_slice(&metadata.last_write_time().to_le_bytes());
    let stamp = keeper::now().stamp.replace('.', ":");
    if let Some(stamp) = stamp.as_bytes().get(..STAMP - 1) {
        image[8..8 + STAMP - 1].copy_from_slice(stamp);
    }
    let pixels = &mut image[8 + STAMP..];
    pixels.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    // SAFETY: the core owns this frame until the next worker operation.
    let v = unsafe { digamma_pixels() };
    let (sw, sh) = (v.width as usize, v.height as usize);
    if !v.rgba.is_null()
        && (1..=1024).contains(&sw)
        && (1..=1024).contains(&sh)
        && v.pitch >= sw * 4
    {
        let w = WIDTH.min(HEIGHT * sw / sh);
        let h = HEIGHT.min(WIDTH * sh / sw);
        for y in 0..h {
            let row = (y + (HEIGHT - h) / 2) * WIDTH;
            let sy = (2 * y + 1) * sh / (2 * h);
            for x in 0..w {
                let sx = (2 * x + 1) * sw / (2 * w);
                let dst = (row + (WIDTH - w) / 2 + x) * 4;
                // SAFETY: nearest-neighbour sampling stays inside the frame.
                let rgb =
                    unsafe { std::slice::from_raw_parts(v.rgba.add(sy * v.pitch + sx * 4), 3) };
                pixels[dst..dst + 3].copy_from_slice(rgb);
            }
        }
    }
    let _ = replace(&path.with_extension("preview"), &image);
}

fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_added_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

fn slot_path(m: &Machine, slot: c_int) -> Result<PathBuf, String> {
    let state = &m.loaded.as_ref().ok_or("no cartridge")?.state;
    match slot {
        0 => Ok(state.clone()),
        1..=3 => Ok(state.with_extension(format!("slot{slot}.state"))),
        _ => Err("invalid slot".into()),
    }
}

fn save_battery(m: &mut Machine) -> Result<(), String> {
    if m.is_loaded() {
        let rtc = m.keep_clock();
        // SAFETY: this is the only worker that owns the loaded core.
        if unsafe { digamma_save() } != 0 || rtc.is_err() {
            return Err("could not save battery or clock".into());
        }
    }
    Ok(())
}

// Keep unwinding Rust code out of the C UI. The caller retains the Machine
// for the entire session and lends it only for the duration of each call.
unsafe fn command(
    machine: *mut Machine,
    op: impl FnOnce(&mut Machine) -> Result<(), String>,
) -> c_int {
    match catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the caller fulfils the module's single-worker contract.
        let m = unsafe { machine.as_mut() }.ok_or("missing machine")?;
        op(m)
    })) {
        Ok(Ok(())) => 0,
        _ => -1,
    }
}

/// The C library supplies its own fixed-width key array. Count complete
/// UTF-8 keys even beyond its capacity so the picker can report truncation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_scan(
    machine: *mut Machine,
    keys: *mut c_char,
    stride: usize,
    count: usize,
) -> c_int {
    let mut total = 0;
    // SAFETY: C provides count rows of stride bytes. Each NUL-terminated
    // string fits its own row and all offsets are checked before writing.
    let result = unsafe {
        command(machine, |m| {
            if (count != 0 && keys.is_null()) || stride == 0 || count > isize::MAX as usize / stride
            {
                return Err("invalid library buffer".into());
            }
            let dir = m.data.join("roms");
            if !dir.is_dir() {
                return Err("missing library".into());
            }
            let mut names = app::scan(&dir);
            names.retain(|n| n.len() < stride && app::valid_cartridge(n));
            total = c_int::try_from(names.len()).map_err(|_| "library too large")?;
            for (i, name) in names.iter().take(count).enumerate() {
                let row = keys.add(i * stride);
                std::ptr::copy_nonoverlapping(name.as_ptr(), row.cast(), name.len());
                *row.add(name.len()) = 0;
            }
            Ok(())
        })
    };
    if result == 0 { total } else { -1 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_load(
    machine: *mut Machine,
    key: *const c_char,
    resume: c_int,
) -> c_int {
    // SAFETY: key is a NUL-terminated UTF-8 cartridge key from the UI.
    unsafe {
        command(machine, |m| {
            if key.is_null() {
                return Err("missing key".into());
            }
            let name = CStr::from_ptr(key)
                .to_str()
                .map_err(|_| "invalid key")?
                .replace('\\', "/");
            if !app::valid_cartridge(&name) || !m.data.join("roms").join(&name).is_file() {
                return Err("invalid cartridge".into());
            }
            if m.is_loaded() {
                save_battery(m)?;
                m.save_state()?;
            }
            m.load(&name, resume != 0)?;
            // Machine::load permits a cold start when restore fails. An
            // explicit Quick Resume must not overwrite an unreadable slot.
            let failed_resume =
                resume != 0 && !m.has_run() && slot_path(m, 0)?.try_exists().unwrap_or(true);
            if failed_resume || replace(&m.data.join("last"), name.as_bytes()).is_err() {
                m.unload();
                return Err("could not resume or remember cartridge".into());
            }
            Ok(())
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_unload(machine: *mut Machine) {
    // SAFETY: the worker keeps the Machine alive through this callback.
    unsafe {
        command(machine, |m| {
            if m.is_loaded() {
                // C steps the core directly, so has_run() alone cannot tell
                // whether this session has made progress.
                let saved = m.save_state();
                m.unload();
                saved?;
            }
            Ok(())
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_save(machine: *mut Machine) -> c_int {
    // SAFETY: the worker owns the active core.
    unsafe { command(machine, save_battery) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_sound(machine: *mut Machine, on: c_int, volume: f32) {
    // SAFETY: the worker owns the active core.
    unsafe {
        command(machine, |m| {
            set_volume(if volume.is_finite() {
                volume.clamp(0., 1.)
            } else {
                0.
            });
            silence(on == 0 || !m.is_loaded());
            Ok(())
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_recent(
    machine: *mut Machine,
    key: *mut c_char,
    capacity: usize,
) -> c_int {
    // SAFETY: C supplies a writable key buffer of capacity bytes.
    unsafe {
        command(machine, |m| {
            if key.is_null() || capacity == 0 {
                return Err("missing buffer".into());
            }
            *key = 0;
            let last =
                fs::read_to_string(m.data.join("last")).map_err(|_| "no recent cartridge")?;
            let name = last.trim().replace('\\', "/");
            if name.len() >= capacity
                || !app::valid_cartridge(&name)
                || !m.data.join("roms").join(&name).is_file()
            {
                return Err("invalid recent cartridge".into());
            }
            std::ptr::copy_nonoverlapping(name.as_ptr(), key.cast(), name.len());
            *key.add(name.len()) = 0;
            Ok(())
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_slot(
    machine: *mut Machine,
    slot: c_int,
    action: c_int,
) -> c_int {
    // SAFETY: the single worker serializes all state operations.
    let result = unsafe {
        command(machine, |m| {
            let path = slot_path(m, slot)?;
            match action {
                0 => m.state_reader(&path).map(|_| ()),
                1 => {
                    // A replaced ROM with the same name must not silently
                    // overwrite another cartridge's manual slot.
                    if slot != 0 && path.try_exists().map_err(|_| "cannot check slot")? {
                        m.state_reader(&path)?;
                    }
                    save_battery(m)?;
                    m.save_state_to(&path)
                }
                2 => {
                    save_battery(m)?;
                    m.load_state_from(&path)
                }
                _ => Err("invalid action".into()),
            }
        })
    };
    if action == 0 {
        c_int::from(result == 0)
    } else {
        result
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gd_shared_preview(
    machine: *mut Machine,
    slot: c_int,
    rgba: *mut u8,
    stamp: *mut c_char,
    capacity: usize,
) -> c_int {
    // SAFETY: C provides a 120x80 RGBA buffer and a separate timestamp buffer.
    unsafe {
        command(machine, |m| {
            if rgba.is_null() || stamp.is_null() || capacity < STAMP {
                return Err("invalid preview buffers".into());
            }
            let path = slot_path(m, slot)?;
            let (file, _) = m.state_reader(&path)?;
            let time = file
                .metadata()
                .map_err(|_| "cannot inspect state")?
                .last_write_time()
                .to_le_bytes();
            let mut image = vec![0u8; 8 + STAMP + PIXELS];
            if fs::File::open(path.with_extension("preview"))
                .and_then(|mut f| f.read_exact(&mut image))
                .is_ok()
                && image[..8] == time
            {
                std::ptr::copy_nonoverlapping(image.as_ptr().add(8 + STAMP), rgba, PIXELS);
                std::ptr::copy_nonoverlapping(image.as_ptr().add(8), stamp.cast(), STAMP - 1);
                *stamp.add(STAMP - 1) = 0;
            } else {
                // Legacy DGS1 files are valid slots without any sidecar.
                let pixels = std::slice::from_raw_parts_mut(rgba, PIXELS);
                pixels.fill(0);
                pixels.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
                *stamp = 0;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Screen};
    use crate::emu::tests::{alone, clock_cartridge, folder};

    fn demo(id: &str) -> (App, Machine) {
        let data = folder(id);
        let app = App::new(data.clone());
        fs::copy("tests/demo.gbc", data.join("roms/GBC/demo.gbc")).unwrap();
        (app, Machine::silent(data))
    }

    #[test]
    fn shared_scan_preserves_utf8_order_and_respects_row_capacity() {
        let _one = alone();
        let (mut app, mut m) = demo("shared-scan");
        for path in ["GBC/雪.gbc", "alpha.gb", "ignored.txt"] {
            fs::copy("tests/demo.gbc", app.data.join("roms").join(path)).unwrap();
        }
        app.open(&mut m);
        assert_eq!(app.roms.len(), 3);
        let mut keys = [1; 3 * 24 + 1];
        // SAFETY: 24-byte rows fit the supplied buffer, with a sentinel after them.
        unsafe {
            assert_eq!(gd_shared_scan(&mut m, keys.as_mut_ptr(), 24, 2), 3);
            assert_eq!(keys[48], 1);
            assert_eq!(gd_shared_scan(&mut m, keys.as_mut_ptr(), 24, 3), 3);
            assert_eq!(keys[72], 1);
            for (row, expected) in keys.chunks_exact(24).zip(&app.roms) {
                assert_eq!(CStr::from_ptr(row.as_ptr()).to_str().unwrap(), expected);
            }
            // Only the short, flat file fits a nine-byte row.
            assert_eq!(gd_shared_scan(&mut m, keys.as_mut_ptr(), 9, 3), 1);
            assert_eq!(CStr::from_ptr(keys.as_ptr()), c"alpha.gb");
            assert_eq!(gd_shared_scan(&mut m, std::ptr::null_mut(), 24, 0), 3);
            assert_eq!(gd_shared_scan(&mut m, keys.as_mut_ptr(), 0, 1), -1);
            assert_eq!(gd_shared_scan(&mut m, keys.as_mut_ptr(), usize::MAX, 2), -1);
        }
        fs::remove_dir_all(app.data).unwrap();
    }

    #[test]
    fn handheld_and_digamma_resume_the_same_cartridge_both_ways() {
        let _one = alone();
        let (mut app, mut m) = demo("shared-both-ways");
        let auto = app.data.join("states/GBC/demo.gbc.state");
        app.open(&mut m);
        app.press(&mut m, A);
        let idle = m.frames(0, 30);
        let first = m.frames(A, 30);
        assert!(idle != first);
        app.close(&mut m);
        assert_eq!(&fs::read(&auto).unwrap()[..4], b"DGS1");
        let mut recent = [0; 264];
        // SAFETY: each FFI call has exclusive access to the test machine.
        unsafe {
            assert_eq!(
                gd_shared_recent(&mut m, recent.as_mut_ptr(), recent.len()),
                0
            );
            assert_eq!(CStr::from_ptr(recent.as_ptr()), c"GBC/demo.gbc");
            assert_eq!(gd_shared_load(&mut m, recent.as_ptr(), 1), 0);
            assert!(m.has_run());
            assert!(m.frames(0, 5) == first);
            // This is the C UI's real stepping path, outside Machine::run.
            for _ in 0..10 {
                digamma_frame_with_video(B, 1);
            }
            m.publish();
            let second = FRAME.lock().unwrap().rgba.clone();
            assert!(second != first && second != idle);
            gd_shared_unload(&mut m);
            assert!(!m.is_loaded());
            app.open(&mut m);
            assert_eq!(app.screen, Screen::Playing);
            assert!(m.has_run());
            assert!(m.frames(0, 5) == second);
        }
        app.close(&mut m);
        fs::remove_dir_all(app.data).unwrap();
    }

    #[test]
    fn manual_slots_are_independent_atomic_and_checked_before_restore() {
        let _one = alone();
        let (app, mut m) = demo("shared-slots");
        let slot = |m: &mut Machine, index, action| unsafe { gd_shared_slot(m, index, action) };
        let auto = app.data.join("states/GBC/demo.gbc.state");
        let manual = app.data.join("states/GBC/demo.gbc.slot1.state");
        assert_eq!(slot(&mut m, 0, 0), 0);
        assert_ne!(slot(&mut m, 0, 1), 0);
        assert_eq!(
            unsafe { gd_shared_load(&mut m, c"GBC\\demo.gbc".as_ptr(), 1) },
            0
        );
        assert_eq!(
            fs::read_to_string(app.data.join("last")).unwrap(),
            "GBC/demo.gbc"
        );
        let idle = m.frames(0, 30);
        for i in 1..=3 {
            assert_eq!(slot(&mut m, i, 0), 0);
            assert_eq!(slot(&mut m, i, 1), 0);
            assert_eq!(slot(&mut m, i, 0), 1);
        }
        assert!(!auto.exists());
        let original = fs::read(&manual).unwrap();
        let scrolled = m.frames(A, 20);
        assert!(idle != scrolled);
        assert_eq!(slot(&mut m, 0, 1), 0);
        let checkpoint = fs::read(&auto).unwrap();
        let block = manual.with_extension("tmp");
        fs::create_dir(&block).unwrap();
        assert_ne!(slot(&mut m, 1, 1), 0);
        assert!(fs::read(&manual).unwrap() == original);
        fs::remove_dir(block).unwrap();
        assert_eq!(slot(&mut m, 1, 2), 0);
        assert!(m.frames(0, 5) == idle);
        assert_eq!(slot(&mut m, 0, 2), 0);
        assert!(m.frames(0, 5) == scrolled);
        assert_eq!(slot(&mut m, 1, 1), 0);
        assert!(fs::read(&manual).unwrap() != original);
        assert!(fs::read(&auto).unwrap() == checkpoint);
        for i in [-1, 4, i32::MAX] {
            assert_eq!(slot(&mut m, i, 0), 0);
            assert_ne!(slot(&mut m, i, 1), 0);
            assert_ne!(slot(&mut m, i, 2), 0);
        }
        assert_ne!(slot(&mut m, 0, -1), 0);
        let mut wrong = original;
        wrong[15] ^= 1;
        fs::write(&manual, &wrong).unwrap();
        assert_eq!(slot(&mut m, 1, 0), 0);
        assert_ne!(slot(&mut m, 1, 2), 0);
        assert_ne!(slot(&mut m, 1, 1), 0);
        assert!(fs::read(&manual).unwrap() == wrong);
        assert!(m.frames(0, 5) == scrolled);
        unsafe { gd_shared_unload(&mut m) };
        fs::write(&auto, b"truncated").unwrap();
        assert_ne!(
            unsafe { gd_shared_load(&mut m, c"GBC/demo.gbc".as_ptr(), 1) },
            0
        );
        assert!(!m.is_loaded());
        unsafe { gd_shared_unload(&mut m) };
        assert_eq!(fs::read(auto).unwrap(), b"truncated");
        fs::remove_dir_all(app.data).unwrap();
    }

    #[test]
    fn checked_c_buffers_recent_path_and_legacy_preview() {
        let _one = alone();
        let (app, mut m) = demo("shared-checks");
        let mut key = [1; 32];
        let mut stamp = [1; STAMP + 1];
        let mut pixels = vec![1; PIXELS + 1];
        let last = app.data.join("last");
        fs::write(&last, "../demo.gbc").unwrap();
        // SAFETY: these are live buffers, including one sentinel after each output.
        unsafe {
            assert_ne!(gd_shared_recent(&mut m, key.as_mut_ptr(), key.len()), 0);
            assert_eq!(key[0], 0);
            for bad in [
                c"../demo.gbc",
                c"GBC\\..\\demo.gbc",
                c"C:\\demo.gbc",
                c"missing.gbc",
            ] {
                assert_ne!(gd_shared_load(&mut m, bad.as_ptr(), 1), 0);
            }
            assert_eq!(fs::read_to_string(&last).unwrap(), "../demo.gbc");
            assert_eq!(gd_shared_load(&mut m, c"GBC/demo.gbc".as_ptr(), 1), 0);
            assert_ne!(gd_shared_recent(&mut m, key.as_mut_ptr(), 1), 0);
            assert_eq!(&key[..2], &[0, 1]);
            for _ in 0..30 {
                digamma_frame_with_video(0, 1);
            }
            gd_shared_unload(&mut m);
            assert_eq!(gd_shared_load(&mut m, c"GBC/demo.gbc".as_ptr(), 1), 0);
            assert!(m.has_run());
            assert_ne!(
                gd_shared_preview(
                    &mut m,
                    0,
                    pixels.as_mut_ptr(),
                    stamp.as_mut_ptr(),
                    STAMP - 1
                ),
                0
            );
            assert_eq!(
                gd_shared_preview(&mut m, 0, pixels.as_mut_ptr(), stamp.as_mut_ptr(), STAMP),
                0
            );
            assert_eq!(CStr::from_ptr(stamp.as_ptr()).to_bytes().len(), 16);
            assert_eq!(stamp[STAMP], 1);
            assert_eq!(pixels[PIXELS], 1);
            assert!(pixels[..PIXELS].chunks_exact(4).all(|p| p[3] == 255));
            assert!(pixels[..PIXELS].chunks_exact(4).any(|p| p[0] > 0));
            fs::remove_file(app.data.join("states/GBC/demo.gbc.preview")).unwrap();
            assert_eq!(
                gd_shared_preview(&mut m, 0, pixels.as_mut_ptr(), stamp.as_mut_ptr(), STAMP),
                0
            );
            assert_eq!(stamp[0], 0);
            assert_eq!(gd_shared_slot(&mut m, 0, 2), 0);
            gd_shared_unload(&mut m);
        }
        fs::remove_dir_all(app.data).unwrap();
    }

    #[test]
    fn battery_and_clock_follow_the_shared_nested_cartridge() {
        let _one = alone();
        let data = folder("shared-battery");
        let mut app = App::new(data.clone());
        let mut m = Machine::silent(data.clone());
        fs::write(data.join("roms/GBC/clock.gbc"), clock_cartridge()).unwrap();
        assert_eq!(
            unsafe { gd_shared_load(&mut m, c"GBC/clock.gbc".as_ptr(), 1) },
            0
        );
        m.frames(0, 30);
        assert_eq!(unsafe { gd_shared_slot(&mut m, 1, 1) }, 0);
        let memory = m.memory().unwrap();
        let mut changed = memory.clone();
        changed.sram[42] ^= 1;
        assert!(m.change(&memory, &changed));
        let now = keeper::now().seconds;
        m.move_clock(3 * 86_400, now);
        let clock = m.clock(now);
        assert_eq!(unsafe { gd_shared_slot(&mut m, 1, 2) }, 0);
        m.frames(0, 30);
        // The running cartridge still reads the moved clock after restore.
        assert_eq!(m.memory().unwrap().wram[3], 3);
        assert_eq!(m.clock(now), clock);
        assert_eq!(unsafe { gd_shared_save(&mut m) }, 0);
        assert_eq!(
            fs::read(data.join("saves/GBC/clock.gbc.sav")).unwrap()[42],
            changed.sram[42]
        );
        assert!(data.join("saves/GBC/clock.gbc.clock").is_file());
        unsafe { gd_shared_unload(&mut m) };
        app.open(&mut m);
        assert_eq!(m.clock(now), clock);
        assert_eq!(m.memory().unwrap().sram[42], changed.sram[42]);
        app.close(&mut m);
        fs::remove_dir_all(data).unwrap();
    }
}

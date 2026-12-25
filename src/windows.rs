//! Native Windows player. Cores, files and rendering belong to one worker.
//! The VISE script thread only changes the session and consumes complete frames.
pub(crate) mod atlas;
pub mod audio;
mod digamma;
mod extras;
mod input;
pub(crate) mod plate;
pub mod settings;
pub(crate) mod slate;
mod sony;
pub mod world;

use crate::{
    app::{App, Screen},
    body::Pad,
    consoles::*,
    emu::{self, Machine},
    glass, grip, icon,
    keeper::Keeper,
    keys, model,
};
use pengvin_mod::{input as pad, phone::*};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::{
    Mutex, MutexGuard,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*},
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const BYTES: usize = 512 * 1024 * 4;
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static EXTRAS: AtomicBool = AtomicBool::new(false);
static SONY_SESSION: AtomicU64 = AtomicU64::new(0);
// A previous worker iteration cannot release input for a reopened handheld.
static STICKS_SESSION: AtomicU64 = AtomicU64::new(0);
// The upper bytes identify the open session. The low byte stores the two
// coordinates together, including when GTA has neither stick.
const _: () = assert!(grip::HEIGHTS.len() * grip::DISTANCES.len() <= 256);
static HOLD_POSITION: AtomicU64 = AtomicU64::new(0);
const PAUSE_HUD: u64 = 4;
const DIGAMMA: u64 = 5;
static SHELL_ID: AtomicU32 = AtomicU32::new(0);
// A new session never receives a stale frame or a late close from a previous one.
static SESSION: AtomicU64 = AtomicU64::new(0);
// A tile being open does not mean the character's phone has a working display.
// Keep rendering while waiting for a bind, but do not advance the cartridge.
static PHONE_READY: AtomicU64 = AtomicU64::new(0);
// A missing phone can use the regular HUD projection without closing or
// reopening this cartridge. A request never carries into the next launch.
static PHONE_HUD: AtomicU64 = AtomicU64::new(0);
// A menu confirmation can still be down after the phone screen is restored.
// Only the session that just closed may keep its tile disarmed.
static EXIT_CONFIRM: AtomicU64 = AtomicU64::new(0);
struct Picture {
    session: u64,
    serial: u64,
    phone_hud: bool,
    rgba: Vec<u8>,
}
static LAST: Mutex<Picture> = Mutex::new(Picture {
    session: 0,
    serial: 0,
    phone_hud: false,
    rgba: Vec::new(),
});
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn guard<T: Default>(f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_default()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn gd_init(data: *const u16) -> i32 {
    guard(|| {
        let mut slot = lock(&THREAD);
        if slot.is_some() || data.is_null() {
            return 0;
        }
        let Some(n) = (0..32768).find(|i| unsafe { *data.add(*i) == 0 }) else {
            return 0;
        };
        let data = PathBuf::from(std::ffi::OsString::from_wide(unsafe {
            std::slice::from_raw_parts(data, n)
        }));
        if !data.is_absolute() || std::fs::create_dir_all(data.join("roms")).is_err() {
            return 0;
        }
        let prefs = settings::Settings::read(&data);
        let count = if prefs.extras { 3 } else { 2 };
        EXTRAS.store(prefs.extras, Release);
        SHELL_ID.store(prefs.values.main(SHELL) as u32, Release);
        world::SLATE_REQUESTED.store(prefs.slate, Release);
        world::SHELL.store(prefs.values.main(SHELL) as u32, Relaxed);
        world::ENABLED.store(prefs.world, Release);
        RUNNING.store(true, Release);
        let worker = std::thread::Builder::new()
            .name("Game DeVIce".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                guard(|| {
                    let mut machine = Machine::new(
                        data.clone(),
                        audio::Audio::default(),
                        prefs.values.main(VOLUME) as f32,
                    );
                    guard(|| run(data, prefs, &mut machine));
                    machine.unload();
                    machine.stop_audio();
                });
                RUNNING.store(false, Release);
                gd_close();
            });
        match worker {
            Ok(handle) => {
                *slot = Some(handle);
                count
            }
            Err(_) => {
                RUNNING.store(false, Release);
                0
            }
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn gd_shutdown() {
    guard(|| {
        gd_close();
        RUNNING.store(false, Release);
        if let Some(t) = lock(&THREAD).take() {
            t.thread().unpark();
            let _ = t.join();
        }
        lock(&LAST).rgba = Vec::new();
    });
}
#[unsafe(no_mangle)]
extern "C" fn gd_open(mode: i32) -> i32 {
    if !(1..=DIGAMMA as i32).contains(&mode)
        || !RUNNING.load(Acquire)
        || (mode == 3 && !EXTRAS.load(Acquire))
    {
        return 0;
    }
    let prev = SESSION.load(Acquire);
    if prev & 255 != 0
        || SESSION
            .compare_exchange(prev, prev.wrapping_add(256) | mode as u64, AcqRel, Acquire)
            .is_err()
    {
        return 0;
    }
    if let Some(t) = lock(&THREAD).as_ref() {
        t.thread().unpark();
    }
    1
}
#[unsafe(no_mangle)]
extern "C" fn gd_active() -> i32 {
    i32::from(RUNNING.load(Acquire) && SESSION.load(Acquire) & 255 != 0)
}
#[unsafe(no_mangle)]
extern "C" fn gd_exit_held() -> i32 {
    let closing = EXIT_CONFIRM.load(Acquire);
    i32::from(closing != 0 && SESSION.load(Acquire) == (closing & !255) && RUNNING.load(Acquire))
}

fn confirm_held(raw: &keys::Raw) -> bool {
    raw.bits(None) & (emu::A | emu::START) != 0
}
#[unsafe(no_mangle)]
extern "C" fn gd_sony_active() -> i32 {
    let session = SESSION.load(Acquire);
    i32::from(session & 255 != 0 && SONY_SESSION.load(Acquire) == session)
}
#[unsafe(no_mangle)]
extern "C" fn gd_gta_sticks() -> i32 {
    let session = SESSION.load(Acquire);
    i32::from(matches!(session & 255, 1 | 2 | DIGAMMA) && STICKS_SESSION.load(Acquire) == session)
}
fn publish_sticks(session: u64, free: bool, prefs: &settings::Settings) {
    if session & 255 == 1 {
        let (height, distance) = if free {
            (prefs.hold_height, prefs.hold_distance)
        } else if !prefs.gta_sticks {
            (prefs.hold_height_off, grip::DEFAULT_DISTANCE)
        } else {
            // A temporary menu or focus change while free look is enabled.
            grip::ORIGINAL_HOLD
        };
        let position = height * grip::DISTANCES.len() + distance;
        HOLD_POSITION.store((session & !255) | position as u64, Release);
    }
    STICKS_SESSION.store(if free { session } else { 0 }, Release);
}

// The pose worker follows the live cartridge, including temporary returns to the menu.
pub(crate) fn hold_position() -> (usize, usize) {
    let session = SESSION.load(Acquire);
    let snapshot = HOLD_POSITION.load(Acquire);
    if session & 255 != 1 || snapshot >> 8 != session >> 8 {
        return grip::ORIGINAL_HOLD;
    }
    let position = (snapshot & 255) as usize;
    (
        position / grip::DISTANCES.len(),
        position % grip::DISTANCES.len(),
    )
}
#[unsafe(no_mangle)]
extern "C" fn gd_phone_ready(visible: i32) {
    let session = SESSION.load(Acquire);
    if session & 255 == 1 {
        PHONE_READY.store(if visible != 0 { session } else { 0 }, Release);
    }
}

fn can_play(session: u64) -> bool {
    session & 255 != 1 || PHONE_READY.load(Acquire) == session
}

fn phone_hud(session: u64) -> bool {
    session & 255 == 1 && PHONE_HUD.load(Acquire) == session
}

#[unsafe(no_mangle)]
extern "C" fn gd_phone_hud(enable: i32) {
    let session = SESSION.load(Acquire);
    if session & 255 == 1 {
        PHONE_READY.store(0, Release);
        PHONE_HUD.store(if enable != 0 { session } else { 0 }, Release);
    }
}

#[unsafe(no_mangle)]
extern "C" fn gd_close() {
    SESSION.fetch_and(!255, AcqRel);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn gd_frame(out: *mut u8, len: usize, last: u64) -> u64 {
    if out.is_null() || len < BYTES {
        return 0;
    }
    let frame = lock(&LAST);
    let session = SESSION.load(Acquire);
    // Never draw the unwrapped 3D atlas on the HUD or bind a HUD frame
    // to the phone while the renderer is catching up with a display change.
    if frame.serial == last || frame.session != session || frame.rgba.len() != BYTES
        || frame.phone_hud != phone_hud(session)
    {
        return 0;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(frame.rgba.as_ptr(), out, BYTES);
    }
    frame.serial
}
fn copy_icon(out: *mut u8, len: usize, pc: bool) -> i32 {
    guard(|| {
        if out.is_null() || len < (icon::SIDE * icon::SIDE * 4) as usize {
            return 0;
        }
        let icon = if pc {
            icon::pc()
        } else {
            icon::draw(SHELL_ID.load(Acquire))
        };
        unsafe {
            std::ptr::copy_nonoverlapping(icon.as_ptr(), out, icon.len());
        }
        1
    })
}
#[unsafe(no_mangle)]
extern "C" fn gd_icon(out: *mut u8, len: usize) -> i32 {
    copy_icon(out, len, false)
}
#[unsafe(no_mangle)]
extern "C" fn gd_pc_icon(out: *mut u8, len: usize) -> i32 {
    copy_icon(out, len, true)
}

fn run(data: PathBuf, mut prefs: settings::Settings, m: &mut Machine) {
    let mut app = App::new(data.clone());
    let mut keeper = Keeper::new(data.clone());
    let mut out = vec![0; BYTES];
    while RUNNING.load(Acquire) {
        let session = SESSION.load(Acquire);
        let mode = session & 255;
        if mode == 0 {
            std::thread::park_timeout(Duration::from_millis(250));
            continue;
        }
        if mode == DIGAMMA {
            digamma::run(&data, session, m, &mut out);
            emu::set_volume(prefs.values.main(VOLUME) as f32);
            continue;
        }
        let mut desk = None;
        let mut device = model::Handheld::default();
        let mut lens = glass::Glass::default();
        app.out = true;
        app.from_pause = mode == PAUSE_HUD;
        app.settings = None;
        app.notice = None;
        if mode == 3 {
            desk = Some(extras::Desk::open(&data, &mut keeper, m));
        } else {
            app.open(m);
        }
        prefs.values.console = app.console;
        let step = prefs.values.now(OPENS) as u32;
        let file = data.join("zoom");
        let mut zoom = if step == 0 {
            std::fs::read_to_string(&file)
                .ok()
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|z| z.is_finite())
                .unwrap_or(0.5)
                .clamp(0., 1.)
        } else {
            (step - 1) as f32 / 4.
        };
        let mut controls = Controls::default();
        // Drop the controller handle when leaving this session.
        let mut input = input::Input::default();
        let start = Instant::now();
        let mut draw_at = start;
        let mut tick = start;
        let mut first_frame = true;
        let mut displayed = false;
        while app.out && RUNNING.load(Acquire) && SESSION.load(Acquire) == session {
            std::thread::sleep(Duration::from_millis(4));
            let now = Instant::now();
            let dt = now.duration_since(tick).as_secs_f32().min(0.1);
            tick = now;
            let focus = input::focused() && !cfg!(test);
            let raw = if focus {
                let raw = input.sample();
                if input.sony_connected() {
                    SONY_SESSION.store(session, Release);
                }
                raw
            } else {
                keys::Raw {
                    pad: Default::default(),
                    mouse: 0,
                    vk: [false; keys::VKS.len()],
                }
            };
            let pad = Pad::of(app.system);
            world::PAD.store(pad as usize, Relaxed);
            let mut keys = 0;
            if let Some(d) = desk.as_mut() {
                app.out = controls.desk(d, &raw, &mut keeper, m, focus);
            } else {
                prefs.values.console = app.console;
                let ready = can_play(session);
                if ready {
                    displayed = true;
                    keys = controls.play(
                        &raw,
                        &mut app,
                        m,
                        &mut prefs,
                        &mut keeper,
                        focus,
                        &mut zoom,
                        dt,
                    );
                } else {
                    // Keep Put Away available. Drop the previous sample so a
                    // held launch/confirm cannot select anything on recovery.
                    if controls.started || first_frame {
                        m.pause();
                        controls = Controls::default();
                    }
                    if controls.put_away(&raw, &prefs, now) {
                        app.out = false;
                    }
                }
                let free = ready && focus && gta_sticks(&app, &prefs);
                publish_sticks(session, free, &prefs);
                grip::press(pad, keys);
                world::KEYS.store(keys, Relaxed);
                world::ZOOM.store(zoom.to_bits(), Relaxed);
            }
            if !app.out {
                if matches!(mode, 1 | 3) && confirm_held(&raw) {
                    EXIT_CONFIRM.store(session, Release);
                }
                break;
            }
            if now < draw_at {
                continue;
            }
            draw_at = now + Duration::from_millis(15);
            let recovery = phone_hud(session);
            if let Some(d) = desk.as_mut() {
                d.draw(&mut out, (start.elapsed().as_millis() / 500) as usize);
            } else {
                let (shell, filter, bright) = prefs.display(&app);
                world::SLATE_REQUESTED.store(prefs.slate, Release);
                world::SHELL.store(shell, Relaxed);
                // The bridge needs a first picture to bind the phone and start
                // the world tick. Never seed the new lens with a second device.
                let in_hand = mode == 1
                    && !recovery
                    && (world::LENS_ACTIVE.load(Acquire)
                        || (first_frame && world::ENABLED.load(Acquire)));
                let ready = if in_hand {
                    lens.set_model(world::FULL_MODEL.load(Acquire));
                    lens.set_slate(world::SLATE_ACTIVE.load(Acquire));
                    lens.set_shade(world::SHELL_SHADE.load(Acquire));
                    lens.lcd_shade = world::LCD_SHADE.load(Acquire);
                    lens.render(&app, shell, filter, bright, keys, &mut out)
                } else {
                    device.render(
                        &app,
                        shell,
                        pad,
                        filter,
                        bright,
                        keys,
                        zoom,
                        recovery || mode == 2 || app.from_pause,
                        &mut out,
                    )
                };
                if !ready {
                    continue;
                }
            }
            let mut frame = lock(&LAST);
            if first_frame || frame.phone_hud != recovery || frame.rgba != out {
                frame.rgba.clone_from(&out);
                frame.serial = frame.serial.wrapping_add(1).max(1);
                frame.session = session;
                frame.phone_hud = recovery;
                first_frame = false;
            }
        }
        let _ = SESSION.compare_exchange(session, session & !255, AcqRel, Acquire);
        if let Some(d) = desk.as_mut() {
            d.store(&mut keeper, m);
        } else {
            grip::press(Pad::of(app.system), 0);
            if displayed {
                app.close(m);
                let _ = std::fs::write(file, zoom.to_string());
            } else {
                // A failed open must never replace a quick-resume snapshot.
                m.unload();
            }
        }
        wait_release(session, &mut input);
    }
}

fn wait_release(session: u64, input: &mut input::Input) {
    // Keep the existing reader just long enough to see the release. The
    // script thread is already free to restore the phone and camera.
    if EXIT_CONFIRM.load(Acquire) == session {
        while gd_exit_held() != 0 && input::focused() && confirm_held(&input.sample()) {
            std::thread::park_timeout(Duration::from_millis(8));
        }
        EXIT_CONFIRM.store(0, Release);
    }
}

fn playing(a: &App) -> bool {
    a.out && a.screen == Screen::Playing && a.settings.is_none()
}

fn gta_sticks(a: &App, prefs: &settings::Settings) -> bool {
    prefs.gta_sticks && !a.from_pause && playing(a)
}

#[derive(Default)]
struct Controls {
    prev: u16,
    swallow: u16,
    special: u16,
    again: keys::Again,
    close_since: Option<Instant>,
    started: bool,
    hotkey_g: bool,
    waiting_left: bool,
    waiting_right: bool,
    l3_pending: bool,
    l3_held: bool,
    original_l: bool,
}
impl Controls {
    // Clear the local sample only. The launcher still sees the full analog range.
    // Returning from a walk with an axis held must not scroll the menu or zoom.
    fn route_sticks(&mut self, raw: &keys::Raw, free: bool) -> keys::Raw {
        let mut p = raw.pad;
        self.waiting_left = free || (self.waiting_left && p.left_x.abs().max(p.left_y.abs()) > 0.3);
        self.waiting_right =
            free || (self.waiting_right && p.right_x.abs().max(p.right_y.abs()) > 0.3);
        if self.waiting_left {
            (p.left_x, p.left_y) = (0., 0.);
        }
        if self.waiting_right {
            (p.right_x, p.right_y) = (0., 0.);
        }
        keys::Raw {
            pad: p,
            mouse: raw.mouse,
            vk: raw.vk,
        }
    }

    // Defer a click until release when L3 is also a modifier. An L3 + L1
    // chord never clicks, even if the buttons come up on different frames.
    fn left_click(&mut self, aliases: bool, l3: bool, lb: bool) -> bool {
        let was_down = std::mem::replace(&mut self.l3_held, l3);
        let pressed = l3 && !was_down;
        self.original_l = aliases && lb && (l3 || self.original_l);
        let tapped = !l3 && !lb && self.l3_pending;
        self.l3_pending = aliases && l3 && !lb && (pressed || self.l3_pending);
        if aliases { tapped } else { pressed }
    }

    // Match the physical close chord before remapping either shoulder. The
    // cartridge, model and fingertips must all see the same button presses.
    fn mapped(&self, raw: &keys::Raw, a: &App, prefs: &settings::Settings) -> (u16, u32) {
        if !playing(a) {
            return (raw.bits(None), 1);
        }
        let closing = raw.away(prefs.values.now(AWAY) as u32);
        let speed = if !closing && raw.fast() { 3 } else { 1 };
        let mut sample = keys::Raw {
            pad: raw.pad,
            mouse: raw.mouse,
            vk: raw.vk,
        };
        // R1 is reserved for speed. Route R2 through the existing R/Z layout
        // only in handheld mode. GTA keeps the trigger during free look.
        sample.pad.buttons &= !pad::PAD_RIGHT_SHOULDER;
        if !closing && !gta_sticks(a, prefs) && raw.pad.right_trigger > keys::PULLED {
            sample.pad.buttons |= pad::PAD_RIGHT_SHOULDER;
        }
        let lb = sample.pad.buttons & pad::PAD_LEFT_SHOULDER != 0;
        if closing || (prefs.left_ab && !self.original_l) {
            sample.pad.buttons &= !pad::PAD_LEFT_SHOULDER;
        }
        let mut bits = sample.bits(a.layout());
        if prefs.left_ab && !closing {
            if lb && !self.original_l {
                bits |= emu::A;
            }
            if raw.pad.left_trigger > keys::PULLED {
                bits |= emu::B;
            }
        }
        (bits, speed)
    }

    fn desk(
        &mut self,
        d: &mut extras::Desk,
        raw: &keys::Raw,
        k: &mut Keeper,
        m: &mut Machine,
        focused: bool,
    ) -> bool {
        let mut bits = raw.page();
        if raw.pad.buttons & pad::PAD_X != 0 || (focused && input::key(32)) {
            bits |= PRESS_FIRST;
        }
        if raw.pad.buttons & pad::PAD_Y != 0 || (focused && input::key(9)) {
            bits |= PRESS_SECOND;
        }
        let bits = bits as u16;
        let old = std::mem::replace(&mut self.prev, bits);
        if !std::mem::replace(&mut self.started, true) || !focused {
            return true;
        }
        let repeated = self.again.press(bits & old & 15, Instant::now());
        let pressed = (bits & !old) | repeated;
        if pressed != 0 {
            let key = 1u16 << pressed.trailing_zeros();
            return d.press(key.into(), repeated & key != 0, k, m);
        }
        true
    }
    fn put_away(&mut self, raw: &keys::Raw, prefs: &settings::Settings, now: Instant) -> bool {
        if raw.away(prefs.values.now(AWAY) as u32) {
            self.close_since.get_or_insert(now).elapsed() > Duration::from_millis(200)
        } else {
            self.close_since = None;
            false
        }
    }
    fn play(
        &mut self,
        raw: &keys::Raw,
        a: &mut App,
        m: &mut Machine,
        prefs: &mut settings::Settings,
        k: &mut Keeper,
        focused: bool,
        z: &mut f32,
        dt: f32,
    ) -> u16 {
        let now = Instant::now();
        if self.put_away(raw, prefs, now) {
            a.out = false;
            return 0;
        }
        let hot = |vk| focused && !cfg!(test) && input::key(vk);
        let down = |bit| raw.pad.buttons & bit != 0;
        let menu = raw.menu() || hot(b'M') || down(pad::PAD_RIGHT_THUMB);
        let options = hot(0x71)
            || (down(pad::PAD_Y) && (a.screen != Screen::Playing || a.settings.is_some()));
        // Releasing Ctrl/Shift first after the HUD shortcut must not zoom.
        let g = hot(b'G');
        self.hotkey_g = g && (self.hotkey_g || hot(17) || hot(16));
        let l3 = down(pad::PAD_LEFT_THUMB);
        let lb = down(pad::PAD_LEFT_SHOULDER);
        let click = self.left_click(prefs.left_ab && playing(a), l3, lb);
        let in_game = playing(a) && !a.from_pause;
        let zoom = (click && !in_game) || (g && !self.hotkey_g);
        let buttons = u16::from(menu)
            | (u16::from(options) << 1)
            | (u16::from(zoom) << 2)
            | (u16::from(raw.restore()) << 3);
        let pressed = buttons & !std::mem::replace(&mut self.special, buttons);
        // A lost focus sample looks like a release. Only accept an intentional
        // click in the same cartridge, and switch before reading either axis.
        if !focused || !self.started || self.close_since.is_some() || pressed & 3 != 0 {
            self.l3_pending = false;
        } else if in_game && click {
            prefs.toggle_sticks(a);
        }
        let raw = &self.route_sticks(raw, gta_sticks(a, prefs));
        let layout = |a: &App| {
            if a.settings.is_some() {
                None
            } else {
                a.layout()
            }
        };
        let (mut bits, speed) = self.mapped(raw, a, prefs);
        // X aliases B on a Game Boy, but is Reset while editing settings.
        if a.settings.is_some() && down(pad::PAD_X) {
            bits &= !emu::B;
        }
        if !std::mem::replace(&mut self.started, true) {
            self.swallow = bits;
        }
        self.swallow &= bits;
        bits &= !self.swallow;
        if pressed & 4 != 0 {
            *z = if *z >= 0.999 {
                0.
            } else {
                ((*z * 4.).floor() + 1.) / 4.
            };
        }
        *z = (*z + raw.zoom() * dt * 0.55).clamp(0., 1.);
        let before = (a.screen, a.settings.is_some());
        let runs = if a.settings.is_some() {
            15
        } else if a.screen == Screen::Library {
            emu::UP | emu::DOWN
        } else {
            0
        };
        let hits = bits & !self.prev | self.again.press(bits & self.prev & runs, now);
        if pressed & 2 != 0 {
            if a.settings.is_some() {
                a.settings = None;
            } else {
                prefs.open(a);
            }
        } else if a.settings.is_some() {
            if pressed & 1 != 0 {
                a.settings = None;
            } else {
                prefs.turn(a, m, k, hits, pressed & 8 != 0);
            }
        } else if pressed & 1 != 0 {
            match a.screen {
                Screen::Playing => a.open_menu(),
                Screen::Menu => a.screen = Screen::Playing,
                Screen::Library => a.out = false,
            }
        } else if hits != 0 && a.screen != Screen::Playing {
            a.press(m, 1 << hits.trailing_zeros());
        }
        if before != (a.screen, a.settings.is_some()) {
            self.l3_pending = false;
            self.swallow = self.mapped(raw, a, prefs).0;
            self.again = keys::Again::default();
            bits = 0;
        }
        self.prev = bits;
        if focused && playing(a) {
            emu::set_volume(prefs.values.now(VOLUME) as f32);
            m.run(bits, speed);
        } else {
            m.pause();
        }
        keys::on_handheld(bits, layout(a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::windows::ffi::OsStrExt};

    #[test]
    fn l3_toggles_once_saves_and_ignores_chords_and_screen_changes() {
        use crate::keys::tests::pad as sample;
        use pad::{PAD_LEFT_SHOULDER as LB, PAD_LEFT_THUMB as L3, PAD_RIGHT_THUMB as R3};
        let _one = emu::tests::alone();
        let data = emu::tests::folder("win-l3");
        let mut a = App::new(data.clone());
        a.out = true;
        a.screen = Screen::Playing;
        a.system = Some(emu::System::Gba);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        let mut prefs = settings::Settings::read(&data);
        prefs.hold_height = grip::HEIGHTS.len() - 1;
        prefs.hold_distance = 0;
        for aliases in [false, true] {
            prefs.left_ab = aliases;
            let mut controls = Controls::default();
            let mut z = 0.5;
            let mut step = |a: &mut App, buttons, axis, focus| {
                let mut raw = sample(0., 0., buttons);
                raw.pad.left_y = axis;
                raw.pad.right_y = axis;
                let shown =
                    controls.play(&raw, a, &mut m, &mut prefs, &mut keeper, focus, &mut z, 0.1);
                (shown, z, prefs.gta_sticks)
            };
            // Entering with the stick already clicked cannot change the saved mode.
            step(&mut a, L3, 0., true);
            assert_eq!(step(&mut a, 0, 0., true), (0, 0.5, false));
            for _ in 0..4 {
                step(&mut a, L3, 0., true);
            }
            assert_eq!(step(&mut a, 0, 1., true), (0, 0.5, true));
            let saved = settings::Settings::read(&data);
            assert!(saved.gta_sticks);
            assert_eq!(saved.left_ab, aliases);
            assert_eq!(grip::HEIGHTS[saved.hold_height].0, "Eye level");
            assert_eq!(grip::DISTANCES[saved.hold_distance].0, "24 cm");
            if aliases {
                step(&mut a, L3, 1., true);
                assert_eq!(step(&mut a, L3 | LB, 1., true), (emu::L2, 0.5, true));
                assert_eq!(step(&mut a, LB, 1., true), (emu::L2, 0.5, true));
                step(&mut a, 0, 1., true);
                step(&mut a, L3, 1., true);
                assert_eq!(step(&mut a, 0, 0., false), (0, 0.5, true));
                step(&mut a, L3, 1., true);
                step(&mut a, L3 | R3, 1., true);
                assert_eq!(a.screen, Screen::Menu);
                assert_eq!(step(&mut a, 0, 1., true), (0, 0.5, true));
                step(&mut a, R3, 0., true);
                assert_eq!(a.screen, Screen::Playing);
                step(&mut a, 0, 0., true);
            }
            step(&mut a, L3, 1., true);
            assert_eq!(step(&mut a, 0, 1., true), (0, 0.5, false));
            assert!(!settings::Settings::read(&data).gta_sticks);
            step(&mut a, 0, 0., true);
            assert_eq!(step(&mut a, 0, 1., true).0, emu::UP);
            a.from_pause = true;
            step(&mut a, L3, 0., true);
            assert_eq!(step(&mut a, 0, 0., true), (0, 0.75, false));
            a.from_pause = false;
        }
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn walking_keeps_the_dpad_and_face_keys_and_does_not_scroll_on_return() {
        use crate::keys::tests::pad as sample;
        let data = emu::tests::folder("win-walk");
        let mut a = App::new(data.clone());
        a.out = true;
        a.screen = Screen::Playing;
        a.system = Some(emu::System::Gb);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        let mut prefs = settings::Settings::read(&data);
        let mut controls = Controls::default();
        let mut z = 0.5;
        assert!(!gta_sticks(&a, &prefs));
        prefs.gta_sticks = true;
        assert!(gta_sticks(&a, &prefs));
        a.from_pause = true;
        assert!(!gta_sticks(&a, &prefs));
        a.from_pause = false;
        let mut step = |a: &mut App, raw: keys::Raw| {
            let shown = controls.play(&raw, a, &mut m, &mut prefs, &mut keeper, false, &mut z, 0.1);
            (shown, z, gta_sticks(a, &prefs))
        };
        let walking = |buttons| {
            let mut raw = sample(0., 0., buttons);
            raw.pad.left_x = -1.;
            raw.pad.left_y = -1.;
            raw.pad.right_x = 0.6;
            raw.pad.right_y = 1.;
            raw
        };
        step(&mut a, sample(0., 0., 0));
        assert_eq!(step(&mut a, walking(0)), (0, 0.5, true));
        assert_eq!(
            step(&mut a, walking(pad::PAD_A | pad::PAD_DPAD_UP)),
            (emu::A | emu::UP, 0.5, true)
        );
        assert_eq!(step(&mut a, walking(pad::PAD_RIGHT_THUMB)), (0, 0.5, false));
        assert_eq!(a.screen, Screen::Menu);
        assert_eq!(step(&mut a, walking(0)), (0, 0.5, false));
        assert_eq!(a.cursor, 0);
        step(&mut a, sample(0., 0., 0));
        let mut scroll = walking(0);
        scroll.pad.left_x = 0.; // The menu resolves a diagonal to its horizontal key first.
        assert!(step(&mut a, scroll).1 > 0.5);
        assert_eq!(a.cursor, 1);
        assert!(step(&mut a, sample(0., 0., pad::PAD_B)).2);
        assert_eq!(a.screen, Screen::Playing);
        assert_eq!(step(&mut a, sample(0., 0., pad::PAD_B)).0, 0);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn shoulder_aliases_press_the_actual_key_on_every_layout() {
        use crate::keys::tests::pad as sample;
        use emu::System::*;
        let data = emu::tests::folder("win-aliases");
        let mut prefs = settings::Settings::read(&data);
        let mut a = App::new(data.clone());
        a.out = true;
        a.screen = Screen::Playing;
        let mut c = Controls::default();
        let lb = sample(0., 0., pad::PAD_LEFT_SHOULDER);
        let lt = sample(1., 0., 0);
        for system in [Gb, Gba, Nes, Snes, Genesis] {
            a.system = Some(system);
            prefs.left_ab = false;
            assert_eq!(c.mapped(&lb, &a, &prefs).0, emu::L2);
            assert_eq!(c.mapped(&lt, &a, &prefs).0, 0);
            prefs.left_ab = true;
            for free in [false, true] {
                prefs.gta_sticks = free;
                for (raw, want) in [(&lb, emu::A), (&lt, emu::B)] {
                    let bits = c.mapped(raw, &a, &prefs).0;
                    assert_eq!(bits, want);
                    assert_eq!(keys::on_handheld(bits, a.layout()), want);
                }
                assert_eq!(c.mapped(&sample(0.5, 0., 0), &a, &prefs).0, 0);
                assert_eq!(c.mapped(&sample(1., 1., 0), &a, &prefs).0, 0);
                assert!(!c.left_click(true, true, false));
                assert!(!c.left_click(true, true, true));
                assert_eq!(c.mapped(&lb, &a, &prefs).0, emu::L2);
                assert!(!c.left_click(true, false, true));
                assert_eq!(c.mapped(&lb, &a, &prefs).0, emu::L2);
                assert!(!c.left_click(true, false, false));
                assert!(!c.left_click(true, true, true));
                assert!(!c.left_click(true, true, false));
                assert!(!c.left_click(true, false, false));
                assert!(!c.left_click(true, true, false));
                assert!(c.left_click(true, false, false));
            }
        }
        // Bluetooth DualSense: both sticks deflected, D-pad right, L1 and L2 held.
        let report = [0x31, 0, 0, 0, 255, 255, 220, 0, 0, 2, 1, 0];
        let mut raw = sample(0., 0., 0);
        raw.pad = sony::decode(true, true, &report).unwrap();
        let raw = c.route_sticks(&raw, gta_sticks(&a, &prefs));
        assert_eq!(c.mapped(&raw, &a, &prefs).0, emu::RIGHT | emu::A | emu::B);
        prefs.open(&mut a);
        assert!(!gta_sticks(&a, &prefs));
        assert_eq!(c.mapped(&lt, &a, &prefs).0, 0);
        assert_eq!(c.mapped(&lb, &a, &prefs).0 & (emu::A | emu::B), 0);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn r1_speeds_up_and_r2_belongs_to_gta_during_free_look() {
        use crate::keys::tests::pad as sample;
        use pad::{PAD_LEFT_SHOULDER as LB, PAD_RIGHT_SHOULDER as RB};
        let data = emu::tests::folder("win-r1-speed");
        let mut prefs = settings::Settings::read(&data);
        let mut a = App::new(data.clone());
        a.out = true;
        a.screen = Screen::Playing;
        let c = Controls::default();
        let mut tab = sample(0., 0., 0);
        tab.vk[keys::VKS.iter().position(|&vk| vk == b'\t').unwrap()] = true;
        for (system, right) in [
            (emu::System::Gba, emu::R2),
            (emu::System::Snes, emu::R2),
            (emu::System::Genesis, emu::L3),
        ] {
            a.system = Some(system);
            for free in [false, true] {
                prefs.gta_sticks = free;
                for aliases in [false, true] {
                    prefs.left_ab = aliases;
                    prefs.values.set_main(AWAY, 0.);
                    let r = if free { 0 } else { right };
                    assert_eq!(
                        c.mapped(&sample(0., 0., pad::PAD_VIEW), &a, &prefs),
                        (emu::SELECT, 1)
                    );
                    assert_eq!(c.mapped(&tab, &a, &prefs), (0, 3));
                    assert_eq!(c.mapped(&sample(0., 0., RB), &a, &prefs), (0, 3));
                    assert_eq!(c.mapped(&sample(0., 1., 0), &a, &prefs), (r, 1));
                    assert_eq!(c.mapped(&sample(0., 1., RB), &a, &prefs), (r, 3));
                    assert_eq!(c.mapped(&sample(1., 1., 0), &a, &prefs), (0, 1));
                    let left = if aliases { emu::A } else { emu::L2 };
                    assert_eq!(c.mapped(&sample(0., 0., LB | RB), &a, &prefs), (left, 3));
                    let b = if aliases { emu::B } else { 0 };
                    assert_eq!(c.mapped(&sample(1., 0., RB), &a, &prefs), (b, 3));
                    prefs.values.set_main(AWAY, 1.);
                    assert_eq!(c.mapped(&sample(0., 0., LB | RB), &a, &prefs), (0, 1));
                    assert_eq!(c.mapped(&sample(1., 1., 0), &a, &prefs), (b | r, 1));
                }
            }
        }
        a.screen = Screen::Menu;
        assert_eq!(c.mapped(&sample(0., 1., RB), &a, &prefs).1, 1);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn dualsense_bluetooth_library_to_game_and_back() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("dualsense-menu");
        let mut app = App::new(data.clone());
        let mut m = Machine::silent(data.clone());
        let mut k = Keeper::new(data.clone());
        let mut prefs = settings::Settings::read(&data);
        let mut controls = Controls::default();
        let mut zoom = 0.5;
        fs::create_dir_all(data.join("roms/GBC")).unwrap();
        for file in ["A.gbc", "B.gbc"] {
            fs::copy("tests/demo.gbc", data.join("roms/GBC").join(file)).unwrap();
        }
        app.out = true;
        app.open(&mut m);
        let mut report = |face, action| {
            let bytes = [0x31, 0, 128, 128, 128, 128, 0, 0, 0, face, action, 0];
            let raw = keys::Raw {
                pad: sony::decode(true, true, &bytes).unwrap(),
                mouse: 0,
                vk: [false; keys::VKS.len()],
            };
            controls.play(
                &raw, &mut app, &mut m, &mut prefs, &mut k, false, &mut zoom, 0.,
            );
            (app.screen, app.cursor, app.out)
        };
        assert_eq!(report(0x28, 0).0, Screen::Library); // opening Cross
        report(8, 0);
        assert_eq!(report(4, 0).1, 1); // down
        report(8, 0);
        assert_eq!(report(0x28, 0).0, Screen::Playing);
        assert_eq!(fs::read_to_string(data.join("last")).unwrap(), "GBC/B.gbc");
        report(8, 0);
        assert_eq!(report(8, 128).0, Screen::Menu); // R3
        for _ in 0..4 {
            report(8, 0);
            report(4, 0);
        }
        report(8, 0);
        assert_eq!(report(0x28, 0).0, Screen::Library);
        report(8, 0);
        assert!(!report(0x48, 0).2); // Circle
        app.close(&mut m);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn put_away_closes_on_confirm_or_trigger_hold_without_resuming() {
        use crate::keys::tests::pad as sample;
        let _one = emu::tests::alone();
        let data = emu::tests::folder("win-put-away");
        let mut a = App::new(data.clone());
        let mut m = Machine::silent(data.clone());
        let mut k = Keeper::new(data.clone());
        let mut prefs = settings::Settings::read(&data);
        prefs.left_ab = true;
        let mut zoom = 0.5;
        let neutral = sample(0., 0., 0);
        let mut enter = sample(0., 0., 0);
        enter.vk[keys::VKS.iter().position(|&k| k == 13).unwrap()] = true;
        for key in [
            sample(0., 0., pad::PAD_A),
            sample(0., 0., pad::PAD_MENU),
            enter,
            sample(1., 1., 0),
        ] {
            let mut c = Controls::default();
            a.out = true;
            a.screen = Screen::Menu;
            a.cursor = crate::app::MENU.len() - 1;
            c.play(
                &neutral, &mut a, &mut m, &mut prefs, &mut k, false, &mut zoom, 0.,
            );
            assert!(a.out && !confirm_held(&neutral));
            if key.away(0) {
                assert!(!confirm_held(&key));
                c.play(
                    &key, &mut a, &mut m, &mut prefs, &mut k, false, &mut zoom, 0.,
                );
                assert!(a.out);
                c.close_since = Some(Instant::now() - Duration::from_millis(210));
            } else {
                assert!(confirm_held(&key));
            }
            c.play(
                &key, &mut a, &mut m, &mut prefs, &mut k, false, &mut zoom, 0.,
            );
            assert!(!a.out && a.screen == Screen::Menu);
        }
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn controller_can_configure_zoom_and_quit() {
        use crate::keys::tests::pad as sample;
        let data = emu::tests::folder("win-controls");
        let mut a = App::new(data.clone());
        let mut m = Machine::silent(data.clone());
        let mut k = Keeper::new(data.clone());
        let mut prefs = settings::Settings::read(&data);
        let mut controls = Controls::default();
        let mut z = 0.5;
        a.out = true;
        let mut press = |button| {
            for b in [0, button] {
                controls.play(
                    &sample(0., 0., b),
                    &mut a,
                    &mut m,
                    &mut prefs,
                    &mut k,
                    false,
                    &mut z,
                    0.,
                );
            }
            (a.out, a.settings.is_some(), prefs.values.main(SHELL), z)
        };
        assert_eq!(press(pad::PAD_A).0, true);
        assert!(press(pad::PAD_Y).1);
        press(pad::PAD_DPAD_DOWN);
        press(pad::PAD_DPAD_DOWN);
        assert_eq!(press(pad::PAD_DPAD_RIGHT).2, 1.);
        assert_eq!(press(pad::PAD_X), (true, true, 0., 0.5));
        assert!(!press(pad::PAD_B).1);
        assert_eq!(press(pad::PAD_LEFT_THUMB).3, 0.75);
        assert!(!press(pad::PAD_B).0);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn gba_filter_changes_reach_both_lcd_textures_and_persist() {
        use emu::{B, DOWN, LEFT, RIGHT, UP};
        let _one = emu::tests::alone();
        let data = emu::tests::folder("win-gba-filter");
        let mut a = App::new(data.clone());
        a.out = true;
        a.screen = Screen::Menu;
        a.console = Some(Console::Gba);
        a.system = Some(emu::System::Gba);
        fs::write(
            data.join("settings.ini"),
            "shell=Black\nfilter=Crisp\nbright=1.4\n",
        )
        .unwrap();
        fs::write(
            data.join("consoles"),
            "Game Boy Advance: Display filter = Pixel grid\nGame Boy Advance: Volume = 0.75\n",
        )
        .unwrap();
        let mut m = Machine::silent(data.clone());
        let mut k = Keeper::new(data.clone());
        let mut prefs = settings::Settings::read(&data);
        prefs.values.console = a.console;
        let mut turn = |a: &mut App, prefs: &mut settings::Settings, key| {
            prefs.turn(a, &mut m, &mut k, key, key == 0);
        };
        prefs.open(&mut a);
        assert_eq!(
            a.settings.as_ref().unwrap().lines[0],
            "Profile  Game Boy Advance"
        );
        for _ in 0..3 {
            turn(&mut a, &mut prefs, DOWN);
        }
        assert_eq!(prefs.display(&a).1, 2);
        let mut rgba = vec![0; BYTES];
        let mut lens = glass::Glass::default();
        lens.set_model(true);
        for (is_slate, (x, y, w, h)) in [(false, atlas::lcd_rect()), (true, slate::LCD)] {
            lens.set_slate(is_slate);
            let mut strips = std::collections::HashSet::new();
            for step in 0..crate::filter::NAMES.len() {
                assert!(a.settings.as_ref().unwrap().lines[3].len() <= 25);
                let (shell, filter, light) = prefs.display(&a);
                assert_eq!(filter as usize, (step + 2) % crate::filter::NAMES.len());
                assert!(lens.render(&a, shell, filter, light, 0, &mut rgba));
                // Only compare the fixed title above the changing filter name.
                let mut strip = Vec::new();
                for row in y..y + h / 12 {
                    strip.extend_from_slice(&rgba[(row * glass::W + x) * 4..][..w * 4]);
                }
                assert!(
                    strips.insert(strip),
                    "indistinguishable LCD filter {filter}, slate={is_slate}"
                );
                turn(&mut a, &mut prefs, RIGHT);
            }
        }
        // Keep Classic green for GBA, then preview the shared Crisp profile.
        for key in [RIGHT, RIGHT, UP, UP, UP, LEFT, LEFT, LEFT, DOWN, DOWN, DOWN] {
            turn(&mut a, &mut prefs, key);
        }
        assert_eq!(prefs.display(&a).1, 0);
        assert!(a.settings.as_ref().unwrap().footer.contains("OVERRIDE"));
        turn(&mut a, &mut prefs, RIGHT);
        assert_eq!(prefs.display(&a).1, 1);
        turn(&mut a, &mut prefs, B);
        assert_eq!(prefs.display(&a).1, 4);
        prefs = settings::Settings::read(&data);
        assert_eq!(prefs.display(&a).1, 4);
        a.screen = Screen::Library;
        assert_eq!(prefs.display(&a).1, 1);
        a.screen = Screen::Menu;
        prefs.open(&mut a);
        for key in [DOWN, DOWN, DOWN, 0, B] {
            turn(&mut a, &mut prefs, key);
        }
        let saved = settings::Settings::read(&data);
        assert_eq!(saved.display(&a).1, 1);
        assert_eq!(saved.values.own(Console::Gba, FILTER), None);
        assert_eq!(saved.values.own(Console::Gba, VOLUME), Some(0.75));
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn live_gba_shell_changes_persist_with_the_same_cartridge() {
        use crate::keys::tests::pad as sample;
        let _one = emu::tests::alone();
        let data = emu::tests::folder("live-gba-shell");
        let mut a = App::new(data.clone());
        a.out = true;
        a.screen = Screen::Menu;
        a.console = Some(Console::Gba);
        a.system = Some(emu::System::Gba);
        fs::write(data.join("settings.ini"), "shell=Royal Blue\n").unwrap();
        fs::write(
            data.join("consoles"),
            concat!(
                "Game Boy Advance: Shell colour = Teal\n",
                "Game Boy Advance: Display filter = Pixel grid\n",
                "Game Boy Advance: Volume = 0.75\n",
                "NES: Shell colour = Grape\n"
            ),
        )
        .unwrap();
        let mut prefs = settings::Settings::read(&data);
        prefs.values.console = a.console;
        let mut m = Machine::silent(data.clone());
        let mut k = Keeper::new(data.clone());
        let mut controls = Controls::default();
        let mut z = 0.5;
        let mut lens = glass::Glass::default();
        lens.set_model(true);
        let mut rgba = vec![0; BYTES];
        let mut press = |a: &mut App, prefs: &mut settings::Settings, button| {
            for b in [0, button] {
                controls.play(
                    &sample(0., 0., b),
                    a,
                    &mut m,
                    prefs,
                    &mut k,
                    false,
                    &mut z,
                    0.,
                );
            }
            let (shell, filter, light) = prefs.display(a);
            assert!(lens.render(a, shell, filter, light, 0, &mut rgba));
            // The actual material's edge pixels must follow the menu live.
            assert_eq!(rgba[..3], crate::art::colour(shell));
            SETTINGS[SHELL].text(shell as f64)
        };
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_Y), "Teal");
        assert_eq!(
            a.settings.as_ref().unwrap().lines[0],
            "Profile  Game Boy Advance"
        );
        press(&mut a, &mut prefs, pad::PAD_DPAD_DOWN);
        press(&mut a, &mut prefs, pad::PAD_DPAD_DOWN);
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_DPAD_RIGHT), "Dandelion");
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_DPAD_RIGHT), "Kiwi");
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_B), "Kiwi");
        prefs = settings::Settings::read(&data);
        prefs.values.console = a.console;
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_Y), "Kiwi");
        press(&mut a, &mut prefs, pad::PAD_DPAD_DOWN);
        press(&mut a, &mut prefs, pad::PAD_DPAD_DOWN);
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_X), "Royal Blue");
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_B), "Royal Blue");
        prefs = settings::Settings::read(&data);
        assert!(prefs.values.own(Console::Gba, SHELL).is_none());
        assert_eq!(prefs.values.own(Console::Gba, VOLUME), Some(0.75));
        assert_eq!(prefs.values.own(Console::Nes, SHELL), Some(1.));
        assert_eq!(
            SETTINGS[FILTER].text(prefs.values.of(Console::Gba, FILTER)),
            "Pixel grid"
        );
        assert_eq!(press(&mut a, &mut prefs, pad::PAD_Y), "Royal Blue");
        // The remaining filter override keeps the GBA profile selected.
        assert_eq!(
            a.settings.as_ref().unwrap().lines[0],
            "Profile  Game Boy Advance"
        );
        for _ in 0..3 {
            press(&mut a, &mut prefs, pad::PAD_DPAD_LEFT);
        }
        assert_eq!(
            a.settings.as_ref().unwrap().lines[0],
            "Profile  All systems"
        );
        press(&mut a, &mut prefs, pad::PAD_DPAD_DOWN);
        press(&mut a, &mut prefs, pad::PAD_DPAD_DOWN);
        for step in 1..=crate::art::SHELLS.len() {
            let name = press(&mut a, &mut prefs, pad::PAD_DPAD_RIGHT);
            assert_eq!(
                name,
                crate::art::SHELLS[(18 + step) % crate::art::SHELLS.len()].0
            );
            assert_eq!(
                settings::Settings::read(&data).values.main(SHELL),
                prefs.values.main(SHELL)
            );
        }
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn independent_library_and_quick_resume() {
        let _one = emu::tests::alone();
        let root = emu::tests::folder("isolated");
        let data = root.join("mods/GameDevice");
        let old = root.join("mods/Digamma/roms/GBC");
        fs::create_dir_all(&old).unwrap();
        fs::copy("tests/demo.gbc", old.join("other.gbc")).unwrap();
        let mut a = App::new(data.clone());
        let mut m = Machine::silent(data.clone());
        fs::write(data.join("last"), "../../Digamma/roms/GBC/other.gbc").unwrap();
        a.open(&mut m);
        assert!(a.roms.is_empty() && !m.is_loaded());
        assert!(m.load("../../Digamma/roms/GBC/other.gbc", false).is_err());
        fs::copy("tests/demo.gbc", data.join("roms/GBC/demo.gbc")).unwrap();
        a.open(&mut m);
        assert_eq!(a.roms, vec!["GBC/demo.gbc"]);
        a.press(&mut m, emu::A);
        assert_eq!(a.screen, Screen::Playing);
        m.frames(0, 60);
        a.close(&mut m);
        assert!(data.join("states/GBC/demo.gbc.state").is_file());
        assert!(!root.join("mods/Digamma/states").exists());
        a.open(&mut m);
        assert!(m.has_run());
        a.close(&mut m);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_the_current_in_hand_session_uses_the_matching_sticks_position() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("win-hold-position");
        let mut prefs = settings::Settings::read(&data);
        let session = SESSION.swap(0x101, AcqRel);
        let sticks = STICKS_SESSION.load(Acquire);
        let position = HOLD_POSITION.load(Relaxed);
        for height in 0..grip::HEIGHTS.len() {
            prefs.hold_height_off = grip::HEIGHTS.len() - 1 - height;
            for distance in 0..grip::DISTANCES.len() {
                prefs.gta_sticks = true;
                prefs.hold_height = height;
                prefs.hold_distance = distance;
                publish_sticks(0x101, true, &prefs);
                assert_eq!(hold_position(), (height, distance));
                assert_eq!(gd_gta_sticks(), 1);
                publish_sticks(0x101, false, &prefs);
                assert_eq!(hold_position(), grip::ORIGINAL_HOLD);
                prefs.gta_sticks = false;
                publish_sticks(0x101, false, &prefs);
                assert_eq!(hold_position(), (prefs.hold_height_off, grip::DEFAULT_DISTANCE));
                assert_eq!(gd_gta_sticks(), 0);
            }
        }
        prefs.hold_height_off = 3;
        publish_sticks(0x101, false, &prefs);
        SESSION.store(0x201, Release);
        assert_eq!(hold_position(), grip::ORIGINAL_HOLD);
        for mode in [2, 3, PAUSE_HUD, DIGAMMA] {
            SESSION.store(0x300 | mode, Release);
            publish_sticks(0x300 | mode, true, &prefs);
            assert_eq!(hold_position(), grip::ORIGINAL_HOLD);
        }
        HOLD_POSITION.store(position, Relaxed);
        STICKS_SESSION.store(sticks, Release);
        SESSION.store(session, Release);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn missing_phone_can_prepare_a_cartridge_without_replacing_quick_resume() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("win-wait-for-phone");
        fs::create_dir_all(data.join("roms/GBC")).unwrap();
        fs::copy("tests/demo.gbc", data.join("roms/GBC/demo.gbc")).unwrap();
        fs::write(data.join("last"), "GBC/demo.gbc").unwrap();
        fs::write(data.join("settings.ini"), "model=1\ngta_sticks=1\n").unwrap();
        fs::write(data.join("zoom"), "0.5000").unwrap();
        let path: Vec<u16> = data.as_os_str().encode_wide().chain(Some(0)).collect();
        assert_eq!(unsafe { gd_init(path.as_ptr()) }, 2);
        assert_eq!(gd_open(1), 1);
        let mut pixels = vec![0u8; BYTES];
        let start = Instant::now();
        while unsafe { gd_frame(pixels.as_mut_ptr(), BYTES, 0) } == 0 {
            assert!(start.elapsed().as_secs() < 10, "no initial frame while waiting");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(gd_gta_sticks(), 0);
        assert!(!can_play(SESSION.load(Acquire)));
        gd_close();
        gd_shutdown();
        assert!(!data.join("states/GBC/demo.gbc.state").exists());
        assert_eq!(fs::read_to_string(data.join("zoom")).unwrap(), "0.5000");
        assert_eq!(fs::read_to_string(data.join("last")).unwrap(), "GBC/demo.gbc");
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn missing_handset_switches_views_in_one_worker_without_stale_frames() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("window-phone-recovery");
        fs::create_dir_all(data.join("roms/GBC")).unwrap();
        fs::copy("tests/demo.gbc", data.join("roms/GBC/demo.gbc")).unwrap();
        fs::write(data.join("last"), "GBC/demo.gbc").unwrap();
        fs::write(data.join("settings.ini"), "model=1\n").unwrap();
        let path: Vec<u16> = data.as_os_str().encode_wide().chain(Some(0)).collect();
        assert_eq!(unsafe { gd_init(path.as_ptr()) }, 2);
        assert_eq!(gd_open(1), 1);
        let session = SESSION.load(Acquire);
        let mut pixels = vec![0u8; BYTES];
        let mut last = 0;
        let mut check_frame = |hud: bool| {
            let start = Instant::now();
            loop {
                let id = unsafe { gd_frame(pixels.as_mut_ptr(), BYTES, last) };
                if id != 0 {
                    assert!(id > last);
                    assert_eq!(SESSION.load(Acquire), session);
                    assert_eq!(pixels[3], if hud { 0 } else { 255 });
                    assert!(pixels.chunks_exact(4).any(|p| p[3] == 255));
                    last = id;
                    break;
                }
                assert!(start.elapsed().as_secs() < 5, "waiting for HUD={hud}");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        check_frame(false);
        for hud in [true, false, true] {
            gd_phone_hud(i32::from(hud));
            assert!(!can_play(session));
            check_frame(hud);
            gd_phone_ready(1);
            assert!(can_play(session));
        }
        gd_close();
        assert_eq!(gd_open(1), 1);
        let next = SESSION.load(Acquire);
        assert_ne!(session, next);
        assert!(!phone_hud(next) && !can_play(next));
        gd_shutdown();
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn worker_starts_publishes_and_stops() {
        let _one = emu::tests::alone();
        let data = emu::tests::folder("windows-worker");
        let wide: Vec<u16> = data.as_os_str().encode_wide().chain(Some(0)).collect();
        std::fs::write(data.join("settings.ini"), "extras=1\nmodel=0\nhold_height_off=High\nhold_distance=24 cm\n").unwrap();
        assert_eq!(unsafe { gd_init(wide.as_ptr()) }, 3);
        let mut pixels = vec![0u8; BYTES];
        let mut last = 0;
        for mode in [2, 1, 5, 3, 4, 5, 1, 2] {
            assert_eq!(gd_open(mode), 1);
            assert_eq!(can_play(SESSION.load(Acquire)), mode != 1);
            assert_eq!(gd_gta_sticks(), 0);
            assert_eq!(gd_open(1), 0);
            assert_eq!(gd_active(), 1);
            let start = Instant::now();
            assert_eq!(unsafe { gd_frame(pixels.as_mut_ptr(), 1, last) }, 0);
            loop {
                let seq = unsafe { gd_frame(pixels.as_mut_ptr(), BYTES, last) };
                if seq != 0 {
                    assert!(seq > last);
                    assert!(pixels.iter().any(|v| *v > 0));
                    if mode == 2 || mode == 4 {
                        assert_eq!(pixels[3], 0);
                    }
                    if mode == 1 || mode == 5 {
                        assert_eq!(pixels[3], 255);
                    }
                    last = seq;
                    break;
                }
                assert!(start.elapsed().as_secs() < 10, "no frame for mode {mode}");
                std::thread::sleep(Duration::from_millis(10));
            }
            let expected = if mode == 1 { (3, grip::DEFAULT_DISTANCE) } else { grip::ORIGINAL_HOLD };
            assert_eq!(hold_position(), expected);
            if mode == 1 {
                let session = SESSION.load(Acquire);
                assert!(!can_play(session), "first picture must not start playback");
                gd_phone_ready(1);
                assert!(can_play(session));
                gd_phone_ready(0);
                assert!(!can_play(session));
                gd_phone_ready(1);
                assert!(can_play(session));
            }
            STICKS_SESSION.store(SESSION.load(Acquire), Release);
            gd_close();
            assert_eq!(gd_gta_sticks(), 0);
            assert_eq!(hold_position(), grip::ORIGINAL_HOLD);
            assert_eq!(gd_active(), 0);
            assert_eq!(unsafe { gd_frame(pixels.as_mut_ptr(), BYTES, 0) }, 0);
        }
        gd_shutdown();
        assert_eq!(gd_open(1), 0);
        fs::remove_dir_all(data).unwrap();
    }
}

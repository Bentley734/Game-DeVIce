//! The Pokémon Center's counter: the bank's first page on a cash machine gets one more button, and behind it
//! are the pages of `center`. The title draws the machine's screen as a picture of its own, which PengVIn's
//! screens (ABI 1.4) let us see and paint. The reads come on a thread of theirs; everything else happens on
//! the emulator thread, which holds the cartridge.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use pengvin_mod::input as inp;
use pengvin_mod::phone::{PRESS_ACCEPT, PRESS_BACK, PRESS_DOWN, PRESS_LEFT, PRESS_RIGHT, PRESS_UP};
use pengvin_mod::screens::{ScreenPaint, ScreenPoint, ScreenWatcher};
use pengvin_mod::{Host, LogLevel};

use crate::center::{self, Ask, Center, Ledger, Sound};
use crate::emu::Machine;
use crate::gfx::Canvas;
use crate::keeper::{self, Keeper};
use crate::keys::Raw;
use crate::pk::rom::Rom;

/// The machine's screen, in the title's own dots.
const SIDE: u32 = 1024;
/// The bank's buttons: ours is the fourth, below "Transactions".
const BUTTON: (u32, u32, u32, u32) = (326, 742, 372, 86);
/// The column that is read, through all of its buttons.
const COLUMN: u32 = 344;

const PAGE: [u8; 3] = [249; 3];
const OFF: [u8; 3] = [196; 3];
const EXIT: [u8; 3] = [110, 30, 211];

const fn at(x: u32, y: u32, colour: [u8; 3], tolerance: u8) -> ScreenPoint {
    ScreenPoint { x, y, colour, tolerance }
}

/// What tells the first page from the bank's others: its buttons, the first two either white or grey, with
/// the background between them, and "Exit" alone at the bottom.
const POINTS: [ScreenPoint; 15] = [
    at(COLUMN, 440, PAGE, 12),
    at(COLUMN, 440, OFF, 12),
    at(COLUMN, 560, PAGE, 12),
    at(COLUMN, 560, OFF, 12),
    at(COLUMN, 670, PAGE, 12),
    at(COLUMN, 500, [126, 52, 222], 26),
    at(COLUMN, 614, [132, 56, 222], 26),
    at(COLUMN, 730, [132, 60, 222], 26),
    at(COLUMN, 885, PAGE, 12),
    at(COLUMN, 945, EXIT, 14),
    at(200, 670, [129, 55, 222], 26),
    at(680, 670, PAGE, 12),
    at(680, 945, EXIT, 14),
    at(200, 945, PAGE, 12),
    at(820, 945, PAGE, 12),
];
/// All of them but the two buttons' other colours.
const NEEDED: u32 = POINTS.len() as u32 - 2;

/// How long after it was last seen the page counts as gone.
const GONE: u64 = 450;
/// A held arrow comes again after this, and then at this pace (ms).
const FIRST: u64 = 380;
const AGAIN: u64 = 120;
/// The small pictures change their pose this often, and a show is drawn this often.
const BEAT: Duration = Duration::from_millis(500);
const LIVELY: Duration = Duration::from_millis(33);
const ARROWS: u32 = PRESS_UP | PRESS_DOWN | PRESS_LEFT | PRESS_RIGHT;

static START: LazyLock<Instant> = LazyLock::new(Instant::now);
/// The bank's first page as last seen: on which screen, and when (ms since `START`; 0 = never).
static SCREEN: AtomicU64 = AtomicU64::new(0);
static WHEN: AtomicU64 = AtomicU64::new(0);

fn is_near(p: &ScreenPoint, c: &[u8]) -> bool {
    p.colour.iter().zip(c).all(|(a, b)| a.abs_diff(*b) <= p.tolerance)
}

/// Is this column (RGBA) one of the bank's first page?
fn is_first_page(column: &[u8]) -> bool {
    let own = || POINTS.iter().filter(|p| p.x == COLUMN);
    let hits = own().filter(|p| column.get(p.y as usize * 4..).is_some_and(|c| c.len() >= 4 && is_near(p, c))).count();
    hits + 2 >= own().count()
}

unsafe extern "C" fn on_read(_: usize, screen: u64, rgba: *const u8, len: usize) {
    if rgba.is_null() || screen == 0 {
        return;
    }
    // SAFETY: the host lends `len` bytes for this call.
    if is_first_page(unsafe { std::slice::from_raw_parts(rgba, len) }) {
        SCREEN.store(screen, Ordering::Relaxed);
        WHEN.store(START.elapsed().as_millis() as u64 + 1, Ordering::Release);
    }
}

/// The screen that shows the bank's first page now.
fn seen() -> Option<u64> {
    let when = WHEN.load(Ordering::Acquire);
    (when != 0 && START.elapsed().as_millis() as u64 <= when + GONE).then(|| SCREEN.load(Ordering::Relaxed))
}

enum Page {
    Center(Box<Center>),
    /// Why there is no game to heal.
    Sorry(String, Option<Arc<Rom>>),
}

pub struct Counter {
    host: Host,
    watch: Option<u64>,
    /// Where it is kept what was traded today.
    file: PathBuf,
    open: Option<(u64, Page)>,
    /// The button that is painted: for the pad or for the keyboard.
    button: Option<bool>,
    /// Played with the pad last.
    pad: bool,
    /// The bank's page is up (so the cartridges were looked at).
    met: bool,
    /// The presses held, and when the arrow among them comes again.
    down: u32,
    next: Instant,
    last: Instant,
    /// When the page was painted last, and the pose in it; None = paint it.
    painted: Option<Instant>,
    beat: (Instant, usize),
    canvas: Canvas,
    pixels: Vec<u8>,
}

impl Counter {
    pub fn new(host: Host, data: PathBuf) -> Self {
        LazyLock::force(&START);
        let now = Instant::now();
        Self {
            host,
            watch: None,
            file: data.join("center"),
            open: None,
            button: None,
            pad: true,
            met: false,
            down: 0,
            next: now,
            last: now,
            painted: None,
            beat: (now, 0),
            canvas: Canvas::new(center::WIDTH, center::HEIGHT),
            pixels: Vec::new(),
        }
    }

    /// Opens the Pokémon Centers in the cash machines, or closes them all.
    pub fn show(&mut self, on: bool) {
        if on == self.watch.is_some() {
            return;
        }
        self.close();
        // Its button goes with the watcher.
        if let Some(watch) = self.watch.take() {
            self.host.screens().unwatch(watch);
            return;
        }
        let watcher = ScreenWatcher {
            size: size_of::<ScreenWatcher>() as u32,
            width: SIDE,
            height: SIDE,
            read_x: COLUMN,
            read_y: 0,
            read_width: 1,
            read_height: SIDE,
            read_every_ms: 100,
            on_read: Some(on_read),
        };
        self.watch = self.host.screens().watch(&watcher, 0);
        if self.watch.is_none() {
            self.host.log(LogLevel::Warn, "the cash machines' screens can't be watched, so there is no Pokémon Center in them");
        }
        (self.button, self.met, self.beat.1) = (None, false, 0);
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// What the title mustn't get while the Center is open: everything but the trigger that zooms in.
    pub fn block(&self, raw: &Raw) -> u32 {
        if !self.is_open() {
            return 0;
        }
        let steers = raw.pad.left_x.abs().max(raw.pad.left_y.abs()) > 0.15 && raw.pad.right_trigger < 0.05;
        inp::BLOCK_KEYBOARD | inp::BLOCK_MOUSE | if steers { inp::BLOCK_ALL_PAD } else { inp::BLOCK_PAD_NAV }
    }

    /// Back to the bank's own page.
    pub fn close(&mut self) {
        if let (Some(watch), Some((screen, _))) = (self.watch, self.open.take()) {
            self.host.screens().paint(watch, screen, (0, 0, 0, 0), &[]);
        }
    }

    /// Once per turn of the emulator thread while the handheld is away.
    pub fn tick(&mut self, keeper: &mut Keeper, machine: &mut Machine, raw: &Raw, focused: bool, volume: f32) {
        let Some(watch) = self.watch else { return };
        let ms = self.last.elapsed();
        // Time goes by in whole steps, so that none is lost to rounding.
        if ms < Duration::from_millis(8) {
            return;
        }
        self.last = Instant::now();
        if raw.pad.buttons != 0 {
            self.pad = true;
        } else if raw.types() {
            self.pad = false;
        }
        let seen = seen();
        if self.open.is_none() {
            self.offer(watch, keeper, seen.is_some());
            let extra = focused && raw.extra();
            let pressed = extra && self.down & EXTRA == 0;
            self.down = if extra { EXTRA } else { 0 };
            if let Some(screen) = seen.filter(|_| pressed && self.button.is_some()) {
                self.down = u32::MAX;
                self.look(keeper, machine, screen);
                self.play(&[Sound::Choose], volume);
            }
            return;
        }
        // The title has taken its page away.
        if seen.is_none() {
            self.close();
            return;
        }
        let keys = if focused { raw.page() } else { 0 };
        let fresh = keys & !self.down;
        self.down = keys;
        let mut presses: Vec<(u32, bool)> = (0..32).map(|i| 1 << i).filter(|b| fresh & b != 0).map(|b| (b, false)).collect();
        if fresh & ARROWS != 0 {
            self.next = self.last + Duration::from_millis(FIRST);
        } else if keys & ARROWS != 0 && self.last >= self.next {
            self.next = self.last + Duration::from_millis(AGAIN);
            presses.push((1 << (keys & ARROWS).trailing_zeros(), true));
        }
        for (key, again) in presses {
            self.press(key, again, keeper, machine);
        }
        let sounds = match &mut self.open {
            Some((_, Page::Center(c))) => {
                c.advance(ms.as_millis() as u32);
                c.sounds()
            }
            _ => Vec::new(),
        };
        self.play(&sounds, volume);
        self.paint(watch);
    }

    /// The button on the bank's page, once there is a cartridge to go with it.
    fn offer(&mut self, watch: u64, keeper: &mut Keeper, seen: bool) {
        let arrives = seen && !std::mem::replace(&mut self.met, seen);
        // Reading the cartridges takes a moment: when the game starts, and at a machine if there was none.
        let look = self.button.map_or(arrives || self.beat.1 == 0, |b| b != self.pad && seen);
        self.beat.1 = self.beat.1.max(1);
        if !look {
            return;
        }
        let Some(rom) = keeper.rom() else { return };
        let pixels = button(&center::label(Some(&rom), self.pad));
        if self.host.screens().paint_when(watch, 0, BUTTON, &pixels, ScreenPaint::BLEND, &POINTS, NEEDED) {
            self.button = Some(self.pad);
        }
    }

    /// Reads the game and opens the Center.
    fn look(&mut self, keeper: &mut Keeper, machine: &mut Machine, screen: u64) {
        let page = match (keeper.read(machine), keeper.rom()) {
            (Ok(game), Some(rom)) => {
                let now = keeper::now();
                let text = std::fs::read_to_string(&self.file).unwrap_or_default();
                let fresh = (now.seconds as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(std::process::id());
                Page::Center(Box::new(Center::new(rom, game, Ledger::read(&text, now.day, fresh))))
            }
            (Err(why), rom) => {
                self.host.log(LogLevel::Info, &format!("Pokémon Center: {why}"));
                Page::Sorry(why, rom)
            }
            (_, None) => Page::Sorry(keeper::NO_CARTRIDGE.into(), None),
        };
        self.open = Some((screen, page));
        self.painted = None;
    }

    fn press(&mut self, key: u32, again: bool, keeper: &mut Keeper, machine: &mut Machine) {
        self.painted = None;
        let Some((screen, page)) = &mut self.open else { return };
        let screen = *screen;
        match page {
            Page::Sorry(..) => match key {
                PRESS_BACK if !again => self.close(),
                PRESS_ACCEPT if !again => self.look(keeper, machine, screen),
                _ => {}
            },
            Page::Center(c) => match c.press(key, again) {
                Ask::Nothing => {}
                Ask::Leave => self.close(),
                Ask::Store => {
                    let result = match c.changed() {
                        Some((before, after, what)) => {
                            let r = keeper.store(machine, &before.memory, &after.memory, &what);
                            let why = r.as_ref().err().map(String::as_str).unwrap_or_default();
                            self.host.log(LogLevel::Info, &format!("Pokémon Center: {what} {why}"));
                            r
                        }
                        None => Ok(()),
                    };
                    let was = c.ledger.text();
                    c.settled(result);
                    let now = c.ledger.text();
                    if now != was && let Err(e) = std::fs::write(&self.file, now) {
                        self.host.log(LogLevel::Warn, &format!("Pokémon Center: today's trades can't be noted down: {e}"));
                    }
                }
            },
        }
    }

    fn paint(&mut self, watch: u64) {
        let Some((screen, page)) = &self.open else { return };
        if self.beat.0.elapsed() >= BEAT {
            self.beat = (Instant::now(), self.beat.1 + 1);
            self.painted = None;
        }
        let lively = matches!(page, Page::Center(c) if c.is_lively());
        if self.painted.is_some_and(|t| !lively || t.elapsed() < LIVELY) {
            return;
        }
        match page {
            Page::Center(c) => c.draw(&mut self.canvas, self.beat.1),
            Page::Sorry(why, rom) => center::sorry(&mut self.canvas, rom.as_deref(), why),
        }
        self.canvas.stretched(SIDE as usize, SIDE as usize, &mut self.pixels);
        self.host.screens().paint_when(watch, *screen, (0, 0, SIDE, SIDE), &self.pixels, 0, &POINTS, NEEDED);
        self.painted = Some(Instant::now());
    }

    fn play(&self, sounds: &[Sound], volume: f32) {
        for &s in sounds {
            // Two that come together don't cut each other off.
            let slot = match s {
                Sound::Move | Sound::Choose | Sound::Back | Sound::No => 0,
                Sound::Ball | Sound::Goes | Sound::There => 1,
                Sound::Healed | Sound::Comes => 2,
            };
            self.host.audio().play_pcm(slot, RATE, 1, &tune(s), volume);
        }
    }
}

/// `Counter::down`: the press that opens the Center is held.
const EXTRA: u32 = 1 << 31;

/// The label on a button like the bank's own (RGBA), with clear corners.
fn button(label: &Canvas) -> Vec<u8> {
    let (w, h) = (BUTTON.2 as usize, BUTTON.3 as usize);
    let (left, top) = ((w - label.width * 3) / 2, (h - label.height * 4) / 2);
    let mut out = Vec::with_capacity(w * h * 4);
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        // How far into a corner's round (8 dots) this is.
        let from_edge = |v: usize, n: usize| (8.0 - (v.min(n - 1 - v) as f32 + 0.5)).max(0.0);
        let far = from_edge(x, w).hypot(from_edge(y, h));
        let alpha = ((8.5 - far).clamp(0.0, 1.0) * 255.0) as u8;
        let dot = (x.checked_sub(left), y.checked_sub(top));
        let c = match dot {
            (Some(x), Some(y)) if x < label.width * 3 && y < label.height * 4 => &label.px[(y / 4 * label.width + x / 3) * 4..][..3],
            _ => &PAGE[..],
        };
        out.extend([c[0], c[1], c[2], alpha]);
    }
    out
}

// ---- sounds: a square wave or two, as the handheld makes them

const RATE: u32 = 44_100;

/// Notes one after the other: (pitch in Hz, 0 = a rest; length in ms), each dying away.
fn voice(notes: &[(f32, u32)], duty: f32, gain: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(pitch, ms) in notes {
        let n = RATE * ms / 1000;
        let mut phase = 0f32;
        for i in 0..n {
            phase = (phase + pitch / RATE as f32).fract();
            let t = i as f32 / n as f32;
            // No click at either end.
            let soft = (i as f32 / 60.0).min((n - i) as f32 / 200.0).min(1.0);
            let level = if pitch > 0.0 { (1.0 - 0.75 * t) * soft * gain } else { 0.0 };
            out.push(if phase < duty { level } else { -level });
        }
    }
    out
}

fn together(mut a: Vec<f32>, b: &[f32]) -> Vec<f32> {
    a.resize(a.len().max(b.len()), 0.0);
    a.iter_mut().zip(b).for_each(|(x, y)| *x += y);
    a
}

/// From one pitch to another.
fn sweep(from: f32, to: f32, ms: u32, gain: f32) -> Vec<f32> {
    let steps = ms / 12;
    let notes: Vec<(f32, u32)> = (0..steps).map(|i| (from * (to / from).powf(i as f32 / steps as f32), 12)).collect();
    voice(&notes, 0.25, gain)
}

fn tune(s: Sound) -> Vec<f32> {
    match s {
        Sound::Move => voice(&[(1175.0, 22)], 0.5, 0.05),
        Sound::Choose => voice(&[(1175.0, 35), (1568.0, 60)], 0.5, 0.08),
        Sound::Back => voice(&[(988.0, 35), (740.0, 60)], 0.5, 0.07),
        Sound::No => voice(&[(185.0, 90), (0.0, 30), (185.0, 140)], 0.25, 0.09),
        Sound::Ball => voice(&[(880.0, 45), (1319.0, 110)], 0.25, 0.1),
        Sound::Healed => together(
            voice(&[(784.0, 110), (988.0, 110), (1175.0, 110), (1568.0, 220), (1319.0, 110), (1568.0, 500)], 0.5, 0.1),
            &voice(&[(392.0, 330), (494.0, 330), (587.0, 500)], 0.25, 0.06),
        ),
        Sound::Goes => sweep(330.0, 1760.0, 700, 0.09),
        Sound::Comes => sweep(1760.0, 440.0, 1300, 0.08),
        Sound::There => together(
            voice(&[(1047.0, 90), (1319.0, 90), (1568.0, 90), (2093.0, 420)], 0.5, 0.1),
            &voice(&[(523.0, 180), (659.0, 90), (784.0, 420)], 0.25, 0.06),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A column of the bank's page: white head, purple body, white foot, and what `boxes` lays on it.
    fn column(boxes: &[(usize, usize, [u8; 3])]) -> Vec<u8> {
        let mut v: Vec<[u8; 3]> = (0..1024).map(|y| if (147..875).contains(&y) { [131, 57, 221] } else { PAGE }).collect();
        for &(from, to, c) in boxes {
            v[from..to].fill(c);
        }
        v.into_iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect()
    }

    #[test]
    fn only_the_first_page_gets_the_button() {
        let exit = (902, 987, EXIT);
        let (deposit, withdraw, list) = ((401, 486, PAGE), (515, 600, OFF), (628, 714, PAGE));
        assert!(is_first_page(&column(&[deposit, withdraw, list, exit])));
        assert!(is_first_page(&column(&[deposit, (515, 600, PAGE), list, exit])));
        assert!(is_first_page(&column(&[(401, 486, OFF), withdraw, list, exit])));
        // The amount page, the list of transactions, an empty screen, one that is cut off.
        assert!(!is_first_page(&column(&[(505, 705, PAGE), exit])));
        assert!(!is_first_page(&column(&[(250, 300, PAGE), (440, 480, PAGE), (560, 600, PAGE), exit])));
        assert!(!is_first_page(&vec![0; 4096]));
        assert!(!is_first_page(&column(&[deposit, withdraw, list, exit])[..2000]));
    }

    #[test]
    fn the_button_has_round_corners_and_carries_its_label() {
        let b = button(&center::label(None, true));
        let (w, h) = (BUTTON.2 as usize, BUTTON.3 as usize);
        assert_eq!(b.len(), w * h * 4);
        assert_eq!((b[3], b[(h / 2 * w + w / 2) * 4 + 3]), (0, 255));
        assert!(b.chunks_exact(4).filter(|p| p[0] < 200).count() > 500);
    }

    #[test]
    fn sounds_are_short_and_not_loud() {
        for s in [Sound::Move, Sound::Choose, Sound::Back, Sound::No, Sound::Ball, Sound::Healed, Sound::Goes, Sound::Comes, Sound::There] {
            let v = tune(s);
            assert!(!v.is_empty() && v.len() < RATE as usize * 2 && v.iter().all(|x| x.abs() < 0.2), "{s:?}");
        }
    }
}

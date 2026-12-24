//! Digamma GBC for PengVIn: the character takes out a Game Boy Color and you play your own cartridges on it.
//!
//! Port of Bentley734/Digamma-PC (GPL-3.0-or-later): its emulator cores are compiled as they are; the
//! Windows/VODKA phone front end is replaced by this native PengVIn mod.
//!
//! The handheld is an app on the in-game phone (PengVIn's phone API, ABI 1.7). While it is open the phone in
//! the character's hand is a Game Boy Color (`phoneswap`, `skin`, `body`, `art`), the game runs on its glass
//! (`glass`, `screen`, `glow`), both hands hold it and press its buttons (`grip`) and the camera looks at it
//! (`zoom`). In the pause menu, where there is no phone, a painted one takes its place (`model`).
//!
//! It has the buttons of the console whose cartridge is in (`body::Pad`): X and Y, and L and R on the back, only
//! where that had them.
//!
//! For Pokémon Polished Crystal (`pk`) there are two more: Bill's PC, a save editor on the phone (`bill`,
//! `pc`), and the Pokémon Center at every ATM (`atm`, `atms`, `center`). Both change the game through `keeper`.
//!
//! Open: F6 or the phone's "Game Boy Color" tile. Put away: F6 or both triggers. In the game: right stick
//! click, M or Esc = handheld menu, left stick click or G = next zoom step, right stick up / down or Page Up /
//! Page Down = zoom, right trigger or Tab = fast forward.

mod app;
mod art;
mod atm;
mod atms;
mod bill;
mod body;
mod center;
mod cover;
mod emu;
mod filter;
mod font;
mod gfx;
mod glass;
mod glow;
mod grip;
mod hand;
mod icon;
mod keeper;
mod keys;
mod model;
mod pc;
mod phoneswap;
mod pk;
mod screen;
mod skin;
mod vise;
mod zoom;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pengvin_mod::actions::{ActionId, KeyChord, PadChord};
use pengvin_mod::config::ConfigId;
use pengvin_mod::input as inp;
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

use app::{App, Screen};
use body::Pad;

// Title 1.0.2.1 natives (hashes from VISE's catalog).
const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
/// ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND and _LEFT_HAND (where the phone is on a motorbike).
const IN_HAND: [u64; 2] = [0x562E_4C2A_72A2_0A2F, 0xECDA_45FE_2912_BC38];
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const PHONE_MODEL_FOR_PED: u64 = 0xC9C4_698B_3094_82AE; // MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED
const PED_HAS_USE_SCENARIO_TASK: u64 = 0x3786_3328_D6A1_C331;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
/// The title's pause byte (build 1.0.2.1): 0 running, else pause menu / phone / loading.
const GAME_PAUSED: usize = 0x0744_6278;
/// How many ticks after take-out the phone's model may take to turn up.
const SWAP_TICKS: u32 = 900;
/// How long the look at the handheld waits for the game's own camera to jump to it, or away from it.
const CUT: Duration = Duration::from_millis(600);
/// How long the buttons that put the handheld away are held.
const CLOSE_HOLD: Duration = Duration::from_millis(200);
/// How long its screen is dark before the phone gets its own back.
const DARK: Duration = Duration::from_millis(70);

struct Shared {
    host: Host,
    app: Mutex<App>,
    quit: AtomicBool,
    keys: AtomicU16,
    /// Which buttons the handheld has (place in `Pad::ALL`): those of the console whose cartridge is in.
    pad: AtomicUsize,
    shell: AtomicU32,
    filter: AtomicU32,
    /// The screen's brightness (f32 bits), 1 = as it should be.
    bright: AtomicU32,
    volume: AtomicU32,
    /// How close the view is (f32 bits), and the setting for how it opens (`OPENS`).
    zoom: AtomicU32,
    opens: AtomicU32,
    /// Buttons for zoom and the handheld's menu; players can rebind them.
    chords: OnceLock<[ActionId; 2]>,
    /// Which buttons put the handheld away (`keys::AWAY`).
    away: AtomicU32,
    /// The handheld is out in the pause menu, i.e. drawn flat over it.
    flat: AtomicBool,
    /// The app on the phone; None when this PengVIn has none.
    hand: OnceLock<Arc<hand::Hand>>,
    /// The handheld is switched on: it is out and not being put away.
    lit: AtomicBool,
    /// Hides the phone turning into the Game Boy and back.
    cover: cover::Cover,
    /// The save editor's app, and the way to the Pokémon Centers.
    bill: OnceLock<Arc<bill::Bill>>,
    map: atms::Map,
    /// Which of the game's controls are blocked (`inp::BLOCK_…`): while the handheld is out or the Pokémon
    /// Center open, and after that until all buttons are let go.
    block: AtomicU32,
}

/// `Shared::chords`.
const ZOOM_STEP: usize = 0;
const OPEN_MENU: usize = 1;
/// The setting for the zoom the handheld opens with: a step (`zoom::NAMES`), or first of all the last one used.
const LAST_USED: &str = "The last one used";
const OPENS: u32 = 3;
/// Where the last zoom is kept between sessions.
const ZOOM_FILE: &str = "zoom";

impl Shared {
    /// Are the buttons (or key) of one of `chords` down, in whatever order they were pressed?
    fn chord(&self, which: usize, pad: &inp::Pad) -> bool {
        let Some((key, buttons)) = self.chords.get().and_then(|c| self.host.actions_ext().get_binding(c[which])) else { return false };
        let input = self.host.input();
        let modifiers = [(inp::MOD_CTRL, inp::VK_CONTROL), (inp::MOD_SHIFT, inp::VK_SHIFT), (inp::MOD_ALT, inp::VK_MENU)];
        (buttons.buttons != 0 && pad.buttons & buttons.buttons == buttons.buttons)
            || (key.vk != 0
                && input.is_key_down(key.vk)
                && modifiers.iter().all(|&(bit, vk)| key.modifiers & bit == 0 || input.is_key_down(vk)))
    }

    fn app(&self) -> MutexGuard<'_, App> {
        self.app.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn hand(&self) -> Option<&hand::Hand> {
        self.hand.get().map(Arc::as_ref)
    }

    fn pad(&self) -> Pad {
        Pad::ALL[self.pad.load(Ordering::Relaxed)]
    }

    /// The phone app opened or closed (script thread).
    fn handheld(&self, out: bool) {
        let mut a = self.app();
        if out {
            a.from_pause = false;
            a.since = Instant::now();
        }
        a.out = out;
        if self.hand().is_some_and(hand::Hand::is_seen) && (out || self.hand().is_some_and(hand::Hand::is_phone)) {
            self.cover.fall();
        }
    }

    /// The pause menu or loading; also while the phone is up.
    fn paused(&self) -> bool {
        let base = self.host.title_base();
        let mut b = [0u8; 1];
        base != 0 && self.host.memory().read(base + GAME_PAUSED, &mut b) && b[0] != 0
    }

    fn block_game(&self) {
        let what = self.block.load(Ordering::Relaxed);
        if what != 0 {
            self.host.input().block_title(what);
        }
    }
}

fn emulate(shared: &Shared, mut machine: emu::Machine) {
    let mut was_out = false;
    let mut prev = 0u16;
    let mut menu_was = false;
    // Buttons held across a screen change stay ignored until released.
    let mut swallow = 0u16;
    let mut glass = glass::Glass::default();
    let mut closing: Option<Instant> = None;
    let mut alone = false;
    let mut leaving: Option<Instant> = None;
    let mut keeper = keeper::Keeper::new(shared.app().data.clone());
    let mut desk = shared.bill.get().cloned().map(bill::Desk::new);
    let mut counter = atm::Counter::new(shared.host, shared.app().data.clone());
    while !shared.quit.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(4));
        let input = shared.host.input();
        let raw = keys::read(&input);
        let focused = input.window_focused();
        // Before the handheld comes out: what was changed on the phone is stored first.
        if !was_out {
            if let Some(desk) = &mut desk {
                desk.tick(&mut keeper, &mut machine, &shared.map);
            }
            counter.tick(&mut keeper, &mut machine, &raw, focused, f32::from_bits(shared.volume.load(Ordering::Relaxed)));
        }
        let mut app = shared.app();
        if app.out && !was_out {
            counter.close();
            glass.forget();
            app.open(&mut machine);
            swallow = u16::MAX;
        }
        was_out = app.out;
        let pad = Pad::of(app.system);
        shared.pad.store(pad as usize, Ordering::Relaxed);
        shared.lit.store(app.out, Ordering::Relaxed);
        if app.out && focused && raw.away(shared.away.load(Ordering::Relaxed)) {
            if closing.get_or_insert_with(Instant::now).elapsed() >= CLOSE_HOLD {
                app.out = false;
            }
        } else {
            closing = None;
        }
        let block = match counter.block(&raw) {
            _ if app.out => inp::BLOCK_KEYBOARD | inp::BLOCK_ALL_PAD | inp::BLOCK_MOUSE,
            0 if raw.anything() => shared.block.load(Ordering::Relaxed),
            b => b,
        };
        let busy = block != 0;
        shared.block.store(block, Ordering::Relaxed);
        shared.flat.store(app.out && app.from_pause, Ordering::Relaxed);
        // Other mods' hotkeys and button chords stay quiet meanwhile.
        if busy || alone {
            input.focus(busy);
            alone = busy;
        }
        if !app.out {
            app.close(&mut machine);
            shared.keys.store(0, Ordering::Relaxed);
            grip::press(pad, 0);
            drop(app);
            // "Put away" on the handheld itself.
            let Some(h) = shared.hand().filter(|h| h.is_open()) else {
                leaving = None;
                continue;
            };
            if leaving.is_none() && h.is_seen() {
                shared.cover.fall();
            }
            // Its screen goes dark first: the phone's home screen comes back on it.
            if leaving.get_or_insert_with(Instant::now).elapsed() >= DARK {
                h.close();
            }
            continue;
        }
        let mut bits = if focused { raw.bits(app.layout()) } else { 0 };
        swallow &= raw.bits(app.layout());
        bits &= !swallow;
        grip::press(pad, keys::on_handheld(bits, app.layout()));
        let menu = focused && (raw.menu() || shared.chord(OPEN_MENU, &raw.pad));
        let before = app.screen;
        if menu && !menu_was {
            if app.screen == Screen::Menu {
                app.screen = Screen::Playing;
            } else {
                app.open_menu();
            }
        }
        menu_was = menu;
        for i in 0..8 {
            let bit = 1 << i;
            if bits & bit != 0 && prev & bit == 0 && app.screen == before {
                app.press(&mut machine, bit);
            }
        }
        if app.screen != before {
            // The buttons may mean something else now (`App::layout`): what is still down has done its work.
            swallow = raw.bits(app.layout());
            bits = 0;
        }
        prev = bits;
        let play = app.screen == Screen::Playing && focused;
        let system = app.layout();
        let shown = shared.hand().is_some_and(hand::Hand::is_open);
        let picture = if app.from_pause || !shown { None } else { glass.compose(&app, shared.filter.load(Ordering::Relaxed)) };
        drop(app);
        if let (Some(rgba), Some(h)) = (picture, shared.hand())
            && !h.paint(rgba)
        {
            glass.again();
        }
        let game = if play { bits & !swallow } else { 0 };
        shared.keys.store(keys::on_handheld(game, system), Ordering::Relaxed);
        if play {
            machine.run(game, if raw.fast() { 3 } else { 1 });
        } else {
            machine.pause();
        }
    }
    shared.app().close(&mut machine);
}

/// The look at the handheld, on the script thread.
struct Closer {
    zoom: zoom::Zoom,
    glow: glow::Glow,
    last: Instant,
    /// The handheld is out.
    out: bool,
    /// Whether it is held, and since when it is (or isn't).
    held: (bool, Instant),
    /// The zoom button is down.
    step: bool,
}

struct Digamma {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
    handheld: Mutex<model::Handheld>,
    lift: Mutex<(f32, Instant)>,
    /// The phone in the hand reshaped into the Game Boy (script thread; restored on put-away).
    swap: Mutex<(phoneswap::Swap, Option<Instant>)>,
    closer: Mutex<Closer>,
    grip: Mutex<grip::Grip>,
    /// The shell colour the body textures show now; None = they are the phone's own.
    dressed: Mutex<Option<u32>>,
}

impl Digamma {
    fn call<const N: usize>(&self, hash: u64, args: &[u64]) -> Option<[u64; N]> {
        // SAFETY: called from `tick`, i.e. on the title's script thread; args are plain values.
        unsafe { self.shared.host.natives().call::<N>(hash, args) }
    }

    fn is(&self, hash: u64, args: &[u64]) -> bool {
        self.call::<1>(hash, args).is_some_and(|r| r[0] & 0xff != 0)
    }

    /// Paints the body textures in the chosen shell colour, or gives the phone its own back. `true` = they change now.
    fn dress(&self, on: bool) -> bool {
        let mut now = self.dressed.lock().unwrap_or_else(|e| e.into_inner());
        let want = on.then(|| self.shared.shell.load(Ordering::Relaxed));
        if *now == want {
            return false;
        }
        let turned = now.is_some() != on;
        let h = &self.shared.host;
        let mut ok = skin::set(h, skin::COLOUR, want.map(art::body));
        if turned {
            ok &= skin::set(h, skin::MASK, on.then(art::shine));
            ok &= skin::set(h, skin::NORMAL, on.then(art::normal));
        }
        if !ok {
            h.log(LogLevel::Warn, "the body textures didn't change");
        }
        *now = want;
        turned
    }

    /// While the handheld is out, the phone in the character's hand becomes the Game Boy (its model
    /// reshaped in memory); once it's put away and the phone has left the hand, the phone is restored.
    fn phone_swap(&self, glow: f32) {
        let Some(hand) = self.shared.hand() else { return };
        let wanted = hand.is_handheld();
        let mut g = self.swap.lock().unwrap_or_else(|e| e.into_inner());
        let (swap, put_away) = &mut *g;
        let Some(ped) = self.call::<2>(PLAYER_PED_ID, &[]) else { return };
        if wanted {
            *put_away = None;
            if self.dress(true) && hand.is_seen() {
                self.shared.cover.fall();
            }
            swap.keep(&self.shared.host, glow);
            if swap.active() {
                swap.fit(&self.shared.host, self.shared.pad());
                if let Some(phone) = swap.phone {
                    swap.light(&self.shared.host, phone);
                }
                return;
            }
            if swap.tries >= SWAP_TICKS {
                return;
            }
            // The phone is in the hand a moment before its model is attached, so keep trying for a while.
            swap.tries += 1;
            let last = swap.tries == SWAP_TICKS;
            if swap.tries % 2 != 0 && !last {
                return;
            }
            let Some((hd, _, key)) = self.phone_in_hand(ped) else { return };
            let h = &self.shared.host;
            let Some(e) = phoneswap::find_entity(h, (hd[0], hd[1]), key) else { return };
            let mut b = [0u8; 8];
            if !h.memory().read(e + 0x28, &mut b) {
                return;
            }
            match swap.apply(h, u64::from_le_bytes(b) as usize, self.shared.pad()) {
                Ok(()) => {
                    swap.phone = Some(e);
                    if hand.is_seen() {
                        self.shared.cover.fall();
                    }
                    h.log(LogLevel::Info, &format!("model swap: done at tick {}", swap.tries));
                }
                Err(why) if last => h.log(LogLevel::Warn, &format!("model swap: gave up, {why}")),
                Err(_) => {}
            }
        } else {
            swap.tries = 0;
            if !swap.active() {
                self.dress(false);
                return;
            }
            let since = put_away.get_or_insert_with(Instant::now).elapsed();
            // Back on the phone's home screen it is a phone again at once; else once it left the hand.
            let in_hand = self.phone_in_hand(ped).is_some();
            if hand.is_phone() || !in_hand || since >= Duration::from_secs(4) {
                if in_hand && hand.is_seen() {
                    self.shared.cover.fall();
                }
                swap.restore(&self.shared.host);
                self.dress(false);
                *put_away = None;
            }
        }
    }

    /// The phone in the character's hand, whether that is the left one, and the phone's model.
    fn phone_in_hand(&self, ped: [u64; 2]) -> Option<([u64; 2], bool, u64)> {
        let key = self.call::<1>(PHONE_MODEL_FOR_PED, &ped)?[0];
        let model = |e: &[u64; 2]| self.call::<1>(GET_ENTITY_MODEL, e).map(|r| r[0]);
        IN_HAND.iter().zip([false, true]).find_map(|(hand, left)| {
            let e = self.call::<2>(*hand, &ped).filter(|e| *e != [0, 0])?;
            (key != 0 && model(&e) == Some(key)).then_some((e, left, key))
        })
    }

    /// The handheld itself while it is out and looks like one: then both hands hold it and the camera is on
    /// it. `true` = it is in the left hand.
    fn held(&self, ped: [u64; 2]) -> Option<([u64; 2], bool)> {
        let out = self.shared.hand().is_some_and(hand::Hand::is_open) && !self.shared.flat.load(Ordering::Relaxed);
        let ready = out && self.swap.lock().unwrap_or_else(|e| e.into_inner()).0.active();
        ready.then(|| self.phone_in_hand(ped)).flatten().map(|(e, left, _)| (e, left))
    }

    /// The right stick (or Page Up / Down) moves the view closer or farther and the zoom button takes the
    /// next step; it opens the way the setting says. Gives how strongly the LCD has to glow.
    fn closer(&self, ped: Option<[u64; 2]>, held: Option<[u64; 2]>) -> f32 {
        let s = &self.shared;
        let mut g = self.closer.lock().unwrap_or_else(|e| e.into_inner());
        let g = &mut *g;
        let dt = g.last.elapsed().as_secs_f32().min(0.1);
        g.last = Instant::now();
        let out = s.hand().is_some_and(hand::Hand::is_open) && !s.flat.load(Ordering::Relaxed);
        let mut now = f32::from_bits(s.zoom.load(Ordering::Relaxed));
        if out != std::mem::replace(&mut g.out, out) {
            let file = s.app().data.join(ZOOM_FILE);
            if !out {
                let _ = std::fs::write(file, format!("{now:.2}"));
            } else if let Some(step) = (s.opens.load(Ordering::Relaxed) as usize).checked_sub(1) {
                now = zoom::STEPS[step.min(zoom::STEPS.len() - 1)];
            }
        }
        let input = s.host.input();
        let raw = (out && input.window_focused()).then(|| keys::read(&input));
        let step = raw.as_ref().is_some_and(|r| s.chord(ZOOM_STEP, &r.pad));
        if step && !std::mem::replace(&mut g.step, step) {
            now = zoom::next(now);
        } else {
            now *= (raw.as_ref().map_or(0.0, keys::Raw::zoom) * dt * 1.3).exp();
        }
        g.step = step;
        now = now.clamp(zoom::MIN, zoom::MAX);
        s.zoom.store(now.to_bits(), Ordering::Relaxed);
        // The game's camera jumps to the phone, and back behind the character, through a moment of black: there ours takes over,
        // and there it gives back.
        if held.is_some() != g.held.0 {
            g.held = (held.is_some(), Instant::now());
        }
        let there = || g.held.1.elapsed() < CUT && ped.is_some_and(|p| zoom::at_head(&s.host, p));
        let late = g.held.1.elapsed() >= CUT;
        let (look, take) = match held {
            Some(_) => (held, g.zoom.is_on() || late || there()),
            None => {
                let to_home = s.hand().is_some_and(|h| h.is_phone() && !h.leaves());
                let stays = g.zoom.is_on() && !to_home && there();
                (ped.filter(|_| stays).and_then(|p| self.phone_in_hand(p)).map(|p| p.0), true)
            }
        };
        g.zoom.tick(&s.host, look, now, take);
        g.glow.tick(&s.host, held.is_some(), g.zoom.shown(), f32::from_bits(s.bright.load(Ordering::Relaxed)))
    }

    fn toggle(&self) {
        let mut a = self.shared.app();
        if a.out {
            a.out = false;
            return;
        }
        drop(a);
        if let Some(h) = self.shared.hand() {
            h.ask();
        }
    }

    /// The phone's part, once per tick.
    fn phone(&self) {
        let Some(hand) = self.shared.hand() else { return };
        let ped = self.call::<2>(PLAYER_PED_ID, &[]);
        let dead = ped.is_none_or(|[p0, p1]| self.is(IS_ENTITY_DEAD, &[p0, p1, 0, 0]));
        if dead && hand.is_open() {
            hand.close();
        }
        let in_scene = || ped.is_some_and(|p| self.is(PED_HAS_USE_SCENARIO_TASK, &p));
        let in_hand = || ped.is_some_and(|p| self.phone_in_hand(p).is_some());
        if hand.tick(!dead, in_hand, in_scene) && let Some([p0, p1]) = ped {
            self.call::<1>(CLEAR_PED_TASKS, &[p0, p1, 1, 0]);
        }
        let held = ped.and_then(|p| self.held(p));
        let able = !dead && ped.is_some_and(|[p0, p1]| !self.is(IS_PED_RAGDOLL, &[p0, p1]));
        let looks = || self.closer.lock().unwrap_or_else(|e| e.into_inner()).zoom.is_on();
        let looked = looks();
        // In a vehicle the phone is held up and the Game Boy down in the lap, and between the two is the character's head. So
        // there the hands take their place at once, behind a moment of black, and stay as long as the camera does.
        let sits = ped.is_some_and(|[p0, p1]| self.is(IS_PED_IN_ANY_VEHICLE, &[p0, p1, 0]));
        let still = || ped.filter(|_| sits && looked).and_then(|p| self.phone_in_hand(p));
        let left = held.map(|h| h.1).or_else(|| still().map(|p| p.1));
        self.grip.lock().unwrap_or_else(|e| e.into_inner()).tick(&self.shared.host, ped.zip(left), able, sits);
        let glow = self.closer(ped, held.map(|h| h.0));
        if sits && !looked && looks() {
            self.shared.cover.fall();
        }
        // Its screen is off until it's out and once it's put away; the phone's home screen would show on it.
        self.phone_swap(if hand.is_open() && self.shared.lit.load(Ordering::Relaxed) { glow } else { 0.0 });
    }
}

fn open_from_pause(user: usize) -> bool {
    with(user, |m| {
        let mut a = m.shared.app();
        a.from_pause = true;
        a.since = Instant::now();
        a.out = true;
    })
    .is_some()
}

fn is_out(user: usize) -> bool {
    with(user, |m| m.shared.app().out).unwrap_or(false)
}

impl NativeMod for Digamma {
    const HAS_OVERLAY: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let data = std::path::PathBuf::from(host.data_dir());
        let last = std::fs::read_to_string(data.join(ZOOM_FILE)).ok().and_then(|t| t.trim().parse::<f32>().ok());
        let last = last.filter(|z| z.is_finite()).unwrap_or(zoom::STEPS[OPENS as usize - 1]);
        let shared = Arc::new(Shared {
            host,
            app: Mutex::new(App::new(data)),
            quit: AtomicBool::new(false),
            keys: AtomicU16::new(0),
            pad: AtomicUsize::new(0),
            shell: AtomicU32::new(0),
            filter: AtomicU32::new(0),
            bright: AtomicU32::new(1f32.to_bits()),
            volume: AtomicU32::new(0.8f32.to_bits()),
            zoom: AtomicU32::new(last.clamp(zoom::MIN, zoom::MAX).to_bits()),
            opens: AtomicU32::new(OPENS),
            chords: OnceLock::new(),
            away: AtomicU32::new(0),
            flat: AtomicBool::new(false),
            hand: OnceLock::new(),
            bill: OnceLock::new(),
            lit: AtomicBool::new(false),
            cover: cover::Cover::default(),
            map: atms::Map::default(),
            block: AtomicU32::new(0),
        });
        skin::register(&shared.host);
        let tell = Arc::downgrade(&shared);
        let changed = move |out| {
            if let Some(s) = tell.upgrade() {
                s.handheld(out);
            }
        };
        let picture = icon::draw(0);
        match hand::Hand::new(host, (icon::SIDE, icon::SIDE, &picture), Box::new(changed)) {
            Some(h) => _ = shared.hand.set(h),
            None => host.log(LogLevel::Error, "this PengVIn takes no phone apps (it needs ABI 1.7, 22 Dec 2026 or newer)"),
        }
        if let Some(b) = bill::Bill::new(host) {
            let _ = shared.bill.set(b);
        }
        host.log(LogLevel::Info, "digamma loaded");
        Ok(Self {
            shared,
            thread: Mutex::new(None),
            handheld: Mutex::new(model::Handheld::default()),
            lift: Mutex::new((0.0, Instant::now())),
            swap: Mutex::new((phoneswap::Swap::default(), None)),
            closer: Mutex::new(Closer { zoom: zoom::Zoom::default(), glow: glow::Glow::default(), last: Instant::now(), out: false, held: (false, Instant::now()), step: false }),
            grip: Mutex::new(grip::Grip::default()),
            dressed: Mutex::new(None),
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let user = std::ptr::from_ref(self) as usize;
        let s = &self.shared;
        let cfg = host.config();
        if let Some(id) = cfg.register_choice("shell", "Shell colour", "The colour of the Game Boy Color's case.", &art::names(), 0, Some(on_shell), user) {
            s.shell.store(cfg.get_choice(id), Ordering::Relaxed);
        }
        if let Some(id) = cfg.register_choice("filter", "Display filter", "How the handheld's screen looks.", &filter::NAMES, 0, Some(on_filter), user) {
            s.filter.store(cfg.get_choice(id), Ordering::Relaxed);
        }
        if let Some(id) = cfg.register_float("bright", "Screen brightness", "How brightly the handheld's screen shines.", 1.0, 0.2, 3.0, 0.1, Some(on_bright), user) {
            s.bright.store((cfg.get_float(id) as f32).to_bits(), Ordering::Relaxed);
        }
        if let Some(id) = cfg.register_float("volume", "Volume", "Game sound.", 0.8, 0.0, 1.0, 0.05, Some(on_volume), user) {
            s.volume.store((cfg.get_float(id) as f32).to_bits(), Ordering::Relaxed);
        }
        let opens: Vec<&str> = std::iter::once(LAST_USED).chain(zoom::NAMES).collect();
        if let Some(id) = cfg.register_choice("opens", "Zoom when it opens", "How close you look at the Game Boy when it comes out. From there the zoom button takes the next step and the right stick zooms smoothly.", &opens, OPENS, Some(on_opens), user) {
            s.opens.store(cfg.get_choice(id), Ordering::Relaxed);
        }
        if let Some(id) = cfg.register_choice("away", "Put away with", "Controller buttons that put the Game Boy Color away. Hold both a moment.", &keys::AWAY, 0, Some(on_away), user) {
            s.away.store(cfg.get_choice(id), Ordering::Relaxed);
        }
        if host
            .actions()
            .action("handheld", "Take out / put away the Game Boy Color")
            .description("Your character takes out the handheld.")
            .default_key(KeyChord::new(inp::VK_F6, 0))
            .consume(true)
            .on_trigger(on_toggle, user)
            .is_none()
        {
            return Err("couldn't register the hotkey".into());
        }
        // Read by `Shared::chord` while the handheld is out; the triggers themselves do nothing.
        let chord = |id: &str, label: &str, what: &str, key: u8, pad: u32| {
            host.actions()
                .action(id, label)
                .description(what)
                .default_key(KeyChord::key(key))
                .default_pad(PadChord::new(pad))
                .consume(false)
                .on_trigger(on_chord, user)
        };
        let zoom = chord("zoom-step", "Zoom in steps", "While the Game Boy Color is out. The right stick zooms smoothly.", b'G', inp::PAD_LEFT_THUMB);
        let menu = chord("menu", "Handheld menu", "While the Game Boy Color is out: save states, cartridges, put away. Esc works too.", b'M', inp::PAD_RIGHT_THUMB);
        if let (Some(zoom), Some(menu)) = (zoom, menu) {
            let _ = s.chords.set([zoom, menu]);
        } else {
            host.log(LogLevel::Warn, "couldn't register the handheld's buttons");
        }
        let data = s.app().data.clone();
        let volume = f32::from_bits(s.volume.load(Ordering::Relaxed));
        let audio = host.audio();
        let shared = Arc::clone(s);
        let thread = std::thread::Builder::new()
            .name("digamma-emu".into())
            .spawn(move || {
                let run = AssertUnwindSafe(|| emulate(&shared, emu::Machine::new(data, audio, volume)));
                if catch_unwind(run).is_err() {
                    shared.host.log(LogLevel::Error, "the emulator thread stopped unexpectedly");
                    shared.block.store(0, Ordering::Relaxed);
                    shared.flat.store(false, Ordering::Relaxed);
                    shared.host.input().focus(false);
                    shared.app().out = false;
                }
            })
            .map_err(|e| format!("can't start the emulator thread: {e}"))?;
        *self.thread.lock().unwrap() = Some(thread);
        vise::attach(host, vise::Callbacks { open: open_from_pause, is_open: is_out, user });
        // SAFETY: `user` is this mod, which lives until the host has stopped calling it.
        if unsafe { host.memory_ext().register_script_observer(on_script, user) }.is_none() {
            host.log(LogLevel::Warn, "can't watch the game's scripts, the light on the hands may flicker");
        }
        Ok(())
    }

    fn tick(&self, frame: u32, _dt: f64, player_ready: bool) {
        if player_ready {
            self.shared.block_game();
            self.phone();
            if frame % 16 == 0 && let Some(ped) = self.call::<2>(PLAYER_PED_ID, &[]) {
                self.shared.map.tick(&self.shared.host, ped);
            }
        } else {
            let mut closer = self.closer.lock().unwrap_or_else(|e| e.into_inner());
            closer.zoom.stop(&self.shared.host);
            closer.glow.stop(&self.shared.host);
            drop(closer);
            self.grip.lock().unwrap_or_else(|e| e.into_inner()).forget();
        }
    }

    fn overlay(&self, surface: &Overlay) {
        self.shared.block_game();
        glow::overlay(surface.width, surface.height);
        let black = self.shared.cover.next();
        if black > 0.0 {
            surface.rect(0.0, 0.0, surface.width, surface.height, [0.0, 0.0, 0.0, black], 0.0);
        }
        // In the pause menu there is no phone: the handheld is drawn over it.
        let up = self.shared.flat.load(Ordering::Relaxed);
        let mut lift = self.lift.lock().unwrap_or_else(|e| e.into_inner());
        let dt = lift.1.elapsed().as_secs_f32().min(0.1);
        lift.1 = Instant::now();
        lift.0 = (lift.0 + if up { dt / 0.35 } else { -dt / 0.25 }).clamp(0.0, 1.0);
        if lift.0 <= 0.0 || !self.shared.paused() {
            return;
        }
        let mut handheld = self.handheld.lock().unwrap_or_else(|e| e.into_inner());
        if !handheld.ready(surface, self.shared.shell.load(Ordering::Relaxed), self.shared.pad()) {
            // It comes up once its picture is painted.
            lift.0 = f32::MIN_POSITIVE;
            return;
        }
        let app = self.shared.app();
        handheld.draw(surface, &app, self.shared.filter.load(Ordering::Relaxed), lift.0, self.shared.keys.load(Ordering::Relaxed));
    }

    fn shutdown(&self) {
        grip::stop(&self.shared.host);
        self.swap.lock().unwrap_or_else(|e| e.into_inner()).0.restore(&self.shared.host);
        vise::detach();
        self.shared.quit.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

fn with<R>(user: usize, f: impl FnOnce(&Digamma) -> R) -> Option<R> {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `user` is the live mod registered in `register`.
        (user != 0).then(|| f(unsafe { &*(user as *const Digamma) }))
    }))
    .ok()
    .flatten()
}
unsafe extern "C" fn on_toggle(user: usize, _id: ActionId) {
    with(user, Digamma::toggle);
}
unsafe extern "C" fn on_shell(user: usize, _id: ConfigId, v: u32) {
    with(user, |m| m.shared.shell.store(v, Ordering::Relaxed));
}
unsafe extern "C" fn on_filter(user: usize, _id: ConfigId, v: u32) {
    with(user, |m| m.shared.filter.store(v, Ordering::Relaxed));
}
unsafe extern "C" fn on_bright(user: usize, _id: ConfigId, v: f64) {
    with(user, |m| m.shared.bright.store((v as f32).to_bits(), Ordering::Relaxed));
}
unsafe extern "C" fn on_volume(user: usize, _id: ConfigId, v: f64) {
    with(user, |m| {
        m.shared.volume.store((v as f32).to_bits(), Ordering::Relaxed);
        emu::set_volume(v as f32);
    });
}
unsafe extern "C" fn on_script(user: usize, _thread: usize, frame: u32) -> bool {
    with(user, |m| zoom::watch(&m.shared.host, frame)).unwrap_or(false)
}
unsafe extern "C" fn on_chord(_: usize, _: ActionId) {}
unsafe extern "C" fn on_away(user: usize, _id: ConfigId, v: u32) {
    with(user, |m| m.shared.away.store(v, Ordering::Relaxed));
}
unsafe extern "C" fn on_opens(user: usize, _id: ConfigId, v: u32) {
    with(user, |m| m.shared.opens.store(v, Ordering::Relaxed));
}
declare_mod!(Digamma);

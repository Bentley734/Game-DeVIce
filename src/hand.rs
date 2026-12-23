//! The handheld in the character's hand: PengVIn's phone API (ABI 1.7) gives the mod an app on the in-game
//! phone. While that app is open the phone's model is the Game Boy (`phoneswap`) and its glass shows the
//! LCD (`glass`).
//!
//! Two ways in: the tile on the phone's home screen, or the hotkey, which takes the phone out the way the
//! player would (by its key), opens the app at once and puts the phone away again afterwards.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pengvin_mod::input as inp;
use pengvin_mod::phone::{App, CLOSED_CALL, Listing, PhoneState};
use pengvin_mod::{Host, LogLevel};

/// The keys that take the phone out and put it away from its home screen, pressed for the player (the
/// phone is opened by the title's own script, which listens to the input only).
const TAKE_OUT: u8 = inp::VK_UP;
const PUT_AWAY: u8 = inp::VK_ESCAPE;
/// How long a key is down, and from one press to the next while nothing has come of it: taking the phone out, everything else.
const TAP: Duration = Duration::from_millis(90);
const SOON: Duration = Duration::from_millis(500);
const AGAIN: Duration = Duration::from_millis(1200);
const PATIENCE: Duration = Duration::from_millis(8000);
/// The phone listens well within this time after it came up or its app closed. One that doesn't is put away all the same.
const DEAF: Duration = Duration::from_millis(1200);
/// The home screen is up this soon after the key when the title takes it, and an ended idle scene is over after this long.
const TAKEN: Duration = Duration::from_millis(400);
const LEAVING: Duration = Duration::from_millis(900);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Away,
    /// The hotkey was pressed: the phone comes out, then the app opens.
    Raising,
    /// The app is open; `true` when the hotkey opened it.
    Out(bool),
    /// The app is closed, the phone goes away.
    Lowering,
}

pub struct Hand {
    host: Host,
    id: AtomicU32,
    /// The app has the phone's screen (set by the host's callbacks).
    open: AtomicBool,
    /// The hotkey asks for the handheld.
    asked: AtomicBool,
    /// The phone comes out for it.
    raising: AtomicBool,
    /// The player sees the phone turn into the handheld and back: it was opened from the home screen.
    seen: AtomicBool,
    /// A call took the phone's screen away from the handheld.
    rang: AtomicBool,
    /// What it does, and since when.
    step: Mutex<(Step, Instant)>,
    /// The key that is down for the player.
    down: Mutex<Option<u8>>,
    /// Since when the phone has been up without listening, though no idle scene is on.
    deaf: Mutex<Option<Instant>>,
    /// When an idle scene was ended last.
    ended: Mutex<Option<Instant>>,
    /// Called as the app opens and closes.
    changed: Box<dyn Fn(bool) + Send + Sync>,
}

struct Tile(Arc<Hand>);

impl App for Tile {
    fn opened(&self) {
        self.0.rang.store(false, Ordering::Relaxed);
        self.0.seen.store(!self.0.raising.load(Ordering::Relaxed), Ordering::Relaxed);
        // In this order: an open app that isn't "out" is one the player put away.
        (self.0.changed)(true);
        self.0.open.store(true, Ordering::Relaxed);
    }
    /// The mod reads the pad and keys itself (it needs releases too); Back is the Game Boy's B.
    fn press(&self, _: u32, _: bool) -> bool {
        true
    }
    fn closed(&self, why: u32) {
        if why == CLOSED_CALL {
            self.0.rang.store(true, Ordering::Relaxed);
            self.0.seen.store(true, Ordering::Relaxed);
        }
        self.0.open.store(false, Ordering::Relaxed);
        (self.0.changed)(false);
        self.0.host.log(LogLevel::Info, &format!("handheld: closed ({why})"));
    }
}

impl Hand {
    /// Adds the app; None when this PengVIn has no phone apps.
    pub fn new(host: Host, icon: (u32, u32, &[u8]), changed: Box<dyn Fn(bool) + Send + Sync>) -> Option<Arc<Self>> {
        let hand = Arc::new(Self {
            host,
            id: AtomicU32::new(0),
            open: AtomicBool::new(false),
            asked: AtomicBool::new(false),
            raising: AtomicBool::new(false),
            seen: AtomicBool::new(false),
            rang: AtomicBool::new(false),
            step: Mutex::new((Step::Away, Instant::now())),
            down: Mutex::new(None),
            deaf: Mutex::new(None),
            ended: Mutex::new(None),
            changed,
        });
        let listing = Listing { key: "handheld", name: "Game Boy Color", icon: Some(icon), ..Listing::default() };
        let id = host.phone().add(&listing, Arc::new(Tile(hand.clone())))?;
        hand.id.store(id, Ordering::Relaxed);
        Some(hand)
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }

    /// The player sees the phone turn into the handheld, or back into the phone.
    pub fn is_seen(&self) -> bool {
        self.seen.load(Ordering::Relaxed)
    }

    /// The phone is needed as one: its home screen is up, or a call came in.
    pub fn is_phone(&self) -> bool {
        self.is_home() || self.rang.load(Ordering::Relaxed)
    }

    /// The hotkey takes it out.
    pub fn ask(&self) {
        self.asked.store(true, Ordering::Relaxed);
    }

    pub fn close(&self) {
        self.host.phone().close(self.id.load(Ordering::Relaxed));
    }

    pub fn paint(&self, rgba: &[u8]) -> bool {
        self.is_open() && self.host.phone().paint(self.id.load(Ordering::Relaxed), rgba)
    }

    /// The phone is the Game Boy, is about to be, or is being put away as one.
    pub fn is_handheld(&self) -> bool {
        self.is_open()
            || matches!(self.step.lock().unwrap_or_else(|e| e.into_inner()).0, Step::Raising | Step::Lowering)
    }

    /// The handheld was put away and the phone goes with it.
    pub fn leaves(&self) -> bool {
        self.step.lock().unwrap_or_else(|e| e.into_inner()).0 == Step::Lowering
    }

    /// The phone's home screen is up.
    pub fn is_home(&self) -> bool {
        self.host.phone().state().flags & PhoneState::HOME != 0
    }

    /// Once per script tick. `able`: the character can take the phone out now. `in_hand`: a phone is in its hand. `scene`:
    /// it is in one of the title's idle scenes (arms crossed, looking at the phone, …), as often after loading a game. The
    /// title takes no phone key in one; `true` = end it.
    pub fn tick(&self, able: bool, in_hand: impl Fn() -> bool, scene: impl Fn() -> bool) -> bool {
        let phone = self.host.phone();
        let flags = phone.state().flags;
        let (home, free) = (flags & PhoneState::HOME != 0, flags & PhoneState::FREE != 0);
        let (asked, open) = (self.asked.swap(false, Ordering::Relaxed), self.is_open());
        let mut now = self.step.lock().unwrap_or_else(|e| e.into_inner());
        let (was, since) = *now;
        let busy = matches!(was, Step::Raising | Step::Lowering);
        let (in_hand, scene) = (busy && in_hand(), busy && !free && scene());
        let mut deaf = self.deaf.lock().unwrap_or_else(|e| e.into_inner());
        *deaf = deaf.or_else(|| Some(Instant::now())).filter(|_| (home || in_hand) && !free && !open && !scene);
        let step = match was {
            Step::Away if open => Step::Out(false),
            Step::Away if asked && able => Step::Raising,
            Step::Raising if open => Step::Out(true),
            Step::Raising if since.elapsed() > PATIENCE => {
                self.host.log(LogLevel::Warn, &format!("handheld: the phone did not come out (home {home}, free {free}, in hand {in_hand})"));
                self.host.toast("No hands free for the Game Boy right now", 3000);
                if in_hand { Step::Lowering } else { Step::Away }
            }
            Step::Out(true) if !open && home && !self.rang.load(Ordering::Relaxed) => Step::Lowering,
            Step::Out(_) if !open => Step::Away,
            // Its home screen can be taken for up when the phone is long gone.
            Step::Lowering if !home || !in_hand || since.elapsed() > PATIENCE => Step::Away,
            _ => was,
        };
        if step != was {
            self.host.log(LogLevel::Info, &format!("handheld: {step:?} (after {:.1} s)", since.elapsed().as_secs_f32()));
            *now = (step, Instant::now());
            self.raising.store(step == Step::Raising, Ordering::Relaxed);
        }
        let since = now.1;
        if step == Step::Raising && free {
            phone.open(self.id.load(Ordering::Relaxed));
        }
        let mut ended = self.ended.lock().unwrap_or_else(|e| e.into_inner());
        let stuck = step == Step::Raising && since.elapsed() > TAKEN || step == Step::Lowering;
        let end = scene && stuck && ended.is_none_or(|t| t.elapsed() > AGAIN);
        if end {
            self.host.log(LogLevel::Info, "handheld: an idle scene ends for the Game Boy");
            *ended = Some(Instant::now());
        }
        // The key that this step needs, tapped again and again (from `at` on); never left down behind.
        let tap = |key: u8, at: Instant| {
            let gone = Instant::now().checked_duration_since(ended.map_or(at, |e| at.max(e + LEAVING)))?;
            let every = if key == TAKE_OUT { SOON } else { AGAIN };
            (gone.as_millis() % every.as_millis() < TAP.as_millis()).then_some(key)
        };
        // A phone that is up and doesn't listen, though it could by now: away with it. (Not in an idle scene, where the key
        // would open the pause menu.)
        let lost = deaf.map(|d| since.max(d + DEAF));
        let key = match step {
            Step::Raising if in_hand => lost.and_then(|at| tap(PUT_AWAY, at)),
            Step::Raising if home => lost.and_then(|at| tap(TAKE_OUT, at)),
            Step::Raising => tap(TAKE_OUT, since),
            Step::Lowering if free => tap(PUT_AWAY, since),
            Step::Lowering => lost.and_then(|at| tap(PUT_AWAY, at)),
            _ => None,
        };
        let mut down = self.down.lock().unwrap_or_else(|e| e.into_inner());
        if key != *down {
            if let Some(old) = down.take() {
                self.host.input_ext().inject_key(old, false);
            }
            if let Some(new) = key {
                self.host.input_ext().inject_key(new, true);
            }
            *down = key;
        }
        end
    }
}

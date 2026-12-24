//! "Bill's PC" on the phone: the save editor's app. The phone's callbacks come on the title's script thread and
//! only note what happened; everything else is done on the emulator thread, which holds the cartridge.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pengvin_mod::phone::{App, Listing, PRESS_ACCEPT, PRESS_BACK, PRESS_DOWN, PRESS_UP, SCREEN_HEIGHT, SCREEN_WIDTH};
use pengvin_mod::{Host, LogLevel};

use crate::atms::Map;
use crate::emu::Machine;
use crate::gfx::Canvas;
use crate::icon;
use crate::keeper::{self, Keeper};
use crate::pc::{self, Ask, Pc};
use crate::pk::rom::Rom;

/// The small pictures change their pose this often.
const BEAT: Duration = Duration::from_millis(500);

enum Event {
    Opened,
    Press(u32, bool),
    Closed,
}

pub struct Bill {
    host: Host,
    /// 0 while it isn't on the phone.
    id: AtomicU32,
    events: Mutex<VecDeque<Event>>,
}

struct Tile(Arc<Bill>);

impl App for Tile {
    fn opened(&self) {
        self.0.note(Event::Opened);
    }
    /// Back too: on the first page the app closes itself.
    fn press(&self, press: u32, again: bool) -> bool {
        self.0.note(Event::Press(press, again));
        true
    }
    fn wheel(&self, notches: i32) {
        for _ in 0..notches.unsigned_abs().min(6) {
            self.0.note(Event::Press(if notches > 0 { PRESS_UP } else { PRESS_DOWN }, false));
        }
    }
    fn closed(&self, _: u32) {
        self.0.note(Event::Closed);
    }
}

impl Bill {
    pub fn new(host: Host) -> Self {
        Self { host, id: AtomicU32::new(0), events: Mutex::new(VecDeque::new()) }
    }

    /// Puts the app on the phone, or takes it off.
    pub fn show(self: &Arc<Self>, on: bool) {
        let now = match self.id.load(Ordering::Relaxed) {
            0 if on => {
                let icon = icon::pc();
                let listing = Listing { key: "bills-pc", name: "Bill's PC", icon: Some((icon::SIDE, icon::SIDE, &icon)), ..Listing::default() };
                self.host.phone().add(&listing, Arc::new(Tile(self.clone()))).unwrap_or_else(|| {
                    self.host.log(LogLevel::Warn, "this PengVIn doesn't take Bill's PC on the phone");
                    0
                })
            }
            id if id != 0 && !on => {
                self.host.phone().remove(id);
                0
            }
            _ => return,
        };
        self.id.store(now, Ordering::Relaxed);
    }

    fn note(&self, e: Event) {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).push_back(e);
    }
}

/// What the app shows.
enum Page {
    Away,
    Pc(Box<Pc>),
    /// Why there is no game to change.
    Sorry(String, Option<Arc<Rom>>),
}

/// The app's side on the emulator thread.
pub struct Desk {
    bill: Arc<Bill>,
    page: Page,
    canvas: Canvas,
    pixels: Vec<u8>,
    /// When the picture was painted last, and the pose in it.
    painted: Option<(Instant, usize)>,
}

impl Desk {
    pub fn new(bill: Arc<Bill>) -> Self {
        Self { bill, page: Page::Away, canvas: Canvas::new(pc::WIDTH, pc::HEIGHT), pixels: Vec::new(), painted: None }
    }

    /// Does what the player pressed, and repaints. Call it often, and before the handheld comes out.
    pub fn tick(&mut self, keeper: &mut Keeper, machine: &mut Machine, map: &Map) {
        loop {
            let Some(e) = self.bill.events.lock().unwrap_or_else(PoisonError::into_inner).pop_front() else { break };
            self.painted = None;
            match e {
                Event::Opened => self.look(keeper, machine),
                Event::Press(key, again) => self.press(key, again, keeper, machine, map),
                Event::Closed => {
                    self.store(keeper, machine);
                    self.page = Page::Away;
                }
            }
        }
        if matches!(self.page, Page::Away) {
            return;
        }
        if self.painted.is_none_or(|(at, _)| at.elapsed() >= BEAT) {
            let beat = self.painted.map_or(0, |(_, b)| b + 1);
            if let Page::Pc(pc) = &mut self.page {
                pc.near = map.nearest().map(|n| n.1);
            }
            self.paint(beat);
            self.painted = Some((Instant::now(), beat));
        }
    }

    /// The app is about to go: stores what was changed in it.
    pub fn leave(&mut self, keeper: &mut Keeper, machine: &mut Machine) {
        self.store(keeper, machine);
        self.page = Page::Away;
        self.bill.events.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// Reads the game.
    fn look(&mut self, keeper: &mut Keeper, machine: &mut Machine) {
        let game = keeper.read(machine);
        self.page = match (game, keeper.rom()) {
            (Ok(game), Some(rom)) => {
                let mut pc = Pc::new(rom, game, keeper::now().seconds as u64);
                pc.undo = keeper.last().map(str::to_owned);
                Page::Pc(Box::new(pc))
            }
            (Err(why), rom) => {
                self.bill.host.log(LogLevel::Info, &format!("Bill's PC: {why}"));
                Page::Sorry(why, rom)
            }
            (_, None) => Page::Sorry(keeper::NO_CARTRIDGE.into(), None),
        };
    }

    fn close(&self) {
        self.bill.host.phone().close(self.bill.id.load(Ordering::Relaxed));
    }

    fn press(&mut self, key: u32, again: bool, keeper: &mut Keeper, machine: &mut Machine, map: &Map) {
        let pc = match &mut self.page {
            Page::Pc(pc) => pc,
            Page::Sorry(..) => {
                match key {
                    PRESS_BACK => self.close(),
                    PRESS_ACCEPT if !again => self.look(keeper, machine),
                    _ => {}
                }
                return;
            }
            Page::Away => return,
        };
        match pc.press(key, again) {
            Ask::Nothing => {}
            Ask::Store => self.store(keeper, machine),
            Ask::Undo => {
                let what = keeper.last().unwrap_or_default().to_owned();
                match keeper.undo(machine).and_then(|()| keeper.read(machine)) {
                    Ok(game) => pc.renew(game, &format!("Taken back: {what}")),
                    Err(why) => pc.say(why),
                }
                pc.undo = keeper.last().map(str::to_owned);
            }
            Ask::Center => match map.nearest() {
                Some((place, far)) => {
                    map.mark(place);
                    pc.say(format!("The nearest one is {} away. It's on your map.", pc::distance(far)));
                }
                None => pc.say("No signal. Try again outside."),
            },
            Ask::Close => {
                self.store(keeper, machine);
                self.close();
            }
        }
    }

    /// Stores what was changed, if anything.
    fn store(&mut self, keeper: &mut Keeper, machine: &mut Machine) {
        let Page::Pc(pc) = &mut self.page else { return };
        let Some((before, after, what)) = pc.changed() else { return };
        let result = keeper.store(machine, &before.memory, &after.memory, &what);
        let told = result.as_ref().map_or_else(|e| format!("{what}: {e}"), |()| what.clone());
        self.bill.host.log(LogLevel::Info, &format!("Bill's PC: {told}"));
        pc.settled(result);
        pc.undo = keeper.last().map(str::to_owned);
    }

    fn paint(&mut self, beat: usize) {
        match &self.page {
            Page::Away => return,
            Page::Pc(pc) => pc.draw(&mut self.canvas, beat),
            Page::Sorry(why, rom) => pc::sorry(&mut self.canvas, rom.as_deref(), why),
        }
        self.canvas.stretched(SCREEN_WIDTH as usize, SCREEN_HEIGHT as usize, &mut self.pixels);
        self.bill.host.phone().paint(self.bill.id.load(Ordering::Relaxed), &self.pixels);
    }
}

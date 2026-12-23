//! The Pokémon Center on the cash machine: healing, the trade board and the Wonder Trade. What stands on its
//! pages and what the presses do; it works on a copy of the game, and `atm` stores that and remembers what
//! was traded today.

use std::sync::Arc;

use pengvin_mod::phone::{PRESS_ACCEPT, PRESS_BACK, PRESS_DOWN, PRESS_LEFT, PRESS_RIGHT, PRESS_UP};

use crate::gfx::{Canvas, Colour, wrap};
use crate::pk::game::{Game, TEAM, holds_mail};
use crate::pk::mon::Mon;
use crate::pk::rom::{Kind, NUM_HMS, NUM_TMS, Rom};
use crate::pk::trades::{self, BOARD, CHANCE, Luck, NAMES, POSTS, Post, Tier, WONDERS};

/// The machine's screen in the Game Boy's dots (it shows them about square).
pub const WIDTH: usize = 192;
pub const HEIGHT: usize = 144;
const W: i32 = WIDTH as i32;
const HEAD: i32 = 14;
/// Where the head's text starts: the machine's frame covers the first rows.
const TITLE: i32 = 4;
/// The text box at the bottom: three lines of `COLUMNS`.
const FOOT: i32 = HEIGHT as i32 - 40;
const COLUMNS: usize = 22;

const PAPER: Colour = [250, 250, 242];
const INK: Colour = [26, 26, 40];
const SOFT: Colour = [138, 138, 152];
const PALE: Colour = [222, 222, 214];
const WHITE: Colour = [255, 255, 255];
const RED: Colour = [206, 48, 52];
const GREEN: Colour = [38, 140, 84];
const BLUE: Colour = [44, 104, 196];
const TIER: [Colour; 4] = [[104, 112, 128], GREEN, BLUE, [184, 92, 16]];

/// Healing: a ball is put on the machine this often, then it works for a while (ms).
const PER_BALL: u32 = 380;
const WORKS: u32 = 1700;
/// The trade: the one goes, the other comes, and is there.
const GONE: u32 = 1700;
const COMES: u32 = 3300;
const THERE: u32 = 4100;

/// The one with the spiky ears belongs to the story; the game's own Wonder Trade doesn't take it either.
const SPIKY_EARS: Kind = Kind { species: 0xac, form: 2 };

/// What was traded today. The seed stays for good, so a day's trades can't be rolled again.
#[derive(Clone, PartialEq, Debug)]
pub struct Ledger {
    seed: u64,
    day: i64,
    /// Bits: which of today's posts are done.
    posts: u32,
    wonders: u32,
}

impl Ledger {
    /// From the file's text; `fresh` is the seed when there is none yet.
    pub fn read(text: &str, today: i64, fresh: u64) -> Self {
        let n: Vec<&str> = text.split_whitespace().collect();
        let num = |i: usize| n.get(i).and_then(|s| s.parse().ok());
        let seed = n.first().and_then(|s| u64::from_str_radix(s, 16).ok()).unwrap_or(fresh);
        let same = num(1) == Some(today);
        let kept = |i| num(i).filter(|_| same).and_then(|v| u32::try_from(v).ok()).unwrap_or(0);
        Self { seed, day: today, posts: kept(2), wonders: kept(3) }
    }

    pub fn text(&self) -> String {
        format!("{:x} {} {} {}\n", self.seed, self.day, self.posts, self.wonders)
    }

    fn left(&self) -> u32 {
        WONDERS.saturating_sub(self.wonders)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Deal {
    /// Which of today's posts.
    Post(usize),
    Wonder,
}

/// One for another.
#[derive(Clone, Debug)]
struct Swap {
    deal: Deal,
    given: Mon,
    got: Mon,
    tier: Tier,
}

#[derive(Clone, Debug)]
enum Page {
    Menu,
    Board,
    Wonder,
    /// Which one to give.
    Choose(Deal),
    Sure(Deal, usize),
    /// On its way.
    Trade(Box<Swap>),
    Got(Box<Swap>),
}

/// What becomes of the page once the game is stored.
enum Then {
    Healed,
    Traded(Box<Swap>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Nothing,
    /// Store the changes (`changed`).
    Store,
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Move,
    Choose,
    Back,
    No,
    /// One more ball on the machine.
    Ball,
    Healed,
    Goes,
    Comes,
    There,
}

const MENU: [&str; 4] = ["Heal Pokémon", "Trade board", "Wonder Trade", "Goodbye"];

pub struct Center {
    rom: Arc<Rom>,
    game: Game,
    /// The game as it is stored.
    stored: Game,
    pub ledger: Ledger,
    /// Today's posts.
    posts: Vec<usize>,
    page: Page,
    cursor: usize,
    /// Which post is looked at.
    post: usize,
    note: String,
    what: String,
    then: Option<Then>,
    /// The party's HP before it was healed, while the machine works.
    before: Option<Vec<u16>>,
    /// Since the page or its show began (ms).
    clock: u32,
    sounds: Vec<Sound>,
}

impl Center {
    pub fn new(rom: Arc<Rom>, game: Game, ledger: Ledger) -> Self {
        Self {
            rom,
            stored: game.clone(),
            game,
            posts: trades::board(ledger.seed, ledger.day),
            ledger,
            page: Page::Menu,
            cursor: 0,
            post: 0,
            note: String::new(),
            what: String::new(),
            then: None,
            before: None,
            clock: 0,
            sounds: Vec::new(),
        }
    }

    /// The game to store, if anything changed: before, after, and what was done.
    pub fn changed(&mut self) -> Option<(Game, Game, String)> {
        self.game.seal();
        (self.game != self.stored).then(|| (self.stored.clone(), self.game.clone(), self.what.clone()))
    }

    /// The changes are stored, or not and are dropped.
    pub fn settled(&mut self, result: Result<(), String>) {
        let then = self.then.take();
        if let Err(e) = result {
            self.game = self.stored.clone();
            self.before = None;
            self.go(Page::Menu);
            self.no(e);
            return;
        }
        self.stored = self.game.clone();
        match then {
            Some(Then::Healed) => self.clock = 0,
            Some(Then::Traded(swap)) => {
                match swap.deal {
                    Deal::Post(i) => self.ledger.posts |= 1 << i,
                    Deal::Wonder => self.ledger.wonders += 1,
                }
                self.go(Page::Trade(swap));
                self.sounds.push(Sound::Goes);
            }
            None => {}
        }
    }

    pub fn sounds(&mut self) -> Vec<Sound> {
        std::mem::take(&mut self.sounds)
    }

    /// Something moves, so it has to be drawn often.
    pub fn is_lively(&self) -> bool {
        self.before.is_some() || matches!(self.page, Page::Trade(_))
    }

    /// Lets `ms` go by.
    pub fn advance(&mut self, ms: u32) {
        let was = self.clock;
        self.clock = was.saturating_add(ms);
        let now = self.clock;
        let passed = |at: u32| was < at && now >= at;
        if self.before.is_some() {
            let balls = self.game.team().len() as u32;
            for i in 0..balls {
                if passed(i * PER_BALL + 1) {
                    self.sounds.push(Sound::Ball);
                }
            }
            if passed(balls * PER_BALL + 200) {
                self.sounds.push(Sound::Healed);
            }
            if now >= balls * PER_BALL + 200 + WORKS {
                self.healed();
            }
        } else if let Page::Trade(swap) = &self.page {
            let swap = swap.clone();
            if passed(GONE) {
                self.sounds.push(Sound::Comes);
            }
            if passed(COMES) {
                self.sounds.push(Sound::There);
            }
            if now >= THERE {
                self.go(Page::Got(swap));
            }
        }
    }

    fn healed(&mut self) {
        self.before = None;
        self.note = "Thank you for waiting! Your Pokémon are fighting fit.".into();
    }

    // ---- presses

    fn go(&mut self, page: Page) {
        self.cursor = 0;
        self.clock = 0;
        self.note.clear();
        self.page = page;
    }

    /// Says why something doesn't go.
    fn no(&mut self, why: impl Into<String>) {
        self.note = why.into();
        self.sounds.push(Sound::No);
    }

    fn species(&self, n: usize) -> String {
        self.rom.name(Kind::plain(n))
    }

    fn offer(&self, i: usize) -> &'static Post {
        &BOARD[self.posts[i]]
    }

    fn is_done(&self, i: usize) -> bool {
        self.ledger.posts >> i & 1 != 0
    }

    /// Why this one can't be given for that; None = it can.
    fn hindrance(&self, deal: Deal, m: &Mon) -> Option<String> {
        if m.is_egg() {
            return Some("An egg can't be traded. It needs you.".into());
        }
        if m.kind() == SPIKY_EARS {
            return Some("It clings to you. This one won't go anywhere.".into());
        }
        if let Deal::Post(i) = deal
            && m.kind().number() != self.offer(i).wants
        {
            let p = self.offer(i);
            return Some(format!("{} is looking for {}.", p.who, a(&self.species(p.wants))));
        }
        if holds_mail(m) {
            return Some("It carries a letter. Take that off it in the game first.".into());
        }
        None
    }

    fn fits(&self, deal: Deal) -> Vec<usize> {
        self.game.team().iter().enumerate().filter(|(_, m)| self.hindrance(deal, m).is_none()).map(|(i, _)| i).collect()
    }

    pub fn press(&mut self, key: u32, again: bool) -> Ask {
        // Both shows can be cut short.
        if self.before.is_some() {
            if key & (PRESS_ACCEPT | PRESS_BACK) != 0 && !again && self.clock > 600 {
                self.healed();
            }
            return Ask::Nothing;
        }
        if let Page::Trade(swap) = &self.page {
            let swap = swap.clone();
            if key & (PRESS_ACCEPT | PRESS_BACK) != 0 && !again && self.clock > 400 {
                self.go(Page::Got(swap));
                self.sounds.push(Sound::There);
            }
            return Ask::Nothing;
        }
        if again && key & (PRESS_ACCEPT | PRESS_BACK) != 0 {
            return Ask::Nothing;
        }
        match key {
            PRESS_ACCEPT => self.accept(),
            PRESS_BACK => {
                self.sounds.push(Sound::Back);
                match self.page.clone() {
                    Page::Menu => return Ask::Leave,
                    Page::Board => self.home(1),
                    Page::Wonder => self.home(2),
                    Page::Choose(deal) => self.back_to(deal),
                    Page::Sure(deal, i) => {
                        self.go(Page::Choose(deal));
                        self.cursor = i;
                    }
                    Page::Got(swap) => self.back_to(swap.deal),
                    Page::Trade(_) => {}
                }
                Ask::Nothing
            }
            PRESS_UP | PRESS_DOWN | PRESS_LEFT | PRESS_RIGHT => {
                self.turn(key, again);
                Ask::Nothing
            }
            _ => Ask::Nothing,
        }
    }

    fn home(&mut self, row: usize) {
        self.go(Page::Menu);
        self.cursor = row;
    }

    fn back_to(&mut self, deal: Deal) {
        match deal {
            Deal::Post(i) => {
                self.go(Page::Board);
                self.post = i;
            }
            Deal::Wonder => self.go(Page::Wonder),
        }
    }

    fn turn(&mut self, key: u32, again: bool) {
        let n = match self.page {
            Page::Menu => MENU.len(),
            Page::Board => POSTS,
            Page::Choose(_) => self.game.team().len(),
            _ => return,
        };
        let at = if matches!(self.page, Page::Board) { &mut self.post } else { &mut self.cursor };
        let forth = key == PRESS_DOWN || key == PRESS_RIGHT;
        let was = *at;
        *at = match (forth, again) {
            // A held arrow stops at the ends.
            (true, true) => (was + 1).min(n - 1),
            (false, true) => was.saturating_sub(1),
            (true, false) => (was + 1) % n,
            (false, false) => (was + n - 1) % n,
        };
        if *at != was {
            self.note.clear();
            self.sounds.push(Sound::Move);
        }
    }

    fn accept(&mut self) -> Ask {
        let page = self.page.clone();
        match page {
            Page::Menu => match self.cursor {
                0 => {
                    if self.game.team().is_empty() {
                        self.no("You have no Pokémon with you yet.");
                        return Ask::Nothing;
                    }
                    self.sounds.push(Sound::Choose);
                    self.note.clear();
                    self.before = Some(self.game.team().iter().map(Mon::hp).collect());
                    self.clock = 0;
                    self.game.heal(&self.rom);
                    self.what = "The party was healed.".into();
                    self.then = Some(Then::Healed);
                    return Ask::Store;
                }
                1 => {
                    self.sounds.push(Sound::Choose);
                    // On to the first one still open.
                    self.post = (0..POSTS).find(|&i| !self.is_done(i)).unwrap_or(0);
                    self.go(Page::Board);
                }
                2 => {
                    self.sounds.push(Sound::Choose);
                    self.go(Page::Wonder);
                }
                _ => {
                    self.sounds.push(Sound::Back);
                    return Ask::Leave;
                }
            },
            Page::Board => {
                let deal = Deal::Post(self.post);
                let p = self.offer(self.post);
                let fits = self.fits(deal);
                if self.is_done(self.post) {
                    self.no("This trade is done. New ones go up every day.");
                } else if let Some(&first) = fits.first() {
                    self.sounds.push(Sound::Choose);
                    // Only one to choose from: straight on.
                    self.go(if fits.len() == 1 { Page::Sure(deal, first) } else { Page::Choose(deal) });
                    if fits.len() > 1 {
                        self.cursor = first;
                    }
                } else if let Some(why) = self.game.team().iter().filter(|m| m.kind().number() == p.wants).find_map(|m| self.hindrance(deal, m)) {
                    self.no(why);
                } else {
                    self.no(format!("You have no {} with you. Catch one and come back!", self.species(p.wants)));
                }
            }
            Page::Wonder => {
                if self.ledger.left() == 0 {
                    self.no("That was all for today. Come back tomorrow!");
                } else if let Some(&first) = self.fits(Deal::Wonder).first() {
                    self.sounds.push(Sound::Choose);
                    self.go(Page::Choose(Deal::Wonder));
                    self.cursor = first;
                } else {
                    self.no("You have none with you that can be traded.");
                }
            }
            Page::Choose(deal) => {
                let team = self.game.team();
                let Some(m) = team.get(self.cursor) else { return Ask::Nothing };
                if let Some(why) = self.hindrance(deal, m) {
                    self.no(why);
                } else {
                    self.sounds.push(Sound::Choose);
                    self.go(Page::Sure(deal, self.cursor));
                }
            }
            Page::Sure(deal, i) => return self.swap(deal, i),
            Page::Got(swap) => {
                self.sounds.push(Sound::Choose);
                self.back_to(swap.deal);
            }
            Page::Trade(_) => {}
        }
        Ask::Nothing
    }

    /// Hands the one over and puts the other in its place.
    fn swap(&mut self, deal: Deal, i: usize) -> Ask {
        let team = self.game.team();
        let Some(given) = team.get(i).filter(|m| self.hindrance(deal, m).is_none()).cloned() else {
            self.no("It can't be traded.");
            return Ask::Nothing;
        };
        let (rules, day, seed) = (self.game.rules(), self.ledger.day, self.ledger.seed);
        let (got, tier) = match deal {
            Deal::Post(n) => {
                let p = self.offer(n);
                (trades::from_post(&self.rom, rules, p, given.level(), &mut Luck::new(seed, day, 100 + n as u64)), p.tier)
            }
            Deal::Wonder => trades::wonder(&self.rom, rules, &given, &mut Luck::new(seed, day, 200 + u64::from(self.ledger.wonders))),
        };
        self.game.set_mon(i, &got);
        self.game.register(&self.rom, got.kind());
        self.what = format!("{} was traded for {}.", given.name(), got.name());
        self.then = Some(Then::Traded(Box::new(Swap { deal, given, got, tier })));
        Ask::Store
    }

    /// An HM move this one knows: worth a word before it goes.
    fn hidden_move(&self, m: &Mon) -> Option<&str> {
        let hms: Vec<u8> = (NUM_TMS..NUM_TMS + NUM_HMS).map(|i| self.rom.machine(i)).collect();
        m.moves().into_iter().find(|v| *v != 0 && hms.contains(v)).map(|v| self.rom.move_name(v))
    }

    // ---- drawing

    /// `beat`: which of its two poses a small picture strikes.
    pub fn draw(&self, c: &mut Canvas, beat: usize) {
        c.fill(0, 0, W, HEIGHT as i32, PAPER);
        match &self.page {
            Page::Menu => self.menu(c, beat),
            Page::Board => self.board(c, beat),
            Page::Wonder => self.chances(c),
            Page::Choose(deal) => self.choose(c, *deal, beat),
            Page::Sure(deal, i) => self.sure(c, *deal, *i),
            Page::Trade(swap) => self.trade(c, swap),
            Page::Got(swap) => self.got(c, swap),
        }
    }

    fn head(&self, c: &mut Canvas, colour: Colour, title: &str, right: &str) {
        // Dark on light, like the bank's: the machine's hood keeps the light off the top.
        c.fill(0, 0, W, HEAD - 2, tint(colour));
        c.fill(0, HEAD - 2, W, 2, colour);
        c.text(&self.rom, 6, TITLE, title, INK);
        c.text_right(&self.rom, W - 6, TITLE, right, INK);
    }

    /// The text box; what went wrong or right goes before `text`.
    fn foot(&self, c: &mut Canvas, text: &str) {
        c.frame(&self.rom, 0, FOOT, 24, 5, 0, INK, WHITE);
        let text = if self.note.is_empty() { text } else { &self.note };
        for (i, line) in wrap(text, COLUMNS).iter().take(3).enumerate() {
            c.text(&self.rom, 8, FOOT + 8 + i as i32 * 9, line, INK);
        }
    }

    /// Four stars, as many of them lit as the trade is rare.
    fn stars(&self, c: &mut Canvas, x: i32, y: i32, tier: Tier) {
        for i in 0..4 {
            c.text(&self.rom, x + i * 8, y, "★", if i <= tier as i32 { TIER[tier as usize] } else { PALE });
        }
    }

    /// A Pokémon's picture in a frame, 60 dots each way.
    fn portrait(&self, c: &mut Canvas, x: i32, y: i32, kind: Kind, shiny: bool, mirrored: bool) {
        c.fill(x, y, 60, 60, INK);
        c.fill(x + 1, y + 1, 58, 58, WHITE);
        let p = self.rom.picture(kind, shiny);
        let side = p.side as i32;
        c.backed(x + (60 - side) / 2, y + 58 - side, &p, mirrored, WHITE);
    }

    /// One there, one back.
    fn arrows(&self, c: &mut Canvas, y: i32, colour: Colour) {
        for i in 0..5 {
            c.fill(116 - i, y - i, 1, i * 2 + 1, colour);
            c.fill(75 + i, y + 13 - i, 1, i * 2 + 1, colour);
        }
        c.fill(76, y - 1, 37, 3, colour);
        c.fill(79, y + 12, 37, 3, colour);
    }

    fn pill(&self, c: &mut Canvas, y: i32, text: &str, colour: Colour) {
        let w = text.chars().count() as i32 * 8 + 6;
        let x = (W - w) / 2;
        c.fill(x + 1, y, w - 2, 11, colour);
        c.fill(x, y + 1, w, 9, colour);
        c.text(&self.rom, x + 3, y + 2, text, WHITE);
    }

    fn menu(&self, c: &mut Canvas, beat: usize) {
        let rom = &*self.rom;
        self.head(c, RED, "Pokémon Center", &self.game.player());
        let busy = self.before.is_some();
        for (i, name) in MENU.iter().enumerate() {
            let y = 18 + i as i32 * 13;
            if i == self.cursor && !busy {
                c.fill(2, y - 1, 114, 12, [247, 220, 214]);
                c.text(rom, 4, y + 1, "▶", RED);
            }
            c.text(rom, 14, y + 1, name, if busy && i != 0 { SOFT } else { INK });
        }
        self.machine(c, 124, 19);
        self.party(c, beat);
        let left = self.ledger.left();
        let open = (0..POSTS).filter(|&i| !self.is_done(i)).count();
        self.foot(
            c,
            &match (busy, self.cursor) {
                (true, _) => "OK, I'll take your Pokémon for a few seconds.".into(),
                (_, 0) => "Welcome! Shall we heal your Pokémon?".to_owned(),
                (_, 1) if open == 0 => "All of today's trades are done. New ones go up every day.".into(),
                (_, 1) => format!("What people are looking for. {} today.", if open == 1 { "One post".into() } else { format!("{open} posts") }),
                (_, 2) if left == 0 => "That was all for today. Come back tomorrow!".into(),
                (_, 2) => format!("One of yours for one nobody knows. {left} left today."),
                _ => "We hope to see you again!".into(),
            },
        );
    }

    /// The machine that heals: a tray for six balls under a lamp.
    fn machine(&self, c: &mut Canvas, x: i32, y: i32) {
        let balls = self.game.team().len() as u32;
        let at = self.before.as_ref().map(|_| self.clock);
        let on = at.map_or(0, |t| (t / PER_BALL + 1).min(balls));
        // All of them on it: it blinks.
        let glows = at.is_some_and(|t| t >= balls * PER_BALL + 200 && (t - balls * PER_BALL) / 180 % 2 == 0);
        c.fill(x + 1, y, 62, 52, INK);
        c.fill(x, y + 1, 64, 50, INK);
        c.fill(x + 2, y + 2, 60, 48, [206, 214, 222]);
        c.fill(x + 2, y + 2, 60, 3, WHITE);
        // The lamp with the Center's sign.
        c.fill(x + 18, y + 6, 28, 11, INK);
        c.fill(x + 19, y + 7, 26, 9, if glows { [255, 226, 90] } else { [58, 92, 108] });
        ball(c, x + 28, y + 7, true);
        c.fill(x + 6, y + 20, 52, 27, if glows { [255, 240, 170] } else { [150, 162, 176] });
        for i in 0..TEAM as i32 {
            let (bx, by) = (x + 10 + i % 3 * 18, y + 23 + i / 3 * 12);
            if i < on as i32 {
                ball(c, bx, by, true);
            } else {
                c.fill(bx + 1, by + 1, 6, 6, [112, 124, 140]);
            }
        }
    }

    /// The party along the bottom, each with its HP.
    fn party(&self, c: &mut Canvas, beat: usize) {
        c.fill(0, 75, W, 1, PALE);
        for (i, m) in self.game.team().iter().enumerate() {
            let x = 3 + i as i32 * 31;
            if m.is_egg() {
                egg(c, x + 11, 81);
                continue;
            }
            // While the machine works the bars go from what they were to full.
            let most = i32::from(m.stat(0)).max(1);
            let hp = match &self.before {
                Some(old) => {
                    let done = self.clock.saturating_sub(self.game.team().len() as u32 * PER_BALL).min(WORKS) as i32;
                    let old = i32::from(old.get(i).copied().unwrap_or(0));
                    old + (i32::from(m.hp()) - old) * done / WORKS as i32
                }
                None => i32::from(m.hp()),
            };
            let away = self.before.is_some();
            if !away {
                let hop = i32::from(beat % 2 == 1 && hp > 0);
                c.backed(x + 7, 78 - hop, &self.rom.mini(m.kind(), m.is_shiny(), beat), false, WHITE);
            }
            health(c, x + 2, 96, 26, hp, most);
        }
    }

    fn board(&self, c: &mut Canvas, beat: usize) {
        let rom = &*self.rom;
        let p = self.offer(self.post);
        let done = self.is_done(self.post);
        self.head(c, TIER[p.tier as usize], NAMES[p.tier as usize], &format!("◀ {}/{POSTS} ▶", self.post + 1));
        let wants = Kind::plain(p.wants);
        self.portrait(c, 6, 18, wants, false, true);
        self.portrait(c, 126, 18, p.gives, false, false);
        self.stars(c, 80, 20, p.tier);
        self.arrows(c, 38, if done { SOFT } else { INK });
        let mine = self.fits(Deal::Post(self.post));
        if done {
            self.pill(c, 65, "DONE", SOFT);
        } else if let Some(m) = mine.first().and_then(|&i| self.game.team().into_iter().nth(i)) {
            // The one of yours that would go.
            c.backed(88, 60 - i32::from(beat % 2 == 1), &rom.mini(m.kind(), m.is_shiny(), beat), false, WHITE);
        } else {
            self.pill(c, 65, "WANTED", RED);
        }
        c.text(rom, 6, 82, &rom.name(wants), INK);
        c.text(rom, 6, 92, "you give", SOFT);
        c.text_right(rom, 186, 82, &rom.name(p.gives), INK);
        let form = rom.form_name(p.gives);
        c.text_right(rom, 186, 92, if form.is_empty() { "you get" } else { form }, if form.is_empty() { SOFT } else { RED });
        self.foot(c, &format!("{}: {}", p.who, p.says));
    }

    fn chances(&self, c: &mut Canvas) {
        let rom = &*self.rom;
        self.head(c, [112, 70, 176], "Wonder Trade", "");
        for (i, name) in NAMES.iter().enumerate() {
            let y = 20 + i as i32 * 14;
            c.text(rom, 8, y, name, TIER[i]);
            c.fill(88, y, 60, 7, PALE);
            c.fill(88, y, CHANCE[i] as i32, 7, TIER[i]);
            c.text_right(rom, 186, y, &format!("{}%", CHANCE[i]), INK);
        }
        c.text(rom, 8, 86, "Left today", INK);
        for i in 0..WONDERS as i32 {
            ball(c, 186 - 8 - i * 12, 86, i < self.ledger.left() as i32);
        }
        self.foot(c, "One of yours for one nobody knows. It comes at the same level.");
    }

    fn choose(&self, c: &mut Canvas, deal: Deal, beat: usize) {
        let rom = &*self.rom;
        let colour = match deal {
            Deal::Post(i) => TIER[self.offer(i).tier as usize],
            Deal::Wonder => [112, 70, 176],
        };
        self.head(c, colour, "Which one?", "");
        for (i, m) in self.game.team().iter().enumerate() {
            let y = HEAD + i as i32 * 15;
            let (on, able) = (i == self.cursor, self.hindrance(deal, m).is_none());
            if on {
                c.fill(0, y, W, 15, tint(colour));
            }
            let ink = if able { INK } else { [176, 176, 184] };
            if m.is_egg() {
                egg(c, 9, y + 3);
                c.text(rom, 28, y + 4, "Egg", ink);
                continue;
            }
            let hop = i32::from(on && beat % 2 == 1);
            c.backed(5, y - hop, &rom.mini(m.kind(), m.is_shiny(), beat), false, WHITE);
            c.text(rom, 28, y + 4, &m.name(), ink);
            c.text(rom, 116, y + 4, &format!("№{}{}{}", m.level(), sex(rom, m), if m.is_shiny() { "★" } else { "" }), ink);
            if m.item() != 0 {
                // It holds something.
                art(c, 180, y + 4, &["..##..", ".#oo#.", "#oooo#", "#oooo#", "#oooo#", ".####."], |ch| match ch {
                    '#' => Some(INK),
                    'o' => Some([232, 172, 44]),
                    _ => None,
                });
            }
        }
        let m = self.game.team();
        let text = match (deal, m.get(self.cursor)) {
            (_, None) => String::new(),
            (_, Some(m)) if self.hindrance(deal, m).is_some() => self.hindrance(deal, m).unwrap_or_default(),
            (Deal::Post(i), Some(m)) => format!("{} would love to have {}.", self.offer(i).who, m.name()),
            (Deal::Wonder, Some(m)) => format!("Send {} on its way?", m.name()),
        };
        self.foot(c, &text);
    }

    fn sure(&self, c: &mut Canvas, deal: Deal, i: usize) {
        let rom = &*self.rom;
        let team = self.game.team();
        let Some(m) = team.get(i) else { return };
        self.portrait(c, 6, 18, m.kind(), m.is_shiny(), true);
        self.arrows(c, 38, INK);
        c.text(rom, 6, 82, &m.name(), INK);
        c.text(rom, 6, 92, &format!("№{}{}{}", m.level(), sex(rom, m), if m.is_shiny() { "★" } else { "" }), RED);
        match deal {
            Deal::Post(n) => {
                let p = self.offer(n);
                self.head(c, TIER[p.tier as usize], &format!("Trade with {}", p.who), "");
                self.portrait(c, 126, 18, p.gives, false, false);
                self.stars(c, 80, 20, p.tier);
                c.text_right(rom, 186, 82, p.nickname, INK);
                c.text_right(rom, 186, 92, &rom.name(p.gives), SOFT);
            }
            Deal::Wonder => {
                self.head(c, [112, 70, 176], "Wonder Trade", "");
                c.fill(126, 18, 60, 60, INK);
                c.fill(127, 19, 58, 58, [226, 216, 242]);
                question(c, 143, 27, [112, 70, 176]);
                c.text_right(rom, 186, 82, "??????", INK);
                c.text_right(rom, 186, 92, &format!("№{}", m.level()), SOFT);
            }
        }
        // What goes along with it, worth a second look.
        let warning = match (self.hidden_move(m), m.item()) {
            (Some(name), _) => format!("It knows {name}!"),
            (_, 0) => String::new(),
            (_, item) => format!("With it: {}", rom.item_name(item)),
        };
        self.foot(c, &format!("A  yes, trade them\nB  no\n{warning}"));
    }

    /// The balls pass along the cable.
    fn trade(&self, c: &mut Canvas, swap: &Swap) {
        let t = self.clock as i32;
        let (gone, comes) = (GONE as i32, COMES as i32);
        self.head(c, INK, "Trading", "");
        c.fill(0, HEAD, W, FOOT - HEAD, [36, 40, 62]);
        // The cable, with a light running along it.
        let forth = t < gone;
        for i in 0..24 {
            let run = (t / 60 + if forth { -i } else { i }).rem_euclid(6) == 0;
            c.fill(i * 8, 70, 6, 3, if run { [250, 214, 90] } else { [86, 94, 130] });
        }
        let stage = |c: &mut Canvas, m: &Mon| {
            let p = self.rom.picture(m.kind(), m.is_shiny());
            let side = p.side as i32;
            c.backed((W - side) / 2, 78 - side, &p, false, WHITE);
        };
        let flash = |c: &mut Canvas, since: i32| {
            // A burst out of the ball.
            let r = since / 8;
            for a in 0..12 {
                let (s, k) = (a as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                for d in r..r + 10 {
                    c.fill(96 + (k * d as f32) as i32, 52 + (s * d as f32) as i32, 2, 2, [255, 244, 190]);
                }
            }
        };
        if t < 600 {
            stage(c, &swap.given);
        } else if forth {
            // In its ball, a hop, and away to the right.
            let hop = ((t - 600) * 3 / 100).min(10);
            let x = 88 + (t - 900).max(0) * (t - 900).max(0) / 5000;
            big_ball(c, x, 44 + hop);
            if t < 800 {
                flash(c, t - 600);
            }
        } else if t < comes {
            let left = (comes - 300 - t).max(0);
            big_ball(c, 88 + left * left / 9000, 54);
        } else {
            stage(c, &swap.got);
            if t < comes + 350 {
                flash(c, t - comes);
            }
        }
        let text = if forth {
            format!("Goodbye, {}! Take care!", swap.given.name())
        } else if t < comes {
            "Something is on its way…".into()
        } else {
            format!("It's {}!", self.rom.name(swap.got.kind()))
        };
        self.foot(c, &text);
    }

    fn got(&self, c: &mut Canvas, swap: &Swap) {
        let rom = &*self.rom;
        let m = &swap.got;
        self.head(c, TIER[swap.tier as usize], NAMES[swap.tier as usize], "Traded!");
        self.portrait(c, 6, 18, m.kind(), m.is_shiny(), false);
        self.stars(c, 20, 82, swap.tier);
        let species = rom.name(m.kind());
        let ability = rom.base(m.kind()).abilities[usize::from(m.ability()) - 1];
        let form = rom.form_name(m.kind());
        let mut lines = vec![(m.name(), INK)];
        if m.name() != species {
            lines.push((species, SOFT));
        }
        if !form.is_empty() {
            lines.push((form.into(), RED));
        }
        lines.push((format!("№{}{}{}", m.level(), sex(rom, m), if m.is_shiny() { " ★ shiny" } else { "" }), RED));
        lines.push((rom.nature_name(m.nature()), INK));
        lines.push((rom.ability_name(ability), INK));
        if m.item() != 0 {
            lines.push((rom.item_name(m.item()).to_owned(), [186, 116, 24]));
        }
        for (i, (text, ink)) in lines.iter().enumerate() {
            c.text(rom, 74, 19 + i as i32 * 12, &text.chars().take(14).collect::<String>(), *ink);
        }
        self.foot(c, &format!("{} was sent by {}. Take good care of it!", m.name(), m.trainer_name()));
    }
}

/// "a Rattata", "an Ekans".
fn a(name: &str) -> String {
    format!("{} {name}", if name.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" })
}

fn sex(rom: &Rom, m: &Mon) -> &'static str {
    if m.is_female() {
        "♀"
    } else if matches!(rom.base(m.kind()).female, 0..=7) {
        "♂"
    } else {
        ""
    }
}

fn tint(c: Colour) -> Colour {
    c.map(|v| (255 - (255 - u32::from(v)) / 6) as u8)
}

fn health(c: &mut Canvas, x: i32, y: i32, w: i32, hp: i32, most: i32) {
    let full = (hp * (w - 2) / most).max(i32::from(hp > 0));
    c.fill(x, y, w, 5, INK);
    c.fill(x + 1, y + 1, w - 2, 3, WHITE);
    c.fill(x + 1, y + 1, full, 3, if hp * 2 > most { GREEN } else if hp * 5 > most { [222, 160, 24] } else { RED });
}

fn art(c: &mut Canvas, x: i32, y: i32, rows: &[&str], colour: impl Fn(char) -> Option<Colour>) {
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            if let Some(v) = colour(ch) {
                c.set(x + i as i32, y + j as i32, v);
            }
        }
    }
}

/// A small ball, or its grey place.
pub fn ball(c: &mut Canvas, x: i32, y: i32, lit: bool) {
    const BALL: [&str; 8] = ["..####..", ".#rrrr#.", "#rwrrrr#", "#rr##rr#", "###ww###", "#ww##ww#", ".#wwww#.", "..####.."];
    art(c, x, y, &BALL, |ch| match (ch, lit) {
        ('#', true) => Some(INK),
        ('r', true) => Some([222, 52, 48]),
        ('w', true) => Some(WHITE),
        ('#', false) => Some([190, 190, 196]),
        ('r' | 'w', false) => Some([230, 230, 226]),
        _ => None,
    });
}

fn big_ball(c: &mut Canvas, x: i32, y: i32) {
    const BALL: [&str; 16] = [
        ".....######.....", "...##rrrrrr##...", "..#rrrrrrrrrr#..", ".#rrwwrrrrrrrr#.", ".#rwwrrrrrrrrr#.", "#rrwrrrrrrrrrrr#", "#rrrrrr##rrrrrr#",
        "#######ww#######", "#######ww#######", "#wwwwww##wwwwww#", "#wwwwwwwwwwwwww#", ".#wwwwwwwwwwww#.", ".#wwwwwwwwwwww#.", "..#wwwwwwwwww#..",
        "...##wwwwww##...", ".....######.....",
    ];
    art(c, x, y, &BALL, |ch| match ch {
        '#' => Some([14, 14, 24]),
        'r' => Some([222, 52, 48]),
        'w' => Some(WHITE),
        _ => None,
    });
}

fn egg(c: &mut Canvas, x: i32, y: i32) {
    const EGG: [&str; 10] = ["..####..", ".#eeee#.", ".#eeee#.", "#eegeee#", "#eeeeee#", "#geeege#", "#eeeeee#", "#eegeee#", ".#eeee#.", "..####.."];
    art(c, x, y, &EGG, |ch| match ch {
        '#' => Some(INK),
        'e' => Some([246, 238, 206]),
        'g' => Some([110, 176, 104]),
        _ => None,
    });
}

/// A big question mark, 26 x 42.
fn question(c: &mut Canvas, x: i32, y: i32, colour: Colour) {
    const MARK: [&str; 14] = [
        "..#####..", ".#######.", "###...###", "##.....##", "##.....##", ".......##", "......###", ".....###.", "....###..", "....##...", "....##...",
        ".........", "....##...", "....##...",
    ];
    for (j, row) in MARK.iter().enumerate() {
        for (i, _) in row.chars().enumerate().filter(|(_, ch)| *ch == '#') {
            c.fill(x + i as i32 * 3, y + j as i32 * 3, 3, 3, colour);
        }
    }
}

/// A page without a game; without a cartridge to take letters from in the handheld's own.
pub fn sorry(c: &mut Canvas, rom: Option<&Rom>, why: &str) {
    c.fill(0, 0, W, HEIGHT as i32, PAPER);
    c.fill(0, 0, W, HEAD - 2, tint(RED));
    c.fill(0, HEAD - 2, W, 2, RED);
    if let Some(rom) = rom {
        c.text(rom, 6, TITLE, "Pokémon Center", INK);
        c.wrapped(rom, 8, HEAD + 16, COLUMNS, 12, why, INK);
        c.frame(rom, 0, FOOT, 24, 5, 0, INK, WHITE);
        c.wrapped(rom, 8, FOOT + 8, COLUMNS, 12, "A: look again\nB: back", INK);
        return;
    }
    c.plain(6, 3, "Pokemon Center", RED);
    for (i, line) in wrap(why, 29).iter().enumerate() {
        c.plain(8, HEAD + 22 + i as i32 * 11, line, INK);
    }
    c.plain(8, HEIGHT as i32 - 16, "A  look again    B  back", SOFT);
}

/// What the button on the bank's page shows: the press that opens the Center, a ball and its name.
/// In dots, 3 wide and 4 high on the machine's screen. `rom` = the cartridge's letters, else the handheld's.
pub fn label(rom: Option<&Rom>, pad: bool) -> Canvas {
    const PURPLE: Colour = [110, 30, 211];
    let mut c = Canvas::new(118, 13);
    c.fill(0, 0, 118, 13, [249, 249, 249]);
    let name = "Poké Center";
    let wide = 13 + 4 + 8 + 4 + 88;
    let mut x = (118 - wide) / 2;
    if pad {
        const X: [&str; 13] = [
            "....#####....", "..#########..", ".###########.", ".##..###..##.", "####..#..####", "#####...#####", "######.######", "#####...#####",
            "####..#..####", ".##..###..##.", ".###########.", "..#########..", "....#####....",
        ];
        art(&mut c, x, 0, &X, |ch| (ch == '#').then_some(INK));
    } else {
        const SPACE: [&str; 11] = [
            ".###########.", "#############", "#############", "#############", "##.#######.##", "##.#######.##", "##.........##", "#############",
            "#############", "#############", ".###########.",
        ];
        art(&mut c, x, 1, &SPACE, |ch| (ch == '#').then_some(INK));
    }
    x += 17;
    ball(&mut c, x, 2, true);
    x += 12;
    match rom {
        Some(rom) => _ = c.text(rom, x, 3, name, PURPLE),
        None => c.plain(x + 8, 3, name.replace('é', "e").as_str(), PURPLE),
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pk::game::tests::{blank, plan};
    use crate::pk::rom::tests::cartridge;

    fn center(rom: Rom, kinds: &[(usize, u8)]) -> Center {
        let rom = Arc::new(rom);
        let mut game = blank(true);
        for &(n, level) in kinds {
            let m = Mon::new(&rom, game.rules(), &plan(Kind::plain(n), level));
            assert!(game.add_mon(&rom, &m));
        }
        game.seal();
        Center::new(rom, game, Ledger { seed: 77, day: 20_000, posts: 0, wonders: 0 })
    }

    #[test]
    fn the_ledger_keeps_its_seed_and_starts_over_each_day() {
        let first = Ledger::read("", 5, 0xabc);
        assert_eq!(first, Ledger { seed: 0xabc, day: 5, posts: 0, wonders: 0 });
        let used = Ledger { posts: 6, wonders: 3, ..first };
        assert_eq!(Ledger::read(&used.text(), 5, 1), used);
        assert_eq!(Ledger::read(&used.text(), 6, 1), Ledger { seed: 0xabc, day: 6, posts: 0, wonders: 0 });
        assert_eq!(Ledger::read("rubbish", 5, 9).seed, 9);
    }

    #[test]
    fn everything_said_fits_the_box() {
        for p in &BOARD {
            let said = wrap(&format!("{}: {}", p.who, p.says), COLUMNS);
            assert!(said.len() <= 3 && said.iter().all(|l| l.chars().count() <= COLUMNS), "{said:?}");
        }
    }

    #[test]
    fn a_wonder_trade_replaces_one_in_its_place_and_five_a_day_are_all() {
        let Some(rom) = cartridge() else { return };
        let mut c = center(rom, &[(19, 12), (16, 9)]);
        for n in 0..WONDERS {
            c.go(Page::Wonder);
            assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Nothing);
            c.cursor = 1;
            assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Nothing);
            assert!(matches!(c.page, Page::Sure(Deal::Wonder, 1)));
            let was = c.game.team();
            assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Store);
            let (before, after, what) = c.changed().unwrap();
            assert!(what.contains("was traded for"));
            assert_eq!(before.team()[1], was[1]);
            let now = after.team();
            assert!(now.len() == 2 && now[0] == was[0] && now[1] != was[1] && now[1].level() == 9);
            assert!(after.is_caught(&c.rom, now[1].kind()));
            c.settled(Ok(()));
            assert_eq!(c.ledger.wonders, n + 1);
            assert!(c.is_lively());
            (0..100).for_each(|_| c.advance(50));
            assert!(matches!(c.page, Page::Got(_)) && !c.is_lively());
        }
        c.go(Page::Wonder);
        assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Nothing);
        assert!(matches!(c.page, Page::Wonder) && !c.note.is_empty());
    }

    #[test]
    fn a_trade_that_isn_t_stored_didn_t_happen() {
        let Some(rom) = cartridge() else { return };
        let mut c = center(rom, &[(19, 12)]);
        let was = c.game.clone();
        c.page = Page::Sure(Deal::Wonder, 0);
        assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Store);
        assert!(c.changed().is_some());
        c.settled(Err("no".into()));
        assert!(c.game == was && c.ledger.wonders == 0 && matches!(c.page, Page::Menu) && c.changed().is_none());
    }

    #[test]
    fn a_post_takes_only_what_it_wants_and_only_once() {
        let Some(rom) = cartridge() else { return };
        let wants = BOARD[trades::board(77, 20_000)[2]].wants;
        let other = if wants == 150 { 151 } else { 150 };
        let mut c = center(rom, &[(other, 30), (wants, 30)]);
        c.page = Page::Board;
        c.post = 2;
        c.press(PRESS_ACCEPT, false);
        assert!(matches!(c.page, Page::Sure(Deal::Post(2), 1)), "{:?}", c.page);
        assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Store);
        c.settled(Ok(()));
        assert_eq!(c.game.team()[1].kind(), BOARD[trades::board(77, 20_000)[2]].gives);
        assert_eq!(c.ledger.posts, 1 << 2);
        c.page = Page::Board;
        assert_eq!(c.press(PRESS_ACCEPT, false), Ask::Nothing);
        assert!(matches!(c.page, Page::Board) && !c.note.is_empty());
    }

    /// The pages as pictures, one after the other: DG_PC = the file to write (RGBA). Goes by the presses of
    /// DG_PRESSES: d u l r a b, '.' = a picture, ',' = a quarter of a second goes by.
    #[test]
    fn pages_draw() {
        let (Some(rom), Ok(dump)) = (cartridge(), std::env::var("DG_PK_DUMP")) else { return };
        let read = |end: &str| std::fs::read(format!("{dump}.{end}")).unwrap();
        let mut game = Game::find(crate::pk::game::Memory { wram: read("wram"), sram: read("sram") }, true).unwrap();
        for (n, level) in [(19, 9), (163, 14), (43, 11), (129, 20), (98, 17)] {
            let mut m = Mon::new(&rom, game.rules(), &plan(Kind::plain(n), level));
            if n == 98 {
                m.set_item(0x47);
            }
            game.add_mon(&rom, &m);
        }
        game.seal();
        let day = std::env::var("DG_DAY").ok().and_then(|s| s.parse().ok()).unwrap_or(20_000);
        let mut center = Center::new(Arc::new(rom), game, Ledger { seed: 77, day, posts: 0, wonders: 1 });
        let mut out = Vec::new();
        let mut c = Canvas::new(WIDTH, HEIGHT);
        let mut beat = 0;
        for ch in std::env::var("DG_PRESSES").unwrap_or_else(|_| "..a.,.,,,.,,,,,,,,.d.a.r.r.r.r.bd.a.d.a.a.,,.,,.,,.,,.,,.,,.,,.a.".into()).chars() {
            let key = match ch {
                'u' => PRESS_UP,
                'd' => PRESS_DOWN,
                'l' => PRESS_LEFT,
                'r' => PRESS_RIGHT,
                'a' => PRESS_ACCEPT,
                'b' => PRESS_BACK,
                ',' => {
                    (0..5).for_each(|_| center.advance(50));
                    continue;
                }
                _ => {
                    center.draw(&mut c, beat);
                    beat += 1;
                    out.extend_from_slice(&c.px);
                    continue;
                }
            };
            if center.press(key, false) == Ask::Store {
                assert!(center.changed().is_some() || center.before.is_some());
                center.settled(Ok(()));
            }
        }
        if let Ok(to) = std::env::var("DG_PC") {
            std::fs::write(to, out).unwrap();
        }
    }
}

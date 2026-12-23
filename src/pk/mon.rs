//! One Pokémon of the party, as the game keeps it, and the rules its numbers follow.

use super::rom::{EXTRA, FORM, Kind, Rom, decode, encode};

pub const SIZE: usize = 48;
pub const NAME: usize = 11;
/// The trainer's name takes 8 of the 11 bytes; then come the hyper training bits.
const TRAINER: usize = 8;

const ITEM: usize = 1;
const MOVES: usize = 2;
const ID: usize = 6;
const EXP: usize = 8;
const EVS: usize = 11;
const DVS: usize = 17;
const PERSONALITY: usize = 20;
const GENDER_FORM: usize = 21;
const POINTS: usize = 22;
const HAPPINESS: usize = 26;
const CAUGHT: usize = 28;
const LEVEL: usize = 31;
const STATUS: usize = 32;
const HP: usize = 34;
const STATS: usize = 36;

const SHINY: u8 = 0x80;
const NATURE: u8 = 0x1f;
const FEMALE: u8 = 0x80;
const IS_EGG: u8 = 0x40;

/// The new-game options that change how Pokémon work.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rules {
    pub natures: bool,
    pub perfect_dvs: bool,
    pub evs: bool,
}

/// One in the making; the rest follows from these.
#[derive(Clone, Debug)]
pub struct Plan {
    pub kind: Kind,
    pub level: u8,
    pub item: u8,
    /// None = the name of its species.
    pub nickname: Option<String>,
    pub trainer: String,
    pub id: u16,
    pub dvs: [u8; 3],
    pub nature: u8,
    /// 1, 2, or 3 = the hidden one.
    pub ability: u8,
    pub shiny: bool,
    pub female: bool,
    pub ball: u8,
    pub happiness: u8,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mon {
    pub raw: [u8; SIZE],
    pub trainer: [u8; NAME],
    pub nickname: [u8; NAME],
}

impl Mon {
    pub fn new(rom: &Rom, rules: Rules, plan: &Plan) -> Self {
        let mut raw = [0; SIZE];
        raw[0] = plan.kind.species;
        raw[ITEM] = plan.item;
        raw[MOVES..MOVES + 4].copy_from_slice(&rom.moves_at(plan.kind, plan.level));
        raw[ID..ID + 2].copy_from_slice(&plan.id.to_be_bytes());
        raw[DVS..DVS + 3].copy_from_slice(&plan.dvs);
        raw[PERSONALITY] = plan.nature % 25 | plan.ability.clamp(1, 3) << 5 | if plan.shiny { SHINY } else { 0 };
        let female = match rom.base(plan.kind).female {
            0 | 9.. => false,
            8 => true,
            _ => plan.female,
        };
        raw[GENDER_FORM] = plan.kind.form & (FORM | EXTRA) | if female { FEMALE } else { 0 };
        raw[HAPPINESS] = plan.happiness;
        // Met by day, in a trade: no level, no place.
        raw[CAUGHT] = 2 << 5 | plan.ball & 0x1f;
        let mut trainer = [0; NAME];
        trainer[..TRAINER].copy_from_slice(&encode(&plan.trainer, TRAINER));
        let name = plan.nickname.clone().unwrap_or_else(|| rom.name(plan.kind));
        let mut mon = Self { raw, trainer, nickname: encode(&name, NAME).try_into().unwrap() };
        mon.set_level(rom, rules, plan.level);
        mon.heal(rom);
        mon
    }

    pub fn kind(&self) -> Kind {
        Kind { species: self.raw[0], form: self.raw[GENDER_FORM] & (FORM | EXTRA) }
    }

    pub fn is_egg(&self) -> bool {
        self.raw[GENDER_FORM] & IS_EGG != 0
    }

    pub fn is_female(&self) -> bool {
        self.raw[GENDER_FORM] & FEMALE != 0
    }

    pub fn name(&self) -> String {
        decode(&self.nickname)
    }

    pub fn trainer_name(&self) -> String {
        decode(&self.trainer[..TRAINER])
    }

    pub fn level(&self) -> u8 {
        self.raw[LEVEL]
    }

    pub fn item(&self) -> u8 {
        self.raw[ITEM]
    }

    pub fn set_item(&mut self, item: u8) {
        self.raw[ITEM] = item;
    }

    pub fn moves(&self) -> [u8; 4] {
        self.raw[MOVES..MOVES + 4].try_into().unwrap()
    }

    pub fn is_shiny(&self) -> bool {
        self.raw[PERSONALITY] & SHINY != 0
    }

    pub fn set_shiny(&mut self, on: bool) {
        self.raw[PERSONALITY] = self.raw[PERSONALITY] & !SHINY | if on { SHINY } else { 0 };
    }

    pub fn nature(&self) -> u8 {
        self.raw[PERSONALITY] & NATURE
    }

    pub fn set_nature(&mut self, rom: &Rom, rules: Rules, n: u8) {
        self.raw[PERSONALITY] = self.raw[PERSONALITY] & !NATURE | n % 25;
        self.count(rom, rules);
    }

    /// 1, 2 or 3 (hidden).
    pub fn ability(&self) -> u8 {
        (self.raw[PERSONALITY] >> 5 & 3).max(1)
    }

    pub fn set_ability(&mut self, a: u8) {
        self.raw[PERSONALITY] = self.raw[PERSONALITY] & !0x60 | a.clamp(1, 3) << 5;
    }

    pub fn happiness(&self) -> u8 {
        self.raw[HAPPINESS]
    }

    pub fn set_happiness(&mut self, h: u8) {
        self.raw[HAPPINESS] = h;
    }

    pub fn dvs(&self) -> [u8; 6] {
        std::array::from_fn(|i| if i % 2 == 0 { self.raw[DVS + i / 2] >> 4 } else { self.raw[DVS + i / 2] & 15 })
    }

    pub fn set_perfect(&mut self, rom: &Rom, rules: Rules) {
        self.raw[DVS..DVS + 3].fill(0xff);
        self.count(rom, rules);
    }

    pub fn hp(&self) -> u16 {
        self.word(HP)
    }

    pub fn stat(&self, i: usize) -> u16 {
        self.word(STATS + i * 2)
    }

    pub fn status(&self) -> &'static str {
        let s = self.raw[STATUS];
        match s {
            _ if self.hp() == 0 => "FNT",
            0 => "",
            _ if s & 7 != 0 => "SLP",
            _ if s & 0x10 != 0 => "BRN",
            _ if s & 0x20 != 0 => "FRZ",
            _ if s & 0x40 != 0 => "PAR",
            _ => "PSN",
        }
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.raw[at], self.raw[at + 1]])
    }

    fn set_word(&mut self, at: usize, v: u16) {
        self.raw[at..at + 2].copy_from_slice(&v.to_be_bytes());
    }

    /// All six stats at its level.
    pub fn stats(&self, rom: &Rom, rules: Rules) -> [u16; 6] {
        let (base, dvs, level) = (rom.base(self.kind()).stats, self.dvs(), u32::from(self.level()));
        let trained = self.trainer[TRAINER];
        let nature = self.nature();
        std::array::from_fn(|i| {
            let dv = if rules.perfect_dvs || trained >> (7 - i) & 1 != 0 { 15 } else { u32::from(dvs[i]) };
            let ev = if rules.evs { u32::from(self.raw[EVS + i]) / 4 } else { 0 };
            let v = ((u32::from(base[i]) + dv) * 2 + 1 + ev) * level / 100 + if i == 0 { level + 10 } else { 5 };
            let v = v.min(999);
            let (up, down) = (nature / 5 + 1, nature % 5 + 1);
            let tenths = if i == 0 || !rules.natures || nature >= 25 || up == down {
                10
            } else if i as u8 == up {
                11
            } else if i as u8 == down {
                9
            } else {
                10
            };
            (v * tenths / 10) as u16
        })
    }

    /// Works the stats out again; what it had lost in HP stays lost.
    fn count(&mut self, rom: &Rom, rules: Rules) {
        let lost = self.stat(0).saturating_sub(self.hp());
        let stats = self.stats(rom, rules);
        for (i, &s) in stats.iter().enumerate() {
            self.set_word(STATS + i * 2, s);
        }
        let hp = if self.hp() == 0 && lost > 0 { 0 } else { stats[0].saturating_sub(lost).max(1) };
        self.set_word(HP, hp);
    }

    pub fn set_level(&mut self, rom: &Rom, rules: Rules, level: u8) {
        let level = level.clamp(1, 100);
        self.raw[LEVEL] = level;
        let exp = rom.experience(rom.base(self.kind()).growth, level).to_be_bytes();
        self.raw[EXP..EXP + 3].copy_from_slice(&exp[1..]);
        self.count(rom, rules);
    }

    /// Full HP and moves, no ailment. An egg stays as it is.
    pub fn heal(&mut self, rom: &Rom) {
        if self.is_egg() {
            return;
        }
        self.raw[STATUS..STATUS + 2].fill(0);
        self.set_word(HP, self.stat(0));
        for i in 0..4 {
            let base = rom.move_points(self.raw[MOVES + i]);
            let ups = self.raw[POINTS + i] >> 6;
            self.raw[POINTS + i] = ups << 6 | (base + ups * (base / 5).min(7)) & 0x3f;
        }
    }

    pub fn needs_healing(&self, rom: &Rom) -> bool {
        let mut healed = self.clone();
        healed.heal(rom);
        healed != *self
    }

    /// Makes sense, i.e. isn't something half written.
    pub fn is_sane(&self) -> bool {
        let n = self.kind().number();
        (1..=super::rom::NUM_SPECIES).contains(&n) && n != 0x100 && (1..=100).contains(&self.level()) && self.hp() <= self.stat(0)
    }
}

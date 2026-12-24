//! What the save editor and the Pokémon Center show comes out of the player's own cartridge: names, stats,
//! learnsets, letters, pictures. This mod holds none of it, only where to look, which is known for one
//! cartridge: Pokémon Polished Crystal 3.2.3 (addresses: the symbol file its authors publish).

use std::path::Path;

/// The cartridge's title, size and FNV-1a hash.
const TITLE: &[u8] = b"PKPCRYSTAL";
const SIZE: usize = 0x20_0000;
pub const HASH: u64 = include!("hash.in");

pub const NUM_SPECIES: usize = 0x123;
pub const EGG: usize = 0xff;
pub const NUM_ITEMS: usize = 0xfe;
pub const NUM_KEY_ITEMS: usize = 0x26;
pub const NUM_TMS: usize = 75;
pub const NUM_HMS: usize = 6;
const NUM_TM_HM: usize = NUM_TMS + NUM_HMS;
pub const NATURES: usize = 25;
/// The first mail; those carry a letter, so they are never handed out.
pub const FIRST_MAIL: u8 = 0xf5;
/// Base data of one species, in bytes.
const BASE: usize = 34;

/// Bits of the second personality byte, in the form a species is named by.
pub const FORM: u8 = 0x1f;
pub const EXTRA: u8 = 0x20;

#[derive(Clone, Copy)]
struct At(u8, u16);

impl At {
    const fn file(self) -> usize {
        if self.0 == 0 { self.1 as usize } else { self.0 as usize * 0x4000 + (self.1 as usize & 0x3fff) }
    }
}

const COSMETIC: At = At(0x00, 0x3e0c);
const VARIANT: At = At(0x00, 0x3e7c);
const ITEM_ATTRIBUTES: At = At(0x01, 0x7350);
const PALETTES: At = At(0x02, 0x6402);
const TM_MOVES: At = At(0x04, 0x539f);
const LEARNSETS: At = At(0x06, 0x46d1);
const FONT: At = At(0x08, 0x485a);
const FONT_REST: At = At(0x08, 0x64da);
const FRAMES: At = At(0x08, 0x6512);
const ITEM_NAMES: At = At(0x0e, 0x55e0);
const KEY_ITEM_NAMES: At = At(0x0e, 0x60f1);
const DEX_ORDER: At = At(0x10, 0x6273);
const BASE_DATA: At = At(0x11, 0x4b18);
const MOVE_NAMES: At = At(0x11, 0x77da);
const GROWTH: At = At(0x14, 0x50cf);
const NATURE_NAMES: At = At(0x14, 0x5441);
const MOVES: At = At(0x15, 0x4000);
const ABILITY_NAMES: At = At(0x21, 0x4616);
const MINIS: At = At(0x23, 0x6632);
const NAMES: At = At(0x36, 0x56df);
const LEVELS: At = At(0x3f, 0x6be0);
const PICS: At = At(0x48, 0x4000);
const PIC_SIZES: At = At(0x76, 0x4ec5);

/// The two-and-more-letter codes 0x0a.. of the game's text.
const PAIRS: [&str; 67] = [
    "ou", "th", "in", "t ", "er", "s ", "an", "on", "to ", "d ", "ea", "y ", "en", "or", "at", ", ", "ll", "I ", "ar", "it",
    "st", "ow", "ha", "a ", "om", "le", "of ", "se", "re", "to", "'s ", "Th", "is", "ra", "ch", "I'm ", "o ", "gh", "es", "wa",
    "e.", "oo", "ck", "r ", "l ", "be", "li", "ed", "us", "ti", " you", "ing ", "the ", "you", "ing", "is ", "the", "You ", "er ",
    "with", "batt", "for", "ve ", "ed ", "It's ", "that ", "e ",
];
pub const END: u8 = 0x53;
const MARKS: [(u8, char); 32] = [
    (0x7f, ' '), (0x9a, '('), (0x9b, ')'), (0x9c, '.'), (0x9d, ','), (0x9e, '?'), (0x9f, '!'), (0xbc, '-'), (0xbd, ':'),
    (0xbe, '♂'), (0xbf, '♀'), (0xc0, '\''), (0xc8, 'é'), (0xc9, 'É'), (0xd8, '&'), (0xd9, '♪'), (0xda, '♥'), (0xdb, '×'), (0xdc, '/'),
    (0xdd, '%'), (0xde, '+'), (0xea, '$'), (0xeb, '…'), (0xec, '★'), (0xed, '▼'), (0xee, '▲'), (0xef, '◀'), (0xf0, '▶'), (0xf1, '▷'),
    (0xf2, '↑'), (0xf3, '↓'), (0xd6, '№'),
];


/// Game text to ordinary text.
pub fn decode(bytes: &[u8]) -> String {
    let mut s = String::new();
    for &b in bytes {
        match b {
            END => break,
            0x0a..=0x4c => s.push_str(PAIRS[b as usize - 0x0a]),
            0x80..=0x99 => s.push((b'A' + b - 0x80) as char),
            0xa0..=0xb9 => s.push((b'a' + b - 0xa0) as char),
            0xe0..=0xe9 => s.push((b'0' + b - 0xe0) as char),
            0xc1..=0xc7 => {
                s.push('\'');
                s.push(b"dlmrstv"[b as usize - 0xc1] as char);
            }
            _ => s.push(MARKS.iter().find(|m| m.0 == b).map_or('?', |m| m.1)),
        }
    }
    s
}

/// One character as the game writes it; what it can't write is a '?'.
pub fn code(c: char) -> u8 {
    match c {
        'A'..='Z' => 0x80 + (c as u8 - b'A'),
        'a'..='z' => 0xa0 + (c as u8 - b'a'),
        '0'..='9' => 0xe0 + (c as u8 - b'0'),
        _ => MARKS.iter().find(|m| m.1 == c).map_or(0x9e, |m| m.0),
    }
}

/// A name as the game stores it: `size` bytes, ended and filled up with end marks.
pub fn encode(name: &str, size: usize) -> Vec<u8> {
    let mut v: Vec<u8> = name.chars().take(size - 1).map(code).collect();
    v.resize(size, END);
    v
}

/// A species with its form: the species byte, and the form bits with the bit for species past 255.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Kind {
    pub species: u8,
    pub form: u8,
}

impl Kind {
    /// The plain form of species number `n` (1 to `NUM_SPECIES`).
    pub fn plain(n: usize) -> Self {
        Self { species: n as u8, form: if n > 0xff { EXTRA | 1 } else { 1 } }
    }

    pub fn with(n: usize, form: u8) -> Self {
        Self { species: n as u8, form: if n > 0xff { EXTRA | form } else { form } }
    }

    pub fn number(self) -> usize {
        usize::from(self.species) | if self.form & EXTRA != 0 { 0x100 } else { 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pocket {
    Items,
    Medicine,
    Balls,
    Berries,
}

/// The stats' order everywhere: HP, attack, defence, speed, special attack, special defence.
pub struct Base {
    pub stats: [u8; 6],
    /// Of 8, how many are female; 15 = neither.
    pub female: u8,
    pub abilities: [u8; 3],
    pub growth: u8,
}

/// A picture: square, 4 shades per pixel (0 = background), with its two middle colours.
pub struct Picture {
    pub side: usize,
    pub shades: Vec<u8>,
    pub colours: [[u8; 3]; 2],
}

pub struct Rom {
    bytes: Vec<u8>,
    items: Vec<String>,
    key_items: Vec<String>,
    moves: Vec<String>,
}

pub fn hash(rom: &[u8]) -> u64 {
    rom.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

impl Rom {
    /// The cartridge file, if it is the one this knows.
    pub fn read(path: &Path) -> Option<Self> {
        if std::fs::metadata(path).ok()?.len() != SIZE as u64 {
            return None;
        }
        Self::new(std::fs::read(path).ok()?)
    }

    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() != SIZE || bytes.get(0x134..0x134 + TITLE.len()) != Some(TITLE) || hash(&bytes) != HASH {
            return None;
        }
        let mut rom = Self { bytes, items: Vec::new(), key_items: Vec::new(), moves: Vec::new() };
        rom.items = rom.list(ITEM_NAMES, NUM_ITEMS + 1);
        rom.key_items = rom.list(KEY_ITEM_NAMES, NUM_KEY_ITEMS + 1);
        rom.moves = rom.list(MOVE_NAMES, 0xfe);
        Some(rom)
    }

    /// Names one after another, each ended by the end mark.
    fn list(&self, at: At, n: usize) -> Vec<String> {
        self.bytes[at.file()..].split(|&b| b == END).take(n).map(decode).collect()
    }

    fn word(&self, file: usize) -> u16 {
        u16::from_le_bytes([self.bytes[file], self.bytes[file + 1]])
    }

    /// A species' place in the tables that `forms` numbers: the plain ones first, then the forms.
    fn place(&self, kind: Kind, forms: At) -> usize {
        let want = kind.form & (FORM | EXTRA);
        for (i, e) in self.bytes[forms.file()..].chunks_exact(2).enumerate() {
            if e[0] == 0 {
                break;
            }
            // A form of 0 in the table stands for any.
            if e[0] == kind.species && (e[1] == want || (e[1] ^ want <= FORM && e[1] & FORM == 0)) {
                return NUM_SPECIES + i;
            }
        }
        kind.number() - 1
    }

    /// The bit of this kind in the Pokédex.
    pub fn dex(&self, kind: Kind) -> usize {
        self.place(kind, COSMETIC)
    }

    /// Every kind there is a table entry of its own for, in the Pokédex's order, regional and other forms after
    /// the plain one.
    pub fn kinds(&self) -> Vec<Kind> {
        let mut forms: Vec<Kind> = Vec::new();
        for e in self.bytes[VARIANT.file()..].chunks_exact(2).take_while(|e| e[0] != 0) {
            forms.push(Kind { species: e[0], form: if e[1] & FORM == 0 { e[1] | 1 } else { e[1] } });
        }
        let mut out = Vec::new();
        for e in self.bytes[DEX_ORDER.file()..].chunks_exact(2).take(NUM_SPECIES) {
            let n = usize::from(e[0]) | if e[1] & EXTRA != 0 { 0x100 } else { 0 };
            if n == 0 || n == EGG || n == 0x100 || n > NUM_SPECIES || out.contains(&Kind::plain(n)) {
                continue;
            }
            out.push(Kind::plain(n));
            out.extend(forms.iter().filter(|f| f.number() == n));
        }
        out
    }

    pub fn name(&self, kind: Kind) -> String {
        let at = NAMES.file() + kind.number() * 10;
        decode(&self.bytes[at..at + 10])
    }

    /// What sets a form apart, if anything.
    pub fn form_name(&self, kind: Kind) -> &'static str {
        let own = self.place(kind, VARIANT) >= NUM_SPECIES;
        match (kind.number(), kind.form & FORM) {
            (130, 21) => "Red",
            (150, 2) => "Armored",
            (0x120, 2) => "3-Segment",
            (0x11d, 2) => "Bloodmoon",
            (128, 2) => "Fire",
            (128, 3) => "Water",
            _ if !own => "",
            (_, 2) => "Alolan",
            (_, 3) => "Galarian",
            (_, 4) => "Hisuian",
            (_, 5) => "Paldean",
            _ => "",
        }
    }

    pub fn base(&self, kind: Kind) -> Base {
        let at = BASE_DATA.file() + self.place(kind, VARIANT) * BASE;
        let b = &self.bytes[at..at + BASE];
        Base { stats: b[..6].try_into().unwrap(), female: b[12] >> 4, abilities: b[13..16].try_into().unwrap(), growth: b[16] }
    }

    /// Experience at a level.
    pub fn experience(&self, growth: u8, level: u8) -> u32 {
        if level <= 1 {
            return 0;
        }
        let at = GROWTH.file() + usize::from(growth & 3) * 4;
        let g = &self.bytes[at..at + 4];
        let n = i64::from(level);
        let square = i64::from(g[1] & 0x7f) * if g[1] & 0x80 != 0 { -1 } else { 1 };
        let e = i64::from(g[0] >> 4) * n * n * n / i64::from(g[0] & 15).max(1) + square * n * n + i64::from(g[2]) * n - i64::from(g[3]);
        e.clamp(0, 0xff_ffff) as u32
    }

    /// The levels at which this kind is seen (its earlier stage has evolved, it hasn't yet); None for the
    /// legendary ones and others that aren't traded.
    pub fn levels(&self, kind: Kind) -> Option<(u8, u8)> {
        let at = LEVELS.file() + (kind.number() - 1) * 2;
        let (low, high) = (self.bytes[at], self.bytes[at + 1]);
        (high <= 100).then_some((low, high))
    }

    /// The moves it knows by itself at a level: the last four it learned.
    pub fn moves_at(&self, kind: Kind, level: u8) -> [u8; 4] {
        let mut know: Vec<u8> = Vec::new();
        for (at, m) in self.learnset(kind) {
            if at > level {
                break;
            }
            if !know.contains(&m) {
                if know.len() == 4 {
                    know.remove(0);
                }
                know.push(m);
            }
        }
        std::array::from_fn(|i| know.get(i).copied().unwrap_or(0))
    }

    pub fn learnset(&self, kind: Kind) -> Vec<(u8, u8)> {
        let pointer = self.word(LEARNSETS.file() + self.place(kind, VARIANT) * 2);
        let list = &self.bytes[At(LEARNSETS.0, pointer).file()..];
        // The evolutions come first, ended by a -1.
        let start = list.iter().position(|&b| b == 0xff).map_or(0, |i| i + 1);
        list[start..].chunks_exact(2).take_while(|e| (1..=100).contains(&e[0])).map(|e| (e[0], e[1])).collect()
    }

    pub fn move_name(&self, id: u8) -> &str {
        self.moves.get(usize::from(id).wrapping_sub(1)).map_or("-", String::as_str)
    }

    /// How often a move can be used.
    pub fn move_points(&self, id: u8) -> u8 {
        if id == 0 { 0 } else { self.bytes[MOVES.file() + (usize::from(id) - 1) * 8 + 5] }
    }

    /// The move a TM (0 to 74) or HM (75 to 80) teaches.
    pub fn machine(&self, i: usize) -> u8 {
        self.bytes[TM_MOVES.file() + i.min(NUM_TM_HM - 1)]
    }

    pub fn item_name(&self, id: u8) -> &str {
        self.items.get(usize::from(id)).map_or("?", String::as_str)
    }

    pub fn key_item_name(&self, id: u8) -> &str {
        self.key_items.get(usize::from(id)).map_or("?", String::as_str)
    }

    pub fn pocket(&self, id: u8) -> Option<Pocket> {
        match self.bytes[ITEM_ATTRIBUTES.file() + usize::from(id) * 6 + 4] {
            1 => Some(Pocket::Items),
            2 => Some(Pocket::Medicine),
            3 => Some(Pocket::Balls),
            5 => Some(Pocket::Berries),
            _ => None,
        }
    }

    /// A name found through a table of one-byte distances.
    fn near(&self, table: At, i: usize) -> String {
        let at = table.file() + i;
        decode(&self.bytes[at + usize::from(self.bytes[at])..][..16])
    }

    pub fn nature_name(&self, n: u8) -> String {
        self.near(NATURE_NAMES, usize::from(n))
    }

    pub fn ability_name(&self, a: u8) -> String {
        let pointer = self.word(ABILITY_NAMES.file() + usize::from(a) * 2);
        decode(&self.bytes[At(ABILITY_NAMES.0, pointer).file()..][..16])
    }

    /// The 8 rows of a character of the game's font (or of a text box's frame, 0xf8 to 0xff).
    pub fn glyph(&self, code: u8, frame: usize) -> [u8; 8] {
        let at = match code {
            0x80..=0xf1 => FONT.file() + usize::from(code - 0x80) * 8,
            0xf2..=0xf7 => FONT_REST.file() + usize::from(code - 0xf2) * 8,
            0xf8.. => FRAMES.file() + frame * 64 + usize::from(code - 0xf8) * 8,
            _ => return [0; 8],
        };
        self.bytes[at..at + 8].try_into().unwrap()
    }

    fn colours(&self, kind: Kind, shiny: bool) -> [[u8; 3]; 2] {
        let at = PALETTES.file() + (self.place(kind, VARIANT) + 1) * 8 + if shiny { 4 } else { 0 };
        std::array::from_fn(|i| {
            let c = self.word(at + i * 2);
            std::array::from_fn(|k| ((c >> (5 * k) & 31) * 255 / 31) as u8)
        })
    }

    /// Its picture from the front.
    pub fn picture(&self, kind: Kind, shiny: bool) -> Picture {
        let place = self.place(kind, COSMETIC);
        let at = PICS.file() + place * 7;
        let sizes = self.bytes[PIC_SIZES.file() + place / 2];
        let side = usize::from(if place % 2 == 0 { sizes >> 4 } else { sizes & 15 }).clamp(5, 7);
        let data = unpack(&self.bytes[At(self.bytes[at], self.word(at + 1)).file()..], side * side * 16);
        let mut shades = vec![0; side * 8 * side * 8];
        // The tiles run down the columns.
        for (t, tile) in data.chunks_exact(16).take(side * side).enumerate() {
            put_tile(&mut shades, side * 8, t / side * 8, t % side * 8, tile);
        }
        Picture { side: side * 8, shades, colours: self.colours(kind, shiny) }
    }

    /// Its small picture of 16x16 for lists, in one of two poses.
    pub fn mini(&self, kind: Kind, shiny: bool, pose: usize) -> Picture {
        let at = MINIS.file() + self.place(kind, COSMETIC) * 7;
        let data = unpack(&self.bytes[At(self.bytes[at], self.word(at + 1)).file()..], 128);
        let mut shades = vec![0; 256];
        for (t, tile) in data.chunks_exact(16).skip(pose % 2 * 4).take(4).enumerate() {
            put_tile(&mut shades, 16, t % 2 * 8, t / 2 * 8, tile);
        }
        Picture { side: 16, shades, colours: self.colours(kind, shiny) }
    }
}

fn put_tile(shades: &mut [u8], width: usize, x: usize, y: usize, tile: &[u8]) {
    for (row, b) in tile.chunks_exact(2).enumerate() {
        for i in 0..8 {
            shades[(y + row) * width + x + i] = (b[0] >> (7 - i) & 1) | (b[1] >> (7 - i) & 1) << 1;
        }
    }
}

/// The game's compression; stops at its end mark or when `most` bytes are out.
fn unpack(from: &[u8], most: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(most + 0x400);
    let mut input = from.iter().copied();
    let mut next = || input.next().unwrap_or(0xff);
    while out.len() < most {
        let b = next();
        if b == 0xff {
            break;
        }
        let (what, count) = if b >> 5 == 7 {
            (b >> 2 & 7, (usize::from(b & 3) << 8 | usize::from(next())) + 1)
        } else {
            (b >> 5, usize::from(b & 31) + 1)
        };
        match what {
            0 => out.extend((0..count).map(|_| next())),
            1 => {
                // The byte itself comes on top of the count, and below so does the pair.
                let v = next();
                out.extend(std::iter::repeat_n(v, count + 1));
            }
            2 => {
                let two = [next(), next()];
                out.extend((0..count + 2).map(|i| two[i % 2]));
            }
            3 => out.extend(std::iter::repeat_n(0, count)),
            _ => {
                let v = next();
                let start = if v & 0x80 != 0 {
                    out.len().wrapping_sub(usize::from(v & 0x7f) + 1)
                } else {
                    usize::from(v) << 8 | usize::from(next())
                };
                for i in 0..count {
                    let at = if what == 6 { start.wrapping_sub(i) } else { start.wrapping_add(i) };
                    let v = out.get(at).copied().unwrap_or(0);
                    out.push(if what == 5 { v.reverse_bits() } else { v });
                }
            }
        }
    }
    out.resize(most, 0);
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The cartridge named by DG_PK_ROM; the tests that need it pass without it.
    pub fn cartridge_file() -> Option<std::path::PathBuf> {
        std::env::var_os("DG_PK_ROM").map(Into::into)
    }

    pub fn cartridge() -> Option<Rom> {
        Rom::read(&cartridge_file()?)
    }

    #[test]
    fn text_goes_both_ways() {
        assert_eq!(decode(&encode("Farfetch'd ♀ 9", 16)), "Farfetch'd ♀ 9");
        assert_eq!(decode(&[0x92, 0xb4, 0xaf, 0x44, 0x91, 0x13, END, 0x80]), "Super Rd ");
        assert_eq!(encode("Longer than it", 8).len(), 8);
        assert_eq!(encode("Longer than it", 8)[7], END);
    }

    #[test]
    fn packed_data_unpacks() {
        // 3 literals, 4 times 9, 5 zeros, a copy of the first 3, the last 2 backwards, 7 and 8 in turns.
        let packed = [0x02, 1, 2, 3, 0x22, 9, 0x64, 0x82, 0, 0, 0xc1, 0x80, 0x40, 7, 8, 0xff];
        assert_eq!(unpack(&packed, 20), [1, 2, 3, 9, 9, 9, 9, 0, 0, 0, 0, 0, 1, 2, 3, 3, 2, 7, 8, 7]);
    }

    #[test]
    fn the_cartridge_reads_right() {
        let Some(rom) = cartridge() else { return };
        let k = Kind::plain;
        assert_eq!((rom.name(k(1)).as_str(), rom.name(k(0x101)).as_str(), rom.name(k(0x123)).as_str()), ("Bulbasaur", "Mismagius", "Annihilape"));
        assert_eq!(rom.base(k(1)).stats, [45, 49, 49, 45, 65, 65]);
        assert_eq!((rom.item_name(1), rom.item_name(0x30), rom.pocket(0x30)), ("Poké Ball", "Rare Candy", Some(Pocket::Medicine)));
        assert_eq!((rom.key_item_name(1), rom.key_item_name(0x26)), ("Bicycle", "Catch Charm"));
        assert_eq!((rom.nature_name(0).as_str(), rom.nature_name(24).as_str()), ("Hardy", "Quirky"));
        assert_eq!(rom.levels(k(2)), Some((16, 31)));
        assert_eq!(rom.levels(k(0x96)), None);
        assert_eq!(rom.moves_at(k(1), 9).map(|m| rom.move_name(m).to_owned()), ["Tackle", "Growl", "Leech Seed", "Vine Whip"]);
        assert_eq!(rom.experience(0, 100), 1_000_000);
        assert_eq!(rom.experience(1, 100), 1_059_860);
        let vulpix = Kind { species: 0x25, form: 2 };
        assert_eq!((rom.name(vulpix).as_str(), rom.form_name(vulpix)), ("Vulpix", "Alolan"));
        assert_ne!(rom.learnset(vulpix), rom.learnset(k(0x25)));
        let all = rom.kinds();
        assert!(all.len() > 320 && all.contains(&vulpix) && !all.contains(&k(EGG)), "{}", all.len());
        for &kind in &all {
            assert!(!rom.learnset(kind).is_empty() && rom.picture(kind, false).shades.iter().any(|&s| s != 0), "{kind:?}");
            assert!(rom.base(kind).stats.iter().all(|&s| s > 0) && rom.base(kind).growth < 4, "{kind:?}");
        }
        println!("{} kinds, machine 1 teaches {}, ability {}", all.len(), rom.move_name(rom.machine(0)), rom.ability_name(rom.base(k(1)).abilities[0]));
    }
}

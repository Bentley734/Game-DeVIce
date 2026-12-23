//! What the Pokémon Center trades: a board with a few posts a day, in the manner of the trades people offer in
//! the games (this for that, a nickname, a held item, good values), and the Wonder Trade: one of yours for one
//! nobody knows before. Both hand over a Pokémon of the level of the one given away.

use super::mon::{Mon, Plan, Rules};
use super::rom::{Kind, NATURES, Rom};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Common,
    Uncommon,
    Rare,
    VeryRare,
}

pub const TIERS: [Tier; 4] = [Tier::Common, Tier::Uncommon, Tier::Rare, Tier::VeryRare];
/// How many of 100 trades are of each tier.
pub const CHANCE: [u32; 4] = [60, 27, 10, 3];
pub const NAMES: [&str; 4] = ["Common", "Uncommon", "Rare", "Very rare"];
/// Posts on the board, and Wonder Trades, per day.
pub const POSTS: usize = 5;
pub const WONDERS: u32 = 5;

pub struct Post {
    pub tier: Tier,
    pub who: &'static str,
    /// Species number.
    pub wants: usize,
    pub gives: Kind,
    pub nickname: &'static str,
    pub ball: u8,
    pub item: u8,
    pub nature: u8,
    pub says: &'static str,
}

const ALOLAN: u8 = 2;
const GALARIAN: u8 = 3;
const HISUIAN: u8 = 4;
const PALDEAN: u8 = 5;

#[allow(clippy::too_many_arguments)]
const fn post(
    tier: Tier, who: &'static str, wants: usize, gives: (usize, u8), nickname: &'static str, ball: u8, item: u8, nature: u8, says: &'static str,
) -> Post {
    let form = if gives.0 > 0xff { gives.1 | 0x20 } else { gives.1 };
    Post { tier, who, wants, gives: Kind { species: gives.0 as u8, form }, nickname, ball, item, nature, says }
}

use Tier::{Common, Rare, Uncommon, VeryRare};

/// Everything that can turn up on the board: (tier, trader, wanted, given, nickname, ball, item, nature, words).
#[rustfmt::skip]
pub const BOARD: [Post; 44] = [
    post(Common, "Cal", 19, (23, 1), "Noodle", 7, 0x7c, 3, "It followed my drone home. Paranoid little guy."),
    post(Common, "Deb", 163, (52, 1), "Pennies", 18, 0x8f, 13, "Found it asleep on the ATM."),
    post(Common, "Manny", 16, (21, 1), "Beaker", 10, 0x7b, 13, "Mean bird. Great alarm clock."),
    post(Common, "Gators", 60, (54, 1), "Migraine", 17, 0x83, 15, "Hangs out by the canal. Has a headache."),
    post(Common, "Jorge", 74, (27, 1), "Dunes", 15, 0x7d, 3, "Straight off the beach at Ocean."),
    post(Common, "Trudy", 43, (69, 1), "Chomp", 9, 0x84, 2, "Ate my begonias. Yours now."),
    post(Common, "Hector", 10, (13, 1), "Stabby", 15, 0x47, 13, "Don't sit on it."),
    post(Common, "Wyman", 161, (167, 1), "Webster", 21, 0x47, 3, "Kept the bugs out of the trailer."),
    post(Common, "Luz", 187, (191, 1), "Solecito", 9, 0x84, 15, "Needs more sun than Port Gellhorn has."),
    post(Common, "Skeet", 129, (118, 1), "Bycatch", 7, 0x83, 3, "Caught it off the bridge, no licence."),
    post(Common, "Ray", 41, (100, 1), "Fuse", 14, 0x85, 10, "Do NOT shake the ball."),
    post(Common, "Nonna", 194, (183, 1), "Bubbles", 19, 0x47, 3, "She washes the dishes."),
    post(Common, "Petey", 98, (72, 1), "Sting", 16, 0x83, 20, "Swim at your own risk."),
    post(Common, "Ines", 165, (48, 1), "Lentes", 21, 0x7f, 10, "Stares at every street light."),
    post(Common, "Dwayne", 50, (46, 1), "Shroomie", 9, 0x47, 23, "Not what it sounds like."),
    post(Common, "Marta", 209, (52, ALOLAN), "Princesa", 18, 0x89, 13, "Only drinks sparkling water."),

    post(Uncommon, "Raul", 66, (63, 1), "Getaway", 20, 0x86, 10, "The plan needs muscle. I have brains."),
    post(Uncommon, "Boobie", 88, (92, 1), "VIP", 18, 0x80, 10, "Best bouncer the club ever had."),
    post(Uncommon, "DreQuan", 39, (179, 1), "Subwoofr", 12, 0x85, 15, "Feel that bass? That's the wool."),
    post(Uncommon, "Roxy", 37, (77, 1), "Glowup", 12, 0x82, 13, "She's a star. Needs a bigger stage."),
    post(Uncommon, "BaeLuxe", 52, (35, 1), "Dimez", 12, 0x8a, 20, "Real cute. Real loud."),
    post(Uncommon, "Brian", 118, (90, 1), "Bilge", 17, 0x87, 8, "Scraped it off my boat."),
    post(Uncommon, "Lori", 96, (102, 1), "Omelette", 9, 0x84, 15, "Six for the price of one."),
    post(Uncommon, "Tisha", 48, (193, 1), "Drone", 10, 0x7f, 10, "Fast. Films everything."),
    post(Uncommon, "Marlow", 55, (207, 1), "Swampy", 21, 0x7d, 13, "Glides over the Grassrivers at night."),
    post(Uncommon, "Otis", 27, (104, 1), "Lonely", 11, 0xba, 3, "Quiet kid. Be nice to him."),
    post(Uncommon, "Keisha", 58, (228, 1), "Siren", 21, 0x89, 10, "Howls whenever the cops drive by."),
    post(Uncommon, "Ernie", 218, (27, ALOLAN), "Freezer", 11, 0x87, 3, "Lives in my bait freezer."),
    post(Uncommon, "Vince", 69, (88, ALOLAN), "Neon", 18, 0x7c, 3, "Same colours as the strip."),
    post(Uncommon, "Abuela", 60, (194, PALDEAN), "Lodo", 7, 0x47, 23, "Tracks mud all over my kitchen."),

    post(Rare, "Lucia", 57, (107, 1), "Leonida", 6, 0x7a, 13, "Taught her everything she knows."),
    post(Rare, "Jason", 95, (123, 1), "Machete", 10, 0x7f, 13, "From the Keys. Handle with care."),
    post(Rare, "Phil", 81, (125, 1), "Amped", 20, 0x85, 13, "Blew every fuse in the shop."),
    post(Rare, "Ronnie", 58, (126, 1), "Tailpipe", 20, 0x82, 10, "Runs hot. Like my truck."),
    post(Rare, "Stef", 128, (241, 1), "Cafecito", 19, 0x94, 8, "Best milk in Vice City."),
    post(Rare, "Coach", 111, (128, 1), "Offside", 11, 0x79, 13, "Cut from the team. Too rough."),
    post(Rare, "Birdie", 203, (175, 1), "Lucky", 19, 0x95, 20, "Won me forty bucks on a scratcher."),
    post(Rare, "Hank", 129, (131, 1), "Ferry", 17, 0x83, 15, "Took me to Key Lento and back."),
    post(Rare, "Yuki", 39, (37, ALOLAN), "Snowcone", 19, 0x87, 10, "Hates the heat here. Poor thing."),
    post(Rare, "Dex", 77, (77, GALARIAN), "Unicorn", 22, 0x86, 10, "I swear I was sober."),

    post(VeryRare, "Glenn", 117, (147, 1), "Nessie", 22, 0x88, 3, "They'll never believe me about the lake."),
    post(VeryRare, "Opal", 95, (246, 1), "Bigfoot", 21, 0x7e, 3, "Filmed it. Nobody clicks."),
    post(VeryRare, "Chip", 82, (137, 1), "Jailbreak", 23, 0xa4, 15, "Don't ask where the file came from."),
    post(VeryRare, "Walt", 59, (58, HISUIAN), "Old Timer", 22, 0x82, 3, "Been in the family for ages."),
];

/// The Wonder Trade's lists: species by tier, each with everything it evolves into or from.
#[rustfmt::skip]
const SPECIES: [&[usize]; 4] = [
    &[
        10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 41, 42, 169, 43, 44, 45, 182, 46, 47,
        48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 0x123, 60, 61, 62, 186, 69, 70, 71, 72, 73, 74, 75, 76, 79, 80, 199, 84, 85, 98, 99,
        100, 101, 118, 119, 161, 162, 163, 164, 165, 166, 167, 168, 187, 188, 189, 191, 192, 194, 195, 0xfc, 183, 184, 209, 210,
        218, 219, 220, 221, 0x114, 223, 224,
    ],
    &[
        172, 25, 26, 173, 35, 36, 37, 38, 174, 39, 40, 58, 59, 63, 64, 65, 66, 67, 68, 77, 78, 81, 82, 0x109, 86, 87, 88, 89, 90, 91,
        92, 93, 94, 95, 208, 96, 97, 102, 103, 104, 105, 109, 110, 111, 112, 0x10b, 114, 0x10c, 116, 117, 230, 120, 121, 129, 130,
        170, 171, 177, 178, 179, 180, 181, 0x103, 185, 190, 0xfe, 193, 0x110, 198, 0x102, 200, 0x101, 0xfd, 202, 203, 0x121, 204, 205,
        206, 0x120, 207, 0x113, 211, 0x11f, 216, 217, 0x11d, 222, 225, 228, 229, 231, 232, 234, 0x11b, 235,
    ],
    &[
        83, 0x104, 122, 108, 0x10a, 0x105, 113, 242, 115, 123, 212, 238, 124, 239, 125, 0x10d, 240, 126, 0x10e, 127, 128, 131, 132,
        133, 134, 135, 136, 196, 197, 0x111, 0x112, 0x116, 0x106, 143, 175, 176, 0x10f, 213, 214, 215, 0x108, 0x107, 226, 227, 236,
        106, 107, 237, 241,
    ],
    &[
        1, 2, 3, 4, 5, 6, 7, 8, 9, 137, 233, 0x115, 138, 139, 140, 141, 142, 147, 148, 149, 152, 153, 154, 155, 156, 157, 158, 159, 160,
        246, 247, 248,
    ],
];
/// Regional forms that come instead of the plain one, now and then.
const FORMS: [(usize, u8); 15] = [
    (19, ALOLAN), (27, ALOLAN), (37, ALOLAN), (50, ALOLAN), (52, ALOLAN), (52, GALARIAN), (58, HISUIAN), (74, ALOLAN), (77, GALARIAN),
    (79, GALARIAN), (83, GALARIAN), (88, ALOLAN), (100, HISUIAN), (211, HISUIAN), (194, PALDEAN),
];

/// Who a Pokémon out of the Wonder Trade comes from.
const PEOPLE: [&str; 40] = [
    "Jason", "Lucia", "Cal", "Raul", "Brian", "Boobie", "DreQuan", "BaeLuxe", "Roxy", "Lori", "Tisha", "Marlow", "Otis", "Keisha", "Ernie",
    "Vince", "Phil", "Ronnie", "Stef", "Coach", "Birdie", "Hank", "Yuki", "Dex", "Glenn", "Opal", "Chip", "Walt", "Deb", "Manny", "Jorge",
    "Trudy", "Hector", "Wyman", "Luz", "Skeet", "Ray", "Nonna", "Petey", "Ines",
];

/// Random numbers that come out the same for the same seed: a day's trades can't be rolled again.
pub struct Luck(u64);

impl Luck {
    pub fn new(seed: u64, day: i64, what: u64) -> Self {
        let mut l = Self(seed ^ (day as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ what.wrapping_mul(0xd6e8_feb8_6659_fd93));
        l.next();
        l
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }

    /// 0 to `n` - 1.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn tier(&mut self) -> usize {
        let mut roll = self.below(100) as u32;
        CHANCE.iter().position(|&c| if roll < c { true } else { roll -= c; false }).unwrap_or(0)
    }
}

/// The posts on the board on a day, as places in `BOARD`.
pub fn board(seed: u64, day: i64) -> Vec<usize> {
    let mut luck = Luck::new(seed, day, 1);
    let mut out: Vec<usize> = Vec::new();
    while out.len() < POSTS {
        let tier = TIERS[luck.tier()];
        let free: Vec<usize> = (0..BOARD.len()).filter(|i| BOARD[*i].tier == tier && !out.contains(i)).collect();
        if !free.is_empty() {
            out.push(free[luck.below(free.len())]);
        }
    }
    out.sort_by_key(|&i| BOARD[i].tier as usize);
    out
}

/// What the poster hands over for one of this level.
pub fn from_post(rom: &Rom, rules: Rules, post: &Post, level: u8, luck: &mut Luck) -> Mon {
    let plan = Plan {
        kind: post.gives,
        level,
        item: post.item,
        nickname: Some(post.nickname.into()),
        trainer: post.who.into(),
        id: luck.next() as u16,
        // As good as in the games' own trades.
        dvs: [0xee; 3],
        nature: post.nature,
        ability: 3,
        shiny: false,
        female: luck.below(2) == 1,
        ball: post.ball,
        happiness: 70,
    };
    Mon::new(rom, rules, &plan)
}

/// The Wonder Trade: the kinds of one tier seen at a level.
fn choices(rom: &Rom, tier: usize, level: u8, not: usize) -> Vec<usize> {
    let fits = |n: usize| rom.levels(Kind::plain(n)).is_some_and(|(low, high)| (low..=high).contains(&level));
    SPECIES[tier].iter().copied().filter(|&n| n != not && fits(n)).collect()
}

/// One nobody knows before, for one of yours.
pub fn wonder(rom: &Rom, rules: Rules, given: &Mon, luck: &mut Luck) -> (Mon, Tier) {
    let level = given.level();
    let rolled = luck.tier();
    let not = given.kind().number();
    // A tier with nothing at this level hands on to the one below.
    let tier = (0..=rolled).rev().find(|&t| !choices(rom, t, level, not).is_empty()).unwrap_or(0);
    let list = choices(rom, tier, level, not);
    let n = list.get(luck.below(list.len())).copied().unwrap_or(19);
    let form = FORMS.iter().find(|f| f.0 == n).filter(|_| luck.below(6) == 0).map_or(1, |f| f.1);
    let item = match luck.below(100) {
        // Berries, and now and then something good.
        0..25 => [0x44, 0x47, 0x46, 0x43][luck.below(4)],
        25..28 => [0x30, 0x94, 0x93, 0xa4][luck.below(4)],
        _ => 0,
    };
    let ball = if luck.below(3) == 0 { [2, 3, 6, 7, 8, 9, 10, 11, 12, 15, 16, 18, 19, 20, 21, 23][luck.below(16)] } else { 1 };
    let bits = luck.next();
    let plan = Plan {
        kind: Kind::with(n, form),
        level,
        item,
        nickname: None,
        trainer: PEOPLE[luck.below(PEOPLE.len())].into(),
        id: (bits >> 40) as u16,
        dvs: [bits as u8, (bits >> 8) as u8, (bits >> 16) as u8],
        nature: luck.below(NATURES) as u8,
        ability: 1 + luck.below(3) as u8,
        shiny: luck.below(1024) == 0,
        female: {
            // Of 8, as many as the species has.
            let of = usize::from(rom.base(Kind::with(n, form)).female);
            luck.below(8) < of
        },
        ball,
        happiness: 70,
    };
    (Mon::new(rom, rules, &plan), TIERS[tier])
}

#[cfg(test)]
mod tests {
    use super::super::game::tests::plan;
    use super::super::rom::tests::cartridge;
    use super::super::rom::{NUM_SPECIES, code};
    use super::*;

    #[test]
    fn posts_fit_the_games_fields() {
        for p in &BOARD {
            assert!(p.who.chars().count() <= 7 && p.nickname.chars().count() <= 10, "{}", p.nickname);
            let ok = |s: &str| s.chars().all(|c| c == '?' || code(c) != code('?'));
            assert!(ok(p.who) && ok(p.nickname) && ok(p.says), "{}", p.says);
            assert!((1..=NUM_SPECIES).contains(&p.wants) && p.wants != p.gives.number() || p.gives.form > 1, "{}", p.who);
            assert!((1..=0x18).contains(&p.ball) && p.nature < 25);
        }
        assert!(PEOPLE.iter().all(|n| n.len() <= 7));
    }

    #[test]
    fn a_days_board_stays_and_the_next_differs() {
        assert_eq!(board(7, 100), board(7, 100));
        assert_ne!(board(7, 100), board(7, 101));
        let mut seen = [0; 4];
        for day in 0..4000 {
            let b = board(99, day);
            assert_eq!(b.len(), POSTS);
            b.iter().for_each(|&i| seen[BOARD[i].tier as usize] += 1);
        }
        let share: Vec<u32> = seen.iter().map(|n| (n * 100 + 10_000) / 20_000).collect();
        assert_eq!(share.iter().sum::<u32>() / 99, 1);
        assert!(share.iter().zip(CHANCE).all(|(a, b)| a.abs_diff(b) <= 2), "{share:?}");
    }

    #[test]
    fn wonder_trades_are_sound() {
        let Some(rom) = cartridge() else { return };
        let rules = Rules { natures: true, perfect_dvs: false, evs: true };
        let mut seen = [0u32; 4];
        for level in 1..=100 {
            for i in 0..200 {
                let given = Mon::new(&rom, rules, &plan(Kind::plain(19), level));
                let (m, tier) = wonder(&rom, rules, &given, &mut Luck::new(3, i64::from(level), i));
                let (low, high) = rom.levels(m.kind()).unwrap();
                assert!((low..=high).contains(&level) && m.level() == level && m.is_sane() && m.moves()[0] != 0, "{:?} at {level}", m.kind());
                assert_ne!(m.kind().number(), 19);
                seen[tier as usize] += 1;
            }
        }
        println!("tiers seen: {seen:?} of 20000");
        assert!(seen[3] > 200 && seen[3] < 800);
    }

    #[test]
    fn the_board_reads_well() {
        let Some(rom) = cartridge() else { return };
        for p in &BOARD {
            let m = from_post(&rom, Rules::default(), p, 20, &mut Luck::new(1, 1, 1));
            println!(
                "{:9} {:8} wants {:11} gives {} {} \"{}\" in a {} holding {}, {}: {}",
                NAMES[p.tier as usize], p.who, rom.name(Kind::plain(p.wants)), rom.form_name(p.gives), rom.name(p.gives), m.name(),
                rom.item_name(p.ball), rom.item_name(p.item), rom.nature_name(p.nature), p.says
            );
            assert!(m.is_sane() && rom.levels(p.gives).is_some());
        }
    }
}

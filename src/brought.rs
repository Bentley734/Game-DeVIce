//! Saves from elsewhere. Other emulators and cartridge readers put a Game Boy cartridge's clock behind its memory, and a Game Boy
//! Advance save is only as long as what its cartridge keeps. The cores take neither, so `Machine::load` gives such a save their
//! form first.

use crate::emu::{Clock, System};

/// As long as the core's own Game Boy Advance saves are: the largest kind, and what the clock said last.
const ADVANCE: usize = 0x2_0010;

/// The save in the core's form, and the cartridge's clock if one comes with it. None = it has that form already, or one that
/// isn't known here. `now`: Unix seconds.
pub fn fit(system: System, save: &[u8], now: i64) -> Option<(Vec<u8>, Option<Clock>)> {
    let size = save.len();
    match system {
        System::Gb if size > 0x200 && matches!(size % 0x200, 44 | 48) => {
            let (memory, clock) = save.split_at(size - size % 0x200);
            // Seconds, minutes, hours, days and flags, once more as the game read them last, and when that was (Unix seconds).
            let word = |i: usize| i64::from(u32::from_le_bytes([clock[4 * i], clock[4 * i + 1], clock[4 * i + 2], clock[4 * i + 3]]));
            let [second, minute, hour, low, flags, at] = [0, 1, 2, 3, 4, 10].map(word);
            let day = (flags >> 7 & 1) << 9 | (flags & 1) << 8 | low & 0xff;
            let count = ((day * 24 + hour) * 60 + minute) * 60 + second;
            let since = if at == 0 { now } else { at } - count;
            Some((memory.to_vec(), Some((since, if flags & 0x40 != 0 { count } else { -1 }))))
        }
        System::Gba if size < ADVANCE && [0x200, 0x2000, 0x8000, 0x1_0000, 0x2_0000].contains(&(size & !16)) => {
            let mut whole = save.to_vec();
            whole.resize(ADVANCE, 0xff);
            Some((whole, None))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    /// A Game Boy save with a clock at its end, as BGB, SameBoy, mGBA and VisualBoyAdvance write it.
    fn with_clock(clock: [u32; 5], at: u32, wide: bool) -> Vec<u8> {
        let mut save = vec![7; 0x8000];
        for n in clock.into_iter().chain([1, 2, 3, 4, 5, at]).chain(wide.then_some(0)) {
            save.extend(n.to_le_bytes());
        }
        save
    }

    #[test]
    fn the_clock_at_the_end_goes_on() {
        const DAY: i64 = 86400;
        let read = |clock, at, wide| fit(System::Gb, &with_clock(clock, at, wide), NOW).map(|(save, clock)| (save == [7; 0x8000], clock.unwrap()));
        let at = NOW as u32 - 100;
        assert_eq!(read([4, 3, 2, 5, 0], at, true), Some((true, (NOW - 100 - 5 * DAY - 7384, -1))));
        assert_eq!(read([4, 3, 2, 5, 1], at, false), Some((true, (NOW - 100 - 261 * DAY - 7384, -1))));
        // Stopped, or past 512 days; written without a date.
        assert_eq!(read([4, 3, 2, 5, 0x40], at, true).unwrap().1.1, 5 * DAY + 7384);
        assert_eq!(read([4, 3, 2, 5, 0x81], at, true).unwrap().1.0, NOW - 100 - (512 + 261) * DAY - 7384);
        assert_eq!(read([4, 3, 2, 5, 0], 0, true).unwrap().1.0, NOW - 5 * DAY - 7384);
    }

    #[test]
    fn what_fits_or_is_unknown_stays() {
        for size in [0, 44, 48, 0x200, 0x2000, 0x8000, 0x8010] {
            assert!(fit(System::Gb, &vec![0; size], NOW).is_none(), "{size}");
        }
        for size in [0, 16, 0x300, 0x2_0010, 0x2_0020] {
            assert!(fit(System::Gba, &vec![0; size], NOW).is_none(), "{size}");
        }
        assert!(fit(System::Snes, &[0; 0x2030], NOW).is_none());
        // The last sixteen bytes are where the core looks for them, behind the cartridge's memory.
        for size in [0x200, 0x2000, 0x8010, 0x1_0010, 0x2_0000] {
            let (save, clock) = fit(System::Gba, &vec![3; size], NOW).unwrap();
            assert!(clock.is_none() && save.len() == ADVANCE && save[..size].iter().all(|b| *b == 3) && save[size..].iter().all(|b| *b == 0xff));
        }
    }
}

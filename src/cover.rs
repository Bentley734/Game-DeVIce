//! A moment of black over the picture. The title has one of its own when its camera goes to the phone or back; here it hides
//! how the phone turns into the Game Boy before the player's eyes, which takes the graphics card a few pictures.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Black at least this long and for this many pictures, then it lifts.
const LASTS: Duration = Duration::from_millis(170);
const PICTURES: u32 = 11;
const LIFTS: Duration = Duration::from_millis(260);

/// The pictures still to be black, and when it starts to lift.
#[derive(Default)]
pub struct Cover(Mutex<Option<(u32, Instant)>>);

impl Cover {
    /// Black from the next picture on.
    pub fn fall(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((PICTURES, Instant::now() + LASTS));
    }

    /// How black the picture is that is drawn now, 0 to 1. Called once for each.
    pub fn next(&self) -> f32 {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some((left, until)) = g.as_mut() else { return 0.0 };
        let now = Instant::now();
        if *left > 0 {
            *left -= 1;
            *until = now.max(*until);
            return 1.0;
        }
        let gone = now.saturating_duration_since(*until).as_secs_f32() / LIFTS.as_secs_f32();
        if gone >= 1.0 {
            *g = None;
            return 0.0;
        }
        let rest = 1.0 - gone;
        rest * rest * (3.0 - 2.0 * rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_falls_stays_and_lifts() {
        let c = Cover::default();
        assert_eq!(c.next(), 0.0);
        c.fall();
        for _ in 0..PICTURES {
            assert_eq!(c.next(), 1.0);
        }
        // Few pictures or little time: whichever takes longer.
        assert_eq!(c.next(), 1.0);
        std::thread::sleep(LASTS + LIFTS / 2);
        let half = c.next();
        assert!(half > 0.05 && half < 0.95, "{half}");
        std::thread::sleep(LIFTS);
        assert_eq!(c.next(), 0.0);
        assert!(c.0.lock().unwrap().is_none());
    }

    #[test]
    fn slow_pictures_dont_lift_it_early() {
        let c = Cover::default();
        c.fall();
        std::thread::sleep(LASTS + LIFTS);
        assert_eq!(c.next(), 1.0);
    }
}

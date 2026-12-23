//! How much to draw, by how long the frames take.

use crate::sea::Quality;

/// Seconds of frames weighed at a time, and the first ones let pass: a page
/// that has just loaded stalls.
const WEIGHED: f64 = 2.0;
const SETTLES: f64 = 3.0;
/// The slowest frame, in seconds, that is let be, and the slowest that
/// leaves room to draw more.
const SLOW: f64 = 1.0 / 42.0;
const QUICK: f64 = 1.0 / 57.0;
/// Weighings in a row it takes to draw less, and more.
const LESS: u32 = 2;
const MORE: u32 = 8;

#[derive(Clone, Debug, Default)]
pub struct Pace {
    /// The frames being weighed, in seconds each, and since when.
    frames: Vec<f64>,
    since: Option<f64>,
    slow: u32,
    quick: u32,
    /// What proved too much, not to be tried again.
    too_much: Option<Quality>,
    /// The middling frame of the last weighing.
    pub each: f64,
}

impl Pace {
    /// Forgets the frames so far: the page was out of sight, or draws
    /// otherwise now.
    pub fn restart(&mut self) {
        self.frames.clear();
        self.since = None;
        (self.slow, self.quick) = (0, 0);
    }

    /// Takes a frame at `now` that took `frame` seconds, and says how much
    /// to draw instead of `drawn`, if that should change.
    pub fn frame(&mut self, now: f64, frame: f64, drawn: Quality) -> Option<Quality> {
        let since = *self.since.get_or_insert(now + SETTLES);
        if now < since {
            return None;
        }
        self.frames.push(frame);
        if now - since < WEIGHED {
            return None;
        }
        // The middling one: a hitch or two says nothing.
        self.frames.sort_by(f64::total_cmp);
        self.each = self.frames[self.frames.len() / 2];
        self.frames.clear();
        self.since = Some(now);
        self.slow = if self.each > SLOW { self.slow + 1 } else { 0 };
        self.quick = if self.each < QUICK { self.quick + 1 } else { 0 };
        let to = if self.slow >= LESS {
            self.too_much = Some(drawn);
            drawn.lower()
        } else if self.quick >= MORE {
            drawn.higher().filter(|q| Some(*q) != self.too_much)
        } else {
            None
        }?;
        self.restart();
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws for `secs`, a frame taking `cost` of what is drawn.
    fn draw(from: Quality, secs: f64, cost: impl Fn(Quality, u32) -> f64) -> (Quality, u32) {
        let (mut pace, mut drawn) = (Pace::default(), from);
        let (mut now, mut n, mut changes) = (0.0, 0, 0);
        while now < secs {
            let took = cost(drawn, n);
            now += took;
            n += 1;
            if let Some(q) = pace.frame(now, took, drawn) {
                drawn = q;
                changes += 1;
            }
        }
        (drawn, changes)
    }

    #[test]
    fn a_slow_start_and_a_hitch_now_and_then_change_nothing() {
        let hitches = |_, n: u32| {
            if n < 3 || n.is_multiple_of(40) {
                0.6
            } else {
                1.0 / 60.0
            }
        };
        assert_eq!(draw(Quality::High, 60.0, hitches), (Quality::High, 0));
    }

    #[test]
    fn it_settles_on_what_the_machine_can_draw() {
        let cost = |q, _| if q == Quality::High { 0.05 } else { 1.0 / 60.0 };
        assert_eq!(draw(Quality::High, 120.0, cost), (Quality::Medium, 1));
        assert_eq!(draw(Quality::Low, 120.0, cost), (Quality::Medium, 3));
        assert_eq!(draw(Quality::High, 60.0, |_, _| 0.05).0, Quality::Low);
    }
}

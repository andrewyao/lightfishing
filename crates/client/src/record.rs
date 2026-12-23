//! Records how a phone is really moved: the player is asked for each
//! movement in turn, and every reading is kept, to tune `crate::phone` to
//! (`cargo run -p client --example flicks -- FILE`).

use std::fmt::Write;

use crate::phone::Reading;

/// What is asked, how it is written down, and for how many seconds, in order.
const ASKED: [(&str, &str, f64); 22] = [
    ("Get ready: hold it like a rod", "ready", 4.0),
    CAST,
    CAST,
    CAST,
    PULL,
    PULL,
    PULL,
    PULL,
    GIVE,
    GIVE,
    GIVE,
    GIVE,
    ("Reel slowly: circles", "reel slow", 6.0),
    ("Stop", "still", 2.0),
    ("Reel faster", "reel fast", 5.0),
    ("Stop", "still", 2.0),
    ("Reel, and point left, then right", "reel follow", 8.0),
    ("Stop, and point left, then right", "follow", 6.0),
    ("Reel, and pull now and then", "reel pull", 8.0),
    ("Hold it steady", "still", 3.0),
    ("Change your grip, and shuffle about", "fidget", 5.0),
    ("Follow a quick fish from side to side", "follow", 6.0),
];
const CAST: (&str, &str, f64) = ("Cast: draw back, then flick it forward", "forward", 3.0);
const PULL: (&str, &str, f64) = ("Pull: flick it toward you", "back", 2.5);
const GIVE: (&str, &str, f64) = ("Give line: flick it away from you", "forward", 2.5);

#[derive(Clone, Debug)]
pub struct Recording {
    began: f64,
    lines: String,
}

impl Recording {
    /// Begins at page time `now`.
    pub fn new(now: f64) -> Recording {
        let mut lines = String::new();
        let mut at = 0.0;
        for (_, name, secs) in ASKED {
            let _ = writeln!(lines, "asked,{at},{name}");
            at += secs;
        }
        Recording { began: now, lines }
    }

    /// What to ask at `now`, how many things are asked with it, and out of
    /// how many: `None` once all of them have been.
    pub fn asks(&self, now: f64) -> Option<(&'static str, usize, usize)> {
        let mut left = now - self.began;
        ASKED.iter().enumerate().find_map(|(i, (words, _, secs))| {
            left -= secs;
            (left < 0.0).then_some((*words, i + 1, ASKED.len()))
        })
    }

    /// Keeps a reading that came at page time `now`.
    pub fn read(&mut self, now: f64, r: &Reading) {
        let ([a, b, g], [x, y, z]) = (r.turned, r.pushed);
        let _ = writeln!(
            self.lines,
            "read,{:.4},{:.4},{a:.2},{b:.2},{g:.2},{x:.2},{y:.2},{z:.2}",
            now - self.began,
            r.at
        );
    }

    /// The whole of it, to save.
    pub fn text(&self) -> &str {
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_for_each_movement_then_ends_and_keeps_what_was_read() {
        let mut r = Recording::new(10.0);
        assert_eq!(r.asks(10.0).unwrap().0, ASKED[0].0);
        assert_eq!(r.asks(14.5).unwrap(), (CAST.0, 2, ASKED.len()));
        assert_eq!(r.asks(200.0), None);
        r.read(
            14.0,
            &Reading {
                at: 99.5,
                turned: [1.0, 2.0, 3.0],
                pushed: [0.0, -1.5, 9.0],
            },
        );
        assert_eq!(r.text().lines().count(), ASKED.len() + 1);
        assert!(
            r.text()
                .ends_with("read,4.0000,99.5000,1.00,2.00,3.00,0.00,-1.50,9.00\n")
        );
    }
}

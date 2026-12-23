//! The boat afloat: a stiff body on the very waves that are drawn. Water
//! under its bow, stern and sides pushes it up; its weight and the drag on
//! its hull settle it.

use glam::{Quat, Vec2, Vec3};
use lightrender::ocean::{Hull, Ocean};

/// Half its width and half its length at the waterline, in metres, a little
/// inside its planks.
const HALF: Vec2 = Vec2::new(0.935, 2.585);
/// Where the water is felt, as shares of `HALF`: +x is to port.
const FELT: [Vec2; 7] = [
    Vec2::new(0.0, 0.85),
    Vec2::new(0.8, 0.35),
    Vec2::new(-0.8, 0.35),
    Vec2::new(0.0, 0.0),
    Vec2::new(0.85, -0.6),
    Vec2::new(-0.85, -0.6),
    Vec2::new(0.0, -0.95),
];

/// One way it can move: how far, and how fast.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
struct Swing {
    at: f32,
    speed: f32,
}

impl Swing {
    /// Drawn toward `rest` at `rate` radians a second, `damped` of critical.
    fn step(&mut self, rest: f32, rate: f32, damped: f32, dt: f32) {
        let pull = (rest - self.at) * rate * rate - self.speed * 2.0 * damped * rate;
        self.speed += pull * dt;
        self.at += self.speed * dt;
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Boat {
    heave: Swing,
    /// Radians its bow is up, and its port side.
    pitch: Swing,
    roll: Swing,
}

/// How it answers: radians a second it would bob, pitch, and roll at in
/// flat water, then how damped. A small wide skiff follows the water closely
/// and rolls quicker than it pitches.
const HEAVES: [f32; 2] = [5.6, 0.6];
const PITCHES: [f32; 2] = [4.4, 0.5];
const ROLLS: [f32; 2] = [3.9, 0.28];
const STEP: f32 = 1.0 / 120.0;

impl Boat {
    /// Lying as the water has it, at rest.
    pub fn new(sea: &Ocean) -> Boat {
        let mut b = Boat::default();
        let (heave, pitch, roll) = b.rests(sea);
        b.heave.at = heave;
        b.pitch.at = pitch;
        b.roll.at = roll;
        b
    }

    /// Where the water would have it.
    fn rests(&self, sea: &Ocean) -> (f32, f32, f32) {
        let mut heave = 0.0;
        let (mut along, mut across) = (Vec2::ZERO, Vec2::ZERO);
        for f in FELT {
            let p = f * HALF;
            let h = sea.height(p);
            heave += h / FELT.len() as f32;
            // The slope of the plane that best fits the water.
            along += Vec2::new(h * p.y, p.y * p.y);
            across += Vec2::new(h * p.x, p.x * p.x);
        }
        (
            heave,
            (along.x / along.y).atan(),
            (across.x / across.y).atan(),
        )
    }

    /// `dt` seconds on, with `pull` newtons on the rod toward `bearing`.
    pub fn step(&mut self, sea: &Ocean, dt: f32, pull: f32, bearing: f32) {
        let (heave, pitch, roll) = self.rests(sea);
        // The angler's weight and the fish's lean it toward the fish.
        let lean = (pull * 0.00035).min(0.075);
        let (pitch, roll) = (
            pitch - lean * 0.35 * bearing.cos(),
            roll + lean * bearing.sin(),
        );
        let steps = (dt / STEP).ceil().clamp(1.0, 40.0);
        for _ in 0..steps as usize {
            let dt = dt / steps;
            self.heave.step(heave, HEAVES[0], HEAVES[1], dt);
            self.pitch.step(pitch, PITCHES[0], PITCHES[1], dt);
            self.roll.step(roll, ROLLS[0], ROLLS[1], dt);
        }
    }

    pub fn at(&self) -> Vec3 {
        Vec3::Y * self.heave.at
    }

    pub fn turn(&self) -> Quat {
        self.leaning(1.0)
    }

    /// Turned only `share` as far as it is.
    pub fn leaning(&self, share: f32) -> Quat {
        Quat::from_rotation_x(-self.pitch.at * share) * Quat::from_rotation_z(self.roll.at * share)
    }

    /// Where `p`, in the boat, is in the world.
    pub fn place(&self, p: Vec3) -> Vec3 {
        self.at() + self.turn() * p
    }

    pub fn hull(&self) -> Hull {
        Hull {
            center: Vec2::ZERO,
            yaw: 0.0,
            half: HALF,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sea;
    use lightrender::ocean::Detail;

    #[test]
    fn it_rides_the_swell_and_never_leaves_it() {
        let mut boat = Boat::new(&sea::ocean(0.0, Detail::COARSE));
        let (mut low, mut high, mut tipped, mut off) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for i in 0..60 * 120 {
            let sea = sea::ocean(f64::from(i) / 60.0, Detail::COARSE);
            boat.step(&sea, 1.0 / 60.0, 0.0, 0.0);
            let y = boat.at().y;
            low = low.min(y);
            high = high.max(y);
            tipped = tipped.max((boat.turn() * Vec3::Y).angle_between(Vec3::Y));
            off = off.max((y - sea.height(Vec2::ZERO)).abs());
        }
        assert!(high - low > 0.3, "it rises and falls: {low} {high}");
        assert!((0.02..0.25).contains(&tipped), "it tips: {tipped}");
        assert!(off < 0.3, "it stays on the water: {off}");
    }

    #[test]
    fn a_fish_leans_it_that_way() {
        let sea = sea::ocean(3.0, Detail::COARSE);
        let after = |bearing: f32| {
            let mut boat = Boat::new(&sea);
            for _ in 0..240 {
                boat.step(&sea, 1.0 / 60.0, 200.0, bearing);
            }
            // The starboard rail, -x.
            boat.place(Vec3::new(-1.0, 0.5, 0.0)).y
        };
        assert!(after(0.9) < after(-0.9) - 0.03);
    }

    #[test]
    fn a_slow_screen_floats_it_the_same() {
        let after = |frame: f32| {
            let mut boat = Boat::new(&sea::ocean(0.0, Detail::COARSE));
            let mut t = 0.0;
            while t < 5.0 - 1e-3 {
                t += frame;
                boat.step(&sea::ocean(f64::from(t), Detail::COARSE), frame, 0.0, 0.0);
            }
            boat.at().y
        };
        assert!((after(1.0 / 60.0) - after(1.0 / 15.0)).abs() < 0.05);
    }
}

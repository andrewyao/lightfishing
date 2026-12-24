//! A sitting at the fishing: the game, and all that moves round it and has
//! no part in who wins: the boat, the rod's swing, the spray, the eye.

use game::fight::Mood;
use game::{Catch, Controls, Event, Flick, Game, Phase, RodKind};
use glam::{Quat, Vec2, Vec3};
use lightrender::ocean::{Ocean, Shade};

use crate::boat::Boat;
use crate::sea::{self, Quality};
use crate::spray::Spray;
use crate::tackle::{self, Rod, way};

/// Where the angler stands in the boat.
const STANDS: Vec3 = Vec3::new(0.0, 0.06, -0.25);
/// How much of the boat's lean the eye and the body take: the rest the
/// angler's legs make up for, and a stomach is glad of it.
const TAKES: f32 = 0.32;
/// Seconds it takes a landed fish to come out of the water and hang.
pub(crate) const LIFTS: f32 = 1.5;
/// How much of the rod's turn the eye turns with before a bite: as much as
/// leaves the rod going across the screen just as far as the phone turns.
const FOLLOWS: f32 = 1.0 - 1.0 / crate::phone::GAIN;
/// A fish this near the surface is drawn: its back may show.
const SHOWS: f32 = 0.9;
/// And this near, it is a dark shape under it.
const SHADOWS: f32 = 4.0;

/// Something to be heard or felt, on the screen and on the phone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cue {
    Cast,
    Plop,
    Nibble,
    Hooked,
    Click,
    Pull,
    Give,
    /// The fish sets off.
    Run,
    /// The line near breaking.
    Strain,
    Landed,
    Broke,
}

/// Which way the eye looks: round to the right, and up.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
struct Look {
    bearing: f32,
    up: f32,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub game: Game,
    /// How the rod is held, by the phone or by the keys.
    pub held: Controls,
    /// How far up it is held, in radians, as the phone is.
    pub up: f32,
    /// Whether the fishing goes on; the sea does either way.
    pub playing: bool,
    pub quality: Quality,
    pub seconds: f64,
    pub boat: Boat,
    pub spray: Spray,
    /// Turns the crank has been given.
    pub crank: f32,
    /// How the rod is tossed by a flick, in radians up, and how fast.
    toss: [f32; 2],
    /// Where it points, following `held` smoothly.
    heading: f32,
    look: Look,
    /// How far the eye leans in to a fish coming up, 0 to 1.
    pub leans: f32,
    /// The load the rod shows.
    load: f32,
    /// Seconds until the line may creak again, and until the next drip.
    creaks: f32,
    drips: f32,
    /// How far under the float is, after a nibble.
    dip: [f32; 2],
}

impl Session {
    pub fn new(rod: RodKind, seed: u64, quality: Quality) -> Session {
        Session {
            game: Game::new(rod, seed),
            held: Controls::default(),
            up: 0.6,
            playing: false,
            quality,
            seconds: 0.0,
            boat: Boat::new(&sea::ocean(0.0, quality.detail())),
            spray: Spray::new(seed ^ 0x5eed),
            crank: 0.0,
            toss: [0.0; 2],
            heading: 0.0,
            look: Look::default(),
            leans: 0.0,
            load: 0.0,
            creaks: 0.0,
            drips: 0.0,
            dip: [0.0; 2],
        }
    }

    pub fn flick(&mut self, flick: Flick) {
        if self.playing {
            self.game.flick(flick);
        }
    }

    /// The bare sea now.
    fn water(&self) -> Ocean {
        sea::ocean(self.seconds, self.quality.detail())
    }

    /// Runs `dt` seconds on.
    pub fn tick(&mut self, dt: f32) -> Vec<Cue> {
        self.seconds += f64::from(dt);
        let sea = self.water();
        let mut cues = Vec::new();
        if self.playing {
            for event in self.game.advance(dt, &self.held) {
                self.happened(event, &sea, &mut cues);
            }
        }
        let (force, bearing) = self
            .game
            .fight()
            .map_or((0.0, 0.0), |f| (f.force, f.bearing));
        self.boat.step(&sea, dt, force, bearing);
        self.spray.step(dt);
        if self.playing {
            self.follow(dt, &sea, &mut cues);
        }
        cues
    }

    fn follow(&mut self, dt: f32, sea: &Ocean, cues: &mut Vec<Cue>) {
        let ease = |over: f32| 1.0 - (-dt / over).exp();
        let line_out = matches!(self.game.phase, Phase::Waiting { .. } | Phase::Hooked(_));
        if line_out {
            self.crank = (self.crank + self.held.reel * dt).rem_euclid(1.0);
        }
        self.heading += (self.held.heading - self.heading) * ease(0.05);
        for swing in [&mut self.toss, &mut self.dip] {
            let steps = 4.0;
            for _ in 0..4 {
                swing[1] += (-swing[0] * 160.0 - swing[1] * 15.0) * dt / steps;
                swing[0] += swing[1] * dt / steps;
            }
        }
        let strain = self.game.strain();
        // Under strain the rod quivers.
        let quiver = (self.seconds * 43.0).sin() as f32 * 0.018 * (strain - 0.5).max(0.0);
        self.load += (strain.min(1.0) + quiver - self.load) * ease(0.07);

        self.creaks -= dt;
        if strain > 0.78 && self.creaks <= 0.0 {
            self.creaks = 0.42;
            cues.push(Cue::Strain);
        }

        let to = match &self.game.phase {
            Phase::Ready => Look {
                bearing: self.heading * FOLLOWS,
                up: -0.11,
            },
            Phase::Casting { bearing, .. } | Phase::Waiting { bearing, .. } => Look {
                bearing: bearing * 0.3 + self.heading * FOLLOWS,
                up: -0.12,
            },
            Phase::Hooked(f) => Look {
                bearing: f.bearing * 0.72 + self.heading * 0.1,
                // Down after a fish that comes near.
                up: -(0.11 + 1.1 / f.out.max(4.0)).min(0.36),
            },
            Phase::Landed(c) => Look {
                bearing: self.heading * 0.3,
                up: -0.09 + (0.82 - c.length).clamp(-0.2, 0.5) * 0.38,
            },
            Phase::Broke(c) => Look {
                bearing: c.bearing * 0.6,
                up: -0.1,
            },
        };
        self.look.bearing += (to.bearing - self.look.bearing) * ease(0.38);
        self.look.up += (to.up - self.look.up) * ease(0.5);
        let leans = match &self.game.phase {
            Phase::Hooked(f) => smooth((SHADOWS + 0.5 - f.depth) / SHADOWS),
            Phase::Landed(c) => {
                1.0 - smooth((c.length - 0.45) / 0.85) * smooth(self.game.since / LIFTS)
            }
            _ => 0.0,
        };
        self.leans += (leans - self.leans) * ease(0.6);

        // Where a fighting fish's line cuts the water it leaves a mark; near
        // the surface the fish itself does. A landed one drips.
        self.drips -= dt;
        if self.drips <= 0.0 {
            match &self.game.phase {
                Phase::Hooked(f) if f.depth < 0.8 => {
                    let strength = 0.12 + 0.3 * f.vigour();
                    self.spray.splash(self.fish_at(sea), strength);
                    self.drips = 0.5;
                }
                Phase::Hooked(f) => {
                    let at = tackle::enters(sea, self.rod().tip(), self.fish_at(sea));
                    self.spray.ring(at, 0.1 + 0.15 * f.vigour());
                    self.drips = 0.75;
                }
                Phase::Landed(c) if self.game.since > LIFTS * 0.5 => {
                    let (at, _) = self.trophy(c, sea);
                    self.spray.drip(at - Vec3::Y * c.length * 0.45);
                    self.drips = 0.07 + 0.05 * self.game.since;
                }
                _ => self.drips = 0.1,
            }
        }
    }

    fn happened(&mut self, event: Event, sea: &Ocean, cues: &mut Vec<Cue>) {
        let toss = |s: &mut Session, by: f32| s.toss[1] += by;
        let cue = match event {
            Event::Cast => {
                toss(self, -9.0);
                Cue::Cast
            }
            Event::Splash => {
                if let Some(at) = self.float_at(sea) {
                    self.spray.splash(at, 0.12);
                }
                Cue::Plop
            }
            Event::Nibble => {
                self.dip[1] += 2.6;
                if let Some(at) = self.float_at(sea) {
                    self.spray.ring(at, 0.3);
                }
                Cue::Nibble
            }
            Event::Hooked => {
                let fish = self.fish_at(sea);
                let at = Vec3::new(fish.x, sea.height(Vec2::new(fish.x, fish.z)), fish.z);
                self.spray.splash(at, 0.55);
                toss(self, -4.0);
                Cue::Hooked
            }
            Event::Pulled => {
                toss(self, 6.5);
                Cue::Pull
            }
            Event::Gave => {
                toss(self, -6.5);
                Cue::Give
            }
            Event::Click => Cue::Click,
            Event::Mood(Mood::Run { .. } | Mood::Dive) => Cue::Run,
            Event::Mood(_) | Event::ReeledIn => return,
            Event::Landed => {
                if let Phase::Landed(c) = &self.game.phase {
                    let at = on_water(sea, c.bearing, c.out);
                    self.spray.splash(at, 0.4 + c.length * 0.5);
                }
                Cue::Landed
            }
            Event::Broke => {
                toss(self, 9.0);
                Cue::Broke
            }
        };
        cues.push(cue);
    }

    /// The angler's feet, and eye.
    pub fn stands(&self) -> [Vec3; 2] {
        let feet = self.boat.place(STANDS);
        [
            feet,
            feet + self.boat.leaning(TAKES) * Vec3::Y * tackle::EYE,
        ]
    }

    /// The way the eye looks, and which way is up to it.
    pub fn looks(&self) -> [Vec3; 2] {
        let lean = self.boat.leaning(TAKES);
        [lean * way(self.look.bearing, self.look.up), lean * Vec3::Y]
    }

    /// Which way the body is turned.
    pub fn bearing(&self) -> f32 {
        self.look.bearing * 0.6 + self.heading * 0.4
    }

    pub fn rod(&self) -> Rod {
        let [_, eye] = self.stands();
        let sea = self.water();
        let grip = tackle::grip(eye, self.bearing());
        // A phone is held higher than a rod is seen well at.
        let up = (0.14 + 0.52 * self.up).clamp(0.08, 0.95) + self.toss[0];
        let (heading, up) = if matches!(self.game.phase, Phase::Landed(_)) {
            let ease = smooth(self.game.since / LIFTS);
            (self.heading * (1.0 - ease), up + (0.62 - up) * ease)
        } else {
            (self.heading, up)
        };
        let ahead = grip + way(heading, up - 0.4) * 9.0;
        let (pulled, load) = match &self.game.phase {
            Phase::Hooked(_) => (self.fish_at(&sea), self.load),
            Phase::Landed(c) => (
                grip + way(heading, 0.0) * 1.7 - Vec3::Y * 9.0,
                (c.kg / 45.0).sqrt().clamp(0.1, 0.62) * smooth(self.game.since / LIFTS),
            ),
            _ => (ahead, 0.02 + (self.toss[1] * 0.02).abs().min(0.25)),
        };
        Rod::new(grip, heading, up, pulled, load)
    }

    /// Where the hooked fish is.
    pub fn fish_at(&self, sea: &Ocean) -> Vec3 {
        self.game.fight().map_or(Vec3::ZERO, |f| {
            on_water(sea, f.bearing, f.out) - Vec3::Y * f.depth
        })
    }

    /// Where the float is, if there is one, in the air or on the water.
    pub fn float_at(&self, sea: &Ocean) -> Option<Vec3> {
        match self.game.phase {
            Phase::Casting {
                bearing,
                out,
                share,
            } => {
                let from = self.rod().tip();
                let to = on_water(sea, bearing, out);
                let high = (out * 0.17).min(5.0) * 4.0 * share * (1.0 - share);
                Some(from.lerp(to, share) + Vec3::Y * high)
            }
            Phase::Waiting { bearing, out, .. } => {
                Some(on_water(sea, bearing, out) - Vec3::Y * self.dip[0].max(-0.05))
            }
            _ => None,
        }
    }

    /// Where a landed fish is, and how it is turned: out of the water, over
    /// the bow, and hung from the rod.
    pub fn trophy(&self, c: &Catch, sea: &Ocean) -> (Vec3, Quat) {
        let t = self.game.since / LIFTS;
        let from = on_water(sea, c.bearing, c.out.min(9.0));
        let hook = self.rod().tip() - Vec3::Y * 0.16;
        let ease = smooth(t);
        let over = Vec3::Y * (1.0 + c.length * 0.4) * (4.0 * ease * (1.0 - ease));
        // Nose up, one side to the angler, turning a little on the line.
        let [_, eye] = self.stands();
        let toward = eye - hook;
        let broadside = (-toward.z).atan2(toward.x);
        let sway = (self.seconds * 0.9).sin() as f32 * 0.24;
        let fights = (1.0 - (self.game.since - 1.0) / 5.0).clamp(0.0, 1.0);
        let thrash = (self.seconds * 23.0).sin() as f32 * 0.16 * fights;
        let hang = Quat::from_rotation_y(broadside + std::f32::consts::PI + sway)
            * Quat::from_rotation_z(thrash)
            * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        // Pivot around the hook so the mouth stays on the line as the tail swings.
        let hung = hook - hang * Vec3::Z * (c.length * 0.49);
        let leap = Quat::from_rotation_y(-c.bearing + 0.8) * Quat::from_rotation_x(-0.5);
        (from.lerp(hung, ease) + over, leap.slerp(hang, ease))
    }

    /// How a hooked fish near enough the surface to be seen is turned.
    pub fn swims(&self) -> Option<Quat> {
        let f = self.game.fight().filter(|f| f.depth < SHOWS)?;
        let beat = (self.seconds * 15.0).sin() as f32 * 0.14 * (0.3 + f.vigour());
        Some(Quat::from_rotation_y(-f.facing() + beat) * Quat::from_rotation_x(-0.12))
    }

    /// The sea with all that is in it.
    pub fn ocean(&self) -> Ocean {
        let mut sea = self.water();
        sea.hull = Some(self.boat.hull());
        sea.shade = self
            .game
            .fight()
            .filter(|f| f.depth < SHADOWS)
            .map(|f| Shade {
                at: self.fish_at(&sea),
                yaw: -f.facing(),
                // Broader than it is, as ripples smear it.
                length: f.length().max(0.85) * 1.8,
            });
        sea.rings.clone_from(&self.spray.rings);
        sea
    }
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The surface `out` metres off round to `bearing`.
fn on_water(sea: &Ocean, bearing: f32, out: f32) -> Vec3 {
    let p = way(bearing, 0.0) * out;
    Vec3::new(p.x, sea.height(Vec2::new(p.x, p.z)), p.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let mut s = Session::new(RodKind::Boat, 4, Quality::Low);
        s.playing = true;
        s
    }

    /// Fishes with the rod on the fish till `done`, or a minute and a half.
    fn fish(s: &mut Session, done: impl Fn(&Phase) -> bool) -> Vec<Cue> {
        let mut cues = Vec::new();
        for i in 0..60 * 90 {
            if done(&s.game.phase) {
                break;
            }
            if let Some(f) = s.game.fight() {
                s.held.heading = f.bearing;
                let strain = s.game.strain();
                s.held.reel = if strain < 0.6 { 1.2 } else { 0.0 };
                if i % 70 == 0 && strain < 0.4 {
                    s.flick(Flick::Back(0.6));
                }
            }
            cues.extend(s.tick(1.0 / 60.0));
        }
        cues
    }

    #[test]
    fn the_rod_crosses_the_screen_as_far_as_the_phone_turns() {
        for cast in [false, true] {
            let mut s = session();
            if cast {
                s.flick(Flick::Forward(0.6));
            }
            let mut shown = |turned: f32| {
                s.held.heading = turned * crate::phone::GAIN;
                for _ in 0..180 {
                    s.follow(1.0 / 60.0, &s.water(), &mut Vec::new());
                }
                s.heading - s.look.bearing
            };
            let straight = shown(0.0);
            for turned in [-0.5, 0.2, 0.5] {
                let across = shown(turned) - straight;
                assert!((across - turned).abs() < 0.01, "{cast} {turned}: {across}");
            }
        }
    }

    #[test]
    fn a_whole_catch_is_heard_and_ends_hung_from_the_rod_in_view() {
        let mut s = session();
        s.flick(Flick::Forward(0.6));
        let cues = fish(&mut s, |p| matches!(p, Phase::Landed(_)));
        let heard = |c| cues.iter().position(|x| *x == c);
        let order = [Cue::Cast, Cue::Plop, Cue::Hooked, Cue::Click, Cue::Landed].map(heard);
        assert!(order.iter().all(Option::is_some), "{order:?}");
        assert!(order.is_sorted(), "{order:?}");
        for _ in 0..180 {
            s.tick(1.0 / 60.0);
        }
        let Phase::Landed(c) = s.game.phase.clone() else {
            panic!()
        };
        let (at, turn) = s.trophy(&c, &s.water());
        assert!((turn * Vec3::Z).y > 0.9, "nose up");
        let mouth = at + turn * Vec3::Z * (c.length * 0.49);
        assert!(mouth.distance(s.rod().tip() - Vec3::Y * 0.16) < 1e-5);
        let [_, eye] = s.stands();
        let [look, _] = s.looks();
        assert!((at - eye).normalize().dot(look) > 0.85, "in view");
        assert!(at.distance(eye) < 3.0);
    }

    #[test]
    fn nothing_is_caught_while_it_is_paused_but_the_sea_goes_on() {
        let mut s = session();
        s.flick(Flick::Forward(0.6));
        s.tick(0.05);
        s.playing = false;
        let (phase, before) = (s.game.phase.clone(), s.boat);
        s.flick(Flick::Forward(1.0));
        for _ in 0..600 {
            assert_eq!(s.tick(1.0 / 60.0), []);
        }
        assert_eq!(s.game.phase, phase);
        assert_ne!(s.boat, before);
    }

    #[test]
    fn the_line_goes_in_on_the_surface_between_rod_and_fish() {
        let mut s = session();
        s.flick(Flick::Forward(0.6));
        fish(&mut s, |p| matches!(p, Phase::Hooked(_)));
        let sea = s.water();
        let at = tackle::enters(&sea, s.rod().tip(), s.fish_at(&sea));
        assert!((at.y - sea.height(Vec2::new(at.x, at.z))).abs() < 0.08);
    }
}

//! A hooked fish: what it does next, and the one force on the line.
//!
//! The fish pulls, harder the fresher it is and the harder it is running,
//! and harder still against a rod that points away from it. Reeling and a
//! pull on the rod add to that; giving it line takes away. The line breaks
//! once the force passes what the rod can bear.

use std::f32::consts::PI;

use lightmath::rng::Rng;

use crate::game::{Controls, Event, Flick};
use crate::tackle::{Rod, Species, SpeciesKind};

/// What the fish is doing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Off to the left or the right, as hard as it can.
    Run { right: bool },
    /// Coming round, before it goes some other way.
    Turn,
    /// Down.
    Dive,
    /// Getting its breath: the time to bring it in.
    Rest,
}

impl Mood {
    /// How hard it pulls, as a share of all it has.
    fn effort(self) -> f32 {
        match self {
            Mood::Run { .. } => 1.0,
            Mood::Dive => 0.9,
            Mood::Turn => 0.6,
            Mood::Rest => 0.25,
        }
    }
}

/// The farthest a fish goes round to either side, in radians.
pub const WIDEST: f32 = 0.95;
/// The rod is as wrong as it can be this far off the fish, in radians, and
/// as good as right within `ON`.
const OFF: f32 = 0.85;
const ON: f32 = 0.14;
/// The nearest and the farthest it swims from the boat, in metres.
const NEAR: f32 = 4.0;
const FAR: f32 = 70.0;
/// Up here it can see the boat, and a fish with fight left goes down again.
const SPOOKED: f32 = 1.4;
/// The stamina below which it no longer minds.
const BEATEN: f32 = 0.3;
/// It is up once it is this near the surface, in metres.
const UP: f32 = 0.08;
/// About how far out a fish drawn all the way up is, in metres.
const BY_BOAT: f32 = 6.0;
/// Seconds a pull on the rod takes to die away, and line given to run out.
const PULLED: f32 = 0.35;
const GIVEN: f32 = 1.1;
/// Seconds the line's stretch smooths the force over.
const STRETCH: f32 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct Fight {
    pub species: SpeciesKind,
    pub kg: f32,
    pub bearing: f32,
    /// Metres from the boat along the surface, and metres down.
    pub out: f32,
    pub depth: f32,
    pub mood: Mood,
    /// How fresh it is, 0 to 1.
    pub stamina: f32,
    /// Newtons on the line.
    pub force: f32,
    /// How far the rod points from the fish, 0 to 1: 0 follows it.
    pub off: f32,
    /// Seconds since it was hooked.
    pub age: f32,
    /// Radians a second it is going round, + to the right.
    pub going: f32,
    /// Metres a second it is going down.
    pub sinking: f32,
    /// Seconds it keeps on as it is.
    keeps: f32,
    /// The pull on the rod, in newtons; how much of that lifts the fish;
    /// and how much line has just been given, 0 to 1.
    pulled: f32,
    lift: f32,
    given: f32,
}

/// How a step of a fight ends.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    On,
    Up,
    Broke,
}

fn toward(from: f32, to: f32, dt: f32, over: f32) -> f32 {
    from + (to - from) * (1.0 - (-dt / over).exp())
}

impl Fight {
    pub(crate) fn new(species: SpeciesKind, bearing: f32, out: f32, rng: &mut Rng) -> Fight {
        let s = species.species();
        // Small ones are commoner than big ones.
        let big = rng.unit().powf(1.6);
        Fight {
            species,
            kg: s.kg[0] + (s.kg[1] - s.kg[0]) * big,
            bearing: bearing.clamp(-WIDEST, WIDEST),
            out: out.clamp(NEAR, FAR),
            depth: rng.range(s.depth[0], s.depth[1]),
            // Hooked, it is off: but not before the angler has seen it.
            mood: Mood::Dive,
            stamina: 1.0,
            force: 0.0,
            off: 0.0,
            age: 0.0,
            going: 0.0,
            sinking: 0.0,
            keeps: 1.0,
            pulled: 0.0,
            lift: 0.0,
            // It takes line as it goes: a moment to get ready in.
            given: 1.0,
        }
    }

    /// Newtons it pulls with when fresh and at full tilt.
    pub fn strength(&self) -> f32 {
        let s = self.species.species();
        s.pull * (self.kg / s.kg[1]).powf(0.5)
    }

    /// Nose to tail, in metres.
    pub fn length(&self) -> f32 {
        let s = self.species.species();
        s.length * (self.kg / s.kg[1]).cbrt()
    }

    /// Metres of line out.
    pub fn line(&self) -> f32 {
        self.out.hypot(self.depth)
    }

    /// How hard it is trying, 0 to 1: less as it tires.
    pub fn vigour(&self) -> f32 {
        self.mood.effort() * (0.3 + 0.7 * self.stamina)
    }

    /// How much slack line it has been given and not yet taken, 0 to 1.
    pub fn slack(&self) -> f32 {
        self.given
    }

    pub(crate) fn flicked(&mut self, flick: Flick, events: &mut Vec<Event>) {
        match flick {
            Flick::Back(power) => {
                let power = power.clamp(0.0, 1.0);
                // The angler's arms, and the weight of the fish on them.
                self.pulled += (26.0 + 0.36 * self.strength()) * (0.6 + 0.4 * power);
                // A fish at full tilt hardly comes; one at rest comes up well.
                self.lift += (0.9 + 0.5 * power) * (1.0 - 0.85 * self.vigour());
                self.given = 0.0;
                events.push(Event::Pulled);
            }
            Flick::Forward(_) => {
                self.given = 1.0;
                self.pulled = 0.0;
                self.lift = 0.0;
                events.push(Event::Gave);
            }
        }
    }

    pub(crate) fn step(
        &mut self,
        rod: &Rod,
        controls: &Controls,
        dt: f32,
        rng: &mut Rng,
        events: &mut Vec<Event>,
    ) -> Outcome {
        let s = self.species.species();
        self.age += dt;
        self.keeps -= dt;
        let spooked = self.depth < SPOOKED && self.stamina > BEATEN && self.mood != Mood::Dive;
        if self.keeps <= 0.0 || spooked {
            self.next(spooked, &s, rng);
            events.push(Event::Mood(self.mood));
        }

        let away = (controls.heading - self.bearing).abs();
        let off = ((away - ON) / (OFF - ON)).clamp(0.0, 1.0);
        self.off = toward(self.off, off, dt, 0.12);
        self.given = (self.given - dt / GIVEN).max(0.0);
        let turns = controls.reel.clamp(0.0, 2.5) * (1.0 - self.given);

        // The force.
        let strength = self.strength();
        let fish = strength * self.vigour() * (0.55 + 0.8 * self.off);
        let reeling = turns * (7.0 + 0.16 * strength);
        self.pulled *= (-dt / PULLED).exp();
        let want = (fish + reeling + self.pulled) * (1.0 - 0.8 * self.given);
        self.force = toward(self.force, want, dt, STRETCH);
        if self.force > rod.breaks {
            return Outcome::Broke;
        }

        // Where it goes. Round to the side it runs, turned back at the edges.
        let speed = s.speed * self.vigour();
        let round = match self.mood {
            Mood::Run { right } => {
                let way = if right { 1.0 } else { -1.0 };
                way * (speed / self.out.max(9.0)).min(0.42)
            }
            _ => 0.0,
        };
        self.going = toward(self.going, round, dt, 0.35);
        self.bearing = (self.bearing + self.going * dt).clamp(-WIDEST, WIDEST);

        // Line given is line taken: out, and down.
        let free = 0.18 + 1.1 * self.given;
        let line = self.line().max(0.1);
        let drawn = turns * rod.reel * (1.0 - 0.75 * self.vigour());
        self.out = (self.out + (speed * free - drawn * self.out / line) * dt).clamp(NEAR, FAR);

        let down = match self.mood {
            Mood::Dive => speed * 0.55,
            Mood::Rest => -0.12,
            Mood::Run { .. } | Mood::Turn => speed * 0.08,
        };
        // A pull on the rod raises it over the half second after.
        let raised = self.lift * dt / PULLED;
        self.lift = (self.lift - raised).max(0.0);
        // The line slants less the nearer it is, and so lifts it more.
        let hoisted = drawn * (0.25 + 0.75 * self.depth / line) * 0.4;
        let sinking = down * (0.6 + 0.8 * self.given) - hoisted;
        self.sinking = toward(self.sinking, sinking - raised / dt, dt, 0.1);
        let was = self.depth;
        self.depth = (was + sinking * dt - raised).clamp(0.0, s.depth[1] * 1.6);
        // What brings it up brings it in: it breaks the surface by the boat.
        let risen = (was - self.depth).max(0.0) / was.max(0.1);
        self.out -= (self.out - BY_BOAT).max(0.0) * risen * 0.75;

        // Working against the rod tires it: most when the rod follows it and
        // it has the whole of the line to work against.
        let work = self.vigour() * (1.0 - 0.8 * self.given) * (1.25 - 0.85 * self.off);
        let strain = 0.6 + 0.4 * (self.force / strength).min(1.5);
        let breath = if self.mood == Mood::Rest { 0.02 } else { 0.0 };
        self.stamina = (self.stamina + (breath - work * strain / s.stamina) * dt).clamp(0.0, 1.0);

        if self.depth <= UP {
            Outcome::Up
        } else {
            Outcome::On
        }
    }

    /// Picks what it does next.
    fn next(&mut self, spooked: bool, s: &Species, rng: &mut Rng) {
        let tired = 1.0 - self.stamina;
        self.mood = if spooked {
            Mood::Dive
        } else {
            match self.mood {
                // It comes round before it goes the other way.
                Mood::Run { .. } if rng.chance(0.55) => Mood::Turn,
                _ => {
                    let rest = 0.12 + 0.5 * tired;
                    let dive = (0.3 - 0.15 * tired) * (1.0 - self.depth / (s.depth[1] * 1.6));
                    let pick = rng.unit();
                    if pick < rest {
                        Mood::Rest
                    } else if pick < rest + dive {
                        Mood::Dive
                    } else {
                        // Back toward the middle, the more so the wider it is.
                        let right = rng.chance(0.5 - 0.5 * (self.bearing / WIDEST));
                        Mood::Run { right }
                    }
                }
            }
        };
        let share = match self.mood {
            Mood::Turn => 0.3,
            Mood::Rest => 0.9,
            Mood::Dive | Mood::Run { .. } => 1.0,
        };
        self.keeps = s.keeps * share * rng.range(0.6, 1.0);
    }

    /// The way it faces, in radians about the vertical: 0 away from the
    /// boat, + turned to the angler's right.
    pub fn facing(&self) -> f32 {
        let side = self.going * self.out;
        let outward = 0.35 + 0.8 * self.given;
        side.atan2(outward).clamp(-PI / 1.9, PI / 1.9) + self.bearing
    }
}

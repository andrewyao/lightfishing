//! The whole of the fishing as one state machine: ready, casting, waiting,
//! hooked, then landed or broke, and ready again. What a flick means is up
//! to the state it finds.

use lightmath::rng::Rng;

use crate::fight::{Fight, Mood, Outcome, WIDEST};
use crate::tackle::{RodKind, SpeciesKind};

/// Seconds a step takes. The force is stepped finely and evenly, so a slow
/// screen neither saves a line nor breaks one.
const STEP: f32 = 1.0 / 120.0;
/// The most time one frame makes up for, in seconds.
const MOST_LATE: f32 = 0.25;
/// Reeled in this near, the lure is in.
const IN: f32 = 4.5;
/// How fast a cast flies, in metres a second.
const FLIES: f32 = 17.0;
/// Seconds a result shows before a flick may cast again.
const SHOWN: f32 = 1.5;

/// How the rod is held through a step.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Controls {
    /// Where it points, in radians: 0 over the bow, + to the right.
    pub heading: f32,
    /// How fast the reel is turned, in turns a second.
    pub reel: f32,
}

/// A flick of the rod, and how hard: 0 to 1.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Flick {
    /// Toward the sea: a cast, or line given.
    Forward(f32),
    /// Toward the angler: a pull.
    Back(f32),
}

/// What has just happened, to be seen, heard, or felt.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Event {
    Cast,
    Splash,
    /// Something tries the lure, and is not hooked.
    Nibble,
    Hooked,
    Mood(Mood),
    Pulled,
    Gave,
    /// The reel has gone round another notch.
    Click,
    Landed,
    Broke,
    /// The lure is back with nothing on it.
    ReeledIn,
}

/// A fish, brought up or lost.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Catch {
    pub species: SpeciesKind,
    pub kg: f32,
    pub length: f32,
    pub bearing: f32,
    pub out: f32,
    /// How far down it was, in metres.
    pub depth: f32,
    /// Seconds it fought.
    pub fought: f32,
    /// Newtons on the line at the end.
    pub force: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// The rod in hand, to be flicked.
    Ready,
    /// The lure in the air, `share` of the way there.
    Casting {
        bearing: f32,
        out: f32,
        share: f32,
    },
    /// The lure in the water. `bites` is when something takes it.
    Waiting {
        bearing: f32,
        out: f32,
        bites: f32,
        nibbles: f32,
    },
    Hooked(Fight),
    Landed(Catch),
    Broke(Catch),
}

#[derive(Clone, Debug)]
pub struct Game {
    pub phase: Phase,
    /// Seconds in this phase.
    pub since: f32,
    rod: RodKind,
    rng: Rng,
    /// Time not yet stepped.
    owed: f32,
    /// How far the reel has gone since its last click, in turns.
    wound: f32,
    flicks: Vec<Flick>,
}

/// Clicks to a turn of the reel.
const NOTCHES: f32 = 5.0;

impl Game {
    pub fn new(rod: RodKind, seed: u64) -> Game {
        Game {
            phase: Phase::Ready,
            since: 0.0,
            rod,
            rng: Rng::new(seed),
            owed: 0.0,
            wound: 0.0,
            flicks: Vec::new(),
        }
    }

    pub fn rod(&self) -> RodKind {
        self.rod
    }

    /// Takes up another rod, if none is in use. Says whether it did.
    pub fn choose(&mut self, rod: RodKind) -> bool {
        let free = !matches!(
            self.phase,
            Phase::Casting { .. } | Phase::Waiting { .. } | Phase::Hooked(_)
        );
        if free {
            self.rod = rod;
        }
        free
    }

    /// After a fish, landed or lost, makes ready to cast. Any other time it
    /// does nothing.
    pub fn again(&mut self) {
        if matches!(self.phase, Phase::Landed(_) | Phase::Broke(_)) {
            self.enter(Phase::Ready);
        }
    }

    pub fn fight(&self) -> Option<&Fight> {
        match &self.phase {
            Phase::Hooked(f) => Some(f),
            _ => None,
        }
    }

    /// The force on the line as a share of what breaks it.
    pub fn strain(&self) -> f32 {
        self.fight()
            .map_or(0.0, |f| f.force / self.rod.rod().breaks)
    }

    pub fn flick(&mut self, flick: Flick) {
        self.flicks.push(flick);
    }

    /// Runs `dt` seconds on with the rod held as `controls`, and says what
    /// happened.
    pub fn advance(&mut self, dt: f32, controls: &Controls) -> Vec<Event> {
        let mut events = Vec::new();
        self.owed = (self.owed + dt.max(0.0)).min(MOST_LATE);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.step(controls, &mut events);
        }
        events
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = 0.0;
    }

    fn step(&mut self, controls: &Controls, events: &mut Vec<Event>) {
        self.since += STEP;
        for flick in std::mem::take(&mut self.flicks) {
            self.flicked(flick, controls, events);
        }
        let rod = self.rod.rod();
        let turns = controls.reel.clamp(0.0, 2.5);
        let line_out = matches!(self.phase, Phase::Waiting { .. } | Phase::Hooked(_));
        if line_out {
            self.wound += turns * STEP * NOTCHES;
            if self.wound >= 1.0 {
                self.wound -= 1.0;
                events.push(Event::Click);
            }
        }
        let since = self.since;
        let next = match &mut self.phase {
            Phase::Ready | Phase::Landed(_) | Phase::Broke(_) => None,
            Phase::Casting {
                bearing,
                out,
                share,
            } => {
                *share += STEP * FLIES / (*out + 6.0);
                (*share >= 1.0).then(|| {
                    events.push(Event::Splash);
                    let bites = self.rng.range(3.5, 9.0);
                    Phase::Waiting {
                        bearing: *bearing,
                        out: *out,
                        bites,
                        nibbles: bites * self.rng.range(0.45, 0.8),
                    }
                })
            }
            Phase::Waiting {
                bearing,
                out,
                bites,
                nibbles,
            } => {
                *out -= turns * rod.reel * STEP;
                // A lure that moves is a lure that is seen.
                *bites -= turns * STEP * 0.5;
                if since >= *nibbles {
                    *nibbles = f32::INFINITY;
                    events.push(Event::Nibble);
                }
                if *out <= IN {
                    events.push(Event::ReeledIn);
                    Some(Phase::Ready)
                } else if since >= *bites {
                    events.push(Event::Hooked);
                    let species = SpeciesKind::takes(&rod, &mut self.rng);
                    Some(Phase::Hooked(Fight::new(
                        species,
                        *bearing,
                        *out,
                        &mut self.rng,
                    )))
                } else {
                    None
                }
            }
            Phase::Hooked(fight) => {
                let outcome = fight.step(&rod, controls, STEP, &mut self.rng, events);
                let fish = Catch {
                    species: fight.species,
                    kg: fight.kg,
                    length: fight.length(),
                    bearing: fight.bearing,
                    out: fight.out,
                    depth: fight.depth,
                    fought: fight.age,
                    force: fight.force,
                };
                match outcome {
                    Outcome::On => None,
                    Outcome::Up => {
                        events.push(Event::Landed);
                        Some(Phase::Landed(fish))
                    }
                    Outcome::Broke => {
                        events.push(Event::Broke);
                        Some(Phase::Broke(fish))
                    }
                }
            }
        };
        if let Some(phase) = next {
            self.enter(phase);
        }
    }

    fn flicked(&mut self, flick: Flick, controls: &Controls, events: &mut Vec<Event>) {
        let shown = self.since >= SHOWN;
        match (&mut self.phase, flick) {
            (Phase::Hooked(fight), _) => fight.flicked(flick, events),
            (Phase::Ready, Flick::Forward(power)) => self.cast(power, controls, events),
            (Phase::Landed(_) | Phase::Broke(_), Flick::Forward(power)) if shown => {
                self.cast(power, controls, events);
            }
            _ => {}
        }
    }

    fn cast(&mut self, power: f32, controls: &Controls, events: &mut Vec<Event>) {
        events.push(Event::Cast);
        self.enter(Phase::Casting {
            bearing: controls.heading.clamp(-WIDEST * 0.8, WIDEST * 0.8),
            out: self.rod.rod().cast * (0.45 + 0.55 * power.clamp(0.0, 1.0)),
            share: 0.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// Runs up to `secs` with the rod always as `hold` says, until `done`.
    fn run(
        g: &mut Game,
        secs: f32,
        mut hold: impl FnMut(&mut Game) -> Controls,
        done: impl Fn(&Phase) -> bool,
    ) -> Vec<Event> {
        let mut all = Vec::new();
        for _ in 0..(secs / FRAME) as usize {
            if done(&g.phase) {
                break;
            }
            let c = hold(g);
            all.extend(g.advance(FRAME, &c));
        }
        all
    }

    fn hooked(rod: RodKind, seed: u64) -> Game {
        let mut g = Game::new(rod, seed);
        g.flick(Flick::Forward(0.8));
        let events = run(
            &mut g,
            20.0,
            |_| Controls::default(),
            |p| matches!(p, Phase::Hooked(_)),
        );
        let order: Vec<_> = events
            .iter()
            .filter(|e| matches!(e, Event::Cast | Event::Splash | Event::Hooked))
            .collect();
        assert_eq!(order, [&Event::Cast, &Event::Splash, &Event::Hooked]);
        g
    }

    #[test]
    fn only_a_forward_flick_casts_and_a_harder_one_goes_farther() {
        let mut g = Game::new(RodKind::Boat, 1);
        g.flick(Flick::Back(1.0));
        g.advance(FRAME, &Controls::default());
        assert_eq!(g.phase, Phase::Ready);
        let thrown = |power| {
            let mut g = Game::new(RodKind::Boat, 1);
            g.flick(Flick::Forward(power));
            let c = Controls {
                heading: 0.3,
                reel: 0.0,
            };
            g.advance(FRAME, &c);
            match g.phase {
                Phase::Casting { bearing, out, .. } => {
                    assert_eq!(bearing, 0.3);
                    out
                }
                p => panic!("{p:?}"),
            }
        };
        assert!(thrown(1.0) > thrown(0.2) + 5.0);
    }

    #[test]
    fn a_lure_reeled_all_the_way_in_is_ready_to_cast_again() {
        let mut g = Game::new(RodKind::Light, 3);
        g.phase = Phase::Waiting {
            bearing: 0.0,
            out: 7.0,
            bites: 1e6,
            nibbles: 1e6,
        };
        let c = Controls {
            heading: 0.0,
            reel: 1.5,
        };
        let events = run(&mut g, 10.0, |_| c, |p| *p == Phase::Ready);
        assert_eq!(g.phase, Phase::Ready);
        assert_eq!(events.last(), Some(&Event::ReeledIn));
        assert!(events.contains(&Event::Click));
    }

    /// The most force in the next `secs` from the same moment, held as `c`
    /// and flicked as `flick`.
    fn most(g: &Game, secs: f32, c: Controls, flick: Option<Flick>) -> f32 {
        let mut g = g.clone();
        if let Some(f) = flick {
            g.flick(f);
        }
        let mut most = 0.0f32;
        for _ in 0..(secs / FRAME) as usize {
            g.advance(FRAME, &c);
            most = most.max(g.fight().map_or(0.0, |f| f.force));
        }
        most
    }

    #[test]
    fn each_movement_has_its_force() {
        let mut g = hooked(RodKind::BigGame, 11);
        run(
            &mut g,
            1.5,
            |g| Controls {
                heading: g.fight().map_or(0.0, |f| f.bearing),
                reel: 0.0,
            },
            |_| false,
        );
        let at = g.fight().unwrap().bearing;
        let still = Controls {
            heading: at,
            reel: 0.0,
        };
        let base = most(&g, 0.3, still, None);
        assert!(base > 5.0, "the fish pulls: {base}");
        let reeled = most(&g, 0.3, Controls { reel: 1.0, ..still }, None);
        assert!(reeled > base * 1.1, "{reeled} {base}");
        let away = Controls {
            heading: at + 1.0,
            reel: 0.0,
        };
        assert!(most(&g, 0.3, away, None) > base * 1.3);
        assert!(most(&g, 0.3, still, Some(Flick::Back(0.5))) > base * 1.3);
        // Line given eases it, once the stretch has gone out.
        let mut eased = g.clone();
        eased.flick(Flick::Forward(0.5));
        eased.advance(0.2, &still);
        eased.advance(0.1, &still);
        assert!(eased.fight().unwrap().force < base * 0.7);
    }

    #[test]
    fn pulling_brings_it_up_and_giving_line_lets_it_go() {
        let mut g = hooked(RodKind::BigGame, 5);
        let hold = |g: &Game| Controls {
            heading: g.fight().map_or(0.0, |f| f.bearing),
            reel: 0.0,
        };
        let after = |flick: Option<Flick>, g: &Game| {
            let mut g = g.clone();
            if let Some(f) = flick {
                g.flick(f);
            }
            for _ in 0..40 {
                let c = hold(&g);
                g.advance(FRAME, &c);
            }
            let f = g.fight().unwrap();
            (f.depth, f.line())
        };
        run(&mut g, 1.5, |g| hold(g), |_| false);
        let still = after(None, &g);
        let pulled = after(Some(Flick::Back(0.8)), &g);
        let given = after(Some(Flick::Forward(0.8)), &g);
        assert!(pulled.0 < still.0 - 0.2, "{pulled:?} {still:?}");
        assert!(given.1 > still.1 + 0.5, "{given:?} {still:?}");
    }

    #[test]
    fn the_line_breaks_just_past_what_the_rod_bears() {
        let mut g = hooked(RodKind::Light, 9);
        let yank = |g: &mut Game| {
            g.flick(Flick::Back(1.0));
            Controls {
                heading: -1.5,
                reel: 2.5,
            }
        };
        let mut last = 0.0;
        for _ in 0..600 {
            let c = yank(&mut g);
            let events = g.advance(STEP * 1.01, &c);
            match &g.phase {
                Phase::Hooked(f) => {
                    last = f.force;
                    assert!(last <= RodKind::Light.rod().breaks);
                }
                Phase::Broke(fish) => {
                    assert!(fish.force > RodKind::Light.rod().breaks && fish.force > last);
                    assert!(events.contains(&Event::Broke));
                    return;
                }
                p => panic!("{p:?}"),
            }
        }
        panic!("it never broke");
    }

    #[test]
    fn a_slow_screen_fights_the_same_fish() {
        let fought = |frame: f32| {
            let mut g = hooked(RodKind::Boat, 21);
            g.owed = 0.0;
            let mut t = 0.0;
            while t < 1.99 {
                let c = Controls {
                    heading: 0.2,
                    reel: 0.5,
                };
                g.advance(frame, &c);
                t += frame;
            }
            let f = g.fight().unwrap().clone();
            (f.force, f.depth)
        };
        let (fast, slow) = (fought(1.0 / 60.0), fought(1.0 / 15.0));
        assert!((fast.0 - slow.0).abs() < 1.0, "{fast:?} {slow:?}");
        assert!((fast.1 - slow.1).abs() < 0.05, "{fast:?} {slow:?}");
    }

    #[test]
    fn a_rod_is_changed_only_with_no_line_out() {
        let mut g = hooked(RodKind::Boat, 2);
        assert!(!g.choose(RodKind::Light));
        assert_eq!(g.rod(), RodKind::Boat);
        let fish = Catch {
            species: SpeciesKind::Tuna,
            kg: 30.0,
            length: 1.2,
            bearing: 0.0,
            out: 9.0,
            depth: 0.0,
            fought: 40.0,
            force: 100.0,
        };
        g.phase = Phase::Landed(fish);
        assert!(g.choose(RodKind::Light));
        g.again();
        assert_eq!((g.rod(), &g.phase), (RodKind::Light, &Phase::Ready));
    }
}

//! Plays thousands of fights with made-up anglers, to tune the rods and the
//! fish by: how often each kind of angler lands each fish on each rod, and
//! how long it takes them.
//!
//! cargo run --release -p game --example tally

use game::{Controls, Flick, Game, Phase, RodKind, SpeciesKind};

const FRAME: f32 = 1.0 / 60.0;
const FIGHTS: u64 = 6000;
/// Seconds before an angler gives up.
const LONGEST: f32 = 240.0;

#[derive(Copy, Clone, Debug)]
enum Angler {
    /// Follows a third of a second late, eases off when the line strains.
    Steady,
    /// The same, but slower to see it, and pulls too soon.
    Beginner,
    /// Follows, but only ever pulls and reels.
    Greedy,
    /// Reels, pointing the wrong way.
    Astray,
}

struct Tally {
    landed: u32,
    broke: u32,
    secs: f32,
}

fn main() {
    println!(
        "{:9} {:13} {:14}  landed  broke   secs",
        "angler", "rod", "fish"
    );
    for angler in [
        Angler::Steady,
        Angler::Beginner,
        Angler::Greedy,
        Angler::Astray,
    ] {
        for rod in RodKind::ALL {
            let mut tallies = SpeciesKind::ALL.map(|_| Tally {
                landed: 0,
                broke: 0,
                secs: 0.0,
            });
            let mut fought = [0u32; 4];
            for seed in 0..FIGHTS / 3 {
                let (species, landed, broke, secs) = fight(angler, rod, seed);
                let t = &mut tallies[species as usize];
                fought[species as usize] += 1;
                t.landed += u32::from(landed);
                t.broke += u32::from(broke);
                t.secs += secs;
            }
            for (kind, (t, n)) in SpeciesKind::ALL.iter().zip(tallies.iter().zip(fought)) {
                if n > 0 {
                    println!(
                        "{:9} {:13} {:14} {:5.0}%  {:4.0}%  {:5.1}",
                        format!("{angler:?}"),
                        rod.rod().name,
                        kind.species().name,
                        100.0 * t.landed as f32 / n as f32,
                        100.0 * t.broke as f32 / n as f32,
                        t.secs / n as f32
                    );
                }
            }
        }
    }
}

fn fight(angler: Angler, rod: RodKind, seed: u64) -> (SpeciesKind, bool, bool, f32) {
    let mut g = Game::new(rod, seed);
    g.flick(Flick::Forward(0.7));
    let mut heading = 0.0;
    let mut since_flick = 0.0;
    let mut t = 0.0;
    let (late, wary, pulls_at) = match angler {
        Angler::Steady => (0.35, 0.8, 0.45),
        Angler::Beginner => (0.8, 0.92, 0.62),
        Angler::Greedy | Angler::Astray => (0.35, 9.0, 9.0),
    };
    loop {
        let mut c = Controls { heading, reel: 0.0 };
        let strain = g.strain();
        if let Some(f) = g.fight() {
            t += FRAME;
            since_flick += FRAME;
            let to = if matches!(angler, Angler::Astray) {
                -f.bearing.signum() * 0.9
            } else {
                f.bearing
            };
            heading += (to - heading) * (FRAME / late);
            c.heading = heading;
            c.reel = if strain < wary * 0.75 { 1.0 } else { 0.0 };
            if strain > wary && since_flick > 0.5 {
                g.flick(Flick::Forward(0.5));
                since_flick = 0.0;
            } else if strain < pulls_at
                && since_flick > if pulls_at > 1.0 { 0.7 } else { 1.1 }
                && !matches!(angler, Angler::Astray)
            {
                g.flick(Flick::Back(0.6));
                since_flick = 0.0;
            }
        }
        let species = g.fight().map(|f| f.species);
        g.advance(FRAME, &c);
        match &g.phase {
            Phase::Landed(fish) => return (fish.species, true, false, t),
            Phase::Broke(fish) => return (fish.species, false, true, t),
            _ => {}
        }
        if let (Some(species), true) = (species, t > LONGEST) {
            return (species, false, false, t);
        }
    }
}

//! The rods and the fish.

use lightmath::rng::Rng;

/// A rod to choose.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum RodKind {
    Light,
    #[default]
    Boat,
    BigGame,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rod {
    pub name: &'static str,
    /// The force on the line, in newtons, past which it breaks.
    pub breaks: f32,
    /// Metres of line drawn in by a turn of the reel.
    pub reel: f32,
    /// The farthest it casts, in metres.
    pub cast: f32,
    /// How likely each of `SpeciesKind::ALL` is to take its lure.
    lures: [f32; 4],
}

impl RodKind {
    pub const ALL: [RodKind; 3] = [RodKind::Light, RodKind::Boat, RodKind::BigGame];

    pub const fn rod(self) -> Rod {
        match self {
            RodKind::Light => Rod {
                name: "Light rod",
                breaks: 55.0,
                reel: 0.75,
                cast: 38.0,
                lures: [0.62, 0.33, 0.05, 0.0],
            },
            RodKind::Boat => Rod {
                name: "Boat rod",
                breaks: 122.0,
                reel: 0.65,
                cast: 32.0,
                lures: [0.15, 0.45, 0.35, 0.05],
            },
            RodKind::BigGame => Rod {
                name: "Big game rod",
                breaks: 245.0,
                reel: 0.55,
                cast: 26.0,
                lures: [0.0, 0.1, 0.4, 0.5],
            },
        }
    }

    /// Its place in `ALL`, which the phone calls it by.
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpeciesKind {
    Mackerel,
    SeaBass,
    MahiMahi,
    Tuna,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Species {
    pub name: &'static str,
    /// The lightest and the heaviest, in kilograms.
    pub kg: [f32; 2],
    /// Newtons the heaviest pulls with, fresh and at full tilt.
    pub pull: f32,
    /// Seconds a fresh one can fight hard for.
    pub stamina: f32,
    /// Metres a second it swims at full tilt.
    pub speed: f32,
    /// How restless: the seconds it keeps at one thing, at most.
    pub keeps: f32,
    /// Metres down it takes the lure, at least and at most.
    pub depth: [f32; 2],
    /// Nose to tail, in metres, at its heaviest.
    pub length: f32,
}

impl SpeciesKind {
    pub const ALL: [SpeciesKind; 4] = [
        SpeciesKind::Mackerel,
        SpeciesKind::SeaBass,
        SpeciesKind::MahiMahi,
        SpeciesKind::Tuna,
    ];

    pub const fn species(self) -> Species {
        match self {
            SpeciesKind::Mackerel => Species {
                name: "Mackerel",
                kg: [0.4, 1.5],
                pull: 34.0,
                stamina: 9.0,
                speed: 2.6,
                keeps: 1.8,
                depth: [4.0, 6.5],
                length: 0.48,
            },
            SpeciesKind::SeaBass => Species {
                name: "Sea bass",
                kg: [2.0, 7.0],
                pull: 66.0,
                stamina: 15.0,
                speed: 2.2,
                keeps: 2.6,
                depth: [6.0, 10.0],
                length: 0.85,
            },
            SpeciesKind::MahiMahi => Species {
                name: "Mahi-mahi",
                kg: [6.0, 16.0],
                pull: 135.0,
                stamina: 21.0,
                speed: 3.4,
                keeps: 2.1,
                depth: [7.0, 11.0],
                length: 1.25,
            },
            SpeciesKind::Tuna => Species {
                name: "Yellowfin tuna",
                kg: [25.0, 70.0],
                pull: 290.0,
                stamina: 32.0,
                speed: 3.8,
                keeps: 3.2,
                depth: [11.0, 17.0],
                length: 1.6,
            },
        }
    }

    /// Which takes `rod`'s lure.
    pub(crate) fn takes(rod: &Rod, rng: &mut Rng) -> SpeciesKind {
        let mut at = rng.unit() * rod.lures.iter().sum::<f32>();
        for (kind, share) in SpeciesKind::ALL.into_iter().zip(rod.lures) {
            at -= share;
            if at < 0.0 {
                return kind;
            }
        }
        SpeciesKind::SeaBass
    }
}

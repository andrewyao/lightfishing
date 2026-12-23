//! The rules of the fishing, with no clock, no screen, and no phone: a cast,
//! a wait, a fight on a line that breaks, and a fish brought up or lost.
//!
//! - `tackle`  the rods and the fish, as tables.
//! - `fight`   a hooked fish: what it does, and the force on the line.
//! - `game`    the whole, as one state machine stepped at a fixed rate.
//!
//! Places are told from the angler: a bearing in radians, 0 over the bow and
//! + to the right, metres out, and metres down from the surface.

pub mod fight;
pub mod game;
pub mod tackle;

pub use fight::{Fight, Mood};
pub use game::{Catch, Controls, Event, Flick, Game, Phase};
pub use tackle::{Rod, RodKind, Species, SpeciesKind};

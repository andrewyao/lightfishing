//! Water thrown up: drops that fly and fall, and the rings they leave.

use glam::{Vec2, Vec3};
use lightmath::rng::Rng;
use lightrender::ocean::{MAX_RINGS, Ring};
use lightrender::scene::along;
use lightrender::{Instance, Material, Shape};

/// The most drops in the air at once.
const MOST: usize = 170;
const G: f32 = 9.81;
/// Seconds a ring is worth drawing for.
const SPREADS: f32 = 5.0;

#[derive(Copy, Clone, Debug, PartialEq)]
struct Drop {
    at: Vec3,
    going: Vec3,
    size: f32,
}

#[derive(Clone, Debug)]
pub struct Spray {
    drops: Vec<Drop>,
    pub rings: Vec<Ring>,
    rng: Rng,
}

impl Spray {
    pub fn new(seed: u64) -> Spray {
        Spray {
            drops: Vec::new(),
            rings: Vec::new(),
            rng: Rng::new(seed),
        }
    }

    /// Something of `strength` breaks the surface at `at`: 1 is a big fish.
    pub fn splash(&mut self, at: Vec3, strength: f32) {
        for _ in 0..(14.0 + 60.0 * strength) as usize {
            let round = self.rng.range(0.0, std::f32::consts::TAU);
            let out = self.rng.range(0.2, 1.5) * strength.sqrt();
            let up = self.rng.range(0.8, 3.6) * strength.sqrt();
            let start = self.rng.range(0.0, 0.25) * strength;
            let way = Vec3::new(round.cos(), 0.0, round.sin());
            let size = self.rng.unit().powi(3) * 0.022 + 0.005;
            self.throw(at + way * start, way * out + Vec3::Y * up, size);
        }
        self.ring(at, strength);
    }

    pub fn ring(&mut self, at: Vec3, strength: f32) {
        if self.rings.len() == MAX_RINGS {
            self.rings.remove(0);
        }
        self.rings.push(Ring {
            center: Vec2::new(at.x, at.z),
            age: 0.0,
            strength,
        });
    }

    /// A drop falling from `at`.
    pub fn drip(&mut self, at: Vec3) {
        let size = self.rng.range(0.004, 0.008);
        let aside = Vec3::new(self.rng.range(-0.1, 0.1), 0.0, self.rng.range(-0.1, 0.1));
        self.throw(at + aside * 0.3, aside, size);
    }

    fn throw(&mut self, at: Vec3, going: Vec3, size: f32) {
        if self.drops.len() < MOST {
            self.drops.push(Drop { at, going, size });
        }
    }

    pub fn step(&mut self, dt: f32) {
        for d in &mut self.drops {
            d.going.y -= G * dt;
            d.going *= 1.0 - 0.4 * dt;
            d.at += d.going * dt;
        }
        self.drops.retain(|d| d.at.y > -0.8);
        for r in &mut self.rings {
            r.age += dt;
        }
        self.rings.retain(|r| r.age < SPREADS);
    }

    pub fn draw(&self, out: &mut Vec<Instance>) {
        out.extend(self.drops.iter().map(|d| {
            // Drawn out along the way it flies, as the eye blurs it.
            let long = (d.going.length() * 0.012).max(d.size);
            let half = d.going.normalize_or(Vec3::Y) * (long / 2.0);
            along(
                Shape::Sphere,
                d.at - half,
                d.at + half,
                d.size,
                [0.94, 0.95, 0.96],
                Material::Plain,
            )
        }));
    }
}

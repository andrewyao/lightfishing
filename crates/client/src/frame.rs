//! A frame of the game: what is where, and the eye that sees it.

use game::Phase;
use glam::camera::rh::{proj::directx, view};
use glam::{Quat, Vec3};
use lightrender::camera::NEAR;
use lightrender::figure::Figure;
use lightrender::ocean::Ocean;
use lightrender::scene::along;
use lightrender::{
    Environment, Instance, Material, ModelId, Placed, PointLight, SceneDraw, Shape, Veil, View,
};

use crate::sea;
use crate::session::{Session, smooth};
use crate::tackle::{self, Seen};

/// The lens, in degrees from top to bottom, and leaning in to a fish that
/// comes up.
const LENS: f32 = 54.0;
const CLOSE: f32 = 33.0;

/// Everything a frame draws.
#[derive(Clone, Debug)]
pub struct Scene {
    instances: Vec<Instance>,
    models: Vec<Placed>,
    figures: Vec<Figure>,
    veils: Vec<Veil>,
    fill: Option<PointLight>,
    env: Environment,
    seconds: f32,
}

impl Scene {
    pub fn draw(&self) -> SceneDraw<'_> {
        SceneDraw {
            instances: &self.instances,
            models: &self.models,
            figures: &self.figures,
            wedges: &[],
            veils: &self.veils,
            lights: self.fill.as_slice(),
            env: self.env,
            seconds: self.seconds,
        }
    }
}

/// The islands: which, how far round to the right, how far off, how turned.
const ISLANDS: [(ModelId, f32, f32, f32); 3] = [
    (art::ISLANDS[0], 0.52, 1700.0, 0.4),
    (art::ISLANDS[1], 0.7, 2300.0, 2.0),
    (art::ISLANDS[1], -0.95, 1500.0, 1.2),
];

fn model(model: ModelId, at: Vec3, turn: Quat, scale: f32) -> Placed {
    Placed {
        scale: Vec3::splat(scale),
        ..Placed::held(model, at, turn)
    }
}

/// `s` as seen on a screen `size` pixels across and down.
pub fn build(s: &Session, size: [u32; 2]) -> (View, Ocean, Scene) {
    let [feet, eye] = s.stands();
    let [look, up] = s.looks();
    let [w, h] = size.map(|n| n.max(1) as f32);
    let lens = (LENS + (CLOSE - LENS) * s.leans).to_radians();
    let view = View {
        eye,
        view: view::look_to_mat4(eye, look, up),
        proj: directx::perspective_infinite_reverse(lens, w / h, NEAR),
    };
    let seen = Seen {
        eye,
        pixels: h / (2.0 * (lens / 2.0).tan()),
    };
    let ocean = s.ocean();
    let mut instances = Vec::new();
    let mut models = vec![model(art::BOAT, s.boat.at(), s.boat.turn(), 1.0)];
    let mut veils = Vec::new();
    for (island, bearing, out, yaw) in ISLANDS {
        let at = tackle::way(bearing, 0.0) * out;
        models.push(model(island, at, Quat::from_rotation_y(yaw), 1.0));
    }

    let rod = s.rod();
    rod.draw(s.crank, &mut instances, &mut models);
    let angler = tackle::angler(feet, s.bearing(), &rod, s.crank, &mut models);

    let mut fill = None;
    match &s.game.phase {
        Phase::Ready => {
            // The float hangs from the tip.
            let swing = (s.seconds * 2.1).sin() as f32 * 0.05;
            let at = rod.tip() + Vec3::new(swing, -0.42, swing * 0.6);
            float(at, Vec3::Y, 1.0, &mut instances);
            tackle::line(&rod, at + Vec3::Y * 0.06, 0.0, &seen, &mut veils);
        }
        Phase::Casting { .. } | Phase::Waiting { .. } => {
            if let Some(at) = s.float_at(&ocean) {
                let away = at.distance(rod.tip());
                // Bigger than it is far off, or it is lost among the waves.
                let size = (away / 7.0).max(1.0);
                let flying = matches!(s.game.phase, Phase::Casting { .. });
                let stands = if flying {
                    Vec3::Y
                } else {
                    ocean.normal(glam::Vec2::new(at.x, at.z), 0.5)
                };
                float(at, stands, size, &mut instances);
                let sag = if flying { away * 0.04 } else { away * 0.05 };
                // It must not hang into the sea short of the float.
                let sag = sag.min((rod.tip().y - at.y).max(0.1) * 0.24);
                tackle::line(&rod, at + stands * (0.06 * size), sag, &seen, &mut veils);
            }
        }
        Phase::Hooked(f) => {
            let fish = s.fish_at(&ocean);
            let enters = tackle::enters(&ocean, rod.tip(), fish);
            let sag = 0.25 * f.slack() * (rod.tip().y - enters.y).max(0.0);
            tackle::line(&rod, enters, sag, &seen, &mut veils);
            if let Some(turn) = s.swims() {
                models.push(model(art::FISH[f.species as usize], fish, turn, f.length()));
            }
        }
        Phase::Landed(c) => {
            let (at, turn) = s.trophy(c, &ocean);
            // Soft reflected light from the angler's side as the catch comes aboard.
            let toward = (eye - at).normalize_or_zero();
            fill = Some(PointLight {
                pos: at + toward * 0.82 + Vec3::Y * 0.32 - toward.cross(Vec3::Y) * 0.22,
                radius: 1.65,
                color: [0.94, 0.97, 1.0],
                intensity: 1.65 * smooth(s.game.since / crate::session::LIFTS),
            });
            models.push(model(art::FISH[c.species as usize], at, turn, c.length));
            tackle::line(
                &rod,
                at + turn * Vec3::Z * c.length * 0.49,
                0.0,
                &seen,
                &mut veils,
            );
        }
        Phase::Broke(_) => {
            // What is left of the line, blown about.
            let long = 1.1 * smooth(s.game.since / 0.25);
            let blown = (s.seconds * 3.0).sin() as f32 * 0.18;
            let to = rod.tip() + Vec3::new(0.45 + blown, -0.75, 0.25) * long;
            tackle::line(&rod, to, 0.12, &seen, &mut veils);
        }
    }
    s.spray.draw(&mut instances);
    gulls(s.seconds, &mut veils);
    let scene = Scene {
        instances,
        models,
        figures: vec![angler],
        veils,
        fill,
        env: sea::environment(),
        seconds: s.seconds as f32,
    };
    (view, ocean, scene)
}

/// The float the bait hangs from, its middle at `at`.
fn float(at: Vec3, up: Vec3, size: f32, out: &mut Vec<Instance>) {
    const RED: [f32; 3] = [0.95, 0.16, 0.08];
    const WHITE: [f32; 3] = [0.95, 0.94, 0.9];
    for (from, to, thick, color) in [
        (-0.045, 0.0, 0.055, WHITE),
        (0.0, 0.04, 0.055, RED),
        (0.03, 0.12, 0.009, RED),
        (-0.1, -0.04, 0.009, WHITE),
    ] {
        out.push(along(
            if thick > 0.02 {
                Shape::Sphere
            } else {
                Shape::Cylinder
            },
            at + up * (from * size),
            at + up * (to * size),
            thick * size,
            color,
            Material::Plain,
        ));
    }
}

/// A few gulls, far off, wheeling on slow wings.
fn gulls(seconds: f64, veils: &mut Vec<Veil>) {
    for i in 0..5 {
        let n = i as f32;
        let t = seconds as f32 * (0.11 + 0.013 * n) + n * 1.9;
        let middle = tackle::way(0.35 - 0.3 * n, 0.0) * (48.0 + 11.0 * n);
        let round = Vec3::new(t.cos(), 0.0, t.sin());
        let at = middle + round * (13.0 + 3.0 * n) + Vec3::Y * (15.0 + 3.0 * n + (t * 1.7).sin());
        let ahead = Vec3::new(-t.sin(), 0.0, t.cos());
        let side = ahead.cross(Vec3::Y);
        // It beats its wings for a while, then glides.
        let beats = smooth((t * 2.3).sin() * 2.0);
        let lift = 0.16 + 0.26 * beats * (seconds as f32 * 9.0 + n).sin();
        for way in [1.0, -1.0] {
            let elbow = at + side * (way * 0.34) + Vec3::Y * (lift * 0.9);
            let tip = at + side * (way * 0.85) + Vec3::Y * (lift * 0.7) - ahead * 0.16;
            for corners in [
                [at + ahead * 0.13, elbow + ahead * 0.06, at - ahead * 0.16],
                [elbow + ahead * 0.06, tip, elbow - ahead * 0.12],
                [
                    at - ahead * 0.16,
                    elbow + ahead * 0.06,
                    elbow - ahead * 0.12,
                ],
            ] {
                veils.push(Veil {
                    corners,
                    color: [0.3, 0.27, 0.3, 0.9],
                });
            }
        }
    }
}

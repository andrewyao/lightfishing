//! The rod in the angler's hands: how it bends, where its line goes, and
//! the hands and arms that hold it.

use std::f32::consts::TAU;

use game::fight::WIDEST;
use glam::{Mat3, Quat, Vec2, Vec3};
use lightrender::figure::{self, Cut, Figure, Hands, Joint, Outfit, Paint, Pose, Reach};
use lightrender::ocean::Ocean;
use lightrender::scene::along;
use lightrender::{Instance, Material, Placed, Shape, Veil};

/// How tall the angler is to the renderer: its figures are 0.98 to the crown.
const SCALE: f32 = 1.85;
/// From the soles to the eye, in metres.
pub const EYE: f32 = 1.66;
/// The bare rod above its handle, in metres, and the pieces it bends in.
const BLANK: f32 = 1.75;
const PIECES: usize = 18;
const HANDLE: f32 = 0.30;
/// How thick it is where it leaves the handle, and at its tip.
const THICK: [f32; 2] = [0.0125, 0.0032];
/// Where the line's guides are, as shares of the way up, and how wide.
const GUIDES: [[f32; 2]; 6] = [
    [0.1, 0.034],
    [0.32, 0.024],
    [0.52, 0.018],
    [0.69, 0.014],
    [0.84, 0.011],
    [1.0, 0.009],
];

/// The way that is `bearing` round to the right of the bow and `up` from
/// level, both in radians.
pub fn way(bearing: f32, up: f32) -> Vec3 {
    let (sb, cb) = bearing.sin_cos();
    let (su, cu) = up.sin_cos();
    Vec3::new(-sb * cu, su, cb * cu)
}

/// The rod as it is held now.
#[derive(Clone, Debug, PartialEq)]
pub struct Rod {
    /// The hand's grip on it, and the way it turns: +Y to its tip, -Z where
    /// the reel hangs.
    pub grip: Vec3,
    pub turn: Quat,
    /// Up the bare rod, from the handle to the tip.
    pub blank: Vec<Vec3>,
    /// Which way out from the rod the guides hang, at each of `blank`.
    under: Vec<Vec3>,
}

impl Rod {
    /// Held at `grip` toward `heading`, `up` from level, bent by `load` (0
    /// to 1 breaks it) toward `pulled`.
    pub fn new(grip: Vec3, heading: f32, up: f32, pulled: Vec3, load: f32) -> Rod {
        let y = way(heading, up);
        // The reel hangs straight down from it.
        let z = Vec3::Y
            .reject_from_normalized(y)
            .normalize_or(-way(heading, 0.0));
        let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
        let from = grip + y * HANDLE;
        let mut blank = vec![from];
        let mut under = vec![-z];
        // It bends from the tip down: a light load only nods the tip.
        let most = 1.75 * load.clamp(0.0, 1.0).powf(0.62);
        let mut at = from;
        for i in 1..=PIECES {
            let s = (i as f32 - 0.5) / PIECES as f32;
            let to = (pulled - at).normalize_or(y);
            let angle = y.angle_between(to);
            let bend = (most * s.powf(1.9)).min(angle * 0.94);
            // Its own weight droops it a little, whatever pulls.
            let droop = Vec3::NEG_Y * 0.03 * s * s;
            let d =
                (y.lerp(to, 0.0) * (angle - bend).sin() + to * bend.sin()) / angle.sin().max(1e-3);
            let d = (d + droop).normalize_or(y);
            at += d * (BLANK / PIECES as f32);
            blank.push(at);
            under.push((-z).reject_from_normalized(d).normalize_or(-z));
        }
        Rod {
            grip,
            turn,
            blank,
            under,
        }
    }

    pub fn tip(&self) -> Vec3 {
        self.blank[PIECES]
    }

    fn at(&self, share: f32) -> (Vec3, Vec3, Vec3) {
        let x = share * PIECES as f32;
        let i = (x as usize).min(PIECES - 1);
        let (a, b) = (self.blank[i], self.blank[i + 1]);
        let along = (b - a).normalize_or(Vec3::Y);
        (a.lerp(b, x - i as f32), along, self.under[i])
    }

    /// Where the line passes each guide, from the reel out.
    fn guides(&self) -> impl Iterator<Item = (Vec3, Vec3, f32)> {
        GUIDES.iter().map(|&[share, wide]| {
            let (at, along, under) = self.at(share);
            (at + under * (wide / 2.0 + 0.004), along, wide)
        })
    }

    pub fn draw(&self, crank: f32, instances: &mut Vec<Instance>, models: &mut Vec<Placed>) {
        for i in 0..PIECES {
            let s = i as f32 / PIECES as f32;
            let thick = THICK[0] + (THICK[1] - THICK[0]) * s;
            let whipped = GUIDES
                .iter()
                .any(|g| (g[0] - s).abs() < 0.5 / PIECES as f32);
            let color = if whipped {
                [0.46, 0.1, 0.07]
            } else {
                [0.035, 0.04, 0.05]
            };
            let (a, b) = (self.blank[i], self.blank[i + 1]);
            // Each a little long, so the bends don't gape.
            let over = (b - a) * 0.04;
            instances.push(along(
                Shape::Cylinder,
                a - over,
                b + over,
                thick,
                color,
                Material::Plain,
            ));
        }
        for (at, along, wide) in self.guides() {
            instances.push(
                Instance {
                    model: glam::Mat4::from_scale_rotation_translation(
                        Vec3::splat(wide),
                        Quat::from_rotation_arc(Vec3::Y, along),
                        at,
                    ),
                    ..Instance::new(Shape::Ring, Vec3::ZERO, Vec3::ONE, 0.0, [0.75, 0.76, 0.78])
                }
                .with_material(Material::Metal),
            );
        }
        models.push(Placed::held(art::ROD_HANDLE, self.grip, self.turn));
        models.push(Placed::held(art::REEL, self.grip, self.turn));
        models.push(Placed::held(
            art::CRANK,
            self.grip + self.turn * Vec3::from(art::CRANK_AT),
            self.turn * Quat::from_rotation_x(crank * TAU),
        ));
    }

    /// The crank's knob, and the way it sticks out.
    fn knob(&self, crank: f32) -> (Vec3, Vec3) {
        let arm = Quat::from_rotation_x(crank * TAU) * Vec3::new(0.034, art::KNOB, 0.0);
        (
            self.grip + self.turn * (Vec3::from(art::CRANK_AT) + arm),
            self.turn * Vec3::X,
        )
    }
}

fn arms(feet: Vec3, yaw: f32, hands: Hands) -> Figure {
    Figure {
        character: art::ANGLER,
        outfit: Outfit::Arms,
        feet,
        yaw,
        paint: Paint {
            skin: [0.44, 0.33, 0.13],
            top: [0.44, 0.33, 0.13],
            hair: [0.2, 0.2, 0.2],
            cut: Cut {
                sleeve: -1.0,
                leg: 2.0,
                waist: 0.2,
                collar: 0.0,
            },
            ..Paint::default()
        },
        pose: Pose {
            hands,
            ..Pose::default()
        },
        scale: SCALE,
    }
}

/// `f`'s elbows as they are, for which way its wrists come from.
fn joint(f: &Figure, j: Joint) -> Vec3 {
    figure::joint(f, j).map_or(f.feet + Vec3::Y, |a| a.translation.into())
}

/// A fist round a handle at `at` along `y`, its wrist toward `from`.
fn fist(hand: usize, at: Vec3, y: Vec3, from: Vec3) -> Placed {
    let z = (from - at)
        .reject_from_normalized(y)
        .normalize_or(y.any_orthonormal_vector());
    Placed::held(
        art::HANDS[hand],
        at,
        Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)),
    )
}

/// How far the forearm runs into the glove's cuff from the fist.
const CUFF: f32 = 0.075;

/// The angler standing at `feet` and turned to `bearing`: the left hand on
/// the rod, the right on the crank.
pub fn angler(feet: Vec3, bearing: f32, rod: &Rod, crank: f32, models: &mut Vec<Placed>) -> Figure {
    let yaw = -bearing;
    let y = rod.turn * Vec3::Y;
    let (knob, out) = rod.knob(crank);
    let shoulders = |side: f32| feet + Quat::from_rotation_y(yaw) * Vec3::new(side, 1.05, -0.02);
    let left = fist(0, rod.grip, y, shoulders(0.34));
    let right = fist(1, knob, out, shoulders(-0.36));
    let wrists = [left, right].map(|h| h.at + h.turn * Vec3::Z * CUFF);
    models.extend([left, right]);
    let reach = Reach {
        left_elbow: Vec3::new(0.7, -0.9, -0.2),
        right_elbow: Vec3::new(-0.8, -0.8, -0.2),
        weight: 1.0,
        ..Reach::default()
    };
    let free = arms(feet, yaw, Hands::Reach(reach));
    let local = |to: Vec3, [s, e, h]: [Joint; 3]| {
        let [s, e, h] = [s, e, h].map(|j| joint(&free, j));
        let arm = s.distance(e) + e.distance(h);
        Quat::from_rotation_y(-yaw) * (to - s) / arm.max(0.05)
    };
    arms(
        feet,
        yaw,
        Hands::Reach(Reach {
            left: Some(local(
                wrists[0],
                [Joint::LeftShoulder, Joint::LeftElbow, Joint::LeftHand],
            )),
            right: Some(local(
                wrists[1],
                [Joint::RightShoulder, Joint::RightElbow, Joint::RightHand],
            )),
            ..reach
        }),
    )
}

/// Where the line from `tip` to `to`, underwater, goes in.
pub fn enters(sea: &Ocean, tip: Vec3, to: Vec3) -> Vec3 {
    let (mut out, mut under) = (0.0f32, 1.0f32);
    for _ in 0..9 {
        let mid = (out + under) / 2.0;
        let p = tip.lerp(to, mid);
        if p.y > sea.height(Vec2::new(p.x, p.z)) {
            out = mid;
        } else {
            under = mid;
        }
    }
    tip.lerp(to, under)
}

/// What a line is seen by: where from, and how big a metre at a metre is on
/// screen, in pixels.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Seen {
    pub eye: Vec3,
    pub pixels: f32,
}

impl Seen {
    /// Draws a line through `points`: a ribbon facing the eye, as wide as it
    /// is or a pixel, and fainter where it should be finer than that.
    pub fn line(&self, points: &[Vec3], veils: &mut Vec<Veil>) {
        const WIDE: f32 = 0.0011;
        let edges: Vec<(Vec3, f32)> = points
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                let along = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
                let far = p.distance(self.eye).max(0.2);
                let pixel = far / self.pixels;
                let wide = WIDE.max(pixel * 1.35);
                let side = along.cross(p - self.eye).normalize_or_zero() * (wide / 2.0);
                (side, (0.4 + 0.6 * WIDE / wide).min(0.85))
            })
            .collect();
        for (i, p) in points.windows(2).enumerate() {
            let ((a, fa), (b, fb)) = (edges[i], edges[i + 1]);
            let color = [0.93, 0.93, 0.9, (fa + fb) / 2.0];
            let corners = [p[0] - a, p[0] + a, p[1] - b, p[1] + b];
            for t in [[0, 1, 2], [1, 3, 2]] {
                veils.push(Veil {
                    corners: t.map(|k| corners[k]),
                    color,
                });
            }
        }
    }
}

/// The line from the reel up the rod and out to `to`, hanging `sag` metres
/// below straight in its middle.
pub fn line(rod: &Rod, to: Vec3, sag: f32, seen: &Seen, veils: &mut Vec<Veil>) {
    let mut up = vec![rod.grip + rod.turn * Vec3::new(0.0, -0.01, -0.095)];
    up.extend(rod.guides().map(|g| g.0));
    seen.line(&up, veils);
    let from = up[up.len() - 1];
    const PARTS: usize = 24;
    let out: Vec<Vec3> = (0..=PARTS)
        .map(|i| {
            let s = i as f32 / PARTS as f32;
            from.lerp(to, s) + Vec3::NEG_Y * (sag * 4.0 * s * (1.0 - s))
        })
        .collect();
    seen.line(&out, veils);
}

/// Where the hands hold the rod, for an eye at `eye` turned to `bearing`.
pub fn grip(eye: Vec3, bearing: f32) -> Vec3 {
    let b = bearing.clamp(-WIDEST * 1.2, WIDEST * 1.2);
    eye + Quat::from_rotation_y(-b) * Vec3::new(-0.15, -0.335, 0.60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_bends_the_tip_toward_the_fish_and_never_stretches_the_rod() {
        let fish = Vec3::new(-4.0, -6.0, 14.0);
        let grip = Vec3::new(0.0, 1.2, 0.0);
        let mut last = f32::INFINITY;
        for load in [0.0, 0.2, 0.5, 1.0] {
            let rod = Rod::new(grip, 0.0, 0.7, fish, load);
            let long: f32 = rod.blank.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!((long - BLANK).abs() < 1e-3, "{long}");
            let far = rod.tip().distance(fish);
            assert!(far < last, "{load}: {far} {last}");
            assert!(rod.blank.iter().all(|p| p.is_finite()));
            last = far;
        }
    }

    #[test]
    fn the_right_of_the_bow_is_the_right_of_the_screen() {
        let view = lightrender::View::look_to(Vec3::ZERO, way(0.0, 0.0), 1.6);
        let [x, _] = view.project(way(0.3, 0.0) * 5.0, [1000, 600]).unwrap();
        assert!(x > 600.0, "{x}");
    }
}

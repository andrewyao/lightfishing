//! The phone as a fishing rod: held by its lower end, its top where the rod
//! goes. Where it points is where the rod points. A quick tip forward or
//! back is a flick, and going round and round turns the reel, whether the
//! top of it draws the circles or the hand carries all of it round.
//!
//! Everything is told by the phone's own clock, so it does not matter how
//! long a reading took to come.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use game::Flick;
use glam::{Quat, Vec2, Vec3};

/// What the phone said of itself at one moment.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Reading {
    /// Seconds on the phone's clock.
    pub at: f64,
    /// Its orientation in degrees, as `deviceorientation` gives it: alpha,
    /// beta, gamma.
    pub turned: [f32; 3],
    /// How its own axes are being pushed, gravity left out, in metres a
    /// second squared: `devicemotion`'s `acceleration`.
    pub pushed: [f32; 3],
}

impl Reading {
    /// How it is held: x east, y north, z up. Its top is its own y.
    fn held(&self) -> Quat {
        let [alpha, beta, gamma] = self.turned.map(f32::to_radians);
        Quat::from_rotation_z(alpha) * Quat::from_rotation_x(beta) * Quat::from_rotation_y(gamma)
    }
}

/// Which flicks mean anything now.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Wants {
    /// Only a cast: drawing the rod back first is no flick.
    #[default]
    Cast,
    Either,
}

/// Seconds a flick's speed is taken over. One reading to the next jumps.
const STEADY: f64 = 0.045;
/// Tipping this fast, in radians a second, may be a flick.
const QUICK: f32 = 5.0;
/// Slower than this and the phone is at rest.
const STIR: f32 = 1.6;
/// The least a flick tips the phone, in radians.
const LEAST: f32 = 0.3;
/// How much more it must tip than turn.
const UPRIGHT: f32 = 1.2;
/// Carried this fast toward or away from the screen, in metres a second, it
/// is flicked without tipping.
const THRUST: f32 = 1.35;
/// Seconds over which a push is forgotten.
const FORGET: f32 = 0.22;
/// A flick as fast as this is as hard as they come.
const HARD: f32 = 14.0;
/// Seconds of rest after a flick. Its recoil comes within them.
const REST: f64 = 0.22;
/// The longest a flick can keep the next one waiting, in seconds.
const WAIT: f64 = 0.7;
/// A flick the other way counts even so, if it is this much faster than the
/// one before it: that was only the backswing.
const BACKSWING: f32 = 1.35;
/// While reeling, a flick must be this much quicker.
const OVER_REEL: f32 = 1.55;

/// The slowest the top moves and still draws a circle, in radians a second,
/// and the least push that carries the phone round one, in metres a second
/// squared.
const DRAWS: f32 = 0.38;
const CARRIES: f32 = 1.6;
/// Between two readings a circle turns no more than this, in radians: more
/// is a movement turning back on itself.
const BEND: f32 = 1.0;
/// Seconds of going round that are looked at, and how far round it must
/// have gone in them for the reel to turn: two thirds of a turn.
const ROUND: f64 = 1.3;
const ENOUGH: f32 = 0.66 * TAU;
/// Seconds since it last went round at which it has stopped.
const STOPPED: f64 = 0.15;
/// How much of its turning must be the one way.
const ONE_WAY: f32 = 0.8;
/// The most the reel turns, in turns a second.
const FASTEST: f32 = 2.5;

/// The rod goes this much farther round than the phone does.
pub(crate) const GAIN: f32 = 1.35;
/// Seconds the heading is smoothed over, and while reeling, so that the
/// circles don't swing the rod about.
const SMOOTH: f32 = 0.06;
const SMOOTH_REELING: f32 = 0.42;
/// Seconds over which straight ahead drifts to where the phone is held,
/// between fish: a phone's idea of north wanders. Held farther off than
/// `ASTRAY`, in radians, it is pointed there on purpose.
const RECENTRE: f32 = 20.0;
const ASTRAY: f32 = 0.12;
/// How much of its length must lie level for its compass to count at all,
/// and to count in full. Steeper, the least sideways lean turns the compass
/// a long way, and tipping past upright turns it about.
const LEVEL: [f32; 2] = [0.35, 0.5];
/// Seconds of readings kept.
const KEPT: f64 = 1.2;

/// One reading, worked out.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Point {
    at: f64,
    tip: Vec3,
    /// How far up it points, in radians.
    up: f32,
    /// Which way round it points, in radians, + to the right, whole turns
    /// and all.
    round: f32,
    /// The push on it, east, north, and up.
    push: Vec3,
}

/// A flick being made.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Making {
    forward: bool,
    peak: f32,
    began: f64,
}

/// A flick made, whose recoil is not to count.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Made {
    forward: bool,
    peak: f32,
    at: f64,
    /// When it was last seen moving.
    stirred: f64,
}

/// How far round something has gone lately: (when, radians + one way).
#[derive(Clone, Debug, Default, PartialEq)]
struct Rounds {
    turns: VecDeque<(f64, f32)>,
}

impl Rounds {
    fn add(&mut self, at: f64, by: f32) {
        self.turns.push_back((at, by));
    }

    /// Turns a second, or 0 if it is not going round.
    fn rate(&mut self, now: f64) -> f32 {
        while self.turns.front().is_some_and(|t| t.0 < now - ROUND) {
            self.turns.pop_front();
        }
        if self.turns.back().is_none_or(|t| t.0 < now - STOPPED) {
            self.turns.clear();
            return 0.0;
        }
        let net: f32 = self.turns.iter().map(|t| t.1).sum();
        let all: f32 = self.turns.iter().map(|t| t.1.abs()).sum();
        if net.abs() < ENOUGH || net.abs() < ONE_WAY * all {
            return 0.0;
        }
        let from = self.turns.front().map_or(now, |t| t.0);
        (net.abs() / TAU / ((now - from) as f32).max(0.25)).min(FASTEST)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    pub wants: Wants,
    /// Which way round the screen is, in radians; `None` until aimed.
    straight: Option<f32>,
    /// How it was last held, and which way round that faces, in radians.
    held: Quat,
    facing: f32,
    been: VecDeque<Point>,
    making: Option<Making>,
    made: Option<Made>,
    /// The circles its top draws, and those it is carried round in.
    drawn: Rounds,
    carried: Rounds,
    /// The axis it is being carried round.
    axis: Vec3,
    reel: f32,
    heading: f32,
    up: f32,
    /// How fast it is being carried toward the screen.
    thrust: f32,
}

/// `angle` the short way round.
fn short(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

impl Phone {
    /// Takes where the phone points now as straight at the screen. It must
    /// point level enough to tell.
    pub fn aim(&mut self) -> bool {
        let Some(p) = self.been.back() else {
            return false;
        };
        if p.tip.truncate().length() < 0.3 {
            return false;
        }
        self.straight = Some(self.facing);
        self.heading = 0.0;
        true
    }

    pub fn aimed(&self) -> bool {
        self.straight.is_some()
    }

    /// Where the rod points, in radians: 0 at the screen, + to the right.
    pub fn heading(&self) -> f32 {
        self.heading
    }

    /// How far up the phone points, in radians.
    pub fn up(&self) -> f32 {
        self.up
    }

    /// How fast the reel turns, in turns a second.
    pub fn reel(&self) -> f32 {
        self.reel
    }

    /// Lets go of it: the phone has stopped speaking.
    pub fn rest(&mut self) {
        let aimed = self.straight;
        *self = Phone {
            straight: aimed,
            heading: self.heading,
            up: self.up,
            wants: self.wants,
            ..Phone::default()
        };
    }

    /// Takes a reading, and says if it finished a flick.
    pub fn read(&mut self, r: Reading) -> Option<Flick> {
        let held = r.held();
        let tip = held * Vec3::Y;
        let last = self.been.back().copied();
        if last.is_some_and(|l| r.at <= l.at) {
            return None;
        }
        // A gap long enough to have missed something starts afresh.
        if last.is_some_and(|l| r.at - l.at > 0.35) {
            self.rest();
        }
        let last = self.been.back().copied();
        let compass = tip.x.atan2(tip.y);
        let round = match last {
            // Pointed straight up it faces no way in particular.
            Some(l) if tip.truncate().length() < 0.12 => l.round,
            Some(l) => l.round + short(compass - l.round),
            None => compass,
        };
        let point = Point {
            at: r.at,
            tip,
            up: tip.z.clamp(-1.0, 1.0).asin(),
            round,
            push: held * Vec3::from(r.pushed),
        };
        self.face(held, compass, last.is_none());
        self.been.push_back(point);
        while self.been.front().is_some_and(|p| p.at < r.at - KEPT) {
            self.been.pop_front();
        }
        let Some(last) = last else {
            self.up = point.up;
            return None;
        };
        let dt = (point.at - last.at) as f32;
        self.go_round(point, last);
        let flick = self.flicked(point, dt);

        let over = if self.reel > 0.0 {
            SMOOTH_REELING
        } else {
            SMOOTH
        };
        let ease = 1.0 - (-dt / over).exp();
        self.up += (point.up - self.up) * ease;
        if let Some(straight) = self.straight {
            let off = short(self.facing - straight);
            if self.wants == Wants::Cast && off.abs() < ASTRAY {
                let drift = 1.0 - (-dt / RECENTRE).exp();
                self.straight = Some(straight + off * drift);
            }
            self.heading += (off * GAIN - self.heading) * ease;
        }
        flick
    }

    /// Follows which way round it faces: by how it turns about the upright,
    /// and by its compass when that can be trusted.
    fn face(&mut self, held: Quat, compass: f32, first: bool) {
        // Past upright its screen faces down and its top points behind.
        let over = (held * Vec3::Z).z < 0.0;
        if first {
            self.facing = compass + if over { PI } else { 0.0 };
        } else {
            let turn = held * self.held.inverse();
            self.facing -= short(2.0 * turn.z.atan2(turn.w));
            if !over {
                let level = (held * Vec3::Y).truncate().length();
                let trust = ((level - LEVEL[0]) / (LEVEL[1] - LEVEL[0])).clamp(0.0, 1.0);
                self.facing += short(compass - self.facing) * trust;
            }
        }
        self.held = held;
    }

    /// Follows the circles, if it is making any.
    fn go_round(&mut self, p: Point, last: Point) {
        let n = self.been.len();
        // Drawn: how the way the top is moving bends.
        if n >= 7 {
            let way = |a: Point, b: Point| {
                let dt = (b.at - a.at) as f32;
                Vec2::new((b.round - a.round) * a.up.cos(), b.up - a.up) / dt.max(1e-3)
            };
            let now = way(self.been[n - 6], p);
            let was = way(self.been[n - 7], last);
            let bend = was.angle_to(now);
            if now.length().min(was.length()) > DRAWS && bend.abs() < BEND {
                self.drawn.add(p.at, bend);
            }
        }
        // Carried: how the push on it goes round.
        let (a, b) = (last.push, p.push);
        if a.length().min(b.length()) > CARRIES {
            let bend = a.angle_between(b);
            if bend < BEND {
                let about = a.cross(b).normalize_or_zero();
                let sign = if about.dot(self.axis) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                self.axis = (self.axis * 0.9 + about * bend).clamp_length_max(1.0);
                self.carried.add(p.at, bend * sign);
            }
        }
        let rate = self.drawn.rate(p.at).max(self.carried.rate(p.at));
        self.reel = if rate > 0.0 && self.reel > 0.0 {
            self.reel + (rate - self.reel) * 0.15
        } else {
            rate
        };
    }

    /// How fast it is flicked, forward +, in the terms of `QUICK`.
    fn flicking(&self, p: Point) -> (f32, bool) {
        let from = self
            .been
            .iter()
            .rev()
            .find(|q| q.at <= p.at - STEADY)
            .copied();
        let Some(from) = from else {
            return (0.0, false);
        };
        let dt = (p.at - from.at) as f32;
        let tipped = (from.up - p.up) / dt;
        let turned = (p.round - from.round) * p.up.cos() / dt;
        // How far it has tipped this way without turning back.
        let mut far = 0.0f32;
        for w in self.been.iter().rev().zip(self.been.iter().rev().skip(1)) {
            let step = w.1.up - w.0.up;
            if step * tipped.signum() < -0.002 {
                break;
            }
            far += step.abs();
        }
        let tips = tipped.abs() > UPRIGHT * turned.abs() && far >= LEAST;
        let thrust = self.thrust / THRUST * QUICK;
        if tips && tipped.abs() >= thrust.abs() {
            (tipped, true)
        } else {
            (thrust, thrust.abs() >= QUICK)
        }
    }

    fn flicked(&mut self, p: Point, dt: f32) -> Option<Flick> {
        let toward = self
            .straight
            .map_or(Vec3::ZERO, |s| Vec3::new(s.sin(), s.cos(), 0.0));
        self.thrust = self.thrust * (-dt / FORGET).exp() + p.push.dot(toward) * dt;
        self.straight?;
        let (speed, counts) = self.flicking(p);
        let forward = speed > 0.0;

        if let Some(made) = &mut self.made {
            if speed.abs() > STIR {
                made.stirred = p.at;
            }
            let rested = p.at - made.stirred >= REST * 0.5 && p.at - made.at >= REST;
            if rested || p.at - made.at > WAIT {
                self.made = None;
            }
        }
        let quick = if self.reel > 0.0 {
            QUICK * OVER_REEL
        } else {
            QUICK
        };
        if counts && speed.abs() >= quick {
            let recoil = self
                .made
                .is_some_and(|m| m.forward == forward || speed.abs() < m.peak * BACKSWING);
            let backswing = self.wants == Wants::Cast && !forward;
            if !recoil && !backswing {
                let new = self.making.is_none_or(|m| m.forward != forward);
                if new {
                    self.making = Some(Making {
                        forward,
                        peak: speed.abs(),
                        began: p.at,
                    });
                }
            }
        }
        let making = self.making.as_mut()?;
        let on = making.forward == forward;
        if on {
            making.peak = making.peak.max(speed.abs());
        }
        // Told of once it slows, or has gone on long enough to judge.
        if on && speed.abs() > making.peak * 0.8 && p.at - making.began < 0.09 {
            return None;
        }
        let Making { forward, peak, .. } = *making;
        self.making = None;
        self.made = Some(Made {
            forward,
            peak,
            at: p.at,
            stirred: p.at,
        });
        self.thrust = 0.0;
        // What the flick drew is no part of a circle.
        self.drawn.turns.clear();
        self.carried.turns.clear();
        self.reel = 0.0;
        let power = ((peak - QUICK) / (HARD - QUICK)).clamp(0.0, 1.0);
        Some(if forward {
            Flick::Forward(power)
        } else {
            Flick::Back(power)
        })
    }
}

/// `text` as a QR code, drawn in SVG: dark squares on a light ground with
/// the quiet border round it that a camera needs.
pub fn qr_svg(text: &str) -> Option<String> {
    use qrcodegen::{QrCode, QrCodeEcc};
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let (n, quiet) = (qr.size(), 4);
    let mut path = String::new();
    for y in 0..n {
        for x in 0..n {
            if qr.get_module(x, y) {
                path.push_str(&format!("M{},{}h1v1h-1z", x + quiet, y + quiet));
            }
        }
    }
    let all = n + 2 * quiet;
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {all} {all}\" \
         shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" \
         fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    /// Where a made-up hand has the phone at a moment: radians to the right
    /// of the screen, radians up, and metres it has been carried: right,
    /// toward the screen, and up.
    #[derive(Copy, Clone, Debug, Default)]
    struct At {
        round: f32,
        up: f32,
        carried: Vec3,
    }

    struct Hand {
        phone: Phone,
        t: f64,
        /// The way the compass has the screen, in degrees.
        screen: f32,
        flicks: Vec<Flick>,
        jitter: u32,
    }

    impl Hand {
        fn new(wants: Wants) -> Hand {
            let mut h = Hand {
                phone: Phone::default(),
                t: 5.0,
                screen: 170.0,
                flicks: Vec::new(),
                jitter: 1,
            };
            h.moves(0.5, |_| held());
            assert!(h.phone.aim());
            h.phone.wants = wants;
            h
        }

        /// A little shake, as every hand has.
        fn shake(&mut self) -> f32 {
            self.jitter = self
                .jitter
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            (self.jitter >> 16) as f32 / 65536.0 - 0.5
        }

        /// One reading, `steep` and leaned `lean` to the right, not turned.
        fn leans(&mut self, steep: f32, lean: f32) {
            let held = Quat::from_rotation_z(-self.screen.to_radians())
                * Quat::from_rotation_y(lean)
                * Quat::from_rotation_x(steep);
            let (alpha, beta, gamma) = held.to_euler(glam::EulerRot::ZXY);
            self.flicks.extend(self.phone.read(Reading {
                at: self.t,
                turned: [alpha, beta, gamma].map(f32::to_degrees),
                pushed: [0.0; 3],
            }));
            self.t += FRAME;
        }

        /// Moves as `path` says for `secs`, given the seconds since.
        fn moves(&mut self, secs: f64, path: impl Fn(f32) -> At) {
            let start = self.t;
            let screen = self.screen.to_radians();
            while self.t - start < secs {
                let t = (self.t - start) as f32;
                let a = path(t);
                let e = 0.01;
                let push = (path(t + e).carried + path(t - e).carried - 2.0 * a.carried) / (e * e);
                let ahead = Vec3::new(screen.sin(), screen.cos(), 0.0);
                let right = ahead.cross(Vec3::Z);
                let world = right * push.x + ahead * push.y + Vec3::Z * push.z;
                let (sa, sb) = (self.shake() * 0.2, self.shake() * 0.2);
                let r = Reading {
                    at: self.t,
                    turned: [
                        (-(a.round + screen)).to_degrees().rem_euclid(360.0) + sa,
                        a.up.to_degrees() + sb,
                        12.0,
                    ],
                    pushed: [0.0; 3],
                };
                let r = Reading {
                    pushed: (r.held().inverse() * world).into(),
                    ..r
                };
                self.flicks.extend(self.phone.read(r));
                self.t += FRAME;
            }
        }
    }

    fn held() -> At {
        At {
            up: 0.5,
            ..At::default()
        }
    }

    fn ease(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Tips by `by` radians in `secs`, recoils a share of it, and settles.
    fn tip(by: f32, secs: f32, recoil: f32) -> impl Fn(f32) -> At {
        move |t| At {
            up: 0.5 + by * (ease(t / secs) - recoil * ease((t - secs) / (secs * 1.3))),
            ..At::default()
        }
    }

    fn circle(turns: f32, radius: f32, round: f32) -> impl Fn(f32) -> At {
        move |t| {
            let a = t * turns * TAU;
            At {
                round: round + radius * a.sin(),
                up: 0.5 + radius * (1.0 - a.cos()),
                ..At::default()
            }
        }
    }

    #[test]
    fn a_flick_each_way_is_told_once_whatever_its_recoil() {
        for (by, forward) in [(-0.8, true), (0.8, false)] {
            for recoil in [0.0, 0.5, 0.9] {
                let mut h = Hand::new(Wants::Either);
                h.moves(1.2, tip(by, 0.13, recoil));
                assert_eq!(h.flicks.len(), 1, "{by} {recoil}: {:?}", h.flicks);
                assert_eq!(matches!(h.flicks[0], Flick::Forward(_)), forward);
            }
        }
    }

    #[test]
    fn a_harder_flick_has_more_power() {
        let power = |secs| {
            let mut h = Hand::new(Wants::Either);
            h.moves(1.0, tip(-0.9, secs, 0.3));
            match h.flicks[..] {
                [Flick::Forward(p)] => p,
                ref f => panic!("{f:?}"),
            }
        };
        assert!(power(0.1) > power(0.2) + 0.2);
    }

    #[test]
    fn one_flick_after_another_are_both_told() {
        let mut h = Hand::new(Wants::Either);
        for _ in 0..3 {
            h.moves(0.8, tip(0.8, 0.14, 1.0));
        }
        assert_eq!(h.flicks.len(), 3, "{:?}", h.flicks);
        assert!(h.flicks.iter().all(|f| matches!(f, Flick::Back(_))));
    }

    #[test]
    fn a_cast_may_be_drawn_back_first() {
        for wants in [Wants::Cast, Wants::Either] {
            let mut h = Hand::new(wants);
            // Back slowly enough to be a backswing, then over and down.
            h.moves(1.4, |t| At {
                up: 0.5 + 0.9 * ease(t / 0.3) - 1.5 * ease((t - 0.34) / 0.17),
                ..At::default()
            });
            assert!(
                matches!(h.flicks.last(), Some(Flick::Forward(_))),
                "{wants:?}: {:?}",
                h.flicks
            );
            if wants == Wants::Cast {
                assert_eq!(h.flicks.len(), 1);
            }
        }
    }

    #[test]
    fn carried_sharply_toward_the_angler_it_is_a_pull() {
        let mut h = Hand::new(Wants::Either);
        h.moves(1.0, |t| At {
            carried: Vec3::new(0.0, -0.35 * ease(t / 0.22), 0.0),
            ..held()
        });
        assert!(matches!(h.flicks[..], [Flick::Back(_)]), "{:?}", h.flicks);
    }

    #[test]
    fn circles_turn_the_reel_as_fast_as_they_go_and_flick_nothing() {
        for turns in [0.6, 1.3, 2.0] {
            for radius in [0.15, 0.3] {
                for way in [1.0, -1.0] {
                    let mut h = Hand::new(Wants::Either);
                    h.moves(3.0, circle(turns * way, radius, 0.0));
                    let reel = h.phone.reel();
                    assert!((reel - turns).abs() < 0.35, "{turns} {radius}: {reel}");
                    assert_eq!(h.flicks, [], "{turns} {radius}");
                    h.moves(0.3, |_| held());
                    assert_eq!(h.phone.reel(), 0.0, "it stops");
                }
            }
        }
    }

    #[test]
    fn carried_round_like_a_crank_it_turns_the_reel_too() {
        for upright in [false, true] {
            let mut h = Hand::new(Wants::Either);
            h.moves(3.0, |t| {
                let a = t * 1.4 * TAU;
                let (x, z) = (0.09 * a.sin(), 0.09 * a.cos());
                At {
                    carried: if upright {
                        Vec3::new(x, 0.0, z)
                    } else {
                        Vec3::new(0.0, x, z)
                    },
                    ..held()
                }
            });
            assert!((h.phone.reel() - 1.4).abs() < 0.35, "{}", h.phone.reel());
            assert_eq!(h.flicks, []);
        }
    }

    #[test]
    fn neither_a_flick_nor_a_sweep_turns_the_reel() {
        let mut h = Hand::new(Wants::Either);
        h.moves(0.7, tip(0.8, 0.13, 0.9));
        assert_eq!(h.phone.reel(), 0.0);
        // Following a fish from side to side and back.
        for _ in 0..200 {
            let from = h.t as f32;
            h.moves(FRAME, |t| At {
                round: 0.6 * ((from + t) * 2.2).sin(),
                up: 0.5 + 0.04 * ((from + t) * 3.1).sin(),
                ..At::default()
            });
            assert_eq!(h.phone.reel(), 0.0);
        }
        assert_eq!(h.flicks.len(), 1);
    }

    #[test]
    fn the_rod_goes_where_the_phone_points_reeling_or_not() {
        let mut h = Hand::new(Wants::Either);
        h.moves(0.6, |t| At {
            round: 0.4 * ease(t / 0.4),
            ..held()
        });
        assert!((h.phone.heading() - 0.4 * GAIN).abs() < 0.05);
        h.moves(3.0, circle(1.4, 0.2, 0.4));
        assert!(h.phone.reel() > 1.0);
        let off = h.phone.heading() - 0.4 * GAIN;
        assert!(off.abs() < 0.12, "{off}");
        // And across north, where the compass starts again.
        let mut h = Hand::new(Wants::Either);
        h.moves(1.0, |t| At {
            round: 0.5 * ease(t),
            ..held()
        });
        assert!((h.phone.heading() - 0.5 * GAIN).abs() < 0.08);
    }

    #[test]
    fn a_pull_while_reeling_still_counts() {
        let mut h = Hand::new(Wants::Either);
        h.moves(2.0, circle(1.0, 0.15, 0.0));
        assert!(h.phone.reel() > 0.7);
        h.moves(0.8, tip(1.0, 0.12, 0.6));
        assert!(matches!(h.flicks[..], [Flick::Back(_)]), "{:?}", h.flicks);
    }

    #[test]
    fn a_rod_held_to_the_side_before_a_cast_stays_there() {
        for wants in [Wants::Cast, Wants::Either] {
            let mut h = Hand::new(wants);
            h.moves(25.0, |t| At {
                round: 0.3 * ease(t),
                ..held()
            });
            let heading = h.phone.heading();
            assert!((heading - 0.3 * GAIN).abs() < 0.03, "{wants:?} {heading}");
        }
    }

    #[test]
    fn a_wandering_compass_is_followed_between_fish_only() {
        for (wants, follows) in [(Wants::Cast, true), (Wants::Either, false)] {
            let mut h = Hand::new(wants);
            h.moves(120.0, |t| At {
                round: 0.3 * t / 120.0,
                ..held()
            });
            let heading = h.phone.heading().abs();
            assert_eq!(heading < 0.1, follows, "{wants:?} {heading}");
        }
    }

    #[test]
    fn pulled_back_past_upright_the_rod_stays_on_its_side() {
        for round in [-0.6, 0.0, 0.2] {
            let mut h = Hand::new(Wants::Either);
            h.moves(0.5, |t| At {
                round: round * ease(t / 0.4),
                ..held()
            });
            for _ in 0..60 {
                let from = h.t;
                h.moves(FRAME, |t| At {
                    round,
                    up: 0.5 + 1.4 * (((from - 5.5) as f32 + t) * PI).sin().abs(),
                    ..At::default()
                });
                let off = h.phone.heading() - round * GAIN;
                assert!(off.abs() < 0.1, "{round}: {off}");
            }
            h.moves(1.0, |_| At { round, ..held() });
            let off = h.phone.heading() - round * GAIN;
            assert!(off.abs() < 0.03, "{round}: {off}");
        }
    }

    #[test]
    fn held_steeply_a_small_lean_does_not_fling_the_rod() {
        let (steep, lean) = (75f32.to_radians(), 10f32.to_radians());
        let mut h = Hand::new(Wants::Either);
        h.moves(0.5, |t| At {
            up: 0.5 + (steep - 0.5) * ease(t / 0.4),
            ..At::default()
        });
        for _ in 0..60 {
            h.leans(steep, 0.0);
        }
        let from = h.phone.heading();
        for i in 0..60 {
            h.leans(steep, lean * ease(i as f32 / 30.0));
        }
        let swung = (h.phone.heading() - from).abs().to_degrees();
        assert!(swung < 10.0, "{swung}");
    }

    #[test]
    fn a_dropped_connection_makes_no_flick() {
        let mut h = Hand::new(Wants::Either);
        h.t += 2.0;
        h.moves(0.5, |_| At {
            up: -0.6,
            ..At::default()
        });
        assert_eq!(h.flicks, []);
        assert!(h.phone.aimed());
    }
}

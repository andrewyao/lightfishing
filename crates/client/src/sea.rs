//! The sea and the light over it: a gentle swell at golden hour. The same
//! `Ocean` that is drawn floats the boat and the lure.

use glam::{Vec2, Vec3};
use lightrender::ocean::{Detail, Ocean, Wave};
use lightrender::{Environment, Grade};

/// How much the machine is asked to draw.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Quality {
    pub const fn detail(self) -> Detail {
        match self {
            Quality::Low => Detail::COARSE,
            Quality::Medium => Detail {
                across: 160,
                out: 190,
                ripples: 4,
            },
            Quality::High | Quality::Ultra => Detail::FINE,
        }
    }

    /// The most pixels it draws, before the browser stretches them to fit.
    pub const fn pixels(self) -> f64 {
        match self {
            Quality::Low => 960.0 * 540.0,
            Quality::Medium => 1440.0 * 810.0,
            Quality::High => 1920.0 * 1080.0,
            Quality::Ultra => 2560.0 * 1440.0,
        }
    }

    pub fn lower(self) -> Option<Quality> {
        match self {
            Quality::Low => None,
            Quality::Medium => Some(Quality::Low),
            Quality::High => Some(Quality::Medium),
            Quality::Ultra => Some(Quality::High),
        }
    }

    pub fn higher(self) -> Option<Quality> {
        match self {
            Quality::Low => Some(Quality::Medium),
            Quality::Medium => Some(Quality::High),
            Quality::High => Some(Quality::Ultra),
            Quality::Ultra => None,
        }
    }
}

/// Degrees round from +X, metres long, metres high, how gathered, where in
/// its swing.
const SWELL: [[f32; 5]; 9] = [
    [250.0, 37.0, 0.26, 0.9, 0.3],
    [272.0, 23.0, 0.15, 1.0, 2.1],
    [231.0, 14.0, 0.085, 1.0, 4.4],
    [293.0, 9.1, 0.06, 1.0, 1.2],
    [218.0, 6.3, 0.044, 0.9, 5.0],
    [265.0, 4.3, 0.032, 0.9, 3.3],
    [312.0, 3.1, 0.022, 0.8, 0.7],
    [200.0, 2.2, 0.015, 0.8, 2.9],
    [241.0, 1.6, 0.010, 0.8, 5.7],
];

/// The sea at `seconds`, with nothing in it.
pub fn ocean(seconds: f64, detail: Detail) -> Ocean {
    static WAVES: std::sync::LazyLock<[Wave; SWELL.len()]> = std::sync::LazyLock::new(|| {
        SWELL.map(|[degrees, length, amplitude, gather, phase]| Wave {
            way: Vec2::from_angle(degrees.to_radians()),
            length,
            amplitude,
            gather,
            phase,
        })
    });
    Ocean {
        waves: WAVES.to_vec(),
        deep: [0.012, 0.05, 0.062],
        glow: [0.02, 0.125, 0.11],
        ripple: 1.0,
        foam: 0.55,
        cloud: 0.55,
        detail,
        hull: None,
        shade: None,
        rings: Vec::new(),
        seconds,
    }
}

/// Toward the sun: low, over the port bow.
pub const SUN: Vec3 = Vec3::new(0.46, 0.215, 1.0);

pub fn environment() -> Environment {
    Environment {
        sky: [0.33, 0.52, 0.71],
        ground: [0.1, 0.16, 0.2],
        sun: SUN,
        sun_color: [1.35, 0.89, 0.48],
        haze: [0.76, 0.6, 0.45, 0.5],
        fog: [150.0, 5200.0],
        grade: Grade {
            contrast: 1.04,
            shadows: [0.97, 1.0, 1.06],
            saturation: 1.04,
            vignette: 0.22,
            bloom: 0.06,
            ..Grade::NONE
        },
        ..Environment::default()
    }
}

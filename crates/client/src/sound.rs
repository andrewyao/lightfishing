//! What the screen plays for each cue, and the sea under it all.

use lightaudio::{Tone, Wave, tone};

use crate::session::Cue;

/// The tones of `cue`.
pub fn tones(cue: Cue) -> &'static [Tone] {
    const CAST: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.32, 0.22)
            .lowpass(2600.0)
            .attack(0.09),
        tone(Wave::Noise, 0.0, 0.0, 0.16, 1.1, 0.05)
            .lowpass(5200.0)
            .attack(0.1),
    ];
    const PLOP: &[Tone] = &[
        tone(Wave::Sine, 420.0, 150.0, 0.0, 0.14, 0.3),
        tone(Wave::Noise, 0.0, 0.0, 0.02, 0.4, 0.14).lowpass(1500.0),
    ];
    const NIBBLE: &[Tone] = &[
        tone(Wave::Sine, 520.0, 300.0, 0.0, 0.09, 0.2),
        tone(Wave::Sine, 480.0, 280.0, 0.16, 0.09, 0.16),
    ];
    const HOOKED: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.8, 0.4).lowpass(1900.0),
        tone(Wave::Sine, 190.0, 60.0, 0.0, 0.4, 0.35),
        tone(Wave::Triangle, 784.0, 784.0, 0.05, 0.22, 0.2),
        tone(Wave::Triangle, 1175.0, 1175.0, 0.2, 0.4, 0.2),
    ];
    const CLICK: &[Tone] = &[
        tone(Wave::Square, 2100.0, 1500.0, 0.0, 0.018, 0.045),
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.02, 0.06).lowpass(5000.0),
    ];
    const PULL: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.26, 0.14)
            .lowpass(1500.0)
            .attack(0.05),
        tone(Wave::Saw, 90.0, 150.0, 0.03, 0.22, 0.05).lowpass(700.0),
    ];
    // Line run off the reel: its drag buzzing.
    const GIVE: &[Tone] = &[
        tone(Wave::Square, 170.0, 95.0, 0.0, 0.75, 0.05).lowpass(2400.0),
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.8, 0.09).lowpass(4200.0),
    ];
    const RUN: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.7, 0.11)
            .lowpass(900.0)
            .attack(0.15),
        tone(Wave::Square, 130.0, 190.0, 0.05, 0.4, 0.025).lowpass(1800.0),
    ];
    const STRAIN: &[Tone] = &[
        tone(Wave::Saw, 310.0, 345.0, 0.0, 0.36, 0.05)
            .lowpass(1300.0)
            .attack(0.1),
        tone(Wave::Saw, 466.0, 520.0, 0.05, 0.3, 0.035)
            .lowpass(1700.0)
            .attack(0.1),
    ];
    const LANDED: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 1.3, 0.5).lowpass(2400.0),
        tone(Wave::Triangle, 523.0, 523.0, 0.35, 0.3, 0.2),
        tone(Wave::Triangle, 659.0, 659.0, 0.5, 0.3, 0.2),
        tone(Wave::Triangle, 784.0, 784.0, 0.65, 0.3, 0.2),
        tone(Wave::Triangle, 1047.0, 1047.0, 0.8, 0.9, 0.22),
    ];
    const BROKE: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.07, 0.6).lowpass(7000.0),
        tone(Wave::Square, 1500.0, 240.0, 0.0, 0.1, 0.16),
        tone(Wave::Triangle, 330.0, 196.0, 0.35, 0.8, 0.16),
    ];
    match cue {
        Cue::Cast => CAST,
        Cue::Plop => PLOP,
        Cue::Nibble => NIBBLE,
        Cue::Hooked => HOOKED,
        Cue::Click => CLICK,
        Cue::Pull => PULL,
        Cue::Give => GIVE,
        Cue::Run => RUN,
        Cue::Strain => STRAIN,
        Cue::Landed => LANDED,
        Cue::Broke => BROKE,
    }
}

/// Seconds between one breath of the sea and the next.
pub const BREATH: f64 = 1.7;

/// The `n`th breath of the sea: long soft noise, each over the last, and
/// water slapping the planks now and then.
pub fn breath(n: u32) -> Vec<Tone> {
    let vary = |by: u32| f32::from(((n.wrapping_mul(2_654_435_761) >> by) & 0xff) as u8) / 255.0;
    let mut tones = vec![
        tone(Wave::Noise, 0.0, 0.0, 0.0, 4.6, 0.05 + 0.03 * vary(3))
            .lowpass(380.0 + 260.0 * vary(9))
            .attack(1.6),
        tone(Wave::Noise, 0.0, 0.0, 0.4, 3.4, 0.012)
            .lowpass(2600.0)
            .attack(1.3),
    ];
    if vary(14) > 0.35 {
        let at = vary(6);
        tones.push(
            tone(Wave::Noise, 0.0, 0.0, at, 0.35, 0.09)
                .lowpass(520.0 + 400.0 * vary(17))
                .attack(0.05),
        );
        tones.push(tone(
            Wave::Sine,
            240.0 + 120.0 * vary(11),
            130.0,
            at + 0.06,
            0.1,
            0.035,
        ));
    }
    tones
}

//! What the screen plays for each cue, and the hum of the alley under it.

use lightaudio::{Tone, Wave, tone};

use crate::session::Cue;

const fn note(hertz: f32, starts: f32, lasts: f32, loud: f32) -> Tone {
    tone(Wave::Triangle, hertz, hertz, starts, lasts, loud)
}

/// The tones of `cue`.
pub fn tones(cue: Cue) -> &'static [Tone] {
    const TURN: &[Tone] = &[note(523.0, 0.0, 0.16, 0.12), note(784.0, 0.12, 0.3, 0.12)];
    const READY: &[Tone] = &[note(1047.0, 0.0, 0.12, 0.08)];
    // Set down on the boards, then rolling away.
    const RELEASE: &[Tone] = &[
        tone(Wave::Sine, 120.0, 55.0, 0.0, 0.18, 0.5),
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.08, 0.25).lowpass(900.0),
        tone(Wave::Noise, 0.0, 0.0, 0.05, 2.6, 0.22)
            .lowpass(300.0)
            .attack(0.2),
        tone(Wave::Sine, 58.0, 46.0, 0.05, 2.4, 0.10).attack(0.2),
    ];
    const GUTTER: &[Tone] = &[
        tone(Wave::Sine, 150.0, 70.0, 0.0, 0.2, 0.4),
        tone(Wave::Noise, 0.0, 0.0, 0.05, 1.4, 0.2)
            .lowpass(620.0)
            .attack(0.05),
        tone(Wave::Triangle, 233.0, 196.0, 0.25, 0.7, 0.10),
    ];
    const RAIL: &[Tone] = &[
        tone(Wave::Sine, 210.0, 110.0, 0.0, 0.16, 0.4),
        tone(Wave::Triangle, 392.0, 523.0, 0.0, 0.14, 0.12),
    ];
    const PINS: &[Tone] = &[
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.16, 0.5).lowpass(3600.0),
        tone(Wave::Triangle, 1240.0, 880.0, 0.0, 0.06, 0.3),
        tone(Wave::Triangle, 930.0, 700.0, 0.03, 0.07, 0.25),
        tone(Wave::Sine, 170.0, 80.0, 0.0, 0.22, 0.4),
    ];
    const PIN: &[Tone] = &[
        tone(Wave::Triangle, 1080.0, 760.0, 0.0, 0.05, 0.13),
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.05, 0.10).lowpass(2800.0),
    ];
    const PIT: &[Tone] = &[
        tone(Wave::Sine, 90.0, 40.0, 0.0, 0.35, 0.45),
        tone(Wave::Noise, 0.0, 0.0, 0.0, 0.3, 0.2).lowpass(420.0),
    ];
    const FELL: &[Tone] = &[note(440.0, 0.0, 0.14, 0.08)];
    const STRIKE: &[Tone] = &[
        tone(Wave::Saw, 131.0, 131.0, 0.0, 0.9, 0.07).lowpass(900.0),
        note(523.0, 0.0, 0.16, 0.2),
        note(659.0, 0.12, 0.16, 0.2),
        note(784.0, 0.24, 0.16, 0.2),
        note(1047.0, 0.36, 0.7, 0.22),
        note(1319.0, 0.36, 0.7, 0.13),
        tone(Wave::Noise, 0.0, 0.0, 0.3, 1.8, 0.16)
            .lowpass(2600.0)
            .attack(0.25),
    ];
    // Two in a row, and more: it goes on up.
    const DOUBLE: &[Tone] = &[
        tone(Wave::Saw, 131.0, 196.0, 0.0, 1.4, 0.08).lowpass(1100.0),
        note(523.0, 0.0, 0.14, 0.2),
        note(659.0, 0.1, 0.14, 0.2),
        note(784.0, 0.2, 0.14, 0.2),
        note(1047.0, 0.3, 0.3, 0.2),
        note(784.0, 0.55, 0.14, 0.2),
        note(1047.0, 0.65, 0.14, 0.2),
        note(1319.0, 0.75, 1.0, 0.22),
        note(1568.0, 0.75, 1.0, 0.14),
        note(2093.0, 0.9, 0.9, 0.08),
        tone(Wave::Noise, 0.0, 0.0, 0.3, 2.6, 0.22)
            .lowpass(2800.0)
            .attack(0.3),
    ];
    const SPARE: &[Tone] = &[
        tone(Wave::Saw, 300.0, 1400.0, 0.0, 0.22, 0.06)
            .lowpass(2400.0)
            .attack(0.05),
        note(587.0, 0.2, 0.18, 0.18),
        note(880.0, 0.34, 0.6, 0.2),
    ];
    const SWEEP: &[Tone] = &[
        tone(Wave::Saw, 62.0, 78.0, 0.0, 1.1, 0.05)
            .lowpass(420.0)
            .attack(0.2),
        tone(Wave::Noise, 0.0, 0.0, 0.6, 0.6, 0.10)
            .lowpass(800.0)
            .attack(0.2),
        tone(Wave::Sine, 130.0, 80.0, 2.1, 0.14, 0.2),
    ];
    const OVER: &[Tone] = &[
        note(523.0, 0.0, 0.3, 0.18),
        note(698.0, 0.25, 0.3, 0.18),
        note(880.0, 0.5, 0.3, 0.18),
        note(1047.0, 0.75, 1.2, 0.2),
        note(698.0, 0.75, 1.2, 0.12),
    ];
    match cue {
        Cue::Turn => TURN,
        Cue::Ready => READY,
        Cue::Release => RELEASE,
        Cue::Gutter => GUTTER,
        Cue::Rail => RAIL,
        Cue::Pins => PINS,
        Cue::Pin => PIN,
        Cue::Pit => PIT,
        Cue::Fell => FELL,
        Cue::Strike(0 | 1) => STRIKE,
        Cue::Strike(_) => DOUBLE,
        Cue::Spare => SPARE,
        Cue::Sweep => SWEEP,
        Cue::Over => OVER,
    }
}

/// Seconds between one breath of the alley's hum and the next.
pub const BREATH: f64 = 2.0;

/// The hum of the place: each breath lies over the last.
pub const HUM: &[Tone] = &[
    tone(Wave::Sine, 60.0, 60.0, 0.0, 4.4, 0.018).attack(1.8),
    tone(Wave::Noise, 0.0, 0.0, 0.0, 4.4, 0.012)
        .lowpass(240.0)
        .attack(1.8),
];

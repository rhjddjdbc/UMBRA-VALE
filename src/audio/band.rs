//! The band: the music of the places, played note by note.
//!
//! Every place that has a score has its own tempo, its own scale and a
//! handful of players, each with an instrument and bars to play. A bar is a
//! line of text, one character a step of the beat:
//!
//! * `.` a rest, `-` the note before goes on; spaces and `|` only help the eye
//! * `0`..`9` a degree of the scale (0 is the tonic, and after the last degree
//!   of the scale comes the tonic again, an octave up); `a`..`g` are the
//!   degrees below the tonic (`a` is the one just under it)
//! * `[024]` a chord: all of them at once
//! * `x` a stroke on a drum, `X` a hard one, `o` a ghost of one
//!
//! Each player keeps his own bars, and they come around by themselves: a
//! melody of eight bars over a drum of one and a bass of four. A player can
//! wait some bars before he comes in, and that is how a piece builds.
//!
//! Every instrument is made from a few ideas, the same ones the sound
//! effects are made from. A struck or plucked thing is a handful of partials,
//! each dying at its own speed (the high ones first), with a tick of noise
//! where the pick or the hammer hits. A held thing (a flute, strings, a
//! choir, brass) is a few detuned oscillators through a filter, with a
//! slow vibrato that starts late, the way a player's does. A drum is a sine
//! that falls in pitch, a second tone for the skin, and a puff of noise.
//!
//! Nothing is recorded and nothing is random but the small things that make
//! it a person playing: the weight of a note, a few milliseconds early or
//! late, a note left out now and then.

#![allow(clippy::needless_range_loop)]

use super::music::Mood;
use super::synth::{hz, Echo, Rng, Svf, SR};
use crate::num::fract;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Who plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inst {
    // plucked and struck
    /// a lute: warm, round
    Lute,
    /// an oud: nasal, dry, it bends into the note
    Oud,
    /// a harp: long and clear
    Harp,
    /// a plucked bass string
    Pizz,
    /// a thumb piano
    Kalimba,
    /// a wooden bar
    Marimba,
    /// a steel tongue drum
    Handpan,
    /// a felt piano
    Piano,
    /// a wine glass: high, cold, slow to start
    Glass,
    /// a great bell, struck
    Bell,
    /// a gong
    Gong,
    /// a block of wood
    Wood,
    /// a music box: a steel tooth, bright and short
    Box,
    // held
    /// a wooden flute with breath
    Flute,
    /// a tin whistle
    Whistle,
    /// strings, legato
    Strings,
    /// strings, short and hard
    Spicc,
    /// a choir on "ah"
    Choir,
    /// a choir on "oo"
    Ooh,
    /// low brass
    Brass,
    /// a bowed bass
    Bowed,
    // drums
    /// a big drum
    Taiko,
    /// a tom, tuned
    Tom,
    /// a frame drum, the deep stroke
    Doum,
    /// a frame drum, the rim
    Tek,
    /// a shaker
    Shaker,
    /// a boom you feel
    Boom,
}

impl Inst {
    #[cfg(test)]
    const ALL: [Inst; 27] = [
        Inst::Lute,
        Inst::Oud,
        Inst::Harp,
        Inst::Pizz,
        Inst::Kalimba,
        Inst::Marimba,
        Inst::Handpan,
        Inst::Piano,
        Inst::Glass,
        Inst::Bell,
        Inst::Gong,
        Inst::Wood,
        Inst::Box,
        Inst::Flute,
        Inst::Whistle,
        Inst::Strings,
        Inst::Spicc,
        Inst::Choir,
        Inst::Ooh,
        Inst::Brass,
        Inst::Bowed,
        Inst::Taiko,
        Inst::Tom,
        Inst::Doum,
        Inst::Tek,
        Inst::Shaker,
        Inst::Boom,
    ];
}

// ---------------------------------------------------------------------
// the instruments
// ---------------------------------------------------------------------

/// A struck or plucked thing.
struct Spec {
    /// partials: (ratio to the pitch, level, seconds it takes to fall by
    /// the factor e, at middle C)
    parts: &'static [(f32, f32, f32)],
    /// the pick or the hammer: (level, Hz) of a tick of noise
    tick: (f32, f32),
    /// a plucked string starts a little sharp (a fraction)
    bend: f32,
    /// seconds to full strength
    att: f32,
    /// the partials go sharp the higher they are (piano strings)
    stretch: f32,
    /// how much faster high notes die than low ones (0: not at all)
    keytrack: f32,
    /// how much of it goes into the echo
    echo: f32,
    /// how much of it goes into the room
    send: f32,
    gain: f32,
}

static LUTE: Spec = Spec {
    parts: &[
        (1.0, 1.0, 1.4),
        (2.0, 0.55, 0.95),
        (3.0, 0.38, 0.65),
        (4.0, 0.2, 0.45),
        (5.0, 0.12, 0.32),
        (6.0, 0.07, 0.24),
    ],
    tick: (0.5, 2200.0),
    bend: 0.007,
    att: 0.002,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.0,
    send: 0.25,
    gain: 0.4,
};
static OUD: Spec = Spec {
    parts: &[
        (1.0, 1.0, 1.0),
        (2.0, 0.85, 0.7),
        (3.0, 0.65, 0.5),
        (4.0, 0.45, 0.36),
        (5.0, 0.3, 0.26),
        (6.0, 0.2, 0.2),
        (7.0, 0.12, 0.15),
    ],
    tick: (0.9, 3000.0),
    bend: 0.012,
    att: 0.0015,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.0,
    send: 0.22,
    gain: 0.54,
};
static HARP: Spec = Spec {
    parts: &[
        (1.0, 1.0, 2.6),
        (2.0, 0.45, 1.8),
        (3.0, 0.25, 1.2),
        (4.0, 0.12, 0.8),
        (5.0, 0.07, 0.5),
    ],
    tick: (0.1, 1800.0),
    bend: 0.002,
    att: 0.004,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.3,
    send: 0.4,
    gain: 0.32,
};
static PIZZ: Spec = Spec {
    parts: &[
        (1.0, 1.0, 0.45),
        (2.0, 0.7, 0.3),
        (3.0, 0.45, 0.2),
        (4.0, 0.3, 0.14),
    ],
    tick: (0.6, 1500.0),
    bend: 0.01,
    att: 0.002,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.0,
    send: 0.2,
    gain: 0.56,
};
static KALIMBA: Spec = Spec {
    parts: &[(1.0, 1.0, 1.0), (5.4, 0.25, 0.16), (2.0, 0.08, 0.5)],
    tick: (0.25, 3500.0),
    bend: 0.0,
    att: 0.001,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.3,
    send: 0.35,
    gain: 0.29,
};
static MARIMBA: Spec = Spec {
    parts: &[(1.0, 1.0, 0.55), (4.0, 0.32, 0.16), (9.9, 0.1, 0.06)],
    tick: (0.2, 700.0),
    bend: 0.0,
    att: 0.002,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.1,
    send: 0.25,
    gain: 0.36,
};
static HANDPAN: Spec = Spec {
    parts: &[
        (1.0, 1.0, 1.8),
        (2.0, 0.55, 1.2),
        (3.0, 0.16, 0.7),
        (4.05, 0.05, 0.4),
    ],
    tick: (0.1, 1200.0),
    bend: 0.0015,
    att: 0.003,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.3,
    send: 0.4,
    gain: 0.3,
};
static PIANO: Spec = Spec {
    parts: &[
        (1.0, 1.0, 2.4),
        (2.0, 0.65, 1.8),
        (3.0, 0.42, 1.2),
        (4.0, 0.28, 0.8),
        (5.0, 0.17, 0.55),
        (6.0, 0.11, 0.4),
        (7.0, 0.06, 0.3),
    ],
    tick: (0.3, 900.0),
    bend: 0.0,
    att: 0.003,
    stretch: 0.0004,
    keytrack: 0.6,
    echo: 0.1,
    send: 0.35,
    gain: 0.4,
};
static GLASS: Spec = Spec {
    parts: &[(1.0, 1.0, 2.8), (2.0, 0.14, 1.3), (3.0, 0.04, 0.8)],
    tick: (0.0, 1000.0),
    bend: 0.0,
    att: 0.09,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.4,
    send: 0.6,
    gain: 0.23,
};
static BELL: Spec = Spec {
    parts: &[
        (0.5, 0.45, 2.4),
        (1.0, 1.0, 1.9),
        (1.2, 0.55, 1.5),
        (1.5, 0.3, 1.2),
        (2.0, 0.5, 1.4),
        (2.5, 0.2, 0.8),
        (3.0, 0.14, 0.6),
        (4.0, 0.09, 0.4),
    ],
    tick: (0.2, 2000.0),
    bend: 0.0,
    att: 0.002,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.2,
    send: 0.55,
    gain: 0.46,
};
static GONG: Spec = Spec {
    parts: &[
        (1.0, 1.0, 2.6),
        (1.47, 0.7, 2.2),
        (2.09, 0.55, 1.8),
        (2.56, 0.45, 1.5),
        (3.2, 0.3, 1.2),
        (4.25, 0.2, 0.9),
        (5.1, 0.12, 0.7),
    ],
    tick: (0.1, 1500.0),
    bend: 0.0,
    att: 0.03,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.1,
    send: 0.6,
    gain: 0.45,
};
static BOX: Spec = Spec {
    // a steel tooth: its overtones sit far above the note and die at once
    parts: &[
        (1.0, 1.0, 1.5),
        (5.27, 0.28, 0.27),
        (7.27, 0.25, 0.27),
        (0.5, 0.1, 1.5),
    ],
    tick: (0.0, 1000.0),
    bend: 0.0,
    att: 0.0025,
    stretch: 0.0,
    keytrack: 0.0,
    echo: 0.6,
    send: 0.35,
    gain: 0.325,
};
static WOOD: Spec = Spec {
    parts: &[(1.0, 1.0, 0.06), (2.35, 0.55, 0.035), (5.2, 0.25, 0.02)],
    tick: (0.5, 2500.0),
    bend: 0.0,
    att: 0.0007,
    stretch: 0.0,
    keytrack: 0.6,
    echo: 0.0,
    send: 0.15,
    gain: 1.0,
};

fn spec(i: Inst) -> Option<&'static Spec> {
    Some(match i {
        Inst::Lute => &LUTE,
        Inst::Oud => &OUD,
        Inst::Harp => &HARP,
        Inst::Pizz => &PIZZ,
        Inst::Kalimba => &KALIMBA,
        Inst::Marimba => &MARIMBA,
        Inst::Handpan => &HANDPAN,
        Inst::Piano => &PIANO,
        Inst::Glass => &GLASS,
        Inst::Bell => &BELL,
        Inst::Gong => &GONG,
        Inst::Wood => &WOOD,
        Inst::Box => &BOX,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// a sine with two overtones: a flute
    Sine,
    /// a sawtooth, to be filtered
    Saw,
}

/// A held thing.
struct Sus {
    shape: Shape,
    /// the overtones of the sine (second, third)
    over: (f32, f32),
    /// how many oscillators, and how far they are apart (cents)
    nv: usize,
    detune: f32,
    att: f32,
    rel: f32,
    /// vibrato: (Hz, depth in semitones, seconds before it starts)
    vib: (f32, f32, f32),
    /// low-pass: (cut-off as a multiple of the pitch, lowest, highest Hz);
    /// a multiple of 0 means none
    low: (f32, f32, f32),
    /// the filter opens at the start: (by how much, seconds)
    open: (f32, f32),
    /// voice formants: (Hz, Q, level); a level of 0 means none
    formants: [(f32, f32, f32); 3],
    breath: f32,
    send: f32,
    gain: f32,
}

const NO_FORMANTS: [(f32, f32, f32); 3] = [(0.0, 1.0, 0.0); 3];

static FLUTE: Sus = Sus {
    shape: Shape::Sine,
    over: (0.22, 0.07),
    nv: 1,
    detune: 0.0,
    att: 0.07,
    rel: 0.18,
    vib: (5.1, 0.14, 0.3),
    low: (0.0, 0.0, 0.0),
    open: (0.0, 0.1),
    formants: NO_FORMANTS,
    breath: 0.1,
    send: 0.35,
    gain: 0.17,
};
static WHISTLE: Sus = Sus {
    shape: Shape::Sine,
    over: (0.04, 0.0),
    nv: 1,
    detune: 0.0,
    att: 0.05,
    rel: 0.12,
    vib: (5.8, 0.2, 0.25),
    low: (0.0, 0.0, 0.0),
    open: (0.0, 0.1),
    formants: NO_FORMANTS,
    breath: 0.04,
    send: 0.35,
    gain: 0.17,
};
static STRINGS: Sus = Sus {
    shape: Shape::Saw,
    over: (0.0, 0.0),
    nv: 3,
    detune: 9.0,
    att: 0.8,
    rel: 0.9,
    vib: (5.0, 0.07, 0.7),
    low: (3.0, 700.0, 3200.0),
    open: (0.0, 0.1),
    formants: NO_FORMANTS,
    breath: 0.0,
    send: 0.35,
    gain: 0.85,
};
static SPICC: Sus = Sus {
    shape: Shape::Saw,
    over: (0.0, 0.0),
    nv: 2,
    detune: 6.0,
    att: 0.012,
    rel: 0.07,
    vib: (0.0, 0.0, 9.0),
    low: (5.0, 900.0, 4500.0),
    open: (0.0, 0.1),
    formants: NO_FORMANTS,
    breath: 0.0,
    send: 0.2,
    gain: 0.32,
};
static CHOIR: Sus = Sus {
    shape: Shape::Saw,
    over: (0.0, 0.0),
    nv: 3,
    detune: 14.0,
    att: 0.55,
    rel: 0.9,
    vib: (5.5, 0.18, 0.35),
    low: (0.0, 0.0, 0.0),
    open: (0.0, 0.1),
    formants: [(800.0, 7.0, 1.0), (1150.0, 9.0, 0.55), (2900.0, 10.0, 0.25)],
    breath: 0.0,
    send: 0.5,
    gain: 1.0,
};
static OOH: Sus = Sus {
    shape: Shape::Saw,
    over: (0.0, 0.0),
    nv: 3,
    detune: 14.0,
    att: 0.6,
    rel: 0.9,
    vib: (5.3, 0.16, 0.4),
    low: (0.0, 0.0, 0.0),
    open: (0.0, 0.1),
    formants: [(350.0, 6.0, 1.0), (800.0, 8.0, 0.3), (2700.0, 10.0, 0.05)],
    breath: 0.0,
    send: 0.5,
    gain: 0.97,
};
static BRASS: Sus = Sus {
    shape: Shape::Saw,
    over: (0.0, 0.0),
    nv: 2,
    detune: 5.0,
    att: 0.05,
    rel: 0.18,
    vib: (5.0, 0.08, 0.35),
    low: (2.0, 250.0, 4200.0),
    open: (3.5, 0.12),
    formants: NO_FORMANTS,
    breath: 0.0,
    send: 0.3,
    gain: 0.4,
};
static BOWED: Sus = Sus {
    shape: Shape::Saw,
    over: (0.0, 0.0),
    nv: 2,
    detune: 4.0,
    att: 0.5,
    rel: 0.7,
    vib: (4.8, 0.06, 0.5),
    low: (2.5, 160.0, 1400.0),
    open: (0.0, 0.1),
    formants: NO_FORMANTS,
    breath: 0.0,
    send: 0.2,
    gain: 0.7,
};

fn held(i: Inst) -> Option<&'static Sus> {
    Some(match i {
        Inst::Flute => &FLUTE,
        Inst::Whistle => &WHISTLE,
        Inst::Strings => &STRINGS,
        Inst::Spicc => &SPICC,
        Inst::Choir => &CHOIR,
        Inst::Ooh => &OOH,
        Inst::Brass => &BRASS,
        Inst::Bowed => &BOWED,
        _ => return None,
    })
}

/// A drum.
struct Drum {
    /// the head starts this many times above its pitch and falls
    f0: f32,
    /// seconds the pitch takes to fall
    td: f32,
    /// the body dies in this many seconds (by the factor e), at level `body`
    tau: f32,
    body: f32,
    /// a second tone: (ratio, level, tau)
    skin: (f32, f32, f32),
    /// the noise: level, centre Hz, Q (0: a low-pass), tau, attack
    noise: f32,
    nf: f32,
    nq: f32,
    ntau: f32,
    natt: f32,
    send: f32,
    gain: f32,
}

static TAIKO: Drum = Drum {
    f0: 1.9,
    td: 0.03,
    tau: 0.34,
    body: 1.0,
    skin: (1.58, 0.28, 0.12),
    noise: 0.7,
    nf: 700.0,
    nq: 0.7,
    ntau: 0.03,
    natt: 0.001,
    send: 0.3,
    gain: 0.67,
};
static TOM: Drum = Drum {
    f0: 1.45,
    td: 0.045,
    tau: 0.22,
    body: 1.0,
    skin: (1.9, 0.15, 0.08),
    noise: 0.3,
    nf: 1200.0,
    nq: 0.0,
    ntau: 0.02,
    natt: 0.001,
    send: 0.3,
    gain: 0.81,
};
static DOUM: Drum = Drum {
    f0: 1.5,
    td: 0.03,
    tau: 0.16,
    body: 1.0,
    skin: (2.2, 0.2, 0.05),
    noise: 0.35,
    nf: 900.0,
    nq: 1.0,
    ntau: 0.03,
    natt: 0.001,
    send: 0.25,
    gain: 0.96,
};
static TEK: Drum = Drum {
    f0: 1.0,
    td: 0.01,
    tau: 0.01,
    body: 0.0,
    skin: (1.0, 0.0, 0.01),
    noise: 1.0,
    nf: 3200.0,
    nq: 1.3,
    ntau: 0.025,
    natt: 0.0008,
    send: 0.2,
    gain: 1.4,
};
static SHAKER: Drum = Drum {
    f0: 1.0,
    td: 0.01,
    tau: 0.01,
    body: 0.0,
    skin: (1.0, 0.0, 0.01),
    noise: 1.0,
    nf: 7000.0,
    nq: 0.8,
    ntau: 0.045,
    natt: 0.012,
    send: 0.15,
    gain: 1.0,
};
static BOOM: Drum = Drum {
    f0: 1.5,
    td: 0.25,
    tau: 0.9,
    body: 1.0,
    skin: (2.0, 0.6, 0.5),
    noise: 0.3,
    nf: 150.0,
    nq: 0.0,
    ntau: 0.6,
    natt: 0.002,
    send: 0.5,
    gain: 0.51,
};

fn drum(i: Inst) -> Option<&'static Drum> {
    Some(match i {
        Inst::Taiko => &TAIKO,
        Inst::Tom => &TOM,
        Inst::Doum => &DOUM,
        Inst::Tek => &TEK,
        Inst::Shaker => &SHAKER,
        Inst::Boom => &BOOM,
        _ => return None,
    })
}

// ---------------------------------------------------------------------
// one note
// ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Struck,
    Held,
    Drum,
}

/// A note being played: where it is in its life and what it is made of.
#[derive(Clone, Copy)]
struct Note {
    on: bool,
    kind: Kind,
    /// seconds since it began; below zero it has not begun
    t: f32,
    /// seconds in all
    end: f32,
    /// seconds the key stays down (held things)
    hold: f32,
    f: f32,
    amp: f32,
    gl: f32,
    gr: f32,
    send: f32,
    echo: f32,
    ph: [f32; 8],
    lv: [f32; 8],
    dc: [f32; 8],
    rt: [f32; 8],
    np: usize,
    /// a struck note: each partial's step of phase, and the bend (its bits)
    /// it was worked out for
    inc: [f32; 8],
    inc_for: Option<u32>,
    svf: [Svf; 4],
    rng: Rng,
    k: u32,
    aux: f32,
    pd: f32,
    tick: f32,
    inv_att: f32,
    sus: Option<&'static Sus>,
    drum: Option<&'static Drum>,
}

impl Note {
    fn idle() -> Note {
        Note {
            on: false,
            kind: Kind::Struck,
            t: 0.0,
            end: 0.0,
            hold: 0.0,
            f: 440.0,
            amp: 0.0,
            gl: 0.7,
            gr: 0.7,
            send: 0.0,
            echo: 0.0,
            ph: [0.0; 8],
            lv: [0.0; 8],
            dc: [1.0; 8],
            rt: [1.0; 8],
            np: 0,
            inc: [0.0; 8],
            inc_for: None,
            svf: [Svf::default(); 4],
            rng: Rng::new(1),
            k: 0,
            aux: 0.0,
            pd: 1.0,
            tick: 0.0,
            inv_att: 1000.0,
            sus: None,
            drum: None,
        }
    }

    /// A note of an instrument at a pitch (Hz), `vel` for how hard it is
    /// played and `hold` for how long the key stays down.
    fn start(inst: Inst, f: f32, vel: f32, hold: f32, seed: u32) -> Note {
        let mut n = Note::idle();
        n.on = true;
        n.f = f;
        n.rng = Rng::new(seed);
        for p in n.ph.iter_mut() {
            *p = n.rng.f();
        }
        if let Some(sp) = spec(inst) {
            n.kind = Kind::Struck;
            // low strings ring longer than high ones
            let slow = (262.0 / f).powf(sp.keytrack).clamp(0.35, 1.5);
            let bright = (0.55 + 0.45 * vel).min(1.1);
            let norm: f32 = sp.parts.iter().map(|p| p.1).sum();
            let mut longest = 0.0f32;
            for (i, &(r, a, tau)) in sp.parts.iter().enumerate().take(8) {
                let r = r * (1.0 + sp.stretch * r * r).sqrt();
                if f * r > SR * 0.42 {
                    break;
                }
                let tau = tau * slow;
                n.rt[i] = r;
                n.lv[i] = a / norm * bright.powi(i as i32);
                n.dc[i] = (-1.0 / (SR * tau)).exp();
                n.np = i + 1;
                longest = longest.max(tau);
            }
            n.end = 6.5 * longest;
            n.amp = vel * sp.gain;
            n.tick = sp.tick.0;
            n.svf[0].set(sp.tick.1, 1.2);
            n.aux = sp.bend;
            n.inv_att = 1.0 / sp.att.max(1e-4);
            n.send = sp.send;
            n.echo = sp.echo;
        } else if let Some(sp) = held(inst) {
            n.kind = Kind::Held;
            n.sus = Some(sp);
            n.hold = hold.max(sp.att);
            n.end = n.hold + sp.rel;
            n.amp = vel * sp.gain;
            n.send = sp.send;
            // oscillators a few cents apart, so that they beat and chorus
            let c = sp.detune / 1200.0;
            for v in 0..sp.nv.min(8) {
                let o = if sp.nv == 1 {
                    0.0
                } else {
                    (v as f32 / (sp.nv - 1) as f32 - 0.5) * 2.0 * c
                };
                n.rt[v] = 2f32.powf(o);
            }
            if sp.formants[0].2 > 0.0 {
                for (i, &(fh, q, _)) in sp.formants.iter().enumerate() {
                    n.svf[i].set(fh, q);
                }
            }
            if sp.breath > 0.0 {
                n.svf[3].set((f * 3.0).clamp(500.0, 6000.0), 1.5);
            }
        } else if let Some(dr) = drum(inst) {
            n.kind = Kind::Drum;
            n.drum = Some(dr);
            n.amp = vel * dr.gain;
            n.send = dr.send;
            n.aux = 1.0;
            n.pd = (-1.0 / (SR * dr.td.max(1e-3))).exp();
            n.lv[0] = dr.body;
            n.dc[0] = (-1.0 / (SR * dr.tau)).exp();
            n.lv[1] = dr.skin.1;
            n.dc[1] = (-1.0 / (SR * dr.skin.2)).exp();
            n.lv[2] = 1.0;
            n.dc[2] = (-1.0 / (SR * dr.ntau)).exp();
            n.svf[0].set(dr.nf, if dr.nq > 0.0 { dr.nq } else { 0.7 });
            n.end = 6.5 * dr.tau.max(dr.skin.2).max(dr.ntau).max(0.03);
        }
        n
    }

    /// The next sample.
    #[inline]
    fn frame(&mut self) -> f32 {
        if self.t < 0.0 {
            self.t += 1.0 / SR;
            return 0.0;
        }
        let x = match self.kind {
            Kind::Struck => self.struck(),
            Kind::Held => self.held(),
            Kind::Drum => self.hit(),
        };
        self.t += 1.0 / SR;
        self.k = self.k.wrapping_add(1);
        if self.t > self.end {
            self.on = false;
        }
        x * self.amp
    }

    fn struck(&mut self) -> f32 {
        let bend = 1.0 + self.aux;
        self.aux *= 0.9996;
        // a partial's step changes only with the bend, and most strings have
        // none: worked out again only when the bend is another
        if self.inc_for != Some(bend.to_bits()) {
            self.inc_for = Some(bend.to_bits());
            for i in 0..self.np {
                self.inc[i] = self.f * self.rt[i] * bend / SR;
            }
        }
        let mut s = 0.0;
        for i in 0..self.np {
            self.ph[i] = fract(self.ph[i] + self.inc[i]);
            s += (TAU * self.ph[i]).sin() * self.lv[i];
            self.lv[i] *= self.dc[i];
        }
        if self.tick > 1e-4 {
            let (_, b) = self.svf[0].run(self.rng.bi());
            s += b * self.tick;
            self.tick *= 0.9955;
        }
        s * (self.t * self.inv_att).min(1.0)
    }

    fn held(&mut self) -> f32 {
        let sp = match self.sus {
            Some(s) => s,
            None => return 0.0,
        };
        let t = self.t;
        let e = if t < sp.att {
            let x = t / sp.att;
            x * x * (3.0 - 2.0 * x)
        } else if t < self.hold {
            1.0
        } else {
            let u = (t - self.hold) / sp.rel;
            if u >= 1.0 {
                0.0
            } else {
                (1.0 - u) * (-3.0 * u).exp()
            }
        };
        // the player's vibrato comes in after he has settled on the note
        self.ph[7] = fract(self.ph[7] + sp.vib.0 / SR);
        let depth = ((t - sp.vib.2) * 2.0).clamp(0.0, 1.0);
        let fm = self.f * (1.0 + sp.vib.1 * depth * (TAU * self.ph[7]).sin() * 0.05776);
        let mut x = 0.0;
        match sp.shape {
            Shape::Sine => {
                self.ph[0] = fract(self.ph[0] + fm / SR);
                let p = TAU * self.ph[0];
                x = p.sin() + sp.over.0 * (2.0 * p).sin() + sp.over.1 * (3.0 * p).sin();
            }
            Shape::Saw => {
                for v in 0..sp.nv {
                    self.ph[v] = fract(self.ph[v] + fm * self.rt[v] / SR);
                    x += 2.0 * self.ph[v] - 1.0;
                }
                x /= sp.nv as f32;
            }
        }
        if sp.formants[0].2 > 0.0 {
            // a throat: three resonances shape the buzz into a vowel
            let mut y = 0.0;
            for i in 0..3 {
                let (_, b) = self.svf[i].run(x);
                y += b * sp.formants[i].2 / sp.formants[i].1;
            }
            x = y * 3.0;
        } else if sp.low.0 > 0.0 {
            if self.k & 31 == 0 {
                let open = 1.0 + sp.open.0 * (-t / sp.open.1.max(1e-3)).exp();
                let c = (sp.low.0 * self.f * open).clamp(sp.low.1, sp.low.2);
                self.svf[0].set(c, 0.8);
            }
            x = self.svf[0].run(x).0;
        }
        if sp.breath > 0.0 {
            let (_, b) = self.svf[3].run(self.rng.bi());
            x += b * sp.breath * (1.0 + 2.5 * (-t / 0.05).exp());
        }
        x * e
    }

    fn hit(&mut self) -> f32 {
        let dr = match self.drum {
            Some(d) => d,
            None => return 0.0,
        };
        let mut s = 0.0;
        if dr.body > 0.0 {
            let f = self.f * (1.0 + (dr.f0 - 1.0) * self.aux);
            self.aux *= self.pd;
            self.ph[0] = fract(self.ph[0] + f / SR);
            s += (TAU * self.ph[0]).sin() * self.lv[0];
            self.lv[0] *= self.dc[0];
            if dr.skin.1 > 0.0 {
                self.ph[1] = fract(self.ph[1] + f * dr.skin.0 / SR);
                s += (TAU * self.ph[1]).sin() * self.lv[1];
                self.lv[1] *= self.dc[1];
            }
        }
        if dr.noise > 0.0 {
            let (lo, bp) = self.svf[0].run(self.rng.bi());
            let y = if dr.nq > 0.0 { bp } else { lo };
            s += y * dr.noise * (self.t / dr.natt).min(1.0) * self.lv[2];
            self.lv[2] *= self.dc[2];
        }
        s
    }
}

// ---------------------------------------------------------------------
// the scores
// ---------------------------------------------------------------------

/// One player: an instrument and its bars.
pub struct Track {
    pub inst: Inst,
    /// the bars, one string each; they come around again and again
    pub bars: &'static [&'static str],
    /// octaves above the tonic's
    pub oct: i32,
    pub gain: f32,
    pub pan: f32,
    /// the chance that a written note is played
    pub chance: f32,
    /// the bar he comes in
    pub enter: u32,
}

const fn play(inst: Inst, bars: &'static [&'static str]) -> Track {
    Track {
        inst,
        bars,
        oct: 0,
        gain: 1.0,
        pan: 0.0,
        chance: 1.0,
        enter: 0,
    }
}

impl Track {
    const fn oct(mut self, o: i32) -> Track {
        self.oct = o;
        self
    }
    const fn gain(mut self, g: f32) -> Track {
        self.gain = g;
        self
    }
    const fn pan(mut self, p: f32) -> Track {
        self.pan = p;
        self
    }
    const fn chance(mut self, c: f32) -> Track {
        self.chance = c;
        self
    }
    const fn enter(mut self, b: u32) -> Track {
        self.enter = b;
        self
    }
}

/// A piece: tempo, scale, players.
pub struct Score {
    /// beats a minute
    pub bpm: f32,
    /// steps in a beat (2: eighths, 3: a beat of three, 4: sixteenths)
    pub sub: u32,
    /// steps in a bar
    pub bar: u32,
    /// the MIDI note of the tonic
    pub root: f32,
    pub scale: &'static [i32],
    /// how late the odd steps come (a fraction of a step)
    pub swing: f32,
    /// how loud the piece is among the others
    pub level: f32,
    /// seconds it takes to come in
    pub fade: f32,
    pub tracks: &'static [Track],
}

/// The scales, in semitones above the tonic.
const MINOR: &[i32] = &[0, 2, 3, 5, 7, 8, 10];
const PHRYGIAN: &[i32] = &[0, 1, 3, 5, 7, 8, 10];
const LOCRIAN: &[i32] = &[0, 1, 3, 5, 6, 8, 10];
const DOUBLE_HARMONIC: &[i32] = &[0, 1, 4, 5, 7, 8, 11];
const MAJOR_PENTA: &[i32] = &[0, 2, 4, 7, 9];
const MINOR_PENTA: &[i32] = &[0, 3, 5, 7, 10];
const DORIAN: &[i32] = &[0, 2, 3, 5, 7, 9, 10];
const HUNGARIAN: &[i32] = &[0, 2, 3, 6, 7, 8, 11];
const WHOLE: &[i32] = &[0, 2, 4, 6, 8, 10];
const LYDIAN: &[i32] = &[0, 2, 4, 6, 7, 9, 11];
const MAJOR: &[i32] = &[0, 2, 4, 5, 7, 9, 11];
/// The King's: a minor with the seventh raised, and a gap of three half
/// steps in it.
const HARMONIC_MINOR: &[i32] = &[0, 2, 3, 5, 7, 8, 11];
/// The Mere's: a dorian with a fourth that is too sharp.
const UKRAINIAN_DORIAN: &[i32] = &[0, 2, 3, 6, 7, 9, 10];
/// The Burrower's: eight notes, half and whole steps in turn.
const HALF_WHOLE: &[i32] = &[0, 1, 3, 4, 6, 7, 9, 10];

/// Umbra Village: a lullaby on a lute with a flute over it, in six eight.
/// The flute begins with the first four notes of the music box's lullaby.
static VILLAGE: Score = Score {
    bpm: 54.0,
    sub: 3,
    bar: 6,
    root: 50.0,
    scale: DORIAN,
    swing: 0.0,
    level: 1.0,
    fade: 2.5,
    tracks: &[
        // the lute rocks: root, third, fifth, octave, and back
        play(
            Inst::Lute,
            &[
                "024742", "a13631", "357535", "024742", "024742", "a13631", "357535", "0.4.7.",
            ],
        )
        .gain(0.9)
        .pan(-0.25),
        play(
            Inst::Lute,
            &[
                "0.....", "a.....", "3.....", "0.....", "0.....", "a.....", "3.....", "0.....",
            ],
        )
        .oct(-1)
        .gain(0.7),
        play(
            Inst::Flute,
            &[
                "0-2-10", "1-3-21", "4-5-43", "2--0--", "4-7-65", "6-8-76", "5-7-54", "2-1-0-",
            ],
        )
        .oct(1)
        .gain(0.85)
        .pan(0.2)
        .chance(0.97)
        .enter(2),
        play(
            Inst::Strings,
            &["[024]-----", "[a13]-----", "[357]-----", "[024]-----"],
        )
        .gain(0.3)
        .enter(4),
        play(Inst::Doum, &["x..o..", "x..o.o", "x..o..", "x..oxo"])
            .gain(0.5)
            .enter(6),
    ],
};

/// Ysh, the waking god: a drum that gallops, short strings that snarl a
/// half step and a leap of three, low brass, and a choir that comes in once
/// the fight is on.
static YSH: Score = Score {
    bpm: 144.0,
    sub: 4,
    bar: 16,
    root: 38.0,
    scale: DOUBLE_HARMONIC,
    swing: 0.0,
    level: 1.15,
    fade: 0.5,
    tracks: &[
        play(
            Inst::Taiko,
            &[
                "X..x..x.X..x..x.",
                "X..x..x.X..x..x.",
                "X..x..x.X..x..x.",
                "X..x..x.X.xxxxXx",
            ],
        ),
        play(Inst::Tom, &["....x.......x...", "....x.....x.x..."])
            .oct(1)
            .gain(0.6)
            .pan(0.3)
            .enter(1),
        play(Inst::Shaker, &["X.x.x.x.X.x.x.x."])
            .gain(0.35)
            .pan(-0.4)
            .enter(2),
        play(
            Inst::Spicc,
            &[
                "0010001000100100",
                "0010001000100100",
                "0012001200120210",
                "0012001234343210",
            ],
        )
        .oct(1)
        .gain(0.5)
        .pan(-0.3),
        play(
            Inst::Brass,
            &[
                "0---0---1-------",
                "0---0---2---1---",
                "0---0---1-------",
                "4---3---2---1---",
            ],
        )
        .oct(1)
        .gain(0.55)
        .pan(-0.1)
        .enter(2),
        play(
            Inst::Choir,
            &[
                "[04]---------------",
                "[04]---------------",
                "[15]---------------",
                "[04]---------------",
            ],
        )
        .oct(2)
        .gain(0.5)
        .enter(4),
        play(
            Inst::Boom,
            &[
                "X...............",
                "................",
                "................",
                "................",
            ],
        )
        .gain(0.9)
        .enter(4),
        play(Inst::Bowed, &["[04]---------------"]).gain(0.45),
    ],
};

/// Nhal, who keeps the water: whole tones, no home to come back to, a harp
/// that ripples up and down, drums that roll in six eight, a bell that
/// tolls under the water and a choir on a tritone.
static NHAL: Score = Score {
    bpm: 96.0,
    sub: 3,
    bar: 6,
    root: 45.0,
    scale: WHOLE,
    swing: 0.0,
    level: 1.25,
    fade: 0.5,
    tracks: &[
        play(Inst::Harp, &["012345", "543210", "024531", "531420"])
            .oct(2)
            .gain(0.65)
            .pan(0.2),
        play(Inst::Tom, &["X.x.xx", "X..x.x", "X.xX.x", "X..xxx"])
            .gain(0.8)
            .pan(-0.2),
        play(Inst::Tom, &["..x...", "....x.", ".x...x", "...x.."])
            .oct(1)
            .gain(0.45)
            .pan(0.35)
            .enter(2),
        play(
            Inst::Glass,
            &["[03]-----", "[14]-----", "[25]-----", "[03]-----"],
        )
        .oct(2)
        .gain(0.45)
        .enter(2),
        play(
            Inst::Ooh,
            &["[03]-----", "[03]-----", "[14]-----", "[25]-----"],
        )
        .oct(1)
        .gain(0.4)
        .enter(4),
        play(Inst::Bell, &["0.....", "......", "......", "......"])
            .gain(0.7)
            .enter(3),
        play(Inst::Bowed, &["[0]-----"]).oct(-1).gain(0.4),
    ],
};

/// The drought: a lone oud, a goblet drum like a slow pulse, a thin flute
/// far off, and space between them. Nothing to hide the heat.
static DROUGHT: Score = Score {
    bpm: 66.0,
    sub: 2,
    bar: 8,
    root: 50.0,
    scale: HUNGARIAN,
    swing: 0.0,
    level: 1.0,
    fade: 2.5,
    tracks: &[
        play(
            Inst::Oud,
            &[
                "4...3.2.", "1.0.....", "0.2.3.4.", "5...4.32", "4.3.2.10", "..0.....", "2.3.4.56",
                "7.......",
            ],
        )
        .gain(2.0)
        .pan(-0.15)
        .chance(0.92),
        play(
            Inst::Doum,
            &["x.......", "x...o...", "x.......", "x...o.o."],
        )
        .gain(1.5)
        .enter(1),
        play(Inst::Tek, &[".......o", "........", "...o....", "........"])
            .gain(0.6)
            .enter(3)
            .chance(0.7),
        play(
            Inst::Flute,
            &["7-------", "6-----4-", "5-------", "4-------"],
        )
        .oct(1)
        .gain(1.3)
        .pan(0.25)
        .chance(0.85)
        .enter(4),
    ],
};

/// A fight against the dark, anywhere: the music of the place steps back.
/// D minor at a hurried pace; a drum kit of two hand drums and a shaker, a
/// staccato figure that never lets go of the tonic, brass that answers it,
/// and after a few bars an oud that sings over the top. It builds, as a
/// fight does.
static FIGHT: Score = Score {
    bpm: 132.0,
    sub: 4,
    bar: 16,
    root: 50.0,
    scale: MINOR,
    swing: 0.0,
    level: 1.0,
    fade: 0.5,
    tracks: &[
        play(
            Inst::Tom,
            &[
                "X...x...X...x...",
                "X...x..xX...x.x.",
                "X...x...X...x...",
                "X...x.x.X.x.xxxx",
            ],
        )
        .gain(0.9),
        play(
            Inst::Tek,
            &[
                "....x.......x...",
                "....x..o....x.o.",
                "....x.......x...",
                "....x.o.....x.xx",
            ],
        )
        .gain(0.8)
        .pan(0.2),
        play(Inst::Shaker, &["X.x.x.x.X.x.x.x."])
            .gain(0.4)
            .pan(-0.35)
            .enter(1),
        play(
            Inst::Spicc,
            &[
                "0.0.0.0.0.0.2.0.",
                "0.0.0.0.3.3.2.1.",
                "0.0.0.0.0.0.2.0.",
                "5.5.4.4.3.3.2.1.",
            ],
        )
        .gain(0.55)
        .pan(-0.2),
        play(
            Inst::Brass,
            &[
                "[04]--.....[04]-......",
                "[04]--.....[03]-......",
                "[04]--.....[04]-......",
                "[05]--...[04]-[03]-[02]-[01]---",
            ],
        )
        .gain(0.5)
        .pan(0.1)
        .enter(2),
        play(Inst::Bowed, &["[04]---------------"])
            .oct(-1)
            .gain(0.4)
            .enter(2),
        play(
            Inst::Oud,
            &[
                "4--4-5-4--2-1-0-",
                "2--2-3-2--1-0-a-",
                "4--4-5-4--7-6-5-",
                "4---3---2---1-0-",
            ],
        )
        .oct(1)
        .gain(1.3)
        .pan(0.25)
        .enter(4),
        play(
            Inst::Boom,
            &[
                "X...............",
                "................",
                "................",
                "................",
            ],
        )
        .gain(0.7),
    ],
};

/// The Barrow King: a dirge for a king who will not lie down. A drum
/// marches, a bell tolls, brass sings the chords of a funeral in G with the
/// raised seventh, a choir of the dead joins, and bones click when he
/// calls for his men.
static KING: Score = Score {
    bpm: 84.0,
    sub: 2,
    bar: 8,
    root: 43.0,
    scale: HARMONIC_MINOR,
    swing: 0.0,
    level: 1.1,
    fade: 0.5,
    tracks: &[
        play(
            Inst::Taiko,
            &["X...x...", "X...x...", "X...x...", "X.x.xxXx"],
        )
        .gain(0.9),
        play(
            Inst::Brass,
            &[
                "[024]-------",
                "[579]-------",
                "[357]-------",
                "[468]-------",
            ],
        )
        .gain(0.55)
        .pan(-0.1),
        play(
            Inst::Bell,
            &["0.......", "........", "0.......", "........"],
        )
        .oct(1)
        .gain(0.7)
        .pan(0.3),
        play(Inst::Bowed, &["[04]-------"]).oct(-1).gain(0.5),
        play(
            Inst::Brass,
            &["4---567-", "7---.-5-", "7---5---", "6---4-6-"],
        )
        .oct(1)
        .gain(0.55)
        .pan(0.15)
        .enter(2),
        play(
            Inst::Choir,
            &[
                "[024]-------",
                "[579]-------",
                "[357]-------",
                "[468]-------",
            ],
        )
        .oct(1)
        .gain(0.5)
        .enter(4),
        play(
            Inst::Wood,
            &["........", "..7.5.77", "........", ".6.4.6.."],
        )
        .oct(2)
        .gain(0.35)
        .pan(-0.3)
        .enter(3),
        play(
            Inst::Boom,
            &["X.......", "........", "........", "........"],
        )
        .gain(0.8),
    ],
};

/// The Mother of the Mere: a waltz under the water. The bass plucks its
/// one, a harp strikes the other two, a bell tolls in the drowned Nave, and
/// a lullaby sung by women who have been dead a long time has a note in it
/// that does not belong.
static MERE: Score = Score {
    bpm: 96.0,
    sub: 2,
    bar: 6,
    root: 52.0,
    scale: UKRAINIAN_DORIAN,
    swing: 0.0,
    level: 1.2,
    fade: 0.5,
    tracks: &[
        play(Inst::Pizz, &["0.....", "1.....", "0.....", "4....."])
            .oct(-1)
            .gain(0.9)
            .pan(-0.2),
        play(
            Inst::Harp,
            &[
                "..[024].[024].",
                "..[135].[135].",
                "..[024].[024].",
                "..[468].[468].",
            ],
        )
        .gain(0.8)
        .pan(0.2),
        play(Inst::Tom, &["X.....", "......", "X.x...", "......"])
            .oct(-1)
            .gain(0.5),
        play(Inst::Ooh, &["4--2--", "3--1--", "2-1-0-", "1---.."])
            .oct(1)
            .gain(0.55)
            .pan(-0.1)
            .enter(2),
        play(Inst::Bell, &["0.....", "......", "......", "......"])
            .gain(0.7)
            .pan(0.3)
            .enter(1),
        play(
            Inst::Glass,
            &["[046]-----", "[135]-----", "[046]-----", "[246]-----"],
        )
        .oct(2)
        .gain(0.4)
        .enter(4),
        play(Inst::Bowed, &["[04]-----"]).oct(-1).gain(0.4).enter(2),
    ],
};

/// The Burrower: seven eights, two and two and three, as a thing that
/// digs. Pick strokes on stone, a bowed grind a semitone wide, a staccato
/// figure that crawls up and down a scale of half and whole steps, low
/// brass, and an oud that finds the way out.
static BURROWER: Score = Score {
    bpm: 140.0,
    sub: 2,
    bar: 7,
    root: 41.0,
    scale: HALF_WHOLE,
    swing: 0.0,
    level: 1.0,
    fade: 0.5,
    tracks: &[
        play(Inst::Tom, &["X.x.X.x", "X.x.Xxx", "X.x.X.x", "X.xxX.x"]).gain(0.9),
        play(Inst::Wood, &["7.7.7.7", "7.7.7.5", "7.7.7.7", "5.5.5.7"])
            .oct(1)
            .gain(0.4)
            .pan(0.3),
        play(Inst::Bowed, &["[01]------"]).gain(0.5).pan(-0.2),
        play(Inst::Spicc, &["0.1.0.3", "0.1.2.1", "0.1.0.3", "4.3.2.1"])
            .oct(1)
            .gain(0.55)
            .pan(-0.3)
            .enter(1),
        play(Inst::Brass, &["0---1--", "0---2--", "0---1--", "3---1--"])
            .gain(0.5)
            .enter(2),
        play(Inst::Boom, &["X......", ".......", ".......", "......."]).gain(0.8),
        play(Inst::Gong, &["0......", ".......", ".......", "......."])
            .gain(0.5)
            .pan(0.4)
            .enter(4),
        play(Inst::Oud, &["0.3.4.6", "7.6.4.3", "4.6.7.9", "7.6.4.3"])
            .oct(1)
            .gain(1.2)
            .pan(0.25)
            .enter(4),
    ],
};

/// The title: the lullaby on a music box, D minor, and strings under it
/// that hardly move. (One step is half a beat, a bar is eight beats, the
/// lullaby is five bars: four of tune and one of silence.)
static TITLE: Score = Score {
    bpm: 66.0,
    sub: 2,
    bar: 16,
    root: 62.0,
    scale: MINOR,
    swing: 0.0,
    level: 1.6,
    fade: 2.5,
    tracks: &[
        play(Inst::Box, &LULLABY).oct(1).gain(1.25).chance(0.93),
        play(
            Inst::Strings,
            &[
                "[024]---------------",
                "[b02]---------------",
                "[024]---------------",
                "[ca1]---------------",
                "[024]---------------",
            ],
        )
        .oct(-1)
        .gain(0.22)
        .enter(1),
    ],
};

/// The bars of the lullaby, in the degrees of D around the D above the
/// root's: the same bars in D major are the dawn.
const LULLABY: [&str; 5] = [
    "0-2-1-0-c-----..",
    "b-c-d-c-g-----..",
    "2-3-4-2-1---0---",
    "a-b-c-d-c-------",
    "................",
];

/// The dawn: the lullaby in D major, a harp under it, strings and a choir:
/// it has come right.
static DAWN: Score = Score {
    bpm: 66.0,
    sub: 2,
    bar: 16,
    root: 62.0,
    scale: MAJOR,
    swing: 0.0,
    level: 1.0,
    fade: 2.5,
    tracks: &[
        play(Inst::Box, &LULLABY).oct(1).gain(1.0).chance(0.95),
        play(
            Inst::Harp,
            &[
                "0.2.4.7.4.2.4.2.",
                "3.5.7.5.3.5.7.5.",
                "0.2.4.7.4.2.4.7.",
                "4.6.8.6.4.6.8.6.",
                "0.2.4.7.9.7.4.2.",
            ],
        )
        .oct(-1)
        .gain(0.7)
        .pan(-0.2),
        play(
            Inst::Strings,
            &[
                "[024]---------------",
                "[357]---------------",
                "[024]---------------",
                "[468]---------------",
                "[024]---------------",
            ],
        )
        .oct(-1)
        .gain(0.35),
        play(
            Inst::Ooh,
            &[
                "[04]---------------",
                "[35]---------------",
                "[04]---------------",
                "[46]---------------",
                "[04]---------------",
            ],
        )
        .gain(0.4)
        .enter(2),
    ],
};

/// Duskwood at night, Phrygian: a low flute that hesitates, a half step
/// down and back, a slow drum like something walking, a bowed bass that
/// grinds now and then, and a string plucked in the dark.
static FOREST: Score = Score {
    bpm: 52.0,
    sub: 2,
    bar: 8,
    root: 50.0,
    scale: PHRYGIAN,
    swing: 0.0,
    level: 1.3,
    fade: 2.5,
    tracks: &[
        play(
            Inst::Flute,
            &[
                "0---1-0-", "........", "2---1---", "0-------", "4---3-1-", "........", "1---0---",
                "........",
            ],
        )
        .oct(1)
        .gain(1.0)
        .pan(0.2)
        .chance(0.9),
        play(
            Inst::Doum,
            &["x.......", "x.......", "x...o...", "x......."],
        )
        .oct(-1)
        .gain(0.45),
        play(
            Inst::Bowed,
            &["[0]-------", "[0]-------", "[0]-------", "[01]-------"],
        )
        .oct(-1)
        .gain(0.45),
        play(
            Inst::Pizz,
            &[
                "0.......", "........", "..3.....", "........", "........", "1.......", "........",
                "......4.",
            ],
        )
        .gain(0.7)
        .pan(-0.3)
        .chance(0.85),
    ],
};

/// The Barrow, the Nave, the Mine, Locrian: a bell that tolls low and far
/// apart, taps on stone, two bowed notes a half step apart that beat in the
/// dark, and now and then a tritone in the strings.
static DUNGEON: Score = Score {
    bpm: 40.0,
    sub: 2,
    bar: 8,
    root: 45.0,
    scale: LOCRIAN,
    swing: 0.0,
    level: 1.0,
    fade: 3.0,
    tracks: &[
        play(
            Inst::Bell,
            &["0.......", "........", "5.......", "........"],
        )
        .gain(0.9)
        .chance(0.9),
        play(
            Inst::Wood,
            &[
                "........", "..x.....", "........", "......x.", "........", "x.......", "........",
                "...x....",
            ],
        )
        .oct(2)
        .gain(0.45)
        .pan(-0.4)
        .chance(0.8),
        play(
            Inst::Bowed,
            &["[01]-------", "[01]-------", "[03]-------", "[01]-------"],
        )
        .gain(0.5),
        play(Inst::Strings, &["[04]-------", "........"])
            .oct(1)
            .gain(0.28)
            .enter(2),
        play(
            Inst::Pizz,
            &[
                "....1...", "........", "........", "3.......", "........", "........", "....6...",
                "........",
            ],
        )
        .oct(1)
        .gain(0.5)
        .pan(0.4),
    ],
};

/// The Hollow Spire: no rhythm at all. A choir on a tritone, glass that
/// rings high and alone, a gong now and then.
static SPIRE: Score = Score {
    bpm: 48.0,
    sub: 2,
    bar: 8,
    root: 50.0,
    scale: LOCRIAN,
    swing: 0.0,
    level: 1.0,
    fade: 3.0,
    tracks: &[
        play(
            Inst::Ooh,
            &["[04]-------", "[04]-------", "[15]-------", "[04]-------"],
        )
        .oct(1)
        .gain(0.45),
        play(
            Inst::Glass,
            &[
                "........", "3.......", "........", "....1...", "6.......", "........", "........",
                "2.......",
            ],
        )
        .oct(2)
        .gain(0.6)
        .pan(0.4)
        .chance(0.9),
        play(
            Inst::Gong,
            &["0.......", "........", "........", "........"],
        )
        .gain(0.5)
        .enter(2),
    ],
};

/// The morning: a harp that runs up and down a pentatonic scale, a thumb
/// piano with the tune, a tin whistle that answers, a shaker and a soft
/// drum. Light, quick, in four.
static MORNING: Score = Score {
    bpm: 96.0,
    sub: 2,
    bar: 8,
    root: 62.0,
    scale: MAJOR_PENTA,
    swing: 0.0,
    level: 1.0,
    fade: 2.5,
    tracks: &[
        play(
            Inst::Harp,
            &["02474242", "13464343", "02353232", "03247423"],
        )
        .oct(-1)
        .gain(0.7)
        .pan(-0.2),
        play(
            Inst::Kalimba,
            &[
                "0.2.3.4.", "5...4.3.", "2.3.2.1.", "0...2.3.", "4.5.7.5.", "4...3.2.", "3.4.3.2.",
                "0.......",
            ],
        )
        .gain(1.0)
        .pan(0.3),
        play(
            Inst::Whistle,
            &["5---7---", "........", "4---3---", "........"],
        )
        .gain(0.6)
        .pan(-0.3)
        .chance(0.85)
        .enter(4),
        play(Inst::Shaker, &["o.x.o.x."])
            .gain(0.35)
            .pan(0.4)
            .enter(2),
        play(Inst::Doum, &["x...o..."]).oct(-1).gain(0.4).enter(4),
    ],
};

/// The Windward Heath: long breaths of a bowed fifth, a whistle with a
/// tune that leaps, a soft drum, in three.
static HEATH: Score = Score {
    bpm: 76.0,
    sub: 2,
    bar: 6,
    root: 45.0,
    scale: MINOR_PENTA,
    swing: 0.0,
    level: 1.0,
    fade: 2.5,
    tracks: &[
        play(Inst::Bowed, &["[03]-----"]).gain(0.5),
        play(
            Inst::Whistle,
            &[
                "3-----", "2-1-0-", "1-----", "0-----", "4-3-2-", "3-----", "2-1-3-", "0-----",
            ],
        )
        .oct(2)
        .gain(0.9)
        .pan(0.2)
        .chance(0.92)
        .enter(1),
        play(Inst::Doum, &["x.....", "x...o.", "x.....", "x.o.o."]).gain(0.4),
    ],
};

/// The Fen: a lazy shuffle in triplets, a plucked bass that walks, a
/// marimba that plays three over four, a wooden tick, a drum that plops.
static FEN: Score = Score {
    bpm: 78.0,
    sub: 3,
    bar: 12,
    root: 50.0,
    scale: DORIAN,
    swing: 0.0,
    level: 1.4,
    fade: 2.5,
    tracks: &[
        play(Inst::Pizz, &["0.02..4.42..", "3.35..4.42.."])
            .oct(-1)
            .gain(0.8),
        play(
            Inst::Marimba,
            &[
                "4.2.0.1.2.0.",
                "3.1.0.b.0.1.",
                "4.5.4.2.0.2.",
                "0.....2.1.0.",
            ],
        )
        .oct(1)
        .gain(0.9)
        .pan(0.2),
        play(Inst::Wood, &["x.....x.....", "o.....x....."])
            .oct(2)
            .gain(0.5)
            .pan(-0.4),
        play(Inst::Tom, &["......x.....", "............"])
            .oct(-1)
            .gain(0.5)
            .enter(2),
    ],
};

/// The open world at night: a steel tongue drum with a slow tune, strings
/// on open fifths, a flute far off.
static NIGHT: Score = Score {
    bpm: 58.0,
    sub: 2,
    bar: 8,
    root: 50.0,
    scale: MINOR_PENTA,
    swing: 0.0,
    level: 1.35,
    fade: 2.5,
    tracks: &[
        play(
            Inst::Handpan,
            &["0.2.3.2.", "4.3.2.1.", "0.2.3.5.", "4.3.2.0."],
        )
        .oct(1)
        .gain(0.9)
        .pan(0.1),
        play(
            Inst::Strings,
            &["[03]-------", "[24]-------", "[03]-------", "[14]-------"],
        )
        .gain(0.3),
        play(
            Inst::Flute,
            &[
                "........", "2-------", "........", "........", "........", "0-------", "........",
                "........",
            ],
        )
        .oct(1)
        .gain(0.55)
        .pan(-0.4)
        .chance(0.85)
        .enter(4),
    ],
};

/// The Wellspring: whole tones, slow, nothing that beats. Glass, a choir
/// on a chord that has no ground, chimes.
static DEEP: Score = Score {
    bpm: 40.0,
    sub: 2,
    bar: 8,
    root: 52.0,
    scale: WHOLE,
    swing: 0.0,
    level: 1.0,
    fade: 3.0,
    tracks: &[
        play(
            Inst::Glass,
            &[
                "0-------", "........", "3-------", "........", "1-------", "........", "4-------",
                "........",
            ],
        )
        .oct(2)
        .gain(0.7)
        .pan(0.3),
        play(
            Inst::Ooh,
            &[
                "[024]-------",
                "[135]-------",
                "[024]-------",
                "[135]-------",
            ],
        )
        .oct(1)
        .gain(0.4)
        .enter(2),
        play(
            Inst::Bell,
            &["5.....3.", "........", "2.......", "........"],
        )
        .oct(2)
        .gain(0.5)
        .pan(-0.3)
        .chance(0.9)
        .enter(2),
    ],
};

/// Death: a bell, and strings that go down five steps, one breath each.
static DEATH: Score = Score {
    bpm: 40.0,
    sub: 2,
    bar: 8,
    root: 50.0,
    scale: MINOR,
    swing: 0.0,
    level: 1.1,
    fade: 1.5,
    tracks: &[
        play(Inst::Bell, &["0.......", "........"]).gain(0.95),
        play(
            Inst::Strings,
            &[
                "4-------", "3-------", "2-------", "1-------", "0-------", "........",
            ],
        )
        .gain(0.35)
        .enter(1),
    ],
};

/// The rain: a felt piano, slowly, in Lydian, with a tune above and strings
/// beneath.
static RAIN: Score = Score {
    bpm: 56.0,
    sub: 2,
    bar: 8,
    root: 55.0,
    scale: LYDIAN,
    swing: 0.0,
    level: 1.25,
    fade: 2.5,
    tracks: &[
        play(
            Inst::Piano,
            &["0.2.4.7.", "1.3.5.8.", "2.4.6.9.", "0.4.2.7."],
        )
        .gain(0.7)
        .pan(-0.15),
        play(
            Inst::Piano,
            &["7...5...", "6...4...", "5...3...", "2......."],
        )
        .oct(1)
        .gain(0.75)
        .pan(0.2)
        .chance(0.95),
        play(
            Inst::Strings,
            &[
                "[024]-------",
                "[135]-------",
                "[246]-------",
                "[024]-------",
            ],
        )
        .gain(0.28),
    ],
};

/// The score of a mood, if the mood has a band.
fn score(m: Mood) -> Option<&'static Score> {
    Some(match m {
        Mood::Silent => return None,
        Mood::Title => &TITLE,
        Mood::Village => &VILLAGE,
        Mood::Forest => &FOREST,
        Mood::Dungeon => &DUNGEON,
        Mood::Spire => &SPIRE,
        Mood::Boss => &YSH,
        Mood::Morning => &MORNING,
        Mood::Heath => &HEATH,
        Mood::Fen => &FEN,
        Mood::Night => &NIGHT,
        Mood::Drought => &DROUGHT,
        Mood::Deep => &DEEP,
        Mood::Nhal => &NHAL,
        Mood::Fight => &FIGHT,
        Mood::King => &KING,
        Mood::Mere => &MERE,
        Mood::Burrower => &BURROWER,
        Mood::Death => &DEATH,
        Mood::Ending => &DAWN,
        Mood::Rain => &RAIN,
    })
}

// ---------------------------------------------------------------------
// reading the bars
// ---------------------------------------------------------------------

/// One step of a bar.
#[derive(Clone, Copy, Default)]
struct Cell {
    /// how many notes (0: a rest)
    n: u8,
    deg: [i8; 4],
    /// how hard
    acc: f32,
    /// how many steps it lasts
    len: u8,
}

fn degree(c: char) -> Option<i8> {
    match c {
        '0'..='9' => Some((c as u8 - b'0') as i8),
        'a'..='g' => Some(-((c as u8 - b'a') as i8) - 1),
        _ => None,
    }
}

/// A bar of text as steps; too short is filled with rests, too long cut.
fn parse_bar(s: &str, steps: usize) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::with_capacity(steps);
    // the last note, and whether a "-" would still prolong it
    let mut last = 0usize;
    let mut open = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if out.len() >= steps {
            break;
        }
        match c {
            ' ' | '|' => {}
            '-' => {
                if open {
                    out[last].len = out[last].len.saturating_add(1);
                }
                out.push(Cell::default());
            }
            '[' => {
                let mut cell = Cell {
                    acc: 1.0,
                    len: 1,
                    ..Cell::default()
                };
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                    if let Some(v) = degree(d) {
                        if cell.n < 4 {
                            cell.deg[cell.n as usize] = v;
                            cell.n += 1;
                        }
                    }
                }
                last = out.len();
                open = true;
                out.push(cell);
            }
            'x' | 'X' | 'o' => {
                let acc = match c {
                    'X' => 1.35,
                    'o' => 0.5,
                    _ => 1.0,
                };
                last = out.len();
                open = true;
                out.push(Cell {
                    n: 1,
                    deg: [0; 4],
                    acc,
                    len: 1,
                });
            }
            c => {
                if let Some(v) = degree(c) {
                    last = out.len();
                    open = true;
                    out.push(Cell {
                        n: 1,
                        deg: [v, 0, 0, 0],
                        acc: 1.0,
                        len: 1,
                    });
                } else {
                    // a rest, or anything else: nothing is played
                    open = false;
                    out.push(Cell::default());
                }
            }
        }
    }
    out.resize(steps, Cell::default());
    out
}

/// How many steps a bar of text says it has (for checking the scores).
#[cfg(test)]
fn count_steps(s: &str) -> usize {
    let mut n = 0;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '|' => {}
            '[' => {
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                }
                n += 1;
            }
            _ => n += 1,
        }
    }
    n
}

/// The pitch (Hz) of a degree of the scale, `oct` octaves up.
fn pitch(sc: &Score, deg: i32, oct: i32) -> f32 {
    let n = sc.scale.len() as i32;
    let semis = sc.scale[deg.rem_euclid(n) as usize] + 12 * deg.div_euclid(n) + 12 * oct;
    hz(sc.root + semis as f32)
}

/// A player's bars, read.
struct Plan {
    track: &'static Track,
    bars: Vec<Vec<Cell>>,
}

/// One note to be struck: pitch, force, place, how late and how long.
struct Hit {
    f: f32,
    vel: f32,
    pan: f32,
    delay: f32,
    hold: f32,
}

/// How loud the band is: its place among the weather and the drone.
const LEVEL: f32 = 0.2;

/// One piece as it is being played: its score, its bars read, where it is.
/// Two of them play when one place gives way to another: the old one goes
/// out as the new one comes in.
struct Seq {
    score: &'static Score,
    plan: Vec<Plan>,
    /// when the next step is due
    next: f64,
    /// steps played since the piece began
    step: u64,
    /// how far in it has come (0..1), over `fade_secs`
    fade: f32,
    fade_secs: f32,
    /// how much of it is left (1..0) once it is being replaced
    out: f32,
    out_secs: f32,
}

impl Seq {
    fn new(sc: &'static Score, start: f64, fade_secs: f32, first_bar: u32) -> Seq {
        let plan = sc
            .tracks
            .iter()
            .map(|tr| Plan {
                track: tr,
                bars: tr
                    .bars
                    .iter()
                    .map(|b| parse_bar(b, sc.bar as usize))
                    .collect(),
            })
            .collect();
        Seq {
            score: sc,
            plan,
            next: start,
            step: first_bar as u64 * sc.bar as u64,
            fade: 0.0,
            fade_secs: fade_secs.max(0.05),
            out: 1.0,
            out_secs: 1.0,
        }
    }

    /// How loud its notes are now. In and out run on a quarter of a sine
    /// each, so that two pieces crossing do not dip in the middle.
    fn gain(&self) -> f32 {
        (self.fade * FRAC_PI_2).sin() * (self.out * FRAC_PI_2).sin()
    }
}

pub struct Band {
    rng: Rng,
    notes: Vec<Note>,
    /// the piece that plays, and the one it is replacing
    cur: Option<Seq>,
    old: Option<Seq>,
    muted: bool,
    /// the band's own volume, gliding to `want`
    gain: f32,
    want: f32,
    clear: bool,
    /// the echo of the bells
    echo: Echo,
}

impl Band {
    pub fn new(seed: u32) -> Band {
        Band {
            rng: Rng::new(seed ^ 0x5BD1_E995),
            notes: vec![Note::idle(); 40],
            cur: None,
            old: None,
            muted: false,
            gain: 1.0,
            want: 1.0,
            clear: false,
            echo: Echo::new(0.43, 0.42),
        }
    }

    /// Whether a mood has a band at all.
    #[cfg(test)]
    pub fn plays(m: Mood) -> bool {
        score(m).is_some()
    }

    /// A new place: its piece begins at its first bar, while the old piece
    /// goes out over `xfade` seconds (and the notes still ringing ring out).
    pub fn set_mood(&mut self, m: Mood, now: f64, xfade: f32) {
        let fade = score(m).map_or(0.0, |sc| sc.fade).max(xfade);
        self.begin(m, now, xfade, fade, 0);
    }

    /// A cut, as in a film: the piece comes in at once, at a bar where the
    /// players are all in, and the old one is soon gone.
    pub fn cut_to(&mut self, m: Mood, now: f64, xfade: f32, bar: u32) {
        self.begin(m, now, xfade, xfade, bar);
    }

    fn begin(&mut self, m: Mood, now: f64, xfade: f32, fade: f32, bar: u32) {
        let sc = score(m);
        let same = match (&self.cur, sc) {
            (Some(a), Some(b)) => std::ptr::eq(a.score, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.old = self.cur.take().map(|mut s| {
            s.out_secs = xfade.max(0.05);
            s
        });
        self.cur = sc.map(|sc| Seq::new(sc, now + 0.15, fade, bar));
    }

    /// The band is silent on its own while one of the sounds of a place
    /// is played alone (the sound gallery).
    pub fn mute(&mut self, on: bool) {
        self.muted = on;
        self.want = if on { 0.0 } else { 1.0 };
        if on {
            self.clear = true;
        }
    }

    /// Every 256 samples: the steps that fall in the next stretch of time
    /// are played.
    pub fn control(&mut self, now: f64) {
        let block = 256.0 / SR as f64;
        let dt = block as f32;
        if let Some(s) = self.old.as_mut() {
            s.out -= dt / s.out_secs;
        }
        if self.old.as_ref().is_some_and(|s| s.out <= 0.0) {
            self.old = None;
        }
        if self.muted {
            return;
        }
        // each piece is taken out of the band while it is played, so that
        // the band can be borrowed to strike its notes
        for old in [true, false] {
            let seq = if old {
                self.old.take()
            } else {
                self.cur.take()
            };
            let Some(mut s) = seq else {
                continue;
            };
            s.fade = (s.fade + dt / s.fade_secs).min(1.0);
            self.run(&mut s, now, block);
            if old {
                self.old = Some(s);
            } else {
                self.cur = Some(s);
            }
        }
    }

    /// The steps of one piece that fall in the next stretch of time.
    fn run(&mut self, s: &mut Seq, now: f64, block: f64) {
        let sc = s.score;
        let step_dur = 60.0 / sc.bpm as f64 / sc.sub as f64;
        if s.next < now - 0.5 {
            s.next = now;
        }
        while s.next < now + block {
            let late = if sc.swing > 0.0 && s.step % 2 == 1 {
                sc.swing as f64 * step_dur
            } else {
                0.0
            };
            let delay = (s.next + late - now).max(0.0) as f32;
            self.fire(s, delay, step_dur as f32);
            s.step += 1;
            s.next += step_dur;
        }
    }

    /// Play what is written at this step.
    fn fire(&mut self, s: &Seq, delay: f32, step_dur: f32) {
        let sc = s.score;
        let bar_i = (s.step / sc.bar as u64) as u32;
        let at = (s.step % sc.bar as u64) as usize;
        let phase = at % sc.sub as usize;
        let on_beat = phase == 0;
        let gain = s.gain();
        for ti in 0..s.plan.len() {
            let tr = s.plan[ti].track;
            if bar_i < tr.enter {
                continue;
            }
            let nb = s.plan[ti].bars.len();
            let cell = s.plan[ti].bars[bar_i as usize % nb][at];
            if cell.n == 0 {
                continue;
            }
            if tr.chance < 1.0 && self.rng.f() > tr.chance {
                continue;
            }
            for k in 0..cell.n as usize {
                let f = pitch(sc, cell.deg[k] as i32, tr.oct);
                // a hand is never quite the same twice, and the beat
                // is felt: the notes between are a little lighter
                let vel =
                    cell.acc * (0.86 + 0.28 * self.rng.f()) * if on_beat { 1.0 } else { 0.82 };
                let hold = (cell.len as f32 * step_dur * 0.97).max(0.04);
                let early = self.rng.bi() * 0.004;
                let pan = (tr.pan + self.rng.bi() * 0.06).clamp(-1.0, 1.0);
                let hit = Hit {
                    f,
                    vel,
                    pan,
                    delay: (delay + early).max(0.0),
                    hold,
                };
                self.spawn(tr, sc.level * gain, hit);
            }
        }
    }

    fn spawn(&mut self, tr: &Track, sc_level: f32, hit: Hit) {
        let Hit {
            f,
            vel,
            pan,
            delay,
            hold,
        } = hit;
        // a free place, or else the note that has been ringing longest
        let mut k = 0;
        let mut oldest = -1.0f32;
        for (i, n) in self.notes.iter().enumerate() {
            if !n.on {
                k = i;
                break;
            }
            if n.t > oldest {
                oldest = n.t;
                k = i;
            }
        }
        let seed = self.rng.u();
        let mut n = Note::start(tr.inst, f, vel, hold, seed);
        n.t = -delay;
        n.amp *= tr.gain * sc_level * LEVEL;
        let a = (pan + 1.0) * 0.25 * PI;
        n.gl = a.cos();
        n.gr = a.sin();
        self.notes[k] = n;
    }

    /// The next sample: (left, right, what goes into the room).
    pub fn frame(&mut self) -> (f32, f32, f32) {
        self.gain += (self.want - self.gain) * 0.002;
        if self.gain < 1e-4 && self.want == 0.0 {
            if self.clear {
                for n in self.notes.iter_mut() {
                    n.on = false;
                }
                self.clear = false;
            }
            return (0.0, 0.0, 0.0);
        }
        let (mut l, mut r, mut s, mut bus) = (0.0, 0.0, 0.0, 0.0);
        for n in self.notes.iter_mut() {
            if !n.on {
                continue;
            }
            let x = n.frame();
            l += x * n.gl;
            r += x * n.gr;
            s += x * n.send;
            bus += x * n.echo;
        }
        // bells and music boxes ring into a ping-pong echo
        let (el, er) = self.echo.run(bus * 0.6);
        l += el * 0.5;
        r += er * 0.5;
        s += (el + er) * 0.2;
        (l * self.gain, r * self.gain, s * self.gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One note of an instrument, on its own, dry: the samples.
    fn one(inst: Inst, midi: f32, vel: f32, hold: f32) -> Vec<f32> {
        let mut n = Note::start(inst, hz(midi), vel, hold, 7);
        n.t = 0.0;
        let mut v = Vec::new();
        while n.on && v.len() < (SR * 30.0) as usize {
            v.push(n.frame());
        }
        v
    }

    #[test]
    fn every_bar_of_every_score_is_a_whole_bar() {
        for m in Mood::ALL {
            if let Some(sc) = score(m) {
                for tr in sc.tracks {
                    assert!(!tr.bars.is_empty(), "{:?}: a player without bars", m);
                    for b in tr.bars {
                        assert_eq!(
                            count_steps(b),
                            sc.bar as usize,
                            "{:?}: the bar {:?} has the wrong number of steps",
                            m,
                            b
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn bars_are_read_as_written() {
        let c = parse_bar("0-2.[13]x", 8);
        assert_eq!(c.len(), 8);
        assert_eq!((c[0].n, c[0].deg[0], c[0].len), (1, 0, 2));
        assert_eq!(c[1].n, 0);
        assert_eq!((c[2].n, c[2].deg[0], c[2].len), (1, 2, 1));
        assert_eq!(c[3].n, 0);
        assert_eq!((c[4].n, c[4].deg[0], c[4].deg[1]), (2, 1, 3));
        assert_eq!((c[5].n, c[5].acc), (1, 1.0));
        assert_eq!(c[6].n, 0);
        // below the tonic
        assert_eq!(degree('a'), Some(-1));
        assert_eq!(degree('c'), Some(-3));
        // a dash after a rest prolongs nothing
        let c = parse_bar(".-3", 3);
        assert_eq!((c[0].n, c[1].n, c[2].len), (0, 0, 1));
    }

    #[test]
    fn the_degrees_climb_the_scale_and_come_round_to_the_tonic() {
        let sc = &VILLAGE;
        assert!((pitch(sc, 0, 0) - hz(50.0)).abs() < 0.01);
        // seven degrees up in a seven note scale: the octave
        assert!((pitch(sc, 7, 0) - hz(62.0)).abs() < 0.01);
        assert!((pitch(sc, -1, 0) - hz(48.0)).abs() < 0.01);
        assert!((pitch(sc, 0, 1) - hz(62.0)).abs() < 0.01);
    }

    #[test]
    fn every_instrument_makes_a_sound_and_it_ends() {
        for inst in Inst::ALL {
            let v = one(inst, 57.0, 1.0, 0.6);
            let peak = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            let rms = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            // how loud it is while it is heard: the first 0.6 seconds
            let w = &v[..v.len().min((SR * 0.6) as usize)];
            let body = (w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).sqrt();
            println!(
                "{:?}: {:.2} s, peak {:.3}, rms {:.4}, body {:.4}",
                inst,
                v.len() as f32 / SR,
                peak,
                rms,
                body
            );
            assert!(
                v.iter().all(|x| x.is_finite()),
                "{:?} is not a number",
                inst
            );
            assert!(peak > 0.02, "{:?} is silent", inst);
            assert!(peak < 1.6, "{:?} is far too loud: {}", inst, peak);
            assert!(v.len() < (SR * 29.0) as usize, "{:?} never ends", inst);
        }
    }

    #[test]
    fn a_score_plays_and_the_band_keeps_time() {
        for m in Mood::ALL {
            if !Band::plays(m) {
                continue;
            }
            let mut b = Band::new(5);
            b.set_mood(m, 0.0, 2.5);
            let mut peak = 0.0f32;
            let mut sum = 0.0f64;
            let n = (SR * 24.0) as usize;
            for i in 0..n {
                if i % 256 == 0 {
                    b.control(i as f64 / SR as f64);
                }
                let (l, r, _) = b.frame();
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                sum += (l * l + r * r) as f64;
            }
            let rms = (sum / (2.0 * n as f64)).sqrt();
            println!("{:?}: peak {:.3}, rms {:.4}", m, peak, rms);
            assert!(rms > 0.003, "{:?}: the band is silent", m);
            assert!(peak < 0.9, "{:?}: the band alone is too loud: {}", m, peak);
        }
    }

    /// The loudness of the band, second by second, for `secs` seconds.
    fn run_band(b: &mut Band, now: &mut f64, secs: usize) -> Vec<f32> {
        let mut out = Vec::new();
        for _ in 0..secs {
            let mut sum = 0.0f32;
            for i in 0..SR as usize {
                if i % 256 == 0 {
                    b.control(*now);
                }
                let (l, r, _) = b.frame();
                sum += 0.5 * (l * l + r * r);
                *now += 1.0 / SR as f64;
            }
            out.push((sum / SR).sqrt());
        }
        out
    }

    #[test]
    fn one_piece_gives_way_to_the_next_without_a_gap() {
        let mut b = Band::new(11);
        let mut now = 0.0;
        b.set_mood(Mood::Night, now, 2.5);
        let before = run_band(&mut b, &mut now, 24);
        // the world dries: nine seconds from one piece to the other
        b.set_mood(Mood::Drought, now, 9.0);
        let mid = run_band(&mut b, &mut now, 4);
        assert!(b.old.is_some() && b.cur.is_some(), "two pieces at once");
        let rest = run_band(&mut b, &mut now, 6);
        assert!(b.old.is_none(), "the old one is gone after nine seconds");
        let after = run_band(&mut b, &mut now, 20);
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (a, z) = (mean(&before[12..]), mean(&after[10..]));
        let crossing: Vec<f32> = mid.iter().chain(rest.iter()).copied().collect();
        println!("before {:.4}, crossing {:?}, after {:.4}", a, crossing, z);
        // the crossing is never silent: every two seconds of it are
        // heard at a fair share of the quieter of the two pieces
        for w in crossing.chunks(2) {
            assert!(
                mean(w) > 0.25 * a.min(z),
                "a gap in the crossing: {:?} against {:.4} and {:.4}",
                w,
                a,
                z
            );
        }

        // a fight comes in at once: the old piece is out within a second
        b.set_mood(Mood::Fight, now, 0.5);
        run_band(&mut b, &mut now, 1);
        assert!(b.old.is_none(), "the fight does not wait");
    }

    #[test]
    fn a_cut_begins_where_the_players_are_all_in() {
        // the Village flute comes in at bar 2: a cut at bar 2 has it at once
        let mut b = Band::new(3);
        b.cut_to(Mood::Village, 0.0, 0.7, 2);
        let s = b.cur.as_ref().unwrap();
        assert_eq!(s.step, 2 * VILLAGE.bar as u64);
        let mut b = Band::new(3);
        b.set_mood(Mood::Village, 0.0, 2.5);
        assert_eq!(b.cur.as_ref().unwrap().step, 0);
    }

    #[test]
    fn a_muted_band_says_nothing() {
        let mut b = Band::new(5);
        b.set_mood(Mood::Boss, 0.0, 0.5);
        b.mute(true);
        let mut peak = 0.0f32;
        for i in 0..(SR * 6.0) as usize {
            if i % 256 == 0 {
                b.control(i as f64 / SR as f64);
            }
            let (l, r, s) = b.frame();
            if i > (SR * 0.5) as usize {
                peak = peak.max(l.abs()).max(r.abs()).max(s.abs());
            }
        }
        assert!(peak < 1e-3, "muted but heard: {}", peak);
    }
}

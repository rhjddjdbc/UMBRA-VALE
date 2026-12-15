//! The weather and the music of places: generative, never quite the same
//! twice.
//!
//! Every place has a mood. A mood is two things. One is a piece of music
//! that the band plays (`band.rs`): every place with its own tempo, scale,
//! instruments and tune. The other is the place itself: a drone in the dark,
//! wind and leaves, drips, birds, crickets, frogs, an owl, a far wolf, rain,
//! a heartbeat. When the mood changes, the parts of the place drift to their
//! new levels over a few seconds, so places flow into one another, and the
//! band begins the new piece while the last notes of the old one ring out.
//!
//! Two things follow the bearer, not the mood: water and fire. Near a lake
//! or a river you hear it; when the drought has taken it, you do not.
//!
//! The title and the dawn share one melody: a slow lullaby in D minor on a
//! music box. At the end it comes back in D major.

use super::band::Band;
use super::synth::{brown, hz, pink, Bubble, OnePole, Rng, Svf, SR};
use crate::num::fract;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Silent,
    Title,
    Village,
    Forest,
    Dungeon,
    Spire,
    Boss,
    Morning,
    Heath,
    Fen,
    Night,
    Drought,
    Deep,
    Nhal,
    /// any fight against the dark, anywhere: the music of a place steps back
    Fight,
    /// the guardians of the three shards, each with a piece of its own
    King,
    Mere,
    Burrower,
    Death,
    Ending,
    Rain,
}

impl Mood {
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [Mood; 21] = [
        Mood::Silent,
        Mood::Title,
        Mood::Village,
        Mood::Forest,
        Mood::Dungeon,
        Mood::Spire,
        Mood::Boss,
        Mood::Morning,
        Mood::Heath,
        Mood::Fen,
        Mood::Night,
        Mood::Drought,
        Mood::Deep,
        Mood::Nhal,
        Mood::Fight,
        Mood::King,
        Mood::Mere,
        Mood::Burrower,
        Mood::Death,
        Mood::Ending,
        Mood::Rain,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mood::Silent => "silence",
            Mood::Title => "the title: the lullaby",
            Mood::Village => "Umbra Village",
            Mood::Forest => "Duskwood at night",
            Mood::Dungeon => "the Barrow, the Nave, the Mine",
            Mood::Spire => "the Hollow Spire",
            Mood::Boss => "Ysh, the waking god",
            Mood::Morning => "the morning",
            Mood::Heath => "the Windward Heath",
            Mood::Fen => "the Fen",
            Mood::Night => "the open world at night",
            Mood::Drought => "the drought",
            Mood::Deep => "the Wellspring",
            Mood::Nhal => "Nhal, who keeps the water",
            Mood::Fight => "a fight against the dark",
            Mood::King => "the Barrow King",
            Mood::Mere => "the Mother of the Mere",
            Mood::Burrower => "the Burrower",
            Mood::Death => "death",
            Mood::Ending => "the dawn: the lullaby in major",
            Mood::Rain => "the rain",
        }
    }

    /// How much of the stone room is heard: all of it under the ground,
    /// little of it under the open sky.
    pub fn room(self) -> f32 {
        match self {
            Mood::Dungeon
            | Mood::Spire
            | Mood::Boss
            | Mood::Deep
            | Mood::Nhal
            | Mood::King
            | Mood::Mere
            | Mood::Burrower => 1.0,
            Mood::Fight => 0.6,
            Mood::Title | Mood::Death | Mood::Ending | Mood::Rain => 0.8,
            Mood::Silent => 0.6,
            Mood::Village | Mood::Forest => 0.45,
            Mood::Fen | Mood::Night => 0.35,
            Mood::Morning | Mood::Heath | Mood::Drought => 0.22,
        }
    }
}

// the parts of a place, by number
const DRONE: usize = 0;
const WIND: usize = 1;
const DRIPS: usize = 2;
const BIRDS: usize = 3;
const CRICKETS: usize = 4;
const HEART: usize = 5;
const RAIN: usize = 6;
const FROGS: usize = 7;
const HOWL: usize = 8;
const CREAK: usize = 9;
const CICADA: usize = 10;
const LEAVES: usize = 11;
const OWL: usize = 12;
const PARTS: usize = 13;

/// The sounds of places on their own, for the sound gallery.
pub const SOLOS: [(&str, usize, f32); 12] = [
    ("Wind", WIND, 10.0),
    ("Leaves in the wind", LEAVES, 9.0),
    ("Drips in a cave", DRIPS, 9.0),
    ("Rain", RAIN, 9.0),
    ("Birds in the morning", BIRDS, 14.0),
    ("Crickets", CRICKETS, 8.0),
    ("Frogs", FROGS, 10.0),
    ("An owl", OWL, 7.0),
    ("A wolf, far away", HOWL, 7.0),
    ("Cicadas in the heat", CICADA, 9.0),
    ("Something old creaks", CREAK, 6.0),
    ("A heartbeat", HEART, 7.0),
];

/// What a place has besides the band: the floor under it and the weather.
struct Preset {
    levels: [f32; PARTS],
    /// MIDI note of the drone
    root: f32,
    /// how bright the drone is (Hz)
    tone: f32,
    /// how much the drone's voices beat against each other
    beat: f32,
    /// a tritone under the drone: wrongness
    tritone: bool,
    heart_bpm: f32,
}

fn lv(pairs: &[(usize, f32)]) -> [f32; PARTS] {
    let mut l = [0.0; PARTS];
    for &(k, v) in pairs {
        l[k] = v;
    }
    l
}

/// How many seconds the old piece takes to go out while the new one comes
/// in. A fight is on in a moment and gives way slowly; the drought comes on
/// the long breath of a world drying; death is quick; the rest flows.
fn crossfade(from: Mood, to: Mood) -> f32 {
    let fight = |m: Mood| {
        matches!(
            m,
            Mood::Fight | Mood::King | Mood::Mere | Mood::Burrower | Mood::Boss | Mood::Nhal
        )
    };
    if to == Mood::Death {
        0.6
    } else if from == Mood::Silent {
        2.5
    } else if fight(to) {
        0.5
    } else if fight(from) {
        2.5
    } else if from == Mood::Drought || to == Mood::Drought {
        9.0
    } else {
        3.5
    }
}

fn preset(m: Mood) -> Preset {
    let base = Preset {
        levels: [0.0; PARTS],
        root: 38.0,
        tone: 400.0,
        beat: 0.004,
        tritone: false,
        heart_bpm: 60.0,
    };
    match m {
        Mood::Silent => base,
        Mood::Title => Preset {
            levels: lv(&[(DRONE, 0.1), (WIND, 0.25)]),
            ..base
        },
        Mood::Village => Preset {
            levels: lv(&[(DRONE, 0.08), (WIND, 0.3), (CREAK, 0.3)]),
            ..base
        },
        Mood::Forest => Preset {
            levels: lv(&[
                (DRONE, 0.25),
                (WIND, 0.4),
                (LEAVES, 0.5),
                (CREAK, 0.35),
                (OWL, 0.35),
            ]),
            tone: 380.0,
            ..base
        },
        Mood::Dungeon => Preset {
            levels: lv(&[(DRONE, 0.5), (WIND, 0.1), (DRIPS, 0.7), (CREAK, 0.25)]),
            root: 33.0,
            tone: 280.0,
            beat: 0.006,
            ..base
        },
        Mood::Spire => Preset {
            levels: lv(&[(DRONE, 0.55), (DRIPS, 0.3), (HEART, 0.35)]),
            tone: 320.0,
            beat: 0.008,
            tritone: true,
            heart_bpm: 52.0,
            ..base
        },
        Mood::Boss => Preset {
            levels: lv(&[(DRONE, 0.3)]),
            tone: 650.0,
            beat: 0.012,
            ..base
        },
        Mood::Morning => Preset {
            levels: lv(&[(DRONE, 0.08), (WIND, 0.15), (LEAVES, 0.35), (BIRDS, 0.7)]),
            tone: 900.0,
            ..base
        },
        Mood::Heath => Preset {
            levels: lv(&[(DRONE, 0.1), (WIND, 0.95), (LEAVES, 0.15), (BIRDS, 0.25)]),
            root: 33.0,
            tone: 700.0,
            ..base
        },
        Mood::Fen => Preset {
            levels: lv(&[
                (DRONE, 0.1),
                (WIND, 0.12),
                (DRIPS, 0.2),
                (FROGS, 0.6),
                (CRICKETS, 0.2),
            ]),
            tone: 330.0,
            ..base
        },
        Mood::Night => Preset {
            levels: lv(&[
                (DRONE, 0.2),
                (WIND, 0.2),
                (LEAVES, 0.2),
                (CRICKETS, 0.55),
                (HOWL, 0.5),
                (OWL, 0.5),
            ]),
            tone: 420.0,
            ..base
        },
        Mood::Drought => Preset {
            levels: lv(&[(DRONE, 0.12), (WIND, 0.3), (CICADA, 0.4), (BIRDS, 0.06)]),
            tone: 1100.0,
            beat: 0.009,
            ..base
        },
        Mood::Deep => Preset {
            levels: lv(&[(DRONE, 0.4), (DRIPS, 0.85), (WIND, 0.08)]),
            root: 40.0,
            tone: 260.0,
            ..base
        },
        Mood::Nhal => Preset {
            levels: lv(&[(DRONE, 0.25), (DRIPS, 0.6)]),
            root: 33.0,
            tone: 480.0,
            beat: 0.01,
            tritone: true,
            ..base
        },
        // a fight: the place steps back, a low floor is left
        Mood::Fight => Preset {
            levels: lv(&[(DRONE, 0.1)]),
            tone: 600.0,
            beat: 0.008,
            ..base
        },
        // the guardians are fought underground, each in its own air
        Mood::King => Preset {
            levels: lv(&[(DRONE, 0.35), (DRIPS, 0.25), (CREAK, 0.2)]),
            root: 31.0,
            tone: 260.0,
            beat: 0.008,
            ..base
        },
        Mood::Mere => Preset {
            levels: lv(&[(DRONE, 0.2), (DRIPS, 0.7)]),
            root: 40.0,
            tone: 300.0,
            beat: 0.01,
            ..base
        },
        Mood::Burrower => Preset {
            levels: lv(&[(DRONE, 0.4), (CREAK, 0.4)]),
            root: 29.0,
            tone: 220.0,
            beat: 0.012,
            ..base
        },
        Mood::Death => Preset {
            levels: lv(&[(DRONE, 0.35), (WIND, 0.12)]),
            root: 33.0,
            tone: 180.0,
            beat: 0.01,
            ..base
        },
        Mood::Ending => Preset {
            levels: lv(&[(DRONE, 0.15), (WIND, 0.1), (BIRDS, 0.25)]),
            tone: 600.0,
            ..base
        },
        Mood::Rain => Preset {
            levels: lv(&[(DRONE, 0.1), (RAIN, 0.8)]),
            tone: 520.0,
            ..base
        },
    }
}

/// A small event of a place: a drip, a note of birdsong, a croak, a howl,
/// a heartbeat.
#[derive(Clone, Copy, Default)]
struct Blip {
    on: bool,
    t: f32,
    f: f32,
    f2: f32,
    ph: f32,
    kind: u8,
    len: f32,
    amp: f32,
    pan: f32,
}

const DRIP: u8 = 0;
const NOTE: u8 = 1;
const CROAK: u8 = 2;
const HOWLING: u8 = 3;
const BEATING: u8 = 5;

/// Old wood, somewhere: it sticks and slips.
#[derive(Default)]
struct Creaking {
    on: bool,
    t: f32,
    len: f32,
    ph: f32,
    r0: f32,
    r1: f32,
    pmul: f32,
    pamp: f32,
    amp: f32,
    pan: f32,
    body: [Svf; 2],
}

pub struct Music {
    rng: Rng,
    mood: Mood,
    p: Preset,
    /// the level of each part, drifting toward the mood's
    g: [f32; PARTS],
    solo: Option<usize>,
    /// how tense things are (a low lantern): a heartbeat under everything
    tension: f32,
    tension_t: f32,
    n: u64,
    t: f64,
    // the drone
    dph: [f32; 4],
    df: f32,
    dlp1: OnePole,
    dlp2: OnePole,
    // wind and leaves
    wind: [Svf; 2],
    wpk: [[f32; 3]; 2],
    wlow: f32,
    wind_c: f32,
    wind_g: f32,
    wind_gt: f32,
    lpk: [f32; 3],
    leaf_bp: Svf,
    leaf_grain: f32,
    leaf_env: f32,
    leaf_t: f32,
    // the small events
    blips: [Blip; 32],
    next_drip: f64,
    next_bird: f64,
    next_frog: f64,
    next_howl: f64,
    next_owl: f64,
    next_creak: f64,
    next_heart: f64,
    creak: Creaking,
    cr_ph: [f32; 3],
    cic: Svf,
    rain_hp: OnePole,
    rain_lp: OnePole,
    rain_tick: Svf,
    rpk: [f32; 3],
    // water and fire near the bearer
    water: f32,
    water_t: f32,
    fire: f32,
    fire_t: f32,
    wbub: [Bubble; 8],
    wwash: Svf,
    wpk2: [f32; 3],
    fleft: u32,
    famp: f32,
    fdec: f32,
    fbp: Svf,
    fbrown: f32,
    fire_lp: OnePole,
    /// the players: what the music plays when it is music
    band: Band,
    block: usize,
}

impl Music {
    pub fn new(seed: u32) -> Music {
        let mut m = Music {
            rng: Rng::new(seed ^ 0x9E37_79B9),
            mood: Mood::Silent,
            p: preset(Mood::Silent),
            g: [0.0; PARTS],
            solo: None,
            tension: 0.0,
            tension_t: 0.0,
            n: 0,
            t: 0.0,
            dph: [0.0; 4],
            df: hz(38.0),
            dlp1: OnePole::new(400.0),
            dlp2: OnePole::new(400.0),
            wind: [Svf::default(); 2],
            wpk: [[0.0; 3]; 2],
            wlow: 0.0,
            wind_c: 240.0,
            wind_g: 0.5,
            wind_gt: 0.5,
            lpk: [0.0; 3],
            leaf_bp: Svf::default(),
            leaf_grain: 0.0,
            leaf_env: 0.0,
            leaf_t: 0.0,
            blips: [Blip::default(); 32],
            next_drip: 1.0,
            next_bird: 2.0,
            next_frog: 1.5,
            next_howl: 12.0,
            next_owl: 8.0,
            next_creak: 6.0,
            next_heart: 0.5,
            creak: Creaking::default(),
            cr_ph: [0.0; 3],
            cic: Svf::default(),
            rain_hp: OnePole::new(420.0),
            rain_lp: OnePole::new(3800.0),
            rain_tick: Svf::default(),
            rpk: [0.0; 3],
            water: 0.0,
            water_t: 0.0,
            fire: 0.0,
            fire_t: 0.0,
            wbub: [Bubble::default(); 8],
            wwash: Svf::default(),
            wpk2: [0.0; 3],
            fleft: 0,
            famp: 0.0,
            fdec: 0.0,
            fbp: Svf::default(),
            fbrown: 0.0,
            fire_lp: OnePole::new(120.0),
            band: Band::new(seed),
            block: 0,
        };
        m.cic.set(5600.0, 2.0);
        m.rain_tick.set(2600.0, 1.4);
        m.leaf_bp.set(2800.0, 0.55);
        m.wwash.set(950.0, 0.8);
        m.fbp.set(3400.0, 0.8);
        m.creak.body[0].set(1300.0, 4.0);
        m.creak.body[1].set(2500.0, 5.0);
        m
    }

    pub fn set_mood(&mut self, m: Mood) {
        if m == self.mood {
            return;
        }
        let xfade = crossfade(self.mood, m);
        self.mood = m;
        self.p = preset(m);
        self.band.set_mood(m, self.t, xfade);
    }

    /// A cut, as in a film: the piece comes in at once, at a bar of its
    /// own where the whole band is playing, and the last one is soon gone.
    pub fn cut_to(&mut self, m: Mood, bar: u32) {
        if m == self.mood {
            return;
        }
        self.mood = m;
        self.p = preset(m);
        self.band.cut_to(m, self.t, 0.7, bar);
    }

    pub fn set_tension(&mut self, t: f32) {
        self.tension_t = t.clamp(0.0, 1.0);
    }

    /// How near water and fire are (0..1 each).
    pub fn set_air(&mut self, water: f32, fire: f32) {
        self.water_t = water.clamp(0.0, 1.0);
        self.fire_t = fire.clamp(0.0, 1.0);
    }

    /// One sound of a place on its own (for the sound gallery).
    pub fn set_solo(&mut self, part: Option<usize>) {
        self.solo = part;
        self.band.mute(part.is_some());
        let soon = self.t + 0.6;
        self.next_drip = soon;
        self.next_bird = soon;
        self.next_frog = soon;
        self.next_howl = soon;
        self.next_owl = soon;
        self.next_creak = soon;
        self.next_heart = soon;
    }

    /// The level a part is heading for.
    fn target(&self, k: usize) -> f32 {
        if let Some(s) = self.solo {
            return if k == s { 0.9 } else { 0.0 };
        }
        let mut v = self.p.levels[k];
        if k == HEART {
            v = v.max(self.tension * 0.6);
        }
        v
    }

    /// The next sample: (left, right, what goes into the room).
    pub fn frame(&mut self) -> (f32, f32, f32) {
        if self.block == 0 {
            self.control();
        }
        self.block = (self.block + 1) % 256;
        self.n += 1;
        self.t = self.n as f64 / SR as f64;
        let tt = self.t as f32;
        let (mut l, mut r, mut send) = (0.0f32, 0.0f32, 0.0f32);

        // the drone
        if self.g[DRONE] > 1e-4 {
            let f = self.df;
            // two beating saws, a sine an octave down, and (for wrongness)
            // a tritone: an equal-tempered tritone is exactly the root of 2
            let fr = [
                f,
                f * (1.0 + self.p.beat),
                f * 0.5,
                f * std::f32::consts::SQRT_2,
            ];
            let mut s = 0.0;
            for (k, (ph, fk)) in self.dph.iter_mut().zip(fr).enumerate() {
                *ph = fract(*ph + fk / SR);
                s += match k {
                    0 | 1 => (2.0 * *ph - 1.0) * 0.5,
                    2 => (TAU * *ph).sin() * 0.7,
                    _ => {
                        if self.p.tritone {
                            (2.0 * *ph - 1.0) * 0.22
                        } else {
                            0.0
                        }
                    }
                };
            }
            let s = self.dlp2.run(self.dlp1.run(s)) * self.g[DRONE] * 0.15;
            l += s;
            r += s;
            send += s * 0.25;
        }

        // the band
        let (bl, br, bs) = self.band.frame();
        l += bl;
        r += br;
        send += bs;

        // wind: a rumble you feel more than hear, and the air finding its
        // voice in things
        if self.g[WIND] > 1e-4 {
            let a = self.g[WIND] * self.wind_g * 0.07;
            let p1 = pink(&mut self.wpk[0], &mut self.rng);
            let p2 = pink(&mut self.wpk[1], &mut self.rng);
            let (_, b1) = self.wind[0].run(p1);
            let (_, b2) = self.wind[1].run(p2);
            let low = brown(&mut self.wlow, &mut self.rng);
            l += (b1 * 0.45 + low) * a;
            r += (b2 * 0.45 + low) * a;
            send += (b1 + b2) * a * 0.15;
        }

        // leaves: they hiss when a gust takes them
        if self.g[LEAVES] > 1e-4 {
            let w = pink(&mut self.lpk, &mut self.rng);
            let (_, band) = self.leaf_bp.run(w);
            // each little crumple: a grain that dies in a few milliseconds
            if self.rng.f() < 70.0 / SR {
                self.leaf_grain = self.rng.f();
            }
            self.leaf_grain *= 0.9985;
            self.leaf_env += (self.leaf_t - self.leaf_env) * 0.0006;
            let s = band * (0.25 + 1.6 * self.leaf_grain) * self.leaf_env * self.g[LEAVES] * 0.45;
            l += s;
            r += s * 0.85;
        }

        // the small events
        for b in self.blips.iter_mut() {
            if !b.on {
                continue;
            }
            b.t += 1.0 / SR;
            if b.t < 0.0 {
                continue; // not yet
            }
            if b.t >= b.len {
                b.on = false;
                continue;
            }
            let u = b.t / b.len;
            let (x, to_room) = match b.kind {
                // a drop: a bubble, its pitch climbing as it dies
                DRIP => {
                    let f = b.f * (1.0 + 0.3 * u);
                    b.ph = fract(b.ph + f / SR);
                    ((TAU * b.ph).sin() * (-b.t * 45.0).exp(), 0.9)
                }
                // a note of a bird or an owl: a pure tone that slides
                NOTE => {
                    let f = b.f + (b.f2 - b.f) * u;
                    b.ph = fract(b.ph + f / SR);
                    let e = (u * 8.0).min(1.0) * ((1.0 - u) * 4.0).min(1.0);
                    let x = (TAU * b.ph).sin() + 0.15 * (2.0 * TAU * b.ph).sin();
                    (x * e * e, 0.35)
                }
                // a frog: a tone chopped into pulses (`f2` of them a second)
                CROAK => {
                    b.ph = fract(b.ph + b.f / SR);
                    let p = fract(b.t * b.f2);
                    let pulse = if p < 0.6 {
                        let s = (std::f32::consts::PI * p / 0.6).sin();
                        s * s
                    } else {
                        0.0
                    };
                    let x = (TAU * b.ph).sin() + 0.25 * (2.0 * TAU * b.ph).sin();
                    (
                        x * pulse * (u * 12.0).min(1.0) * (1.0 - u).sqrt() * 0.5,
                        0.3,
                    )
                }
                // a wolf: up, a long held note, down
                HOWLING => {
                    let shape = if u < 0.25 {
                        u / 0.25
                    } else {
                        1.0 - (u - 0.25) / 0.75 * 0.5
                    };
                    let f = b.f * (1.0 + 0.55 * shape) * (1.0 + 0.01 * (b.t * TAU * 5.0).sin());
                    b.ph = fract(b.ph + f / SR);
                    let e = (u * 5.0).min(1.0) * (1.0 - u);
                    let x = (TAU * b.ph).sin()
                        + 0.4 * (2.0 * TAU * b.ph).sin()
                        + 0.15 * (3.0 * TAU * b.ph).sin();
                    (x * e * 0.7, 0.9)
                }
                // a heart: a low thump
                _ => {
                    let f = b.f * (1.0 - 0.35 * u);
                    b.ph = fract(b.ph + f / SR);
                    let x = (TAU * b.ph).sin() + 0.5 * (1.7 * TAU * b.ph).sin();
                    (x * (-b.t * 26.0).exp() * 0.7, 0.15)
                }
            };
            let s = x * b.amp;
            l += s * (1.0 - b.pan) * 0.5;
            r += s * (1.0 + b.pan) * 0.5;
            send += s * to_room;
        }

        // old wood
        if self.creak.on {
            let c = &mut self.creak;
            c.t += 1.0 / SR;
            let u = c.t / c.len;
            if u >= 1.0 {
                c.on = false;
            } else {
                let rate = c.r0 + (c.r1 - c.r0) * u;
                let x = ((-c.ph * 9.0).exp() - 0.111) * c.pamp;
                let np = c.ph + rate * c.pmul / SR;
                if np >= 1.0 {
                    c.pmul = (1.0 + 0.3 * self.rng.bi()).max(0.3);
                    c.pamp = 0.55 + 0.45 * self.rng.f();
                }
                c.ph = fract(np);
                let (_, b1) = c.body[0].run(x);
                let (_, b2) = c.body[1].run(x);
                let e = (u * 6.0).min(1.0) * ((1.0 - u) * 3.0).min(1.0);
                let s = (b1 + b2 * 0.6) * e * c.amp;
                l += s * (1.0 - c.pan) * 0.5;
                r += s * (1.0 + c.pan) * 0.5;
                send += s * 0.6;
            }
        }

        // crickets: each chirp a few pulses of a high, pure tone
        if self.g[CRICKETS] > 1e-4 {
            for k in 0..3 {
                let f = [6200.0, 6700.0, 9600.0][k];
                self.cr_ph[k] = fract(self.cr_ph[k] + f / SR);
                let chirp = fract(tt * (0.9 + 0.23 * k as f32) + k as f32 * 0.37);
                let train = if chirp < 0.22 { 1.0 } else { 0.0 };
                let p = fract(tt * (28.0 + 3.0 * k as f32));
                let pip = if p < 0.5 {
                    let s = (std::f32::consts::PI * p / 0.5).sin();
                    s * s
                } else {
                    0.0
                };
                let level = if k == 2 { 0.8 } else { 1.0 };
                let s =
                    (TAU * self.cr_ph[k]).sin() * train * pip * level * self.g[CRICKETS] * 0.014;
                if k == 1 {
                    r += s;
                    l += s * 0.3;
                } else {
                    l += s;
                    r += s * 0.3;
                }
            }
        }

        // cicadas: dry heat, swelling
        if self.g[CICADA] > 1e-4 {
            let swell = 0.5 + 0.5 * (tt * TAU / 7.0).sin();
            let am = 0.5 + 0.5 * (tt * TAU * 110.0).sin();
            let (_, b) = self.cic.run(self.rng.bi());
            let s = b * am * swell * self.g[CICADA] * 0.05;
            l += s;
            r += s * 0.8;
        }

        // rain: a hiss, and the drops you can tell apart
        if self.g[RAIN] > 1e-4 {
            let x = pink(&mut self.rpk, &mut self.rng);
            let hiss = self.rain_lp.run(x) - self.rain_hp.run(x);
            let drop = if self.rng.f() < 90.0 / SR {
                self.rng.bi() * 6.0
            } else {
                0.0
            };
            let (_, tick) = self.rain_tick.run(drop);
            let s = (hiss * 0.8 + tick * 0.5) * self.g[RAIN] * 0.09;
            l += s;
            r += (hiss * 0.8 * 0.9 + tick * 0.35) * self.g[RAIN] * 0.09;
            send += s * 0.2;
        }

        // water nearby: bubbles and the wash of it
        if self.water > 1e-3 {
            if self.rng.f() < self.water * 60.0 / SR {
                let f = 500.0 * (5.5f32).powf(self.rng.f());
                let amp = (0.3 + 0.7 * self.rng.f()) * (500.0 / f).powf(0.35);
                let mut k = 0;
                for (i, b) in self.wbub.iter().enumerate() {
                    if b.amp < self.wbub[k].amp {
                        k = i;
                    }
                }
                self.wbub[k].start(f, amp);
            }
            let mut x = 0.0;
            for b in self.wbub.iter_mut() {
                x += b.run();
            }
            let p = pink(&mut self.wpk2, &mut self.rng);
            let (_, wash) = self.wwash.run(p);
            let lap = 0.65 + 0.35 * (tt * TAU * 0.21).sin();
            let s = (x * 0.03 + wash * lap * 0.06) * self.water;
            l += s;
            r += s * 0.9;
            send += s * 0.15;
        }

        // fire nearby: crackles over a low roar
        if self.fire > 1e-3 {
            let mut c = 0.0;
            if self.fleft > 0 {
                self.fleft -= 1;
                c = self.rng.bi() * self.famp;
                self.famp *= self.fdec;
            } else if self.rng.f() < 15.0 / SR {
                // many small ones, now and then a log splits
                let size = self.rng.f();
                let n = 6.0 + 60.0 * size * size * size;
                self.fleft = n as u32;
                self.famp = 0.12 + 0.88 * size * size * size;
                self.fdec = (0.05f32).powf(1.0 / n);
            }
            let (_, cb) = self.fbp.run(c);
            let breathe = 0.65 + 0.35 * (tt * 1.7).sin() * (tt * 0.63).sin();
            let roar = self.fire_lp.run(brown(&mut self.fbrown, &mut self.rng)) * breathe;
            let s = (cb * 1.0 + c * 0.03 + roar * 0.04) * self.fire;
            l += s;
            r += s;
            send += s * 0.1;
        }

        (l, r, send)
    }

    /// Every 256 samples: moods drift, notes and events are scheduled.
    fn control(&mut self) {
        let dt = 256.0 / SR;
        // moods drift slowly; in the gallery one sound follows the other
        let drift = if self.solo.is_some() { 0.35 } else { 2.0 };
        let k = 1.0 - (-dt / drift).exp();
        for i in 0..PARTS {
            let t = self.target(i);
            self.g[i] += (t - self.g[i]) * k;
        }
        self.tension += (self.tension_t - self.tension) * (1.0 - (-dt / 1.5).exp());
        let near = 1.0 - (-dt / 0.6).exp();
        self.water += (self.water_t - self.water) * near;
        self.fire += (self.fire_t - self.fire) * near;
        let now = self.t;

        // the drone glides to the mood's root and breathes
        let target = hz(self.p.root);
        self.df *= (target / self.df).powf(1.0 - (-dt / 1.5).exp());
        let breath = 1.0 + 0.35 * ((now as f32) * TAU * 0.05).sin();
        let tone = self.p.tone * breath * (1.0 + 0.6 * self.tension);
        self.dlp1.set(tone);
        self.dlp2.set(tone * 1.3);

        // the wind wanders and gusts; the leaves answer the gusts
        self.wind_c = (self.wind_c * (1.0 + self.rng.bi() * 0.04)).clamp(110.0, 420.0);
        if self.rng.f() < 0.01 {
            self.wind_gt = self.rng.range(0.25, 1.0);
        }
        self.wind_g += (self.wind_gt - self.wind_g) * 0.01;
        self.wind[0].set(self.wind_c, 1.2);
        self.wind[1].set(self.wind_c * 1.13, 1.2);
        if self.rng.f() < 0.05 {
            let x = self.rng.f();
            self.leaf_t = x * x * (0.4 + self.wind_g);
        }

        // the band plays the steps that fall in the next stretch of time
        self.band.control(now);

        // drips: now and then two close together
        if self.g[DRIPS] > 0.02 && now >= self.next_drip {
            let f = self.rng.range(800.0, 2300.0);
            let pan = self.rng.bi() * 0.8;
            let amp = self.g[DRIPS] * 0.1;
            self.blip(DRIP, f, f, 0.12, amp, pan, 0.0);
            if self.rng.f() < 0.3 {
                let d = self.rng.range(0.08, 0.16);
                self.blip(DRIP, f * 1.3, f * 1.3, 0.1, amp * 0.5, pan, d);
            }
            self.next_drip = now + self.rng.range(0.4, 2.6) as f64;
        }
        if self.g[BIRDS] > 0.02 && now >= self.next_bird {
            self.bird_song();
            let quiet = (1.0 - self.g[BIRDS]).max(0.0) as f64;
            self.next_bird = now + self.rng.range(1.2, 3.6) as f64 * (1.0 + 3.0 * quiet);
        }
        // frogs: one calls, and often another answers
        if self.g[FROGS] > 0.02 && now >= self.next_frog {
            let amp = self.g[FROGS] * 0.06;
            let f = self.rng.range(1100.0, 2300.0);
            let rate = self.rng.range(18.0, 30.0);
            let len = self.rng.range(0.25, 0.55);
            let pan = self.rng.bi() * 0.8;
            self.blip(CROAK, f, rate, len, amp, pan, 0.0);
            if self.rng.f() < 0.5 {
                let d = len + self.rng.range(0.1, 0.5);
                let f2 = self.rng.range(1100.0, 2300.0);
                self.blip(CROAK, f2, rate * 1.1, len * 0.8, amp * 0.6, -pan, d);
            }
            self.next_frog = now + self.rng.range(1.0, 4.0) as f64;
        }
        // a wolf, far away
        if self.g[HOWL] > 0.02 && now >= self.next_howl {
            let f = self.rng.range(380.0, 460.0);
            let pan = self.rng.bi() * 0.7;
            let len = self.rng.range(2.4, 3.4);
            self.blip(HOWLING, f, f, len, self.g[HOWL] * 0.03, pan, 0.0);
            self.next_howl = now + self.rng.range(30.0, 70.0) as f64;
        }
        // an owl: hoo ... hu, hu, hooo
        if self.g[OWL] > 0.02 && now >= self.next_owl {
            let f = self.rng.range(330.0, 385.0);
            let pan = self.rng.bi() * 0.8;
            let amp = self.g[OWL] * 0.05;
            self.blip(NOTE, f, f * 0.97, 0.42, amp, pan, 0.0);
            self.blip(NOTE, f, f, 0.12, amp * 0.8, pan, 1.0);
            self.blip(NOTE, f, f, 0.12, amp * 0.8, pan, 1.2);
            self.blip(NOTE, f * 1.02, f * 0.93, 0.55, amp, pan, 1.4);
            self.next_owl = now + self.rng.range(18.0, 45.0) as f64;
        }
        // something old creaks
        if self.g[CREAK] > 0.02 && now >= self.next_creak && !self.creak.on {
            let c = &mut self.creak;
            c.on = true;
            c.t = 0.0;
            c.ph = 0.0;
            c.pmul = 1.0;
            c.pamp = 1.0;
            c.len = self.rng.range(0.5, 1.2);
            c.r0 = self.rng.range(16.0, 30.0);
            c.r1 = c.r0 * self.rng.range(1.3, 2.2);
            c.amp = self.g[CREAK] * 0.06;
            c.pan = self.rng.bi() * 0.8;
            let f = self.rng.range(1000.0, 1600.0);
            c.body[0].set(f, 4.0);
            c.body[1].set(f * 1.9, 5.0);
            // on its own (the sound gallery) it creaks again soon, so that
            // there is something to hear
            let gap = if self.solo.is_some() {
                self.rng.range(2.0, 3.2)
            } else {
                self.rng.range(9.0, 22.0)
            };
            self.next_creak = now + gap as f64;
        }
        // the heart: lub, dub
        if self.g[HEART] > 0.02 && now >= self.next_heart {
            let bpm = self.p.heart_bpm + 30.0 * self.tension;
            let amp = self.g[HEART];
            self.blip(BEATING, 58.0, 58.0, 0.25, amp * 0.3, 0.0, 0.0);
            self.blip(BEATING, 50.0, 50.0, 0.2, amp * 0.18, 0.0, 0.24);
            self.next_heart = now + 60.0 / bpm as f64;
        }
    }

    /// One bird sings its song from where it sits.
    fn bird_song(&mut self) {
        let pan = self.rng.bi() * 0.9;
        let amp = self.g[BIRDS] * 0.045 * self.rng.range(0.5, 1.0);
        match self.rng.u() % 6 {
            0 => {
                // a tit: two notes, again and again
                let hi = self.rng.range(4200.0, 5000.0);
                let lo = hi * 0.78;
                let n = 3 + self.rng.u() % 3;
                for k in 0..n {
                    let t = k as f32 * 0.3;
                    self.blip(NOTE, hi, hi * 0.98, 0.11, amp, pan, t);
                    self.blip(NOTE, lo, lo * 0.98, 0.13, amp, pan, t + 0.14);
                }
            }
            1 => {
                // a finch: a run down the scale and a flourish
                let mut f = self.rng.range(4800.0, 5600.0);
                let n = 7 + self.rng.u() % 5;
                let mut t = 0.0;
                for _ in 0..n {
                    self.blip(NOTE, f * 1.08, f * 0.9, 0.05, amp, pan, t);
                    f *= 0.94;
                    t += 0.075;
                }
                self.blip(NOTE, f, f * 1.5, 0.12, amp, pan, t + 0.02);
            }
            2 => {
                // a blackbird: a few slow, round notes
                let n = 3 + self.rng.u() % 3;
                let mut t = 0.0;
                for _ in 0..n {
                    let f = self.rng.range(1800.0, 3100.0);
                    let f2 = f * self.rng.range(0.85, 1.25);
                    let len = self.rng.range(0.12, 0.22);
                    self.blip(NOTE, f, f2, len, amp * 1.2, pan, t);
                    t += len + self.rng.range(0.03, 0.1);
                }
            }
            3 => {
                // thin calls from the top of a tree
                let n = 1 + self.rng.u() % 3;
                let f = self.rng.range(6000.0, 7200.0);
                for k in 0..n {
                    self.blip(NOTE, f, f * 1.12, 0.06, amp * 0.7, pan, k as f32 * 0.32);
                }
            }
            4 => {
                // a trill
                let f = self.rng.range(3600.0, 4600.0);
                let n = 10 + self.rng.u() % 8;
                for k in 0..n {
                    self.blip(
                        NOTE,
                        f * 0.95,
                        f * 1.06,
                        0.028,
                        amp * 0.8,
                        pan,
                        k as f32 * 0.045,
                    );
                }
            }
            _ => {
                // a cuckoo, far away
                let f = self.rng.range(640.0, 700.0);
                self.blip(NOTE, f, f, 0.2, amp * 1.4, pan * 0.5, 0.0);
                self.blip(NOTE, f * 0.8, f * 0.8, 0.26, amp * 1.4, pan * 0.5, 0.33);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn blip(&mut self, kind: u8, f: f32, f2: f32, len: f32, amp: f32, pan: f32, delay: f32) {
        if let Some(b) = self.blips.iter_mut().find(|b| !b.on) {
            *b = Blip {
                on: true,
                t: -delay,
                f,
                f2,
                ph: 0.0,
                kind,
                len,
                amp,
                pan,
            };
        }
    }
}

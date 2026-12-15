//! The synthesizer. Everything is computed from numbers at run time; the
//! game ships no sound files.
//!
//! The sounds are built the way the things that make them work:
//!
//! * a struck thing (wood, stone, iron, glass, a bell) rings in its *modes*:
//!   a handful of sine waves that die away, each at its own speed;
//! * rubbing things (a hinge, an oarlock, a stone door) stick and slip: a
//!   jittering train of pulses through the resonances of the thing;
//! * water is bubbles: each one a short sine that rises a little;
//! * fire, gravel, grass and dry leaves crackle: tiny bursts of noise at
//!   random moments;
//! * wind, breath and cloth are noise with more low than high in it (pink
//!   and brown noise), shaped by filters that move;
//! * a voice or a growl is a throat (pulses with a little jitter and breath)
//!   behind a mouth (formants).
//!
//! A sound is a `Voice`: a stack of `Layer`s. Each layer is one of those
//! sources with its own envelope, filter sweep and pitch curve.

use crate::num::fract;
use std::f32::consts::{PI, TAU};

pub const SR: f32 = 44_100.0;

/// A small, fast random generator (xorshift32): noise and variation.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed.max(1))
    }
    #[inline]
    pub fn u(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// 0..1
    #[inline]
    pub fn f(&mut self) -> f32 {
        (self.u() >> 8) as f32 / 16_777_216.0
    }
    /// -1..1
    #[inline]
    pub fn bi(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// The frequency of a MIDI note (69 = A 440).
pub fn hz(note: f32) -> f32 {
    440.0 * (2.0f32).powf((note - 69.0) / 12.0)
}

/// Pink noise (Paul Kellet's filter): the same power in every octave, like
/// wind, breath, rain and most of the noise in the world.
#[inline]
pub fn pink(state: &mut [f32; 3], rng: &mut Rng) -> f32 {
    let w = rng.bi();
    state[0] = 0.997_65 * state[0] + w * 0.099_046;
    state[1] = 0.963 * state[1] + w * 0.296_516_4;
    state[2] = 0.57 * state[2] + w * 1.052_691_3;
    (state[0] + state[1] + state[2] + w * 0.1848) * 0.22
}

/// Brown noise: a rumble (thuds, a fire's roar, the air of a deep place).
#[inline]
pub fn brown(state: &mut f32, rng: &mut Rng) -> f32 {
    *state = (*state + 0.02 * rng.bi()) / 1.02;
    *state * 6.0
}

/// One bubble in water: a sine that rises a little and dies fast; small
/// bubbles sing higher and die sooner (after K. van den Doel).
#[derive(Clone, Copy, Default, Debug)]
pub struct Bubble {
    pub amp: f32,
    ph: f32,
    f: f32,
    rise: f32,
    dec: f32,
}

impl Bubble {
    pub fn start(&mut self, f: f32, amp: f32) {
        let d = 0.043 * f + 0.0014 * f.powf(1.5);
        self.f = f;
        self.ph = 0.0;
        self.amp = amp;
        self.dec = (-d / SR).exp();
        // the pitch climbs as the bubble nears the surface
        self.rise = f * 0.1 * d / SR;
    }
    #[inline]
    pub fn run(&mut self) -> f32 {
        if self.amp < 1e-4 {
            return 0.0;
        }
        self.ph += self.f / SR;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        self.f += self.rise;
        let x = (TAU * self.ph).sin() * self.amp;
        self.amp *= self.dec;
        x
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wave {
    Sine,
    Tri,
    /// white noise
    Noise,
    /// pink noise: wind, breath, cloth, water
    Pink,
    /// brown noise: rumble
    Brown,
    /// a plucked string (Karplus-Strong): the bowstring
    Pluck,
    /// tiny bursts of noise at random moments, `f0`..`f1` of them a second,
    /// each about `a` milliseconds long: fire, gravel, grass, debris
    Crackle,
    /// bubbles at random moments, `f0`..`f1` a second, pitched between `a`
    /// and `b` Hz: water
    Bubbles,
    /// stick-slip friction: a pulse each time two surfaces let go, `f0`..`f1`
    /// times a second, jittered by `a`: hinges, wood, stone on stone
    Creak,
    /// a throat: glottal pulses at the pitch, jittered by `a`, with `b` of
    /// breath: voices, growls, cries (the formants are the layer's filter)
    Throat,
}

/// Attack, decay, sustain, hold, release. Times in seconds, sustain is a
/// level. Decay and release fall exponentially, the way real sounds do.
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub h: f32,
    pub r: f32,
}

impl Adsr {
    pub fn len(&self) -> f32 {
        self.a + self.d + self.h + self.r
    }

    #[inline]
    pub fn at(&self, t: f32) -> f32 {
        if t < 0.0 {
            0.0
        } else if t < self.a {
            // a smooth start and a smooth arrival
            let x = t / self.a.max(1e-5);
            x * x * (3.0 - 2.0 * x)
        } else if t < self.a + self.d {
            let u = (t - self.a) / self.d.max(1e-5);
            self.s + (1.0 - self.s) * (-5.0 * u).exp()
        } else if t < self.a + self.d + self.h {
            self.s
        } else {
            let u = (t - self.a - self.d - self.h) / self.r.max(1e-5);
            if u >= 1.0 {
                0.0
            } else {
                let from = if self.s > 0.0 {
                    self.s
                } else {
                    (-5.0f32).exp()
                };
                from * (-4.0 * u).exp() * (1.0 - u)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filt {
    None,
    Low,
    Band,
}

/// One layer of a sound.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub wave: Wave,
    /// pitch (or, for crackle, bubbles and creaks, events per second):
    /// from `f0` (by way of `fmid` at `fpos`) to `f1`, over `glide` seconds
    pub f0: f32,
    pub f1: f32,
    pub fmid: f32,
    pub fpos: f32,
    pub glide: f32,
    pub start: f32,
    pub env: Adsr,
    pub gain: f32,
    pub pan: f32,
    pub filt: Filt,
    /// filter: from `c0` (by way of `cmid` at `cpos`) to `c1`, over the sound
    pub c0: f32,
    pub c1: f32,
    pub cmid: f32,
    pub cpos: f32,
    pub q: f32,
    pub hp: f32,
    pub fm_ratio: f32,
    pub fm_i0: f32,
    pub fm_i1: f32,
    pub vib_rate: f32,
    pub vib_depth: f32,
    pub trem_rate: f32,
    pub trem_depth: f32,
    /// what `a` and `b` mean depends on the wave (see `Wave`)
    pub a: f32,
    pub b: f32,
    /// layers with the same seed share one source (one throat behind three
    /// formants, one hinge behind three resonances); 0 = its own
    pub seed: u32,
}

impl Layer {
    pub fn new(wave: Wave, f: f32) -> Layer {
        Layer {
            wave,
            f0: f,
            f1: f,
            fmid: 0.0,
            fpos: 0.5,
            glide: 0.0,
            start: 0.0,
            env: Adsr {
                a: 0.002,
                d: 0.2,
                s: 0.0,
                h: 0.0,
                r: 0.02,
            },
            gain: 0.2,
            pan: 0.0,
            filt: Filt::None,
            c0: 0.0,
            c1: 0.0,
            cmid: 0.0,
            cpos: 0.5,
            q: 0.707,
            hp: 0.0,
            fm_ratio: 0.0,
            fm_i0: 0.0,
            fm_i1: 0.0,
            vib_rate: 0.0,
            vib_depth: 0.0,
            trem_rate: 0.0,
            trem_depth: 0.0,
            a: 0.0,
            b: 0.0,
            seed: 0,
        }
    }
    pub fn sine(f: f32) -> Layer {
        Layer::new(Wave::Sine, f)
    }
    pub fn tri(f: f32) -> Layer {
        Layer::new(Wave::Tri, f)
    }
    pub fn noise() -> Layer {
        Layer::new(Wave::Noise, 0.0)
    }
    pub fn pink() -> Layer {
        Layer::new(Wave::Pink, 0.0)
    }
    pub fn brown() -> Layer {
        Layer::new(Wave::Brown, 0.0)
    }
    pub fn pluck(f: f32) -> Layer {
        Layer::new(Wave::Pluck, f)
    }
    /// `rate` little bursts of noise a second
    pub fn crackle(rate: f32) -> Layer {
        let mut l = Layer::new(Wave::Crackle, rate);
        l.a = 0.25;
        l
    }
    /// `rate` bubbles a second, pitched between `lo` and `hi` Hz
    pub fn bubbles(rate: f32, lo: f32, hi: f32) -> Layer {
        let mut l = Layer::new(Wave::Bubbles, rate);
        l.a = lo;
        l.b = hi;
        l
    }
    /// stick-slip at `rate` slips a second
    pub fn creak(rate: f32, jitter: f32) -> Layer {
        let mut l = Layer::new(Wave::Creak, rate);
        l.a = jitter;
        l
    }
    /// a throat at pitch `f`
    pub fn throat(f: f32, jitter: f32, breath: f32) -> Layer {
        let mut l = Layer::new(Wave::Throat, f);
        l.a = jitter;
        l.b = breath;
        l
    }
    /// how long a grain of crackle is, in milliseconds
    pub fn grain(mut self, ms: f32) -> Layer {
        self.a = ms;
        self
    }
    /// glide to `f1` over `secs` (exponentially, as pitch is heard)
    pub fn to(mut self, f1: f32, secs: f32) -> Layer {
        self.f1 = f1;
        self.glide = secs;
        self
    }
    /// ... by way of `fmid`, reached after `pos` (0..1) of the glide
    pub fn via(mut self, fmid: f32, pos: f32) -> Layer {
        self.fmid = fmid;
        self.fpos = pos.clamp(0.02, 0.98);
        self
    }
    pub fn at(mut self, start: f32) -> Layer {
        self.start = start;
        self
    }
    /// a struck sound: attack, then an exponential fall
    pub fn perc(mut self, a: f32, d: f32) -> Layer {
        self.env = Adsr {
            a,
            d,
            s: 0.0,
            h: 0.0,
            r: 0.02,
        };
        self
    }
    pub fn adsr(mut self, a: f32, d: f32, s: f32, h: f32, r: f32) -> Layer {
        self.env = Adsr { a, d, s, h, r };
        self
    }
    /// a sound that comes and goes: a whoosh, a breath, a wave
    pub fn swell(mut self, rise: f32, fall: f32) -> Layer {
        self.env = Adsr {
            a: rise,
            d: 0.0,
            s: 1.0,
            h: 0.0,
            r: fall,
        };
        self
    }
    pub fn gain(mut self, g: f32) -> Layer {
        self.gain = g;
        self
    }
    pub fn pan(mut self, p: f32) -> Layer {
        self.pan = p;
        self
    }
    /// low-pass, its cutoff sweeping from `c0` to `c1` over the sound
    pub fn lp(mut self, c0: f32, c1: f32) -> Layer {
        self.filt = Filt::Low;
        self.c0 = c0;
        self.c1 = c1;
        self
    }
    /// band-pass with resonance `q`, swept from `c0` to `c1`
    pub fn bp(mut self, c0: f32, c1: f32, q: f32) -> Layer {
        self.filt = Filt::Band;
        self.c0 = c0;
        self.c1 = c1;
        self.q = q;
        self
    }
    /// band-pass from `c0` up (or down) to `cmid` at `pos`, then to `c1`:
    /// something that passes by
    pub fn bp3(mut self, c0: f32, cmid: f32, c1: f32, pos: f32, q: f32) -> Layer {
        self.filt = Filt::Band;
        self.c0 = c0;
        self.cmid = cmid;
        self.cpos = pos.clamp(0.02, 0.98);
        self.c1 = c1;
        self.q = q;
        self
    }
    pub fn hp(mut self, c: f32) -> Layer {
        self.hp = c;
        self
    }
    /// frequency modulation: a modulator at `ratio` times the pitch, its
    /// index falling from `i0` to `i1`
    pub fn fm(mut self, ratio: f32, i0: f32, i1: f32) -> Layer {
        self.fm_ratio = ratio;
        self.fm_i0 = i0;
        self.fm_i1 = i1;
        self
    }
    pub fn vib(mut self, rate: f32, semitones: f32) -> Layer {
        self.vib_rate = rate;
        self.vib_depth = semitones;
        self
    }
    pub fn trem(mut self, rate: f32, depth: f32) -> Layer {
        self.trem_rate = rate;
        self.trem_depth = depth;
        self
    }
    pub fn seed(mut self, s: u32) -> Layer {
        self.seed = s;
        self
    }
    pub fn end(&self) -> f32 {
        self.start + self.env.len()
    }
}

/// A state variable filter (topology preserving transform): stable even
/// when its cutoff moves all the time.
#[derive(Clone, Copy, Default, Debug)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    pub fn set(&mut self, cutoff: f32, q: f32) {
        let c = cutoff.clamp(20.0, SR * 0.45);
        let g = (PI * c / SR).tan();
        let k = 1.0 / q.max(0.05);
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    /// (low, band)
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1)
    }
}

/// One-pole low-pass, the softest filter there is.
#[derive(Clone, Copy, Default, Debug)]
pub struct OnePole {
    pub y: f32,
    pub a: f32,
}

impl OnePole {
    pub fn new(cutoff: f32) -> OnePole {
        let mut f = OnePole::default();
        f.set(cutoff);
        f
    }
    pub fn set(&mut self, cutoff: f32) {
        self.a = 1.0 - (-TAU * cutoff / SR).exp();
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}

/// One-pole high-pass.
#[derive(Clone, Copy, Default, Debug)]
pub struct HighPass {
    x1: f32,
    y1: f32,
    k: f32,
}

impl HighPass {
    pub fn new(cutoff: f32) -> HighPass {
        let rc = 1.0 / (TAU * cutoff.max(1.0));
        HighPass {
            x1: 0.0,
            y1: 0.0,
            k: rc / (rc + 1.0 / SR),
        }
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.k * (self.y1 + x - self.x1);
        self.x1 = x;
        self.y1 = y;
        y
    }
}

#[inline]
fn pan_lr(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI * 0.25;
    (a.cos(), a.sin())
}

/// Takes the corner off a jump in a waveform, so saws and squares do not
/// alias into a metallic hiss.
#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// How many samples share one set of control values (pitch, envelope,
/// filter); the loudness glides in between, so nothing zips.
const BLOCK: u32 = 16;

struct LayerState {
    l: Layer,
    len: f32,
    phase: f32,
    mphase: f32,
    svf: Svf,
    hp: HighPass,
    rng: Rng,
    /// the string
    pl: Vec<f32>,
    pi: usize,
    gl: f32,
    gr: f32,
    k: u32,
    f: f32,
    /// the steps of phase at f, and of the FM partner (set with f: a
    /// division less for every sample)
    inc: f32,
    minc: f32,
    idx: f32,
    amp: f32,
    damp: f32,
    pk: [f32; 3],
    br: f32,
    /// the grain of crackle that is sounding
    gleft: u32,
    gamp: f32,
    gdec: f32,
    bub: Vec<Bubble>,
    /// this period of a creak or a throat: how long, how strong
    pmul: f32,
    pamp: f32,
}

impl LayerState {
    /// Pitch, FM depth, filter and loudness for the next block.
    fn control(&mut self, lt: f32) {
        let ly = &self.l;
        let u = (lt / self.len.max(1e-4)).min(1.0);
        let mut f = if ly.glide > 0.0 && ly.f1 > 0.0 && ly.f0 > 0.0 {
            let g = (lt / ly.glide).min(1.0);
            if ly.fmid > 0.0 {
                if g < ly.fpos {
                    ly.f0 * (ly.fmid / ly.f0).powf(g / ly.fpos)
                } else {
                    ly.fmid * (ly.f1 / ly.fmid).powf((g - ly.fpos) / (1.0 - ly.fpos))
                }
            } else {
                ly.f0 * (ly.f1 / ly.f0).powf(g)
            }
        } else {
            ly.f0
        };
        if ly.vib_depth != 0.0 {
            f *= (2.0f32).powf(ly.vib_depth * (TAU * ly.vib_rate * lt).sin() / 12.0);
        }
        self.f = f;
        self.inc = f / SR;
        self.minc = f * ly.fm_ratio / SR;
        self.idx = ly.fm_i0 + (ly.fm_i1 - ly.fm_i0) * u;
        if ly.filt != Filt::None {
            let c = if ly.cmid > 0.0 {
                if u < ly.cpos {
                    ly.c0 * (ly.cmid / ly.c0).powf(u / ly.cpos)
                } else {
                    ly.cmid * (ly.c1 / ly.cmid).powf((u - ly.cpos) / (1.0 - ly.cpos))
                }
            } else if ly.c1 > 0.0 && ly.c0 > 0.0 {
                ly.c0 * (ly.c1 / ly.c0).powf(u)
            } else {
                ly.c0
            };
            self.svf.set(c, ly.q);
        }
        let level = |t: f32| {
            let mut a = ly.env.at(t) * ly.gain;
            if ly.trem_depth > 0.0 {
                a *= 1.0 - ly.trem_depth * (0.5 + 0.5 * (TAU * ly.trem_rate * t).sin());
            }
            a
        };
        let now = level(lt);
        let next = level(lt + BLOCK as f32 / SR);
        self.amp = now;
        self.damp = (next - now) / BLOCK as f32;
    }
}

/// A sound being played: its layers, where it is in time, how much of it
/// goes into the room (the reverb), and where it is: how loud, to which
/// side, how far (far sounds are duller and more in the room).
pub struct Voice {
    layers: Vec<LayerState>,
    pub send: f32,
    pub gain: f32,
    n: u32,
    len: f32,
    side: (f32, f32),
    air: Option<(OnePole, OnePole)>,
    /// samples of silence before it starts
    wait: u32,
}

impl Voice {
    pub fn new(layers: Vec<Layer>, send: f32, gain: f32, seed: u32) -> Voice {
        let mut rng = Rng::new(seed.wrapping_mul(2_654_435_761).wrapping_add(7));
        let len = layers.iter().map(|l| l.end()).fold(0.0, f32::max);
        let layers = layers
            .into_iter()
            .map(|l| {
                let own = rng.u();
                let mut lrng = if l.seed != 0 {
                    Rng::new(seed ^ l.seed.wrapping_mul(0x9E37_79B9))
                } else {
                    Rng::new(own)
                };
                // the string starts as a burst of noise in a short delay line
                let pl = if l.wave == Wave::Pluck {
                    let n = (SR / l.f0.max(20.0)).round().max(2.0) as usize;
                    (0..n).map(|_| lrng.bi()).collect()
                } else {
                    Vec::new()
                };
                let bub = if l.wave == Wave::Bubbles {
                    vec![Bubble::default(); 8]
                } else {
                    Vec::new()
                };
                // struck things start from rest; slow swells start anywhere
                let phase = if l.env.a < 0.005 || l.seed != 0 {
                    0.0
                } else {
                    lrng.f()
                };
                let (gl, gr) = pan_lr(l.pan);
                LayerState {
                    l,
                    len: l.env.len(),
                    phase,
                    mphase: 0.0,
                    svf: Svf::default(),
                    hp: HighPass::new(l.hp.max(1.0)),
                    rng: lrng,
                    pl,
                    pi: 0,
                    gl,
                    gr,
                    k: 0,
                    f: l.f0,
                    inc: l.f0 / SR,
                    minc: l.f0 * l.fm_ratio / SR,
                    idx: 0.0,
                    amp: 0.0,
                    damp: 0.0,
                    pk: [0.0; 3],
                    br: 0.0,
                    gleft: 0,
                    gamp: 0.0,
                    gdec: 0.0,
                    bub,
                    pmul: 1.0,
                    pamp: 1.0,
                }
            })
            .collect();
        Voice {
            layers,
            send,
            gain,
            n: 0,
            len,
            side: (1.0, 1.0),
            air: None,
            wait: 0,
        }
    }

    /// Start a little later (what you find after you have dug for it).
    pub fn after(&mut self, secs: f32) {
        self.wait = (secs.max(0.0) * SR) as u32;
    }

    /// Put the sound somewhere: `gain` for its distance, `pan` -1 (left)
    /// to 1 (right), `far` 0 (here) to 1 (at the edge of hearing).
    pub fn place(&mut self, gain: f32, pan: f32, far: f32) {
        self.gain *= gain;
        let (l, r) = pan_lr(pan);
        self.side = (l * std::f32::consts::SQRT_2, r * std::f32::consts::SQRT_2);
        if far > 0.02 {
            // the air takes the highs, the room keeps more of the rest
            let cut = 1500.0 + 16_000.0 * (1.0 - far) * (1.0 - far);
            self.air = Some((OnePole::new(cut), OnePole::new(cut)));
            self.send = (self.send + 0.35 * far).min(1.0);
        }
    }

    pub fn len(&self) -> f32 {
        self.len
    }

    pub fn done(&self) -> bool {
        self.wait == 0 && self.n as f32 / SR > self.len + 0.01
    }

    /// The next stereo sample.
    pub fn frame(&mut self) -> (f32, f32) {
        if self.wait > 0 {
            self.wait -= 1;
            return (0.0, 0.0);
        }
        let t = self.n as f32 / SR;
        self.n += 1;
        let (mut l, mut r) = (0.0, 0.0);
        for s in self.layers.iter_mut() {
            let lt = t - s.l.start;
            if lt < 0.0 || lt > s.len {
                continue;
            }
            if s.k % BLOCK == 0 {
                s.control(lt);
            }
            s.k += 1;
            let f = s.f;
            let x = match s.l.wave {
                Wave::Sine => {
                    let mut ph = s.phase;
                    if s.l.fm_ratio > 0.0 {
                        ph += s.idx * (TAU * s.mphase).sin() / TAU;
                        s.mphase = fract(s.mphase + s.minc);
                    }
                    s.phase = fract(s.phase + s.inc);
                    (TAU * ph).sin()
                }
                Wave::Tri => {
                    let x = 4.0 * (s.phase - 0.5).abs() - 1.0;
                    s.phase = fract(s.phase + s.inc);
                    x
                }
                Wave::Noise => s.rng.bi(),
                Wave::Pink => pink(&mut s.pk, &mut s.rng),
                Wave::Brown => brown(&mut s.br, &mut s.rng),
                Wave::Pluck => {
                    let len = s.pl.len();
                    let a = s.pl[s.pi];
                    let b = s.pl[(s.pi + 1) % len];
                    s.pl[s.pi] = 0.5 * (a + b) * 0.996;
                    s.pi = (s.pi + 1) % len;
                    a
                }
                Wave::Crackle => {
                    if s.gleft > 0 {
                        s.gleft -= 1;
                        let x = s.rng.bi() * s.gamp;
                        s.gamp *= s.gdec;
                        x
                    } else {
                        if s.rng.f() < s.inc {
                            // many small ones, a few big ones
                            let size = s.rng.f();
                            let n = (s.l.a * (0.4 + 1.2 * size) * 0.001 * SR).max(2.0);
                            s.gleft = n as u32;
                            s.gamp = 0.2 + 0.8 * size * size;
                            s.gdec = (0.05f32).powf(1.0 / n);
                        }
                        0.0
                    }
                }
                Wave::Bubbles => {
                    if s.rng.f() < s.inc {
                        let lo = s.l.a.max(20.0);
                        let hi = s.l.b.max(lo + 1.0);
                        let bf = lo * (hi / lo).powf(s.rng.f());
                        let amp = (0.35 + 0.65 * s.rng.f()) * (lo / bf).powf(0.35);
                        // the quietest bubble gives way
                        let mut k = 0;
                        for (i, b) in s.bub.iter().enumerate() {
                            if b.amp < s.bub[k].amp {
                                k = i;
                            }
                        }
                        s.bub[k].start(bf, amp);
                    }
                    let mut x = 0.0;
                    for b in s.bub.iter_mut() {
                        x += b.run();
                    }
                    x
                }
                Wave::Creak => {
                    let x = ((-s.phase * 9.0).exp() - 0.111) * s.pamp;
                    let np = s.phase + (f * s.pmul / SR).min(0.45);
                    if np >= 1.0 {
                        s.pmul = (1.0 + s.l.a * s.rng.bi()).max(0.25);
                        s.pamp = 0.55 + 0.45 * s.rng.f();
                    }
                    s.phase = fract(np);
                    x
                }
                Wave::Throat => {
                    let dt = (f * s.pmul / SR).min(0.45);
                    let saw = 2.0 * s.phase - 1.0 - blep(s.phase, dt);
                    let breath = pink(&mut s.pk, &mut s.rng) * s.l.b;
                    let np = s.phase + dt;
                    if np >= 1.0 {
                        s.pmul = (1.0 + s.l.a * s.rng.bi()).max(0.3);
                        s.pamp = 1.0 - 0.5 * s.l.a.min(1.0) * s.rng.f();
                    }
                    s.phase = fract(np);
                    saw * s.pamp + breath
                }
            };
            let mut y = x;
            if s.l.filt != Filt::None {
                let (lo, band) = s.svf.run(y);
                y = if s.l.filt == Filt::Low { lo } else { band };
            }
            if s.l.hp > 0.0 {
                y = s.hp.run(y);
            }
            y *= s.amp;
            s.amp += s.damp;
            l += y * s.gl;
            r += y * s.gr;
        }
        if let Some((al, ar)) = self.air.as_mut() {
            l = al.run(l);
            r = ar.run(r);
        }
        (l * self.gain * self.side.0, r * self.gain * self.side.1)
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    fb: f32,
    damp: f32,
    store: f32,
}

impl Comb {
    fn new(n: usize, fb: f32, damp: f32) -> Comb {
        Comb {
            buf: vec![0.0; n],
            i: 0,
            fb,
            damp,
            store: 0.0,
        }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.store = y * (1.0 - self.damp) + self.store * self.damp;
        self.buf[self.i] = x + self.store * self.fb;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}

impl Allpass {
    fn new(n: usize) -> Allpass {
        Allpass {
            buf: vec![0.0; n],
            i: 0,
        }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let y = b - x;
        self.buf[self.i] = x + b * 0.5;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        y
    }
}

/// A large, dark stone room (after Freeverb): the space the sounds of the
/// vale share. How much of it is heard depends on where you are.
pub struct Reverb {
    cl: Vec<Comb>,
    cr: Vec<Comb>,
    al: Vec<Allpass>,
    ar: Vec<Allpass>,
}

impl Reverb {
    pub fn new(size: f32, damp: f32) -> Reverb {
        let combs = [1116usize, 1277, 1422, 1557, 1188, 1356];
        let aps = [556usize, 441, 341];
        Reverb {
            cl: combs.iter().map(|&n| Comb::new(n, size, damp)).collect(),
            cr: combs
                .iter()
                .map(|&n| Comb::new(n + 23, size, damp))
                .collect(),
            al: aps.iter().map(|&n| Allpass::new(n)).collect(),
            ar: aps.iter().map(|&n| Allpass::new(n + 23)).collect(),
        }
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let x = x * 0.02;
        let mut l = 0.0;
        let mut r = 0.0;
        for c in self.cl.iter_mut() {
            l += c.run(x);
        }
        for c in self.cr.iter_mut() {
            r += c.run(x);
        }
        for a in self.al.iter_mut() {
            l = a.run(l);
        }
        for a in self.ar.iter_mut() {
            r = a.run(r);
        }
        (l, r)
    }
}

/// A stereo echo with crossed feedback (ping-pong), for the bells of the
/// music.
pub struct Echo {
    bl: Vec<f32>,
    br: Vec<f32>,
    i: usize,
    fb: f32,
    tone: OnePole,
}

impl Echo {
    pub fn new(secs: f32, fb: f32) -> Echo {
        let n = (secs * SR) as usize;
        Echo {
            bl: vec![0.0; n],
            br: vec![0.0; n + n / 3],
            i: 0,
            fb,
            tone: OnePole::new(3000.0),
        }
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let nl = self.bl.len();
        let nr = self.br.len();
        let l = self.bl[self.i % nl];
        let r = self.br[self.i % nr];
        let back = self.tone.run((l + r) * 0.5);
        self.bl[self.i % nl] = x + r * self.fb;
        self.br[self.i % nr] = back * self.fb;
        self.i = self.i.wrapping_add(1);
        (l, r)
    }
}

/// Soft saturation for the master: loud moments bend instead of clipping.
#[inline]
pub fn soft(x: f32) -> f32 {
    if x.abs() < 0.6 {
        x
    } else {
        x.signum() * (0.6 + 0.4 * ((x.abs() - 0.6) / 0.4).tanh())
    }
}

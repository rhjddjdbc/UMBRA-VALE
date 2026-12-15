//! Pixel engine.
//!
//! Everything visual in the game is built from these pieces:
//!
//! * `Rgb` / `Rgba`: floating point colors (0.0 .. 1.0).
//! * `Layer`: an RGBA pixel layer with "over" and additive compositing plus
//!   drawing helpers (rect, ellipse, blob, ball, glow, line).
//! * `GBuffer`: the scene canvas. Per pixel it stores albedo, a surface
//!   normal, the ground point the pixel stands on, its height and an
//!   emissive term. Lighting is computed afterwards (deferred shading).
//! * Hash based value noise and a tiny seeded RNG (SplitMix64), so the world
//!   is deterministic and does not depend on external crates.

pub use crate::num::{ceil_i32, floor_i32};
use std::ops::{Add, Mul, Sub};

// ---------------------------------------------------------------------------
// Colors
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

pub const fn rgb(r: f32, g: f32, b: f32) -> Rgb {
    Rgb { r, g, b }
}

impl Rgb {
    pub const BLACK: Rgb = rgb(0.0, 0.0, 0.0);

    pub fn gray(v: f32) -> Rgb {
        rgb(v, v, v)
    }

    pub fn luma(self) -> f32 {
        0.299 * self.r + 0.587 * self.g + 0.114 * self.b
    }

    pub fn lerp(self, o: Rgb, t: f32) -> Rgb {
        rgb(
            self.r + (o.r - self.r) * t,
            self.g + (o.g - self.g) * t,
            self.b + (o.b - self.b) * t,
        )
    }

    /// Move the color toward its own gray value (0 = unchanged, 1 = gray).
    pub fn desat(self, amount: f32) -> Rgb {
        let l = self.luma();
        self.lerp(Rgb::gray(l), amount)
    }

    pub fn clamp01(self) -> Rgb {
        rgb(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
        )
    }

    pub fn to_u8(self) -> [u8; 3] {
        let c = self.clamp01();
        [
            (c.r * 255.0 + 0.5) as u8,
            (c.g * 255.0 + 0.5) as u8,
            (c.b * 255.0 + 0.5) as u8,
        ]
    }
}

impl Add for Rgb {
    type Output = Rgb;
    fn add(self, o: Rgb) -> Rgb {
        rgb(self.r + o.r, self.g + o.g, self.b + o.b)
    }
}

impl Sub for Rgb {
    type Output = Rgb;
    fn sub(self, o: Rgb) -> Rgb {
        rgb(self.r - o.r, self.g - o.g, self.b - o.b)
    }
}

impl Mul<f32> for Rgb {
    type Output = Rgb;
    fn mul(self, k: f32) -> Rgb {
        rgb(self.r * k, self.g * k, self.b * k)
    }
}

impl Mul<Rgb> for Rgb {
    type Output = Rgb;
    fn mul(self, o: Rgb) -> Rgb {
        rgb(self.r * o.r, self.g * o.g, self.b * o.b)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rgba {
    pub c: Rgb,
    pub a: f32,
}

// ---------------------------------------------------------------------------
// Small math helpers
// ---------------------------------------------------------------------------

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Angular wobble used by blobs: smooth, periodic and seed dependent.
pub fn blob_wobble(ang: f32, seed: u32, t: f32) -> f32 {
    let s = (seed % 1000) as f32 * 0.37;
    (ang * 3.0 + s + t).sin() * 0.5
        + (ang * 5.0 - s * 1.3 + t * 1.7).sin() * 0.3
        + (ang * 2.0 + s * 0.7).cos() * 0.2
}

// ---------------------------------------------------------------------------
// Layer: RGBA pixels with compositing and primitives
// ---------------------------------------------------------------------------

pub struct Layer {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Rgba>,
}

impl Layer {
    pub fn new(w: i32, h: i32) -> Layer {
        Layer {
            w,
            h,
            px: vec![Rgba::default(); (w.max(0) * h.max(0)) as usize],
        }
    }

    pub fn clear(&mut self) {
        for p in self.px.iter_mut() {
            *p = Rgba::default();
        }
    }

    #[inline]
    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            None
        } else {
            Some((y * self.w + x) as usize)
        }
    }

    /// Straight-alpha "over" blend of one pixel into the layer.
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        if let Some(i) = self.index(x, y) {
            let d = self.px[i];
            let oa = a + d.a * (1.0 - a);
            let oc = (c * a + d.c * (d.a * (1.0 - a))) * (1.0 / oa);
            self.px[i] = Rgba { c: oc, a: oa };
        }
    }

    /// Additive accumulation (glow layers).
    pub fn add(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.index(x, y) {
            let p = &mut self.px[i];
            p.c = p.c + c;
            p.a = 1.0;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb, a: f32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, c, a);
            }
        }
    }

    /// Filled ellipse with a soft one pixel edge.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb, a: f32) {
        let rx = rx.max(0.01);
        let ry = ry.max(0.01);
        let x0 = floor_i32(cx - rx - 1.0);
        let x1 = ceil_i32(cx + rx + 1.0);
        let y0 = floor_i32(cy - ry - 1.0);
        let y1 = ceil_i32(cy + ry + 1.0);
        let soft = rx.min(ry).max(0.5);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                let d = (dx * dx + dy * dy).sqrt();
                let edge = ((1.0 - d) * soft + 0.5).clamp(0.0, 1.0);
                if edge > 0.0 {
                    self.blend(x, y, c, a * edge);
                }
            }
        }
    }

    /// Organic blob: a circle whose radius is perturbed by angular noise.
    #[allow(clippy::too_many_arguments)]
    pub fn blob(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        wobble: f32,
        seed: u32,
        t: f32,
        c: Rgb,
        a: f32,
    ) {
        let ext = r + wobble + 1.0;
        for y in floor_i32(cy - ext)..=ceil_i32(cy + ext) {
            for x in floor_i32(cx - ext)..=ceil_i32(cx + ext) {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt();
                let rr = r + wobble * blob_wobble(dy.atan2(dx), seed, t);
                let edge = (rr - d + 0.5).clamp(0.0, 1.0);
                if edge > 0.0 {
                    self.blend(x, y, c, a * edge);
                }
            }
        }
    }

    /// Shaded sphere with a baked directional light (used for UI art).
    pub fn ball(&mut self, cx: f32, cy: f32, r: f32, base: Rgb, light: [f32; 3], a: f32) {
        let l = normalize(light);
        for y in floor_i32(cy - r - 1.0)..=ceil_i32(cy + r + 1.0) {
            for x in floor_i32(cx - r - 1.0)..=ceil_i32(cx + r + 1.0) {
                let nx = (x as f32 + 0.5 - cx) / r;
                let ny = (y as f32 + 0.5 - cy) / r;
                let d2 = nx * nx + ny * ny;
                if d2 > 1.0 {
                    continue;
                }
                let nz = (1.0 - d2).sqrt();
                let lam = (nx * l[0] + ny * l[1] + nz * l[2]).max(0.0);
                let spec = lam.powf(14.0) * 0.18;
                self.blend(x, y, base * (0.22 + 0.78 * lam) + Rgb::gray(spec), a);
            }
        }
    }

    /// Additive radial glow with smooth quadratic falloff.
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, intensity: f32) {
        for y in floor_i32(cy - r)..=ceil_i32(cy + r) {
            for x in floor_i32(cx - r)..=ceil_i32(cx + r) {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt() / r;
                if d < 1.0 {
                    let k = (1.0 - d) * (1.0 - d) * intensity;
                    self.add(x, y, c * k);
                }
            }
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        let steps = ceil_i32((x1 - x0).abs().max((y1 - y0).abs())).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            self.blend(
                floor_i32(x0 + (x1 - x0) * t),
                floor_i32(y0 + (y1 - y0) * t),
                c,
                a,
            );
        }
    }

    /// Composite this layer over an opaque image (same size, row major).
    pub fn composite_over(&self, dst: &mut [Rgb]) {
        for (d, p) in dst.iter_mut().zip(self.px.iter()) {
            if p.a > 0.0 {
                *d = d.lerp(p.c, p.a);
            }
        }
    }

    /// Composite this layer over an opaque image at an offset.
    pub fn composite_at(&self, dst: &mut [Rgb], dst_w: i32, dst_h: i32, ox: i32, oy: i32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let (dx, dy) = (x + ox, y + oy);
                if dx < 0 || dy < 0 || dx >= dst_w || dy >= dst_h {
                    continue;
                }
                let p = self.px[(y * self.w + x) as usize];
                if p.a > 0.0 {
                    let i = (dy * dst_w + dx) as usize;
                    dst[i] = dst[i].lerp(p.c, p.a);
                }
            }
        }
    }

    /// Add this layer (treated as light) onto an opaque image.
    pub fn composite_add(&self, dst: &mut [Rgb]) {
        for (d, p) in dst.iter_mut().zip(self.px.iter()) {
            if p.a > 0.0 {
                *d = *d + p.c;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// GBuffer: the lit scene canvas
// ---------------------------------------------------------------------------

/// Normal of flat ground (pointing toward the viewer / sky).
pub const N_UP: [f32; 3] = [0.0, 0.0, 1.0];

pub struct GBuffer {
    pub w: i32,
    pub h: i32,
    /// World pixel shown at screen pixel (0, 0).
    pub ox: i32,
    pub oy: i32,
    pub albedo: Vec<Rgb>,
    pub emissive: Vec<Rgb>,
    pub normal: Vec<[f32; 3]>,
    /// World y of the ground point this pixel stands on (for tall objects
    /// this is the foot of the object, which makes light and shadow behave).
    pub ground_y: Vec<f32>,
    /// Height above the ground.
    pub z: Vec<f32>,
    pub solid: Vec<bool>,
    /// Reflective water surface.
    pub water: Vec<bool>,
}

impl GBuffer {
    pub fn new(w: i32, h: i32) -> GBuffer {
        let n = (w.max(0) * h.max(0)) as usize;
        GBuffer {
            w,
            h,
            ox: 0,
            oy: 0,
            albedo: vec![Rgb::BLACK; n],
            emissive: vec![Rgb::BLACK; n],
            normal: vec![N_UP; n],
            ground_y: vec![0.0; n],
            z: vec![0.0; n],
            solid: vec![false; n],
            water: vec![false; n],
        }
    }

    pub fn begin(&mut self, ox: i32, oy: i32) {
        self.ox = ox;
        self.oy = oy;
        for v in self.albedo.iter_mut() {
            *v = Rgb::BLACK;
        }
        for v in self.emissive.iter_mut() {
            *v = Rgb::BLACK;
        }
        for v in self.normal.iter_mut() {
            *v = N_UP;
        }
        for v in self.z.iter_mut() {
            *v = 0.0;
        }
        for v in self.solid.iter_mut() {
            *v = false;
        }
        for v in self.water.iter_mut() {
            *v = false;
        }
        let w = self.w;
        for (i, v) in self.ground_y.iter_mut().enumerate() {
            *v = (oy + i as i32 / w) as f32 + 0.5;
        }
    }

    #[inline]
    pub fn index_world(&self, wx: i32, wy: i32) -> Option<usize> {
        let sx = wx - self.ox;
        let sy = wy - self.oy;
        if sx < 0 || sy < 0 || sx >= self.w || sy >= self.h {
            None
        } else {
            Some((sy * self.w + sx) as usize)
        }
    }

    /// Flat ground pixel.
    pub fn ground(&mut self, wx: i32, wy: i32, albedo: Rgb) {
        if let Some(i) = self.index_world(wx, wy) {
            self.albedo[i] = albedo;
            self.emissive[i] = Rgb::BLACK;
            self.normal[i] = N_UP;
            self.ground_y[i] = wy as f32 + 0.5;
            self.z[i] = 0.0;
            self.solid[i] = true;
            self.water[i] = false;
        }
    }

    pub fn water_px(&mut self, wx: i32, wy: i32, albedo: Rgb) {
        self.ground(wx, wy, albedo);
        if let Some(i) = self.index_world(wx, wy) {
            self.water[i] = true;
        }
    }

    /// Surface pixel of an object standing on the ground at `ground_y`.
    #[allow(clippy::too_many_arguments)]
    pub fn put(&mut self, wx: i32, wy: i32, albedo: Rgb, n: [f32; 3], ground_y: f32, a: f32) {
        if a <= 0.0 {
            return;
        }
        if let Some(i) = self.index_world(wx, wy) {
            if a >= 0.999 || !self.solid[i] {
                self.albedo[i] = albedo;
            } else {
                self.albedo[i] = self.albedo[i].lerp(albedo, a);
            }
            self.emissive[i] = self.emissive[i] * (1.0 - a);
            if a >= 0.5 {
                self.normal[i] = n;
                self.ground_y[i] = ground_y;
                self.z[i] = (ground_y - (wy as f32 + 0.5)).max(0.0);
                self.water[i] = false;
            }
            self.solid[i] = true;
        }
    }

    /// Add light emitted by a pixel (fire, runes, eyes).
    pub fn emit(&mut self, wx: i32, wy: i32, c: Rgb) {
        if let Some(i) = self.index_world(wx, wy) {
            self.emissive[i] = self.emissive[i] + c;
            self.solid[i] = true;
        }
    }

    /// Pull the albedo of a ground pixel toward a color (painted warnings
    /// that must read in broad daylight too).
    pub fn tint(&mut self, wx: i32, wy: i32, c: Rgb, a: f32) {
        if let Some(i) = self.index_world(wx, wy) {
            if self.z[i] < 0.5 {
                self.albedo[i] = self.albedo[i].lerp(c, a.clamp(0.0, 1.0));
            }
        }
    }

    /// Multiply the albedo of ground pixels (contact shadows).
    pub fn shade(&mut self, wx: i32, wy: i32, k: f32) {
        if let Some(i) = self.index_world(wx, wy) {
            if self.z[i] < 0.5 {
                self.albedo[i] = self.albedo[i] * (1.0 - k.clamp(0.0, 1.0));
            }
        }
    }

    pub fn shade_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, k: f32) {
        for y in floor_i32(cy - ry - 1.0)..=ceil_i32(cy + ry + 1.0) {
            for x in floor_i32(cx - rx - 1.0)..=ceil_i32(cx + rx + 1.0) {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                let d = dx * dx + dy * dy;
                if d < 1.0 {
                    self.shade(x, y, k * (1.0 - d));
                }
            }
        }
    }

    /// Sphere with real normals; it is lit later by the lighting pass.
    pub fn ball(&mut self, cx: f32, cy: f32, r: f32, albedo: Rgb, ground_y: f32, a: f32) {
        let r = r.max(0.3);
        for y in floor_i32(cy - r - 1.0)..=ceil_i32(cy + r + 1.0) {
            for x in floor_i32(cx - r - 1.0)..=ceil_i32(cx + r + 1.0) {
                let nx = (x as f32 + 0.5 - cx) / r;
                let ny = (y as f32 + 0.5 - cy) / r;
                let d2 = nx * nx + ny * ny;
                if d2 > 1.0 {
                    continue;
                }
                let nz = (1.0 - d2).sqrt();
                let ao = 0.72 + 0.28 * nz;
                self.put(x, y, albedo * ao, [nx, ny, nz], ground_y, a);
            }
        }
    }

    /// Wobbly sphere (foliage, flesh, shadow matter).
    #[allow(clippy::too_many_arguments)]
    pub fn blob(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        wobble: f32,
        seed: u32,
        t: f32,
        albedo: Rgb,
        ground_y: f32,
        a: f32,
    ) {
        let ext = r + wobble + 1.0;
        // The wobble is never more than one either way (0.5 + 0.3 + 0.2), so
        // a pixel further out than this is outside whatever the wobble says,
        // and needs no angle and no sines to be passed over (the margin is
        // for rounding).
        let reach = (r + wobble.abs() * 1.001).max(0.3) + 1e-3;
        for y in floor_i32(cy - ext)..=ceil_i32(cy + ext) {
            for x in floor_i32(cx - ext)..=ceil_i32(cx + ext) {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt();
                if d > reach {
                    continue;
                }
                let rr = (r + wobble * blob_wobble(dy.atan2(dx), seed, t)).max(0.3);
                if d > rr {
                    continue;
                }
                let nx = dx / rr;
                let ny = dy / rr;
                let nz = (1.0 - (nx * nx + ny * ny).min(1.0)).sqrt();
                let ao = 0.7 + 0.3 * nz;
                self.put(x, y, albedo * ao, [nx, ny, nz], ground_y, a);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Noise and RNG (deterministic, seed based)
// ---------------------------------------------------------------------------

#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    h
}

/// Hash to a float in [0, 1).
#[inline]
pub fn hashf(x: i32, y: i32, seed: u32) -> f32 {
    (hash2(x, y, seed) & 0x00ff_ffff) as f32 / 16_777_216.0
}

/// Smooth value noise in [0, 1].
pub fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = floor_i32(x);
    let yi = floor_i32(y);
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hashf(xi, yi, seed);
    let b = hashf(xi + 1, yi, seed);
    let c = hashf(xi, yi + 1, seed);
    let d = hashf(xi + 1, yi + 1, seed);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    top + (bot - top) * v
}

/// Fractal value noise in [0, 1].
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += value_noise(x * f, y * f, seed.wrapping_add(o * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    sum / norm
}

/// SplitMix64: small, fast, good enough for world generation and effects.
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in [0, 1).
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform integer in [lo, hi).
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            lo
        } else {
            lo + (self.next_u64() % (hi - lo) as u64) as i32
        }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    /// Symmetric float in [-a, a).
    pub fn spread(&mut self, a: f32) -> f32 {
        (self.f32() * 2.0 - 1.0) * a
    }
}

//! Rounding without a call into the maths library.
//!
//! On x86-64 without SSE4.1, which is what Rust builds for unless told
//! otherwise, `floor`, `ceil`, `trunc` and `fract` are function calls (into a
//! routine written in software). The light and the noise round for every
//! pixel, and the music for every sample of every voice. These give the very
//! same results, bit for bit, for every f32, and cost a few instructions.

/// `v.floor() as i32`, the same for every f32 (NaN and the infinities too).
#[inline(always)]
pub fn floor_i32(v: f32) -> i32 {
    let i = v as i32;
    if (i as f32) > v {
        i.saturating_sub(1)
    } else {
        i
    }
}

/// `v.ceil() as i32`, the same way.
#[inline(always)]
pub fn ceil_i32(v: f32) -> i32 {
    let i = v as i32;
    if (i as f32) < v {
        i.saturating_add(1)
    } else {
        i
    }
}

/// `v.trunc()`, the same for every f32: from 2^23 on an f32 has no fraction
/// left (and NaN and the infinities are their own truncation), and below it
/// the integer part fits an i32; it keeps the sign of `v`, as `trunc` does
/// (-0.5 truncates to -0.0).
#[inline(always)]
pub fn trunc(v: f32) -> f32 {
    if v.abs() < 8_388_608.0 {
        ((v as i32) as f32).copysign(v)
    } else {
        v
    }
}

/// `v.fract()` (that is `v - v.trunc()`), the same for every f32. Most of
/// the time it is a phase that has just taken a step, somewhere in (0, 2):
/// there the integer part is 0 or 1 and needs no conversion. (Zero takes the
/// long way: fract(-0.0) is +0.0.)
#[inline(always)]
pub fn fract(v: f32) -> f32 {
    if v > 0.0 && v < 1.0 {
        v
    } else if (1.0..2.0).contains(&v) {
        v - 1.0
    } else {
        v - trunc(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Rng;

    /// The same results as the library's, bit for bit: millions of f32 at
    /// random (any bit pattern), millions of the small numbers the game
    /// uses, and the edges.
    #[test]
    fn the_fast_rounding_is_exact() {
        let mut r = Rng::new(7);
        let check = |v: f32| {
            assert_eq!(
                floor_i32(v),
                v.floor() as i32,
                "floor {:?} ({:#x})",
                v,
                v.to_bits()
            );
            assert_eq!(
                ceil_i32(v),
                v.ceil() as i32,
                "ceil {:?} ({:#x})",
                v,
                v.to_bits()
            );
            let (a, b) = (trunc(v), v.trunc());
            assert!(
                a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
                "trunc {:?}",
                v
            );
            let (a, b) = (fract(v), v.fract());
            assert!(
                a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
                "fract {:?}",
                v
            );
        };
        for _ in 0..4_000_000 {
            check(f32::from_bits(r.next_u64() as u32));
        }
        for _ in 0..2_000_000 {
            check((r.f32() - 0.5) * 2000.0);
            // a phase, as the music keeps it, and one that took a big step
            check(r.f32() + r.f32() * 0.05);
            check(r.f32() * 2.0);
        }
        for k in -300..300 {
            let v = k as f32 * 0.5;
            for d in [-1e-6f32, 0.0, 1e-6] {
                check(v + d);
            }
            check(f32::from_bits(v.to_bits().wrapping_add(1)));
            check(f32::from_bits(v.to_bits().wrapping_sub(1)));
        }
        // the display curve skips the power where it is 0 anyway
        let curve = |v: f32| crate::render::tone(crate::engine::rgb(v, v, v)).r;
        for _ in 0..200_000 {
            let v = f32::from_bits(r.next_u64() as u32);
            let (a, b) = (curve(v), v.max(0.0).powf(0.82));
            assert!(
                a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
                "tone {:?}",
                v
            );
        }
        for v in [
            0.0,
            -0.0,
            f32::NAN,
            -1.0,
            f32::NEG_INFINITY,
            1e-40,
            0.5,
            1.0,
            3.0,
        ] {
            let (a, b) = (curve(v), v.max(0.0).powf(0.82));
            assert!(
                a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
                "tone {:?}",
                v
            );
        }
        for v in [
            0.0,
            -0.0,
            f32::MIN_POSITIVE,
            -f32::MIN_POSITIVE,
            f32::from_bits(1),
            f32::from_bits(0x8000_0001),
            f32::EPSILON,
            0.5,
            -0.5,
            0.99999994,
            -0.99999994,
            0.49999997,
            -0.49999997,
            8_388_607.5,
            -8_388_607.5,
            8_388_608.0,
            -8_388_608.0,
            16_777_217.0,
            2_147_483_520.0,
            2_147_483_648.0,
            -2_147_483_648.0,
            -2_147_483_904.0,
            3e9,
            -3e9,
            f32::MAX,
            f32::MIN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            -f32::NAN,
        ] {
            check(v);
        }
    }
}

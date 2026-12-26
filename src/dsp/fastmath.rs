//! Branch-free polynomial math for the hot loops, written so LLVM vectorises it on
//! both SSE2 and NEON (no `floor`/`round` calls: baseline x86-64 has no instruction
//! for them and would call into libm once per lane).
//!
//! Every function is within ~2 ulp of the libm result over the range it is used in;
//! `fast_math_is_as_good_as_libm` in `tests.rs` holds them to that.

/// `1.5 * 2^23`: adding it leaves `round(x)` in the low mantissa bits.
const ROUND_MAGIC: f32 = 12_582_912.0;

/// `2^x` for `|x| < 126`. Exactly 1 at `x = 0`.
#[inline(always)]
pub fn exp2(x: f32) -> f32 {
    let t = x + ROUND_MAGIC;
    let i = (t.to_bits() as i32).wrapping_sub(ROUND_MAGIC.to_bits() as i32);
    let f = x - (t - ROUND_MAGIC);
    let q = core::f32::consts::LN_2
        + f * (0.240_226_5
            + f * (0.055_503_28 + f * (0.009_618_006 + f * (0.001_340_024_9 + f * 0.000_154_758_76))));
    let p = 1.0 + f * q;
    f32::from_bits((p.to_bits() as i32).wrapping_add(i << 23) as u32)
}

/// `log2(x)` for normal positive `x`.
#[inline(always)]
pub fn log2(x: f32) -> f32 {
    // Split so the mantissa lands in [sqrt(1/2), sqrt(2)).
    let bits = x.to_bits() as i32;
    let e = (bits.wrapping_sub(0x3f35_04f3)) >> 23;
    let m = f32::from_bits(bits.wrapping_sub(e << 23) as u32);
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let l = 2.885_39 + z2 * (0.961_798_85 + z2 * (0.576_713_86 + z2 * 0.431_748_36));
    e as f32 + z * l
}

/// `sin(2*pi*v)` for `v` in `[-0.25, 0.25]` turns.
#[inline(always)]
pub fn sin_quarter(v: f32) -> f32 {
    let z = v * v;
    v * (6.283_185_5
        + z * (-41.341_7 + z * (81.605_225 + z * (-76.704_285 + z * (42.009_83 - z * 14.394_304)))))
}

/// `sin(2*pi*u)` for `u` in `[0, 1]` turns.
#[inline(always)]
pub fn sin_turns(u: f32) -> f32 {
    // sin(2 pi u) = -sin(2 pi (u - 1/2)), then fold the outer quarters back in.
    let v = u - 0.5;
    let folded = 0.5_f32.copysign(v) - v;
    let v = if v.abs() > 0.25 { folded } else { v };
    -sin_quarter(v)
}

/// `(1 - cos(pi * mu)) / 2` for `mu` in `[0, 1]`: the raised-cosine blend.
#[inline(always)]
pub fn cosine_blend(mu: f32) -> f32 {
    0.5 + 0.5 * sin_quarter((mu - 0.5) * 0.5)
}

/// `tanh(x)`, accurate in relative terms down to the smallest signals.
#[inline(always)]
pub fn tanh(x: f32) -> f32 {
    let a = x.abs();
    if a < 0.625 {
        let z = x * x;
        x + x
            * z
            * (-0.333_333_28
                + z * (0.133_327_95 + z * (-0.053_854_07 + z * (0.021_010_078 - z * 0.006_113_188_3))))
    } else {
        let e = exp2((2.0 * core::f32::consts::LOG2_E) * a.min(10.0));
        (1.0 - 2.0 / (e + 1.0)).copysign(x)
    }
}

/// `i % len` for an `i` less than two laps round.
#[inline(always)]
pub fn wrap(i: usize, len: usize) -> usize {
    if i >= len { i - len } else { i }
}

/// Straight up to `knee`, then bends without a corner toward `ceiling`.
#[inline]
pub fn soft_ceiling(x: f32, knee: f32, ceiling: f32) -> f32 {
    let over = x.abs() - knee;
    if over <= 0.0 {
        return x;
    }
    let room = ceiling - knee;
    (knee + room * tanh(over / room)).copysign(x)
}

/// Largest magnitude in a slice. Eight lanes wide, so the search costs almost nothing
/// next to the audio it guards. (`max` is associative: same answer as one at a time.)
#[inline]
pub fn peak_abs(buf: &[f32]) -> f32 {
    let mut lanes = [0.0_f32; 8];
    let (chunks, rest) = buf.as_chunks::<8>();
    for c in chunks {
        for (m, &s) in lanes.iter_mut().zip(c) {
            let a = s.abs();
            *m = if a > *m { a } else { *m };
        }
    }
    let mut pk = 0.0_f32;
    for &m in lanes.iter().chain(rest) {
        let a = m.abs();
        if a > pk {
            pk = a;
        }
    }
    pk
}

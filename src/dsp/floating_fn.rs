//! Floating Function (`ff`) shared lock-free curve buffer & `Quereechungke`
//! modulation engine recovered from AL 2.0.4 (`0x001c86f8`, `PICT 178`) [DUMP].
//!
//! Classic AL 2.0.4 used a 400-point user-drawn curve on a marigold stave canvas.
//! Here we store 64 atomic knots linearly interpolated across 400 samples so the
//! UI can draw freely while the audio thread reads lock-free with zero allocation.

use crate::dsp::rng::KatunRng;
use core::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, Ordering};

pub const FF_KNOTS: usize = 64;
pub const FF_POINTS: usize = 400; // [DUMP] exact AL 1 & 2 table size

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FfMode {
    Fixed = 0,       // AL2 mode 0
    Rand1ToMax = 1,  // AL2 mode 1
    RandMinMax = 2,  // AL2 mode 777
    FfCurve = 3,     // AL2 mode 999
    StrangeGoat = 4, // AL2 mode 333
}

impl FfMode {
    #[inline]
    pub fn from_index(i: i64) -> Self {
        match i.clamp(0, 4) {
            0 => Self::Fixed,
            1 => Self::Rand1ToMax,
            2 => Self::RandMinMax,
            3 => Self::FfCurve,
            _ => Self::StrangeGoat,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FfPresetShape {
    SineArch,
    GoldenSpiral,
    RampDown,
    Sawtooth,
    DualPeak,
    ChaosWalk,
}

/// Lock-free shared Floating Function contour shared between GUI and DSP threads.
pub struct FloatingFunctionBank {
    knots: [AtomicU32; FF_KNOTS],
}

impl FloatingFunctionBank {
    pub fn new() -> Self {
        let bank = Self {
            knots: core::array::from_fn(|_| AtomicU32::new(0.5_f32.to_bits())),
        };
        bank.load_preset(FfPresetShape::GoldenSpiral);
        bank
    }

    #[inline]
    pub fn get_knot(&self, idx: usize) -> f32 {
        let bits = self.knots[idx.min(FF_KNOTS - 1)].load(Ordering::Relaxed);
        f32::from_bits(bits).clamp(0.0, 1.0)
    }

    #[inline]
    pub fn set_knot(&self, idx: usize, val: f32) {
        if idx < FF_KNOTS {
            let clamped = if val.is_finite() { val.clamp(0.0, 1.0) } else { 0.5 };
            self.knots[idx].store(clamped.to_bits(), Ordering::Relaxed);
        }
    }

    /// Copy the contour out of its atomics, once per slice.
    #[inline]
    pub fn snapshot(&self) -> [f32; FF_KNOTS] {
        core::array::from_fn(|i| self.get_knot(i))
    }

    /// Sample the Floating Function at normalized phase `t in [0, 1]` using
    /// linear interpolation across the 64 knots (equivalent to 400-pt lookup).
    #[inline]
    pub fn sample(&self, phase: f32) -> f32 {
        let p = phase.rem_euclid(1.0) * (FF_KNOTS - 1) as f32;
        let i0 = (p as usize).min(FF_KNOTS - 2);
        let frac = p - i0 as f32;
        let a = self.get_knot(i0);
        let b = self.get_knot(i0 + 1);
        a + (b - a) * frac
    }

    /// Fill a 400-point bipolar wavetable `[-1, 1]` from the Floating Function
    /// (used by DyFM `FF Table` waveform mode).
    pub fn fill_bipolar_400(&self, out: &mut [f32; FF_POINTS]) {
        for (i, slot) in out.iter_mut().enumerate() {
            let phase = i as f32 / (FF_POINTS - 1) as f32;
            *slot = self.sample(phase) * 2.0 - 1.0;
        }
    }

    pub fn load_preset(&self, shape: FfPresetShape) {
        let mut rng = KatunRng::new(0x1997_2004);
        let mut walk = 0.5_f32;
        for i in 0..FF_KNOTS {
            let u = i as f32 / (FF_KNOTS - 1) as f32;
            let v = match shape {
                FfPresetShape::SineArch => 0.5 + 0.44 * (TAU * u - PI * 0.5).sin(),
                FfPresetShape::GoldenSpiral => {
                    // Golden ratio damped oscillation (phi = (1 + sqrt(5))/2)
                    let phi = (1.0_f32 + 5.0_f32.sqrt()) * 0.5;
                    let env = 0.15 + 0.85 * (1.0 - u * 0.45);
                    0.5 + 0.45 * env * (TAU * u * phi).sin() * (PI * u).sin().sqrt()
                }
                FfPresetShape::RampDown => 0.94 - 0.86 * u,
                FfPresetShape::Sawtooth => (u * 3.0).fract() * 0.88 + 0.06,
                FfPresetShape::DualPeak => {
                    let a = (-((u - 0.28) / 0.13).powi(2)).exp();
                    let b = (-((u - 0.72) / 0.16).powi(2)).exp();
                    0.08 + 0.86 * (a * 0.95 + b * 0.82).min(1.0)
                }
                FfPresetShape::ChaosWalk => {
                    walk = (walk + rng.next_bipolar() * 0.18).clamp(0.06, 0.94);
                    walk
                }
            };
            self.set_knot(i, v);
        }
    }

    pub fn invert(&self) {
        for i in 0..FF_KNOTS {
            self.set_knot(i, 1.0 - self.get_knot(i));
        }
    }

    pub fn reverse(&self) {
        let mut tmp = [0.0_f32; FF_KNOTS];
        for (i, slot) in tmp.iter_mut().enumerate() {
            *slot = self.get_knot(FF_KNOTS - 1 - i);
        }
        for (i, &v) in tmp.iter().enumerate() {
            self.set_knot(i, v);
        }
    }

    pub fn smooth(&self) {
        let mut tmp = [0.0_f32; FF_KNOTS];
        for (i, slot) in tmp.iter_mut().enumerate() {
            let prev = self.get_knot(i.saturating_sub(1));
            let cur = self.get_knot(i);
            let next = self.get_knot((i + 1).min(FF_KNOTS - 1));
            *slot = 0.25 * prev + 0.5 * cur + 0.25 * next;
        }
        for (i, &v) in tmp.iter().enumerate() {
            self.set_knot(i, v);
        }
    }
}

impl Default for FloatingFunctionBank {
    fn default() -> Self {
        Self::new()
    }
}

/// [`FloatingFunctionBank::sample`] on a snapshot, for a phase already in `[0, 1)`.
#[inline(always)]
pub fn sample_knots(knots: &[f32; FF_KNOTS], phase: f32) -> f32 {
    let p = phase * (FF_KNOTS - 1) as f32;
    let i0 = (p as usize).min(FF_KNOTS - 2);
    let frac = p - i0 as f32;
    knots[i0] + (knots[i0 + 1] - knots[i0]) * frac
}

/// Evaluates AL 2.0.4's `Quereechungke` modulation across `[lo, hi]` [DUMP].
#[inline]
pub fn eval_quereechungke(
    mode: FfMode,
    nominal: f32,
    lo: f32,
    hi: f32,
    ff_val: f32,
    goat_state: &mut f32,
    rng: &mut KatunRng,
) -> f32 {
    let lo = lo.min(hi);
    let hi = hi.max(lo);
    match mode {
        FfMode::Fixed => nominal.clamp(lo, hi),
        FfMode::Rand1ToMax => {
            let max_v = nominal.clamp(lo, hi);
            lo + rng.next_f32() * (max_v - lo)
        }
        FfMode::RandMinMax => lo + rng.next_f32() * (hi - lo),
        FfMode::FfCurve => lo + ff_val.clamp(0.0, 1.0) * (hi - lo),
        FfMode::StrangeGoat => {
            // Stochastic pull toward the Floating Function with random wander
            let step = (ff_val - *goat_state) * 0.22 + rng.next_bipolar() * 0.16;
            *goat_state = (*goat_state + step).clamp(0.0, 1.0);
            lo + *goat_state * (hi - lo)
        }
    }
}

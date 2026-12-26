//! `ADD` — Addycyon, or puttinge to for encrese, Addicio. (AL 5.07) `[DUMP]`.
//!
//! White-box recovered from `AddycyonChushin::theartofNombryng`, `_ThefirmestfaithisinThefewestwords`
//! (`0xcfcdb`), `_derivare` (`0xd6e46`), `_hardpunchertone` (`0xd044f`), `_calcjustintonationpitch`
//! (`0x9af52`), `_yetNonePerceivesItMove` (`0xcfc57`), and `_muledelayl/r` (`0x9b07e`):
//! - 3 oscillator banks (`Sine`, `Square`, `SinePulse`) with derived Just Intonation overtones
//!   (wrapping derived frequencies `> 10,000 Hz` down by `* 0.5` `[DUMP]`).
//! - Input audio passes through per-partial SVF filters (LP/BP/HP) that amplitude-modulate the
//!   harmonic partials (harmonic vocoder / additive resynthesis).
//! - Each bank passes through Akira's exact 4-point sample-and-hold **4-way interpolator**
//!   (`_theDialStirs` + `_yetNonePerceivesItMove`: `Linear`, `Cosine`, `Cubic`, `Hermite`).
//! - Summed harmonic cloud feeds through the exact stereo feedback **`_muledelayl/r`** line!
//!
//! The six partials of both channels run side by side as twelve SIMD lanes.

use crate::dsp::dsv::SvfBank;
use crate::dsp::fastmath::{cosine_blend, sin_turns, tanh};

/// Exact 12-tone 5-limit Just Intonation ratios recovered from `_calcjustintonationpitch` (`0x9af52`) `[DUMP]`.
pub const JUST_INTONATION_RATIOS: [f64; 12] = [
    1.0,
    25.0 / 24.0, // 1.0416667
    9.0 / 8.0,   // 1.125
    6.0 / 5.0,   // 1.2
    5.0 / 4.0,   // 1.25
    4.0 / 3.0,   // 1.3333333
    45.0 / 32.0, // 1.40625
    3.0 / 2.0,   // 1.5
    8.0 / 5.0,   // 1.6
    5.0 / 3.0,   // 1.6666667
    9.0 / 5.0,   // 1.8
    15.0 / 8.0,  // 1.875
];

/// Exact `_sinepulsewave` (`0x9b68e`) hybrid waveform from AL 5 `Jayb` & `Addycyon` `[DUMP]`:
/// `u in [0, 1)`: half linear ascending ramp (`2u - 1` for `u <= 0.5`), half inverted sine lobe.
#[inline]
pub fn eval_al5_wave(wave_type: i64, phase01: f32) -> f32 {
    let u = phase01 - phase01.floor();
    match wave_type {
        0 => (core::f32::consts::TAU * u).sin(),
        1 => if u < 0.5 { 1.0 } else { -1.0 },
        _ => {
            if u <= 0.5 {
                2.0 * u - 1.0
            } else {
                (-core::f32::consts::TAU * u).sin()
            }
        }
    }
}

/// Exact 4-way interpolator recovered from `_yetNonePerceivesItMove` (`0xcfc57`) `[DUMP]`.
#[inline]
pub fn interp_4way(mode: i64, y0: f32, y1: f32, y2: f32, y3: f32, mu: f32) -> f32 {
    match mode {
        0 => {
            // _iLinear
            y1 * (1.0 - mu) + y2 * mu
        }
        1 => {
            // _iCosine
            let mu2 = cosine_blend(mu);
            y1 * (1.0 - mu2) + y2 * mu2
        }
        2 => {
            // _iCubic
            let mu2 = mu * mu;
            let a0 = y3 - y2 - y0 + y1;
            let a1 = y0 - y1 - a0;
            let a2 = y2 - y0;
            let a3 = y1;
            a0 * mu * mu2 + a1 * mu2 + a2 * mu + a3
        }
        _ => {
            // _iHermite (tension = 0, bias = 0 matching fldz at 0xcfcb7!)
            let mu2 = mu * mu;
            let mu3 = mu2 * mu;
            let m0 = (y1 - y0) * 0.5 + (y2 - y1) * 0.5;
            let m1 = (y2 - y1) * 0.5 + (y3 - y2) * 0.5;
            let a0 = 2.0 * mu3 - 3.0 * mu2 + 1.0;
            let a1 = mu3 - 2.0 * mu2 + mu;
            let a2 = mu3 - mu2;
            let a3 = -2.0 * mu3 + 3.0 * mu2;
            a0 * y1 + a1 * m0 + a2 * m1 + a3 * y2
        }
    }
}

/// Longest `_muledelay`: four periods of the lowest fundamental, right side 13.5% longer.
const MAX_MULE_SECONDS: f32 = 0.160;
const NUM_PARTIALS: usize = 6; // 3 fundamental banks + 3 derived Just-Intonation partials
/// Left partials in lanes `0..6`, right partials in lanes `6..12`.
const LANES: usize = 2 * NUM_PARTIALS;

/// Sample-and-hold history of one bank, both channels.
#[derive(Clone, Copy, Default)]
struct InterpState {
    hist: [[f32; 4]; 2],
    count: usize,
}

impl InterpState {
    #[inline]
    fn process(&mut self, x: [f32; 2], stride: usize, mode: i64) -> [f32; 2] {
        if stride <= 1 {
            return x;
        }
        if self.count == 0 {
            for (h, x) in self.hist.iter_mut().zip(x) {
                *h = [h[1], h[2], h[3], x];
            }
        }
        let mu = self.count as f32 / stride as f32;
        self.count += 1;
        if self.count >= stride {
            self.count = 0;
        }
        self.hist.map(|h| interp_4way(mode, h[0], h[1], h[2], h[3], mu))
    }
}

/// Block-constant settings for [`AddycyonProcessor`].
#[derive(Clone, Copy)]
pub struct AddycyonSettings {
    /// `0 = Sine`, `1 = Square`, `2 = SinePulse`.
    pub wave: i64,
    /// `0 = Linear`, `1 = Cosine`, `2 = Cubic`, `3 = Hermite`.
    pub interp: i64,
    /// Fundamental bank frequency (`40..2000 Hz`).
    pub base_hz: f32,
    /// Just-Intonation derivation interval index (`0..11`, `[DUMP]`).
    pub derivation: i64,
    /// Interpolation hold stride (`1..48` samples).
    pub stride: usize,
    /// `_muledelay` feedback amount (`0..88%`).
    pub aside_fb_pct: f32,
}

pub struct AddycyonProcessor {
    sr: f32,
    phase: [f32; LANES],
    svf: SvfBank<LANES>,
    interp: [InterpState; 3],
    // Exact `_muledelayl` / `_muledelayr` ring buffers (sized in `set_sample_rate`)
    mule_l: Vec<f32>,
    mule_r: Vec<f32>,
    mule_w: usize,
}

impl AddycyonProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            phase: [0.0; LANES],
            svf: SvfBank::default(),
            interp: [InterpState::default(); 3],
            mule_l: Vec::new(),
            mule_r: Vec::new(),
            mule_w: 0,
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        let len = (self.sr * MAX_MULE_SECONDS) as usize;
        self.mule_l.resize(len, 0.0);
        self.mule_r.resize(len, 0.0);
    }

    pub fn reset(&mut self) {
        self.phase = [0.0; LANES];
        self.svf.reset();
        self.interp = [InterpState::default(); 3];
        self.mule_l.fill(0.0);
        self.mule_r.fill(0.0);
        self.mule_w = 0;
    }

    /// Stereo block through AL 5 `Addycyon`. `ff` modulates the partials' harmonic spread.
    pub fn process_block(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        ff: &[f32],
        s: AddycyonSettings,
    ) {
        const GAINS: [f32; NUM_PARTIALS] = [0.42, 0.30, 0.22, 0.28, 0.20, 0.14];
        const Q: [f32; LANES] = [0.35; LANES];

        let n = in_l.len();
        let (in_r, out_l, out_r, ff) = (&in_r[..n], &mut out_l[..n], &mut out_r[..n], &ff[..n]);
        let inv_sr = 1.0 / self.sr;
        let f_max = self.sr * 0.42;
        let ji = JUST_INTONATION_RATIOS[s.derivation.clamp(0, 11) as usize] as f32;
        // 3 primary harmonic banks (fundamental, fifth, octave) + 3 derived JI overtones.
        // The fundamentals hold still; the rest spread with the Floating Function.
        let mults = [1.0, 1.5, 2.0, ji, ji * 1.5, ji * 2.0];
        let spreads = [false, true, true, false, true, true];
        let mut detune = [1.0_f32; LANES];
        let mut gain = [0.0_f32; LANES];
        for p in 0..NUM_PARTIALS {
            detune[NUM_PARTIALS + p] = 1.0 + 0.0028 * (p as f32 + 1.0);
            gain[p] = GAINS[p];
            gain[NUM_PARTIALS + p] = GAINS[p];
        }
        let strides: [usize; 3] = core::array::from_fn(|b| (s.stride + b * (s.stride / 3)).max(1));

        // Exact `_muledelayl/r` (`0x9b07e`) stereo feedback delay
        let fb = (s.aside_fb_pct * 0.01).clamp(0.0, 0.88);
        let wet = 0.28 + 0.45 * fb;
        let ring = self.mule_l.len();
        let delay_l = ((self.sr / s.base_hz.max(30.0)) * 4.0).clamp(32.0, (ring - 2) as f32) as usize;
        let delay_r = ((delay_l as f32 * 1.135) as usize).min(ring - 2);

        for i in 0..n {
            let ff_spread = 0.75 + 0.5 * ff[i];
            let mut hz = [0.0_f32; NUM_PARTIALS];
            for p in 0..NUM_PARTIALS {
                let f = s.base_hz * (mults[p] * if spreads[p] { ff_spread } else { 1.0 });
                // Exact AL5 `_hardpunchertone` (`0xd0573`) rule: frequencies > 10,000 Hz drop an octave
                let f = if f > 10_000.0 { f * 0.5 } else { f };
                hz[p] = f.clamp(24.0, f_max);
            }

            // Bandpass-filter the input around each partial (per-partial SVF from 0xcfd6a)
            let mut x = [0.0_f32; LANES];
            let mut f = [0.0_f32; LANES];
            for p in 0..NUM_PARTIALS {
                let c = (core::f32::consts::TAU * hz[p] * inv_sr * 0.5).clamp(0.001, 1.3);
                f[p] = c;
                f[NUM_PARTIALS + p] = c;
                x[p] = in_l[i];
                x[NUM_PARTIALS + p] = in_r[i];
            }
            self.svf.tick(&x, &f, &Q);

            // Advance the partial oscillators
            let mut u = [0.0_f32; LANES];
            for k in 0..LANES {
                let f = (hz[k % NUM_PARTIALS] * detune[k]).min(f_max);
                let ph = self.phase[k] + f * inv_sr;
                self.phase[k] = if ph >= 1.0 { ph - 1.0 } else { ph };
                u[k] = self.phase[k];
            }
            let osc: [f32; LANES] = match s.wave {
                0 => u.map(sin_turns),
                1 => u.map(|u| if u < 0.5 { 1.0 } else { -1.0 }),
                _ => u.map(|u| if u <= 0.5 { 2.0 * u - 1.0 } else { -sin_turns(u) }),
            };

            // Filtered input + ring-modulated harmonic partial
            let mut sig = [0.0_f32; LANES];
            for k in 0..LANES {
                let bp = self.svf.bp[k];
                sig[k] = (bp * 0.55 + (x[k] * 0.65 + bp * 0.85) * osc[k]) * gain[k];
            }

            // 4-way sample-and-hold interpolation (`_yetNonePerceivesItMove`) per bank
            let mut sum = [0.0_f32; 2];
            for b in 0..3 {
                let bank = [sig[b] + sig[b + 3], sig[b + 6] + sig[b + 9]];
                let y = self.interp[b].process(bank, strides[b], s.interp);
                sum[0] += y[0];
                sum[1] += y[1];
            }

            let w = self.mule_w;
            let rl = if w >= delay_l { w - delay_l } else { w + ring - delay_l };
            let rr = if w >= delay_r { w - delay_r } else { w + ring - delay_r };
            let d_l = self.mule_l[rl];
            let d_r = self.mule_r[rr];
            // Soft-saturate the feedback loop for unconditional stability
            self.mule_l[w] = tanh(sum[0] + d_l * fb);
            self.mule_r[w] = tanh(sum[1] + d_r * fb);
            self.mule_w = if w + 1 == ring { 0 } else { w + 1 };

            out_l[i] = (sum[0] * 0.72 + d_l * wet).clamp(-1.8, 1.8);
            out_r[i] = (sum[1] * 0.72 + d_r * wet).clamp(-1.8, 1.8);
        }
    }
}

impl Default for AddycyonProcessor {
    fn default() -> Self {
        Self::new()
    }
}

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

use crate::dsp::dsv::ChamberlinSvf;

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
            let mu2 = (1.0 - (mu * core::f32::consts::PI).cos()) * 0.5;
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

const MAX_MULE_DELAY: usize = 96_000; // 0.5s @ 192 kHz, pre-allocated once
const NUM_PARTIALS: usize = 6; // 3 fundamental banks + 3 derived Just-Intonation partials

#[derive(Clone, Copy, Default)]
struct InterpState {
    hist: [f32; 4],
    count: usize,
}

impl InterpState {
    #[inline]
    fn reset(&mut self) {
        self.hist = [0.0; 4];
        self.count = 0;
    }

    #[inline]
    fn process(&mut self, x: f32, stride: usize, mode: i64) -> f32 {
        let s = stride.max(1);
        if s == 1 {
            return x;
        }
        if self.count == 0 {
            self.hist[0] = self.hist[1];
            self.hist[1] = self.hist[2];
            self.hist[2] = self.hist[3];
            self.hist[3] = x;
        }
        let mu = self.count as f32 / s as f32;
        self.count += 1;
        if self.count >= s {
            self.count = 0;
        }
        interp_4way(mode, self.hist[0], self.hist[1], self.hist[2], self.hist[3], mu)
    }
}

pub struct AddycyonProcessor {
    sr: f32,
    phase_l: [f32; NUM_PARTIALS],
    phase_r: [f32; NUM_PARTIALS],
    svf_l: [ChamberlinSvf; NUM_PARTIALS],
    svf_r: [ChamberlinSvf; NUM_PARTIALS],
    interp_l: [InterpState; 3],
    interp_r: [InterpState; 3],
    // Exact `_muledelayl` / `_muledelayr` ring buffers (pre-allocated in `new()`)
    mule_l: Vec<f32>,
    mule_r: Vec<f32>,
    mule_w: usize,
}

impl AddycyonProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            phase_l: [0.0; NUM_PARTIALS],
            phase_r: [0.0; NUM_PARTIALS],
            svf_l: [ChamberlinSvf::default(); NUM_PARTIALS],
            svf_r: [ChamberlinSvf::default(); NUM_PARTIALS],
            interp_l: [InterpState::default(); 3],
            interp_r: [InterpState::default(); 3],
            mule_l: vec![0.0; MAX_MULE_DELAY],
            mule_r: vec![0.0; MAX_MULE_DELAY],
            mule_w: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.phase_l = [0.0; NUM_PARTIALS];
        self.phase_r = [0.0; NUM_PARTIALS];
        for i in 0..NUM_PARTIALS {
            self.svf_l[i].reset();
            self.svf_r[i].reset();
        }
        for i in 0..3 {
            self.interp_l[i].reset();
            self.interp_r[i].reset();
        }
        self.mule_l.fill(0.0);
        self.mule_r.fill(0.0);
        self.mule_w = 0;
    }

    /// Processes a stereo sample pair through AL 5 `Addycyon`.
    /// - `wave_type`: `0=Sine`, `1=Square`, `2=SinePulse`
    /// - `interp_mode`: `0=Linear`, `1=Cosine`, `2=Cubic`, `3=Hermite`
    /// - `base_hz`: fundamental bank frequency (`40..2400 Hz`)
    /// - `derivation`: Just-Intonation derivation interval index (`0..11`, `[DUMP]`)
    /// - `stride`: interpolation hold stride (`1..48` samples)
    /// - `aside_fb`: `_muledelay` feedback / resonance amount (`0..90%`)
    /// - `ff_val`: Floating Function `[0, 1]` modulating partial harmonic spread
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        wave_type: i64,
        interp_mode: i64,
        base_hz: f32,
        derivation: i64,
        stride: usize,
        aside_fb_pct: f32,
        ff_val: f32,
    ) -> (f32, f32) {
        let inv_sr = 1.0 / self.sr;
        let ji_idx = (derivation.clamp(0, 11)) as usize;
        let ji_ratio = JUST_INTONATION_RATIOS[ji_idx] as f32;
        let ff_spread = 0.75 + 0.5 * ff_val;

        // 3 primary harmonic banks (fundamental, fifth/JI, octave) + 3 derived JI overtones
        let bank_mults: [f32; NUM_PARTIALS] = [
            1.0,
            1.5 * ff_spread,
            2.0 * ff_spread,
            ji_ratio,
            ji_ratio * 1.5 * ff_spread,
            ji_ratio * 2.0 * ff_spread,
        ];
        let bank_gains: [f32; NUM_PARTIALS] = [0.42, 0.30, 0.22, 0.28, 0.20, 0.14];

        let mut bank_l = [0.0_f32; 3];
        let mut bank_r = [0.0_f32; 3];

        for p in 0..NUM_PARTIALS {
            let mut f_hz = base_hz * bank_mults[p];
            // Exact AL5 `_hardpunchertone` (`0xd0573`) rule: wrap frequencies > 10,000 Hz down by *0.5!
            while f_hz > 10_000.0 {
                f_hz *= 0.5;
            }
            let f_hz = f_hz.clamp(24.0, self.sr * 0.42);
            let f_r = (f_hz * (1.0 + 0.0028 * (p as f32 + 1.0))).clamp(24.0, self.sr * 0.42);

            // Bandpass-filter input around partial's frequency (per-partial SVF from 0xcfd6a!)
            let svf_f = (core::f32::consts::TAU * f_hz * inv_sr * 0.5).clamp(0.001, 1.3);
            let (_, _, bp_l, _) = self.svf_l[p].tick(in_l, svf_f, 0.35);
            let (_, _, bp_r, _) = self.svf_r[p].tick(in_r, svf_f, 0.35);

            // Advance partial oscillator
            self.phase_l[p] += f_hz * inv_sr;
            if self.phase_l[p] >= 1.0 {
                self.phase_l[p] -= 1.0;
            }
            self.phase_r[p] += f_r * inv_sr;
            if self.phase_r[p] >= 1.0 {
                self.phase_r[p] -= 1.0;
            }

            let osc_l = eval_al5_wave(wave_type, self.phase_l[p]);
            let osc_r = eval_al5_wave(wave_type, self.phase_r[p]);

            // Combine filtered input modulation + ring-modulated harmonic partial
            let sig_l = (bp_l * 0.55 + (in_l * 0.65 + bp_l * 0.85) * osc_l) * bank_gains[p];
            let sig_r = (bp_r * 0.55 + (in_r * 0.65 + bp_r * 0.85) * osc_r) * bank_gains[p];

            let b = p % 3;
            bank_l[b] += sig_l;
            bank_r[b] += sig_r;
        }

        // Apply 4-way sample-and-hold interpolation (`_yetNonePerceivesItMove`) per bank
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        for b in 0..3 {
            let st = (stride + b * (stride / 3)).max(1);
            sum_l += self.interp_l[b].process(bank_l[b], st, interp_mode);
            sum_r += self.interp_r[b].process(bank_r[b], st, interp_mode);
        }

        // Exact `_muledelayl/r` (`0x9b07e`) stereo feedback delay!
        let fb = (aside_fb_pct * 0.01).clamp(0.0, 0.88);
        let delay_l = ((self.sr / base_hz.max(30.0)) * 4.0)
            .clamp(32.0, (MAX_MULE_DELAY - 2) as f32) as usize;
        let delay_r = ((delay_l as f32 * 1.135) as usize).min(MAX_MULE_DELAY - 2);

        let rl = (self.mule_w + MAX_MULE_DELAY - delay_l) % MAX_MULE_DELAY;
        let rr = (self.mule_w + MAX_MULE_DELAY - delay_r) % MAX_MULE_DELAY;
        let d_l = self.mule_l[rl];
        let d_r = self.mule_r[rr];

        // Soft-saturate feedback loop for unconditional stability
        let next_l = (sum_l + d_l * fb).tanh();
        let next_r = (sum_r + d_r * fb).tanh();
        self.mule_l[self.mule_w] = next_l;
        self.mule_r[self.mule_w] = next_r;
        self.mule_w = (self.mule_w + 1) % MAX_MULE_DELAY;

        let out_l = (sum_l * 0.72 + d_l * (0.28 + 0.45 * fb)).clamp(-1.8, 1.8);
        let out_r = (sum_r * 0.72 + d_r * (0.28 + 0.45 * fb)).clamp(-1.8, 1.8);
        (out_l, out_r)
    }
}

impl Default for AddycyonProcessor {
    fn default() -> Self {
        Self::new()
    }
}

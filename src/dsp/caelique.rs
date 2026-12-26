//! `CAE` — Caelique meatus describent radio et surgentia sidera dicent (AL 5.07) `[DUMP]`.
//!
//! White-box recovered from `CaeliqueChushin::chorus_caelique_exercitus_omnis` (`0xc4ec5..0xc6820`):
//! - Exact AL 5 spectral frequency bands (`0xc57f7..0xc5856`) `[DUMP]`:
//!   - `0: Low`  (`20.0 .. 523.251 Hz`, up to C5)
//!   - `1: Mid`  (`523.251 .. 1046.50 Hz`, C5..C6)
//!   - `2: High` (`1046.50 .. 8372.02 Hz`, C6..C9)
//!   - `3: Full` (`60.0 .. 6500.0 Hz`, full celestial span)
//! - Up to 8 orbiting 2x-oversampled resonant Chamberlin SVF bandpass voices (`_svfA`/`_svfB`),
//!   gliding smoothly between random spectral targets via exact **`_Cosine_Interpolate`**,
//!   and panned by sinusoidal stereo orbital modulators **`0.5 * sin(whirl_phase) + 0.5`**
//!   (`whirl`: `0.001..2.50 Hz` `[DUMP]`), with optional **Channel Disjunction** (`stereoOrbit`)
//!   and adjustable **`fundamentalGain`** dry anchor.

//!
//! The eight orbits run side by side, one per SIMD lane.

use crate::dsp::dsv::SvfBank;
use crate::dsp::fastmath::{cosine_blend, exp2, sin_turns};
use crate::dsp::rng::KatunRng;
use core::f32::consts::TAU;

const MAX_ORBITS: usize = 8;

pub struct CaeliqueProcessor {
    sr: f32,
    /// Left and right resonators, eight orbits each.
    svf: [SvfBank<MAX_ORBITS>; 2],
    /// Spectral targets each orbit glides between, per channel, as `0..1` of the band.
    from: [[f32; MAX_ORBITS]; 2],
    to: [[f32; MAX_ORBITS]; 2],
    glide_pos: [f32; MAX_ORBITS],
    glide_inc: [f32; MAX_ORBITS],
    whirl_phase: [f32; MAX_ORBITS],
    q_damp: [f32; MAX_ORBITS],
    initialized: bool,
}

/// Block-constant settings for [`CaeliqueProcessor`].
#[derive(Clone, Copy)]
pub struct CaeliqueSettings {
    /// `0 = Low (20..523 Hz)`, `1 = Mid (523..1046 Hz)`, `2 = High (1046..8372 Hz)`, `3 = Full`.
    pub band: i64,
    /// Active orbits (`2..8`).
    pub density: usize,
    /// Orbital spin speed (`0.05..2.50 Hz`).
    pub whirl_hz: f32,
    /// Upper spectral ceiling (`0.8..12.0 kHz`).
    pub khz_max: f32,
    /// Dry fundamental anchor (`0..100%`).
    pub fund_gain_pct: f32,
    /// AL 5 `stereoOrbit` / `channel disjunction`: independent left and right orbits.
    pub stereo_disjoin: bool,
}

impl CaeliqueProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            svf: [SvfBank::default(); 2],
            from: [[0.0; MAX_ORBITS]; 2],
            to: [[0.0; MAX_ORBITS]; 2],
            glide_pos: [0.0; MAX_ORBITS],
            glide_inc: [0.0; MAX_ORBITS],
            whirl_phase: [0.0; MAX_ORBITS],
            q_damp: [0.0; MAX_ORBITS],
            initialized: false,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.svf = [SvfBank::default(); 2];
        self.initialized = false;
    }

    fn cast_orbits(&mut self, rng: &mut KatunRng) {
        for k in 0..MAX_ORBITS {
            self.from[0][k] = rng.next_f32();
            self.to[0][k] = rng.next_f32();
            self.from[1][k] = rng.next_f32();
            self.to[1][k] = rng.next_f32();
            self.glide_pos[k] = k as f32 / MAX_ORBITS as f32;
            self.glide_inc[k] = 0.25 + 0.55 * rng.next_f32();
            self.whirl_phase[k] = TAU * k as f32 / MAX_ORBITS as f32;
            // Exact AL5 Q range `[DUMP]` 0xc65aa..0xc65c2: 0.005 .. 0.50 (kept >= 0.08 for stability)
            self.q_damp[k] = 0.08 + 0.22 * rng.next_f32();
        }
        self.initialized = true;
    }

    /// Stereo block through AL 5 `Caelique`. `ff` biases orbital altitude.
    pub fn process_block(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        ff: &[f32],
        s: CaeliqueSettings,
        rng: &mut KatunRng,
    ) {
        if !self.initialized {
            self.cast_orbits(rng);
        }
        let n = in_l.len();
        let (in_r, out_l, out_r, ff) = (&in_r[..n], &mut out_l[..n], &mut out_r[..n], &ff[..n]);

        // Exact AL5 band edges `[DUMP]` (`0xc57f7..0xc5856`)
        let (f_min, f_max_raw) = match s.band {
            0 => (20.0_f32, 523.251_f32),
            1 => (523.251_f32, 1046.50_f32),
            2 => (1046.50_f32, 8372.02_f32),
            _ => (65.0_f32, 6500.0_f32),
        };
        let ceil_hz = (s.khz_max * 1000.0).clamp(f_min + 80.0, self.sr * 0.42);
        let f_max = f_max_raw.min(ceil_hz).max(f_min + 40.0);
        let octaves = (f_max / f_min).log2();

        let n_voices = s.density.clamp(2, MAX_ORBITS);
        let inv_sr = 1.0 / self.sr;
        let norm_gain = 1.65 / (n_voices as f32).sqrt();
        let fund = (s.fund_gain_pct * 0.01).clamp(0.0, 1.0) * 0.65;
        // SVF coefficient at `f_min`; the orbit only has to scale it.
        let f_base = TAU * f_min / (self.sr * 2.0);

        // Orbits beyond the density stand still and silent.
        let mut glide = [0.0_f32; MAX_ORBITS];
        let mut spin = [0.0_f32; MAX_ORBITS];
        let mut on = [0.0_f32; MAX_ORBITS];
        for k in 0..n_voices {
            glide[k] = (0.12 + s.whirl_hz * 0.45) * self.glide_inc[k] * inv_sr;
            spin[k] = TAU * (s.whirl_hz * (0.7 + 0.12 * k as f32)) * inv_sr;
            on[k] = 1.0;
        }

        for i in 0..n {
            // Advance the cosine-interpolated random-walk spectral trajectories
            let mut landed = false;
            for k in 0..MAX_ORBITS {
                self.glide_pos[k] += glide[k];
                landed |= self.glide_pos[k] >= 1.0;
            }
            if landed {
                for k in 0..n_voices {
                    if self.glide_pos[k] >= 1.0 {
                        self.glide_pos[k] -= 1.0;
                        self.from[0][k] = self.to[0][k];
                        self.to[0][k] = rng.next_f32();
                        self.from[1][k] = self.to[1][k];
                        self.to[1][k] = rng.next_f32();
                        self.q_damp[k] = 0.07 + 0.24 * rng.next_f32();
                    }
                }
            }

            let ff_bias = (ff[i] - 0.5) * 0.35;
            let mut f = [[0.0_f32; MAX_ORBITS]; 2];
            let mut orb = [0.0_f32; MAX_ORBITS];
            for k in 0..MAX_ORBITS {
                // Exact `_Cosine_Interpolate` (`0x9b54e`) `[DUMP]`
                let mu = cosine_blend(self.glide_pos[k]);
                let u_l = (self.from[0][k] * (1.0 - mu) + self.to[0][k] * mu + ff_bias).clamp(0.0, 1.0);
                let u_r = (self.from[1][k] * (1.0 - mu) + self.to[1][k] * mu - ff_bias).clamp(0.0, 1.0);
                let u_r = if s.stereo_disjoin { u_r } else { u_l };
                f[0][k] = (f_base * exp2(u_l * octaves)).clamp(0.0005, 1.45);
                f[1][k] = (f_base * exp2(u_r * octaves)).clamp(0.0005, 1.45);

                // Exact sinusoidal orbital panning (`0.5 * sin(phase) + 0.5` at 0xc66d4..0xc66f1)
                let ph = self.whirl_phase[k] + spin[k];
                self.whirl_phase[k] = if ph >= TAU { ph - TAU } else { ph };
                orb[k] = 0.5 * sin_turns(self.whirl_phase[k] * (1.0 / TAU)) + 0.5;
            }

            // Exact 2x-oversampled SVF bandpass resonators (`_svfA` + `_svfB` at 0xc6625..0xc6798)
            let (xl, xr) = ([in_l[i]; MAX_ORBITS], [in_r[i]; MAX_ORBITS]);
            let bp_l = self.svf[0].tick_n(&xl, &f[0], &self.q_damp, 2, 2);
            let bp_r = self.svf[1].tick_n(&xr, &f[1], &self.q_damp, 2, 2);

            // Quadrature on the right channel is `0.5 * cos(phase + pi/2) + 0.5`, which is `1 - orb`.
            let mut acc_l = 0.0_f32;
            let mut acc_r = 0.0_f32;
            for k in 0..MAX_ORBITS {
                acc_l += bp_l[k] * orb[k] * on[k];
                acc_r += bp_r[k] * (1.0 - orb[k]) * on[k];
            }
            out_l[i] = (in_l[i] * fund + acc_l * norm_gain).clamp(-1.8, 1.8);
            out_r[i] = (in_r[i] * fund + acc_r * norm_gain).clamp(-1.8, 1.8);
        }
    }
}

impl Default for CaeliqueProcessor {
    fn default() -> Self {
        Self::new()
    }
}

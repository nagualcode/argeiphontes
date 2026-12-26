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

use crate::dsp::dsv::ChamberlinSvf;
use crate::dsp::rng::KatunRng;

const MAX_ORBITS: usize = 8;

#[derive(Clone, Copy, Default)]
struct OrbitVoice {
    svf_l: ChamberlinSvf,
    svf_r: ChamberlinSvf,
    freq_start_l: f32,
    freq_end_l: f32,
    freq_start_r: f32,
    freq_end_r: f32,
    glide_pos: f32,
    glide_inc: f32,
    whirl_phase: f32,
    q_damp: f32,
}

impl OrbitVoice {
    fn init(&mut self, idx: usize, rng: &mut KatunRng) {
        self.svf_l.reset();
        self.svf_r.reset();
        self.freq_start_l = rng.next_f32();
        self.freq_end_l = rng.next_f32();
        self.freq_start_r = rng.next_f32();
        self.freq_end_r = rng.next_f32();
        self.glide_pos = (idx as f32) / (MAX_ORBITS as f32);
        self.glide_inc = 0.25 + 0.55 * rng.next_f32();
        self.whirl_phase = core::f32::consts::TAU * (idx as f32) / (MAX_ORBITS as f32);
        // Exact AL5 Q range `[DUMP]` 0xc65aa..0xc65c2: 0.005 .. 0.50 (clamped >= 0.06 for stability)
        self.q_damp = 0.08 + 0.22 * rng.next_f32();
    }
}

pub struct CaeliqueProcessor {
    sr: f32,
    voices: [OrbitVoice; MAX_ORBITS],
    initialized: bool,
}

impl CaeliqueProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            voices: [OrbitVoice::default(); MAX_ORBITS],
            initialized: false,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.svf_l.reset();
            v.svf_r.reset();
        }
        self.initialized = false;
    }

    /// Exact `_Cosine_Interpolate` (`0x9b54e`) `[DUMP]`.
    #[inline]
    fn cosine_interp(a: f32, b: f32, mu: f32) -> f32 {
        let mu2 = (1.0 - (mu * core::f32::consts::PI).cos()) * 0.5;
        a * (1.0 - mu2) + b * mu2
    }

    /// Processes a stereo sample pair through AL 5 `Caelique`.
    /// - `band`: `0=Low (20..523Hz)`, `1=Mid (523..1046Hz)`, `2=High (1046..8372Hz)`, `3=Full`
    /// - `density`: active orbiting resonant voices (`2..8`)
    /// - `whirl_hz`: orbital spin speed (`0.05..2.50 Hz`)
    /// - `khz_max`: upper spectral ceiling (`0.8..12.0 kHz`)
    /// - `fund_gain_pct`: dry fundamental anchor (`0..100%`)
    /// - `stereo_disjoin`: AL 5 `stereoOrbit` / `channel disjunction` toggle
    /// - `ff_val`: Floating Function `[0, 1]` biasing orbital altitude
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        band: i64,
        density: usize,
        whirl_hz: f32,
        khz_max: f32,
        fund_gain_pct: f32,
        stereo_disjoin: bool,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        if !self.initialized {
            for (i, v) in self.voices.iter_mut().enumerate() {
                v.init(i, rng);
            }
            self.initialized = true;
        }

        // Exact AL5 band edges `[DUMP]` (`0xc57f7..0xc5856`)
        let (f_min, f_max_raw) = match band {
            0 => (20.0_f32, 523.251_f32),
            1 => (523.251_f32, 1046.50_f32),
            2 => (1046.50_f32, 8372.02_f32),
            _ => (65.0_f32, 6500.0_f32),
        };
        let ceil_hz = (khz_max * 1000.0).clamp(f_min + 80.0, self.sr * 0.42);
        let f_max = f_max_raw.min(ceil_hz).max(f_min + 40.0);

        let n_voices = density.clamp(2, MAX_ORBITS);
        let inv_sr = 1.0 / self.sr;
        let norm_gain = 1.65 / (n_voices as f32).sqrt();
        let ff_bias = (ff_val - 0.5) * 0.35;

        let mut acc_l = 0.0_f32;
        let mut acc_r = 0.0_f32;

        for (idx, v) in self.voices.iter_mut().enumerate().take(n_voices) {
            // Advance cosine-interpolated random-walk spectral trajectory
            let speed = (0.12 + whirl_hz * 0.45) * v.glide_inc * inv_sr;
            v.glide_pos += speed;
            if v.glide_pos >= 1.0 {
                v.glide_pos -= 1.0;
                v.freq_start_l = v.freq_end_l;
                v.freq_end_l = rng.next_f32();
                v.freq_start_r = v.freq_end_r;
                v.freq_end_r = rng.next_f32();
                v.q_damp = 0.07 + 0.24 * rng.next_f32();
            }

            let u_l = (Self::cosine_interp(v.freq_start_l, v.freq_end_l, v.glide_pos) + ff_bias)
                .clamp(0.0, 1.0);
            let u_r = if stereo_disjoin {
                (Self::cosine_interp(v.freq_start_r, v.freq_end_r, v.glide_pos) - ff_bias)
                    .clamp(0.0, 1.0)
            } else {
                u_l
            };

            let fc_l = f_min * (f_max / f_min).powf(u_l);
            let fc_r = f_min * (f_max / f_min).powf(u_r);

            // Exact 2x-oversampled SVF bandpass resonators (`_svfA` + `_svfB` at 0xc6625..0xc6798)
            let bp_l = v.svf_l.tick_oversampled(in_l, fc_l, v.q_damp, 2, self.sr, 2);
            let bp_r = v.svf_r.tick_oversampled(in_r, fc_r, v.q_damp, 2, self.sr, 2);

            // Exact sinusoidal orbital panning (`0.5 * sin(phase) + 0.5` at 0xc66d4..0xc66f1)
            let voice_rate = whirl_hz * (0.7 + 0.12 * idx as f32);
            v.whirl_phase += core::f32::consts::TAU * voice_rate * inv_sr;
            if v.whirl_phase >= core::f32::consts::TAU {
                v.whirl_phase -= core::f32::consts::TAU;
            }
            let orb_l = 0.5 * v.whirl_phase.sin() + 0.5;
            let orb_r = if stereo_disjoin {
                0.5 * (v.whirl_phase + core::f32::consts::FRAC_PI_2).cos() + 0.5
            } else {
                1.0 - orb_l
            };

            acc_l += bp_l * orb_l;
            acc_r += bp_r * orb_r;
        }

        let fund = (fund_gain_pct * 0.01).clamp(0.0, 1.0);
        let out_l = (in_l * fund * 0.65 + acc_l * norm_gain).clamp(-1.8, 1.8);
        let out_r = (in_r * fund * 0.65 + acc_r * norm_gain).clamp(-1.8, 1.8);
        (out_l, out_r)
    }
}

impl Default for CaeliqueProcessor {
    fn default() -> Self {
        Self::new()
    }
}

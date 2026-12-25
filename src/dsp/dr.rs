//! Dynamic Reamplitudedingly (`DR`) — recovered from AL 2.0.4 `Process_DR` (`0x0005fc58`),
//! `NormalizeChunkToPercent`, and `NormalizeChunkToPercent_WithSmoothing` [DUMP].
//!
//! Segments live audio into variable/strange/FF-modulated chunks; triggers each chunk
//! with probability `prob` (1..100%), scaling chunk peak to target % (modulated by
//! Floating Function), with optional 10% linear boundary smoothing ramps!

use crate::dsp::floating_fn::{FfMode, eval_quereechungke};
use crate::dsp::rng::KatunRng;

const MAX_DR_CHUNK: usize = 32768;

pub struct DrProcessor {
    sr: f32,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    write_pos: usize,
    read_pos: usize,
    active_len: usize,
    prev_gain_l: f32,
    prev_gain_r: f32,
    goat_state: f32,
    ready: bool,
}

impl DrProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            in_l: vec![0.0; MAX_DR_CHUNK],
            in_r: vec![0.0; MAX_DR_CHUNK],
            out_l: vec![0.0; MAX_DR_CHUNK],
            out_r: vec![0.0; MAX_DR_CHUNK],
            write_pos: 0,
            read_pos: 0,
            active_len: 3840,
            prev_gain_l: 1.0,
            prev_gain_r: 1.0,
            goat_state: 0.5,
            ready: false,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.in_l.fill(0.0);
        self.in_r.fill(0.0);
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        self.write_pos = 0;
        self.read_pos = 0;
        self.prev_gain_l = 1.0;
        self.prev_gain_r = 1.0;
        self.goat_state = 0.5;
        self.ready = false;
    }

    /// Apply AL 2.0.4 `NormalizeChunkToPercent` / `_WithSmoothing` (10% edge ramps) [DUMP].
    fn normalize_chunk(
        src: &[f32],
        dst: &mut [f32],
        target_peak: f32,
        floor_amp: f32,
        smooth: bool,
        prev_gain: &mut f32,
        trigger: bool,
    ) {
        let n = src.len().min(dst.len());
        if n == 0 {
            return;
        }
        let mut pk = 0.0_f32;
        for &s in &src[..n] {
            let a = s.abs();
            if a > pk {
                pk = a;
            }
        }
        let new_gain = if trigger && pk > floor_amp {
            (target_peak / pk).clamp(0.02, 16.0)
        } else {
            1.0
        };

        if smooth {
            // [DUMP] Exact 10% edge ramp (`NormalizeChunkToPercent_WithSmoothing`)
            let ramp = (n / 10).max(8).min(n / 2);
            let start_g = *prev_gain;
            for i in 0..n {
                let g = if i < ramp {
                    let t = i as f32 / ramp as f32;
                    start_g + (new_gain - start_g) * t
                } else {
                    new_gain
                };
                dst[i] = (src[i] * g).clamp(-1.0, 1.0);
            }
        } else {
            for i in 0..n {
                dst[i] = (src[i] * new_gain).clamp(-1.0, 1.0);
            }
        }
        *prev_gain = new_gain;
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        chunk_ms: f32,
        prob_pct: f32,
        target_pct: f32,
        smooth: bool,
        floor_db: f32,
        ff_mode: FfMode,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        if !self.ready && self.write_pos == 0 {
            self.active_len = ((chunk_ms * 0.001 * self.sr) as usize).clamp(128, MAX_DR_CHUNK);
        }

        self.in_l[self.write_pos] = in_l;
        self.in_r[self.write_pos] = in_r;

        let (yl, yr) = if self.ready {
            (self.out_l[self.read_pos], self.out_r[self.read_pos])
        } else {
            (in_l, in_r)
        };

        self.write_pos += 1;
        if self.ready {
            self.read_pos = (self.read_pos + 1) % self.active_len.max(1);
        }

        if self.write_pos >= self.active_len {
            let n = self.active_len;
            let floor_amp = 10.0_f32.powf(floor_db * 0.05);
            let triggered = rng.chance((prob_pct * 0.01).clamp(0.0, 1.0));
            // Target level modulated by Floating Function contour
            let eff_target = eval_quereechungke(
                ff_mode,
                target_pct * 0.01,
                0.05,
                (target_pct * 0.01).max(0.1),
                ff_val,
                &mut self.goat_state,
                rng,
            );

            Self::normalize_chunk(
                &self.in_l[..n],
                &mut self.out_l[..n],
                eff_target,
                floor_amp,
                smooth,
                &mut self.prev_gain_l,
                triggered,
            );
            Self::normalize_chunk(
                &self.in_r[..n],
                &mut self.out_r[..n],
                eff_target,
                floor_amp,
                smooth,
                &mut self.prev_gain_r,
                triggered,
            );

            // Pick next chunk length via Quereechungke [DUMP]
            let next_ms = eval_quereechungke(
                ff_mode,
                chunk_ms,
                10.0,
                chunk_ms.clamp(20.0, 400.0),
                ff_val,
                &mut self.goat_state,
                rng,
            );
            self.active_len = ((next_ms * 0.001 * self.sr) as usize).clamp(128, MAX_DR_CHUNK);
            self.write_pos = 0;
            self.read_pos = 0;
            self.ready = true;
        }

        (yl, yr)
    }
}

impl Default for DrProcessor {
    fn default() -> Self {
        Self::new()
    }
}

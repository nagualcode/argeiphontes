//! Dynamic Reamplitudedingly (`DR`) — recovered from AL 2.0.4 `Process_DR` (`0x0005fc58`),
//! `NormalizeChunkToPercent`, and `NormalizeChunkToPercent_WithSmoothing` [DUMP].
//!
//! Segments live audio into variable/strange/FF-modulated chunks; triggers each chunk
//! with probability `prob` (1..100%), scaling chunk peak to target % (modulated by
//! Floating Function), with optional 10% linear boundary smoothing ramps!

use crate::dsp::fastmath::peak_abs;
use crate::dsp::floating_fn::{FfMode, eval_quereechungke};
use crate::dsp::rng::KatunRng;
use crate::dsp::stream::ChunkStream;

/// Longest chunk, in seconds.
const MAX_CHUNK_SECONDS: f32 = 0.400;

pub struct DrProcessor {
    sr: f32,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    stream: ChunkStream,
    filled: usize,
    /// Length of the chunk being collected; `0` before the first.
    chunk: usize,
    prev_gain_l: f32,
    prev_gain_r: f32,
    goat_state: f32,
}

impl DrProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            in_l: Vec::new(),
            in_r: Vec::new(),
            out_l: Vec::new(),
            out_r: Vec::new(),
            stream: ChunkStream::new(),
            filled: 0,
            chunk: 0,
            prev_gain_l: 1.0,
            prev_gain_r: 1.0,
            goat_state: 0.5,
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        let max = (self.sr * MAX_CHUNK_SECONDS) as usize + 1;
        for buf in [&mut self.in_l, &mut self.in_r, &mut self.out_l, &mut self.out_r] {
            buf.resize(max, 0.0);
        }
        self.stream.set_capacity(max);
    }

    pub fn reset(&mut self) {
        self.stream.reset();
        self.filled = 0;
        self.chunk = 0;
        self.prev_gain_l = 1.0;
        self.prev_gain_r = 1.0;
        self.goat_state = 0.5;
    }

    /// Choose the length of the chunk that starts now: `len_ms` out of at most `max_ms`.
    fn plan(&mut self, len_ms: f32, max_ms: f32) {
        let samples = |ms: f32| ((ms * 0.001 * self.sr) as usize).clamp(128, self.in_l.len());
        let (len, lag) = (samples(len_ms), samples(max_ms.max(len_ms)));
        self.stream.set_lag(lag);
        self.chunk = len.min(self.stream.lag());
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
        let pk = peak_abs(&src[..n]);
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
        // The longest chunk these settings can ask for: the lag that never runs dry
        let max_ms = if ff_mode == FfMode::Fixed { chunk_ms } else { chunk_ms.clamp(20.0, 400.0) };
        if self.chunk == 0 {
            self.plan(chunk_ms, max_ms);
        }

        self.in_l[self.filled] = in_l;
        self.in_r[self.filled] = in_r;
        self.filled += 1;

        if self.filled >= self.chunk {
            let n = self.chunk;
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
            self.stream.lay(&self.out_l[..n], &self.out_r[..n], 0, 0);
            self.filled = 0;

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
            self.plan(next_ms, max_ms);
        }

        self.stream.hear((in_l, in_r))
    }
}

impl Default for DrProcessor {
    fn default() -> Self {
        Self::new()
    }
}

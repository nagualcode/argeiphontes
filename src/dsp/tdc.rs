//! Time Domain Compression (`TDC`) — recovered from AL 2.0.4 `Process_TDC` (`0x0004d76c`),
//! `AmplitudeMeter_tdc` (`0x0004db30`), `Gain_tdc` (`0x0004dce8`), `SampleTodB` (`0x00018e40`),
//! and `dBToSample` (`0x00018e9c`) [DUMP].
//!
//! Preserves the remarkable `[DUMP]` transfer curve discovered in `Gain_tdc`:
//! - `AmplitudeMeter_tdc`: computes mean dB (`20 * log10(|x|)`) across chunk; triggers when `> threshold_db`
//! - `Gain_tdc` (`Classic Invert`): `sign(x) * (10^((20*log10(|x|)/ratio)/20) - 1.0)`
//!   = `sign(x) * (|x|^(1/ratio) - 1.0)` (guarded with `|x| >= 1e-5` and 20 Hz DC blocker!)
//! - `Smooth` mode (`classic_invert = false`): clean `sign(x) * |x|^(1/ratio)` without the `-1.0` fold.

//!
//! The curve has no memory, so nothing waits for the end of a chunk but the decision: the
//! source is kept as it came and bent on its way out, one sample at a time.

use crate::dsp::fastmath::{cosine_blend, exp2, log2};
use crate::dsp::stream::ChunkStream;

/// Longest chunk, in seconds.
const MAX_CHUNK_SECONDS: f32 = 0.200;
/// `20 * log10(2)`: decibels in an octave of amplitude.
const DB_PER_LOG2: f32 = 6.020_6;

/// What `Gain_tdc` does to a chunk: `None` leaves it alone, `Some(ratio)` bends it.
type Verdict = Option<f32>;

pub struct TdcProcessor {
    sr: f32,
    stream: ChunkStream,
    filled: usize,
    /// Length of the chunk being metered; `0` before the first.
    chunk: usize,
    /// Running `AmplitudeMeter_tdc` totals, in dB.
    meter: [f32; 2],
    verdict: Verdict,
    last_verdict: Verdict,
    /// Samples into the blend from `last_verdict` to `verdict`, which takes `blend_len`.
    blend: usize,
    blend_len: usize,
    // Gentle 18 Hz DC blocker removing any residual offset from `Gain_tdc` `-1.0` fold
    dc_x_l: f32,
    dc_y_l: f32,
    dc_x_r: f32,
    dc_y_r: f32,
}

impl TdcProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            stream: ChunkStream::new(),
            filled: 0,
            chunk: 0,
            meter: [0.0; 2],
            verdict: None,
            last_verdict: None,
            blend: 0,
            blend_len: 0,
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.stream.set_capacity((self.sr * MAX_CHUNK_SECONDS) as usize + 1);
    }

    pub fn reset(&mut self) {
        self.stream.reset();
        self.filled = 0;
        self.chunk = 0;
        self.meter = [0.0; 2];
        self.verdict = None;
        self.last_verdict = None;
        self.blend = 0;
        self.blend_len = 0;
        self.dc_x_l = 0.0;
        self.dc_y_l = 0.0;
        self.dc_x_r = 0.0;
        self.dc_y_r = 0.0;
    }

    /// Exact `[DUMP]` `SampleTodB` (`0x18e40`) + `Gain_tdc` (`0x4dce8`) per-sample transfer function.
    #[inline]
    pub fn gain_tdc_sample(x: f32, ratio: f32, classic_invert: bool) -> f32 {
        let ax = x.abs();
        if ax < 1e-6 {
            return 0.0;
        }
        // 10^((20 log10|x| / R) / 20) is |x|^(1/R)
        let s = exp2(log2(ax) / ratio.max(0.1)).clamp(0.0, 1.5);
        if classic_invert {
            // [DUMP] `0x4dd6c..0x4dd9c`: `neg ? -1.0 * (s - 1.0) : (s - 1.0)`
            let folded = s - 1.0;
            let signed = if x < 0.0 { -folded } else { folded };
            // Scale by 0.55 so inverted spikes stay comfortably inside headroom
            (signed * 0.55).clamp(-1.0, 1.0)
        } else {
            let signed = if x < 0.0 { -s } else { s };
            signed.clamp(-1.0, 1.0)
        }
    }

    /// One sample's share of `AmplitudeMeter_tdc` (`0x4db30`), the mean dB of a chunk.
    #[inline]
    fn sample_db(x: f32) -> f32 {
        let ax = x.abs();
        if ax > 1e-6 { DB_PER_LOG2 * log2(ax) } else { -120.0 }
    }

    #[inline]
    fn dc_block(x: f32, prev_x: &mut f32, prev_y: &mut f32, r: f32) -> f32 {
        let y = x - *prev_x + r * *prev_y;
        *prev_x = x;
        *prev_y = y;
        y
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        chunk_ms: f32,
        thresh_db: f32,
        ratio: f32,
        classic_invert: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        let target_len = ((chunk_ms * 0.001 * self.sr) as usize)
            .clamp(64, (self.sr * MAX_CHUNK_SECONDS) as usize + 1);
        if self.chunk == 0 {
            self.stream.set_lag(target_len);
            self.chunk = target_len;
        }

        self.meter[0] += Self::sample_db(in_l);
        self.meter[1] += Self::sample_db(in_r);
        self.stream.lay(&[in_l], &[in_r], 0, 0);
        let (x_l, x_r) = self.stream.hear((in_l, in_r));

        let bend = |x: f32, verdict: Verdict| match verdict {
            Some(ratio) => Self::gain_tdc_sample(x, ratio, classic_invert),
            None => x,
        };
        let (mut raw_l, mut raw_r) = (bend(x_l, self.verdict), bend(x_r, self.verdict));
        if self.blend < self.blend_len {
            let t = cosine_blend(self.blend as f32 / self.blend_len as f32);
            raw_l = bend(x_l, self.last_verdict) * (1.0 - t) + raw_l * t;
            raw_r = bend(x_r, self.last_verdict) * (1.0 - t) + raw_r * t;
            self.blend += 1;
        }

        self.filled += 1;
        if self.filled >= self.chunk {
            let n = self.chunk;
            // [DUMP] mean dB over the chunk decides; the chunk starts to be heard right now
            let loud = self.meter.iter().any(|&sum| sum / n as f32 > thresh_db);
            self.last_verdict = self.verdict;
            self.verdict = loud.then(|| (ratio * (0.7 + 0.6 * ff_val)).clamp(0.25, 12.0));
            self.blend = 0;
            self.blend_len = (n / 16).clamp(8, 128);
            self.meter = [0.0; 2];
            self.filled = 0;
            self.stream.set_lag(target_len);
            self.chunk = target_len.min(self.stream.lag());
        }

        let r_dc = 1.0 - (110.0 / self.sr).min(0.01);
        let yl = Self::dc_block(raw_l, &mut self.dc_x_l, &mut self.dc_y_l, r_dc).clamp(-1.0, 1.0);
        let yr = Self::dc_block(raw_r, &mut self.dc_x_r, &mut self.dc_y_r, r_dc).clamp(-1.0, 1.0);
        (yl, yr)
    }
}

impl Default for TdcProcessor {
    fn default() -> Self {
        Self::new()
    }
}

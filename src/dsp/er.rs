//! Eviscerator Reanimator (`ER`) — recovered from AL 1.004 & AL 2.0.4 `Process_ER`
//! (`0x00012bb4`), `ChunkFadeInAndOut` (`0x00016798`), `ChunkOverlap` (`0x00016870`),
//! and `ChunkRingOverlap` (`0x00016968`) [DUMP].
//!
//! Preserves exact AL 2.0.4 overlap laws:
//! - Linear trapezoidal fade in/out (`ChunkFadeInAndOut`)
//! - Additive overlap clamped to `[-1.0, 0.9999695]` (`ChunkOverlap`)
//! - Exact `[DUMP]` Ring-Mod Overload Overlap (`ChunkRingOverlap`):
//!   `p = (a_q15 * b_q15) >> 12; if |p| > 32768 { p >>= 4; }`

use crate::dsp::fastmath::wrap;
use crate::dsp::floating_fn::{FfMode, eval_quereechungke};
use crate::dsp::rng::KatunRng;
use crate::dsp::windows::chunk_fade_in_out;

/// Longest chunk, in seconds.
const MAX_CHUNK_SECONDS: f32 = 0.600;

/// Exact `[DUMP]` AL 2.0.4 `ChunkRingOverlap` (`0x00016968`) sample combiner!
#[inline]
pub fn chunk_ring_overlap_sample(a: f32, b: f32) -> f32 {
    let aq = (a.clamp(-1.0, 1.0) * 32767.0) as i32;
    let bq = (b.clamp(-1.0, 1.0) * 32767.0) as i32;
    let mut p = (aq * bq) >> 12;
    if p.abs() > 32768 {
        p >>= 4;
    }
    (p as f32 / 32768.0).clamp(-1.0, 0.999_969_5)
}

pub struct ErProcessor {
    sr: f32,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    grain_l: Vec<f32>,
    grain_r: Vec<f32>,
    read_pos: usize,
    next_emit_pos: usize,
    samples_until_emit: usize,
    seq_offset: usize,
    goat_state: f32,
}

impl ErProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            out_l: Vec::new(),
            out_r: Vec::new(),
            grain_l: Vec::new(),
            grain_r: Vec::new(),
            read_pos: 0,
            next_emit_pos: 0,
            samples_until_emit: 0,
            seq_offset: 0,
            goat_state: 0.5,
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        let chunk = (self.sr * MAX_CHUNK_SECONDS) as usize + 128;
        self.grain_l.resize(chunk, 0.0);
        self.grain_r.resize(chunk, 0.0);
        self.out_l.resize(2 * chunk, 0.0);
        self.out_r.resize(2 * chunk, 0.0);
    }

    pub fn reset(&mut self) {
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        self.grain_l.fill(0.0);
        self.grain_r.fill(0.0);
        self.read_pos = 0;
        self.next_emit_pos = 0;
        self.samples_until_emit = 0;
        self.seq_offset = 0;
        self.goat_state = 0.5;
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        hist_l: &[f32],
        hist_r: &[f32],
        hist_write: usize,
        hist_filled: usize,
        chunk_ms: f32,
        overlap_pct: f32,
        fade_pct: f32,
        ring_overlap: bool,
        random_read: bool,
        ff_mode: FfMode,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        let ring = self.out_l.len();
        if self.samples_until_emit == 0 {
            let max_hist = hist_l.len().min(hist_r.len());
            let eff_ms = eval_quereechungke(
                ff_mode,
                chunk_ms,
                10.0,
                chunk_ms.clamp(20.0, 600.0),
                ff_val,
                &mut self.goat_state,
                rng,
            );
            let desired_len = ((eff_ms * 0.001 * self.sr) as usize).clamp(128, self.grain_l.len().min(max_hist / 2));
            let avail = hist_filled.clamp(128, max_hist);
            let chunk_len = desired_len.min(avail).max(64);
            let fade_len = ((chunk_len as f32 * fade_pct * 0.01) as usize).clamp(4, chunk_len / 2);
            let overlap_len =
                ((chunk_len as f32 * overlap_pct * 0.01) as usize).clamp(0, (chunk_len * 9) / 10);
            let hop = (chunk_len.saturating_sub(overlap_len)).max(64);

            // Pick read offset strictly within recorded circular history: 50/50 random or grid-aligned [DUMP]
            let span = avail.min(max_hist / 2).max(chunk_len + 1);
            let delay_offset = if span <= chunk_len + 8 {
                chunk_len
            } else if random_read {
                if rng.chance(0.5) {
                    rng.range_usize(chunk_len, span)
                } else {
                    let grids = (span / chunk_len).max(1);
                    let g = rng.range_usize(1, grids);
                    (g * chunk_len).clamp(chunk_len, span)
                }
            } else {
                let extra = span.saturating_sub(chunk_len).max(1);
                self.seq_offset = (self.seq_offset + hop) % extra;
                chunk_len + self.seq_offset
            };

            let start_idx = (hist_write + max_hist - (delay_offset % max_hist)) % max_hist;
            for i in 0..chunk_len {
                let idx = wrap(start_idx + i, max_hist);
                self.grain_l[i] = hist_l[idx];
                self.grain_r[i] = hist_r[idx];
            }

            // [DUMP] Linear trapezoidal fade in/out
            chunk_fade_in_out(&mut self.grain_l[..chunk_len], fade_len);
            chunk_fade_in_out(&mut self.grain_r[..chunk_len], fade_len);

            // Write grain into output ring using Additive or exact Ring-Mod Overload [DUMP]
            for i in 0..chunk_len {
                let dst = wrap(self.next_emit_pos + i, ring);
                let existing_l = self.out_l[dst];
                let existing_r = self.out_r[dst];
                if ring_overlap && i < overlap_len && (existing_l.abs() > 1e-6 || existing_r.abs() > 1e-6) {
                    self.out_l[dst] = chunk_ring_overlap_sample(existing_l, self.grain_l[i]);
                    self.out_r[dst] = chunk_ring_overlap_sample(existing_r, self.grain_r[i]);
                } else {
                    // [DUMP] ChunkOverlap additive clamp [-1.0, 0.9999695]
                    self.out_l[dst] = (existing_l + self.grain_l[i]).clamp(-1.0, 0.999_969_5);
                    self.out_r[dst] = (existing_r + self.grain_r[i]).clamp(-1.0, 0.999_969_5);
                }
            }

            self.next_emit_pos = (self.next_emit_pos + hop) % ring;
            self.samples_until_emit = hop;
        }

        let yl = self.out_l[self.read_pos];
        let yr = self.out_r[self.read_pos];
        self.out_l[self.read_pos] = 0.0;
        self.out_r[self.read_pos] = 0.0;
        self.read_pos = wrap(self.read_pos + 1, ring);
        self.samples_until_emit = self.samples_until_emit.saturating_sub(1);
        (yl, yr)
    }
}

impl Default for ErProcessor {
    fn default() -> Self {
        Self::new()
    }
}

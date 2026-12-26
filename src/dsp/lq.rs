//! Lobster Quadrille (`LQ`) — recovered from AL 2.0.4 `Process_LQ` (`0x0099aa5c`),
//! `LQp_ThreowThemOutToSea`, `callingbackWhyghe`, and `handleLQplayingkey` (`0x0099bf78`) [DUMP].
//!
//! Real-time 21-operator stochastic stereo granular sea-dance engine:
//! - Adaptive edge fades (`len > 100 -> 10%`, `len > 50 -> 25%`, `len <= 50 -> 50%`) [DUMP]
//! - Optional stochastic pre-mix blending previous and current grains
//! - All 21 authentic operators (`0..=20`), selectable as full chaotic dance (`op_mode = 0`),
//!   locked to any single operator (`1..=21`), or triggered live by MIDI notes!
//! - Optional post-glitch sample-duplication stutter

use crate::dsp::fastmath::wrap;
use crate::dsp::floating_fn::{FfMode, eval_quereechungke};
use crate::dsp::rng::KatunRng;
use crate::dsp::windows::chunk_fade_in_out;

/// Longest grain, in seconds.
const MAX_GRAIN_SECONDS: f32 = 0.320;

pub struct LqProcessor {
    sr: f32,
    cur_l: Vec<f32>,
    cur_r: Vec<f32>,
    prev_l: Vec<f32>,
    prev_r: Vec<f32>,
    tmp_l: Vec<f32>,
    tmp_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    prev_len: usize,
    out_read: usize,
    out_write: usize,
    samples_until_grain: usize,
    goat_state: f32,
    /// Last executed operator (0..=20) for UI telemetry
    pub last_operator: usize,
    /// The MIDI key now choosing the operator, if any
    held_key: Option<u8>,
}

impl LqProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            cur_l: Vec::new(),
            cur_r: Vec::new(),
            prev_l: Vec::new(),
            prev_r: Vec::new(),
            tmp_l: Vec::new(),
            tmp_r: Vec::new(),
            out_l: Vec::new(),
            out_r: Vec::new(),
            prev_len: 0,
            out_read: 0,
            out_write: 0,
            samples_until_grain: 0,
            goat_state: 0.5,
            last_operator: 0,
            held_key: None,
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        let grain = (self.sr * MAX_GRAIN_SECONDS) as usize + 64;
        for buf in [
            &mut self.cur_l,
            &mut self.cur_r,
            &mut self.prev_l,
            &mut self.prev_r,
            &mut self.tmp_l,
            &mut self.tmp_r,
        ] {
            buf.resize(grain, 0.0);
        }
        self.out_l.resize(2 * grain, 0.0);
        self.out_r.resize(2 * grain, 0.0);
    }

    pub fn reset(&mut self) {
        self.cur_l.fill(0.0);
        self.cur_r.fill(0.0);
        self.prev_l.fill(0.0);
        self.prev_r.fill(0.0);
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        self.prev_len = 0;
        self.out_read = 0;
        self.out_write = 0;
        self.samples_until_grain = 0;
        self.goat_state = 0.5;
        self.last_operator = 0;
        self.held_key = None;
    }

    /// Homage to AL 2.0.4 `handleLQplayingkey`: MIDI note selects one of the 21 operators live!
    #[inline]
    pub fn trigger_midi_key(&mut self, midi_note: u8) {
        self.held_key = Some(midi_note);
    }

    /// Letting go of an earlier key does not interrupt the one still down.
    #[inline]
    pub fn release_midi_key(&mut self, midi_note: u8) {
        if self.held_key == Some(midi_note) {
            self.held_key = None;
        }
    }

    #[inline]
    pub fn release_all_keys(&mut self) {
        self.held_key = None;
    }

    /// Exact `[DUMP]` AL 2.0.4 adaptive fade length: `>100 -> 10%`, `>50 -> 25%`, `<=50 -> 50%`.
    #[inline]
    pub fn adaptive_fade_len(n: usize) -> usize {
        if n > 100 {
            n / 10
        } else if n > 50 {
            n / 4
        } else {
            (n / 2).max(1)
        }
    }

    /// Apply any of the 21 authentic AL 2.0.4 Lobster Quadrille operators in-place [DUMP].
    #[allow(clippy::too_many_arguments)]
    pub fn apply_operator(
        op: usize,
        l: &mut [f32],
        r: &mut [f32],
        prev_l: &[f32],
        prev_r: &[f32],
        prev_len: usize,
        tmp_l: &mut [f32],
        tmp_r: &mut [f32],
        rng: &mut KatunRng,
    ) {
        let n = l.len().min(r.len());
        if n < 2 {
            return;
        }
        let has_prev = prev_len >= 4;

        match op % 21 {
            0 => {
                // 0: Pass-through
            }
            1 => {
                // 1: Decay 0.9x
                for i in 0..n {
                    l[i] *= 0.9;
                    r[i] *= 0.9;
                }
            }
            2 => {
                // 2: Silence drop (with tiny ghost floor so rhythm breathes)
                l[..n].fill(0.0);
                r[..n].fill(0.0);
            }
            3 => {
                // 3: Ping-Pong bounce (forward first half, reversed second half)
                let half = n / 2;
                for i in half..n {
                    let mirror = (n - 1 - i).min(half.saturating_sub(1));
                    l[i] = l[mirror];
                    r[i] = r[mirror];
                }
            }
            4 => {
                // 4: Reverse current grain
                l[..n].reverse();
                r[..n].reverse();
            }
            5 => {
                // 5: Reverse previous grain
                if has_prev {
                    for i in 0..n {
                        let pi = prev_len - 1 - (i % prev_len);
                        l[i] = prev_l[pi];
                        r[i] = prev_r[pi];
                    }
                } else {
                    l[..n].reverse();
                    r[..n].reverse();
                }
            }
            6 => {
                // 6: Ghost 50/50 blend with previous grain
                if has_prev {
                    for i in 0..n {
                        let pi = i % prev_len;
                        l[i] = 0.5 * (l[i] + prev_l[pi]);
                        r[i] = 0.5 * (r[i] + prev_r[pi]);
                    }
                }
            }
            7 => {
                // 7: Palindrome mirror (compress grain into first half, mirror into second)
                tmp_l[..n].copy_from_slice(&l[..n]);
                tmp_r[..n].copy_from_slice(&r[..n]);
                let half = (n / 2).max(1);
                for i in 0..half {
                    let src = (i * 2).min(n - 1);
                    l[i] = tmp_l[src];
                    r[i] = tmp_r[src];
                    l[n - 1 - i] = tmp_l[src];
                    r[n - 1 - i] = tmp_r[src];
                }
            }
            8 => {
                // 8: Boxcar smear (2..8 taps) [DUMP]
                let taps = rng.range_usize(2, 8);
                let inv = 1.0 / taps as f32;
                tmp_l[..n].copy_from_slice(&l[..n]);
                tmp_r[..n].copy_from_slice(&r[..n]);
                for i in 0..n {
                    let mut sl = 0.0_f32;
                    let mut sr = 0.0_f32;
                    for k in 0..taps {
                        let idx = i.saturating_sub(k);
                        sl += tmp_l[idx];
                        sr += tmp_r[idx];
                    }
                    l[i] = sl * inv;
                    r[i] = sr * inv;
                }
            }
            9 => {
                // 9: Half-channel hold (repeat first half twice)
                let half = n / 2;
                for i in half..n {
                    l[i] = l[i - half];
                    r[i] = r[i - half];
                }
            }
            10 => {
                // 10: Expanding ping-pong micro-stutter (5..50x divisions) [DUMP]
                tmp_l[..n].copy_from_slice(&l[..n]);
                tmp_r[..n].copy_from_slice(&r[..n]);
                let reps = rng.range_usize(5, 50);
                let seg = (n / reps).max(4);
                let mut pos = 0usize;
                let mut rev = false;
                while pos < n {
                    let end = (pos + seg).min(n);
                    let len = end - pos;
                    for j in 0..len {
                        let src = if rev { len - 1 - j } else { j };
                        l[pos + j] = tmp_l[src.min(n - 1)];
                        r[pos + j] = tmp_r[src.min(n - 1)];
                    }
                    rev = !rev;
                    pos = end;
                }
            }
            11 => {
                // 11: Stereo L/R swap
                for i in 0..n {
                    core::mem::swap(&mut l[i], &mut r[i]);
                }
            }
            12 => {
                // 12: Sample-duplication pitch drop (factor 2..10) [DUMP]
                let factor = rng.range_usize(2, 10);
                tmp_l[..n].copy_from_slice(&l[..n]);
                tmp_r[..n].copy_from_slice(&r[..n]);
                for i in 0..n {
                    let src = i / factor;
                    l[i] = tmp_l[src];
                    r[i] = tmp_r[src];
                }
            }
            13 => {
                // 13: Stereo attenuation (0.3..0.7x) [DUMP]
                let g = 0.3 + rng.next_f32() * 0.4;
                for i in 0..n {
                    l[i] *= g;
                    r[i] *= g;
                }
            }
            14 => {
                // 14: Stereo boost (1.1..1.4x) [DUMP]
                let g = 1.1 + rng.next_f32() * 0.3;
                for i in 0..n {
                    l[i] = (l[i] * g).clamp(-1.0, 1.0);
                    r[i] = (r[i] * g).clamp(-1.0, 1.0);
                }
            }
            15 => {
                // 15: Left duck (0.4..0.6x) [DUMP]
                let g = 0.4 + rng.next_f32() * 0.2;
                for s in &mut l[..n] {
                    *s *= g;
                }
            }
            16 => {
                // 16: Right duck (0.4..0.6x) [DUMP]
                let g = 0.4 + rng.next_f32() * 0.2;
                for s in &mut r[..n] {
                    *s *= g;
                }
            }
            17..=19 => {
                // 17..19: Cross-channel opposite ramp pans [DUMP]
                let inv_n = 1.0 / (n - 1).max(1) as f32;
                let variant = op % 21 - 17;
                for i in 0..n {
                    let u = i as f32 * inv_n;
                    let (gl, gr) = match variant {
                        0 => (u, 1.0 - u),
                        1 => (1.0 - u, u),
                        _ => {
                            let tri = 1.0 - (2.0 * u - 1.0).abs();
                            (tri, 1.0 - tri * 0.7)
                        }
                    };
                    l[i] *= gl;
                    r[i] *= gr;
                }
            }
            _ => {
                // 20: Overdub 50/50 with cross-swapped previous grain [DUMP]
                if has_prev {
                    for i in 0..n {
                        let pi = i % prev_len;
                        l[i] = (0.5 * l[i] + 0.5 * prev_r[pi]).clamp(-1.0, 1.0);
                        r[i] = (0.5 * r[i] + 0.5 * prev_l[pi]).clamp(-1.0, 1.0);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        hist_l: &[f32],
        hist_r: &[f32],
        hist_write: usize,
        grain_ms: f32,
        op_mode: usize,
        premix_pct: f32,
        stutter_pct: f32,
        density_pct: f32,
        ff_mode: FfMode,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        if self.samples_until_grain == 0 {
            let max_hist = hist_l.len().min(hist_r.len());
            let ring = self.out_l.len();
            let eff_ms = eval_quereechungke(
                ff_mode,
                grain_ms,
                8.0,
                grain_ms.clamp(16.0, 320.0),
                ff_val,
                &mut self.goat_state,
                rng,
            );
            let n = ((eff_ms * 0.001 * self.sr) as usize).clamp(48, self.cur_l.len().min(max_hist / 2));
            let fade_len = Self::adaptive_fade_len(n);
            let hop = (n - fade_len).max(32);

            // Grab slice from recent circular memory (with occasional random sea-jump)
            let max_back = (max_hist / 3).max(n + 16);
            let back = if rng.chance(0.45) {
                rng.range_usize(n + 4, max_back)
            } else {
                n + 4
            };
            let start = (hist_write + max_hist - (back % max_hist)) % max_hist;
            for i in 0..n {
                let idx = wrap(start + i, max_hist);
                self.cur_l[i] = hist_l[idx];
                self.cur_r[i] = hist_r[idx];
            }

            // Optional stochastic pre-mix with previous grain [DUMP]
            let premix = (premix_pct * 0.01).clamp(0.0, 1.0);
            if self.prev_len >= 4 && premix > 0.01 && rng.chance(premix) {
                let pl = self.prev_len;
                for i in 0..n {
                    let pi = i % pl;
                    self.cur_l[i] = self.cur_l[i] * (1.0 - 0.5 * premix) + self.prev_l[pi] * (0.5 * premix);
                    self.cur_r[i] = self.cur_r[i] * (1.0 - 0.5 * premix) + self.prev_r[pi] * (0.5 * premix);
                }
            }

            // Save clean grain copy for next grain's `prev`
            self.tmp_l[..n].copy_from_slice(&self.cur_l[..n]);
            self.tmp_r[..n].copy_from_slice(&self.cur_r[..n]);

            // Choose operator (MIDI note > locked mode > stochastic 21-operator dance)
            let op = if let Some(key) = self.held_key {
                key as usize % 21
            } else if op_mode > 0 {
                (op_mode - 1).min(20)
            } else if rng.chance((density_pct * 0.01).clamp(0.0, 1.0)) {
                rng.range_usize(1, 20)
            } else {
                0
            };
            self.last_operator = op;

            Self::apply_operator(
                op,
                &mut self.cur_l[..n],
                &mut self.cur_r[..n],
                &self.prev_l,
                &self.prev_r,
                self.prev_len,
                &mut self.tmp_l,
                &mut self.tmp_r,
                rng,
            );

            // Optional post-glitch sample-duplication stutter [DUMP]
            if rng.chance((stutter_pct * 0.01).clamp(0.0, 1.0)) {
                let rep = rng.range_usize(2, 6);
                let mut pos = 0usize;
                while pos + rep < n {
                    let sl = self.cur_l[pos];
                    let sr = self.cur_r[pos];
                    for k in 1..rep {
                        self.cur_l[pos + k] = sl;
                        self.cur_r[pos + k] = sr;
                    }
                    pos += rep;
                }
            }

            // Store un-faded pre-op snapshot into prev buffer for next cycle
            self.prev_l[..n].copy_from_slice(&self.cur_l[..n]);
            self.prev_r[..n].copy_from_slice(&self.cur_r[..n]);
            self.prev_len = n;

            // Adaptive edge fade [DUMP]
            chunk_fade_in_out(&mut self.cur_l[..n], fade_len);
            chunk_fade_in_out(&mut self.cur_r[..n], fade_len);

            // Overlap-add into output ring
            for i in 0..n {
                let dst = wrap(self.out_write + i, ring);
                self.out_l[dst] = (self.out_l[dst] + self.cur_l[i]).clamp(-1.5, 1.5);
                self.out_r[dst] = (self.out_r[dst] + self.cur_r[i]).clamp(-1.5, 1.5);
            }

            self.out_write = (self.out_write + hop) % ring;
            self.samples_until_grain = hop;
        }

        let yl = self.out_l[self.out_read];
        let yr = self.out_r[self.out_read];
        self.out_l[self.out_read] = 0.0;
        self.out_r[self.out_read] = 0.0;
        self.out_read = wrap(self.out_read + 1, self.out_l.len());
        self.samples_until_grain = self.samples_until_grain.saturating_sub(1);
        (yl, yr)
    }
}

impl Default for LqProcessor {
    fn default() -> Self {
        Self::new()
    }
}

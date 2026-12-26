//! Verwechslung Kaffeetasse (`VK`) — recovered exclusively from Argeïphontes Lyre v1.004
//! (`SimpleRingMod`, `Vk_Proc1..3` `0x00003520..0x00003f88`, and `RealSpinAroundALimit_Double`
//! `0x0003d804..0x0003d94c`) [DUMP].
//!
//! Dropped in AL 2.0 and resurrected here in full:
//! - Mode 0 (`Simple RM`): fixed-point Q15 `(A * B) >> 15`
//! - Mode 1 (`VK1 Fdbk`): stochastic 1-sample feedback ring modulation (`pA`, `pB`)
//! - Mode 2 (`VK2 Fold`): maps 16-bit samples to `(0, 1000]`, adds `offset` / `offset*ratio`,
//!   wavefolds symmetrically via `RealSpinAroundALimit_Double`, interleaves even (folded RM)
//!   with odd (raw RM)!
//! - Mode 3 (`VK3 Ratio`): odd = wavefolded RM; even = `((A*B)>>15) + max(|A/B|, |B/A|)` (bounded)

use crate::dsp::rng::KatunRng;

/// Samples of digital silence at both inputs before the output is allowed to close.
const QUIET_HOLD: u32 = 512;

struct VkChannel {
    /// Samples since either input last moved.
    quiet: u32,
    /// `1` while there is sound. The folder turns silence into a constant, and the interleave
    /// turns that constant into a loud tone at half the sample rate: this shuts it off.
    gate: f32,
    prev_out: i32,
    prev_a: i32,
    prev_b: i32,
    sample_idx: u64,
    dc_x: f32,
    dc_y: f32,
}

impl Default for VkChannel {
    fn default() -> Self {
        Self {
            quiet: 0,
            gate: 1.0,
            prev_out: 0,
            prev_a: 0,
            prev_b: 0,
            sample_idx: 0,
            dc_x: 0.0,
            dc_y: 0.0,
        }
    }
}

impl VkChannel {
    #[inline]
    fn reset(&mut self) {
        *self = Self::default();
    }

    /// [DUMP] Exact AL 1.004 `SignedSmapleToDouble_RangeOneToOneThousand`:
    /// `(s + 32769) * 0.0152587890625` (`1000 / 65536`).
    #[inline]
    pub fn signed_to_1000(s: i32) -> f64 {
        (s as f64 + 32769.0) * 0.015_258_789_062_5
    }

    /// [DUMP] Exact AL 1.004 `Double_RangeOneToOneThousand_ToSignedSmaple`:
    /// `v * 65.536 - 32769`.
    #[inline]
    pub fn range_1000_to_signed(v: f64) -> i32 {
        (v * 65.536 - 32769.0).clamp(-32768.0, 32767.0) as i32
    }

    /// [DUMP] Exact AL 1.004 `RealSpinAroundALimit_Double`: symmetric wavefolding
    /// around `[0.0, limit]` (bounded iterations for RT safety).
    #[inline]
    pub fn spin_around_limit(mut v: f64, limit: f64) -> f64 {
        if limit <= 1e-6 || !v.is_finite() {
            return 0.0;
        }
        // Fast period reduction mod (2 * limit), identical to unbounded while loop
        let period = 2.0 * limit;
        v = v.rem_euclid(period);
        if v > limit {
            v = period - v;
        }
        v.clamp(0.0, limit)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn process(
        &mut self,
        src: f32,
        tgt: f32,
        mode: usize,
        prob_a: f32,
        prob_b: f32,
        spin_offset: f32,
        spin_ratio: f32,
        rng: &mut KatunRng,
    ) -> f32 {
        let a = (src.clamp(-1.0, 1.0) * 32767.0) as i32;
        let b = (tgt.clamp(-1.0, 1.0) * 32767.0) as i32;
        if a.abs().max(b.abs()) <= 1 && self.prev_out.abs() <= 1 && self.dc_y.abs() < 1e-6 {
            self.prev_a = a;
            self.prev_b = b;
            self.prev_out = 0;
            self.sample_idx = self.sample_idx.wrapping_add(1);
            return 0.0;
        }
        if a.abs().max(b.abs()) > 1 {
            self.quiet = 0;
            self.gate = (self.gate + 0.02).min(1.0);
        } else {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet > QUIET_HOLD {
                self.gate *= 0.99;
                if self.gate < 1e-4 {
                    self.gate = 0.0;
                    (self.prev_out, self.dc_x, self.dc_y) = (0, 0.0, 0.0);
                    return 0.0;
                }
            }
        }
        let raw_rm = (a * b) >> 15;

        let out_i32 = match mode {
            0 => {
                // SimpleRingMod [DUMP]
                raw_rm
            }
            1 => {
                // Vk_Proc1: stochastic 1-sample feedback ring modulation [DUMP]
                let mut y = raw_rm;
                if rng.chance(prob_a) {
                    let fb = if rng.chance(0.5) { self.prev_out } else { self.prev_a };
                    y = (y * fb) >> 15;
                }
                if rng.chance(prob_b) {
                    let fb = if rng.chance(0.5) { self.prev_out } else { self.prev_b };
                    y = ((y + fb) >> 1).clamp(-32768, 32767);
                }
                y
            }
            2 => {
                // Vk_Proc2: Wavefolded (0..1000] interleaved even/odd ring mod [DUMP]
                let is_even = (self.sample_idx & 1) == 0;
                if is_even {
                    let ua = Self::signed_to_1000(a) + spin_offset as f64;
                    let ub = Self::signed_to_1000(b) + (spin_offset * spin_ratio) as f64;
                    let fa = Self::range_1000_to_signed(Self::spin_around_limit(ua, 1000.0));
                    let fb = Self::range_1000_to_signed(Self::spin_around_limit(ub, 1000.0));
                    (fa * fb) >> 15
                } else {
                    raw_rm
                }
            }
            _ => {
                // Vk_Proc3: Odd = folded RM, Even = raw RM + max_abs_ratio(A/B, B/A) [DUMP]
                let is_even = (self.sample_idx & 1) == 0;
                if is_even {
                    let fa = a as f32 / 32768.0;
                    let fb = b as f32 / 32768.0;
                    // Guard denominator to keep AL1 ratio injection finite & bounded
                    let r1 = if fb.abs() > 0.04 { (fa / fb).abs().min(8.0) } else { 0.0 };
                    let r2 = if fa.abs() > 0.04 { (fb / fa).abs().min(8.0) } else { 0.0 };
                    let ratio_term = (r1.max(r2) * 0.12).min(0.95) * (fa + fb).signum();
                    let sum = (raw_rm as f32 / 32768.0) + ratio_term * (prob_a.max(0.25));
                    (sum.tanh() * 32767.0) as i32
                } else {
                    let ua = Self::signed_to_1000(a) + spin_offset as f64;
                    let ub = Self::signed_to_1000(b) + (spin_offset * spin_ratio) as f64;
                    let fa = Self::range_1000_to_signed(Self::spin_around_limit(ua, 1000.0));
                    let fb = Self::range_1000_to_signed(Self::spin_around_limit(ub, 1000.0));
                    (fa * fb) >> 15
                }
            }
        };

        self.prev_out = out_i32;
        self.prev_a = a;
        self.prev_b = b;
        self.sample_idx = self.sample_idx.wrapping_add(1);

        // Gentle 1-pole DC blocker removes wavefold DC bias without dulling interleave harmonics
        let raw = (out_i32 as f32 / 32768.0) * 1.4;
        let dc_out = raw - self.dc_x + 0.996 * self.dc_y;
        self.dc_x = raw;
        self.dc_y = dc_out;
        dc_out.clamp(-1.0, 1.0) * self.gate
    }
}

pub struct VkProcessor {
    left: VkChannel,
    right: VkChannel,
}

impl VkProcessor {
    pub fn new() -> Self {
        Self {
            left: VkChannel::default(),
            right: VkChannel::default(),
        }
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn spin_around_limit(v: f64, limit: f64) -> f64 {
        VkChannel::spin_around_limit(v, limit)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        src_l: f32,
        src_r: f32,
        tgt_l: f32,
        tgt_r: f32,
        mode: usize,
        prob_a_pct: f32,
        prob_b_pct: f32,
        spin_offset: f32,
        spin_ratio: f32,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        let pa = (prob_a_pct * 0.01).clamp(0.0, 1.0);
        let pb = (prob_b_pct * 0.01).clamp(0.0, 1.0);
        let off = (spin_offset * (0.5 + ff_val)).clamp(0.0, 1000.0);
        let yl = self
            .left
            .process(src_l, tgt_l, mode, pa, pb, off, spin_ratio, rng);
        let yr = self
            .right
            .process(src_r, tgt_r, mode, pa, pb, off, spin_ratio, rng);
        (yl, yr)
    }
}

impl Default for VkProcessor {
    fn default() -> Self {
        Self::new()
    }
}

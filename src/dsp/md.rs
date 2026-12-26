//! Morphological Disintegration (`MD`) — dual-era engine unifying BOTH:
//! - AL 2.0.4 `Process_MD` (`0x0004c5d4`): Golden-Ratio descending self-overdub
//!   disintegration (`slice_len *= 0.618034`, `g+1` subdivisions, `-g * db_step`
//!   attenuation via `.db`, and exact 2% linear edge fades) [DUMP].
//! - AL 1.004 `Disintegration` (`0x000013d8`): classic "bar napkin" stochastic
//!   5-operator derivative switcher (`.X_Wheel_of_Fortune`) into a `>> 1`
//!   (`* 0.5`) shift integrator [DUMP].

use crate::dsp::fastmath::wrap;
use crate::dsp::rng::KatunRng;
use crate::dsp::tde::PHI_INV;

const MAX_GENS: usize = 12;

#[derive(Clone, Copy, Default)]
struct OverdubTap {
    /// Where in the circular memory the slice begins. It stays put while the write head moves
    /// on, so the slice plays at the speed it was recorded.
    start: usize,
    pos: usize,
    len: usize,
    gain: f32,
}

pub struct MdProcessor {
    sr: f32,
    // AL2 Golden-Ratio self-overdub voices (12 Fibonacci generations)
    taps_l: [OverdubTap; MAX_GENS],
    taps_r: [OverdubTap; MAX_GENS],
    // AL1 Bar-Napkin stochastic derivative shift-integrator state
    prev_a_l: f32,
    prev_a_r: f32,
    prev_b_l: f32,
    prev_b_r: f32,
    acc_l: f32,
    acc_r: f32,
}

impl MdProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            taps_l: [OverdubTap::default(); MAX_GENS],
            taps_r: [OverdubTap::default(); MAX_GENS],
            prev_a_l: 0.0,
            prev_a_r: 0.0,
            prev_b_l: 0.0,
            prev_b_r: 0.0,
            acc_l: 0.0,
            acc_r: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.taps_l = [OverdubTap::default(); MAX_GENS];
        self.taps_r = [OverdubTap::default(); MAX_GENS];
        self.prev_a_l = 0.0;
        self.prev_a_r = 0.0;
        self.prev_b_l = 0.0;
        self.prev_b_r = 0.0;
        self.acc_l = 0.0;
        self.acc_r = 0.0;
    }

    /// 2% linear fade-in/out envelope matching AL 2.0.4 `Process_MD` (`0.02 * len`) [DUMP].
    #[inline]
    fn fade_2pct(pos: usize, len: usize) -> f32 {
        if len < 4 {
            return 1.0;
        }
        let fade = ((len as f32) * 0.02).max(4.0) as usize;
        let f = fade.min(len / 2);
        if pos < f {
            pos as f32 / f as f32
        } else if pos >= len - f {
            (len - 1 - pos) as f32 / f as f32
        } else {
            1.0
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn respawn_tap(
        tap: &mut OverdubTap,
        gen_idx: usize,
        span_samples: usize,
        db_step: f32,
        chaos: f32,
        (hist_write, max_hist): (usize, usize),
        frozen: bool,
        rng: &mut KatunRng,
    ) {
        // [DUMP] Golden ratio descending slice lengths per generation
        let mut len_f = span_samples as f64;
        for _ in 0..gen_idx {
            len_f *= PHI_INV;
        }
        let len = (len_f.trunc() as usize).clamp(32, max_hist / 2);
        // Subdivide memory into (g + 1) bands and pick a displaced offset
        let band = (span_samples / (gen_idx + 1)).max(64);
        let base_delay = (gen_idx + 1) * (band / 2).max(16);
        let jitter = ((rng.next_f32() * chaos) * span_samples as f32) as usize;
        let offset = (base_delay + jitter).clamp(16, max_hist - len - 2);
        // A frozen write head never moves out of the way: start far enough behind it
        let offset = if frozen { offset.max(len) } else { offset };
        // [DUMP] `-g * db_step` dB attenuation per generation (`.db`)
        let gain = 10.0_f32.powf(-(gen_idx as f32) * db_step * 0.05);
        tap.start = (hist_write + max_hist - offset) % max_hist;
        tap.pos = 0;
        tap.len = len;
        tap.gain = gain;
    }

    /// AL 1.004 bar-napkin `.Disintegration` (`0x13d8`) single-channel step [DUMP].
    #[inline]
    fn napkin_step(
        src: f32,
        tgt: f32,
        prev_a: &mut f32,
        prev_b: &mut f32,
        acc: &mut f32,
        chaos: f32,
        rng: &mut KatunRng,
    ) -> f32 {
        let da = src - *prev_a;
        let db = tgt - *prev_b;
        *prev_a = src;
        *prev_b = tgt;

        // [DUMP] `.X_Wheel_of_Fortune` 5 stochastic delta operators
        let op = if rng.chance(chaos) {
            rng.range_usize(0, 4)
        } else {
            2
        };
        let d = match op {
            0 => db,
            1 => -db,
            2 => 0.5 * (da + db),
            3 => db.abs().copysign(da),
            _ => da.abs().copysign(db),
        };
        // [DUMP] Classic `>> 1` (`* 0.5`) shift integrator
        let y = (*acc + d) * 0.5;
        *acc = y.clamp(-1.5, 1.5);
        // Makeup gain (~2.2x) because `0.5` leaky pole attenuates low frequencies
        (y * 2.2).tanh()
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        src_l: f32,
        src_r: f32,
        tgt_l: f32,
        tgt_r: f32,
        hist_l: &[f32],
        hist_r: &[f32],
        hist_write: usize,
        frozen: bool,
        era: usize,
        generations: usize,
        span_ms: f32,
        db_step: f32,
        chaos_pct: f32,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        let chaos = (chaos_pct * 0.01 * (0.6 + 0.8 * ff_val)).clamp(0.0, 1.0);
        if era == 1 {
            // AL 1.004 Classic Bar-Napkin Disintegration [DUMP]
            let yl = Self::napkin_step(
                src_l,
                tgt_l,
                &mut self.prev_a_l,
                &mut self.prev_b_l,
                &mut self.acc_l,
                chaos,
                rng,
            );
            let yr = Self::napkin_step(
                src_r,
                tgt_r,
                &mut self.prev_a_r,
                &mut self.prev_b_r,
                &mut self.acc_r,
                chaos,
                rng,
            );
            return (yl, yr);
        }

        // AL 2.0.4 Golden-Ratio Self-Overdub Disintegration [DUMP]
        let max_hist = hist_l.len().min(hist_r.len());
        let span_samps = ((span_ms * 0.001 * self.sr) as usize).clamp(256, max_hist / 2);
        let gens = generations.clamp(1, MAX_GENS);

        let mut sum_l = src_l * 0.45;
        let mut sum_r = src_r * 0.45;
        let mut weight_sum = 0.45_f32;

        for g in 0..gens {
            if self.taps_l[g].len == 0 || self.taps_l[g].pos >= self.taps_l[g].len {
                Self::respawn_tap(
                    &mut self.taps_l[g],
                    g,
                    span_samps,
                    db_step,
                    chaos,
                    (hist_write, max_hist),
                    frozen,
                    rng,
                );
            }
            if self.taps_r[g].len == 0 || self.taps_r[g].pos >= self.taps_r[g].len {
                Self::respawn_tap(
                    &mut self.taps_r[g],
                    g,
                    span_samps,
                    db_step,
                    chaos,
                    (hist_write, max_hist),
                    frozen,
                    rng,
                );
            }

            let tl = &mut self.taps_l[g];
            let idx_l = wrap(tl.start + tl.pos, max_hist);
            let env_l = Self::fade_2pct(tl.pos, tl.len);
            sum_l += hist_l[idx_l] * env_l * tl.gain;
            tl.pos += 1;

            let tr = &mut self.taps_r[g];
            let idx_r = wrap(tr.start + tr.pos, max_hist);
            let env_r = Self::fade_2pct(tr.pos, tr.len);
            sum_r += hist_r[idx_r] * env_r * tr.gain;
            tr.pos += 1;

            weight_sum += tl.gain * 0.55;
        }

        let norm = 1.0 / weight_sum.max(1.0);
        ((sum_l * norm).clamp(-1.5, 1.5), (sum_r * norm).clamp(-1.5, 1.5))
    }
}

impl Default for MdProcessor {
    fn default() -> Self {
        Self::new()
    }
}

//! `DST` — Distorquere, retorquere, obtorquere, contorquere (AL 5.07) `[DUMP]`.
//!
//! White-box recovered from `DistorquereChushin` (`0xccaeb..0xcd530`), `_foldback` (`0x9b325`),
//! and `_sixteensweet` (`0x9ae6b`):
//! - Extracts live zero-crossing wave-cycles (`bufferKumaL/R`, zero-allocation pre-allocated ring)
//!   and transforms each half/full cycle through all 6 authentic surrealist AL 5 modes:
//!   - **0. Le Ciel** (`c1275DutyChristians21`): asymmetric crest/trough exact `_foldback(x, thresh)` with plateau clamping.
//!   - **1. Flots Amers** (`lesFlotsSontAmers`): inverted asymmetric wave-cycle foldback.
//!   - **2. Papillons** (`lesPapillonsSeMettentAChanter`): `_foldback(x, thresh)` + butterfly curve `x * |x - 1.0|` / `x * |x + 1.0|`.
//!   - **3. Perturbation** (`perturbationElevationAbaissement`): 2x octave-up wave-cycle (`step += 2`) folded via `_foldback` and summed.
//!   - **4. Hésitation** (`apresUneLegereHesitation`): exact `_sixteensweet` bitcrush (`(int)(x * 32768) >> shift`) + `±0.1` bias + peak matching.
//!   - **5. Loplop** (`Loplop_l_hirondelle_revient`): dual parallel 2x-oversampled SVFs (`_svfA` + `_svfB`) per wave-cycle with peak-matched rescaling.

use crate::dsp::dsv::ChamberlinSvf;

/// A wave-cycle longer than this is cut, in seconds (512 samples at 48 kHz). It is also how
/// late the transformed cycles are heard.
const MAX_CYCLE_SECONDS: f32 = 512.0 / 48_000.0;

/// Exact `_foldback(x, thresh)` (`0x9b325`) `[DUMP]`:
/// `| |fmod(x - t, 4t)| - 2t | - t` when `|x| > t`.
#[inline]
pub fn foldback(x: f32, thresh: f32) -> f32 {
    let t = thresh.max(0.02);
    if x > t || x < -t {
        let m = ((x - t) % (4.0 * t)).abs();
        (m - 2.0 * t).abs() - t
    } else {
        x
    }
}

/// Exact `_sixteensweet` (`0x9ae6b`) bit-depth reducer `[DUMP]`:
/// quantizes to signed 16-bit integer, arithmetic right-shifts by `shift`, rescales back.
#[inline]
pub fn sixteensweet_sample(x: f32, shift: u32) -> f32 {
    let s = shift.min(13);
    let q = (x.clamp(-1.0, 1.0) * 32768.0) as i32;
    let shifted = q >> s;
    let scale = 1.0 / ((32768 >> s) as f32).max(1.0);
    (shifted as f32 * scale).clamp(-1.0, 1.0)
}

struct DistorquereChannel {
    in_cycle: Vec<f32>,
    in_len: usize,
    out_cycle: Vec<f32>,
    /// Transformed cycles end to end: the next one goes in at `laid`, `now - lag` is heard.
    ring: Vec<f32>,
    laid: usize,
    now: usize,
    prev_sign: bool,
    svf_a: ChamberlinSvf,
    svf_b: ChamberlinSvf,
    dc_x: f32,
    dc_y: f32,
}

impl DistorquereChannel {
    fn new() -> Self {
        Self {
            in_cycle: Vec::new(),
            in_len: 0,
            out_cycle: Vec::new(),
            ring: Vec::new(),
            laid: 0,
            now: 0,
            prev_sign: false,
            svf_a: ChamberlinSvf::default(),
            svf_b: ChamberlinSvf::default(),
            dc_x: 0.0,
            dc_y: 0.0,
        }
    }

    fn set_max_cycle(&mut self, samples: usize) {
        self.in_cycle.resize(samples, 0.0);
        self.out_cycle.resize(samples, 0.0);
        self.ring.resize((2 * samples).next_power_of_two(), 0.0);
        self.reset();
    }

    fn reset(&mut self) {
        self.in_len = 0;
        self.ring.fill(0.0);
        self.laid = 0;
        self.now = 0;
        self.prev_sign = false;
        self.svf_a.reset();
        self.svf_b.reset();
        self.dc_x = 0.0;
        self.dc_y = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    fn transform_cycle(
        &mut self,
        mode: i64,
        crest: f32,
        trough: f32,
        plateau: f32,
        opaque: bool,
        sr: f32,
    ) {
        let n = self.in_len;
        // Find peak magnitude and peak sign of the captured half/full wave-cycle `[DUMP]`
        let mut max_abs = 0.0_f32;
        let mut peak_signed = 0.0_f32;
        for &s in &self.in_cycle[..n] {
            let a = s.abs();
            if a > max_abs {
                max_abs = a;
                peak_signed = s;
            }
        }
        let is_pos = peak_signed >= 0.0;
        let thresh = (if is_pos { crest } else { trough }).clamp(0.05, 1.0);
        let plat = plateau.clamp(0.0, 1.0);

        match mode {
            0 => {
                // Le Ciel: asymmetric crest/trough foldback + optional plateau hold
                let plat_lim = thresh * (1.0 - 0.55 * plat).max(0.04);
                for i in 0..n {
                    let f = foldback(self.in_cycle[i], thresh);
                    self.out_cycle[i] = f.clamp(-plat_lim, plat_lim);
                }
            }
            1 => {
                // Flots Amers: inverted asymmetric wave-cycle foldback
                for i in 0..n {
                    let x = self.in_cycle[i];
                    let f = foldback(x * (1.0 + 2.2 * plat), thresh);
                    self.out_cycle[i] = if is_pos { -f } else { f };
                }
            }
            2 => {
                // Et les papillons se mettent à chanter `[DUMP]` (0xccd0e):
                // foldback(x, thresh) then x * |x - 1.0| (pos) or x * |x + 1.0| (neg)
                for i in 0..n {
                    let f = foldback(self.in_cycle[i] * (1.0 + 1.5 * plat), thresh);
                    let shaped = if is_pos {
                        f * (f - 1.0).abs()
                    } else {
                        f * (f + 1.0).abs()
                    };
                    self.out_cycle[i] = shaped;
                }
            }
            3 => {
                // Perturbation élévation, abaissement `[DUMP]` (0xccaeb):
                // 2x octave-up stride copy (`step += 2`) folded via `_foldback` & summed with cycle!
                let mut r = 0usize;
                for i in 0..n {
                    let oct2 = foldback(self.in_cycle[r] * (1.0 + 1.8 * plat), thresh);
                    let x = self.in_cycle[i];
                    self.out_cycle[i] = if is_pos { x + oct2 } else { x - oct2 };
                    r += 2;
                    if r >= n {
                        r -= n;
                    }
                }
            }
            4 => {
                // ...après une légère hésitation.... `[DUMP]` (0xcd0ae):
                // `_sixteensweet` bit-depth reducer + ±0.1 asymmetry bias!
                let shift = (2.0 + plat * 10.0) as u32;
                let bias = if is_pos { 0.1 } else { -0.1 } * (0.25 + 0.75 * plat);
                for i in 0..n {
                    let q = sixteensweet_sample(self.in_cycle[i], shift);
                    self.out_cycle[i] = q + bias * max_abs;
                }
            }
            _ => {
                // Loplop, l'hirondelle, revient `[DUMP]` (0xcd3b4):
                // Dual parallel 2x-oversampled SVFs (`_svfA` + `_svfB`) per wave-cycle!
                let fc_a = (180.0 + crest * 4200.0).clamp(100.0, sr * 0.4);
                let fc_b = (260.0 + trough * 6800.0).clamp(120.0, sr * 0.4);
                let q = (0.12 + 0.55 * (1.0 - plat)).clamp(0.08, 0.85);
                for i in 0..n {
                    let x = self.in_cycle[i];
                    let a = self.svf_a.tick_oversampled(x, fc_a, q, 2, sr, 2); // BP
                    let b = self.svf_b.tick_oversampled(x, fc_b, q, 2, sr, 0); // LP
                    self.out_cycle[i] = a * 0.65 + b * 0.55;
                }
            }
        }

        // Peak-matching (`_savedbyZero` `[DUMP]`): restore original wave-cycle peak when `opaque` is true
        if opaque && max_abs > 1e-4 {
            let mut out_peak = 0.0_f32;
            for &s in &self.out_cycle[..n] {
                out_peak = out_peak.max(s.abs());
            }
            if out_peak > 1e-5 {
                let scale = (max_abs / out_peak).min(6.0);
                for s in &mut self.out_cycle[..n] {
                    *s *= scale;
                }
            }
        }

        let mask = self.ring.len() - 1;
        for (i, &s) in self.out_cycle[..n].iter().enumerate() {
            self.ring[(self.laid + i) & mask] = s;
        }
        self.laid += n;
        self.in_len = 0;
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn process(&mut self, x: f32, mode: i64, crest: f32, trough: f32, plateau: f32, opaque: bool, sr: f32) -> f32 {
        let sign = x >= 0.0;
        let zero_cross = sign != self.prev_sign && self.in_len >= 12;
        self.prev_sign = sign;

        self.in_cycle[self.in_len] = x;
        self.in_len += 1;
        let longest = self.in_cycle.len();
        if zero_cross || self.in_len >= longest {
            self.transform_cycle(mode, crest, trough, plateau, opaque, sr);
        }

        // Every cycle is heard whole, the longest one late, whatever the length of the next
        let raw = if self.now >= longest {
            self.ring[(self.now - longest) & (self.ring.len() - 1)]
        } else {
            0.0
        };
        self.now += 1;

        // 1-pole DC blocker (essential for asymmetric crest/trough and ±0.1 Hésitation bias!)
        let y = raw - self.dc_x + 0.995 * self.dc_y;
        self.dc_x = raw;
        self.dc_y = y;
        y.clamp(-1.8, 1.8)
    }
}

pub struct DistorquereProcessor {
    sr: f32,
    ch_l: DistorquereChannel,
    ch_r: DistorquereChannel,
}

impl DistorquereProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            ch_l: DistorquereChannel::new(),
            ch_r: DistorquereChannel::new(),
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        let longest = (self.sr * MAX_CYCLE_SECONDS).round() as usize;
        self.ch_l.set_max_cycle(longest);
        self.ch_r.set_max_cycle(longest);
    }

    pub fn reset(&mut self) {
        self.ch_l.reset();
        self.ch_r.reset();
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        mode: i64,
        crest: f32,
        trough: f32,
        plateau: f32,
        opaque: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        // Gentle Floating Function sculpting on plateau intensity
        let plat_mod = (plateau * (0.65 + 0.7 * ff_val)).clamp(0.0, 1.0);
        let out_l = self.ch_l.process(in_l, mode, crest, trough, plat_mod, opaque, self.sr);
        let out_r = self.ch_r.process(in_r, mode, crest, trough, plat_mod, opaque, self.sr);
        (out_l, out_r)
    }
}

impl Default for DistorquereProcessor {
    fn default() -> Self {
        Self::new()
    }
}

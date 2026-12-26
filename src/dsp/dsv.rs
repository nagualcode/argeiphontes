//! `DSV` — Symple Dynamic State Veryabyll (AL 3.b3 & AL 5.07) `[DUMP]`.
//!
//! White-box recovered from `DynamicStateVeryabyllChushin::in_roofes_with_great_crests_crowded_the_sky_above`,
//! `_these_are_city_melts_like_ice` (`0x5b7d4`), and `_svfA` (`0x9a78d`) in `Argeïphontes Lyre 夏 5`:
//! - Exact Chamberlin State Variable Filter (`LP / HP / BP / Notch`):
//!   `lp = lp + f * bp; hp = x - lp - q * bp; bp = bp + f * hp; notch = hp + lp`
//! - `rate = 1x..5x` oversampled inner iteration loop per sample (`f = 2*pi*fc / (rate * fs)`),
//!   extending Chamberlin SVF stability across the audio spectrum while coloring resonance.
//! - Both Center Frequency and Q damping are continuously modulated by the Marigold Floating
//!   Function (`ff`), matching AL 5's `DynamicStateVeryabyll_center_Function:` & `q_Function:`.

use crate::dsp::fastmath::{exp2, soft_ceiling};

/// Where the band-pass state starts to bend, and the level it never passes.
const BP_KNEE: f32 = 1.9;
const BP_CEILING: f32 = 2.5;

/// Single-channel Chamberlin SVF matching `_svfA` (`0x9a78d`) `[DUMP]`.
#[derive(Clone, Copy, Default)]
pub struct ChamberlinSvf {
    pub bp: f32,
    pub lp: f32,
}

impl ChamberlinSvf {
    #[inline]
    pub fn reset(&mut self) {
        self.bp = 0.0;
        self.lp = 0.0;
    }

    /// Executes one exact Chamberlin SVF tick `[DUMP]`:
    /// returns `(lp, hp, bp, notch)`.
    #[inline]
    pub fn tick(&mut self, input: f32, f: f32, q: f32) -> (f32, f32, f32, f32) {
        let lp = self.lp + f * self.bp;
        let hp = input - lp - q * self.bp;
        // Soft-saturate the feedback bandpass state so extreme Q + rapid FF sweeps never diverge
        let bp = soft_ceiling(self.bp + f * hp, BP_KNEE, BP_CEILING);
        let notch = hp + lp;
        self.lp = lp.clamp(-4.0, 4.0);
        self.bp = bp;
        (self.lp, hp.clamp(-4.0, 4.0), self.bp, notch.clamp(-4.0, 4.0))
    }

    /// Executes `rate` (`1..=5`) oversampled SVF ticks per sample `[DUMP]`, selecting
    /// `mode`: `0 = LP`, `1 = HP`, `2 = BP`, `3 = Notch`.
    #[inline]
    pub fn tick_oversampled(&mut self, input: f32, fc_hz: f32, q_damp: f32, rate: usize, sr: f32, mode: i64) -> f32 {
        let r = rate.clamp(1, 5);
        let f = (core::f32::consts::TAU * fc_hz / (sr * r as f32)).clamp(0.0005, 1.45);
        let q = q_damp.clamp(0.05, 1.5);
        let mut out = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        for _ in 0..r {
            out = self.tick(input, f, q);
        }
        match mode {
            0 => out.0, // Low Pass
            1 => out.1, // High Pass
            2 => out.2, // Band Pass
            _ => out.3, // Notch
        }
    }
}

/// `N` independent `_svfA` filters side by side, one per SIMD lane. Each lane does exactly
/// what [`ChamberlinSvf::tick`] does (`the_filter_bank_is_n_single_filters`).
#[derive(Clone, Copy)]
pub struct SvfBank<const N: usize> {
    pub bp: [f32; N],
    pub lp: [f32; N],
}

impl<const N: usize> Default for SvfBank<N> {
    fn default() -> Self {
        Self {
            bp: [0.0; N],
            lp: [0.0; N],
        }
    }
}

impl<const N: usize> SvfBank<N> {
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// One tick on every lane; returns the raw `(high-pass, notch)` outputs. Low-pass and
    /// band-pass are `self.lp` and `self.bp`.
    #[inline(always)]
    pub fn tick(&mut self, x: &[f32; N], f: &[f32; N], q: &[f32; N]) -> ([f32; N], [f32; N]) {
        let mut hp = [0.0_f32; N];
        let mut notch = [0.0_f32; N];
        let mut hot = false;
        for k in 0..N {
            let lp = self.lp[k] + f[k] * self.bp[k];
            hp[k] = x[k] - lp - q[k] * self.bp[k];
            self.bp[k] += f[k] * hp[k];
            notch[k] = hp[k] + lp;
            self.lp[k] = lp.clamp(-4.0, 4.0);
            hot |= self.bp[k].abs() > BP_KNEE;
        }
        // The saturator only wakes when a resonance actually runs away.
        if hot {
            for b in &mut self.bp {
                *b = soft_ceiling(*b, BP_KNEE, BP_CEILING);
            }
        }
        (hp, notch)
    }

    /// `rate` ticks with the input held, then the output picked by `mode`
    /// (`0 = LP`, `1 = HP`, `2 = BP`, `3 = Notch`).
    #[inline(always)]
    pub fn tick_n(
        &mut self,
        x: &[f32; N],
        f: &[f32; N],
        q: &[f32; N],
        rate: usize,
        mode: i64,
    ) -> [f32; N] {
        let mut out = ([0.0_f32; N], [0.0_f32; N]);
        for _ in 0..rate {
            out = self.tick(x, f, q);
        }
        match mode {
            0 => self.lp,
            1 => out.0.map(|v| v.clamp(-4.0, 4.0)),
            2 => self.bp,
            _ => out.1.map(|v| v.clamp(-4.0, 4.0)),
        }
    }
}

pub struct DsvProcessor {
    sr: f32,
    /// Left and right in lanes 0 and 1.
    svf: SvfBank<2>,
}

/// Block-constant settings for [`DsvProcessor`].
#[derive(Clone, Copy)]
pub struct DsvSettings {
    /// `0 = LP`, `1 = HP`, `2 = BP`, `3 = Notch`.
    pub mode: i64,
    /// Base centre frequency (`40..14000 Hz`).
    pub center_hz: f32,
    /// Damping percentage (`5..100`, lower = sharper, `[DUMP]` `q = q_pct * 0.01`).
    pub q_pct: f32,
    /// Oversampling factor `1..=5`.
    pub rate: usize,
    /// Floating Function modulation depth (`0..100%`).
    pub ff_mod_pct: f32,
}

impl DsvProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            svf: SvfBank::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.svf.reset();
    }

    /// Stereo block through AL 3/5 `Symple Dynamic State Veryabyll`.
    pub fn process_block(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        ff: &[f32],
        s: DsvSettings,
    ) {
        let n = in_l.len();
        let (in_r, out_l, out_r, ff) = (&in_r[..n], &mut out_l[..n], &mut out_r[..n], &ff[..n]);
        let mod_amt = (s.ff_mod_pct * 0.01).clamp(0.0, 1.0);
        let rate = s.rate.clamp(1, 5);
        // Exact AL5 damping law `[DUMP]`: q = q_percent * 0.01, modulated inversely by FF
        let q_base = (s.q_pct * 0.01).clamp(0.05, 1.25);
        let fc_max = self.sr * 0.44;
        let ticks_per_s = self.sr * rate as f32;
        for i in 0..n {
            // Exponential frequency sweep around center_hz (+/- 2.5 octaves at 100% FF mod)
            let ff_oct = (ff[i] - 0.5) * 5.0 * mod_amt;
            let fc_l = (s.center_hz * exp2(ff_oct)).clamp(25.0, fc_max);
            // Subtle stereo phase offset on R channel when FF modulation is active
            let fc_r = (fc_l * (1.0 + 0.03 * mod_amt * (ff[i] - 0.5))).clamp(25.0, fc_max);
            let q = (q_base * (1.0 - 0.55 * mod_amt * (ff[i] - 0.5))).clamp(0.05, 1.35);
            let f = [fc_l, fc_r].map(|fc| (core::f32::consts::TAU * fc / ticks_per_s).clamp(0.0005, 1.45));
            let y = self.svf.tick_n(&[in_l[i], in_r[i]], &f, &[q, q], rate, s.mode);
            out_l[i] = y[0];
            out_r[i] = y[1];
        }
    }
}

impl Default for DsvProcessor {
    fn default() -> Self {
        Self::new()
    }
}

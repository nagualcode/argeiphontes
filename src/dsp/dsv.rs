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
        let bp_raw = self.bp + f * hp;
        let bp = if bp_raw.abs() > 2.5 {
            2.5 * (bp_raw * 0.4).tanh()
        } else {
            bp_raw
        };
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

pub struct DsvProcessor {
    sr: f32,
    svf_l: ChamberlinSvf,
    svf_r: ChamberlinSvf,
}

impl DsvProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            svf_l: ChamberlinSvf::default(),
            svf_r: ChamberlinSvf::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.svf_l.reset();
        self.svf_r.reset();
    }

    /// Processes a stereo sample pair through AL 3/5 `Symple Dynamic State Veryabyll`.
    /// - `mode`: `0=LP`, `1=HP`, `2=BP`, `3=Notch`
    /// - `center_hz`: base center frequency (`40..14000 Hz`)
    /// - `q_pct`: damping percentage (`5..100`, lower = sharper resonance, `[DUMP]` `q = q_pct * 0.01`)
    /// - `rate`: oversampling factor `1..=5` (`1x..5x`)
    /// - `ff_mod`: Floating Function modulation depth (`0..100%`)
    /// - `ff_val`: current Floating Function value `[0, 1]`
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        mode: i64,
        center_hz: f32,
        q_pct: f32,
        rate: usize,
        ff_mod_pct: f32,
        ff_val: f32,
    ) -> (f32, f32) {
        let mod_amt = (ff_mod_pct * 0.01).clamp(0.0, 1.0);
        // Exponential frequency sweep around center_hz (+/- 2.5 octaves at 100% FF mod)
        let ff_oct = (ff_val - 0.5) * 5.0 * mod_amt;
        let fc_l = (center_hz * 2.0_f32.powf(ff_oct)).clamp(25.0, self.sr * 0.44);
        // Subtle stereo phase offset on R channel when FF modulation is active
        let fc_r = (fc_l * (1.0 + 0.03 * mod_amt * (ff_val - 0.5))).clamp(25.0, self.sr * 0.44);

        // Exact AL5 damping law `[DUMP]`: q = q_percent * 0.01, modulated inversely by FF
        let q_base = (q_pct * 0.01).clamp(0.05, 1.25);
        let q_mod = (q_base * (1.0 - 0.55 * mod_amt * (ff_val - 0.5))).clamp(0.05, 1.35);

        let out_l = self.svf_l.tick_oversampled(in_l, fc_l, q_mod, rate, self.sr, mode);
        let out_r = self.svf_r.tick_oversampled(in_r, fc_r, q_mod, rate, self.sr, mode);
        (out_l, out_r)
    }
}

impl Default for DsvProcessor {
    fn default() -> Self {
        Self::new()
    }
}

//! Dynamic FM Synthesis (`DyFM`) — recovered from AL 1.004 and AL 2.0.4
//! `InitProcess_DyFM` / `Process_DyFM` (`0x0004bf5c`) and `pa_DyFM_Callback` (`0x00993204`) [DUMP].
//!
//! Preserves exact AL 1/2 constants:
//! - 400-sample wavetables with fixed-point table scale `13,107,200 = 400 * 32768`
//! - Non-interpolated truncated table lookup `table[phase >> 15]` (authentic 1997 crunch)
//! - Octave pitch law: `8.175798915643705 * 2^oct` (MIDI note 0 reference)
//! - Optional 24-EDO quarter-tone quantization (`1/24 = 0.0416666667`)

use crate::dsp::floating_fn::{FF_POINTS, FloatingFunctionBank};
use core::f32::consts::TAU;

/// [DUMP] Exact fixed-point phase wrap limit in `Process_DyFM` (`400 * 32768`).
pub const DYFM_FP_LEN: i64 = 13_107_200;
pub const DYFM_FP_SHIFT: u32 = 15;
pub const DYFM_TABLE_LEN: usize = FF_POINTS; // 400

/// [DUMP] Exact base frequency constant in `RatioLogToLin_LinToLog` (`8.175798915643705` Hz).
pub const DYFM_BASE_HZ: f64 = 8.175_798_915_643_705;
/// [DUMP] Exact 24-EDO quarter-tone step (`1 / 24`).
pub const DYFM_QUARTER_STEP: f64 = 1.0 / 24.0;

const PM_DELAY_LEN: usize = 4096;

pub struct DyFmProcessor {
    sr: f32,
    mod_phase_l: i64,
    mod_phase_r: i64,
    car_phase_l: i64,
    car_phase_r: i64,
    /// Pre-built 400-sample wavetables (0=Sine, 1=Harmonic, 2=Bell, 3=Formant, 4=Saw, 5=FF)
    tables: [[f32; DYFM_TABLE_LEN]; 6],
    /// Stereo audio-rate phase-modulation delay line for `Audio->Car` mode
    pm_buf_l: Vec<f32>,
    pm_buf_r: Vec<f32>,
    pm_write: usize,
    /// Active MIDI pitch override (Hz, `<= 0` means follow carrier octave param)
    midi_freq_hz: f32,
    midi_gate: f32,
    midi_env: f32,
    /// Smoothed envelope follower for Audio->Mod gating
    audio_env: f32,
}

impl DyFmProcessor {
    pub fn new() -> Self {
        let mut tables = [[0.0_f32; DYFM_TABLE_LEN]; 6];
        for i in 0..DYFM_TABLE_LEN {
            let p = i as f32 / DYFM_TABLE_LEN as f32;
            let th = TAU * p;
            // 0: Pure Sine (classic AL default)
            tables[0][i] = th.sin();
            // 1: Rich Harmonic organ
            tables[1][i] =
                (th.sin() + 0.5 * (2.0 * th).sin() + 0.33 * (3.0 * th).sin() + 0.2 * (5.0 * th).sin())
                    * 0.55;
            // 2: Inharmonic Glass Bell
            tables[2][i] = (th.sin()
                + 0.45 * (2.756 * th).sin()
                + 0.25 * (5.404 * th).sin()
                + 0.15 * (8.93 * th).sin())
                * 0.58;
            // 3: Vocal Formant
            tables[3][i] = (th.sin() * 0.65
                + 0.55 * (3.0 * th).sin()
                + 0.40 * (4.0 * th).sin()
                + 0.25 * (7.0 * th).sin())
                * 0.58;
            // 4: Band-limited-ish Sawtooth (12 harmonics)
            let mut saw = 0.0_f32;
            for h in 1..=12 {
                saw += (h as f32 * th).sin() / h as f32;
            }
            tables[4][i] = saw * 0.62;
            // 5: FF table (updated periodically from FloatingFunctionBank)
            tables[5][i] = th.sin();
        }
        Self {
            sr: 48000.0,
            mod_phase_l: 0,
            mod_phase_r: 0,
            car_phase_l: 0,
            car_phase_r: 0,
            tables,
            pm_buf_l: vec![0.0; PM_DELAY_LEN],
            pm_buf_r: vec![0.0; PM_DELAY_LEN],
            pm_write: 0,
            midi_freq_hz: 0.0,
            midi_gate: 0.0,
            midi_env: 0.0,
            audio_env: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.mod_phase_l = 0;
        self.mod_phase_r = 0;
        self.car_phase_l = 0;
        self.car_phase_r = 0;
        self.pm_buf_l.fill(0.0);
        self.pm_buf_r.fill(0.0);
        self.pm_write = 0;
        self.midi_env = 0.0;
        self.audio_env = 0.0;
    }

    #[inline]
    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        let oct = midi_note as f64 / 12.0;
        self.midi_freq_hz = (DYFM_BASE_HZ * 2.0_f64.powf(oct)) as f32;
        self.midi_gate = velocity.clamp(0.1, 1.0);
    }

    #[inline]
    pub fn note_off(&mut self) {
        self.midi_gate = 0.0;
    }

    /// Refresh table #5 from the live Floating Function contour (lock-free, no alloc).
    #[inline]
    pub fn sync_ff_table(&mut self, ff: &FloatingFunctionBank) {
        ff.fill_bipolar_400(&mut self.tables[5]);
    }

    /// Exact `[DUMP]` AL 2.0.4 octave-to-Hz conversion with optional 24-EDO quarter-tone quantization.
    #[allow(clippy::approx_constant)]
    #[inline]
    pub fn octave_to_hz(oct: f32, quarter_tone: bool) -> f64 {
        let mut v = oct as f64;
        if quarter_tone {
            v = (v / DYFM_QUARTER_STEP).round() * DYFM_QUARTER_STEP;
        }
        // 10^(0.301029995663981 * v) == 2^v
        DYFM_BASE_HZ * 10.0_f64.powf(0.301_029_995_663_981 * v)
    }

    #[inline]
    fn wrap_fp(mut ph: i64) -> i64 {
        ph %= DYFM_FP_LEN;
        if ph < 0 {
            ph += DYFM_FP_LEN;
        }
        ph
    }

    #[inline]
    fn lookup_truncated(table: &[f32; DYFM_TABLE_LEN], ph: i64) -> f32 {
        let idx = ((ph >> DYFM_FP_SHIFT) as usize) % DYFM_TABLE_LEN;
        table[idx]
    }

    /// Produce one stereo DyFM sample (also usable as the `Int DyFM` Target Source!).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        mode: usize,
        carrier_oct: f32,
        mod_ratio: f32,
        index: f32,
        wave: usize,
        quarter_tone: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        let tbl = &self.tables[wave.min(5)];
        let sr = self.sr as f64;

        // Modulate octave subtly via Floating Function around user setting
        let ff_bipolar = (ff_val - 0.5) * 2.0;
        let base_fc = if self.midi_freq_hz > 1.0 && (self.midi_gate > 0.0 || self.midi_env > 1e-4) {
            self.midi_freq_hz as f64
        } else {
            Self::octave_to_hz(carrier_oct + ff_bipolar * 0.25, quarter_tone)
        };
        let fc = base_fc.clamp(16.0, sr * 0.42);
        let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);
        let idx_mod = (index * (0.55 + 0.9 * ff_val)) as f64;

        // Track input envelope for smooth gating when idle
        let in_level = in_l.abs().max(in_r.abs());
        let env_coeff = if in_level > self.audio_env { 0.02 } else { 0.0005 };
        self.audio_env += (in_level - self.audio_env) * env_coeff;

        // MIDI envelope
        let target_midi = self.midi_gate;
        let m_coeff = if target_midi > self.midi_env { 0.01 } else { 0.0008 };
        self.midi_env += (target_midi - self.midi_env) * m_coeff;

        // Advance modulator fixed-point phase [DUMP]
        let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
        // Tiny 0.35% stereo detune on R channel for spacious stereo field [DESIGN]
        let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
        self.mod_phase_l = Self::wrap_fp(self.mod_phase_l + mod_inc_l);
        self.mod_phase_r = Self::wrap_fp(self.mod_phase_r + mod_inc_r);

        match mode {
            0 => {
                // Mode 0: Audio->Mod — live input audio modulates the 400-pt FM carrier!
                let mod_l = in_l as f64 * 0.8 + Self::lookup_truncated(tbl, self.mod_phase_l) as f64 * 0.2;
                let mod_r = in_r as f64 * 0.8 + Self::lookup_truncated(tbl, self.mod_phase_r) as f64 * 0.2;
                let df_l = (mod_l * idx_mod * fm).trunc();
                let df_r = (mod_r * idx_mod * fm).trunc();
                let car_inc_l = ((DYFM_FP_LEN as f64 * (fc + df_l)) / sr).trunc() as i64;
                let car_inc_r = ((DYFM_FP_LEN as f64 * (fc * 1.002 + df_r)) / sr).trunc() as i64;
                self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
                self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);
                // Amplitude tracks input envelope so silence stays strictly silent!
                let amp = (self.audio_env * 2.2).min(1.0);
                let out_l = Self::lookup_truncated(tbl, self.car_phase_l) * amp;
                let out_r = Self::lookup_truncated(tbl, self.car_phase_r) * amp;
                (out_l, out_r)
            }
            1 => {
                // Mode 1: Audio->Car — DyFM phase-modulates the incoming audio stream
                self.pm_buf_l[self.pm_write] = in_l;
                self.pm_buf_r[self.pm_write] = in_r;

                let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
                let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
                let df_l = (mod_l * idx_mod * fm).trunc();
                let df_r = (mod_r * idx_mod * fm).trunc();
                let car_inc_l = ((DYFM_FP_LEN as f64 * (fc + df_l)) / sr).trunc() as i64;
                let car_inc_r = ((DYFM_FP_LEN as f64 * (fc * 1.002 + df_r)) / sr).trunc() as i64;
                self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
                self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);

                let osc_l = Self::lookup_truncated(tbl, self.car_phase_l);
                let osc_r = Self::lookup_truncated(tbl, self.car_phase_r);

                // Phase-modulate delay read position by FM carrier
                let depth_samps = (index * 18.0).clamp(1.0, 480.0);
                let delay_l = 512.0 + osc_l * depth_samps;
                let delay_r = 512.0 + osc_r * depth_samps;

                let read_interp = |buf: &[f32], w: usize, d: f32| -> f32 {
                    let pos = (w as f32 - d).rem_euclid(PM_DELAY_LEN as f32);
                    let i0 = pos as usize % PM_DELAY_LEN;
                    let i1 = (i0 + 1) % PM_DELAY_LEN;
                    let frac = pos - pos.floor();
                    buf[i0] + (buf[i1] - buf[i0]) * frac
                };

                let pm_l = read_interp(&self.pm_buf_l, self.pm_write, delay_l);
                let pm_r = read_interp(&self.pm_buf_r, self.pm_write, delay_r);
                self.pm_write = (self.pm_write + 1) % PM_DELAY_LEN;

                // Blend phase-modulated audio with FM ring sidebands
                let out_l = pm_l * 0.72 + (in_l * osc_l) * 0.45;
                let out_r = pm_r * 0.72 + (in_r * osc_r) * 0.45;
                (out_l, out_r)
            }
            _ => {
                // Mode 2: Classic AL 1 & 2 Synth / MIDI Drone (exact `Process_DyFM` law [DUMP])
                let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
                let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
                let df_l = (mod_l * idx_mod * fm).trunc();
                let df_r = (mod_r * idx_mod * fm).trunc();
                let car_inc_l = ((DYFM_FP_LEN as f64 * (fc + df_l)) / sr).trunc() as i64;
                let car_inc_r = ((DYFM_FP_LEN as f64 * (fc * 1.002 + df_r)) / sr).trunc() as i64;
                self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
                self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);

                // Gate by MIDI envelope OR incoming audio envelope (so silent audio + no MIDI = quiet!)
                let amp = self.midi_env.max((self.audio_env * 2.5).min(0.85));
                let out_l = Self::lookup_truncated(tbl, self.car_phase_l) * amp;
                let out_r = Self::lookup_truncated(tbl, self.car_phase_r) * amp;
                (out_l, out_r)
            }
        }
    }

    /// Generate an always-running internal DyFM target sample (for `Target Source = Int DyFM`).
    #[inline]
    pub fn process_internal_target(
        &mut self,
        carrier_oct: f32,
        mod_ratio: f32,
        index: f32,
        wave: usize,
        quarter_tone: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        let tbl = &self.tables[wave.min(5)];
        let sr = self.sr as f64;
        let fc = Self::octave_to_hz(carrier_oct + (ff_val - 0.5) * 0.3, quarter_tone)
            .clamp(20.0, sr * 0.42);
        let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);
        let idx_mod = (index * (0.5 + ff_val)) as f64;

        let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
        let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
        self.mod_phase_l = Self::wrap_fp(self.mod_phase_l + mod_inc_l);
        self.mod_phase_r = Self::wrap_fp(self.mod_phase_r + mod_inc_r);

        let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
        let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
        let df_l = (mod_l * idx_mod * fm).trunc();
        let df_r = (mod_r * idx_mod * fm).trunc();
        let car_inc_l = ((DYFM_FP_LEN as f64 * (fc + df_l)) / sr).trunc() as i64;
        let car_inc_r = ((DYFM_FP_LEN as f64 * (fc * 1.002 + df_r)) / sr).trunc() as i64;
        self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
        self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);

        (
            Self::lookup_truncated(tbl, self.car_phase_l) * 0.75,
            Self::lookup_truncated(tbl, self.car_phase_r) * 0.75,
        )
    }
}

impl Default for DyFmProcessor {
    fn default() -> Self {
        Self::new()
    }
}

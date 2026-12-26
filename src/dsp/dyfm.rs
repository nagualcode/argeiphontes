//! Dynamic FM Synthesis (`DyFM`) — recovered from AL 1.004 and AL 2.0.4
//! `InitProcess_DyFM` / `Process_DyFM` (`0x0004bf5c`) and `pa_DyFM_Callback` (`0x00993204`) [DUMP],
//! expanded with 8-voice MIDI polyphony, Attack/Release envelopes, Sustain Pedal (CC 64),
//! Pitch Bend, free-running Drone, and `Synth -> FX` routing into all 10 other engines [DESIGN].
//!
//! Preserves exact AL 1/2 constants:
//! - 400-sample wavetables with fixed-point table scale `13,107,200 = 400 * 32768`
//! - Non-interpolated truncated table lookup `table[phase >> 15]` (authentic 1997 crunch)
//! - Octave pitch law: `8.175798915643705 * 2^oct` (MIDI note 0 reference)
//! - Optional 24-EDO quarter-tone quantization (`1/24 = 0.0416666667`)

use crate::dsp::addycyon::{JUST_INTONATION_RATIOS, eval_al5_wave};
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

/// [DESIGN] Fixed 8-voice polyphonic voice pool (zero heap allocation in `process`).
pub const NUM_DYFM_VOICES: usize = 8;

const PM_DELAY_LEN: usize = 4096;

#[derive(Clone, Copy, Default)]
struct DyFmVoice {
    active: bool,
    gate: bool,
    sustained: bool,
    note: u8,
    velocity: f32,
    env: f32,
    mod_phase_l: i64,
    mod_phase_r: i64,
    car_phase_l: i64,
    car_phase_r: i64,
    age: u64,
}

pub struct DyFmProcessor {
    sr: f32,
    /// Shared single-voice phases for Drone / Audio->Mod / Audio->Car / Internal Target
    mod_phase_l: i64,
    mod_phase_r: i64,
    car_phase_l: i64,
    car_phase_r: i64,
    drone_env: f32,
    /// 8-voice polyphonic MIDI bank
    voices: [DyFmVoice; NUM_DYFM_VOICES],
    voice_clock: u64,
    sustain_pedal: bool,
    pitch_bend_ratio: f64,
    last_midi_note: Option<u8>,
    /// Pre-built 400-sample wavetables (0=Sine, 1=Harmonic, 2=Bell, 3=Formant, 4=Saw, 5=FF, 6=SinePulse AL5)
    tables: [[f32; DYFM_TABLE_LEN]; 7],
    /// Stereo audio-rate phase-modulation delay line for `Audio->Car` mode
    pm_buf_l: Vec<f32>,
    pm_buf_r: Vec<f32>,
    pm_write: usize,
    /// Smoothed envelope follower for Audio->Mod / audio-gated Synth mode
    audio_env: f32,
}

impl DyFmProcessor {
    pub fn new() -> Self {
        let mut tables = [[0.0_f32; DYFM_TABLE_LEN]; 7];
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
            // 5: FF table (synced live from FloatingFunctionBank)
            tables[5][i] = th.sin();
            // 6: Exact AL 5 `Jayb` / `Addycyon` `_sinepulsewave` (`0x9b68e`) `[DUMP]`
            tables[6][i] = eval_al5_wave(2, p);
        }
        Self {
            sr: 48000.0,
            mod_phase_l: 0,
            mod_phase_r: 0,
            car_phase_l: 0,
            car_phase_r: 0,
            drone_env: 0.0,
            voices: [DyFmVoice::default(); NUM_DYFM_VOICES],
            voice_clock: 0,
            sustain_pedal: false,
            pitch_bend_ratio: 1.0,
            last_midi_note: None,
            tables,
            pm_buf_l: vec![0.0; PM_DELAY_LEN],
            pm_buf_r: vec![0.0; PM_DELAY_LEN],
            pm_write: 0,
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
        self.drone_env = 0.0;
        self.voices = [DyFmVoice::default(); NUM_DYFM_VOICES];
        self.sustain_pedal = false;
        self.pitch_bend_ratio = 1.0;
        self.last_midi_note = None;
        self.pm_buf_l.fill(0.0);
        self.pm_buf_r.fill(0.0);
        self.pm_write = 0;
        self.audio_env = 0.0;
    }

    #[inline]
    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        self.voice_clock = self.voice_clock.wrapping_add(1);
        self.last_midi_note = Some(midi_note);
        let vel = velocity.clamp(0.08, 1.0);

        // 1. Re-trigger existing voice for the same note if present
        let mut chosen: Option<usize> = None;
        for (i, v) in self.voices.iter().enumerate() {
            if v.active && v.note == midi_note {
                chosen = Some(i);
                break;
            }
        }
        // 2. Otherwise pick first inactive voice
        if chosen.is_none() {
            for (i, v) in self.voices.iter().enumerate() {
                if !v.active {
                    chosen = Some(i);
                    break;
                }
            }
        }
        // 3. Otherwise steal the quietest released voice, or oldest active voice
        let idx = chosen.unwrap_or_else(|| {
            let mut best_idx = 0usize;
            let mut best_score = f64::INFINITY;
            for (i, v) in self.voices.iter().enumerate() {
                let release_bonus = if !v.gate { 0.0 } else { 10.0 };
                let score = release_bonus + v.env as f64 + (v.age as f64) * 1e-12;
                if score < best_score {
                    best_score = score;
                    best_idx = i;
                }
            }
            best_idx
        });

        let v = &mut self.voices[idx];
        let keep_phase = v.active && v.note == midi_note;
        v.active = true;
        v.gate = true;
        v.sustained = false;
        v.note = midi_note;
        v.velocity = vel;
        v.age = self.voice_clock;
        if !keep_phase {
            v.mod_phase_l = 0;
            v.mod_phase_r = 0;
            v.car_phase_l = 0;
            v.car_phase_r = 0;
            // Small floor avoids hard restart pop on stolen voice
            v.env = v.env.min(0.05);
        }
    }

    #[inline]
    pub fn note_off(&mut self, midi_note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == midi_note && v.gate {
                if self.sustain_pedal {
                    v.sustained = true;
                } else {
                    v.gate = false;
                }
            }
        }
    }

    #[inline]
    pub fn all_notes_off(&mut self) {
        self.sustain_pedal = false;
        for v in &mut self.voices {
            v.gate = false;
            v.sustained = false;
        }
    }

    #[inline]
    pub fn set_sustain(&mut self, down: bool) {
        self.sustain_pedal = down;
        if !down {
            for v in &mut self.voices {
                if v.active && v.sustained {
                    v.gate = false;
                    v.sustained = false;
                }
            }
        }
    }

    /// Standard 14-bit MIDI pitch bend (`8192` = center, ±2 semitones).
    #[inline]
    pub fn set_pitch_bend(&mut self, value_14bit: u16) {
        let norm = ((value_14bit as f64) - 8192.0) / 8192.0;
        let semis = (norm * 2.0).clamp(-2.0, 2.0);
        self.pitch_bend_ratio = 2.0_f64.powf(semis / 12.0);
    }

    #[inline]
    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    #[inline]
    pub fn is_sounding(&self, drone: bool) -> bool {
        drone || self.drone_env > 1e-5 || self.voices.iter().any(|v| v.active)
    }

    /// Refresh table #5 from the live Floating Function contour (lock-free, no alloc).
    #[inline]
    pub fn sync_ff_table(&mut self, ff: &FloatingFunctionBank) {
        ff.fill_bipolar_400(&mut self.tables[5]);
    }

    /// Exact `[DUMP]` AL 2.0.4 octave-to-Hz conversion with 3-way tuning:
    /// - `0`: 12-EDO continuous octave law `8.1757989 * 2^oct`
    /// - `1`: 24-EDO quarter-tone quantization (`1/24`)
    /// - `2`: AL 5 Just Intonation (`_calcjustintonationpitch`, `0x9af52`) `[DUMP]`
    #[allow(clippy::approx_constant)]
    #[inline]
    pub fn octave_to_hz_tuned(oct: f32, tuning: usize) -> f64 {
        let v = oct as f64;
        match tuning {
            1 => {
                let q = (v / DYFM_QUARTER_STEP).round() * DYFM_QUARTER_STEP;
                DYFM_BASE_HZ * 10.0_f64.powf(0.301_029_995_663_981 * q)
            }
            2 => {
                // Exact AL 5 5-limit Just Intonation (`_calcjustintonationpitch`) anchored to C octaves
                let semis = (v * 12.0).round() as i32;
                let oct_i = semis.div_euclid(12);
                let deg = semis.rem_euclid(12) as usize;
                let c_oct = DYFM_BASE_HZ * 2.0_f64.powi(oct_i);
                c_oct * JUST_INTONATION_RATIOS[deg]
            }
            _ => DYFM_BASE_HZ * 10.0_f64.powf(0.301_029_995_663_981 * v),
        }
    }

    /// Backwards-compatible wrapper (`quarter_tone = false -> 12-EDO`, `true -> 24-EDO`).
    #[inline]
    pub fn octave_to_hz(oct: f32, quarter_tone: bool) -> f64 {
        Self::octave_to_hz_tuned(oct, if quarter_tone { 1 } else { 0 })
    }

    #[inline]
    fn carrier_freq_fm(fc: f64, fm: f64, mod_val: f64, idx: f64, exp_fm: bool, sr: f64) -> f64 {
        if exp_fm {
            // AL 5 `_DyFMCalcAlt` exponential octave-FM law `[DUMP]`
            let oct_shift = (mod_val * idx * 0.25).clamp(-4.0, 4.0);
            (fc * 2.0_f64.powf(oct_shift)).clamp(-sr * 0.45, sr * 0.45)
        } else {
            // Classic AL 1/2 linear truncated FM law `[DUMP]`
            fc + (mod_val * idx * fm).trunc()
        }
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

    /// Step the 8-voice polyphonic DyFM bank + optional free-running Drone voice.
    /// Used both in `DyFM` (`Synth/MIDI` mode) and in `Synth -> FX` routing into the other 15 engines!
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn render_poly_synth(
        &mut self,
        carrier_oct: f32,
        mod_ratio: f32,
        index: f32,
        wave: usize,
        tuning: usize,
        exp_fm: bool,
        drone: bool,
        attack_ms: f32,
        release_ms: f32,
        ff_val: f32,
    ) -> (f32, f32) {
        let tbl = &self.tables[wave.min(6)];
        let sr = self.sr as f64;
        let ff_bipolar = (ff_val - 0.5) * 2.0;
        let idx_mod = (index * (0.55 + 0.9 * ff_val)) as f64;

        // Smooth linear/exponential Attack & Release increments
        let atk_step = 1.0 / ((attack_ms.max(1.0) * 0.001 * self.sr).max(1.0));
        let rel_coeff = (-5.0 / ((release_ms.max(5.0) * 0.001 * self.sr).max(1.0))).exp();

        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        // 1. Sum all active polyphonic MIDI voices (exact truncated 400-pt fixed-point law [DUMP])
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            if v.gate {
                v.env = (v.env + atk_step).min(1.0);
            } else {
                v.env *= rel_coeff;
                if v.env < 1e-4 {
                    v.env = 0.0;
                    v.active = false;
                    continue;
                }
            }

            let oct = (v.note as f32) / 12.0;
            let fc = (Self::octave_to_hz_tuned(oct, tuning) * self.pitch_bend_ratio)
                .clamp(16.0, sr * 0.42);
            let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);

            let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
            let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
            v.mod_phase_l = Self::wrap_fp(v.mod_phase_l + mod_inc_l);
            v.mod_phase_r = Self::wrap_fp(v.mod_phase_r + mod_inc_r);

            let mod_l = Self::lookup_truncated(tbl, v.mod_phase_l) as f64;
            let mod_r = Self::lookup_truncated(tbl, v.mod_phase_r) as f64;
            let f_car_l = Self::carrier_freq_fm(fc, fm, mod_l, idx_mod, exp_fm, sr);
            let f_car_r = Self::carrier_freq_fm(fc * 1.002, fm, mod_r, idx_mod, exp_fm, sr);

            let car_inc_l = ((DYFM_FP_LEN as f64 * f_car_l) / sr).trunc() as i64;
            let car_inc_r = ((DYFM_FP_LEN as f64 * f_car_r) / sr).trunc() as i64;
            v.car_phase_l = Self::wrap_fp(v.car_phase_l + car_inc_l);
            v.car_phase_r = Self::wrap_fp(v.car_phase_r + car_inc_r);

            let amp = v.env * v.velocity * 0.38;
            sum_l += Self::lookup_truncated(tbl, v.car_phase_l) * amp;
            sum_r += Self::lookup_truncated(tbl, v.car_phase_r) * amp;
        }

        // 2. Smoothly gated free-running classic AL 1/2 Drone voice
        let target_drone = if drone { 0.65_f32 } else { 0.0_f32 };
        let drone_coeff = if drone { 0.002 } else { 0.004 };
        self.drone_env += (target_drone - self.drone_env) * drone_coeff;
        if self.drone_env > 1e-5 {
            let fc = (Self::octave_to_hz_tuned(carrier_oct + ff_bipolar * 0.25, tuning)
                * self.pitch_bend_ratio)
                .clamp(16.0, sr * 0.42);
            let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);
            let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
            let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
            self.mod_phase_l = Self::wrap_fp(self.mod_phase_l + mod_inc_l);
            self.mod_phase_r = Self::wrap_fp(self.mod_phase_r + mod_inc_r);

            let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
            let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
            let f_car_l = Self::carrier_freq_fm(fc, fm, mod_l, idx_mod, exp_fm, sr);
            let f_car_r = Self::carrier_freq_fm(fc * 1.002, fm, mod_r, idx_mod, exp_fm, sr);

            let car_inc_l = ((DYFM_FP_LEN as f64 * f_car_l) / sr).trunc() as i64;
            let car_inc_r = ((DYFM_FP_LEN as f64 * f_car_r) / sr).trunc() as i64;
            self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
            self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);

            sum_l += Self::lookup_truncated(tbl, self.car_phase_l) * self.drone_env;
            sum_r += Self::lookup_truncated(tbl, self.car_phase_r) * self.drone_env;
        } else {
            self.drone_env = 0.0;
        }

        // Gentle soft-saturation keeps 8-note chords rich and cleanly bounded
        (sum_l.tanh(), sum_r.tanh())
    }

    /// Produce one stereo DyFM sample when DyFM is the selected primary processor.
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
        tuning: usize,
        exp_fm: bool,
        drone: bool,
        attack_ms: f32,
        release_ms: f32,
        ff_val: f32,
    ) -> (f32, f32) {
        // Track input envelope for smooth gating when idle
        let in_level = in_l.abs().max(in_r.abs());
        let env_coeff = if in_level > self.audio_env { 0.02 } else { 0.0005 };
        self.audio_env += (in_level - self.audio_env) * env_coeff;

        if mode == 2 {
            // Mode 2: 8-Voice Polyphonic MIDI Synth + Free Drone (+ audio-gated fallback when no MIDI/Drone)
            let (poly_l, poly_r) = self.render_poly_synth(
                carrier_oct,
                mod_ratio,
                index,
                wave,
                tuning,
                exp_fm,
                drone,
                attack_ms,
                release_ms,
                ff_val,
            );

            // If audio enters while no MIDI voices and Drone are active, still trigger classic audio-gated DyFM
            if !self.is_sounding(drone) && self.audio_env > 1e-5 {
                let tbl = &self.tables[wave.min(6)];
                let sr = self.sr as f64;
                let ff_bipolar = (ff_val - 0.5) * 2.0;
                let fc = (Self::octave_to_hz_tuned(carrier_oct + ff_bipolar * 0.25, tuning)
                    * self.pitch_bend_ratio)
                    .clamp(16.0, sr * 0.42);
                let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);
                let idx_mod = (index * (0.55 + 0.9 * ff_val)) as f64;
                let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
                let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
                self.mod_phase_l = Self::wrap_fp(self.mod_phase_l + mod_inc_l);
                self.mod_phase_r = Self::wrap_fp(self.mod_phase_r + mod_inc_r);
                let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
                let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
                let f_car_l = Self::carrier_freq_fm(fc, fm, mod_l, idx_mod, exp_fm, sr);
                let f_car_r = Self::carrier_freq_fm(fc * 1.002, fm, mod_r, idx_mod, exp_fm, sr);
                let car_inc_l = ((DYFM_FP_LEN as f64 * f_car_l) / sr).trunc() as i64;
                let car_inc_r = ((DYFM_FP_LEN as f64 * f_car_r) / sr).trunc() as i64;
                self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
                self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);
                let amp = (self.audio_env * 2.5).min(0.85);
                return (
                    Self::lookup_truncated(tbl, self.car_phase_l) * amp,
                    Self::lookup_truncated(tbl, self.car_phase_r) * amp,
                );
            }
            return (poly_l, poly_r);
        }

        // Audio->Mod (mode 0) and Audio->Car (mode 1)
        let sr = self.sr as f64;
        let ff_bipolar = (ff_val - 0.5) * 2.0;
        let base_oct = if let Some(n) = self.last_midi_note {
            if self.voices.iter().any(|v| v.active) {
                n as f32 / 12.0
            } else {
                carrier_oct + ff_bipolar * 0.25
            }
        } else {
            carrier_oct + ff_bipolar * 0.25
        };
        let fc = (Self::octave_to_hz_tuned(base_oct, tuning) * self.pitch_bend_ratio)
            .clamp(16.0, sr * 0.42);
        let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);
        let idx_mod = (index * (0.55 + 0.9 * ff_val)) as f64;

        let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
        let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
        self.mod_phase_l = Self::wrap_fp(self.mod_phase_l + mod_inc_l);
        self.mod_phase_r = Self::wrap_fp(self.mod_phase_r + mod_inc_r);

        // Also advance polyphonic voices if user plays MIDI chords on top of Audio->Mod/Car
        let (poly_l, poly_r) = if self.is_sounding(drone) {
            self.render_poly_synth(
                carrier_oct,
                mod_ratio,
                index,
                wave,
                tuning,
                exp_fm,
                drone,
                attack_ms,
                release_ms,
                ff_val,
            )
        } else {
            (0.0, 0.0)
        };

        let tbl = &self.tables[wave.min(6)];
        if mode == 0 {
            let mod_l = in_l as f64 * 0.8 + Self::lookup_truncated(tbl, self.mod_phase_l) as f64 * 0.2;
            let mod_r = in_r as f64 * 0.8 + Self::lookup_truncated(tbl, self.mod_phase_r) as f64 * 0.2;
            let f_car_l = Self::carrier_freq_fm(fc, fm, mod_l, idx_mod, exp_fm, sr);
            let f_car_r = Self::carrier_freq_fm(fc * 1.002, fm, mod_r, idx_mod, exp_fm, sr);
            let car_inc_l = ((DYFM_FP_LEN as f64 * f_car_l) / sr).trunc() as i64;
            let car_inc_r = ((DYFM_FP_LEN as f64 * f_car_r) / sr).trunc() as i64;
            self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
            self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);
            let amp = (self.audio_env * 2.2).min(1.0);
            let out_l = (Self::lookup_truncated(tbl, self.car_phase_l) * amp + poly_l).clamp(-1.0, 1.0);
            let out_r = (Self::lookup_truncated(tbl, self.car_phase_r) * amp + poly_r).clamp(-1.0, 1.0);
            (out_l, out_r)
        } else {
            // Mode 1: Audio->Car — DyFM phase-modulates incoming audio
            self.pm_buf_l[self.pm_write] = in_l;
            self.pm_buf_r[self.pm_write] = in_r;

            let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
            let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
            let f_car_l = Self::carrier_freq_fm(fc, fm, mod_l, idx_mod, exp_fm, sr);
            let f_car_r = Self::carrier_freq_fm(fc * 1.002, fm, mod_r, idx_mod, exp_fm, sr);
            let car_inc_l = ((DYFM_FP_LEN as f64 * f_car_l) / sr).trunc() as i64;
            let car_inc_r = ((DYFM_FP_LEN as f64 * f_car_r) / sr).trunc() as i64;
            self.car_phase_l = Self::wrap_fp(self.car_phase_l + car_inc_l);
            self.car_phase_r = Self::wrap_fp(self.car_phase_r + car_inc_r);

            let osc_l = Self::lookup_truncated(tbl, self.car_phase_l);
            let osc_r = Self::lookup_truncated(tbl, self.car_phase_r);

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

            let out_l = (pm_l * 0.72 + (in_l * osc_l) * 0.45 + poly_l * 0.65).clamp(-1.0, 1.0);
            let out_r = (pm_r * 0.72 + (in_r * osc_r) * 0.45 + poly_r * 0.65).clamp(-1.0, 1.0);
            (out_l, out_r)
        }
    }

    /// Generate an always-running internal DyFM target sample (for `Target Source = Int DyFM`).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_internal_target(
        &mut self,
        carrier_oct: f32,
        mod_ratio: f32,
        index: f32,
        wave: usize,
        tuning: usize,
        exp_fm: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        let tbl = &self.tables[wave.min(6)];
        let sr = self.sr as f64;
        let fc = Self::octave_to_hz_tuned(carrier_oct + (ff_val - 0.5) * 0.3, tuning)
            .clamp(20.0, sr * 0.42);
        let fm = (fc * mod_ratio as f64).clamp(4.0, sr * 0.42);
        let idx_mod = (index * (0.5 + ff_val)) as f64;

        let mod_inc_l = ((DYFM_FP_LEN as f64 * fm) / sr).trunc() as i64;
        let mod_inc_r = ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr).trunc() as i64;
        self.mod_phase_l = Self::wrap_fp(self.mod_phase_l + mod_inc_l);
        self.mod_phase_r = Self::wrap_fp(self.mod_phase_r + mod_inc_r);

        let mod_l = Self::lookup_truncated(tbl, self.mod_phase_l) as f64;
        let mod_r = Self::lookup_truncated(tbl, self.mod_phase_r) as f64;
        let f_car_l = Self::carrier_freq_fm(fc, fm, mod_l, idx_mod, exp_fm, sr);
        let f_car_r = Self::carrier_freq_fm(fc * 1.002, fm, mod_r, idx_mod, exp_fm, sr);
        let car_inc_l = ((DYFM_FP_LEN as f64 * f_car_l) / sr).trunc() as i64;
        let car_inc_r = ((DYFM_FP_LEN as f64 * f_car_r) / sr).trunc() as i64;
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

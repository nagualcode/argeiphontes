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
use crate::dsp::fastmath::tanh;
use crate::dsp::floating_fn::{FF_POINTS, FloatingFunctionBank};
use core::f32::consts::TAU;

/// [DUMP] Exact fixed-point phase wrap limit in `Process_DyFM` (`400 * 32768`).
pub const DYFM_FP_LEN: i64 = 13_107_200;
pub const DYFM_FP_SHIFT: u32 = 15;
pub const DYFM_TABLE_LEN: usize = FF_POINTS; // 400

/// [DUMP] Exact base frequency constant in `RatioLogToLin_LinToLog` (`8.175798915643705` Hz).
pub const DYFM_BASE_HZ: f64 = 8.175_798_915_643_705;
/// [DUMP] `10^(0.301029995663981 * oct)` is how AL 2 spells `2^oct`; this is the same
/// exponent for `exp2`, typo-sized shortfall in the 16th digit included.
#[allow(clippy::approx_constant)]
const DYFM_OCTAVE_EXP2: f64 = 0.301_029_995_663_981 * core::f64::consts::LOG2_10;
/// [DUMP] Exact 24-EDO quarter-tone step (`1 / 24`).
pub const DYFM_QUARTER_STEP: f64 = 1.0 / 24.0;

/// [DESIGN] Fixed 8-voice polyphonic voice pool (zero heap allocation in `process`).
pub const NUM_DYFM_VOICES: usize = 8;

const PM_DELAY_LEN: usize = 4096;

/// Block-constant settings for [`DyFmProcessor`].
#[derive(Clone, Copy)]
pub struct DyFmSettings {
    /// `0 = Audio->Mod`, `1 = Audio->Car`, `2 = Synth/MIDI`.
    pub mode: usize,
    pub carrier_oct: f32,
    pub mod_ratio: f32,
    pub index: f32,
    pub wave: usize,
    pub tuning: usize,
    pub exp_fm: bool,
    pub drone: bool,
    pub attack_ms: f32,
    pub release_ms: f32,
}

type Table = [f32; DYFM_TABLE_LEN];

/// A stereo modulator/carrier pair: four fixed-point phases.
#[derive(Clone, Copy, Default)]
struct FmPair {
    mod_l: i64,
    mod_r: i64,
    car_l: i64,
    car_r: i64,
}

impl FmPair {
    /// Fixed-point increments of a modulator at `fm` Hz; the right side runs 0.35% sharp.
    #[inline(always)]
    fn mod_incs(fm: f64, sr: f64) -> (i64, i64) {
        (
            ((DYFM_FP_LEN as f64 * fm) / sr) as i64,
            ((DYFM_FP_LEN as f64 * fm * 1.0035) / sr) as i64,
        )
    }

    #[inline(always)]
    fn modulate(&mut self, tbl: &Table, (inc_l, inc_r): (i64, i64)) -> (f64, f64) {
        self.mod_l = wrap_fp(self.mod_l + inc_l);
        self.mod_r = wrap_fp(self.mod_r + inc_r);
        (
            lookup_truncated(tbl, self.mod_l) as f64,
            lookup_truncated(tbl, self.mod_r) as f64,
        )
    }

    #[inline(always)]
    fn carry(&mut self, tbl: &Table, (fc, fm): (f64, f64), (mod_l, mod_r): (f64, f64), idx: f64, exp_fm: bool, sr: f64) -> (f32, f32) {
        let f_l = carrier_freq_fm(fc, fm, mod_l, idx, exp_fm, sr);
        let f_r = carrier_freq_fm(fc * 1.002, fm, mod_r, idx, exp_fm, sr);
        self.car_l = wrap_fp(self.car_l + ((DYFM_FP_LEN as f64 * f_l) / sr) as i64);
        self.car_r = wrap_fp(self.car_r + ((DYFM_FP_LEN as f64 * f_r) / sr) as i64);
        (lookup_truncated(tbl, self.car_l), lookup_truncated(tbl, self.car_r))
    }
}

#[inline(always)]
fn carrier_freq_fm(fc: f64, fm: f64, mod_val: f64, idx: f64, exp_fm: bool, sr: f64) -> f64 {
    if exp_fm {
        // AL 5 `_DyFMCalcAlt` exponential octave-FM law `[DUMP]`
        let oct_shift = (mod_val * idx * 0.25).clamp(-4.0, 4.0);
        (fc * oct_shift.exp2()).clamp(-sr * 0.45, sr * 0.45)
    } else {
        // Classic AL 1/2 linear truncated FM law `[DUMP]` (`as i64` truncates toward zero)
        fc + (mod_val * idx * fm) as i64 as f64
    }
}

/// Phase into `[0, DYFM_FP_LEN)`. One lap either way covers nearly every step; only a deep
/// FM index needs the division.
#[inline(always)]
fn wrap_fp(ph: i64) -> i64 {
    if (0..DYFM_FP_LEN).contains(&ph) {
        return ph;
    }
    let near = if ph < 0 { ph + DYFM_FP_LEN } else { ph - DYFM_FP_LEN };
    if (0..DYFM_FP_LEN).contains(&near) {
        near
    } else {
        ph.rem_euclid(DYFM_FP_LEN)
    }
}

/// [DUMP] `table[phase >> 15]`, truncated, never interpolated.
#[inline(always)]
fn lookup_truncated(table: &Table, ph: i64) -> f32 {
    table[((ph >> DYFM_FP_SHIFT) as usize).min(DYFM_TABLE_LEN - 1)]
}

/// Carrier and modulator frequency for a pitch in octaves above MIDI note 0.
#[inline(always)]
fn fm_freqs(oct: f32, tuning: usize, bend: f64, ratio: f32, floor_hz: f64, sr: f64) -> (f64, f64) {
    let fc = (DyFmProcessor::octave_to_hz_tuned(oct, tuning) * bend).clamp(floor_hz, sr * 0.42);
    (fc, (fc * ratio as f64).clamp(4.0, sr * 0.42))
}

#[derive(Clone, Copy, Default)]
struct DyFmVoice {
    active: bool,
    gate: bool,
    sustained: bool,
    note: u8,
    velocity: f32,
    env: f32,
    osc: FmPair,
    age: u64,
}

pub struct DyFmProcessor {
    sr: f32,
    /// Single voice for Audio->Mod / Audio->Car / audio-gated synth / Internal Target
    solo: FmPair,
    drone: FmPair,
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
            solo: FmPair::default(),
            drone: FmPair::default(),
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
        self.solo = FmPair::default();
        self.drone = FmPair::default();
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

    /// Stop every voice at once, keeping pedal and wheel where they are.
    pub fn reset_voices(&mut self) {
        self.voices = [DyFmVoice::default(); NUM_DYFM_VOICES];
        self.last_midi_note = None;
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
        // A voice taken over from another note keeps its phases and level, so the pitch
        // changes hands without a click; only a resting voice starts from zero.
        if !v.active {
            v.osc = FmPair::default();
            v.env = 0.0;
        }
        v.active = true;
        v.gate = true;
        v.sustained = false;
        v.note = midi_note;
        v.velocity = vel;
        v.age = self.voice_clock;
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
    #[inline]
    pub fn octave_to_hz_tuned(oct: f32, tuning: usize) -> f64 {
        let v = oct as f64;
        match tuning {
            1 => {
                let q = (v / DYFM_QUARTER_STEP).round() * DYFM_QUARTER_STEP;
                DYFM_BASE_HZ * (DYFM_OCTAVE_EXP2 * q).exp2()
            }
            2 => {
                // Exact AL 5 5-limit Just Intonation (`_calcjustintonationpitch`) anchored to C octaves
                let semis = (v * 12.0).round() as i32;
                let oct_i = semis.div_euclid(12);
                let deg = semis.rem_euclid(12) as usize;
                let c_oct = DYFM_BASE_HZ * 2.0_f64.powi(oct_i);
                c_oct * JUST_INTONATION_RATIOS[deg]
            }
            _ => DYFM_BASE_HZ * (DYFM_OCTAVE_EXP2 * v).exp2(),
        }
    }

    /// Backwards-compatible wrapper (`quarter_tone = false -> 12-EDO`, `true -> 24-EDO`).
    #[inline]
    pub fn octave_to_hz(oct: f32, quarter_tone: bool) -> f64 {
        Self::octave_to_hz_tuned(oct, if quarter_tone { 1 } else { 0 })
    }

    /// Render the 8-voice polyphonic bank plus the optional free-running Drone.
    /// Used both in `DyFM` (`Synth/MIDI` mode) and in `Synth -> FX` routing into the other 15 engines!
    pub fn render_poly(&mut self, (out_l, out_r): (&mut [f32], &mut [f32]), ff: &[f32], s: &DyFmSettings) {
        let n = ff.len();
        let (out_l, out_r) = (&mut out_l[..n], &mut out_r[..n]);
        out_l.fill(0.0);
        out_r.fill(0.0);
        let tbl = &self.tables[s.wave.min(6)];
        let sr = self.sr as f64;

        // Smooth linear/exponential Attack & Release increments
        let atk_step = 1.0 / ((s.attack_ms.max(1.0) * 0.001 * self.sr).max(1.0));
        let rel_coeff = (-5.0 / ((s.release_ms.max(5.0) * 0.001 * self.sr).max(1.0))).exp();

        // 1. Sum all active polyphonic MIDI voices (exact truncated 400-pt fixed-point law [DUMP])
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let freqs = fm_freqs(v.note as f32 / 12.0, s.tuning, self.pitch_bend_ratio, s.mod_ratio, 16.0, sr);
            let incs = FmPair::mod_incs(freqs.1, sr);
            let mut osc = v.osc;
            for ((l, r), &ff) in out_l.iter_mut().zip(out_r.iter_mut()).zip(ff) {
                if v.gate {
                    v.env = (v.env + atk_step).min(1.0);
                } else {
                    v.env *= rel_coeff;
                    if v.env < 1e-4 {
                        v.env = 0.0;
                        v.active = false;
                        break;
                    }
                }
                let idx = (s.index * (0.55 + 0.9 * ff)) as f64;
                let m = osc.modulate(tbl, incs);
                let (cl, cr) = osc.carry(tbl, freqs, m, idx, s.exp_fm, sr);
                let amp = v.env * v.velocity * 0.38;
                *l += cl * amp;
                *r += cr * amp;
            }
            v.osc = osc;
        }

        // 2. Smoothly gated free-running classic AL 1/2 Drone voice
        if s.drone || self.drone_env > 1e-5 {
            let target = if s.drone { 0.65_f32 } else { 0.0_f32 };
            let coeff = if s.drone { 0.002 } else { 0.004 };
            for ((l, r), &ff) in out_l.iter_mut().zip(out_r.iter_mut()).zip(ff) {
                self.drone_env += (target - self.drone_env) * coeff;
                if self.drone_env <= 1e-5 {
                    self.drone_env = 0.0;
                    continue;
                }
                let idx = (s.index * (0.55 + 0.9 * ff)) as f64;
                let oct = s.carrier_oct + (ff - 0.5) * 2.0 * 0.25;
                let freqs = fm_freqs(oct, s.tuning, self.pitch_bend_ratio, s.mod_ratio, 16.0, sr);
                let m = self.drone.modulate(tbl, FmPair::mod_incs(freqs.1, sr));
                let (cl, cr) = self.drone.carry(tbl, freqs, m, idx, s.exp_fm, sr);
                *l += cl * self.drone_env;
                *r += cr * self.drone_env;
            }
        } else {
            self.drone_env = 0.0;
        }

        // Gentle soft-saturation keeps 8-note chords rich and cleanly bounded
        for (l, r) in out_l.iter_mut().zip(out_r) {
            *l = tanh(*l);
            *r = tanh(*r);
        }
    }

    /// Stereo block of DyFM as the selected primary processor.
    pub fn process_block(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        ff: &[f32],
        s: &DyFmSettings,
    ) {
        let n = in_l.len();
        let (in_r, out_l, out_r, ff) = (&in_r[..n], &mut out_l[..n], &mut out_r[..n], &ff[..n]);
        let sounding = self.is_sounding(s.drone);
        if sounding {
            self.render_poly((out_l, out_r), ff, s);
        } else {
            out_l.fill(0.0);
            out_r.fill(0.0);
        }

        let sr = self.sr as f64;
        let bend = self.pitch_bend_ratio;
        // A held key takes over the carrier pitch from the knob and the Floating Function
        let key_oct = match self.last_midi_note {
            Some(note) if s.mode != 2 && self.voices.iter().any(|v| v.active) => Some(note as f32 / 12.0),
            _ => None,
        };
        let key_freqs = key_oct.map(|oct| fm_freqs(oct, s.tuning, bend, s.mod_ratio, 16.0, sr));
        let depth_samps = (s.index * 18.0).clamp(1.0, 480.0);
        let tbl = &self.tables[s.wave.min(6)];

        for i in 0..n {
            // Track input envelope for smooth gating when idle
            let in_level = in_l[i].abs().max(in_r[i].abs());
            let env_coeff = if in_level > self.audio_env { 0.02 } else { 0.0005 };
            self.audio_env += (in_level - self.audio_env) * env_coeff;

            // Synth/MIDI: with no key and no Drone, incoming audio still gates the classic DyFM
            if s.mode == 2 && (sounding || self.audio_env <= 1e-5) {
                continue;
            }

            let freqs = key_freqs.unwrap_or_else(|| {
                let oct = s.carrier_oct + (ff[i] - 0.5) * 2.0 * 0.25;
                fm_freqs(oct, s.tuning, bend, s.mod_ratio, 16.0, sr)
            });
            let idx = (s.index * (0.55 + 0.9 * ff[i])) as f64;
            let m = self.solo.modulate(tbl, FmPair::mod_incs(freqs.1, sr));
            match s.mode {
                0 => {
                    let m = (in_l[i] as f64 * 0.8 + m.0 * 0.2, in_r[i] as f64 * 0.8 + m.1 * 0.2);
                    let (cl, cr) = self.solo.carry(tbl, freqs, m, idx, s.exp_fm, sr);
                    let amp = (self.audio_env * 2.2).min(1.0);
                    out_l[i] = (cl * amp + out_l[i]).clamp(-1.0, 1.0);
                    out_r[i] = (cr * amp + out_r[i]).clamp(-1.0, 1.0);
                }
                1 => {
                    // Audio->Car: DyFM phase-modulates the incoming audio
                    let w = self.pm_write;
                    self.pm_buf_l[w] = in_l[i];
                    self.pm_buf_r[w] = in_r[i];
                    let (osc_l, osc_r) = self.solo.carry(tbl, freqs, m, idx, s.exp_fm, sr);
                    let read = |buf: &[f32], osc: f32| {
                        let pos = w as f32 - (512.0 + osc * depth_samps);
                        let pos = if pos < 0.0 { pos + PM_DELAY_LEN as f32 } else { pos };
                        let i0 = pos as usize % PM_DELAY_LEN;
                        let i1 = (i0 + 1) % PM_DELAY_LEN;
                        buf[i0] + (buf[i1] - buf[i0]) * (pos - (pos as usize) as f32)
                    };
                    let pm_l = read(&self.pm_buf_l, osc_l);
                    let pm_r = read(&self.pm_buf_r, osc_r);
                    self.pm_write = (w + 1) % PM_DELAY_LEN;
                    out_l[i] = (pm_l * 0.72 + (in_l[i] * osc_l) * 0.45 + out_l[i] * 0.65).clamp(-1.0, 1.0);
                    out_r[i] = (pm_r * 0.72 + (in_r[i] * osc_r) * 0.45 + out_r[i] * 0.65).clamp(-1.0, 1.0);
                }
                _ => {
                    let (cl, cr) = self.solo.carry(tbl, freqs, m, idx, s.exp_fm, sr);
                    let amp = (self.audio_env * 2.5).min(0.85);
                    out_l[i] = cl * amp;
                    out_r[i] = cr * amp;
                }
            }
        }
    }

    /// Always-running internal DyFM voice (for `Target Source = Int DyFM`).
    pub fn render_target(&mut self, (out_l, out_r): (&mut [f32], &mut [f32]), ff: &[f32], s: &DyFmSettings) {
        let tbl = &self.tables[s.wave.min(6)];
        let sr = self.sr as f64;
        for ((l, r), &ff) in out_l.iter_mut().zip(out_r).zip(ff) {
            let freqs = fm_freqs(s.carrier_oct + (ff - 0.5) * 0.3, s.tuning, 1.0, s.mod_ratio, 20.0, sr);
            let idx = (s.index * (0.5 + ff)) as f64;
            let m = self.solo.modulate(tbl, FmPair::mod_incs(freqs.1, sr));
            let (cl, cr) = self.solo.carry(tbl, freqs, m, idx, s.exp_fm, sr);
            *l = cl * 0.75;
            *r = cr * 0.75;
        }
    }
}

impl Default for DyFmProcessor {
    fn default() -> Self {
        Self::new()
    }
}

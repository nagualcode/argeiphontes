//! Unified real-time DSP engine and lock-free UI telemetry for Argeïphontes Lyre.
//!
//! Connects all 11 recovered classic Mac OS engines (AL 1.004 + AL 2.0.4) to a
//! pre-allocated 2-second stereo circular memory, 5 built-in Target sources,
//! lock-free Floating Function (`ff`), I Ching deterministic RNG seeding,
//! sleep-on-silence, NaN/Inf sanitization, and instant Panic silencing.

pub mod addycyon;
pub mod caelique;
pub mod ccc;
pub mod distorquere;
pub mod dr;
pub mod dsv;
pub mod dyfm;
pub mod er;
pub mod fastmath;
pub mod fft;
pub mod floating_fn;
pub mod iching;
pub mod lq;
pub mod md;
pub mod odranoel;
pub mod rng;
pub mod rpy;
pub mod tdc;
pub mod tde;
pub mod tdm;
pub mod vk;
pub mod windows;

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use truce::prelude::*;

use crate::dsp::addycyon::{AddycyonProcessor, AddycyonSettings};
use crate::dsp::caelique::{CaeliqueProcessor, CaeliqueSettings};
use crate::dsp::ccc::CccProcessor;
use crate::dsp::distorquere::DistorquereProcessor;
use crate::dsp::dr::DrProcessor;
use crate::dsp::dsv::{ChamberlinSvf, DsvProcessor, DsvSettings};
use crate::dsp::dyfm::{DyFmProcessor, DyFmSettings};
use crate::dsp::er::ErProcessor;
use crate::dsp::floating_fn::{FfMode, FloatingFunctionBank, sample_knots};
use crate::dsp::iching::hexagram_seed;
use crate::dsp::lq::LqProcessor;
use crate::dsp::md::MdProcessor;
use crate::dsp::odranoel::{OdranoelProcessor, OdranoelSettings};
use crate::dsp::rng::KatunRng;
use crate::dsp::rpy::RpyProcessor;
use crate::dsp::tdc::TdcProcessor;
use crate::dsp::tde::TdeProcessor;
use crate::dsp::tdm::TdmProcessor;
use crate::dsp::vk::VkProcessor;
use crate::dsp::windows::WindowType;
use crate::params::ArgeiphontesParams;

/// 2.0 seconds @ 192 kHz stereo circular memory (pre-allocated once in `new()`).
const MAX_HIST_LEN: usize = 384_000;
/// Longest run of samples the engines see at once: parameters, the Floating Function
/// contour and filter constants are read once per slice instead of once per sample.
pub const SLICE: usize = 64;
pub const SCOPE_POINTS: usize = 128;
/// AL 5's `AudioNoise`, 2009.
const NOISE_SEED: u64 = 0x2009_0507;

/// Lock-free telemetry and shared Floating Function contour between DSP and GUI.
pub struct UiTelemetry {
    pub ff: FloatingFunctionBank,
    pub scope: [AtomicU32; SCOPE_POINTS],
    pub in_peak: AtomicU32,
    pub out_peak: AtomicU32,
    pub ff_phase: AtomicU32,
    pub active_lq_op: AtomicUsize,
    pub active_voices: AtomicUsize,
    pub sleeping: AtomicBool,
    pub sample_counter: AtomicU32,
}

impl UiTelemetry {
    pub fn new() -> Self {
        Self {
            ff: FloatingFunctionBank::new(),
            scope: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            in_peak: AtomicU32::new(0.0_f32.to_bits()),
            out_peak: AtomicU32::new(0.0_f32.to_bits()),
            ff_phase: AtomicU32::new(0.0_f32.to_bits()),
            active_lq_op: AtomicUsize::new(0),
            active_voices: AtomicUsize::new(0),
            sleeping: AtomicBool::new(false),
            sample_counter: AtomicU32::new(0),
        }
    }

    #[inline]
    pub fn read_scope(&self, idx: usize) -> f32 {
        f32::from_bits(self.scope[idx.min(SCOPE_POINTS - 1)].load(Ordering::Relaxed))
    }

    #[inline]
    pub fn read_in_peak(&self) -> f32 {
        f32::from_bits(self.in_peak.load(Ordering::Relaxed))
    }

    #[inline]
    pub fn read_out_peak(&self) -> f32 {
        f32::from_bits(self.out_peak.load(Ordering::Relaxed))
    }

    #[inline]
    pub fn read_ff_phase(&self) -> f32 {
        f32::from_bits(self.ff_phase.load(Ordering::Relaxed))
    }
}

impl Default for UiTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn sanitize(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-16.0, 16.0)
    } else {
        0.0
    }
}

#[inline]
fn safety_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    // Soft knee above 1.25, absolute ceiling strictly below 2.5
    let ax = x.abs();
    if ax <= 1.25 {
        x
    } else {
        x.signum() * (1.25 + 1.15 * ((ax - 1.25) / 1.15).tanh())
    }
}

pub struct ArgeiphontesEngine {
    sr: f32,
    hist_l: Vec<f32>,
    hist_r: Vec<f32>,
    hist_write: usize,
    hist_len: usize,
    hist_filled: usize,
    rev_read: usize,
    frozen_read: usize,
    /// Shared Floating Function LFO phase `[0, 1)`
    ff_phase: f32,
    /// Deterministic PRNG seeded by I Ching hexagram
    rng: KatunRng,
    last_hexagram: i64,
    last_processor: i64,
    was_panic: bool,
    midi_panic_latch: bool,
    silence_samples: usize,
    sleeping: bool,
    total_samples: u32,
    // All 16 classic DSP engines (AL 1–5)
    dyfm: DyFmProcessor,
    target_dyfm: DyFmProcessor,
    noise_svf_l: ChamberlinSvf,
    noise_svf_r: ChamberlinSvf,
    noise_env: f32,
    /// The Tuned Noise target throws its own dice, so it never disturbs an engine's.
    noise_rng: KatunRng,
    tde: TdeProcessor,
    tdm: TdmProcessor,
    md: MdProcessor,
    vk: VkProcessor,
    er: ErProcessor,
    dr: DrProcessor,
    ccc: CccProcessor,
    rpy: RpyProcessor,
    tdc: TdcProcessor,
    lq: LqProcessor,
    dsv: DsvProcessor,
    addycyon: AddycyonProcessor,
    odranoel: OdranoelProcessor,
    caelique: CaeliqueProcessor,
    distorquere: DistorquereProcessor,
    // Internal fallback Floating Function when called without UI telemetry (e.g. unit tests)
    local_ff: FloatingFunctionBank,
}

impl ArgeiphontesEngine {
    pub fn new() -> Self {
        let sr = 48000.0_f32;
        let hist_len = ((sr * 2.0) as usize).clamp(16384, MAX_HIST_LEN);
        Self {
            sr,
            hist_l: vec![0.0; MAX_HIST_LEN],
            hist_r: vec![0.0; MAX_HIST_LEN],
            hist_write: 0,
            hist_len,
            hist_filled: 0,
            rev_read: 0,
            frozen_read: 0,
            ff_phase: 0.0,
            rng: KatunRng::new(hexagram_seed(1)),
            last_hexagram: 1,
            last_processor: -1,
            was_panic: false,
            midi_panic_latch: false,
            silence_samples: 0,
            sleeping: false,
            total_samples: 0,
            dyfm: DyFmProcessor::new(),
            target_dyfm: DyFmProcessor::new(),
            noise_svf_l: ChamberlinSvf::default(),
            noise_svf_r: ChamberlinSvf::default(),
            noise_env: 0.0,
            noise_rng: KatunRng::new(NOISE_SEED),
            tde: TdeProcessor::new(),
            tdm: TdmProcessor::new(),
            md: MdProcessor::new(),
            vk: VkProcessor::new(),
            er: ErProcessor::new(),
            dr: DrProcessor::new(),
            ccc: CccProcessor::new(),
            rpy: RpyProcessor::new(),
            tdc: TdcProcessor::new(),
            lq: LqProcessor::new(),
            dsv: DsvProcessor::new(),
            addycyon: AddycyonProcessor::new(),
            odranoel: OdranoelProcessor::new(),
            caelique: CaeliqueProcessor::new(),
            distorquere: DistorquereProcessor::new(),
            local_ff: FloatingFunctionBank::new(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(8000.0, 192_000.0);
        self.hist_len = ((self.sr * 2.0) as usize).clamp(16384, MAX_HIST_LEN);
        self.dyfm.set_sample_rate(self.sr);
        self.target_dyfm.set_sample_rate(self.sr);
        self.tde.set_sample_rate(self.sr);
        self.md.set_sample_rate(self.sr);
        self.er.set_sample_rate(self.sr);
        self.dr.set_sample_rate(self.sr);
        self.rpy.set_sample_rate(self.sr);
        self.tdc.set_sample_rate(self.sr);
        self.lq.set_sample_rate(self.sr);
        self.dsv.set_sample_rate(self.sr);
        self.addycyon.set_sample_rate(self.sr);
        self.odranoel.set_sample_rate(self.sr);
        self.caelique.set_sample_rate(self.sr);
        self.distorquere.set_sample_rate(self.sr);
    }

    pub fn reset(&mut self) {
        self.hist_l.fill(0.0);
        self.hist_r.fill(0.0);
        self.hist_write = 0;
        self.hist_filled = 0;
        self.rev_read = 0;
        self.frozen_read = 0;
        self.ff_phase = 0.0;
        self.silence_samples = 0;
        self.sleeping = false;
        self.midi_panic_latch = false;
        self.dyfm.reset();
        self.target_dyfm.reset();
        self.noise_svf_l.reset();
        self.noise_svf_r.reset();
        self.noise_env = 0.0;
        self.tde.reset();
        self.tdm.reset();
        self.md.reset();
        self.vk.reset();
        self.er.reset();
        self.dr.reset();
        self.ccc.reset();
        self.rpy.reset();
        self.tdc.reset();
        self.lq.reset();
        self.dsv.reset();
        self.addycyon.reset();
        self.odranoel.reset();
        self.caelique.reset();
        self.distorquere.reset();
    }

    #[inline]
    pub fn is_sleeping(&self) -> bool {
        self.sleeping
    }

    #[inline]
    pub fn handle_note_on(&mut self, note: u8, velocity: f32, params: &ArgeiphontesParams) {
        self.sleeping = false;
        self.silence_samples = 0;
        self.midi_panic_latch = false;
        let proc_idx = params.processor.value();
        let synth_feed = params.synth_feed.value();
        if proc_idx == 10 && !synth_feed {
            // Classic AL 2.0.4 `handleLQplayingkey`: MIDI keys trigger the 21 LQ operators
            self.lq.trigger_midi_key(note);
        } else {
            // 8-voice polyphonic DyFM synthesizer (plays solo on DyFM or through engines 1..=15!)
            self.dyfm.note_on(note, velocity);
        }
    }

    #[inline]
    pub fn handle_note_off(&mut self, note: u8) {
        self.dyfm.note_off(note);
        self.lq.release_midi_key();
    }

    #[inline]
    pub fn handle_sustain(&mut self, down: bool) {
        self.dyfm.set_sustain(down);
    }

    #[inline]
    pub fn handle_pitch_bend(&mut self, value_14bit: u16) {
        self.dyfm.set_pitch_bend(value_14bit);
    }

    #[inline]
    pub fn handle_all_notes_off(&mut self) {
        self.dyfm.all_notes_off();
        self.lq.release_midi_key();
    }

    #[inline]
    pub fn trigger_midi_panic(&mut self) {
        self.reset();
        self.midi_panic_latch = true;
    }

    #[inline]
    pub fn active_voice_count(&self) -> usize {
        self.dyfm.active_voice_count()
    }

    /// Process a stereo block of audio with ZERO heap allocations, ZERO locks, ZERO I/O.
    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        params: &ArgeiphontesParams,
        telemetry: Option<&UiTelemetry>,
    ) {
        let n = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        if n == 0 {
            return;
        }

        // Instant Panic silencing (UI button / DAW param / MIDI CC 120)
        let panic_on = params.panic.value() || self.midi_panic_latch;
        if panic_on {
            if !self.was_panic {
                self.reset();
                self.was_panic = true;
            }
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            if let Some(t) = telemetry {
                t.in_peak.store(0.0_f32.to_bits(), Ordering::Relaxed);
                t.out_peak.store(0.0_f32.to_bits(), Ordering::Relaxed);
                t.active_voices.store(0, Ordering::Relaxed);
            }
            return;
        }
        self.was_panic = false;

        // Reseed deterministic RNG whenever the user casts a new I Ching hexagram
        let hex = params.iching_hex.value();
        if hex != self.last_hexagram {
            self.last_hexagram = hex;
            self.rng.reseed(hexagram_seed(hex));
        }

        let proc_idx = params.processor.value().clamp(0, 15);
        if proc_idx != self.last_processor {
            self.last_processor = proc_idx;
            // Gently clear per-engine grain/delay rings on processor change to prevent stale bleed
            self.tde.reset();
            self.er.reset();
            self.dr.reset();
            self.ccc.reset();
            self.tdc.reset();
            self.lq.reset();
            self.dsv.reset();
            self.addycyon.reset();
            self.odranoel.reset();
            self.caelique.reset();
            self.distorquere.reset();
        }

        let synth_feed = params.synth_feed.value();
        let dyfm_drone = params.dyfm_drone.value();
        let dyfm_sounding = self.dyfm.is_sounding(dyfm_drone);
        let feed_synth_into_fx = proc_idx != 0 && (synth_feed || (proc_idx != 10 && dyfm_sounding));

        // Check input energy for sleep-on-silence (never sleep while DyFM MIDI voices or Drone sound!)
        let freeze = params.freeze.value();
        let mut in_peak = 0.0_f32;
        for i in 0..n {
            let sl = sanitize(in_l[i]).abs();
            let sr_s = sanitize(in_r[i]).abs();
            let p = sl.max(sr_s);
            if p > in_peak {
                in_peak = p;
            }
        }

        let can_sleep = !freeze && !dyfm_sounding && in_peak < 1e-7 && proc_idx != 0;
        if in_peak > 1e-7 || dyfm_sounding {
            self.sleeping = false;
            self.silence_samples = 0;
        } else if self.sleeping && can_sleep {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            if let Some(t) = telemetry {
                t.sleeping.store(true, Ordering::Relaxed);
                t.in_peak.store(0.0_f32.to_bits(), Ordering::Relaxed);
                t.out_peak.store(0.0_f32.to_bits(), Ordering::Relaxed);
                t.active_voices.store(0, Ordering::Relaxed);
            }
            return;
        }

        let mut out_peak = 0.0_f32;
        let mut pos = 0;
        while pos < n {
            let end = (pos + SLICE).min(n);
            let pk = self.process_slice(
                (&in_l[pos..end], &in_r[pos..end]),
                (&mut out_l[pos..end], &mut out_r[pos..end]),
                params,
                telemetry.map(|t| &t.ff),
                proc_idx,
                feed_synth_into_fx,
            );
            out_peak = out_peak.max(pk);
            pos = end;
        }

        self.total_samples = self.total_samples.wrapping_add(n as u32);

        // Update sleep state when both input and output are silent for > 0.6s
        if can_sleep && out_peak < 1e-7 {
            self.silence_samples = self.silence_samples.saturating_add(n);
            if self.silence_samples > (self.sr * 0.6) as usize {
                self.sleeping = true;
            }
        } else {
            self.silence_samples = 0;
            self.sleeping = false;
        }

        // Lock-free telemetry update for GUI scope and numeric stream
        if let Some(t) = telemetry {
            t.in_peak.store(in_peak.to_bits(), Ordering::Relaxed);
            t.out_peak.store(out_peak.to_bits(), Ordering::Relaxed);
            t.ff_phase.store(self.ff_phase.to_bits(), Ordering::Relaxed);
            t.active_lq_op
                .store(self.lq.last_operator, Ordering::Relaxed);
            t.active_voices
                .store(self.dyfm.active_voice_count(), Ordering::Relaxed);
            t.sleeping.store(self.sleeping, Ordering::Relaxed);
            t.sample_counter
                .store(self.total_samples, Ordering::Relaxed);
            let step = (n / SCOPE_POINTS).max(1);
            for (k, slot) in t.scope.iter().enumerate() {
                let idx = (k * step).min(n - 1);
                let mono = 0.5 * (out_l[idx] + out_r[idx]);
                slot.store(mono.to_bits(), Ordering::Relaxed);
            }
        }
    }

    /// At most [`SLICE`] samples through routing, one engine and the output stage.
    /// Returns the output peak.
    fn process_slice(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        params: &ArgeiphontesParams,
        ff_bank: Option<&FloatingFunctionBank>,
        proc_idx: i64,
        feed_synth_into_fx: bool,
    ) -> f32 {
        let n = in_l.len();
        let sr = self.sr;
        let hist_len = self.hist_len;
        let ff_bank = ff_bank.unwrap_or(&self.local_ff);

        // Floating Function contour over this slice
        let knots = ff_bank.snapshot();
        let ff_inc = params.ff_rate_hz.value() / sr;
        let mut ff_buf = [0.0_f32; SLICE];
        for v in &mut ff_buf[..n] {
            let ph = self.ff_phase + ff_inc;
            self.ff_phase = if ph >= 1.0 { ph - 1.0 } else { ph };
            *v = sample_knots(&knots, self.ff_phase);
        }
        let ff = &ff_buf[..n];

        let dyfm = DyFmSettings {
            mode: params.dyfm_mode.value().clamp(0, 2) as usize,
            carrier_oct: params.dyfm_carrier_oct.value(),
            mod_ratio: params.dyfm_mod_ratio.value(),
            index: params.dyfm_index.value(),
            wave: params.dyfm_wave.value().clamp(0, 6) as usize,
            tuning: params.dyfm_tuning.value().clamp(0, 2) as usize,
            exp_fm: params.dyfm_exp.value(),
            drone: params.dyfm_drone.value(),
            attack_ms: params.dyfm_attack_ms.value(),
            release_ms: params.dyfm_release_ms.value(),
        };
        let target_src = params.target_source.value().clamp(0, 5);
        let needs_target = matches!(proc_idx, 2 | 3 | 4 | 7 | 8);
        if dyfm.wave == 5 {
            // Sync the drawn contour into DyFM's wavetable where something will play it
            if proc_idx == 0 || feed_synth_into_fx {
                self.dyfm.sync_ff_table(ff_bank);
            }
            if needs_target && target_src == 4 {
                self.target_dyfm.sync_ff_table(ff_bank);
            }
        }

        // External track audio + optional 8-voice polyphonic DyFM synth feed into engines 1..=15!
        let (mut dry_l, mut dry_r) = ([0.0_f32; SLICE], [0.0_f32; SLICE]);
        for i in 0..n {
            dry_l[i] = sanitize(in_l[i]);
            dry_r[i] = sanitize(in_r[i]);
        }
        if feed_synth_into_fx {
            let (mut syn_l, mut syn_r) = ([0.0_f32; SLICE], [0.0_f32; SLICE]);
            self.dyfm.render_poly((&mut syn_l, &mut syn_r), ff, &dyfm);
            for i in 0..n {
                dry_l[i] = (dry_l[i] + syn_l[i]).clamp(-1.5, 1.5);
                dry_r[i] = (dry_r[i] + syn_r[i]).clamp(-1.5, 1.5);
            }
        }

        // Where the circular memory's write head stands before this slice, and how far it moves
        let head = self.hist_write;
        let filled = self.hist_filled;
        let step = usize::from(!params.freeze.value());
        let head_at = |i: usize| (head + step * (i + 1)) % hist_len;
        let filled_at = |i: usize| (filled + step * (i + 1)).min(hist_len);

        // Record into the 2-second memory (unless frozen) and fetch the secondary Target
        // stream when a dual-stream processor needs it
        let delay_samps =
            ((params.target_delay_ms.value() * 0.001 * sr) as usize).clamp(32, hist_len - 32);
        let (mut tgt_l, mut tgt_r) = (dry_l, dry_r);
        for i in 0..n {
            if step == 1 {
                self.hist_l[self.hist_write] = dry_l[i];
                self.hist_r[self.hist_write] = dry_r[i];
                self.hist_write = head_at(i);
                self.hist_filled = filled_at(i);
            }
            if !needs_target || target_src > 3 {
                continue;
            }
            let filled = self.hist_filled.max(1);
            let short = |want: usize| if filled > want { want } else { (filled / 2).max(1) };
            let back = match target_src {
                0 => short(delay_samps),
                1 => {
                    let span = filled.min(hist_len);
                    let back = (self.rev_read % span) + 1;
                    self.rev_read = (self.rev_read + 1) % span;
                    back
                }
                2 => {
                    let loop_len = delay_samps.clamp(64, hist_len / 2).min(filled).max(1);
                    let at = self.frozen_read % loop_len;
                    self.frozen_read = (self.frozen_read + 1) % loop_len;
                    loop_len - at
                }
                _ => short((delay_samps / 4).max(1)),
            };
            let idx = (self.hist_write + hist_len - back) % hist_len;
            let (l, r) = (self.hist_l[idx], self.hist_r[idx]);
            (tgt_l[i], tgt_r[i]) = if target_src == 3 { (r, l) } else { (l, r) };
        }
        if needs_target && target_src == 4 {
            // Internal DyFM synthesizer as target!
            self.target_dyfm.render_target((&mut tgt_l[..n], &mut tgt_r[..n]), ff, &dyfm);
        } else if needs_target && target_src == 5 {
            // AL 5 `AudioNoise` / Tuned Noise (envelope-gated so silence stays dead quiet!)
            for i in 0..n {
                let dry_lv = dry_l[i].abs().max(dry_r[i].abs());
                let nc = if dry_lv > self.noise_env { 0.02 } else { 0.001 };
                self.noise_env += (dry_lv - self.noise_env) * nc;
                (tgt_l[i], tgt_r[i]) = if self.noise_env > 1e-6 {
                    let fc = (180.0 + ff[i] * 5800.0).clamp(120.0, sr * 0.42);
                    let nl = self.noise_svf_l.tick_oversampled(self.noise_rng.next_bipolar(), fc, 0.25, 2, sr, 2);
                    let nr = self.noise_svf_r.tick_oversampled(self.noise_rng.next_bipolar(), fc * 1.03, 0.25, 2, sr, 2);
                    let g = (self.noise_env * 2.2).min(0.85);
                    (nl * g, nr * g)
                } else {
                    (0.0, 0.0)
                };
            }
        }

        let (dl, dr) = (&dry_l[..n], &dry_r[..n]);
        let (tl, tr) = (&tgt_l[..n], &tgt_r[..n]);
        let (hist_l, hist_r) = (&self.hist_l[..hist_len], &self.hist_r[..hist_len]);
        let rng = &mut self.rng;
        let ff_mode = FfMode::from_index(params.ff_mode.value());
        let (mut wet_l, mut wet_r) = ([0.0_f32; SLICE], [0.0_f32; SLICE]);
        let (wl, wr) = (&mut wet_l[..n], &mut wet_r[..n]);

        match proc_idx {
            0 => self.dyfm.process_block((dl, dr), (wl, wr), ff, &dyfm),
            1 => {
                let flavor = params.tde_flavor.value().clamp(0, 4) as usize;
                let chunk_ms = params.tde_chunk_ms.value();
                let min_ms = params.tde_min_ms.value();
                let depth = params.tde_depth.value() * 0.01;
                let floor_db = params.tde_floor_db.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .tde
                        .process_sample(dl[i], dr[i], flavor, chunk_ms, min_ms, depth, floor_db, rng);
                }
            }
            2 => {
                let era = params.tdm_era.value().clamp(0, 1) as usize;
                let kind = params.tdm_type.value().clamp(0, 4) as usize;
                let omega = params.tdm_omega.value();
                let delta = params.tdm_delta_emph.value();
                let leak = params.tdm_leak.value();
                let ff_mod = params.tdm_ff_mod.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self.tdm.process_sample(
                        dl[i], dr[i], tl[i], tr[i], era, kind, omega, delta, leak, ff_mod, ff[i], rng,
                    );
                }
            }
            3 => {
                let era = params.md_era.value().clamp(0, 1) as usize;
                let gens = params.md_generations.value().clamp(1, 12) as usize;
                let span = params.md_span_ms.value();
                let db = params.md_db_step.value();
                let chaos = params.md_chaos.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self.md.process_sample(
                        dl[i], dr[i], tl[i], tr[i], hist_l, hist_r, head_at(i), era, gens, span, db, chaos,
                        ff[i], rng,
                    );
                }
            }
            4 => {
                let mode = params.vk_mode.value().clamp(0, 3) as usize;
                let pa = params.vk_prob_a.value();
                let pb = params.vk_prob_b.value();
                let off = params.vk_spin_offset.value();
                let ratio = params.vk_spin_ratio.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .vk
                        .process_sample(dl[i], dr[i], tl[i], tr[i], mode, pa, pb, off, ratio, ff[i], rng);
                }
            }
            5 => {
                let chunk = params.er_chunk_ms.value();
                let overlap = params.er_overlap_pct.value();
                let fade = params.er_fade_pct.value();
                let ring = params.er_ring_overlap.value();
                let random = params.er_random_read.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self.er.process_sample(
                        hist_l, hist_r, head_at(i), filled_at(i), chunk, overlap, fade, ring, random, ff_mode,
                        ff[i], rng,
                    );
                }
            }
            6 => {
                let chunk = params.dr_chunk_ms.value();
                let prob = params.dr_prob.value();
                let target = params.dr_target_pct.value();
                let smooth = params.dr_smooth.value();
                let floor = params.dr_floor_db.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .dr
                        .process_sample(dl[i], dr[i], chunk, prob, target, smooth, floor, ff_mode, ff[i], rng);
                }
            }
            7 => {
                let size = params.ccc_fft_size.value().clamp(0, 3) as usize;
                let diff = params.ccc_diff.value();
                let floor = params.ccc_norm_floor.value();
                let tilt = params.ccc_ir_tilt.value();
                let window = WindowType::from_index(params.window.value());
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .ccc
                        .process_sample(dl[i], dr[i], tl[i], tr[i], size, diff, floor, tilt, window, ff[i], rng);
                }
            }
            8 => {
                let mode = params.rpy_mode.value().clamp(0, 3) as usize;
                let thresh = params.rpy_thresh.value();
                let tol = params.rpy_tol.value();
                let run = params.rpy_min_run_ms.value();
                let smooth = params.rpy_smooth_splice.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .rpy
                        .process_sample(dl[i], dr[i], tl[i], tr[i], mode, thresh, tol, run, smooth, ff[i]);
                }
            }
            9 => {
                let chunk = params.tdc_chunk_ms.value();
                let thresh = params.tdc_thresh_db.value();
                let ratio = params.tdc_ratio.value();
                let invert = params.tdc_classic_invert.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .tdc
                        .process_sample(dl[i], dr[i], chunk, thresh, ratio, invert, ff[i]);
                }
            }
            10 => {
                let grain = params.lq_grain_ms.value();
                let op = params.lq_op_mode.value().clamp(0, 21) as usize;
                let premix = params.lq_premix.value();
                let stutter = params.lq_stutter_prob.value();
                let density = params.lq_density.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self.lq.process_sample(
                        hist_l, hist_r, head_at(i), grain, op, premix, stutter, density, ff_mode, ff[i], rng,
                    );
                }
            }
            11 => self.dsv.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                DsvSettings {
                    mode: params.dsv_mode.value().clamp(0, 3),
                    center_hz: params.dsv_center_hz.value(),
                    q_pct: params.dsv_q_pct.value(),
                    rate: (params.dsv_rate.value().clamp(0, 4) + 1) as usize,
                    ff_mod_pct: params.dsv_ff_mod.value(),
                },
            ),
            12 => self.addycyon.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                AddycyonSettings {
                    wave: params.add_wave.value().clamp(0, 2),
                    interp: params.add_interp.value().clamp(0, 3),
                    base_hz: params.add_freq_hz.value(),
                    derivation: params.add_deriv.value().clamp(0, 11),
                    stride: params.add_stride.value().clamp(1, 48) as usize,
                    aside_fb_pct: params.add_aside_fb.value(),
                },
            ),
            13 => self.odranoel.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                OdranoelSettings {
                    topo: params.odr_topo.value().clamp(0, 3),
                    ftype: params.odr_ftype.value().clamp(0, 3),
                    length_ms: params.odr_length_ms.value(),
                    reduction_pct: params.odr_reduction.value(),
                    fc_hz: params.odr_fc_hz.value(),
                    separation_pct: params.odr_separation.value(),
                },
            ),
            14 => self.caelique.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                CaeliqueSettings {
                    band: params.cae_band.value().clamp(0, 3),
                    density: params.cae_density.value().clamp(2, 8) as usize,
                    whirl_hz: params.cae_whirl_hz.value(),
                    khz_max: params.cae_khz_max.value(),
                    fund_gain_pct: params.cae_fund_gain.value(),
                    stereo_disjoin: params.cae_stereo_disjoin.value(),
                },
                rng,
            ),
            _ => {
                let mode = params.dst_mode.value().clamp(0, 5);
                let crest = params.dst_crest.value();
                let trough = params.dst_trough.value();
                let plateau = params.dst_plateau.value() * 0.01;
                let opaque = params.dst_opaque.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .distorquere
                        .process_sample(dl[i], dr[i], mode, crest, trough, plateau, opaque, ff[i]);
                }
            }
        }

        let mix = (params.mix.value() * 0.01).clamp(0.0, 1.0);
        let out_gain = 10.0_f32.powf(params.output_gain.value() * 0.05);
        for i in 0..n {
            out_l[i] = safety_limit((dl[i] * (1.0 - mix) + wl[i] * mix) * out_gain);
            out_r[i] = safety_limit((dr[i] * (1.0 - mix) + wr[i] * mix) * out_gain);
        }
        fastmath::peak_abs(out_l).max(fastmath::peak_abs(out_r))
    }
}

impl Default for ArgeiphontesEngine {
    fn default() -> Self {
        Self::new()
    }
}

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

use crate::dsp::addycyon::AddycyonProcessor;
use crate::dsp::caelique::CaeliqueProcessor;
use crate::dsp::ccc::CccProcessor;
use crate::dsp::distorquere::DistorquereProcessor;
use crate::dsp::dr::DrProcessor;
use crate::dsp::dsv::{ChamberlinSvf, DsvProcessor};
use crate::dsp::dyfm::DyFmProcessor;
use crate::dsp::er::ErProcessor;
use crate::dsp::floating_fn::{FfMode, FloatingFunctionBank};
use crate::dsp::iching::hexagram_seed;
use crate::dsp::lq::LqProcessor;
use crate::dsp::md::MdProcessor;
use crate::dsp::odranoel::OdranoelProcessor;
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
pub const SCOPE_POINTS: usize = 128;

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

        let ff_bank = telemetry.map(|t| &t.ff).unwrap_or(&self.local_ff);

        // Sync FF wavetable into DyFM if selected
        let dyfm_wave = params.dyfm_wave.value().clamp(0, 6) as usize;
        let target_src = params.target_source.value().clamp(0, 5) as usize;
        if dyfm_wave == 5 && (proc_idx == 0 || feed_synth_into_fx || target_src == 4) {
            self.dyfm.sync_ff_table(ff_bank);
            self.target_dyfm.sync_ff_table(ff_bank);
        }

        // Read block parameters
        let window = WindowType::from_index(params.window.value());
        let ff_mode = FfMode::from_index(params.ff_mode.value());
        let ff_rate = params.ff_rate_hz.value();
        let target_delay_ms = params.target_delay_ms.value();
        let mix = (params.mix.value() * 0.01).clamp(0.0, 1.0);
        let out_gain = 10.0_f32.powf(params.output_gain.value() * 0.05);

        let dyfm_mode = params.dyfm_mode.value().clamp(0, 2) as usize;
        let dyfm_oct = params.dyfm_carrier_oct.value();
        let dyfm_ratio = params.dyfm_mod_ratio.value();
        let dyfm_idx = params.dyfm_index.value();
        let dyfm_tuning = params.dyfm_tuning.value().clamp(0, 2) as usize;
        let dyfm_exp = params.dyfm_exp.value();
        let dyfm_atk = params.dyfm_attack_ms.value();
        let dyfm_rel = params.dyfm_release_ms.value();

        let tde_flavor = params.tde_flavor.value().clamp(0, 4) as usize;
        let tde_chunk_ms = params.tde_chunk_ms.value();
        let tde_min_ms = params.tde_min_ms.value();
        let tde_depth = params.tde_depth.value() * 0.01;
        let tde_floor_db = params.tde_floor_db.value();

        let tdm_era = params.tdm_era.value().clamp(0, 1) as usize;
        let tdm_type = params.tdm_type.value().clamp(0, 4) as usize;
        let tdm_omega = params.tdm_omega.value();
        let tdm_delta = params.tdm_delta_emph.value();
        let tdm_leak = params.tdm_leak.value();
        let tdm_ff_mod = params.tdm_ff_mod.value();

        let md_era = params.md_era.value().clamp(0, 1) as usize;
        let md_gens = params.md_generations.value().clamp(1, 12) as usize;
        let md_span = params.md_span_ms.value();
        let md_db = params.md_db_step.value();
        let md_chaos = params.md_chaos.value();

        let vk_mode = params.vk_mode.value().clamp(0, 3) as usize;
        let vk_pa = params.vk_prob_a.value();
        let vk_pb = params.vk_prob_b.value();
        let vk_off = params.vk_spin_offset.value();
        let vk_rat = params.vk_spin_ratio.value();

        let er_chunk = params.er_chunk_ms.value();
        let er_ovlp = params.er_overlap_pct.value();
        let er_fade = params.er_fade_pct.value();
        let er_ring = params.er_ring_overlap.value();
        let er_rand = params.er_random_read.value();

        let dr_chunk = params.dr_chunk_ms.value();
        let dr_prob = params.dr_prob.value();
        let dr_tgt = params.dr_target_pct.value();
        let dr_smooth = params.dr_smooth.value();
        let dr_floor = params.dr_floor_db.value();

        let ccc_fft = params.ccc_fft_size.value().clamp(0, 3) as usize;
        let ccc_diff = params.ccc_diff.value();
        let ccc_floor = params.ccc_norm_floor.value();
        let ccc_tilt = params.ccc_ir_tilt.value();

        let rpy_mode = params.rpy_mode.value().clamp(0, 3) as usize;
        let rpy_thresh = params.rpy_thresh.value();
        let rpy_tol = params.rpy_tol.value();
        let rpy_run = params.rpy_min_run_ms.value();
        let rpy_smooth = params.rpy_smooth_splice.value();

        let tdc_chunk = params.tdc_chunk_ms.value();
        let tdc_thresh = params.tdc_thresh_db.value();
        let tdc_ratio = params.tdc_ratio.value();
        let tdc_inv = params.tdc_classic_invert.value();

        let lq_grain = params.lq_grain_ms.value();
        let lq_op = params.lq_op_mode.value().clamp(0, 21) as usize;
        let lq_premix = params.lq_premix.value();
        let lq_stutter = params.lq_stutter_prob.value();
        let lq_density = params.lq_density.value();

        // AL 3–5 engines
        let dsv_mode = params.dsv_mode.value().clamp(0, 3);
        let dsv_rate = (params.dsv_rate.value().clamp(0, 4) + 1) as usize;
        let dsv_center = params.dsv_center_hz.value();
        let dsv_q = params.dsv_q_pct.value();
        let dsv_ff = params.dsv_ff_mod.value();

        let add_wave = params.add_wave.value().clamp(0, 2);
        let add_interp = params.add_interp.value().clamp(0, 3);
        let add_deriv = params.add_deriv.value().clamp(0, 11);
        let add_freq = params.add_freq_hz.value();
        let add_stride = params.add_stride.value().clamp(1, 48) as usize;
        let add_fb = params.add_aside_fb.value();

        let odr_topo = params.odr_topo.value().clamp(0, 3);
        let odr_ftype = params.odr_ftype.value().clamp(0, 3);
        let odr_len = params.odr_length_ms.value();
        let odr_red = params.odr_reduction.value();
        let odr_fc = params.odr_fc_hz.value();
        let odr_sep = params.odr_separation.value();

        let cae_band = params.cae_band.value().clamp(0, 3);
        let cae_dens = params.cae_density.value().clamp(2, 8) as usize;
        let cae_whirl = params.cae_whirl_hz.value();
        let cae_khz = params.cae_khz_max.value();
        let cae_fund = params.cae_fund_gain.value();
        let cae_disjoin = params.cae_stereo_disjoin.value();

        let dst_mode = params.dst_mode.value().clamp(0, 5);
        let dst_crest = params.dst_crest.value();
        let dst_trough = params.dst_trough.value();
        let dst_plat = params.dst_plateau.value() * 0.01;
        let dst_opaque = params.dst_opaque.value();

        let delay_samps =
            ((target_delay_ms * 0.001 * self.sr) as usize).clamp(32, self.hist_len - 32);
        let ff_inc = ff_rate / self.sr;
        let hist_len = self.hist_len;
        let needs_target = matches!(proc_idx, 2 | 3 | 4 | 7 | 8);

        let mut out_peak = 0.0_f32;

        for i in 0..n {
            // Advance Floating Function phase
            self.ff_phase = (self.ff_phase + ff_inc).fract();
            let ff_val = ff_bank.sample(self.ff_phase);

            // External track audio + optional 8-voice polyphonic DyFM synth feed into engines 1..=15!
            let (mut dry_l, mut dry_r) = (sanitize(in_l[i]), sanitize(in_r[i]));
            if feed_synth_into_fx {
                let (sl, sr_s) = self.dyfm.render_poly_synth(
                    dyfm_oct,
                    dyfm_ratio,
                    dyfm_idx,
                    dyfm_wave,
                    dyfm_tuning,
                    dyfm_exp,
                    dyfm_drone,
                    dyfm_atk,
                    dyfm_rel,
                    ff_val,
                );
                dry_l = (dry_l + sl).clamp(-1.5, 1.5);
                dry_r = (dry_r + sr_s).clamp(-1.5, 1.5);
            }

            // Record into 2-second circular memory unless frozen
            if !freeze {
                self.hist_l[self.hist_write] = dry_l;
                self.hist_r[self.hist_write] = dry_r;
                self.hist_write = (self.hist_write + 1) % hist_len;
                if self.hist_filled < hist_len {
                    self.hist_filled += 1;
                }
            }

            // Synthesize / fetch secondary Target stream when needed by dual-stream processors
            let (tgt_l, tgt_r) = if needs_target {
                let filled = self.hist_filled.max(1);
                match target_src {
                    0 => {
                        let eff_d = if filled > delay_samps {
                            delay_samps
                        } else {
                            (filled / 2).max(1)
                        };
                        let idx = (self.hist_write + hist_len - eff_d) % hist_len;
                        (self.hist_l[idx], self.hist_r[idx])
                    }
                    1 => {
                        let span = filled.min(hist_len);
                        let back = (self.rev_read % span) + 1;
                        self.rev_read = self.rev_read.wrapping_add(1) % span;
                        let idx = (self.hist_write + hist_len - back) % hist_len;
                        (self.hist_l[idx], self.hist_r[idx])
                    }
                    2 => {
                        let loop_len = delay_samps.clamp(64, hist_len / 2).min(filled).max(1);
                        let base = (self.hist_write + hist_len - loop_len) % hist_len;
                        let idx = (base + (self.frozen_read % loop_len)) % hist_len;
                        self.frozen_read = (self.frozen_read + 1) % loop_len;
                        (self.hist_l[idx], self.hist_r[idx])
                    }
                    3 => {
                        let want = (delay_samps / 4).max(1);
                        let eff_d = if filled > want { want } else { (filled / 2).max(1) };
                        let idx = (self.hist_write + hist_len - eff_d) % hist_len;
                        (self.hist_r[idx], self.hist_l[idx])
                    }
                    4 => {
                        // Internal DyFM synthesizer as target!
                        self.target_dyfm.process_internal_target(
                            dyfm_oct,
                            dyfm_ratio,
                            dyfm_idx,
                            dyfm_wave,
                            dyfm_tuning,
                            dyfm_exp,
                            ff_val,
                        )
                    }
                    _ => {
                        // Target 5: AL 5 `AudioNoise` / Tuned Noise (envelope-gated so silence stays dead quiet!)
                        let dry_lv = dry_l.abs().max(dry_r.abs());
                        let nc = if dry_lv > self.noise_env { 0.02 } else { 0.001 };
                        self.noise_env += (dry_lv - self.noise_env) * nc;
                        if self.noise_env > 1e-6 {
                            let wl = self.rng.next_f32() * 2.0 - 1.0;
                            let wr = self.rng.next_f32() * 2.0 - 1.0;
                            let fc = (180.0 + ff_val * 5800.0).clamp(120.0, self.sr * 0.42);
                            let nl = self.noise_svf_l.tick_oversampled(wl, fc, 0.25, 2, self.sr, 2);
                            let nr = self.noise_svf_r.tick_oversampled(wr, fc * 1.03, 0.25, 2, self.sr, 2);
                            let g = (self.noise_env * 2.2).min(0.85);
                            (nl * g, nr * g)
                        } else {
                            (0.0, 0.0)
                        }
                    }
                }
            } else {
                (dry_l, dry_r)
            };

            let (wet_l, wet_r) = match proc_idx {
                0 => self.dyfm.process_sample(
                    dry_l,
                    dry_r,
                    dyfm_mode,
                    dyfm_oct,
                    dyfm_ratio,
                    dyfm_idx,
                    dyfm_wave,
                    dyfm_tuning,
                    dyfm_exp,
                    dyfm_drone,
                    dyfm_atk,
                    dyfm_rel,
                    ff_val,
                ),
                1 => self.tde.process_sample(
                    dry_l,
                    dry_r,
                    tde_flavor,
                    tde_chunk_ms,
                    tde_min_ms,
                    tde_depth,
                    tde_floor_db,
                    &mut self.rng,
                ),
                2 => self.tdm.process_sample(
                    dry_l,
                    dry_r,
                    tgt_l,
                    tgt_r,
                    tdm_era,
                    tdm_type,
                    tdm_omega,
                    tdm_delta,
                    tdm_leak,
                    tdm_ff_mod,
                    ff_val,
                    &mut self.rng,
                ),
                3 => self.md.process_sample(
                    dry_l,
                    dry_r,
                    tgt_l,
                    tgt_r,
                    &self.hist_l[..hist_len],
                    &self.hist_r[..hist_len],
                    self.hist_write,
                    md_era,
                    md_gens,
                    md_span,
                    md_db,
                    md_chaos,
                    ff_val,
                    &mut self.rng,
                ),
                4 => self.vk.process_sample(
                    dry_l,
                    dry_r,
                    tgt_l,
                    tgt_r,
                    vk_mode,
                    vk_pa,
                    vk_pb,
                    vk_off,
                    vk_rat,
                    ff_val,
                    &mut self.rng,
                ),
                5 => self.er.process_sample(
                    &self.hist_l[..hist_len],
                    &self.hist_r[..hist_len],
                    self.hist_write,
                    self.hist_filled,
                    er_chunk,
                    er_ovlp,
                    er_fade,
                    er_ring,
                    er_rand,
                    ff_mode,
                    ff_val,
                    &mut self.rng,
                ),
                6 => self.dr.process_sample(
                    dry_l,
                    dry_r,
                    dr_chunk,
                    dr_prob,
                    dr_tgt,
                    dr_smooth,
                    dr_floor,
                    ff_mode,
                    ff_val,
                    &mut self.rng,
                ),
                7 => self.ccc.process_sample(
                    dry_l,
                    dry_r,
                    tgt_l,
                    tgt_r,
                    ccc_fft,
                    ccc_diff,
                    ccc_floor,
                    ccc_tilt,
                    window,
                    ff_val,
                    &mut self.rng,
                ),
                8 => self.rpy.process_sample(
                    dry_l,
                    dry_r,
                    tgt_l,
                    tgt_r,
                    rpy_mode,
                    rpy_thresh,
                    rpy_tol,
                    rpy_run,
                    rpy_smooth,
                    ff_val,
                ),
                9 => self.tdc.process_sample(
                    dry_l,
                    dry_r,
                    tdc_chunk,
                    tdc_thresh,
                    tdc_ratio,
                    tdc_inv,
                    ff_val,
                ),
                10 => self.lq.process_sample(
                    &self.hist_l[..hist_len],
                    &self.hist_r[..hist_len],
                    self.hist_write,
                    lq_grain,
                    lq_op,
                    lq_premix,
                    lq_stutter,
                    lq_density,
                    ff_mode,
                    ff_val,
                    &mut self.rng,
                ),
                11 => self.dsv.process_sample(
                    dry_l,
                    dry_r,
                    dsv_mode,
                    dsv_center,
                    dsv_q,
                    dsv_rate,
                    dsv_ff,
                    ff_val,
                ),
                12 => self.addycyon.process_sample(
                    dry_l,
                    dry_r,
                    add_wave,
                    add_interp,
                    add_freq,
                    add_deriv,
                    add_stride,
                    add_fb,
                    ff_val,
                ),
                13 => self.odranoel.process_sample(
                    dry_l,
                    dry_r,
                    odr_topo,
                    odr_ftype,
                    odr_len,
                    odr_red,
                    odr_fc,
                    odr_sep,
                    ff_val,
                ),
                14 => self.caelique.process_sample(
                    dry_l,
                    dry_r,
                    cae_band,
                    cae_dens,
                    cae_whirl,
                    cae_khz,
                    cae_fund,
                    cae_disjoin,
                    ff_val,
                    &mut self.rng,
                ),
                _ => self.distorquere.process_sample(
                    dry_l,
                    dry_r,
                    dst_mode,
                    dst_crest,
                    dst_trough,
                    dst_plat,
                    dst_opaque,
                    ff_val,
                ),
            };

            let yl = safety_limit((dry_l * (1.0 - mix) + wet_l * mix) * out_gain);
            let yr = safety_limit((dry_r * (1.0 - mix) + wet_r * mix) * out_gain);
            out_l[i] = yl;
            out_r[i] = yr;

            let pk = yl.abs().max(yr.abs());
            if pk > out_peak {
                out_peak = pk;
            }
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
}

impl Default for ArgeiphontesEngine {
    fn default() -> Self {
        Self::new()
    }
}

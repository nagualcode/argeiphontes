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
pub mod stream;
pub mod tdc;
pub mod tde;
pub mod tdm;
pub mod vk;
pub mod windows;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use truce::core::custom_state::{PersistField, StateCursor, StateField};
use truce::prelude::*;

use crate::dsp::addycyon::{AddycyonProcessor, AddycyonSettings};
use crate::dsp::caelique::{CaeliqueProcessor, CaeliqueSettings};
use crate::dsp::ccc::CccProcessor;
use crate::dsp::distorquere::DistorquereProcessor;
use crate::dsp::dr::DrProcessor;
use crate::dsp::dsv::{ChamberlinSvf, DsvProcessor, DsvSettings};
use crate::dsp::dyfm::{DyFmProcessor, DyFmSettings};
use crate::dsp::er::ErProcessor;
use crate::dsp::floating_fn::{FF_KNOTS, FfMode, FloatingFunctionBank, sample_knots};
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

/// Circular memory, in seconds.
const HIST_SECONDS: f32 = 2.0;
/// Changing engine or preset closes the wet signal over this long, swaps, and opens again.
const SWAP_SECONDS: f32 = 0.003;
/// How long PANIC holds the output shut.
const PANIC_SECONDS: f32 = 0.150;
/// Longest run of samples the engines see at once: parameters, the Floating Function
/// contour and filter constants are read once per slice instead of once per sample.
pub const SLICE: usize = 64;
pub const SCOPE_POINTS: usize = 128;
/// Samples between two scope points: the full sweep is 512 samples.
const SCOPE_STRIDE: usize = 4;
/// AL 5's `AudioNoise`, 2009.
const NOISE_SEED: u64 = 0x2009_0507;

/// What one plugin instance shares, lock-free, between its audio thread and its editor:
/// the drawn Floating Function, the meters and the preset label.
pub struct UiTelemetry {
    pub ff: FloatingFunctionBank,
    pub scope: [AtomicU32; SCOPE_POINTS],
    pub in_peak: AtomicU32,
    pub out_peak: AtomicU32,
    pub ff_phase: AtomicU32,
    pub active_lq_op: AtomicUsize,
    pub active_voices: AtomicUsize,
    pub sleeping: AtomicBool,
    pub panicking: AtomicBool,
    pub sample_counter: AtomicU32,
    /// Index into `FACTORY_PRESETS` of the last preset picked, or [`NO_PRESET`].
    pub preset: AtomicUsize,
    /// Raised when a whole new sound was loaded: the engine starts it from a clean slate.
    pub fresh_start: AtomicBool,
}

/// [`UiTelemetry::preset`] before any preset was picked.
pub const NO_PRESET: usize = usize::MAX;

/// The per-instance [`UiTelemetry`], as it lives inside the parameter store. The contour and
/// the preset label are saved with the project; the meters are not.
#[derive(Clone, Default)]
pub struct Shared(pub Arc<UiTelemetry>);

impl core::ops::Deref for Shared {
    type Target = UiTelemetry;
    fn deref(&self) -> &UiTelemetry {
        &self.0
    }
}

const SHARED_FORMAT: u8 = 1;

impl PersistField for Shared {
    fn persist_write(&self, buf: &mut Vec<u8>) {
        SHARED_FORMAT.write_field(buf);
        let preset = u16::try_from(self.preset.load(Ordering::Relaxed)).unwrap_or(u16::MAX);
        preset.write_field(buf);
        for v in self.ff.snapshot() {
            v.write_field(buf);
        }
    }

    fn persist_read(&self, cursor: &mut StateCursor) {
        if u8::read_field(cursor) != Some(SHARED_FORMAT) {
            return;
        }
        let Some(preset) = u16::read_field(cursor) else { return };
        let mut knots = [0.0_f32; FF_KNOTS];
        for k in &mut knots {
            let Some(v) = f32::read_field(cursor) else { return };
            *k = v;
        }
        let preset = if preset == u16::MAX { NO_PRESET } else { preset as usize };
        self.preset.store(preset, Ordering::Relaxed);
        for (i, v) in knots.into_iter().enumerate() {
            self.ff.set_knot(i, v);
        }
        self.fresh_start.store(true, Ordering::Release);
    }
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
            panicking: AtomicBool::new(false),
            sample_counter: AtomicU32::new(0),
            preset: AtomicUsize::new(NO_PRESET),
            fresh_start: AtomicBool::new(false),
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

/// A smoothed parameter at the end of the next `n` samples: gliding while it moves, then
/// exactly on its target and free of charge.
#[inline]
fn glide(p: &FloatParam, n: usize) -> f32 {
    if p.is_smoothing() { p.read_after(n) } else { p.value() }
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
    /// The engine now sounding; `None` until the first block after a reset.
    active: Option<i64>,
    /// Wet gain of the engine swap: `1` open, `0` shut.
    gate: f32,
    /// The next engine starts a new preset, so held voices stop too.
    fresh: bool,
    last_panic: Option<bool>,
    panic_hold: usize,
    /// Mix and output gain reached at the end of the last slice.
    out_stage: Option<(f32, f32)>,
    /// Output gain in dB and what it works out to.
    out_gain: (f32, f32),
    scope_pos: usize,
    tail: u32,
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
        let mut engine = Self {
            sr: 0.0,
            hist_l: Vec::new(),
            hist_r: Vec::new(),
            hist_write: 0,
            hist_len: 0,
            hist_filled: 0,
            rev_read: 0,
            frozen_read: 0,
            ff_phase: 0.0,
            rng: KatunRng::new(hexagram_seed(1)),
            last_hexagram: 1,
            active: None,
            gate: 1.0,
            fresh: false,
            last_panic: None,
            panic_hold: 0,
            out_stage: None,
            out_gain: (0.0, 1.0),
            scope_pos: 0,
            tail: 0,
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
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    /// Size every delay line for `sr`, so a time in ms is the same time at any rate. Allocates
    /// (off the audio thread) only when the rate changes.
    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.clamp(8000.0, 192_000.0);
        if sr == self.sr {
            return;
        }
        self.sr = sr;
        self.hist_len = ((sr * HIST_SECONDS) as usize).max(16_384);
        self.hist_l = vec![0.0; self.hist_len];
        self.hist_r = vec![0.0; self.hist_len];
        self.dyfm.set_sample_rate(sr);
        self.target_dyfm.set_sample_rate(sr);
        self.tde.set_sample_rate(sr);
        self.md.set_sample_rate(sr);
        self.er.set_sample_rate(sr);
        self.dr.set_sample_rate(sr);
        self.rpy.set_sample_rate(sr);
        self.tdc.set_sample_rate(sr);
        self.lq.set_sample_rate(sr);
        self.dsv.set_sample_rate(sr);
        self.addycyon.set_sample_rate(sr);
        self.odranoel.set_sample_rate(sr);
        self.caelique.set_sample_rate(sr);
        self.distorquere.set_sample_rate(sr);
        self.reset();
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
        self.dyfm.reset();
        self.target_dyfm.reset();
        self.noise_svf_l.reset();
        self.noise_svf_r.reset();
        self.noise_env = 0.0;
        // Same hexagram, same dice: a bounce repeats what was heard
        self.throw_dice(self.last_hexagram);
        // The chosen engine resets when the next block activates it
        self.active = None;
        self.gate = 1.0;
        self.fresh = false;
        self.out_stage = None;
    }

    fn throw_dice(&mut self, hexagram: i64) {
        self.last_hexagram = hexagram;
        self.rng = KatunRng::new(hexagram_seed(hexagram));
        // The default hexagram has always run on its unmixed seed; projects depend on it
        if hexagram != 1 {
            self.rng.reseed(hexagram_seed(hexagram));
        }
        self.noise_rng = KatunRng::new(NOISE_SEED ^ hexagram as u64);
    }

    /// Bring an engine in from a clean slate.
    fn activate(&mut self, proc_idx: i64, params: &ArgeiphontesParams) {
        self.active = Some(proc_idx);
        match proc_idx {
            0 => {}
            1 => self.tde.reset(),
            2 => self.tdm.reset(),
            3 => self.md.reset(),
            4 => self.vk.reset(),
            5 => self.er.reset(),
            6 => self.dr.reset(),
            7 => self.ccc.reset(),
            8 => self.rpy.reset(),
            9 => self.tdc.reset(),
            10 => self.lq.reset(),
            11 => self.dsv.reset(),
            12 => self.addycyon.reset(),
            13 => self.odranoel.reset(),
            14 => self.caelique.reset(),
            _ => self.distorquere.reset(),
        }
        if core::mem::take(&mut self.fresh) {
            self.dyfm.reset_voices();
        }
        // Its controls start where they stand, not where they last were when it slept
        params.snap_smoothers();
    }

    #[inline]
    pub fn is_sleeping(&self) -> bool {
        self.sleeping
    }

    /// Samples the plugin may go on sounding after its input stops.
    #[inline]
    pub fn tail_samples(&self) -> u32 {
        self.tail
    }

    #[inline]
    pub fn handle_note_on(&mut self, note: u8, velocity: f32, params: &ArgeiphontesParams) {
        self.sleeping = false;
        self.silence_samples = 0;
        // Everything is already silent: a new key need not wait for the hold to end
        self.panic_hold = 0;
        if params.processor.value() == 10 && !params.synth_feed.value() {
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
        self.lq.release_midi_key(note);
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
        self.lq.release_all_keys();
    }

    /// Silence at once, forget everything, and come back after [`PANIC_SECONDS`].
    ///
    /// Hosts send All Sound Off on every stop, so this must never leave an insert mute.
    #[inline]
    pub fn panic(&mut self) {
        self.reset();
        self.panic_hold = (self.sr * PANIC_SECONDS) as usize;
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

        // Every flip of the PANIC switch is one panic, whichever way it flips
        let panic_switch = params.panic.value();
        if self.last_panic.replace(panic_switch).is_some_and(|was| was != panic_switch) {
            self.panic();
        }
        if self.panic_hold > 0 {
            self.panic_hold = self.panic_hold.saturating_sub(n);
            self.go_quiet((&mut out_l[..n], &mut out_r[..n]), telemetry);
            return;
        }

        // Reseed deterministic RNG whenever the user casts a new I Ching hexagram
        let hex = params.iching_hex.value();
        if hex != self.last_hexagram {
            self.throw_dice(hex);
        }

        if telemetry.is_some_and(|t| t.fresh_start.swap(false, Ordering::Acquire)) {
            self.fresh = true;
        }
        let wanted = params.processor.value().clamp(0, 15);
        if self.active.is_none() || (self.sleeping && (self.fresh || self.active != Some(wanted))) {
            // Nothing is sounding: no need for the soft swap
            self.gate = 1.0;
            self.activate(wanted, params);
        }

        let drone = params.dyfm_drone.value();
        let dyfm_sounding = self.dyfm.is_sounding(drone);

        // Check input energy for sleep-on-silence (never sleep while DyFM MIDI voices or Drone sound!)
        let mut in_peak = 0.0_f32;
        for (&l, &r) in in_l[..n].iter().zip(&in_r[..n]) {
            in_peak = in_peak.max(sanitize(l).abs()).max(sanitize(r).abs());
        }

        let can_sleep = !params.freeze.value() && !dyfm_sounding && in_peak < 1e-7;
        if in_peak > 1e-7 || dyfm_sounding {
            self.sleeping = false;
            self.silence_samples = 0;
        } else if self.sleeping && can_sleep {
            self.go_quiet((&mut out_l[..n], &mut out_r[..n]), telemetry);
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
                wanted,
            );
            out_peak = out_peak.max(pk);
            pos = end;
        }

        self.total_samples = self.total_samples.wrapping_add(n as u32);
        self.tail = (self.tail_seconds(params) * self.sr) as u32;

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
            t.panicking.store(false, Ordering::Relaxed);
            t.sample_counter
                .store(self.total_samples, Ordering::Relaxed);
            // The scope keeps sweeping from block to block, whatever the buffer size
            let mut i = self.scope_pos % SCOPE_STRIDE;
            i = if i == 0 { 0 } else { SCOPE_STRIDE - i };
            while i < n {
                let point = (self.scope_pos + i) / SCOPE_STRIDE % SCOPE_POINTS;
                t.scope[point].store((0.5 * (out_l[i] + out_r[i])).to_bits(), Ordering::Relaxed);
                i += SCOPE_STRIDE;
            }
            self.scope_pos = (self.scope_pos + n) % (SCOPE_STRIDE * SCOPE_POINTS);
        }
    }

    /// Exact zeros, and meters to match.
    fn go_quiet(&self, (out_l, out_r): (&mut [f32], &mut [f32]), telemetry: Option<&UiTelemetry>) {
        out_l.fill(0.0);
        out_r.fill(0.0);
        if let Some(t) = telemetry {
            t.in_peak.store(0.0_f32.to_bits(), Ordering::Relaxed);
            t.out_peak.store(0.0_f32.to_bits(), Ordering::Relaxed);
            t.active_voices.store(self.dyfm.active_voice_count(), Ordering::Relaxed);
            t.sleeping.store(self.sleeping, Ordering::Relaxed);
            t.panicking.store(self.panic_hold > 0, Ordering::Relaxed);
        }
    }

    /// How long the current engine rings on after its input stops.
    fn tail_seconds(&self, params: &ArgeiphontesParams) -> f32 {
        // Passes round a loop of gain `g` until it is 60 dB down; at 1 and above, for ever
        let passes = |g: f32| if g < 0.99 { 3.0 / -g.max(0.05).log10() } else { f32::INFINITY };
        let engine = match self.active {
            Some(12) => {
                let period = 4.0 * 1.135 / params.add_freq_hz.value().max(30.0);
                period * passes(params.add_aside_fb.value() * 0.01)
            }
            Some(13) => {
                let longest = params.odr_length_ms.value() * 0.001 * 2.903;
                // The in-loop filter lifts its resonance by 1/q
                longest * passes(params.odr_reduction.value() * 0.01 / odranoel::LOOP_Q)
            }
            _ => 0.0,
        };
        // Every other engine can reach back into the circular memory
        let voices = params.dyfm_release_ms.value() * 0.001 * 2.0;
        engine.max(HIST_SECONDS).max(voices)
    }

    /// At most [`SLICE`] samples through routing, one engine and the output stage.
    /// Returns the output peak.
    fn process_slice(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        params: &ArgeiphontesParams,
        ff_bank: Option<&FloatingFunctionBank>,
        wanted: i64,
    ) -> f32 {
        let n = in_l.len();

        // Another engine or preset: shut the wet gate, swap in silence, open it again
        let swapping = self.fresh || self.active != Some(wanted);
        if swapping && self.gate <= 0.0 {
            self.activate(wanted, params);
        }
        let swapping = self.fresh || self.active != Some(wanted);
        let mut gate = [1.0_f32; SLICE];
        let gated = swapping || self.gate < 1.0;
        if gated {
            let step = 1.0 / (self.sr * SWAP_SECONDS);
            for g in &mut gate[..n] {
                self.gate = (self.gate + if swapping { -step } else { step }).clamp(0.0, 1.0);
                *g = self.gate;
            }
        }
        let proc_idx = self.active.unwrap_or(wanted);
        let drone = params.dyfm_drone.value();
        let feed_synth_into_fx = proc_idx != 0
            && (params.synth_feed.value() || (proc_idx != 10 && self.dyfm.is_sounding(drone)));

        let sr = self.sr;
        let hist_len = self.hist_len;
        let ff_bank = ff_bank.unwrap_or(&self.local_ff);

        // Floating Function contour over this slice
        let knots = ff_bank.snapshot();
        let ff_inc = glide(&params.ff_rate_hz, n) / sr;
        let mut ff_buf = [0.0_f32; SLICE];
        for v in &mut ff_buf[..n] {
            let ph = self.ff_phase + ff_inc;
            self.ff_phase = if ph >= 1.0 { ph - 1.0 } else { ph };
            *v = sample_knots(&knots, self.ff_phase);
        }
        let ff = &ff_buf[..n];

        let dyfm = DyFmSettings {
            mode: params.dyfm_mode.value().clamp(0, 2) as usize,
            carrier_oct: glide(&params.dyfm_carrier_oct, n),
            mod_ratio: glide(&params.dyfm_mod_ratio, n),
            index: glide(&params.dyfm_index, n),
            wave: params.dyfm_wave.value().clamp(0, 6) as usize,
            tuning: params.dyfm_tuning.value().clamp(0, 2) as usize,
            exp_fm: params.dyfm_exp.value(),
            drone,
            attack_ms: glide(&params.dyfm_attack_ms, n),
            release_ms: glide(&params.dyfm_release_ms, n),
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
                dry_l[i] = (dry_l[i] + syn_l[i] * gate[i]).clamp(-1.5, 1.5);
                dry_r[i] = (dry_r[i] + syn_r[i] * gate[i]).clamp(-1.5, 1.5);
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
            ((glide(&params.target_delay_ms, n) * 0.001 * sr) as usize).clamp(32, hist_len - 32);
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
                let chunk_ms = glide(&params.tde_chunk_ms, n);
                let min_ms = glide(&params.tde_min_ms, n);
                let depth = glide(&params.tde_depth, n) * 0.01;
                let floor_db = glide(&params.tde_floor_db, n);
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .tde
                        .process_sample(dl[i], dr[i], flavor, chunk_ms, min_ms, depth, floor_db, rng);
                }
            }
            2 => {
                let era = params.tdm_era.value().clamp(0, 1) as usize;
                let kind = params.tdm_type.value().clamp(0, 4) as usize;
                let omega = glide(&params.tdm_omega, n);
                let delta = glide(&params.tdm_delta_emph, n);
                let leak = glide(&params.tdm_leak, n);
                let ff_mod = glide(&params.tdm_ff_mod, n);
                for i in 0..n {
                    (wl[i], wr[i]) = self.tdm.process_sample(
                        dl[i], dr[i], tl[i], tr[i], era, kind, omega, delta, leak, ff_mod, ff[i], rng,
                    );
                }
            }
            3 => {
                let era = params.md_era.value().clamp(0, 1) as usize;
                let gens = params.md_generations.value().clamp(1, 12) as usize;
                let span = glide(&params.md_span_ms, n);
                let db = glide(&params.md_db_step, n);
                let chaos = glide(&params.md_chaos, n);
                for i in 0..n {
                    (wl[i], wr[i]) = self.md.process_sample(
                        dl[i], dr[i], tl[i], tr[i], hist_l, hist_r, head_at(i), step == 0, era, gens, span, db,
                        chaos, ff[i], rng,
                    );
                }
            }
            4 => {
                let mode = params.vk_mode.value().clamp(0, 3) as usize;
                let pa = glide(&params.vk_prob_a, n);
                let pb = glide(&params.vk_prob_b, n);
                let off = glide(&params.vk_spin_offset, n);
                let ratio = glide(&params.vk_spin_ratio, n);
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .vk
                        .process_sample(dl[i], dr[i], tl[i], tr[i], mode, pa, pb, off, ratio, ff[i], rng);
                }
            }
            5 => {
                let chunk = glide(&params.er_chunk_ms, n);
                let overlap = glide(&params.er_overlap_pct, n);
                let fade = glide(&params.er_fade_pct, n);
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
                let chunk = glide(&params.dr_chunk_ms, n);
                let prob = glide(&params.dr_prob, n);
                let target = glide(&params.dr_target_pct, n);
                let smooth = params.dr_smooth.value();
                let floor = glide(&params.dr_floor_db, n);
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .dr
                        .process_sample(dl[i], dr[i], chunk, prob, target, smooth, floor, ff_mode, ff[i], rng);
                }
            }
            7 => {
                let size = params.ccc_fft_size.value().clamp(0, 3) as usize;
                let diff = glide(&params.ccc_diff, n);
                let floor = glide(&params.ccc_norm_floor, n);
                let tilt = glide(&params.ccc_ir_tilt, n);
                let window = WindowType::from_index(params.window.value());
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .ccc
                        .process_sample(dl[i], dr[i], tl[i], tr[i], size, diff, floor, tilt, window, ff[i], rng);
                }
            }
            8 => {
                let mode = params.rpy_mode.value().clamp(0, 3) as usize;
                let thresh = glide(&params.rpy_thresh, n);
                let tol = glide(&params.rpy_tol, n);
                let run = glide(&params.rpy_min_run_ms, n);
                let smooth = params.rpy_smooth_splice.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .rpy
                        .process_sample(dl[i], dr[i], tl[i], tr[i], mode, thresh, tol, run, smooth, ff[i]);
                }
            }
            9 => {
                let chunk = glide(&params.tdc_chunk_ms, n);
                let thresh = glide(&params.tdc_thresh_db, n);
                let ratio = glide(&params.tdc_ratio, n);
                let invert = params.tdc_classic_invert.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .tdc
                        .process_sample(dl[i], dr[i], chunk, thresh, ratio, invert, ff[i]);
                }
            }
            10 => {
                let grain = glide(&params.lq_grain_ms, n);
                let op = params.lq_op_mode.value().clamp(0, 21) as usize;
                let premix = glide(&params.lq_premix, n);
                let stutter = glide(&params.lq_stutter_prob, n);
                let density = glide(&params.lq_density, n);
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
                    center_hz: glide(&params.dsv_center_hz, n),
                    q_pct: glide(&params.dsv_q_pct, n),
                    rate: (params.dsv_rate.value().clamp(0, 4) + 1) as usize,
                    ff_mod_pct: glide(&params.dsv_ff_mod, n),
                },
            ),
            12 => self.addycyon.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                AddycyonSettings {
                    wave: params.add_wave.value().clamp(0, 2),
                    interp: params.add_interp.value().clamp(0, 3),
                    base_hz: glide(&params.add_freq_hz, n),
                    derivation: params.add_deriv.value().clamp(0, 11),
                    stride: params.add_stride.value().clamp(1, 48) as usize,
                    aside_fb_pct: glide(&params.add_aside_fb, n),
                },
            ),
            13 => self.odranoel.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                OdranoelSettings {
                    topo: params.odr_topo.value().clamp(0, 3),
                    ftype: params.odr_ftype.value().clamp(0, 3),
                    length_ms: glide(&params.odr_length_ms, n),
                    reduction_pct: glide(&params.odr_reduction, n),
                    fc_hz: glide(&params.odr_fc_hz, n),
                    separation_pct: glide(&params.odr_separation, n),
                },
            ),
            14 => self.caelique.process_block(
                (dl, dr),
                (wl, wr),
                ff,
                CaeliqueSettings {
                    band: params.cae_band.value().clamp(0, 3),
                    density: params.cae_density.value().clamp(2, 8) as usize,
                    whirl_hz: glide(&params.cae_whirl_hz, n),
                    khz_max: glide(&params.cae_khz_max, n),
                    fund_gain_pct: glide(&params.cae_fund_gain, n),
                    stereo_disjoin: params.cae_stereo_disjoin.value(),
                },
                rng,
            ),
            _ => {
                let mode = params.dst_mode.value().clamp(0, 5);
                let crest = glide(&params.dst_crest, n);
                let trough = glide(&params.dst_trough, n);
                let plateau = glide(&params.dst_plateau, n) * 0.01;
                let opaque = params.dst_opaque.value();
                for i in 0..n {
                    (wl[i], wr[i]) = self
                        .distorquere
                        .process_sample(dl[i], dr[i], mode, crest, trough, plateau, opaque, ff[i]);
                }
            }
        }

        if gated {
            for i in 0..n {
                wl[i] *= gate[i];
                wr[i] *= gate[i];
            }
        }

        // Mix and output gain ramp across the slice instead of stepping at its edge
        let db = glide(&params.output_gain, n);
        if db != self.out_gain.0 {
            self.out_gain = (db, 10.0_f32.powf(db * 0.05));
        }
        let to = ((glide(&params.mix, n) * 0.01).clamp(0.0, 1.0), self.out_gain.1);
        let from = self.out_stage.replace(to).unwrap_or(to);
        let per_sample = 1.0 / n as f32;
        let (mix_step, gain_step) = ((to.0 - from.0) * per_sample, (to.1 - from.1) * per_sample);
        for i in 0..n {
            let left = (n - 1 - i) as f32;
            let mix = to.0 - mix_step * left;
            let gain = to.1 - gain_step * left;
            out_l[i] = safety_limit((dl[i] * (1.0 - mix) + wl[i] * mix) * gain);
            out_r[i] = safety_limit((dr[i] * (1.0 - mix) + wr[i] * mix) * gain);
        }
        fastmath::peak_abs(out_l).max(fastmath::peak_abs(out_r))
    }
}

impl Default for ArgeiphontesEngine {
    fn default() -> Self {
        Self::new()
    }
}

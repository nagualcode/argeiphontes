//! Full automatable parameter surface for Argeïphontes Lyre (v0.3.0 — Era AL 1–5).
//!
//! Unifies all 16 electroacoustic engines recovered via white-box disassembly from
//! Argeïphontes Lyre 1.004 (1997), 2.0.4 (2000–2003), 3.b3 (2005), and 夏 5 (2009–2011):
//! 11 classic AL 1/2 engines + 5 curated AL 3–5 engines (`DSV`, `ADD`, `ODR`, `CAE`, `DST`),
//! plus 8-voice polyphonic `DyFM` (with AL 5 Exp FM, Just Intonation & SinePulse), dual-era
//! `TDM` (Polansky + AL 3/5 Genetic), 6 Target sources (including AL 5 Tuned Noise),
//! Floating Function (`ff`), Freeze, Panic, I Ching 64-hexagram seed, and 3 archival palettes.

use truce::prelude::*;

use crate::dsp::Shared;

pub const NUM_PROCESSORS: usize = 16;

pub const PROCESSOR_CODES: [&str; NUM_PROCESSORS] = [
    "DyFM", "TDE", "TDM", "MD", "VK", "ER", "DR", "CCC",
    "RPY", "TDC", "LQ", "DSV", "ADD", "ODR", "CAE", "DST",
];

pub const PROCESSOR_FULL_NAMES: [&str; NUM_PROCESSORS] = [
    "Dynamic FM Synthesis",
    "Time Domain Erosion",
    "Time Domain Mutation",
    "Morphological Disintegration",
    "Verwechslung Kaffeetasse",
    "Eviscerator Reanimator",
    "Dynamic Reamplitudedingly",
    "Convolved Concatenation",
    "Replacementinglyed",
    "Time Domain Compression",
    "Lobster Quadrille",
    "Dynamic State Veryabyll",
    "Addycyon (Addicio)",
    "Odranoel (L'œil sans yeux)",
    "Caelique Meatus",
    "Distorquere",
];

pub const PROCESSOR_ERA_TAGS: [&str; NUM_PROCESSORS] = [
    "AL 1–5",
    "AL 2.0.4",
    "AL 1–5",
    "AL 1 & 2",
    "AL 1.004",
    "AL 1 & 2",
    "AL 2.0.4",
    "AL 2.0.4",
    "AL 2.0.4",
    "AL 2.0.4",
    "AL 2.0.4",
    "AL 3 & 5",
    "AL 5",
    "AL 5",
    "AL 5",
    "AL 5",
];

pub const TARGET_SOURCE_NAMES: [&str; 6] = [
    "Delayed Self",
    "Reversed",
    "Frozen",
    "Cross L/R",
    "Int DyFM",
    "Tuned Noise",
];

/// All 9 window functions from AL 2.0.4 `GetWindow` (`0x172fc`) [DUMP].
pub const WINDOW_NAMES: [&str; 9] = [
    "Kaiser",
    "Hamming",
    "Carte",
    "Rabelais",
    "VonHann",
    "Ramp",
    "Rectangle",
    "Sinc",
    "Triangle",
];

/// All 5 `Quereechungke` modulation modes from AL 2.0.4 (`0x1c86f8`) [DUMP].
pub const FF_MODE_NAMES: [&str; 5] = [
    "Fixed",
    "Rand 1..Max",
    "Rand Min..Max",
    "FF Curve",
    "Strange Goat",
];

pub const THEME_NAMES: [&str; 3] = ["Paper", "Lamp", "Night"];

pub const DYFM_MODE_NAMES: [&str; 3] = ["Audio->Mod", "Audio->Car", "Synth/MIDI"];
pub const DYFM_WAVE_NAMES: [&str; 7] = [
    "Sine",
    "Harmonic",
    "Bell",
    "Formant",
    "Saw",
    "FF Table",
    "SinePulse",
];
pub const DYFM_TUNING_NAMES: [&str; 3] = ["12-EDO", "24-EDO 1/4T", "Just Inton"];

/// Authentic `MENU 148: TDE FLEWOUERE` names [DUMP].
pub const TDE_FLAVOR_NAMES: [&str; 5] = [
    "Eroysion",
    "Caustique",
    "Sylcke",
    "Vext",
    "Negatif",
];

/// Dual-era TDM selector: AL 1/2 Larry Polansky vs AL 3/5 Genetic Algorithm [DUMP].
pub const TDM_ERA_NAMES: [&str; 2] = ["AL1/2 Polansky", "AL3/5 Genetic"];

/// All 5 Larry Polansky morphological mutations in AL1/AL2 `Process_TDM` [DUMP].
pub const TDM_TYPE_NAMES: [&str; 5] = ["USI", "ISI", "IUI", "UUI", "LC"];

pub const MD_ERA_NAMES: [&str; 2] = ["AL2 Golden", "AL1 Napkin"];

pub const VK_MODE_NAMES: [&str; 4] = ["Simple RM", "VK1 Fdbk", "VK2 Fold", "VK3 Ratio"];

pub const CCC_FFT_SIZES: [usize; 4] = [256, 512, 1024, 2048];
pub const CCC_FFT_NAMES: [&str; 4] = ["256", "512", "1024", "2048"];

pub const RPY_MODE_NAMES: [&str; 4] = ["Within", "Above", "Below", "Outside"];

pub const LQ_OP_NAMES: [&str; 22] = [
    "All 21 Dance",
    "00 Pass",
    "01 Decay 0.9x",
    "02 Silence",
    "03 Ping-Pong",
    "04 Reverse",
    "05 Rev Prev",
    "06 Ghost 50%",
    "07 Palindrome",
    "08 Boxcar Smear",
    "09 Half Hold",
    "10 Ping Stutter",
    "11 Stereo Swap",
    "12 Pitch Drop",
    "13 Atten 0.5x",
    "14 Boost 1.25x",
    "15 Duck Left",
    "16 Duck Right",
    "17 CrossPan A",
    "18 CrossPan B",
    "19 CrossPan C",
    "20 Overdub 50%",
];

// ── AL 3–5 Engine Label Banks [DUMP] ────────────────────────────────────────

pub const SVF_MODE_NAMES: [&str; 4] = ["Low Pass", "High Pass", "Band Pass", "Notch"];
pub const DSV_RATE_NAMES: [&str; 5] = ["1x", "2x", "3x", "4x", "5x"];

pub const ADD_WAVE_NAMES: [&str; 3] = ["Sine", "Square", "SinePulse"];
pub const ADD_INTERP_NAMES: [&str; 4] = ["Linear", "Cosine", "Cubic", "Hermite"];
pub const ADD_DERIV_NAMES: [&str; 12] = [
    "1:1 Unison",
    "25:24 Chr",
    "9:8 Maj2",
    "6:5 Min3",
    "5:4 Maj3",
    "4:3 P4",
    "45:32 Aug4",
    "3:2 P5",
    "8:5 Min6",
    "5:3 Maj6",
    "9:5 Min7",
    "15:8 Maj7",
];

pub const ODR_TOPO_NAMES: [&str; 4] = [
    "4-Echo Diff",
    "5-Echo Casc",
    "6-Echo Para",
    "7-Echo Laby",
];

pub const CAE_BAND_NAMES: [&str; 4] = [
    "Low 20-523",
    "Mid 523-1k",
    "High 1k-8k",
    "Full Orbit",
];

pub const DST_MODE_NAMES: [&str; 6] = [
    "Le Ciel Fold",
    "Flots Amers",
    "Papillons",
    "Perturb 2x",
    "Hesit 16-Swt",
    "Loplop SVF",
];

#[derive(Params)]
pub struct ArgeiphontesParams {
    // ── Global Controls ─────────────────────────────────────────────────────
    #[param(name = "Processor", range = "discrete(0, 15)", default = 1)]
    pub processor: IntParam,

    #[param(name = "Target Source", range = "discrete(0, 5)", default = 0)]
    pub target_source: IntParam,

    #[param(name = "Target Delay", range = "log(10, 1800)", default = 180.0, unit = "ms", smooth = "exp(15)")]
    pub target_delay_ms: FloatParam,

    #[param(name = "Window", range = "discrete(0, 8)", default = 4)]
    pub window: IntParam,

    #[param(name = "FF Mode", range = "discrete(0, 4)", default = 3)]
    pub ff_mode: IntParam,

    #[param(name = "FF Rate", range = "log(0.05, 12)", default = 0.35, smooth = "exp(10)")]
    pub ff_rate_hz: FloatParam,

    #[param(name = "I Ching Hexagram", range = "discrete(1, 64)", default = 1)]
    pub iching_hex: IntParam,

    #[param(name = "Freeze", default = false)]
    pub freeze: BoolParam,

    #[param(name = "Mix", range = "linear(0, 100)", default = 100.0, smooth = "exp(5)")]
    pub mix: FloatParam,

    #[param(name = "Output Gain", range = "linear(-24, 12)", default = 0.0, unit = "dB", smooth = "exp(5)")]
    pub output_gain: FloatParam,

    #[param(name = "Panic", default = false)]
    pub panic: BoolParam,

    #[param(name = "Theme", range = "discrete(0, 2)", default = 0)]
    pub theme: IntParam,

    #[param(name = "Synth To FX", default = false)]
    pub synth_feed: BoolParam,

    // ── 0: DyFM — Dynamic FM Synthesis (8-Voice Poly + AL 5 Exp/JI/SinePulse) ─
    #[param(name = "DyFM Mode", range = "discrete(0, 2)", default = 0)]
    pub dyfm_mode: IntParam,

    #[param(name = "DyFM Carrier Oct", range = "linear(1, 10)", default = 5.0, smooth = "exp(10)")]
    pub dyfm_carrier_oct: FloatParam,

    #[param(name = "DyFM Mod Ratio", range = "log(0.125, 16)", default = 2.0, smooth = "exp(10)")]
    pub dyfm_mod_ratio: FloatParam,

    #[param(name = "DyFM Index", range = "linear(0, 20)", default = 4.5, smooth = "exp(10)")]
    pub dyfm_index: FloatParam,

    #[param(name = "DyFM Wave", range = "discrete(0, 6)", default = 0)]
    pub dyfm_wave: IntParam,

    #[param(name = "DyFM Tuning", range = "discrete(0, 2)", default = 0)]
    pub dyfm_tuning: IntParam,

    #[param(name = "DyFM Exp FM", default = false)]
    pub dyfm_exp: BoolParam,

    #[param(name = "DyFM Drone", default = false)]
    pub dyfm_drone: BoolParam,

    #[param(name = "DyFM Attack", range = "log(1, 2000)", default = 12.0, unit = "ms", smooth = "exp(10)")]
    pub dyfm_attack_ms: FloatParam,

    #[param(name = "DyFM Release", range = "log(10, 4000)", default = 280.0, unit = "ms", smooth = "exp(10)")]
    pub dyfm_release_ms: FloatParam,

    // ── 1: TDE — Time Domain Erosion ────────────────────────────────────────
    #[param(name = "TDE Flavor", range = "discrete(0, 4)", default = 0)]
    pub tde_flavor: IntParam,

    #[param(name = "TDE Chunk", range = "log(20, 400)", default = 140.0, unit = "ms", smooth = "exp(15)")]
    pub tde_chunk_ms: FloatParam,

    #[param(name = "TDE Min Chunk", range = "log(1, 40)", default = 4.5, unit = "ms", smooth = "exp(15)")]
    pub tde_min_ms: FloatParam,

    #[param(name = "TDE Depth", range = "linear(0, 100)", default = 85.0, smooth = "exp(10)")]
    pub tde_depth: FloatParam,

    #[param(name = "TDE Floor", range = "linear(-72, -12)", default = -54.0, unit = "dB", smooth = "exp(10)")]
    pub tde_floor_db: FloatParam,

    // ── 2: TDM — Time Domain Mutation (AL 1/2 Polansky + AL 3/5 Genetic) ───
    #[param(name = "TDM Era", range = "discrete(0, 1)", default = 0)]
    pub tdm_era: IntParam,

    #[param(name = "TDM Type", range = "discrete(0, 4)", default = 0)]
    pub tdm_type: IntParam,

    #[param(name = "TDM Omega", range = "linear(0, 100)", default = 50.0, smooth = "exp(10)")]
    pub tdm_omega: FloatParam,

    #[param(name = "TDM Delta Emph", range = "linear(-100, 100)", default = 0.0, smooth = "exp(10)")]
    pub tdm_delta_emph: FloatParam,

    #[param(name = "TDM Leak Pole", range = "linear(0.5, 0.99)", default = 0.888809, smooth = "exp(10)")]
    pub tdm_leak: FloatParam,

    #[param(name = "TDM FF Mod", range = "linear(0, 100)", default = 25.0, smooth = "exp(10)")]
    pub tdm_ff_mod: FloatParam,

    // ── 3: MD — Morphological Disintegration ────────────────────────────────
    #[param(name = "MD Era", range = "discrete(0, 1)", default = 0)]
    pub md_era: IntParam,

    #[param(name = "MD Generations", range = "discrete(1, 12)", default = 6)]
    pub md_generations: IntParam,

    #[param(name = "MD Span", range = "log(40, 1200)", default = 320.0, unit = "ms", smooth = "exp(15)")]
    pub md_span_ms: FloatParam,

    #[param(name = "MD dB Step", range = "linear(0.5, 12)", default = 3.0, unit = "dB", smooth = "exp(10)")]
    pub md_db_step: FloatParam,

    #[param(name = "MD Chaos", range = "linear(0, 100)", default = 60.0, smooth = "exp(10)")]
    pub md_chaos: FloatParam,

    // ── 4: VK — Verwechslung Kaffeetasse (AL 1.004) ─────────────────────────
    #[param(name = "VK Mode", range = "discrete(0, 3)", default = 2)]
    pub vk_mode: IntParam,

    #[param(name = "VK Prob A", range = "linear(0, 100)", default = 35.0, smooth = "exp(10)")]
    pub vk_prob_a: FloatParam,

    #[param(name = "VK Prob B", range = "linear(0, 100)", default = 35.0, smooth = "exp(10)")]
    pub vk_prob_b: FloatParam,

    #[param(name = "VK Spin Offset", range = "linear(0, 1000)", default = 240.0, smooth = "exp(10)")]
    pub vk_spin_offset: FloatParam,

    #[param(name = "VK Spin Ratio", range = "linear(0.1, 4)", default = 1.618, smooth = "exp(10)")]
    pub vk_spin_ratio: FloatParam,

    // ── 5: ER — Eviscerator Reanimator ──────────────────────────────────────
    #[param(name = "ER Chunk", range = "log(10, 600)", default = 120.0, unit = "ms", smooth = "exp(15)")]
    pub er_chunk_ms: FloatParam,

    #[param(name = "ER Overlap", range = "linear(0, 90)", default = 35.0, smooth = "exp(10)")]
    pub er_overlap_pct: FloatParam,

    #[param(name = "ER Fade", range = "linear(1, 50)", default = 15.0, smooth = "exp(10)")]
    pub er_fade_pct: FloatParam,

    #[param(name = "ER Ring Overlap", default = false)]
    pub er_ring_overlap: BoolParam,

    #[param(name = "ER Random Read", default = true)]
    pub er_random_read: BoolParam,

    // ── 6: DR — Dynamic Reamplitudedingly ───────────────────────────────────
    #[param(name = "DR Chunk", range = "log(10, 400)", default = 80.0, unit = "ms", smooth = "exp(15)")]
    pub dr_chunk_ms: FloatParam,

    #[param(name = "DR Trigger Prob", range = "linear(1, 100)", default = 75.0, smooth = "exp(10)")]
    pub dr_prob: FloatParam,

    #[param(name = "DR Target Peak", range = "linear(5, 100)", default = 65.0, smooth = "exp(10)")]
    pub dr_target_pct: FloatParam,

    #[param(name = "DR Smooth 10%", default = true)]
    pub dr_smooth: BoolParam,

    #[param(name = "DR Floor", range = "linear(-66, -18)", default = -48.0, unit = "dB", smooth = "exp(10)")]
    pub dr_floor_db: FloatParam,

    // ── 7: CCC — Convolved Concatenation ────────────────────────────────────
    #[param(name = "CCC FFT Size", range = "discrete(0, 3)", default = 2)]
    pub ccc_fft_size: IntParam,

    #[param(name = "CCC Differential", range = "linear(1, 100)", default = 45.0, smooth = "exp(10)")]
    pub ccc_diff: FloatParam,

    #[param(name = "CCC Norm Floor", range = "log(0.005, 0.25)", default = 0.005, smooth = "exp(10)")]
    pub ccc_norm_floor: FloatParam,

    #[param(name = "CCC IR Tilt", range = "linear(-100, 100)", default = 0.0, smooth = "exp(10)")]
    pub ccc_ir_tilt: FloatParam,

    // ── 8: RPY — Replacementinglyed ─────────────────────────────────────────
    #[param(name = "RPY Mode", range = "discrete(0, 3)", default = 1)]
    pub rpy_mode: IntParam,

    #[param(name = "RPY Threshold", range = "linear(0, 1)", default = 0.18, smooth = "exp(10)")]
    pub rpy_thresh: FloatParam,

    #[param(name = "RPY Tolerance", range = "linear(0.01, 0.5)", default = 0.08, smooth = "exp(10)")]
    pub rpy_tol: FloatParam,

    #[param(name = "RPY Min Run", range = "log(0.5, 80)", default = 6.0, unit = "ms", smooth = "exp(10)")]
    pub rpy_min_run_ms: FloatParam,

    #[param(name = "RPY Smooth Splice", default = true)]
    pub rpy_smooth_splice: BoolParam,

    // ── 9: TDC — Time Domain Compression ────────────────────────────────────
    #[param(name = "TDC Chunk", range = "log(5, 200)", default = 32.0, unit = "ms", smooth = "exp(15)")]
    pub tdc_chunk_ms: FloatParam,

    #[param(name = "TDC Threshold", range = "linear(-60, 0)", default = -32.0, unit = "dB", smooth = "exp(10)")]
    pub tdc_thresh_db: FloatParam,

    #[param(name = "TDC Ratio", range = "log(0.25, 12)", default = 2.5, smooth = "exp(10)")]
    pub tdc_ratio: FloatParam,

    #[param(name = "TDC Classic Invert", default = true)]
    pub tdc_classic_invert: BoolParam,

    // ── 10: LQ — Lobster Quadrille ──────────────────────────────────────────
    #[param(name = "LQ Grain", range = "log(8, 320)", default = 64.0, unit = "ms", smooth = "exp(15)")]
    pub lq_grain_ms: FloatParam,

    #[param(name = "LQ Operator", range = "discrete(0, 21)", default = 0)]
    pub lq_op_mode: IntParam,

    #[param(name = "LQ Pre-Mix", range = "linear(0, 100)", default = 25.0, smooth = "exp(10)")]
    pub lq_premix: FloatParam,

    #[param(name = "LQ Stutter", range = "linear(0, 100)", default = 20.0, smooth = "exp(10)")]
    pub lq_stutter_prob: FloatParam,

    #[param(name = "LQ Density", range = "linear(1, 100)", default = 85.0, smooth = "exp(10)")]
    pub lq_density: FloatParam,

    // ── 11: DSV — Symple Dynamic State Veryabyll (AL 3 & AL 5) ─────────────
    #[param(name = "DSV Mode", range = "discrete(0, 3)", default = 0)]
    pub dsv_mode: IntParam,

    #[param(name = "DSV Rate", range = "discrete(0, 4)", default = 2)]
    pub dsv_rate: IntParam,

    #[param(name = "DSV Center", range = "log(40, 14000)", default = 980.0, smooth = "exp(10)")]
    pub dsv_center_hz: FloatParam,

    #[param(name = "DSV Q Damp", range = "linear(5, 100)", default = 22.0, smooth = "exp(10)")]
    pub dsv_q_pct: FloatParam,

    #[param(name = "DSV FF Mod", range = "linear(0, 100)", default = 65.0, smooth = "exp(10)")]
    pub dsv_ff_mod: FloatParam,

    // ── 12: ADD — Addycyon (AL 5 Just-Intonation Resynth + Interp + MuleDelay)
    #[param(name = "ADD Wave", range = "discrete(0, 2)", default = 2)]
    pub add_wave: IntParam,

    #[param(name = "ADD Interp", range = "discrete(0, 3)", default = 3)]
    pub add_interp: IntParam,

    #[param(name = "ADD Deriv JI", range = "discrete(0, 11)", default = 7)]
    pub add_deriv: IntParam,

    #[param(name = "ADD Base Freq", range = "log(40, 2000)", default = 220.0, smooth = "exp(10)")]
    pub add_freq_hz: FloatParam,

    #[param(name = "ADD Stride", range = "discrete(1, 48)", default = 6)]
    pub add_stride: IntParam,

    #[param(name = "ADD Mule Fdbk", range = "linear(0, 88)", default = 45.0, smooth = "exp(10)")]
    pub add_aside_fb: FloatParam,

    // ── 13: ODR — Odranoel / L'oeil sans yeux (AL 5 7-Echo SVF Matrix) ──────
    #[param(name = "ODR Topology", range = "discrete(0, 3)", default = 3)]
    pub odr_topo: IntParam,

    #[param(name = "ODR Filter", range = "discrete(0, 3)", default = 0)]
    pub odr_ftype: IntParam,

    #[param(name = "ODR Length", range = "log(12, 240)", default = 68.0, unit = "ms", smooth = "exp(15)")]
    pub odr_length_ms: FloatParam,

    #[param(name = "ODR Reduction", range = "linear(10, 88)", default = 62.0, smooth = "exp(10)")]
    pub odr_reduction: FloatParam,

    #[param(name = "ODR Cutoff", range = "log(120, 12000)", default = 2800.0, smooth = "exp(10)")]
    pub odr_fc_hz: FloatParam,

    #[param(name = "ODR Separation", range = "linear(0, 100)", default = 70.0, smooth = "exp(10)")]
    pub odr_separation: FloatParam,

    // ── 14: CAE — Caelique Meatus (AL 5 Orbital SVF Chorus) ─────────────────
    #[param(name = "CAE Band", range = "discrete(0, 3)", default = 3)]
    pub cae_band: IntParam,

    #[param(name = "CAE Density", range = "discrete(2, 8)", default = 6)]
    pub cae_density: IntParam,

    #[param(name = "CAE Whirl", range = "log(0.05, 2.5)", default = 0.42, smooth = "exp(10)")]
    pub cae_whirl_hz: FloatParam,

    #[param(name = "CAE Max kHz", range = "linear(0.8, 12.0)", default = 6.5, smooth = "exp(10)")]
    pub cae_khz_max: FloatParam,

    #[param(name = "CAE Fund Gain", range = "linear(0, 100)", default = 35.0, smooth = "exp(10)")]
    pub cae_fund_gain: FloatParam,

    #[param(name = "CAE Disjoin", default = true)]
    pub cae_stereo_disjoin: BoolParam,

    // ── 15: DST — Distorquere (AL 5 6-Mode Wave-Cycle Distortion) ───────────
    #[param(name = "DST Mode", range = "discrete(0, 5)", default = 2)]
    pub dst_mode: IntParam,

    #[param(name = "DST Crest", range = "linear(0.08, 1.0)", default = 0.42, smooth = "exp(10)")]
    pub dst_crest: FloatParam,

    #[param(name = "DST Trough", range = "linear(0.08, 1.0)", default = 0.42, smooth = "exp(10)")]
    pub dst_trough: FloatParam,

    #[param(name = "DST Plateau", range = "linear(0, 100)", default = 45.0, smooth = "exp(10)")]
    pub dst_plateau: FloatParam,

    #[param(name = "DST Opaque", default = true)]
    pub dst_opaque: BoolParam,

    /// This instance's drawn Floating Function, preset label and meters.
    #[persist = "shared"]
    pub shared: Shared,
}

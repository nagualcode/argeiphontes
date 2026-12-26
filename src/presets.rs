//! Factory presets using authentic anagram preset titles extracted directly from
//! Argeïphontes Lyre 2.0.4's `MENU` resources (`MENU 128..154`) [DUMP], plus
//! homage presets for AL 1.004's resurrected `Verwechslung Kaffeetasse`.

use crate::dsp::floating_fn::{FfPresetShape, FloatingFunctionBank};
use crate::params::ArgeiphontesParams;

#[derive(Clone, Copy)]
pub struct FactoryPreset {
    pub name: &'static str,
    pub category: &'static str,
    pub comment: &'static str,
    pub ff_shape: FfPresetShape,
    // Global
    pub processor: i64,
    pub target_source: i64,
    pub target_delay_ms: f32,
    pub window: i64,
    pub ff_mode: i64,
    pub ff_rate_hz: f32,
    pub iching_hex: i64,
    pub mix: f32,
    pub output_gain: f32,
    pub synth_feed: bool,
    // DyFM
    pub dyfm_mode: i64,
    pub dyfm_carrier_oct: f32,
    pub dyfm_mod_ratio: f32,
    pub dyfm_index: f32,
    pub dyfm_wave: i64,
    pub dyfm_tuning: i64,
    pub dyfm_exp: bool,
    pub dyfm_drone: bool,
    pub dyfm_attack_ms: f32,
    pub dyfm_release_ms: f32,
    // TDE
    pub tde_flavor: i64,
    pub tde_chunk_ms: f32,
    pub tde_min_ms: f32,
    pub tde_depth: f32,
    pub tde_floor_db: f32,
    // TDM
    pub tdm_era: i64,
    pub tdm_type: i64,
    pub tdm_omega: f32,
    pub tdm_delta_emph: f32,
    pub tdm_leak: f32,
    pub tdm_ff_mod: f32,
    // MD
    pub md_era: i64,
    pub md_generations: i64,
    pub md_span_ms: f32,
    pub md_db_step: f32,
    pub md_chaos: f32,
    // VK
    pub vk_mode: i64,
    pub vk_prob_a: f32,
    pub vk_prob_b: f32,
    pub vk_spin_offset: f32,
    pub vk_spin_ratio: f32,
    // ER
    pub er_chunk_ms: f32,
    pub er_overlap_pct: f32,
    pub er_fade_pct: f32,
    pub er_ring_overlap: bool,
    pub er_random_read: bool,
    // DR
    pub dr_chunk_ms: f32,
    pub dr_prob: f32,
    pub dr_target_pct: f32,
    pub dr_smooth: bool,
    pub dr_floor_db: f32,
    // CCC
    pub ccc_fft_size: i64,
    pub ccc_diff: f32,
    pub ccc_norm_floor: f32,
    pub ccc_ir_tilt: f32,
    // RPY
    pub rpy_mode: i64,
    pub rpy_thresh: f32,
    pub rpy_tol: f32,
    pub rpy_min_run_ms: f32,
    pub rpy_smooth_splice: bool,
    // TDC
    pub tdc_chunk_ms: f32,
    pub tdc_thresh_db: f32,
    pub tdc_ratio: f32,
    pub tdc_classic_invert: bool,
    // LQ
    pub lq_grain_ms: f32,
    pub lq_op_mode: i64,
    pub lq_premix: f32,
    pub lq_stutter_prob: f32,
    pub lq_density: f32,
    // DSV (AL 3 & 5)
    pub dsv_mode: i64,
    pub dsv_rate: i64,
    pub dsv_center_hz: f32,
    pub dsv_q_pct: f32,
    pub dsv_ff_mod: f32,
    // ADD (AL 5)
    pub add_wave: i64,
    pub add_interp: i64,
    pub add_deriv: i64,
    pub add_freq_hz: f32,
    pub add_stride: i64,
    pub add_aside_fb: f32,
    // ODR (AL 5)
    pub odr_topo: i64,
    pub odr_ftype: i64,
    pub odr_length_ms: f32,
    pub odr_reduction: f32,
    pub odr_fc_hz: f32,
    pub odr_separation: f32,
    // CAE (AL 5)
    pub cae_band: i64,
    pub cae_density: i64,
    pub cae_whirl_hz: f32,
    pub cae_khz_max: f32,
    pub cae_fund_gain: f32,
    pub cae_stereo_disjoin: bool,
    // DST (AL 5)
    pub dst_mode: i64,
    pub dst_crest: f32,
    pub dst_trough: f32,
    pub dst_plateau: f32,
    pub dst_opaque: bool,
}

/// The plugin as it opens, before any preset is picked.
pub const INIT: FactoryPreset = FactoryPreset {
    name: "Init",
    category: "Time Domain Erosion",
    comment: "Default Argeiphontes Lyre state",
    ff_shape: FfPresetShape::GoldenSpiral,
    processor: 1,
    target_source: 0,
    target_delay_ms: 180.0,
    window: 4,
    ff_mode: 3,
    ff_rate_hz: 0.35,
    iching_hex: 1,
    mix: 100.0,
    output_gain: 0.0,
    synth_feed: false,
    dyfm_mode: 0,
    dyfm_carrier_oct: 5.0,
    dyfm_mod_ratio: 2.0,
    dyfm_index: 4.5,
    dyfm_wave: 0,
    dyfm_tuning: 0,
    dyfm_exp: false,
    dyfm_drone: false,
    dyfm_attack_ms: 12.0,
    dyfm_release_ms: 280.0,
    tde_flavor: 0,
    tde_chunk_ms: 140.0,
    tde_min_ms: 4.5,
    tde_depth: 85.0,
    tde_floor_db: -54.0,
    tdm_era: 0,
    tdm_type: 0,
    tdm_omega: 50.0,
    tdm_delta_emph: 0.0,
    tdm_leak: 0.888809,
    tdm_ff_mod: 25.0,
    md_era: 0,
    md_generations: 6,
    md_span_ms: 320.0,
    md_db_step: 3.0,
    md_chaos: 60.0,
    vk_mode: 2,
    vk_prob_a: 35.0,
    vk_prob_b: 35.0,
    vk_spin_offset: 240.0,
    vk_spin_ratio: 1.618,
    er_chunk_ms: 120.0,
    er_overlap_pct: 35.0,
    er_fade_pct: 15.0,
    er_ring_overlap: false,
    er_random_read: true,
    dr_chunk_ms: 80.0,
    dr_prob: 75.0,
    dr_target_pct: 65.0,
    dr_smooth: true,
    dr_floor_db: -48.0,
    ccc_fft_size: 2,
    ccc_diff: 45.0,
    ccc_norm_floor: 0.005,
    ccc_ir_tilt: 0.0,
    rpy_mode: 1,
    rpy_thresh: 0.18,
    rpy_tol: 0.08,
    rpy_min_run_ms: 6.0,
    rpy_smooth_splice: true,
    tdc_chunk_ms: 32.0,
    tdc_thresh_db: -32.0,
    tdc_ratio: 2.5,
    tdc_classic_invert: true,
    lq_grain_ms: 64.0,
    lq_op_mode: 0,
    lq_premix: 25.0,
    lq_stutter_prob: 20.0,
    lq_density: 85.0,
    dsv_mode: 0,
    dsv_rate: 2,
    dsv_center_hz: 980.0,
    dsv_q_pct: 22.0,
    dsv_ff_mod: 65.0,
    add_wave: 2,
    add_interp: 3,
    add_deriv: 7,
    add_freq_hz: 220.0,
    add_stride: 6,
    add_aside_fb: 45.0,
    odr_topo: 3,
    odr_ftype: 0,
    odr_length_ms: 68.0,
    odr_reduction: 62.0,
    odr_fc_hz: 2800.0,
    odr_separation: 70.0,
    cae_band: 3,
    cae_density: 6,
    cae_whirl_hz: 0.42,
    cae_khz_max: 6.5,
    cae_fund_gain: 35.0,
    cae_stereo_disjoin: true,
    dst_mode: 2,
    dst_crest: 0.42,
    dst_trough: 0.42,
    dst_plateau: 45.0,
    dst_opaque: true,
};

/// 37 factory presets covering all 16 engines, most of them named with Akira Rabelais's
/// exact anagram preset titles from AL 2.0.4 `MENU 128..154` [DUMP].
pub const FACTORY_PRESETS: &[FactoryPreset] = &[
    // ── Time Domain Erosion (MENU 143) ──────────────────────────────────────
    FactoryPreset {
        name: "Noisier Motion Made",
        category: "Time Domain Erosion",
        comment: "Classic Fibonacci Eroysion lifting quiet tails into crystalline dust",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 1,
        iching_hex: 18,
        mix: 88.0,
        tde_flavor: 0,
        tde_chunk_ms: 165.0,
        tde_min_ms: 4.0,
        tde_depth: 88.0,
        tde_floor_db: -54.0,
        ..INIT
    },
    FactoryPreset {
        name: "Toroid Asinine Memo",
        category: "Time Domain Erosion",
        comment: "Caustique Eroysion (.Abrade) 16-bit write-scale overdrive across Fibonacci chunks",
        ff_shape: FfPresetShape::ChaosWalk,
        processor: 1,
        iching_hex: 51,
        mix: 72.0,
        output_gain: -2.0,
        tde_flavor: 1,
        tde_chunk_ms: 110.0,
        tde_min_ms: 3.0,
        tde_depth: 76.0,
        tde_floor_db: -48.0,
        ..INIT
    },
    FactoryPreset {
        name: "Aimed Noise Monitor",
        category: "Time Domain Erosion",
        comment: "Sylcke deterministic cascade smoothing micro-transients into velvet",
        ff_shape: FfPresetShape::SineArch,
        processor: 1,
        iching_hex: 22,
        mix: 82.0,
        tde_flavor: 2,
        tde_chunk_ms: 210.0,
        tde_min_ms: 7.5,
        tde_depth: 80.0,
        tde_floor_db: -56.0,
        ..INIT
    },
    FactoryPreset {
        name: "Tiresome India Moon",
        category: "Time Domain Erosion",
        comment: "Negatif Eroysion (signed squaring x*|x|) carving sharp peaks out of silence",
        ff_shape: FfPresetShape::RampDown,
        processor: 1,
        iching_hex: 36,
        mix: 95.0,
        tde_flavor: 4,
        tde_chunk_ms: 130.0,
        tde_min_ms: 5.0,
        tde_depth: 92.0,
        tde_floor_db: -60.0,
        ..INIT
    },

    // ── Dynamic FM Synthesis (MENU 138) ─────────────────────────────────────
    FactoryPreset {
        name: "Scan Mystified Hymns",
        category: "Dynamic FM Synthesis",
        comment: "Live audio modulates the 400-point truncated DyFM carrier in 24-EDO quarter-tones",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 0,
        iching_hex: 14,
        mix: 78.0,
        dyfm_mode: 0,
        dyfm_carrier_oct: 5.25,
        dyfm_mod_ratio: 1.5,
        dyfm_index: 5.5,
        dyfm_wave: 2,
        dyfm_tuning: 1, // 24-EDO quarter-tones
        ..INIT
    },
    FactoryPreset {
        name: "Nifty Chess Dynamism",
        category: "Dynamic FM Synthesis",
        comment: "DyFM phase-modulates incoming audio using the drawn Floating Function wavetable",
        ff_shape: FfPresetShape::DualPeak,
        processor: 0,
        iching_hex: 30,
        mix: 85.0,
        dyfm_mode: 1,
        dyfm_carrier_oct: 4.5,
        dyfm_mod_ratio: core::f32::consts::PI,
        dyfm_index: 7.2,
        dyfm_wave: 5,
        dyfm_tuning: 0,
        ..INIT
    },
    FactoryPreset {
        name: "Mystic Fishy Sandmen",
        category: "Dynamic FM Synthesis",
        comment: "AL 5 SinePulse + Just Intonation Exp-FM synth driven by MIDI or input envelope",
        ff_shape: FfPresetShape::SineArch,
        processor: 0,
        iching_hex: 58,
        mix: 90.0,
        dyfm_mode: 2,
        dyfm_carrier_oct: 4.0,
        dyfm_mod_ratio: 2.756,
        dyfm_index: 5.2,
        dyfm_wave: 6, // AL 5 SinePulse!
        dyfm_tuning: 2, // AL 5 Just Intonation!
        dyfm_exp: true,
        ..INIT
    },

    // ── Time Domain Mutation (MENU 142) ─────────────────────────────────────
    FactoryPreset {
        name: "Automation Mind Time",
        category: "Time Domain Mutation",
        comment: "Polansky USI mutation blending delayed self with exact 0.888809 leaky pole",
        ff_shape: FfPresetShape::SineArch,
        processor: 2,
        target_source: 0,
        target_delay_ms: 210.0,
        iching_hex: 49,
        mix: 90.0,
        tdm_type: 0,
        tdm_omega: 56.0,
        tdm_delta_emph: 12.0,
        tdm_leak: 0.888809,
        tdm_ff_mod: 35.0,
        ..INIT
    },
    FactoryPreset {
        name: "Im Damnation Timeout",
        category: "Time Domain Mutation",
        comment: "Stochastic ISI Entreatmutation against Reversed memory with negative delta emphasis",
        ff_shape: FfPresetShape::ChaosWalk,
        processor: 2,
        target_source: 1,
        target_delay_ms: 340.0,
        iching_hex: 29,
        mix: 85.0,
        tdm_type: 1,
        tdm_omega: 48.0,
        tdm_delta_emph: -28.0,
        tdm_leak: 0.91,
        tdm_ff_mod: 45.0,
        ..INIT
    },
    FactoryPreset {
        name: "Tuned Imitation Ammo",
        category: "Time Domain Mutation",
        comment: "Linear Contour (LC) mutation driven by Internal DyFM target oscillator",
        ff_shape: FfPresetShape::DualPeak,
        processor: 2,
        target_source: 4,
        iching_hex: 42,
        mix: 82.0,
        dyfm_carrier_oct: 5.0,
        dyfm_mod_ratio: 1.414,
        dyfm_index: 3.2,
        tdm_type: 4,
        tdm_omega: 62.0,
        tdm_delta_emph: 18.0,
        tdm_leak: 0.888809,
        tdm_ff_mod: 30.0,
        ..INIT
    },

    // ── Morphological Disintegration (MENU 147) ─────────────────────────────
    FactoryPreset {
        name: "Grandiose Moonlight Pictorial",
        category: "Morphological Disintegration",
        comment: "AL 2.0.4 8-generation Golden-Ratio self-overdub disintegration with 2% fades",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 3,
        iching_hex: 20,
        mix: 88.0,
        md_era: 0,
        md_generations: 8,
        md_span_ms: 480.0,
        md_db_step: 2.5,
        md_chaos: 55.0,
        ..INIT
    },
    FactoryPreset {
        name: "Good Misanthropical Loitering",
        category: "Morphological Disintegration",
        comment: "AL 1.004 bar-napkin stochastic 5-operator derivative disintegration (>>1 integrator)",
        ff_shape: FfPresetShape::ChaosWalk,
        processor: 3,
        target_source: 1,
        target_delay_ms: 260.0,
        iching_hex: 23,
        mix: 85.0,
        md_era: 1,
        md_chaos: 74.0,
        ..INIT
    },

    // ── Verwechslung Kaffeetasse (AL 1.004 Exclusive) ───────────────────────
    FactoryPreset {
        name: "Kaffeetasse Wavefold Interleave",
        category: "Verwechslung Kaffeetasse",
        comment: "AL 1.004 Vk_Proc2 spinning (0..1000] wavefolder interleaved with raw Q15 ring mod",
        ff_shape: FfPresetShape::Sawtooth,
        processor: 4,
        target_source: 0,
        target_delay_ms: 95.0,
        iching_hex: 38,
        mix: 80.0,
        vk_mode: 2,
        vk_spin_offset: 310.0,
        vk_spin_ratio: 1.618,
        ..INIT
    },
    FactoryPreset {
        name: "Kaffeetasse Stochastic Feedback",
        category: "Verwechslung Kaffeetasse",
        comment: "AL 1.004 Vk_Proc1 1-sample feedback ring mod against Internal DyFM carrier",
        ff_shape: FfPresetShape::DualPeak,
        processor: 4,
        target_source: 4,
        iching_hex: 6,
        mix: 76.0,
        dyfm_carrier_oct: 4.5,
        dyfm_mod_ratio: 2.5,
        dyfm_index: 3.0,
        vk_mode: 1,
        vk_prob_a: 42.0,
        vk_prob_b: 38.0,
        ..INIT
    },
    FactoryPreset {
        name: "Kaffeetasse Ratio Abyss",
        category: "Verwechslung Kaffeetasse",
        comment: "AL 1.004 Vk_Proc3 ratio-injected interleaved ring modulation against Reversed memory",
        ff_shape: FfPresetShape::ChaosWalk,
        processor: 4,
        target_source: 1,
        iching_hex: 47,
        mix: 72.0,
        vk_mode: 3,
        vk_prob_a: 55.0,
        vk_spin_offset: 420.0,
        vk_spin_ratio: 2.236,
        ..INIT
    },

    // ── Eviscerator Reanimator (MENU 128) ───────────────────────────────────
    FactoryPreset {
        name: "Acrimonies To Reaver Art",
        category: "Eviscerator Reanimator",
        comment: "50/50 random-grid chunk reanimation with linear trapezoidal fades",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 5,
        ff_mode: 3,
        ff_rate_hz: 0.45,
        iching_hex: 56,
        mix: 92.0,
        er_chunk_ms: 145.0,
        er_overlap_pct: 42.0,
        er_fade_pct: 18.0,
        er_ring_overlap: false,
        er_random_read: true,
        ..INIT
    },
    FactoryPreset {
        name: "Somniative Carte Roarer",
        category: "Eviscerator Reanimator",
        comment: "Signature ChunkRingOverlap ((a*b)>>12 / >>4) glassy bit-step overload seams",
        ff_shape: FfPresetShape::DualPeak,
        processor: 5,
        ff_mode: 4,
        ff_rate_hz: 0.8,
        iching_hex: 28,
        mix: 84.0,
        er_chunk_ms: 92.0,
        er_overlap_pct: 55.0,
        er_fade_pct: 12.0,
        er_ring_overlap: true,
        er_random_read: true,
        ..INIT
    },

    // ── Dynamic Reamplitudedingly (MENU 145) ────────────────────────────────
    FactoryPreset {
        name: "Empirically Demanding Duty",
        category: "Dynamic Reamplitudedingly",
        comment: "Floating Function amplitude contour with 10% smoothed chunk normalization",
        ff_shape: FfPresetShape::SineArch,
        processor: 6,
        ff_mode: 3,
        ff_rate_hz: 0.65,
        iching_hex: 60,
        mix: 100.0,
        dr_chunk_ms: 72.0,
        dr_prob: 85.0,
        dr_target_pct: 72.0,
        dr_smooth: true,
        dr_floor_db: -48.0,
        ..INIT
    },

    // ── Convolved Concatenation (MENU 154) ──────────────────────────────────
    FactoryPreset {
        name: "Connotate Nonvocal Vedic",
        category: "Convolved Concatenation",
        comment: "1024-pt FFT self-convolution through Akira's Rabelais stochastic S&H window",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 7,
        target_source: 0,
        target_delay_ms: 140.0,
        window: 3, // Rabelais!
        iching_hex: 61,
        mix: 86.0,
        ccc_fft_size: 2,
        ccc_diff: 38.0,
        ccc_norm_floor: 0.005,
        ccc_ir_tilt: 18.0,
        ..INIT
    },
    FactoryPreset {
        name: "Concave Vindaloo Content",
        category: "Convolved Concatenation",
        comment: "2048-pt FFT convolution with Reversed memory through Carte white-noise window",
        ff_shape: FfPresetShape::DualPeak,
        processor: 7,
        target_source: 1,
        target_delay_ms: 280.0,
        window: 2, // Carte!
        iching_hex: 50,
        mix: 80.0,
        ccc_fft_size: 3,
        ccc_diff: 25.0,
        ccc_norm_floor: 0.005,
        ccc_ir_tilt: -15.0,
        ..INIT
    },

    // ── Replacementinglyed (MENU 146) ───────────────────────────────────────
    FactoryPreset {
        name: "Leapingly Decrement",
        category: "Replacementinglyed",
        comment: "Replaces peaks above threshold with Reversed memory slices",
        ff_shape: FfPresetShape::RampDown,
        processor: 8,
        target_source: 1,
        target_delay_ms: 220.0,
        iching_hex: 43,
        mix: 100.0,
        rpy_mode: 1,
        rpy_thresh: 0.14,
        rpy_tol: 0.05,
        rpy_min_run_ms: 4.5,
        rpy_smooth_splice: true,
        ..INIT
    },

    // ── Time Domain Compression (MENU 150) ──────────────────────────────────
    FactoryPreset {
        name: "Composition Armed Mines",
        category: "Time Domain Compression",
        comment: "Authentic AL 2.0.4 Gain_tdc inverted logarithmic fold (|x|^(1/R) - 1.0)",
        ff_shape: FfPresetShape::Sawtooth,
        processor: 9,
        iching_hex: 21,
        mix: 78.0,
        tdc_chunk_ms: 28.0,
        tdc_thresh_db: -36.0,
        tdc_ratio: 2.8,
        tdc_classic_invert: true,
        ..INIT
    },

    // ── Lobster Quadrille (MENU 129) ────────────────────────────────────────
    FactoryPreset {
        name: "Bold Tellheart Quires",
        category: "Lobster Quadrille",
        comment: "Full 21-operator stochastic granular sea-dance with adaptive fades & stutter",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 10,
        ff_mode: 4,
        ff_rate_hz: 0.7,
        iching_hex: 58,
        mix: 92.0,
        lq_grain_ms: 68.0,
        lq_op_mode: 0,
        lq_premix: 32.0,
        lq_stutter_prob: 22.0,
        lq_density: 90.0,
        ..INIT
    },
    FactoryPreset {
        name: "Shattered Liquor Bell",
        category: "Lobster Quadrille",
        comment: "Tight micro-grains locked on expanding ping-pong stutter (#10) with heavy pre-mix",
        ff_shape: FfPresetShape::ChaosWalk,
        processor: 10,
        ff_mode: 2,
        ff_rate_hz: 1.4,
        iching_hex: 59,
        mix: 88.0,
        lq_grain_ms: 42.0,
        lq_op_mode: 11, // Op #10: Expanding Ping-Pong Stutter
        lq_premix: 55.0,
        lq_stutter_prob: 40.0,
        lq_density: 100.0,
        ..INIT
    },

    // ── Playable MIDI Synth + FX Hybrids (AUv2 aumf / 8-Voice DyFM -> FX) ───
    FactoryPreset {
        name: "Scythes Infamy Minds",
        category: "MIDI Synth",
        comment: "8-voice polyphonic DyFM glass bell synthesizer with lush attack & release",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 0,
        iching_hex: 1,
        mix: 100.0,
        dyfm_mode: 2,
        dyfm_carrier_oct: 5.0,
        dyfm_mod_ratio: 2.756,
        dyfm_index: 4.2,
        dyfm_wave: 2,
        dyfm_attack_ms: 38.0,
        dyfm_release_ms: 720.0,
        ..INIT
    },
    FactoryPreset {
        name: "Minor Emotion Ideas",
        category: "MIDI Synth",
        comment: "8-voice DyFM chords routed through TDE Fibonacci Eroysion (Synth -> FX)",
        ff_shape: FfPresetShape::SineArch,
        processor: 1,
        iching_hex: 14,
        mix: 90.0,
        synth_feed: true,
        dyfm_mode: 2,
        dyfm_mod_ratio: 1.5,
        dyfm_index: 3.6,
        dyfm_wave: 1,
        dyfm_attack_ms: 45.0,
        dyfm_release_ms: 850.0,
        tde_flavor: 0,
        tde_chunk_ms: 150.0,
        tde_min_ms: 5.0,
        tde_depth: 82.0,
        ..INIT
    },
    FactoryPreset {
        name: "Marigold Replication Shooting",
        category: "MIDI Synth",
        comment: "8-voice DyFM vocal formant synth routed into 8-generation Golden-Ratio MD",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 3,
        iching_hex: 20,
        mix: 92.0,
        synth_feed: true,
        dyfm_mode: 2,
        dyfm_mod_ratio: 2.0,
        dyfm_index: 3.8,
        dyfm_wave: 3,
        dyfm_attack_ms: 60.0,
        dyfm_release_ms: 1100.0,
        md_era: 0,
        md_generations: 8,
        md_span_ms: 460.0,
        md_db_step: 2.8,
        md_chaos: 52.0,
        ..INIT
    },
    FactoryPreset {
        name: "Convent Catenoid Volcano",
        category: "MIDI Synth",
        comment: "8-voice DyFM FF-Table synth convolved in real time through CCC Rabelais window",
        ff_shape: FfPresetShape::DualPeak,
        processor: 7,
        target_source: 0,
        target_delay_ms: 160.0,
        window: 3, // Rabelais S&H
        iching_hex: 50,
        mix: 86.0,
        synth_feed: true,
        dyfm_mode: 2,
        dyfm_mod_ratio: 1.618,
        dyfm_index: 5.2,
        dyfm_wave: 5, // Live Floating Function table!
        dyfm_attack_ms: 25.0,
        dyfm_release_ms: 900.0,
        ccc_fft_size: 2,
        ccc_diff: 35.0,
        ccc_ir_tilt: 15.0,
        ..INIT
    },
    FactoryPreset {
        name: "Just Intonation Starlight",
        category: "MIDI Synth",
        comment: "8-voice AL 5 Just-Intonation SinePulse Exp-FM routed into 7-Echo Odranoel Labyrinth",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 13,
        iching_hex: 11,
        mix: 82.0,
        synth_feed: true,
        dyfm_mode: 2,
        dyfm_mod_ratio: 1.5,
        dyfm_index: 2.8,
        dyfm_wave: 6, // SinePulse AL5
        dyfm_tuning: 2, // Just Intonation
        dyfm_exp: true,
        dyfm_attack_ms: 55.0,
        dyfm_release_ms: 1200.0,
        odr_topo: 3,
        odr_ftype: 0,
        odr_length_ms: 82.0,
        odr_reduction: 68.0,
        odr_fc_hz: 3200.0,
        odr_separation: 85.0,
        ..INIT
    },

    // ── Era AL 3 & AL 5 Curated Expansion ───────────────────────────────────
    FactoryPreset {
        name: "Dark Backward Abisme",
        category: "Time Domain Mutation",
        comment: "AL 3/5 Genetic Algorithm golden-ratio Lock/Key crossover with Tuned Noise Target",
        ff_shape: FfPresetShape::ChaosWalk,
        processor: 2,
        target_source: 5, // AL 5 Tuned Noise!
        ff_rate_hz: 0.65,
        iching_hex: 49,
        mix: 92.0,
        tdm_era: 1, // AL 3/5 Genetic!
        tdm_type: 1,
        tdm_omega: 68.0,
        tdm_delta_emph: 35.0,
        tdm_leak: 0.92,
        tdm_ff_mod: 40.0,
        ..INIT
    },
    FactoryPreset {
        name: "Roofes With Great Crests",
        category: "Dynamic State Veryabyll",
        comment: "AL 3/5 5x oversampled resonant Bandpass Chamberlin SVF sculpted by Floating Function",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 11,
        ff_rate_hz: 0.48,
        iching_hex: 57,
        mix: 94.0,
        dsv_mode: 2, // Band Pass
        dsv_rate: 4, // 5x oversampled
        dsv_center_hz: 1150.0,
        dsv_q_pct: 14.0,
        dsv_ff_mod: 78.0,
        ..INIT
    },
    FactoryPreset {
        name: "The Art Of Nombryng",
        category: "Addycyon",
        comment: "AL 5 Just-Intonation SinePulse 6-partial harmonic cloud + Hermite decimator + MuleDelay",
        ff_shape: FfPresetShape::SineArch,
        processor: 12,
        ff_rate_hz: 0.24,
        iching_hex: 42,
        mix: 86.0,
        add_wave: 2, // SinePulse
        add_interp: 3, // Hermite
        add_deriv: 7, // 3:2 Perfect Fifth JI
        add_freq_hz: 220.0,
        add_stride: 7,
        add_aside_fb: 54.0,
        ..INIT
    },
    FactoryPreset {
        name: "La Femme Cent Tetes",
        category: "Odranoel",
        comment: "AL 5 L'oeil sans yeux 7-Echo prime Labyrinth with warm in-loop LP SVF diffusion",
        ff_shape: FfPresetShape::GoldenSpiral,
        processor: 13,
        ff_rate_hz: 0.16,
        iching_hex: 63,
        mix: 76.0,
        odr_topo: 3, // 7-Echo Labyrinth
        odr_ftype: 0, // LP
        odr_length_ms: 95.0,
        odr_reduction: 68.0,
        odr_fc_hz: 2600.0,
        odr_separation: 82.0,
        ..INIT
    },
    FactoryPreset {
        name: "Savez-Vous Planter Les Choux",
        category: "Odranoel",
        comment: "AL 5 4-Echo differential parallel/series matrix with crisp bandpass SVF echoes",
        ff_shape: FfPresetShape::DualPeak,
        processor: 13,
        ff_rate_hz: 0.55,
        iching_hex: 30,
        mix: 72.0,
        odr_topo: 0, // 4-Echo Diff
        odr_ftype: 2, // BP
        odr_length_ms: 48.0,
        odr_reduction: 58.0,
        odr_fc_hz: 1850.0,
        odr_separation: 65.0,
        ..INIT
    },
    FactoryPreset {
        name: "Surgentia Sidera Dicent",
        category: "Caelique",
        comment: "AL 5 6-voice orbiting resonant SVF chorus with quadrature stereo channel disjunction",
        ff_shape: FfPresetShape::SineArch,
        processor: 14,
        ff_rate_hz: 0.22,
        iching_hex: 1,
        mix: 88.0,
        cae_band: 3, // Full Orbit
        cae_density: 6,
        cae_whirl_hz: 0.38,
        cae_khz_max: 6.8,
        cae_fund_gain: 35.0,
        cae_stereo_disjoin: true,
        ..INIT
    },
    FactoryPreset {
        name: "Les Papillons Chantent",
        category: "Distorquere",
        comment: "AL 5 wave-cycle foldback + Akira's butterfly transfer curve x*|x - 1.0|",
        ff_shape: FfPresetShape::RampDown,
        processor: 15,
        ff_rate_hz: 0.42,
        iching_hex: 51,
        mix: 88.0,
        dst_mode: 2, // Papillons
        dst_crest: 0.38,
        dst_trough: 0.46,
        dst_plateau: 52.0,
        dst_opaque: true,
        ..INIT
    },
    FactoryPreset {
        name: "Loplop L'Hirondelle",
        category: "Distorquere",
        comment: "AL 5 dual parallel 2x-oversampled SVF wave-cycle distortion with peak rescaling",
        ff_shape: FfPresetShape::DualPeak,
        processor: 15,
        ff_rate_hz: 0.31,
        iching_hex: 38,
        mix: 84.0,
        dst_mode: 5, // Loplop SVF
        dst_crest: 0.55,
        dst_trough: 0.32,
        dst_plateau: 62.0,
        dst_opaque: true,
        ..INIT
    },
];

/// The preset an index stands for; anything past the bank is [`INIT`].
pub fn preset_at(index: usize) -> &'static FactoryPreset {
    FACTORY_PRESETS.get(index).unwrap_or(&INIT)
}

pub fn apply_preset(
    params: &ArgeiphontesParams,
    preset: &FactoryPreset,
    ff_bank: Option<&FloatingFunctionBank>,
) {
    params.processor.set_value(preset.processor);
    params.target_source.set_value(preset.target_source);
    params.target_delay_ms.set_value(preset.target_delay_ms as f64);
    params.window.set_value(preset.window);
    params.ff_mode.set_value(preset.ff_mode);
    params.ff_rate_hz.set_value(preset.ff_rate_hz as f64);
    params.iching_hex.set_value(preset.iching_hex);
    params.freeze.set_value(false);
    params.panic.set_value(false);
    params.mix.set_value(preset.mix as f64);
    params.output_gain.set_value(preset.output_gain as f64);
    params.synth_feed.set_value(preset.synth_feed);

    params.dyfm_mode.set_value(preset.dyfm_mode);
    params.dyfm_carrier_oct.set_value(preset.dyfm_carrier_oct as f64);
    params.dyfm_mod_ratio.set_value(preset.dyfm_mod_ratio as f64);
    params.dyfm_index.set_value(preset.dyfm_index as f64);
    params.dyfm_wave.set_value(preset.dyfm_wave);
    params.dyfm_tuning.set_value(preset.dyfm_tuning);
    params.dyfm_exp.set_value(preset.dyfm_exp);
    params.dyfm_drone.set_value(preset.dyfm_drone);
    params.dyfm_attack_ms.set_value(preset.dyfm_attack_ms as f64);
    params.dyfm_release_ms.set_value(preset.dyfm_release_ms as f64);

    params.tde_flavor.set_value(preset.tde_flavor);
    params.tde_chunk_ms.set_value(preset.tde_chunk_ms as f64);
    params.tde_min_ms.set_value(preset.tde_min_ms as f64);
    params.tde_depth.set_value(preset.tde_depth as f64);
    params.tde_floor_db.set_value(preset.tde_floor_db as f64);

    params.tdm_era.set_value(preset.tdm_era);
    params.tdm_type.set_value(preset.tdm_type);
    params.tdm_omega.set_value(preset.tdm_omega as f64);
    params.tdm_delta_emph.set_value(preset.tdm_delta_emph as f64);
    params.tdm_leak.set_value(preset.tdm_leak as f64);
    params.tdm_ff_mod.set_value(preset.tdm_ff_mod as f64);

    params.md_era.set_value(preset.md_era);
    params.md_generations.set_value(preset.md_generations);
    params.md_span_ms.set_value(preset.md_span_ms as f64);
    params.md_db_step.set_value(preset.md_db_step as f64);
    params.md_chaos.set_value(preset.md_chaos as f64);

    params.vk_mode.set_value(preset.vk_mode);
    params.vk_prob_a.set_value(preset.vk_prob_a as f64);
    params.vk_prob_b.set_value(preset.vk_prob_b as f64);
    params.vk_spin_offset.set_value(preset.vk_spin_offset as f64);
    params.vk_spin_ratio.set_value(preset.vk_spin_ratio as f64);

    params.er_chunk_ms.set_value(preset.er_chunk_ms as f64);
    params.er_overlap_pct.set_value(preset.er_overlap_pct as f64);
    params.er_fade_pct.set_value(preset.er_fade_pct as f64);
    params.er_ring_overlap.set_value(preset.er_ring_overlap);
    params.er_random_read.set_value(preset.er_random_read);

    params.dr_chunk_ms.set_value(preset.dr_chunk_ms as f64);
    params.dr_prob.set_value(preset.dr_prob as f64);
    params.dr_target_pct.set_value(preset.dr_target_pct as f64);
    params.dr_smooth.set_value(preset.dr_smooth);
    params.dr_floor_db.set_value(preset.dr_floor_db as f64);

    params.ccc_fft_size.set_value(preset.ccc_fft_size);
    params.ccc_diff.set_value(preset.ccc_diff as f64);
    params.ccc_norm_floor.set_value(preset.ccc_norm_floor as f64);
    params.ccc_ir_tilt.set_value(preset.ccc_ir_tilt as f64);

    params.rpy_mode.set_value(preset.rpy_mode);
    params.rpy_thresh.set_value(preset.rpy_thresh as f64);
    params.rpy_tol.set_value(preset.rpy_tol as f64);
    params.rpy_min_run_ms.set_value(preset.rpy_min_run_ms as f64);
    params.rpy_smooth_splice.set_value(preset.rpy_smooth_splice);

    params.tdc_chunk_ms.set_value(preset.tdc_chunk_ms as f64);
    params.tdc_thresh_db.set_value(preset.tdc_thresh_db as f64);
    params.tdc_ratio.set_value(preset.tdc_ratio as f64);
    params.tdc_classic_invert.set_value(preset.tdc_classic_invert);

    params.lq_grain_ms.set_value(preset.lq_grain_ms as f64);
    params.lq_op_mode.set_value(preset.lq_op_mode);
    params.lq_premix.set_value(preset.lq_premix as f64);
    params.lq_stutter_prob.set_value(preset.lq_stutter_prob as f64);
    params.lq_density.set_value(preset.lq_density as f64);

    params.dsv_mode.set_value(preset.dsv_mode);
    params.dsv_rate.set_value(preset.dsv_rate);
    params.dsv_center_hz.set_value(preset.dsv_center_hz as f64);
    params.dsv_q_pct.set_value(preset.dsv_q_pct as f64);
    params.dsv_ff_mod.set_value(preset.dsv_ff_mod as f64);

    params.add_wave.set_value(preset.add_wave);
    params.add_interp.set_value(preset.add_interp);
    params.add_deriv.set_value(preset.add_deriv);
    params.add_freq_hz.set_value(preset.add_freq_hz as f64);
    params.add_stride.set_value(preset.add_stride);
    params.add_aside_fb.set_value(preset.add_aside_fb as f64);

    params.odr_topo.set_value(preset.odr_topo);
    params.odr_ftype.set_value(preset.odr_ftype);
    params.odr_length_ms.set_value(preset.odr_length_ms as f64);
    params.odr_reduction.set_value(preset.odr_reduction as f64);
    params.odr_fc_hz.set_value(preset.odr_fc_hz as f64);
    params.odr_separation.set_value(preset.odr_separation as f64);

    params.cae_band.set_value(preset.cae_band);
    params.cae_density.set_value(preset.cae_density);
    params.cae_whirl_hz.set_value(preset.cae_whirl_hz as f64);
    params.cae_khz_max.set_value(preset.cae_khz_max as f64);
    params.cae_fund_gain.set_value(preset.cae_fund_gain as f64);
    params.cae_stereo_disjoin.set_value(preset.cae_stereo_disjoin);

    params.dst_mode.set_value(preset.dst_mode);
    params.dst_crest.set_value(preset.dst_crest as f64);
    params.dst_trough.set_value(preset.dst_trough as f64);
    params.dst_plateau.set_value(preset.dst_plateau as f64);
    params.dst_opaque.set_value(preset.dst_opaque);

    if let Some(ff) = ff_bank {
        ff.load_preset(preset.ff_shape);
    }
}

/// Format a preset as a `cargo-truce 6.3` `.preset` TOML file.
pub fn preset_to_toml(index: usize, preset: &FactoryPreset) -> String {
    let b = |v: bool| -> u8 { if v { 1 } else { 0 } };
    format!(
        r#"uuid = "A86E1F07-2004-4000-8000-{uuid_tail:012X}"
name = "{name}"
category = "{category}"
author = "Jardim Sonoro"
comment = "{comment}"

[params]
processor = {processor}
target_source = {target_source}
target_delay_ms = {target_delay_ms:.4}
window = {window}
ff_mode = {ff_mode}
ff_rate_hz = {ff_rate_hz:.4}
iching_hex = {iching_hex}
freeze = 0
mix = {mix:.4}
output_gain = {output_gain:.4}
panic = 0
theme = 0
synth_feed = {synth_feed}
dyfm_mode = {dyfm_mode}
dyfm_carrier_oct = {dyfm_carrier_oct:.4}
dyfm_mod_ratio = {dyfm_mod_ratio:.4}
dyfm_index = {dyfm_index:.4}
dyfm_wave = {dyfm_wave}
dyfm_tuning = {dyfm_tuning}
dyfm_exp = {dyfm_exp}
dyfm_drone = {dyfm_drone}
dyfm_attack_ms = {dyfm_attack_ms:.4}
dyfm_release_ms = {dyfm_release_ms:.4}
tde_flavor = {tde_flavor}
tde_chunk_ms = {tde_chunk_ms:.4}
tde_min_ms = {tde_min_ms:.4}
tde_depth = {tde_depth:.4}
tde_floor_db = {tde_floor_db:.4}
tdm_era = {tdm_era}
tdm_type = {tdm_type}
tdm_omega = {tdm_omega:.4}
tdm_delta_emph = {tdm_delta_emph:.4}
tdm_leak = {tdm_leak:.6}
tdm_ff_mod = {tdm_ff_mod:.4}
md_era = {md_era}
md_generations = {md_generations}
md_span_ms = {md_span_ms:.4}
md_db_step = {md_db_step:.4}
md_chaos = {md_chaos:.4}
vk_mode = {vk_mode}
vk_prob_a = {vk_prob_a:.4}
vk_prob_b = {vk_prob_b:.4}
vk_spin_offset = {vk_spin_offset:.4}
vk_spin_ratio = {vk_spin_ratio:.4}
er_chunk_ms = {er_chunk_ms:.4}
er_overlap_pct = {er_overlap_pct:.4}
er_fade_pct = {er_fade_pct:.4}
er_ring_overlap = {er_ring_overlap}
er_random_read = {er_random_read}
dr_chunk_ms = {dr_chunk_ms:.4}
dr_prob = {dr_prob:.4}
dr_target_pct = {dr_target_pct:.4}
dr_smooth = {dr_smooth}
dr_floor_db = {dr_floor_db:.4}
ccc_fft_size = {ccc_fft_size}
ccc_diff = {ccc_diff:.4}
ccc_norm_floor = {ccc_norm_floor:.6}
ccc_ir_tilt = {ccc_ir_tilt:.4}
rpy_mode = {rpy_mode}
rpy_thresh = {rpy_thresh:.4}
rpy_tol = {rpy_tol:.4}
rpy_min_run_ms = {rpy_min_run_ms:.4}
rpy_smooth_splice = {rpy_smooth_splice}
tdc_chunk_ms = {tdc_chunk_ms:.4}
tdc_thresh_db = {tdc_thresh_db:.4}
tdc_ratio = {tdc_ratio:.4}
tdc_classic_invert = {tdc_classic_invert}
lq_grain_ms = {lq_grain_ms:.4}
lq_op_mode = {lq_op_mode}
lq_premix = {lq_premix:.4}
lq_stutter_prob = {lq_stutter_prob:.4}
lq_density = {lq_density:.4}
dsv_mode = {dsv_mode}
dsv_rate = {dsv_rate}
dsv_center_hz = {dsv_center_hz:.4}
dsv_q_pct = {dsv_q_pct:.4}
dsv_ff_mod = {dsv_ff_mod:.4}
add_wave = {add_wave}
add_interp = {add_interp}
add_deriv = {add_deriv}
add_freq_hz = {add_freq_hz:.4}
add_stride = {add_stride}
add_aside_fb = {add_aside_fb:.4}
odr_topo = {odr_topo}
odr_ftype = {odr_ftype}
odr_length_ms = {odr_length_ms:.4}
odr_reduction = {odr_reduction:.4}
odr_fc_hz = {odr_fc_hz:.4}
odr_separation = {odr_separation:.4}
cae_band = {cae_band}
cae_density = {cae_density}
cae_whirl_hz = {cae_whirl_hz:.4}
cae_khz_max = {cae_khz_max:.4}
cae_fund_gain = {cae_fund_gain:.4}
cae_stereo_disjoin = {cae_stereo_disjoin}
dst_mode = {dst_mode}
dst_crest = {dst_crest:.4}
dst_trough = {dst_trough:.4}
dst_plateau = {dst_plateau:.4}
dst_opaque = {dst_opaque}
"#,
        uuid_tail = index + 1,
        name = preset.name,
        category = preset.category,
        comment = preset.comment,
        processor = preset.processor,
        target_source = preset.target_source,
        target_delay_ms = preset.target_delay_ms,
        window = preset.window,
        ff_mode = preset.ff_mode,
        ff_rate_hz = preset.ff_rate_hz,
        iching_hex = preset.iching_hex,
        mix = preset.mix,
        output_gain = preset.output_gain,
        synth_feed = b(preset.synth_feed),
        dyfm_mode = preset.dyfm_mode,
        dyfm_carrier_oct = preset.dyfm_carrier_oct,
        dyfm_mod_ratio = preset.dyfm_mod_ratio,
        dyfm_index = preset.dyfm_index,
        dyfm_wave = preset.dyfm_wave,
        dyfm_tuning = preset.dyfm_tuning,
        dyfm_exp = b(preset.dyfm_exp),
        dyfm_drone = b(preset.dyfm_drone),
        dyfm_attack_ms = preset.dyfm_attack_ms,
        dyfm_release_ms = preset.dyfm_release_ms,
        tde_flavor = preset.tde_flavor,
        tde_chunk_ms = preset.tde_chunk_ms,
        tde_min_ms = preset.tde_min_ms,
        tde_depth = preset.tde_depth,
        tde_floor_db = preset.tde_floor_db,
        tdm_era = preset.tdm_era,
        tdm_type = preset.tdm_type,
        tdm_omega = preset.tdm_omega,
        tdm_delta_emph = preset.tdm_delta_emph,
        tdm_leak = preset.tdm_leak,
        tdm_ff_mod = preset.tdm_ff_mod,
        md_era = preset.md_era,
        md_generations = preset.md_generations,
        md_span_ms = preset.md_span_ms,
        md_db_step = preset.md_db_step,
        md_chaos = preset.md_chaos,
        vk_mode = preset.vk_mode,
        vk_prob_a = preset.vk_prob_a,
        vk_prob_b = preset.vk_prob_b,
        vk_spin_offset = preset.vk_spin_offset,
        vk_spin_ratio = preset.vk_spin_ratio,
        er_chunk_ms = preset.er_chunk_ms,
        er_overlap_pct = preset.er_overlap_pct,
        er_fade_pct = preset.er_fade_pct,
        er_ring_overlap = b(preset.er_ring_overlap),
        er_random_read = b(preset.er_random_read),
        dr_chunk_ms = preset.dr_chunk_ms,
        dr_prob = preset.dr_prob,
        dr_target_pct = preset.dr_target_pct,
        dr_smooth = b(preset.dr_smooth),
        dr_floor_db = preset.dr_floor_db,
        ccc_fft_size = preset.ccc_fft_size,
        ccc_diff = preset.ccc_diff,
        ccc_norm_floor = preset.ccc_norm_floor,
        ccc_ir_tilt = preset.ccc_ir_tilt,
        rpy_mode = preset.rpy_mode,
        rpy_thresh = preset.rpy_thresh,
        rpy_tol = preset.rpy_tol,
        rpy_min_run_ms = preset.rpy_min_run_ms,
        rpy_smooth_splice = b(preset.rpy_smooth_splice),
        tdc_chunk_ms = preset.tdc_chunk_ms,
        tdc_thresh_db = preset.tdc_thresh_db,
        tdc_ratio = preset.tdc_ratio,
        tdc_classic_invert = b(preset.tdc_classic_invert),
        lq_grain_ms = preset.lq_grain_ms,
        lq_op_mode = preset.lq_op_mode,
        lq_premix = preset.lq_premix,
        lq_stutter_prob = preset.lq_stutter_prob,
        lq_density = preset.lq_density,
        dsv_mode = preset.dsv_mode,
        dsv_rate = preset.dsv_rate,
        dsv_center_hz = preset.dsv_center_hz,
        dsv_q_pct = preset.dsv_q_pct,
        dsv_ff_mod = preset.dsv_ff_mod,
        add_wave = preset.add_wave,
        add_interp = preset.add_interp,
        add_deriv = preset.add_deriv,
        add_freq_hz = preset.add_freq_hz,
        add_stride = preset.add_stride,
        add_aside_fb = preset.add_aside_fb,
        odr_topo = preset.odr_topo,
        odr_ftype = preset.odr_ftype,
        odr_length_ms = preset.odr_length_ms,
        odr_reduction = preset.odr_reduction,
        odr_fc_hz = preset.odr_fc_hz,
        odr_separation = preset.odr_separation,
        cae_band = preset.cae_band,
        cae_density = preset.cae_density,
        cae_whirl_hz = preset.cae_whirl_hz,
        cae_khz_max = preset.cae_khz_max,
        cae_fund_gain = preset.cae_fund_gain,
        cae_stereo_disjoin = b(preset.cae_stereo_disjoin),
        dst_mode = preset.dst_mode,
        dst_crest = preset.dst_crest,
        dst_trough = preset.dst_trough,
        dst_plateau = preset.dst_plateau,
        dst_opaque = b(preset.dst_opaque),
    )
}

//! Quality-gate, white-box DSP verification, RT-safety, and offscreen GUI screenshot
//! tests for Argeïphontes Lyre (following Jardim Sonoro `quality-gates.md` & `responsive-gui.md`).

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use truce::prelude::*;
use truce_core::PluginRuntime;
use truce_core::events::{Event, EventBody, EventList};
use truce_core::state::{restore_plugin, snapshot_plugin};
use truce_test::BlockRunner;

use crate::dsp::addycyon::{JUST_INTONATION_RATIOS, eval_al5_wave, interp_4way};
use crate::dsp::ccc::calc_differential;
use crate::dsp::distorquere::{foldback, sixteensweet_sample};
use crate::dsp::dsv::{ChamberlinSvf, SvfBank};
use crate::dsp::dyfm::{DyFmProcessor, DyFmSettings};
use crate::dsp::er::chunk_ring_overlap_sample;
use crate::dsp::fastmath;
use crate::dsp::fft::{MAX_FFT_SIZE, Radix2Fft};
use crate::dsp::floating_fn::{FF_KNOTS, FfMode, FfPresetShape, FloatingFunctionBank, eval_quereechungke};
use crate::dsp::iching::hexagram;
use crate::dsp::lq::LqProcessor;
use crate::dsp::rng::KatunRng;
use crate::dsp::tdc::TdcProcessor;
use crate::dsp::tde::TdeProcessor;
use crate::dsp::vk::VkProcessor;
use crate::dsp::windows::{WindowType, fill_window};
use crate::dsp::{ArgeiphontesEngine, UiTelemetry};
use crate::params::{ArgeiphontesParams, NUM_PROCESSORS};
use crate::presets::{FACTORY_PRESETS, apply_preset};
use crate::ui::LayoutMode;

fn make_sine_block(len: usize, freq: f32, sr: f32, phase0: f32) -> Vec<f32> {
    (0..len)
        .map(|i| 0.4 * (phase0 + core::f32::consts::TAU * freq * (i as f32) / sr).sin())
        .collect()
}

// ── 1. Plugin Metadata, Buses, and State Safety ─────────────────────────────

#[test]
fn info_and_buses_are_valid() {
    let info = <crate::Plugin as PluginRuntime>::info();
    assert!(!info.name.is_empty());
    assert!(
        info.accepts_midi_in,
        "plugin must accept MIDI input (AUv2 aumf MIDI-Controlled Effect)"
    );
    let buses = <crate::Plugin as PluginRuntime>::bus_layouts();
    assert!(!buses.is_empty());

    let params = ArgeiphontesParams::default();
    let infos = params.param_infos();
    assert!(
        infos.len() >= 90,
        "expected full 16-engine (AL 1-5) + polyphonic MIDI parameter surface, got {}",
        infos.len()
    );
    for p in &infos {
        assert!(p.default_plain.is_finite(), "param {} default not finite", p.name);
    }
}

#[test]
fn state_round_trips_and_survives_garbage() {
    let p1 = <crate::Plugin as PluginExport>::create();
    apply_preset(p1.params(), &FACTORY_PRESETS[7], None);
    let infos = p1.params().param_infos();
    let saved: Vec<(u32, f64)> = infos
        .iter()
        .map(|i| (i.id, p1.params().get_normalized(i.id).unwrap_or(0.0)))
        .collect();

    let mut p2 = <crate::Plugin as PluginExport>::create();
    for &(id, v) in &saved {
        p2.params().set_normalized(id, v);
    }
    assert_eq!(p2.params().processor.value(), FACTORY_PRESETS[7].processor);
    assert!((p2.params().tdm_omega.value() - FACTORY_PRESETS[7].tdm_omega).abs() < 0.2);

    // Must survive corrupt state bytes without panicking
    let garbage = [0xFFu8, 0x00, 0xDE, 0xAD, 0xBE, 0xEF, 0x19, 0x97, 0x20, 0x04];
    let _ = p2.load_state(&garbage);
}

#[test]
fn a_project_reopens_with_the_drawn_curve_and_the_preset_name() {
    let mut saved = <crate::Plugin as PluginExport>::create();
    saved.init();
    let shared = &saved.params().shared;
    for i in 0..FF_KNOTS {
        shared.ff.set_knot(i, i as f32 / 63.0);
    }
    shared.preset.store(7, Ordering::Relaxed);
    let bytes = snapshot_plugin(&saved);

    let mut reopened = <crate::Plugin as PluginExport>::create();
    reopened.init();
    restore_plugin(&mut reopened, &bytes).expect("restore");
    let back = &reopened.params().shared;
    for i in 0..FF_KNOTS {
        assert_eq!(back.ff.get_knot(i), i as f32 / 63.0, "knot {i}");
    }
    assert_eq!(back.preset.load(Ordering::Relaxed), 7);
}

#[test]
fn two_instances_do_not_draw_on_each_other() {
    let a = <crate::Plugin as PluginExport>::create();
    let b = <crate::Plugin as PluginExport>::create();
    let before = b.params().shared.ff.snapshot();
    a.params().shared.ff.load_preset(FfPresetShape::Sawtooth);
    assert_ne!(a.params().shared.ff.snapshot(), before);
    assert_eq!(b.params().shared.ff.snapshot(), before);
}

// ── 2. Audio Safety & Real-Time Allocation Gates ────────────────────────────

#[test]
fn untouched_it_is_quiet() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    let zeros = vec![0.0_f32; 512];
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    for proc_idx in 0..NUM_PROCESSORS {
        params.processor.set_value(proc_idx as i64);
        engine.reset();
        for _ in 0..6 {
            engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, None);
            for &s in out_l.iter().chain(out_r.iter()) {
                assert!(
                    s.abs() < 1e-6,
                    "expected silence on zero input for proc {proc_idx}, got {s}"
                );
            }
        }
    }
}

#[test]
fn a_bad_sample_from_the_host_does_not_silence_the_plugin() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    let mut sig = make_sine_block(512, 220.0, 48000.0, 0.0);
    sig[10] = f32::NAN;
    sig[20] = f32::INFINITY;
    sig[30] = f32::NEG_INFINITY;
    let clean = make_sine_block(512, 220.0, 48000.0, 0.0);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    for proc_idx in 0..NUM_PROCESSORS {
        params.processor.set_value(proc_idx as i64);
        engine.reset();
        engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
        for &s in out_l.iter().chain(out_r.iter()) {
            assert!(s.is_finite(), "non-finite output after NaN/Inf input on proc {proc_idx}");
        }
        // Subsequent clean blocks must continue producing finite non-zero audio
        let mut energy = 0.0_f32;
        for _ in 0..16 {
            engine.process_block(&clean, &clean, &mut out_l, &mut out_r, &params, None);
            for &s in out_l.iter().chain(out_r.iter()) {
                assert!(s.is_finite(), "NaN persisted on proc {proc_idx}");
                energy += s * s;
            }
        }
        assert!(energy > 1e-4, "proc {proc_idx} went dead after bad host sample");
    }
}

#[test]
fn panic_silences_everything_at_once() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    apply_preset(&params, &FACTORY_PRESETS[10], None); // MD Golden Ratio

    let sig = make_sine_block(512, 220.0, 48000.0, 0.0);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];
    for _ in 0..12 {
        engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
    }

    // Trigger Panic -> immediate exact zero output in the very first block
    params.panic.set_value(true);
    engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
    for &s in out_l.iter().chain(out_r.iter()) {
        assert_eq!(s, 0.0, "panic must silence immediately");
    }
}

#[test]
fn after_a_panic_the_sound_comes_back() {
    let params = ArgeiphontesParams::default();
    params.processor.set_value(11);
    let sig = make_sine_block(512, 220.0, 48000.0, 0.0);
    let (mut out_l, mut out_r) = (vec![0.0_f32; 512], vec![0.0_f32; 512]);
    let mut energy = |engine: &mut ArgeiphontesEngine, blocks: usize| {
        let mut e = 0.0_f32;
        for _ in 0..blocks {
            engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
            e += out_l.iter().map(|x| x * x).sum::<f32>();
        }
        e
    };
    let mut engine = ArgeiphontesEngine::new();
    assert!(energy(&mut engine, 8) > 1.0);
    // Hosts send All Sound Off (CC 120) on every stop: an insert must not stay mute after it
    engine.panic();
    assert_eq!(energy(&mut engine, 10), 0.0, "150 ms of nothing at all");
    assert!(energy(&mut engine, 20) > 1.0, "the sound must return by itself");
    // The switch panics on both flips, and leaving it on does not mute either
    for side in [true, false] {
        params.panic.set_value(side);
        assert_eq!(energy(&mut engine, 10), 0.0);
        assert!(energy(&mut engine, 20) > 1.0, "still mute with the switch at {side}");
    }
}

/// Largest sample-to-sample bend (second difference): what a click is made of.
fn sharpest_corner(x: &[f32]) -> f32 {
    x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max)
}

#[test]
fn moving_the_mix_and_output_does_not_click() {
    let params = ArgeiphontesParams::default();
    params.set_sample_rate(48000.0);
    params.processor.set_value(8);
    params.rpy_thresh.set_value(1.0); // RPY far above the signal: a straight wire
    params.snap_smoothers();
    let mut engine = ArgeiphontesEngine::new();
    let sig = make_sine_block(48000, 220.0, 48000.0, 0.0);
    let (mut l, mut r) = (vec![0.0_f32; 48000], vec![0.0_f32; 48000]);
    for (k, at) in (0..48000).step_by(480).enumerate() {
        // A host moving two controls in steps, every 10 ms
        params.output_gain.set_value(if k % 2 == 0 { 0.0 } else { -12.0 });
        params.mix.set_value(if k % 3 == 0 { 100.0 } else { 20.0 });
        engine.process_block(&sig[at..at + 480], &sig[at..at + 480], &mut l[at..at + 480], &mut r[at..at + 480], &params, None);
    }
    let still = sharpest_corner(&sig);
    let moving = sharpest_corner(&l);
    assert!(moving < still + 0.006, "corner {moving} against {still} at rest");
}

#[test]
fn swapping_engines_does_not_click() {
    let params = ArgeiphontesParams::default();
    params.set_sample_rate(48000.0);
    params.mix.set_value(100.0);
    let sig = make_sine_block(48000, 110.0, 48000.0, 0.0);
    let (mut l, mut r) = (vec![0.0_f32; 48000], vec![0.0_f32; 48000]);
    let mut engine = ArgeiphontesEngine::new();
    // Between two engines that are smooth by themselves
    for (k, at) in (0..48000).step_by(512).enumerate() {
        params.processor.set_value(if (k / 12) % 2 == 0 { 11 } else { 13 });
        let end = (at + 512).min(48000);
        engine.process_block(&sig[at..end], &sig[at..end], &mut l[at..end], &mut r[at..end], &params, None);
    }
    let corner = sharpest_corner(&l[4800..]);
    assert!(corner < 0.02, "corner of {corner} while swapping");
}

#[test]
fn taking_over_a_voice_does_not_click() {
    let mut dyfm = DyFmProcessor::new();
    let s = DyFmSettings {
        mode: 2,
        carrier_oct: 5.0,
        mod_ratio: 1.0,
        index: 0.0,
        wave: 0,
        tuning: 0,
        exp_fm: false,
        drone: false,
        attack_ms: 20.0,
        release_ms: 200.0,
    };
    let ff = [0.5_f32; 64];
    let mut out = Vec::new();
    let mut render = |dyfm: &mut DyFmProcessor, slices: usize| {
        for _ in 0..slices {
            let (mut l, mut r) = ([0.0_f32; 64], [0.0_f32; 64]);
            dyfm.render_poly((&mut l, &mut r), &ff, &s);
            out.extend_from_slice(&l);
        }
        core::mem::take(&mut out)
    };
    for note in 40..48 {
        dyfm.note_on(note, 0.5);
    }
    render(&mut dyfm, 100);
    let held = sharpest_corner(&render(&mut dyfm, 100));
    dyfm.note_on(50, 0.5); // the ninth
    let stolen = sharpest_corner(&render(&mut dyfm, 20));
    assert!(stolen < held * 1.8, "corner {stolen} on the steal against {held} held");
}

#[test]
fn notes_start_on_their_sample() {
    let params = ArgeiphontesParams::default();
    params.processor.set_value(0);
    params.dyfm_mode.set_value(2);
    params.dyfm_attack_ms.set_value(1.0);
    params.snap_smoothers();
    let mut runner = BlockRunner::<crate::ArgeiphontesLyre>::new(&params).sample_rate(48000.0);
    let zeros = vec![0.0_f32; 512];
    let mut events = EventList::with_capacity(4);
    events.push(Event {
        sample_offset: 300,
        port: 0,
        body: EventBody::NoteOn { group: 0, channel: 0, note: 69, velocity: 100 },
    });
    let out = runner.run(&params, &[&zeros, &zeros], &events);
    let first = out.audio[0].iter().position(|s| s.abs() > 1e-6).expect("note is silent");
    assert!((300..308).contains(&first), "note played at 300 sounded at {first}");
}

#[test]
fn the_same_hexagram_throws_the_same_dice() {
    let sig = make_sine_block(24000, 220.0, 48000.0, 0.0);
    for proc_idx in [1i64, 5, 10, 14] {
        for hex in [1i64, 23] {
            let params = ArgeiphontesParams::default();
            params.processor.set_value(proc_idx);
            params.iching_hex.set_value(hex);
            let mut engine = ArgeiphontesEngine::new();
            let mut bounce = || {
                let (mut l, mut r) = (vec![0.0_f32; 24000], vec![0.0_f32; 24000]);
                engine.reset();
                engine.process_block(&sig, &sig, &mut l, &mut r, &params, None);
                l
            };
            assert_eq!(bounce(), bounce(), "two bounces differ: engine {proc_idx}, hexagram {hex}");
        }
    }
}

#[test]
fn a_time_in_ms_is_the_same_time_at_any_rate() {
    // Longest Odranoel echo, heard as the first thing an impulse gives back
    for sr in [44100.0_f32, 48000.0, 96000.0, 192_000.0] {
        let params = ArgeiphontesParams::default();
        params.processor.set_value(13);
        params.odr_topo.set_value(0);
        params.odr_length_ms.set_value(240.0);
        params.odr_fc_hz.set_value(12000.0);
        params.snap_smoothers();
        let mut engine = ArgeiphontesEngine::new();
        engine.set_sample_rate(sr);
        let n = (sr * 0.5) as usize;
        let mut sig = vec![0.0_f32; n];
        sig[0] = 0.9;
        let (mut l, mut r) = (vec![0.0_f32; n], vec![0.0_f32; n]);
        engine.process_block(&sig, &sig, &mut l, &mut r, &params, None);
        let ms = l.iter().position(|s| s.abs() > 1e-3).expect("no echo") as f32 / sr * 1000.0;
        assert!((ms - 240.0).abs() < 1.0, "{ms} ms at {sr} Hz");
    }
}

#[test]
fn echoes_are_announced_as_a_tail() {
    let params = ArgeiphontesParams::default();
    let sig = make_sine_block(512, 220.0, 48000.0, 0.0);
    let (mut l, mut r) = (vec![0.0_f32; 512], vec![0.0_f32; 512]);
    let mut engine = ArgeiphontesEngine::new();
    params.processor.set_value(13);
    params.odr_length_ms.set_value(240.0);
    params.odr_reduction.set_value(88.0);
    engine.process_block(&sig, &sig, &mut l, &mut r, &params, None);
    assert!(engine.tail_samples() > 48000 * 20, "a host may cut an 88% echo short");
    params.odr_reduction.set_value(30.0);
    engine.process_block(&sig, &sig, &mut l, &mut r, &params, None);
    assert!((48000 * 3..48000 * 12).contains(&engine.tail_samples()), "{}", engine.tail_samples());
    params.processor.set_value(1);
    engine.reset();
    engine.process_block(&sig, &sig, &mut l, &mut r, &params, None);
    assert!((48000..48000 * 5).contains(&engine.tail_samples()));
}

#[test]
fn process_is_allocation_free() {
    #[cfg(feature = "rt-paranoid")]
    {
        assert!(truce::rt::is_active(), "run with --features rt-paranoid");
        truce::rt::set_check_dealloc(true);
    }

    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    let telemetry = UiTelemetry::new();
    let sig = make_sine_block(512, 330.0, 48000.0, 0.0);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    // Warm up outside RT section
    engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, Some(&telemetry));

    let (_, allocs) = truce::rt::audit(|| {
        let _sec = truce::rt::RtSection::enter();
        for proc_idx in 0..NUM_PROCESSORS {
            params.processor.set_value(proc_idx as i64);
            for _ in 0..6 {
                engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, Some(&telemetry));
            }
        }
    });
    assert_eq!(
        allocs, 0,
        "RT allocation detected in process_block: {allocs} allocs"
    );
}

#[test]
fn the_rt_checker_catches_an_allocation() {
    #[cfg(feature = "rt-paranoid")]
    {
        assert!(truce::rt::is_active());
        let (_, allocs) = truce::rt::audit(|| {
            let _sec = truce::rt::RtSection::enter();
            let v = vec![1u8; 64];
            std::hint::black_box(&v);
        });
        assert!(
            allocs > 0,
            "negative control failed: RT paranoid allocator did not detect Vec allocation!"
        );
    }
}

#[test]
fn extreme_settings_stay_finite_and_bounded() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    let sig = make_sine_block(512, 180.0, 48000.0, 0.0);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    for proc_idx in 0..NUM_PROCESSORS {
        params.processor.set_value(proc_idx as i64);
        params.target_source.set_value(5); // Tuned Noise target
        params.output_gain.set_value(12.0);
        params.mix.set_value(100.0);
        params.dyfm_index.set_value(20.0);
        params.dyfm_exp.set_value(true);
        params.dyfm_tuning.set_value(2); // Just Intonation
        params.dyfm_wave.set_value(6); // SinePulse AL5
        params.tde_depth.set_value(100.0);
        params.tdm_era.set_value(1); // AL 3/5 Genetic
        params.tdm_delta_emph.set_value(100.0);
        params.tdm_leak.set_value(0.99);
        params.md_generations.set_value(12);
        params.vk_spin_offset.set_value(1000.0);
        params.er_overlap_pct.set_value(90.0);
        params.er_ring_overlap.set_value(true);
        params.tdc_ratio.set_value(12.0);
        params.dsv_rate.set_value(4); // 5x oversampled
        params.dsv_q_pct.set_value(5.0); // max resonance
        params.dsv_ff_mod.set_value(100.0);
        params.add_stride.set_value(48);
        params.add_aside_fb.set_value(88.0);
        params.odr_reduction.set_value(88.0);
        params.odr_separation.set_value(100.0);
        params.cae_density.set_value(8);
        params.cae_whirl_hz.set_value(2.5);
        params.dst_crest.set_value(0.08);
        params.dst_trough.set_value(0.08);
        params.dst_plateau.set_value(100.0);
        engine.reset();

        for _ in 0..16 {
            engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
            for &s in out_l.iter().chain(out_r.iter()) {
                assert!(s.is_finite(), "non-finite sample in proc {proc_idx}");
                assert!(s.abs() <= 4.0, "unbounded sample {s} in proc {proc_idx}");
            }
        }
    }
}

#[test]
fn every_preset_parses_sounds_and_stays_bounded() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    let telemetry = UiTelemetry::new();

    let sig_l = make_sine_block(512, 220.0, 48000.0, 0.0);
    let sig_r = make_sine_block(512, 330.0, 48000.0, 0.7);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    for preset in FACTORY_PRESETS {
        apply_preset(&params, preset, Some(&telemetry.ff));
        engine.reset();
        let mut energy = 0.0_f32;
        for _ in 0..24 {
            engine.process_block(
                &sig_l,
                &sig_r,
                &mut out_l,
                &mut out_r,
                &params,
                Some(&telemetry),
            );
            for &s in out_l.iter().chain(out_r.iter()) {
                assert!(s.is_finite(), "NaN in preset {}", preset.name);
                assert!(s.abs() <= 4.0, "unbounded sample in preset {}", preset.name);
                energy += s * s;
            }
        }
        assert!(energy > 1e-4, "preset {} produced silence!", preset.name);
    }
}

#[test]
fn silence_sleeps_and_wakes_on_audio() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    params.processor.set_value(1);
    let zeros = vec![0.0_f32; 512];
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    for _ in 0..70 {
        engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, None);
    }
    assert!(engine.is_sleeping(), "engine should sleep after >0.6s silence");

    let sig = make_sine_block(512, 440.0, 48000.0, 0.0);
    let mut energy = 0.0_f32;
    for _ in 0..16 {
        engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
        energy += out_l.iter().map(|x| x * x).sum::<f32>();
    }
    assert!(!engine.is_sleeping(), "engine must wake on audio");
    assert!(energy > 0.5, "engine must output audio after waking");

    // No engine keeps the processor busy for nothing (Odranoel sings to itself above ~55%)
    params.odr_reduction.set_value(40.0);
    for proc_idx in 0..NUM_PROCESSORS {
        params.processor.set_value(proc_idx as i64);
        engine.reset();
        for _ in 0..8 {
            engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
        }
        for _ in 0..1500 {
            engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, None);
        }
        assert!(engine.is_sleeping(), "engine {proc_idx} never falls asleep");
    }
}

#[test]
fn variable_block_sizes_and_sample_rates_are_safe() {
    let rates = [44100.0_f32, 48000.0, 96000.0];
    let blocks = [32usize, 64, 127, 512, 1024];
    let params = ArgeiphontesParams::default();
    let mut engine = ArgeiphontesEngine::new();

    for &sr in &rates {
        engine.set_sample_rate(sr);
        for proc_idx in 0..NUM_PROCESSORS {
            params.processor.set_value(proc_idx as i64);
            engine.reset();
            for &blk in &blocks {
                let sig = make_sine_block(blk, 300.0, sr, 0.0);
                let mut out_l = vec![0.0_f32; blk];
                let mut out_r = vec![0.0_f32; blk];
                engine.process_block(&sig, &sig, &mut out_l, &mut out_r, &params, None);
                for &s in out_l.iter().chain(out_r.iter()) {
                    assert!(s.is_finite(), "non-finite at sr={sr} proc={proc_idx} blk={blk}");
                }
            }
        }
    }
}

// ── 2b. Neutral settings are neutral ────────────────────────────────────────

/// Render a mono signal through a fresh engine, in blocks of 512.
fn through(params: &ArgeiphontesParams, sig: &[f32]) -> Vec<f32> {
    params.set_sample_rate(48000.0);
    params.snap_smoothers();
    let mut engine = ArgeiphontesEngine::new();
    let (mut l, mut r) = (vec![0.0_f32; sig.len()], vec![0.0_f32; sig.len()]);
    for ((x, l), r) in sig.chunks(512).zip(l.chunks_mut(512)).zip(r.chunks_mut(512)) {
        engine.process_block(x, x, l, r, params, None);
    }
    l
}

/// Largest difference between `y` and `x` heard `lag` samples late, once both are under way.
fn error_at_lag(x: &[f32], y: &[f32], lag: usize) -> f32 {
    (24000..y.len()).map(|i| (y[i] - x[i - lag]).abs()).fold(0.0, f32::max)
}

#[test]
fn a_chunk_engine_with_nothing_to_do_is_a_plain_delay() {
    let quiet: Vec<f32> = make_sine_block(96000, 220.0, 48000.0, 0.0).iter().map(|s| s * 0.25).collect();

    let tde = ArgeiphontesParams::default();
    tde.processor.set_value(1);
    tde.tde_flavor.set_value(2);
    tde.tde_depth.set_value(0.0);
    tde.tde_chunk_ms.set_value(140.0);
    let e = error_at_lag(&quiet, &through(&tde, &quiet), 6720);
    assert!(e < 1e-6, "TDE at zero depth is off by {e}");

    // Chunks of ever-changing length, none loud enough to touch
    let dr = ArgeiphontesParams::default();
    dr.processor.set_value(6);
    dr.ff_mode.set_value(3);
    dr.dr_floor_db.set_value(-18.0);
    dr.dr_chunk_ms.set_value(80.0);
    let e = error_at_lag(&quiet, &through(&dr, &quiet), 3840);
    assert!(e < 1e-6, "DR with nothing above its floor is off by {e}");
}

#[test]
fn turning_a_chunk_length_does_not_tear_the_sound() {
    let sig = make_sine_block(96000, 110.0, 48000.0, 0.0);
    for proc_idx in [1i64, 6, 9] {
        let params = ArgeiphontesParams::default();
        params.set_sample_rate(48000.0);
        params.processor.set_value(proc_idx);
        params.tde_depth.set_value(0.0);
        params.dr_prob.set_value(1.0);
        params.dr_target_pct.set_value(40.0);
        params.tdc_thresh_db.set_value(0.0);
        let mut engine = ArgeiphontesEngine::new();
        let (mut l, mut r) = (vec![0.0_f32; 96000], vec![0.0_f32; 96000]);
        for (k, at) in (0..96000).step_by(512).enumerate() {
            let turn = 0.5 + 0.5 * (k as f64 * 0.21).sin();
            params.tde_chunk_ms.set_value(20.0 + 380.0 * turn);
            params.dr_chunk_ms.set_value(10.0 + 390.0 * turn);
            params.tdc_chunk_ms.set_value(5.0 + 195.0 * turn);
            let end = (at + 512).min(96000);
            engine.process_block(&sig[at..end], &sig[at..end], &mut l[at..end], &mut r[at..end], &params, None);
        }
        let corner = sharpest_corner(&l);
        assert!(corner < 0.004, "engine {proc_idx}: corner of {corner} while its chunk length turns");
    }
}

#[test]
fn distorquere_with_nothing_to_fold_returns_every_cycle_whole() {
    let chord: Vec<f32> = (0..96000)
        .map(|i| {
            let t = i as f32 / 48000.0;
            [220.0_f32, 277.2, 329.6, 659.3].iter().map(|f| 0.12 * (core::f32::consts::TAU * f * t).sin()).sum()
        })
        .collect();
    let params = ArgeiphontesParams::default();
    params.processor.set_value(15);
    params.dst_mode.set_value(0);
    params.dst_crest.set_value(1.0);
    params.dst_trough.set_value(1.0);
    params.dst_plateau.set_value(0.0);
    // The engine ends in a DC blocker: put the reference through the same one
    let (mut x1, mut y1) = (0.0_f32, 0.0_f32);
    let reference: Vec<f32> = chord
        .iter()
        .map(|&x| {
            let y = x - x1 + 0.995 * y1;
            (x1, y1) = (x, y);
            y
        })
        .collect();
    let e = error_at_lag(&reference, &through(&params, &chord), 512);
    assert!(e < 1e-4, "off by {e}");
}

#[test]
fn disintegration_replays_slices_at_the_speed_they_were_recorded() {
    let sig = make_sine_block(96000, 220.0, 48000.0, 0.0);
    let params = ArgeiphontesParams::default();
    params.processor.set_value(3);
    params.md_era.set_value(0);
    let y = through(&params, &sig);
    let level = |hz: f64| {
        let (mut c, mut s) = (0.0_f64, 0.0_f64);
        for (i, &v) in y[48000..].iter().enumerate() {
            let (sin, cos) = (core::f64::consts::TAU * hz * i as f64 / 48000.0).sin_cos();
            c += v as f64 * cos;
            s += v as f64 * sin;
        }
        20.0 * (c.hypot(s) / 24000.0).log10()
    };
    assert!(level(220.0) > -40.0);
    assert!(level(440.0) < level(220.0) - 30.0, "octave at {:.1} dB, note at {:.1} dB", level(440.0), level(220.0));
}

#[test]
fn the_safety_saturators_have_no_step() {
    for (knee, ceiling) in [(1.9_f32, 2.5_f32), (0.9, 1.25)] {
        let mut last = 0.0_f32;
        for i in 1..=100_000 {
            let y = fastmath::soft_ceiling(i as f32 * 1e-4, knee, ceiling);
            assert!(y >= last - 1e-6 && y - last < 1.1e-4, "step at {}", i as f32 * 1e-4);
            assert!(y <= ceiling);
            last = y;
        }
    }
    assert_eq!(fastmath::soft_ceiling(-3.0, 1.9, 2.5), -fastmath::soft_ceiling(3.0, 1.9, 2.5));
}

// ── 3. White-Box [DUMP] DSP Formula Verification Tests ──────────────────────

#[test]
fn dump_windows_match_classic_formulas() {
    let mut rng = KatunRng::new(42);
    let mut w = [0.0_f32; 256];

    // VonHann AL2 quirk: 0.5 - 0.4 * cos -> floor 0.1, peak 0.9
    fill_window(&mut w, 256, WindowType::VonHann, &mut rng);
    assert!((w[0] - 0.10).abs() < 1e-4, "VonHann endpoint {}", w[0]);
    assert!((w[128] - 0.90).abs() < 2e-3, "VonHann center {}", w[128]);

    // Hamming: 0.54 - 0.46 * cos -> floor 0.08, peak 1.0
    fill_window(&mut w, 256, WindowType::Hamming, &mut rng);
    assert!((w[0] - 0.08).abs() < 1e-4);
    assert!((w[128] - 1.00).abs() < 2e-3);

    // Carte: white noise in [0, 1] with non-zero variance
    fill_window(&mut w, 256, WindowType::Carte, &mut rng);
    let min_c = w.iter().copied().fold(f32::INFINITY, f32::min);
    let max_c = w.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(min_c >= 0.0 && max_c <= 1.0 && (max_c - min_c) > 0.5);

    // Rabelais: stochastic S&H steps in [0, 1] with repeated adjacent samples
    fill_window(&mut w, 256, WindowType::Rabelais, &mut rng);
    let repeats = w.windows(2).filter(|p| (p[0] - p[1]).abs() < 1e-7).count();
    assert!(repeats > 100, "Rabelais S&H window should hold plateaus, got {repeats}");
}

// ── 3b. The fast paths say what the slow ones said ──────────────────────────

#[test]
fn fast_math_is_as_good_as_libm() {
    let steps = 200_000;
    let sweep = |lo: f32, hi: f32| (0..=steps).map(move |i| lo + (hi - lo) * i as f32 / steps as f32);
    let rel = |a: f32, b: f64| ((a as f64 - b) / b).abs();
    let abs = |a: f32, b: f64| (a as f64 - b).abs();

    let worst = sweep(-14.0, 14.0).map(|x| rel(fastmath::exp2(x), (x as f64).exp2())).fold(0.0, f64::max);
    assert!(worst < 2.0e-7, "exp2 off by {worst:e}");
    assert_eq!(fastmath::exp2(0.0), 1.0, "no modulation must mean exactly no change");

    let worst = sweep(1e-6, 1.6).map(|x| abs(fastmath::log2(x), (x as f64).log2())).fold(0.0, f64::max);
    assert!(worst < 2.0e-6, "log2 off by {worst:e}");

    let worst = sweep(0.0, 1.0)
        .map(|u| abs(fastmath::sin_turns(u), (core::f64::consts::TAU * u as f64).sin()))
        .fold(0.0, f64::max);
    assert!(worst < 3.0e-7, "sin off by {worst:e}");

    let worst = sweep(0.0, 1.0)
        .map(|u| abs(fastmath::cosine_blend(u), 0.5 - 0.5 * (core::f64::consts::PI * u as f64).cos()))
        .fold(0.0, f64::max);
    assert!(worst < 2.0e-7, "cosine blend off by {worst:e}");

    let worst = sweep(1e-6, 12.0).map(|x| rel(fastmath::tanh(x), (x as f64).tanh())).fold(0.0, f64::max);
    assert!(worst < 3.0e-7, "tanh off by {worst:e}");
    assert_eq!(fastmath::tanh(0.0), 0.0);
    assert_eq!(fastmath::tanh(-2.0), -fastmath::tanh(2.0));
}

#[test]
fn the_filter_bank_is_n_single_filters() {
    const N: usize = 8;
    let mut rng = KatunRng::new(5);
    let mut bank = SvfBank::<N>::default();
    let mut singles = [ChamberlinSvf::default(); N];
    let f: [f32; N] = core::array::from_fn(|k| 0.01 + 0.18 * k as f32);
    let q: [f32; N] = core::array::from_fn(|k| 0.05 + 0.1 * k as f32);
    for i in 0..20_000 {
        // Loud enough, now and then, to push the resonances into their saturator
        let level = if (i / 1000) % 2 == 0 { 0.3 } else { 6.0 };
        let x: [f32; N] = core::array::from_fn(|_| rng.next_bipolar() * level);
        let (hp, notch) = bank.tick(&x, &f, &q);
        for k in 0..N {
            let (lp1, hp1, bp1, notch1) = singles[k].tick(x[k], f[k], q[k]);
            assert_eq!(bank.lp[k].to_bits(), lp1.to_bits());
            assert_eq!(bank.bp[k].to_bits(), bp1.to_bits());
            assert_eq!(hp[k].clamp(-4.0, 4.0).to_bits(), hp1.to_bits());
            assert_eq!(notch[k].clamp(-4.0, 4.0).to_bits(), notch1.to_bits());
        }
    }
}

#[test]
fn the_fft_matches_a_plain_radix_2_bit_for_bit() {
    // Textbook butterflies with strided twiddles: slow, and beyond suspicion.
    fn plain(re: &mut [f32], im: &mut [f32]) {
        let n = re.len();
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            for base in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let idx = k * (MAX_FFT_SIZE / len);
                    let angle = -core::f32::consts::TAU * idx as f32 / MAX_FFT_SIZE as f32;
                    let (wr, wi) = (angle.cos(), angle.sin());
                    let (u, v) = (base + k, base + k + len / 2);
                    let tr = wr * re[v] - wi * im[v];
                    let ti = wr * im[v] + wi * re[v];
                    re[v] = re[u] - tr;
                    im[v] = im[u] - ti;
                    re[u] += tr;
                    im[u] += ti;
                }
            }
            len *= 2;
        }
    }
    let mut rng = KatunRng::new(11);
    let fft = Radix2Fft::new();
    for n in [2usize, 8, 512, 4096] {
        let re: Vec<f32> = (0..n).map(|_| rng.next_bipolar()).collect();
        let im: Vec<f32> = (0..n).map(|_| rng.next_bipolar()).collect();
        let (mut a, mut b, mut c, mut d) = (re.clone(), im.clone(), re, im);
        fft.fft_complex(&mut a, &mut b, n, false);
        plain(&mut c, &mut d);
        assert_eq!(a, c, "real part, n = {n}");
        assert_eq!(b, d, "imaginary part, n = {n}");
    }
}

#[test]
fn dump_dyfm_pitch_and_tde_fibonacci_and_ccc_differential_match() {
    // DyFM octave law: oct=5 -> 8.1757989 * 32 = 261.625565 Hz (middle C4)
    let c4 = DyFmProcessor::octave_to_hz(5.0, false);
    assert!((c4 - 261.625_565).abs() < 1e-3, "DyFM C4 mismatch: {c4}");
    // 24-EDO quarter tone halfway between C4 and C#4
    let q = DyFmProcessor::octave_to_hz(5.0 + 1.0 / 24.0, true);
    assert!((q - 269.291_8).abs() < 1e-2, "DyFM 24-EDO mismatch: {q}");

    // TDE Fibonacci cascade: 1000 -> 618 -> 381 -> 235 -> 145
    let mut scales = [0usize; 24];
    let n = TdeProcessor::fibonacci_scales(1000, 100, &mut scales);
    assert_eq!(&scales[..n], &[1000, 618, 381, 235, 145]);

    // CCC CalcDifferential(50) -> fade = 15%, overlap = 25.4%
    let (fade, ovlp) = calc_differential(50.0);
    assert!((fade - 15.0).abs() < 1e-4);
    assert!((ovlp - 25.4).abs() < 1e-4);

    // ER ChunkRingOverlap exact bitshift overload on loud overlap
    let r_loud = chunk_ring_overlap_sample(0.95, 0.95);
    let r_soft = chunk_ring_overlap_sample(0.25, 0.25);
    assert!(r_loud.is_finite() && r_loud.abs() <= 1.0);
    assert!(r_soft.is_finite() && r_soft.abs() <= 1.0);

    // VK RealSpinAroundALimit_Double folds 1250 around 1000 -> 750
    let folded = VkProcessor::spin_around_limit(1250.0, 1000.0);
    assert!((folded - 750.0).abs() < 1e-6, "VK fold mismatch: {folded}");

    // TDC classic inverted curve at x=0.5, ratio=1 -> |0.5|^1 - 1 = -0.5 -> * 0.55 = -0.275
    let tdc = TdcProcessor::gain_tdc_sample(0.5, 1.0, true);
    assert!((tdc - (-0.275)).abs() < 1e-3, "TDC classic invert mismatch: {tdc}");

    // LQ adaptive fade lengths
    assert_eq!(LqProcessor::adaptive_fade_len(200), 20);
    assert_eq!(LqProcessor::adaptive_fade_len(80), 20);
    assert_eq!(LqProcessor::adaptive_fade_len(40), 20);

    // FFT round trip
    let fft = Radix2Fft::new();
    let x = make_sine_block(1024, 440.0, 48000.0, 0.2);
    let mut re = x.clone();
    let mut im = vec![0.0_f32; 1024];
    fft.fft_complex(&mut re, &mut im, 1024, false);
    fft.fft_complex(&mut re, &mut im, 1024, true);
    for i in 0..1024 {
        assert!((re[i] - x[i]).abs() < 1e-5);
    }

    // I Ching hexagram #1 Qian = all Yang, #2 Kun = all Yin
    assert_eq!(hexagram(1).lines, 0b111111);
    assert_eq!(hexagram(2).lines, 0b000000);

    // Floating Function Quereechungke curve mode
    let ff = FloatingFunctionBank::new();
    let mut rng = KatunRng::new(7);
    let mut goat = 0.5;
    let v = eval_quereechungke(FfMode::FfCurve, 50.0, 10.0, 110.0, 0.5, &mut goat, &mut rng);
    assert!((v - 60.0).abs() < 1e-4);
    assert!(ff.sample(0.5).is_finite());
}

#[test]
fn dump_al5_formulas_match_disassembly() {
    // 1. Exact AL 5 `_calcjustintonationpitch` (`0x9af52`) 5-limit ratios
    assert!((JUST_INTONATION_RATIOS[4] - 1.25).abs() < 1e-9); // pure 5:4 major third
    assert!((JUST_INTONATION_RATIOS[7] - 1.5).abs() < 1e-9); // pure 3:2 fifth
    let ji_fifth = DyFmProcessor::octave_to_hz_tuned(5.0 + 7.0 / 12.0, 2);
    assert!(
        (ji_fifth - 261.625_565 * 1.5).abs() < 1e-2,
        "AL 5 JI fifth mismatch: {ji_fifth}"
    );
    let ji_third = DyFmProcessor::octave_to_hz_tuned(5.0 + 4.0 / 12.0, 2);
    assert!(
        (ji_third - 261.625_565 * 1.25).abs() < 1e-2,
        "AL 5 JI major third mismatch: {ji_third}"
    );

    // 2. Exact AL 5 `_sinepulsewave` (`0x9b68e`) hybrid ramp + inverted sine lobe
    assert!((eval_al5_wave(2, 0.0) - (-1.0)).abs() < 1e-5);
    assert!((eval_al5_wave(2, 0.25) - (-0.5)).abs() < 1e-5);
    assert!((eval_al5_wave(2, 0.5) - 0.0).abs() < 1e-5);
    assert!((eval_al5_wave(2, 0.75) - 1.0).abs() < 1e-5);

    // 3. Exact AL 5 `_foldback` (`0x9b325`) wavefolder
    assert!((foldback(0.3, 0.5) - 0.3).abs() < 1e-6);
    assert!((foldback(0.9, 0.5) - 0.1).abs() < 1e-5);
    assert!((foldback(-0.9, 0.5) - (-0.1)).abs() < 1e-5);

    // 4. Exact AL 5 `_sixteensweet` (`0x9ae6b`) bit-depth reduction
    let q = sixteensweet_sample(0.5, 4);
    assert!(q.is_finite() && (q - 0.5).abs() < 1e-3);
    let q_heavy = sixteensweet_sample(0.37, 11);
    assert!(q_heavy.is_finite() && q_heavy.abs() <= 1.0);

    // 5. Exact AL 5 `_yetNonePerceivesItMove` (`0xcfc57`) 4-way interpolator endpoints & continuity
    for mode in 0..=3 {
        let a = interp_4way(mode, 0.1, 0.25, 0.75, 0.9, 0.0);
        let b = interp_4way(mode, 0.1, 0.25, 0.75, 0.9, 1.0);
        let m = interp_4way(mode, 0.1, 0.25, 0.75, 0.9, 0.5);
        assert!((a - 0.25).abs() < 1e-5, "interp mode {mode} start mismatch: {a}");
        assert!((b - 0.75).abs() < 1e-5, "interp mode {mode} end mismatch: {b}");
        assert!(m.is_finite() && m > 0.3 && m < 0.7, "interp mode {mode} mid mismatch: {m}");
    }

    // 6. Exact AL 3/5 Chamberlin SVF (`_svfA`, `0x9a78d`) stability across 1x..5x oversampling
    for rate in 1..=5 {
        for mode in 0..=3 {
            let mut svf = ChamberlinSvf::default();
            let mut energy = 0.0_f32;
            for i in 0..512 {
                let x = 0.5 * (core::f32::consts::TAU * 440.0 * i as f32 / 48000.0).sin();
                let y = svf.tick_oversampled(x, 1200.0, 0.08, rate, 48000.0, mode);
                assert!(y.is_finite() && y.abs() <= 4.0);
                energy += y * y;
            }
            assert!(energy > 1e-4, "ChamberlinSvf rate={rate} mode={mode} silent");
        }
    }
}

#[test]
fn responsive_layout_switches_with_aspect_ratio() {
    assert_eq!(LayoutMode::pick(980.0, 600.0), LayoutMode::Wide);
    assert_eq!(LayoutMode::pick(1400.0, 420.0), LayoutMode::Wide);
    assert_eq!(LayoutMode::pick(820.0, 1180.0), LayoutMode::Tall);
    assert_eq!(LayoutMode::pick(600.0, 1000.0), LayoutMode::Tall);
    assert_eq!(LayoutMode::pick(375.0, 812.0), LayoutMode::Slim);
    assert_eq!(LayoutMode::pick(320.0, 1180.0), LayoutMode::Slim);
}

#[test]
fn dyfm_polyphony_sustain_release_and_voice_stealing() {
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    params.processor.set_value(0); // DyFM
    params.dyfm_mode.set_value(2); // Synth / MIDI
    params.dyfm_attack_ms.set_value(5.0);
    params.dyfm_release_ms.set_value(40.0);
    params.mix.set_value(100.0);

    let zeros = vec![0.0_f32; 512];
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    // Play a 4-note chord (C4, E4, G4, B4) with zero audio input
    for &note in &[60u8, 64, 67, 71] {
        engine.handle_note_on(note, 0.85, &params);
    }
    assert_eq!(engine.active_voice_count(), 4);

    let mut chord_energy = 0.0_f32;
    for _ in 0..8 {
        engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, None);
        for &s in out_l.iter().chain(out_r.iter()) {
            assert!(s.is_finite() && s.abs() <= 4.0);
            chord_energy += s * s;
        }
    }
    assert!(chord_energy > 1.0, "4-voice DyFM chord must sound on zero audio input");

    // Trigger 10 notes total -> bounded cleanly to NUM_DYFM_VOICES (8) via voice stealing
    for note in 48u8..58u8 {
        engine.handle_note_on(note, 0.8, &params);
    }
    assert_eq!(engine.active_voice_count(), crate::dsp::dyfm::NUM_DYFM_VOICES);

    // Engage Sustain Pedal (CC 64), bend pitch +1 semitone, release all keys -> voices MUST stay held
    engine.handle_sustain(true);
    engine.handle_pitch_bend(12288);
    for note in 48u8..72u8 {
        engine.handle_note_off(note);
    }
    engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, None);
    assert_eq!(
        engine.active_voice_count(),
        crate::dsp::dyfm::NUM_DYFM_VOICES,
        "sustain pedal must hold released voices"
    );

    // Release Sustain Pedal -> voices decay cleanly to 0
    engine.handle_sustain(false);
    for _ in 0..30 {
        engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, None);
    }
    assert_eq!(
        engine.active_voice_count(),
        0,
        "all voices must finish releasing after sustain pedal lifts"
    );
}

#[test]
fn dyfm_drone_and_synth_feed_through_all_fx() {
    #[cfg(feature = "rt-paranoid")]
    {
        assert!(truce::rt::is_active());
        truce::rt::set_check_dealloc(true);
    }

    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let params = ArgeiphontesParams::default();
    let telemetry = UiTelemetry::new();
    let zeros = vec![0.0_f32; 512];
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    // 1. Free-running DyFM Drone on zero audio input
    params.processor.set_value(0);
    params.dyfm_mode.set_value(2);
    params.dyfm_drone.set_value(true);
    params.mix.set_value(100.0);
    let mut drone_energy = 0.0_f32;
    for _ in 0..8 {
        engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r, &params, Some(&telemetry));
        drone_energy += out_l.iter().map(|x| x * x).sum::<f32>();
    }
    assert!(drone_energy > 0.25, "DyFM Drone must generate audio on zero input");
    assert!(!engine.is_sleeping(), "engine must not sleep while DyFM Drone is active");
    params.dyfm_drone.set_value(false);

    // 2. SYNTH -> FX routing: play polyphonic DyFM directly through classic AL 1-2 AND
    //    AL 3-5 engines (including TDM Genetic + Tuned Noise target) with zero audio input
    //    and zero RT heap allocations!
    params.synth_feed.set_value(true);
    params.dyfm_attack_ms.set_value(5.0);
    params.dyfm_release_ms.set_value(120.0);
    params.tdm_era.set_value(1); // AL 3/5 Genetic Lock/Key
    params.target_source.set_value(5); // Tuned Noise target
    params.mix.set_value(100.0);

    let (_, allocs) = truce::rt::audit(|| {
        let _sec = truce::rt::RtSection::enter();
        for &proc_idx in &[1i64, 2, 3, 4, 7, 10, 11, 12, 13, 14, 15] {
            params.processor.set_value(proc_idx);
            engine.handle_note_on(60, 0.9, &params);
            engine.handle_note_on(67, 0.85, &params);
            let mut fx_energy = 0.0_f32;
            for _ in 0..16 {
                engine.process_block(
                    &zeros,
                    &zeros,
                    &mut out_l,
                    &mut out_r,
                    &params,
                    Some(&telemetry),
                );
                for &s in out_l.iter().chain(out_r.iter()) {
                    assert!(s.is_finite() && s.abs() <= 4.0);
                    fx_energy += s * s;
                }
            }
            assert!(
                fx_energy > 0.05,
                "SYNTH -> FX must produce sound through engine {proc_idx} on zero input, got {fx_energy}"
            );
            engine.handle_all_notes_off();
        }
    });
    assert_eq!(allocs, 0, "SYNTH -> FX path must be zero-allocation on audio thread");
}

// ── 4. Offscreen GUI Screenshot Verification (`#[ignore]`) ──────────────────

fn write_rgba_png(path: &Path, rgba: &[u8], width: u32, height: u32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create screenshot parent dir");
    }
    // Encode uncompressed-filter / zlib PNG via minimal pure-Rust CRC32 + zlib stored blocks
    // OR use truce_test / png crate? Wait: let's write a tiny valid PNG writer using flate2?
    // Even simpler: write raw PPM and convert via ImageMagick/python, OR write valid PNG directly
    // with stored deflate blocks (zero extra dependencies!).
    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let crc32 = |data: &[u8]| -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if (crc & 1) != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    };
    let push_chunk = |out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]| {
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(tag);
        out.extend_from_slice(payload);
        let c = crc32(&out[start..]);
        out.extend_from_slice(&c.to_be_bytes());
    };

    // IHDR
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    push_chunk(&mut png, b"IHDR", &ihdr);

    // Raw scanlines (filter byte 0 + RGBA row)
    let stride = (width as usize) * 4;
    let mut raw = Vec::with_capacity((stride + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0u8);
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }

    // Zlib stream using uncompressed stored deflate blocks (RFC 1950 + 1951, 100% standard!)
    let mut z = Vec::new();
    z.push(0x78); // CMF
    z.push(0x01); // FLG
    let mut pos = 0usize;
    while pos < raw.len() {
        let take = (raw.len() - pos).min(65535);
        let is_last = pos + take >= raw.len();
        z.push(if is_last { 0x01 } else { 0x00 });
        let len16 = take as u16;
        z.extend_from_slice(&len16.to_le_bytes());
        z.extend_from_slice(&(!len16).to_le_bytes());
        z.extend_from_slice(&raw[pos..pos + take]);
        pos += take;
    }
    // Adler-32 checksum
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in &raw {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    z.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    push_chunk(&mut png, b"IDAT", &z);
    push_chunk(&mut png, b"IEND", &[]);
    fs::write(path, png).expect("write png");
}

#[test]
#[ignore]
fn screenshots() {
    let plugin = <crate::Plugin as PluginExport>::create();
    let shared = plugin.params().shared.clone();
    apply_preset(plugin.params(), &FACTORY_PRESETS[0], Some(&shared.ff));
    shared.preset.store(0, Ordering::Relaxed);
    // Feed a short audio burst so the live oscilloscope displays an authentic eroded waveform!
    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(48000.0);
    let sig = make_sine_block(1024, 220.0, 48000.0, 0.0);
    let mut out_l = vec![0.0_f32; 1024];
    let mut out_r = vec![0.0_f32; 1024];
    for _ in 0..8 {
        engine.process_block(
            &sig,
            &sig,
            &mut out_l,
            &mut out_r,
            plugin.params(),
            Some(&shared),
        );
    }

    let params_arc = plugin.params_arc();
    let params_dyn: Arc<dyn Params> = Arc::clone(&params_arc) as Arc<dyn Params>;
    let mut ed = crate::ui::create_editor(params_arc);
    let (rgba, w, h) = ed.screenshot(Arc::clone(&params_dyn)).expect("screenshot failed");
    write_rgba_png(Path::new("docs/screenshot.png"), &rgba, w, h);

    // Also render Night theme and Lamp theme samples for visual review
    plugin.params().theme.set_value(1);
    let (rgba_l, wl, hl) = ed.screenshot(Arc::clone(&params_dyn)).expect("lamp screenshot failed");
    write_rgba_png(Path::new("target/sizes/theme_lamp.png"), &rgba_l, wl, hl);

    plugin.params().theme.set_value(2);
    plugin.params().processor.set_value(0); // DyFM in Night mode
    let (rgba_n, wn, hn) = ed.screenshot(Arc::clone(&params_dyn)).expect("night screenshot failed");
    write_rgba_png(Path::new("target/sizes/theme_night_dyfm.png"), &rgba_n, wn, hn);

    // Render AL 5 Odranoel (Paper) and Distorquere (Lamp) to audit new cards
    plugin.params().theme.set_value(0);
    plugin.params().processor.set_value(13); // ODR
    let (rgba_o, wo, ho) = ed.screenshot(Arc::clone(&params_dyn)).expect("odr screenshot failed");
    write_rgba_png(Path::new("target/sizes/al5_odranoel.png"), &rgba_o, wo, ho);

    plugin.params().theme.set_value(1);
    plugin.params().processor.set_value(15); // DST
    let (rgba_d, wd, hd) = ed.screenshot(Arc::clone(&params_dyn)).expect("dst screenshot failed");
    write_rgba_png(Path::new("target/sizes/al5_distorquere.png"), &rgba_d, wd, hd);
}

#[test]
#[ignore]
fn screenshot_sizes() {
    let plugin = <crate::Plugin as PluginExport>::create();
    let shared = plugin.params().shared.clone();
    apply_preset(plugin.params(), &FACTORY_PRESETS[0], Some(&shared.ff));
    shared.preset.store(0, Ordering::Relaxed);
    let params_arc = plugin.params_arc();
    let params_dyn: Arc<dyn Params> = Arc::clone(&params_arc) as Arc<dyn Params>;
    let mut ed = crate::ui::create_editor(params_arc);

    let cases: &[(&str, u32, u32)] = &[
        ("wide_default_980x600", 980, 600),
        ("daw_strip_1400x420", 1400, 420),
        ("ipad_land_1180x820", 1180, 820),
        ("ipad_port_820x1180", 820, 1180),
        ("mac_square_900x900", 900, 900),
        ("mac_small_480x380", 480, 380),
        ("split_view_375x812", 375, 812),
        ("slim_min_320x568", 320, 568),
    ];

    for &(name, w, h) in cases {
        let _ = ed.set_size(w, h);
        let (rgba, rw, rh) = ed
            .screenshot(Arc::clone(&params_dyn))
            .unwrap_or_else(|| panic!("screenshot failed at {w}x{h}"));
        let p = Path::new("target/sizes").join(format!("{name}.png"));
        write_rgba_png(&p, &rgba, rw, rh);
    }
}

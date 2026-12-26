//! Offline renderer, preset TOML exporter, and CPU benchmark for Argeïphontes Lyre.
//!
//! Usage:
//!   argeiphontes-render --bench
//!   argeiphontes-render --export-presets
//!   argeiphontes-render <out.wav> <preset-name|default> [seconds] [sample_rate]

use std::env;
use std::fs;
use std::path::Path;
use std::time::Instant;

use argeiphontes::denormals::NoDenormals;
use argeiphontes::dsp::{ArgeiphontesEngine, UiTelemetry};
use argeiphontes::params::{ArgeiphontesParams, PROCESSOR_CODES};
use argeiphontes::presets::{FACTORY_PRESETS, apply_preset, preset_to_toml};

fn make_test_signal(num_samples: usize, sr: f32) -> (Vec<f32>, Vec<f32>) {
    // Rich electroacoustic source: warm modal chord + percussive clicks + airy decay
    let mut l = vec![0.0_f32; num_samples];
    let mut r = vec![0.0_f32; num_samples];
    let mut rng = 0x1997_2004_u32;
    let freqs = [110.0_f32, 164.81, 220.0, 277.18, 329.63, 440.0, 659.25];
    for i in 0..num_samples {
        let t = i as f32 / sr;
        let env_phrase = if t < (num_samples as f32 / sr) * 0.85 {
            (t / 0.02).min(1.0)
        } else {
            0.0 // trailing silence window for tail check
        };
        let mut s_l = 0.0_f32;
        let mut s_r = 0.0_f32;
        for (idx, &f) in freqs.iter().enumerate() {
            let ph = core::f32::consts::TAU * f * t;
            let amp = 0.07 / (1.0 + idx as f32 * 0.22);
            s_l += ph.sin() * amp;
            s_r += (ph + 0.35 * idx as f32).sin() * amp;
        }
        let beat_phase = (t % 0.35) * sr;
        let click_env = (-beat_phase / (sr * 0.008)).exp();
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
        let transient = noise * click_env * 0.22;
        l[i] = ((s_l + transient) * env_phrase).clamp(-0.95, 0.95);
        r[i] = ((s_r + transient * 0.85) * env_phrase).clamp(-0.95, 0.95);
    }
    (l, r)
}

fn write_wav_16(path: &Path, l: &[f32], r: &[f32], sr: u32) {
    let n = l.len().min(r.len());
    let data_bytes = (n * 4) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..n {
        let sl = (l[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        let sr_s = (r[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&sl.to_le_bytes());
        out.extend_from_slice(&sr_s.to_le_bytes());
    }
    fs::write(path, out).expect("failed to write wav");
}

fn export_presets() {
    for (idx, p) in FACTORY_PRESETS.iter().enumerate() {
        let dir = Path::new("presets").join(p.category);
        fs::create_dir_all(&dir).expect("failed to create preset category dir");
        let file = dir.join(format!("{}.preset", p.name));
        fs::write(&file, preset_to_toml(idx, p)).expect("failed to write preset file");
    }
    println!("Exported {} factory presets into presets/", FACTORY_PRESETS.len());
}

fn run_bench() {
    let sr = 48000.0_f32;
    let seconds = 10.0_f32;
    let total = (sr * seconds) as usize;
    let block = 512usize;
    let (in_l, in_r) = make_test_signal(total, sr);
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];

    println!("Argeiphontes Lyre CPU Benchmark ({seconds:.0}s stereo @ {sr:.0} Hz, block {block})");
    println!(
        "{:<8} {:>10} {:>10} {:>10} {:>10} {:>10}",
        "Engine", "Time(ms)", "xRealtime", "CPU(%)", "RMS(dB)", "Peak(dB)"
    );
    println!("{}", "-".repeat(64));

    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(sr);
    let params = ArgeiphontesParams::default();
    let telemetry = UiTelemetry::new();

    for (proc_idx, &code) in PROCESSOR_CODES.iter().enumerate() {
        if let Some(p) = FACTORY_PRESETS
            .iter()
            .find(|p| p.processor == proc_idx as i64)
        {
            apply_preset(&params, p, Some(&telemetry.ff));
        } else {
            params.processor.set_value(proc_idx as i64);
        }
        engine.reset();

        let t0 = Instant::now();
        let mut pos = 0;
        while pos < total {
            let end = (pos + block).min(total);
            engine.process_block(
                &in_l[pos..end],
                &in_r[pos..end],
                &mut out_l[pos..end],
                &mut out_r[pos..end],
                &params,
                Some(&telemetry),
            );
            pos = end;
        }
        let elapsed_s = t0.elapsed().as_secs_f64();
        let xrt = seconds as f64 / elapsed_s.max(1e-9);
        let cpu_pct = 100.0 / xrt;

        let mut sq = 0.0_f64;
        let mut pk = 0.0_f32;
        for i in 0..total {
            let m = 0.5 * (out_l[i] + out_r[i]);
            sq += (m as f64) * (m as f64);
            let a = out_l[i].abs().max(out_r[i].abs());
            if a > pk {
                pk = a;
            }
        }
        let rms_db = 20.0 * ((sq / total as f64).sqrt().max(1e-9)).log10();
        let pk_db = 20.0 * (pk.max(1e-9) as f64).log10();
        println!(
            "{:<8} {:>10.2} {:>9.1}x {:>9.3}% {:>10.2} {:>10.2}",
            code,
            elapsed_s * 1000.0,
            xrt,
            cpu_pct,
            rms_db,
            pk_db
        );
    }

    // The heaviest thing a player can ask for: a full hand of FM, alone and through CAE
    for (name, proc_idx) in [("8 VOX", 0), ("8V>CAE", 14)] {
        let params = ArgeiphontesParams::default();
        params.processor.set_value(proc_idx);
        params.dyfm_mode.set_value(2);
        params.synth_feed.set_value(true);
        engine.reset();
        for v in 0..8 {
            engine.handle_note_on(48 + 4 * v, 0.8, &params);
        }
        let t0 = Instant::now();
        for (((il, ir), ol), or) in
            in_l.chunks(block).zip(in_r.chunks(block)).zip(out_l.chunks_mut(block)).zip(out_r.chunks_mut(block))
        {
            engine.process_block(il, ir, ol, or, &params, Some(&telemetry));
        }
        let xrt = seconds as f64 / t0.elapsed().as_secs_f64();
        println!("{name:<8} {:>10.2} {xrt:>9.1}x {:>9.3}%", seconds as f64 * 1000.0 / xrt, 100.0 / xrt);
        engine.handle_all_notes_off();
    }

    // Idle sleep-on-silence benchmark
    let zeros = vec![0.0_f32; total];
    params.processor.set_value(1);
    engine.reset();
    // Pre-settle into sleep
    for _ in 0..64 {
        engine.process_block(
            &zeros[..block],
            &zeros[..block],
            &mut out_l[..block],
            &mut out_r[..block],
            &params,
            Some(&telemetry),
        );
    }
    let t0 = Instant::now();
    let mut pos = 0;
    while pos < total {
        let end = (pos + block).min(total);
        engine.process_block(
            &zeros[pos..end],
            &zeros[pos..end],
            &mut out_l[pos..end],
            &mut out_r[pos..end],
            &params,
            Some(&telemetry),
        );
        pos = end;
    }
    let elapsed_s = t0.elapsed().as_secs_f64();
    let xrt = seconds as f64 / elapsed_s.max(1e-9);
    println!(
        "{:<8} {:>10.2} {:>9.1}x {:>9.4}% (sleeping={})",
        "IDLE",
        elapsed_s * 1000.0,
        xrt,
        100.0 / xrt,
        engine.is_sleeping()
    );
}

fn main() {
    // The plugin runs flush-to-zero; so does everything measured here
    let _guard = NoDenormals::new();
    let args: Vec<String> = env::args().collect();
    if args.len() >= 2 && args[1] == "--bench" {
        run_bench();
        return;
    }
    if args.len() >= 2 && args[1] == "--export-presets" {
        export_presets();
        return;
    }
    if args.len() < 3 {
        eprintln!("Usage:");
        eprintln!("  {} --bench", args[0]);
        eprintln!("  {} --export-presets", args[0]);
        eprintln!("  {} <out.wav> <preset|default> [seconds] [sr]", args[0]);
        std::process::exit(1);
    }

    let out_path = Path::new(&args[1]);
    let preset_name = &args[2];
    let seconds: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4.0);
    let sr: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(48000.0);

    let total = (seconds * sr) as usize;
    let (in_l, in_r) = make_test_signal(total, sr);
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];

    let mut engine = ArgeiphontesEngine::new();
    engine.set_sample_rate(sr);
    let params = ArgeiphontesParams::default();
    let telemetry = UiTelemetry::new();

    if preset_name != "default" {
        let p = FACTORY_PRESETS
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(preset_name))
            .unwrap_or_else(|| panic!("unknown preset: {preset_name}"));
        apply_preset(&params, p, Some(&telemetry.ff));
    }

    let mut pos = 0;
    while pos < total {
        let end = (pos + 512).min(total);
        engine.process_block(
            &in_l[pos..end],
            &in_r[pos..end],
            &mut out_l[pos..end],
            &mut out_r[pos..end],
            &params,
            Some(&telemetry),
        );
        pos = end;
    }
    write_wav_16(out_path, &out_l, &out_r, sr as u32);
    println!("Wrote {} ({:.2}s @ {:.0} Hz)", out_path.display(), seconds, sr);
}

# Argeïphontes Lyre

[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-F7C948?logo=buy-me-a-coffee&logoColor=1F1F1C)](https://buymeacoffee.com/jardimsonoro)

**Formats:** AUv2 · VST3 · CLAP · Standalone &nbsp;|&nbsp; **Platforms:** macOS (Apple Silicon) · Windows · Linux

![Argeïphontes Lyre](docs/screenshot.png)

In 1997, composer and programmer Akira Rabelais released *Argeïphontes Lyre* for Classic Mac OS — an eccentric, deeply poetic suite of offline electroacoustic file processors dressed in Da Vinci engravings, marigold curve staves, I Ching divination, and anagrammatic presets. Across versions 1 through 5 (1997–2011), it grew from PowerPC Classic tools into a remarkable Cocoa laboratory of Just-Intonation resynthesizers, prime-length SVF echo matrices, orbiting bandpass choruses, and surrealist wave-cycle wavefolders — before vanishing with PowerPC and 32-bit macOS.

This plugin brings **sixteen curated engines from Argeïphontes Lyre 1.004, 2.0.4, 3.b3, and 5.07** back to life as a single modern, zero-allocation real-time DAW plugin in Rust (`truce` + `egui`). Every window function, Fibonacci ratio, fixed-point wavetable lookup, Polansky & genetic mutation law, Chamberlin SVF, 5-limit Just Intonation table, `_sinepulsewave`, `_foldback`, `_sixteensweet` bitcrush, and 4-way interpolator was recovered via white-box disassembly of the original PowerPC and i386 binaries and documented in [docs/CIRCUIT.md](docs/CIRCUIT.md).

---

## Sixteen Classic Engines (AL 1–5), Live in Real Time

| Code | Engine | Classic Era | What It Does |
|---|---|---|---|
| **DyFM** | Dynamic FM Synthesis | AL 1, 2 & 5 | 8-voice polyphonic 400-sample truncated fixed-point (`13,107,200`) FM synthesizer & effect with `8.1758 × 2^oct` pitch, **3-way tuning** (*12-EDO*, *24-EDO 1/4T*, AL 5 *Just Intonation* `_calcjustintonationpitch`), AL 5 **Exponential FM** (`_DyFMCalcAlt`), AL 5 **`_sinepulsewave`** 7th wavetable, Attack/Release envelopes, Sustain (CC 64), Pitch Bend, free-running Drone, and live audio-rate modulation (`Audio→Mod`, `Audio→Car`, `Synth/MIDI`). |
| **TDE** | Time Domain Erosion | AL 2.0.4 | Golden-ratio (`0.6180339887499`) Fibonacci chunk cascade with all 5 authentic `TDE FLEWOUERE` flavors: *Eroysion*, *Caustique* (`.Abrade` Q15 overdrive), *Sylcke*, *Vext*, and *Negatif* (`x·\|x\|`). |
| **TDM** | Time Domain Mutation | AL 1–5 | Dual-era: **AL 1/2 Polansky** (`.Daleth` difference, 5 morphological mutations *USI/ISI/IUI/UUI/LC*, Delta-Emphasis, exact `0.8888089` leaky pole) OR **AL 3/5 Genetic** (`MutationChushin::is_young_lady_loves_you` golden-ratio `0.61803399` Lock/Key chromosome crossover & mutation). |
| **MD** | Morphological Disintegration | AL 1 & 2 | Dual-era: AL 2.0.4 Golden-Ratio self-overdub with 2% fades and `-g·dB` steps, or AL 1.004 bar-napkin 5-operator derivative switcher into a `>>1` shift integrator. |
| **VK** | Verwechslung Kaffeetasse | AL 1.004 | Resurrected AL 1.004 exclusive: *Simple RM*, *VK1* stochastic feedback RM, *VK2* spinning `(0, 1000]` wavefolded interleaved RM, and *VK3* ratio-injected RM. |
| **ER** | Eviscerator Reanimator | AL 1 & 2 | Live circular-memory chunk granulator with 50/50 random/grid slicing, linear trapezoidal fades, and exact `ChunkRingOverlap` (`>>12 / >>4`) glassy overload seams. |
| **DR** | Dynamic Reamplitudedingly | AL 2.0.4 | Probabilistic variable-chunk peak normalizer sculpted by the Floating Function, with exact 10% boundary smoothing ramps. |
| **CCC** | Convolved Concatenation | AL 2.0.4 | Zero-padded FFT chunk convolution using all 9 classic windows (*Kaiser, Hamming, Carte white-noise, Rabelais S&H, VonHann 0.5/0.4, Ramp, Rectangle, Sinc, Triangle*), `CalcDifferential`, and `.Fnorm` (`0.005` floor). |
| **RPY** | Replacementinglyed | AL 2.0.4 | 101-step amplitude threshold splicer (*Within, Above, Below, Outside*) with tolerance and minimum contiguous run gate. |
| **TDC** | Time Domain Compression | AL 2.0.4 | `AmplitudeMeter_tdc` mean-dB chunk gate driving Akira's signature `Gain_tdc` inverted logarithmic fold (`\|x\|^(1/R) - 1.0`) or clean smooth curve. |
| **LQ** | Lobster Quadrille | AL 2.0.4 | 21-operator stochastic granular sea-dance with adaptive edge fades, stochastic pre-mix, post-glitch stutter, and live MIDI operator triggering. |
| **DSV** | Symple Dynamic State Veryabyll | AL 3 & 5 | `1x..5x` oversampled Chamberlin State Variable Filter (`_svfA`, *LP / HP / BP / Notch*) with Floating-Function-modulated Center Frequency and Q damping. |
| **ADD** | Addycyon | AL 5.07 | 3-bank 6-partial 5-limit Just-Intonation harmonic resynthesizer (`Sine`, `Square`, `_sinepulsewave`) modulated by per-partial SVFs, sculpted through Akira's 4-way interpolator (`Linear`, `Cosine`, `Cubic`, `Hermite`), and fed into stereo `_muledelayl/r` feedback. |
| **ODR** | Odranoel (*L'œil sans yeux*) | AL 5.07 | 7-tap prime-length (`PrimeA/B/C`) SVF-in-loop echo matrix (`TheCaretaker::Itsallforgottennow:::`) with 4 differential parallel/series topologies (`e0 − e1`, `m + e2`, `m2 − e3`). |
| **CAE** | Caelique Meatus | AL 5.07 | 8-voice orbiting 2x-oversampled resonant SVF chorus (`Low / Mid / High / Full` exact AL 5 frequency bands) gliding along `_Cosine_Interpolate` trajectories with sinusoidal stereo whirl and Channel Disjunction. |
| **DST** | Distorquere | AL 5.07 | 6 surrealist zero-crossing wave-cycle distortion modes (*Le Ciel Fold*, *Flots Amers*, *Papillons* `x·\|x−1\|`, *Perturbation 2x*, *Hésitation* `_sixteensweet` bitcrush, *Loplop* dual parallel 2x-SVFs) with exact `_foldback` and peak matching. |

### Shared Real-Time Architecture
- **AUv2 MIDI-Controlled Effect (`aumf`) & `SYNTH -> FX` Routing:** Load in any DAW audio insert OR Logic Pro's *AU MIDI-Controlled Effects* slot to receive stereo audio and MIDI simultaneously. Play the 8-voice polyphonic `DyFM` synthesizer (with Attack/Release, Sustain CC 64, Pitch Bend, Just Intonation, Exp FM, and free-running **DyFM Drone**) either standalone or routed directly through any of the other 15 classic engines.
- **6 Built-In Target Sources:** Every dual-file classic processor works effortlessly on a single audio track using *Delayed Self*, *Reversed Memory*, *Frozen Capture*, *Cross L/R*, *Internal DyFM*, or AL 5's envelope-gated *Tuned Noise*.
- **Interactive Marigold Floating Function (`ff`):** Draw directly across the yellow musical staves to sculpt modulation trajectories or feed a live 400-point wavetable into `DyFM`, backed by all 5 `Quereechungke` modes (*Fixed, Rand 1..Max, Rand Min..Max, FF Curve, Strange Goat*).
- **I Ching 64-Hexagram Oracle:** Cast any of the 64 King Wen hexagrams to deterministically seed every stochastic process and contour.
- **3 Archival Palettes:** Switch between *Paper*, *Lamp*, and *Night* in any DAW window size (`Wide`, `Tall`, and `Slim` responsive layouts with adaptive 16-tab ribbon).
- **Projects That Remember:** The curve you drew and the preset you picked are saved with the project, one set per instance. The same hexagram throws the same dice on every bounce.
- **Light on Its Feet:** Every engine runs above 100x real time on one core of a 2.1 GHz Xeon, 8 voices of FM included (`--bench` prints yours).
- **Stage Safety:** Zero heap allocations on the audio thread (`rt-paranoid` verified), FTZ/DAZ denormals guard, sleep-on-silence, sample-accurate notes, click-free changes of engine and preset, and **PANIC** (UI button + MIDI CC 120): 150 ms of nothing at all, then the sound comes back. All Notes Off is CC 123.

---

## Install (macOS)

Download the latest `ArgeiphontesLyre-macOS-arm64-v*.zip` from [GitHub Releases](https://github.com/nagualcode/argeiphontes/releases), unzip, and run:

```bash
./install.sh
```

This copies `Argeiphontes Lyre.component` (AUv2 `aumf`), `.vst3`, `.clap`, and all 37 authentic `.preset` files into `~/Library/Audio/Plug-Ins/` and `~/Library/Audio/Presets/Jardim Sonoro/Argeiphontes Lyre/`, clears quarantine attributes, and refreshes CoreAudio's component cache.

## Build from Source

```bash
# Run full real-time quality-gate test suite
cargo test --release --lib --no-default-features --features rt-paranoid

# Export factory .preset TOML bank & benchmark all 16 engines
cargo run --release --bin argeiphontes-render -- --export-presets
cargo run --release --bin argeiphontes-render -- --bench

# Build AUv2 / VST3 / CLAP bundles (requires cargo-truce 6.3.0)
cargo truce build --clap --vst3 --au2
```

## Documentation & Credits

- **White-box disassembly & exact formulas:** [docs/CIRCUIT.md](docs/CIRCUIT.md)
- **Original software & inspiration:** Akira Rabelais (*Argeïphontes Lyre* 1.004, 2.0.4, 3.b3 & 5.07)
- **License:** MIT — Jardim Sonoro
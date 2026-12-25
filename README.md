# Argeïphontes Lyre

[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-F7C948?logo=buy-me-a-coffee&logoColor=1F1F1C)](https://buymeacoffee.com/jardimsonoro)

**Formats:** AUv2 · VST3 · CLAP · Standalone &nbsp;|&nbsp; **Platforms:** macOS (Apple Silicon) · Windows · Linux

![Argeïphontes Lyre](docs/screenshot.png)

In 1997, composer and programmer Akira Rabelais released *Argeïphontes Lyre* for Classic Mac OS — an eccentric, deeply poetic suite of offline electroacoustic file processors dressed in Da Vinci engravings, marigold curve staves, I Ching divination, and anagrammatic presets. It disappeared when PowerPC Classic Macs faded from studios.

This plugin brings **all eleven processors from Argeïphontes Lyre 1.004 and 2.0.4** back to life as a single modern, zero-allocation real-time DAW plugin in Rust (`truce` + `egui`). Every window function, Fibonacci ratio, fixed-point wavetable lookup, Polansky mutation law, leaky pole, and bit-shift ring-overlap quirk was recovered via white-box disassembly of the original PowerPC binaries and documented in [docs/CIRCUIT.md](docs/CIRCUIT.md).

---

## Eleven Classic Engines, Live in Real Time

| Code | Engine | Classic Era | What It Does |
|---|---|---|---|
| **DyFM** | Dynamic FM Synthesis | AL 1 & 2 | 8-voice polyphonic 400-sample truncated fixed-point (`13,107,200`) FM synthesizer & effect with `8.1758 × 2^oct` pitch, 24-EDO quarter-tones, Attack/Release envelopes, Sustain (CC 64), Pitch Bend, free-running Drone, and live audio-rate modulation (`Audio→Mod`, `Audio→Car`, `Synth/MIDI`). |
| **TDE** | Time Domain Erosion | AL 2.0.4 | Golden-ratio (`0.6180339887499`) Fibonacci chunk cascade with all 5 authentic `TDE FLEWOUERE` flavors: *Eroysion*, *Caustique* (`.Abrade` Q15 overdrive), *Sylcke*, *Vext*, and *Negatif* (`x·\|x\|`). |
| **TDM** | Time Domain Mutation | AL 1 & 2 | First-order `.Daleth` difference, Larry Polansky's 5 morphological mutations (*USI, ISI, IUI, UUI, LC*), asymmetric Delta-Emphasis, and exact `0.8888089` leaky pole. |
| **MD** | Morphological Disintegration | AL 1 & 2 | Dual-era: AL 2.0.4 Golden-Ratio self-overdub with 2% fades and `-g·dB` steps, or AL 1.004 bar-napkin 5-operator derivative switcher into a `>>1` shift integrator. |
| **VK** | Verwechslung Kaffeetasse | AL 1.004 | Resurrected AL 1.004 exclusive: *Simple RM*, *VK1* stochastic feedback RM, *VK2* spinning `(0, 1000]` wavefolded interleaved RM, and *VK3* ratio-injected RM. |
| **ER** | Eviscerator Reanimator | AL 1 & 2 | Live circular-memory chunk granulator with 50/50 random/grid slicing, linear trapezoidal fades, and exact `ChunkRingOverlap` (`>>12 / >>4`) glassy overload seams. |
| **DR** | Dynamic Reamplitudedingly | AL 2.0.4 | Probabilistic variable-chunk peak normalizer sculpted by the Floating Function, with exact 10% boundary smoothing ramps. |
| **CCC** | Convolved Concatenation | AL 2.0.4 | Zero-padded FFT chunk convolution using all 9 classic windows (*Kaiser, Hamming, Carte white-noise, Rabelais S&H, VonHann 0.5/0.4, Ramp, Rectangle, Sinc, Triangle*), `CalcDifferential`, and `.Fnorm` (`0.005` floor). |
| **RPY** | Replacementinglyed | AL 2.0.4 | 101-step amplitude threshold splicer (*Within, Above, Below, Outside*) with tolerance and minimum contiguous run gate. |
| **TDC** | Time Domain Compression | AL 2.0.4 | `AmplitudeMeter_tdc` mean-dB chunk gate driving Akira's signature `Gain_tdc` inverted logarithmic fold (`\|x\|^(1/R) - 1.0`) or clean smooth curve. |
| **LQ** | Lobster Quadrille | AL 2.0.4 | 21-operator stochastic granular sea-dance with adaptive edge fades, stochastic pre-mix, post-glitch stutter, and live MIDI operator triggering. |

### Shared Real-Time Architecture
- **AUv2 MIDI-Controlled Effect (`aumf`) & `SYNTH -> FX` Routing:** Load in any DAW audio insert OR Logic Pro's *AU MIDI-Controlled Effects* slot to receive stereo audio and MIDI simultaneously. Play the 8-voice polyphonic `DyFM` synthesizer (with Attack/Release, Sustain CC 64, Pitch Bend, and free-running **DyFM Drone**) either standalone or routed directly through any of the other 10 classic engines (`TDE`, `TDM`, `MD`, `VK`, `ER`, `DR`, `CCC`, `RPY`, `TDC`, `LQ`).
- **5 Built-In Target Sources:** Every dual-file classic processor works effortlessly on a single audio track using *Delayed Self*, *Reversed Memory*, *Frozen Capture*, *Cross L/R*, or the *Internal DyFM* synthesizer.
- **Interactive Marigold Floating Function (`ff`):** Draw directly across the yellow musical staves to sculpt modulation trajectories or feed a live 400-point wavetable into `DyFM`, backed by all 5 `Quereechungke` modes (*Fixed, Rand 1..Max, Rand Min..Max, FF Curve, Strange Goat*).
- **I Ching 64-Hexagram Oracle:** Cast any of the 64 King Wen hexagrams to deterministically seed every stochastic process and contour.
- **3 Archival Palettes:** Switch between *Paper*, *Lamp*, and *Night* in any DAW window size (`Wide`, `Tall`, and `Slim` responsive layouts).
- **Stage Safety:** Zero heap allocations on the audio thread (`rt-paranoid` verified), FTZ/DAZ denormals guard, sleep-on-silence, and instant 1-block **PANIC** (UI button + MIDI CC 120) plus All Notes Off (CC 123).

---

## Install (macOS)

Download the latest `ArgeiphontesLyre-macOS-arm64-v*.zip` from [GitHub Releases](https://github.com/nagualcode/argeiphontes/releases), unzip, and run:

```bash
./install.sh
```

This copies `Argeiphontes Lyre.component` (AUv2 `aumf`), `.vst3`, `.clap`, and all 28 authentic anagram `.preset` files into `~/Library/Audio/Plug-Ins/` and `~/Library/Audio/Presets/Jardim Sonoro/Argeiphontes Lyre/`, clears quarantine attributes, and refreshes CoreAudio's component cache.

## Build from Source

```bash
# Run full real-time quality-gate test suite
cargo test --release --lib --no-default-features --features rt-paranoid

# Export factory .preset TOML bank & benchmark all 11 engines
cargo run --release --bin argeiphontes-render -- --export-presets
cargo run --release --bin argeiphontes-render -- --bench

# Build AUv2 / VST3 / CLAP bundles (requires cargo-truce 6.3.0)
cargo truce build --clap --vst3 --au2
```

## Documentation & Credits

- **White-box disassembly & exact formulas:** [docs/CIRCUIT.md](docs/CIRCUIT.md)
- **Original software & inspiration:** Akira Rabelais (*Argeïphontes Lyre* 1.004 & 2.0.4)
- **License:** MIT — Jardim Sonoro
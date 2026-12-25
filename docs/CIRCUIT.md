# Argeïphontes Lyre — White-Box Audio Archaeology & Engineering Record

> **Historical Source:** Akira Rabelais, *Argeïphontes Lyre* v1.004 (1997, Mac OS Classic PPC) and v2.0.4 (2000–2003, Mac OS Classic PPC), compiled with Metrowerks CodeWarrior PowerPC (`Joy!peff` / `pwpc`).
> **Modern Recreation:** Unified real-time Rust (`truce 6.3` + `egui 0.34`) plugin by Jardim Sonoro (`com.jardimsonoro.argeiphontes`).

Every constant, table, and equation below is tagged by provenance:
- **`[DUMP]`** — Read directly from disassembled PowerPC instructions, TOC/code-pool constants, or Mac OS resource forks (`MENU`, `PICT`, `STR#`) of `Argeïphontes Lyre v1.004` and `Argeïphontes Lyre 2.0.4`.
- **`[MAN]`** — Taken from the bundled MacRoman manual *Argeïphontes Lyre, Info v1.004* (Akira Rabelais, 1997).
- **`[INFER]`** — Inferred from call-graph structure, register conventions, or adjacent functions.
- **`[DESIGN]`** — Modern real-time streaming adaptation for zero-allocation DAW audio callbacks.

---

## 1. Binary Inventory `[DUMP]`

All four classic executables inside the archive are **PowerPC PEF (`Joy!peff` / `pwpc`) C/C++** binaries compiled with Metrowerks CodeWarrior, retaining full PowerPC traceback symbols:

| Binary | Fork | Code / Data Size | Recovered Functions | Role |
|---|---|---|---|---|
| `Argeïphontes Lyre v1.004` | Data + `.rsrc` | 0.25 MB / 0.14 MB | 355 | First public release: DyFM, ER, MD, TDM, VK, I Ching (`EasterPram`) |
| `Argeïphontes Lyre 2.0.4` | Data + `.rsrc` | 12.42 MB / 17.65 MB | 1,920 | Major expanded edition: ER, DR, CCC, TDE, RPY, TDM, MD, DyFM, LQ, TDC, `ff` |
| `Argeïphontes Recalcitrance` | Data + `.rsrc` | PEF utility | 178 | Batch file renamer (literary/Finnegans Wake/Lojban vocabularies) |
| `Argeïphontes Type` | Data + `.rsrc` | PEF utility | 152 | Classic Mac font inspector (`Sangara`, `Amrachushita`, `Vyomapada`) |

---

## 2. Recovered Window Functions (`GetWindow`, AL2 `0x000172fc`) `[DUMP]`

AL 2.0.4 provides 9 window functions used by `CCC` (Convolved Concatenation) and chunk shaping. Every exact coefficient was verified from the PowerPC float constant pool at `CODE[0xbd6c40..]` and `CODE[0xbd6c78..]`:

| Index | Classic Name | Exact Formula `[DUMP]` | Notes |
|---:|---|---|---|
| 0 | **Kaiser** | $I_0\!\left(\beta\sqrt{1 - \left(\frac{i - (N-1)/2}{(N-1)/2}\right)^2}\right) / I_0(\beta)$ | 25-term Bessel series `.ino(x)`, $\beta = 6.5$ |
| 1 | **Hamming** | $0.54 - 0.46 \cos\!\left(\frac{2\pi i}{N-1}\right)$ | Standard Hamming coefficients (`0.54`, `0.46`) |
| 2 | **Carte** | $w[i] = \text{rand}[0, 1]$ | Pure stochastic white-noise amplitude window! |
| 3 | **Rabelais** | Sample-and-hold $w \sim U(0, 1)$ held for $k \sim \text{rand\_int}(1..19)$ samples | Akira's signature stepped stochastic envelope |
| 4 | **VonHann** | $0.5 - 0.4 \cos\!\left(\frac{2\pi i}{N-1}\right)$ | **Authentic SoundHack/AL2 quirk**: floor `0.1`, peak `0.9` (not `0.5 - 0.5 cos`) |
| 5 | **Ramp** | $1 - \frac{i}{N}$ | Linear descending sawtooth decay |
| 6 | **Rectangle** | $1.0$ | Unweighted boxcar |
| 7 | **Sinc** | $\operatorname{sinc}\!\left(\pi \frac{i - N/2}{N/2}\right)$ | Main lobe of $\sin(\pi u)/(\pi u)$ |
| 8 | **Triangle** | $1 - \left|\frac{2i}{N-1} - 1\right|$ | Linear symmetric tent `0 -> 1 -> 0` |

---

## 3. Floating Function (`ff`) & `Quereechungke` Modulation (`0x001c86f8`) `[DUMP]`

Chunk sizes and modulation trajectories across `ER`, `DR`, `CCC`, `TDE`, `RPY`, and `DyFM` are driven by `Quereechungke_l` and `CalcFF`:
- **Mode 0 (`Fixed`)**: constant nominal value.
- **Mode 1 (`Rand 1..Max`)**: uniform random integer/float in `[1, max]`.
- **Mode 2 (`Rand Min..Max`, AL2 code `777`)**: uniform random in `[min, max]`.
- **Mode 3 (`FF Curve`, AL2 code `999`)**: reads the 400-point user-drawn Floating Function (`ff`) contour at the current playback/cycle phase.
- **Mode 4 (`Strange Goat`, AL2 code `333`)**: stochastic Brownian/random walk biased by the Floating Function ("Strange" mode in AL2 dialogs).

`[DESIGN]`: In our real-time plugin, the Floating Function is stored as a lock-free atomic 64-knot table linearly interpolated to 400 points, directly drawable on the signature **Marigold (`#F7C948`)** stave canvas from `PICT 178`, plus one-click preset generators (Sine, Golden Spiral, Ramp, Arch, Sawtooth, Chaos, Smooth, Invert, Reverse).

---

## 4. Complete DSP Engine Specifications (All 11 Classic Processors)

### 4.1 `DyFM` — Dynamic FM Synthesis (AL1 + AL2 `0x0004bf5c`, `pa_DyFM_Callback` `0x00993204`) `[DUMP]`
- **Tables**: Dual 400-sample wavetables (Modulator and Carrier) + 4 linearly-interpolated 400-point modulation envelopes (`Fm`, `Fc`, `Index`, `Amp`).
- **Fixed-Point Phase Accumulator**:
  - Table scale: $L_{\text{fp}} = 400 \times 32768 = 13{,}107{,}200$ (`0x00C80000`).
  - **Zero interpolation**: truncated table index `table[(phase >> 15) % 400]` — preserves the raw 1997 stepped harmonic aliasing and shimmer!
- **Pitch Scaling (`RatioLogToLin_LinToLog`)**:
  - Octave Log mode: $f = 8.175798915643705 \cdot 10^{0.301029995663981 \cdot v} = 8.1758 \cdot 2^v$ Hz (MIDI note 0 reference).
  - Microtonal 24-EDO quarter-tone quantization step: $1/24 = 0.0416666667$.
- **Exact FM Law**:
  $$\Delta f = \operatorname{trunc}\!\big(M[\phi_m \gg 15] \cdot I \cdot F_m\big), \quad \text{inc}_c = \operatorname{trunc}\!\left(\frac{13{,}107{,}200 \cdot (F_c + \Delta f)}{f_s}\right) \bmod 13{,}107{,}200$$
  $$y[n] = C[\phi_c \gg 15] \cdot A$$
- **`[DESIGN]` Real-Time DAW Modes (v0.2.0 AUv2 `aumf` MIDI-Controlled Effect)**:
  1. *Audio -> Mod*: live audio input drives the FM modulator at audio rate, frequency-modulating the 400-point carrier (while still layering any live MIDI chords played on top).
  2. *Audio -> Car*: DyFM phase-modulates the incoming audio through an interpolated delay line + ring-mod carrier blend.
  3. *Synth / MIDI*: **8-voice polyphonic** (`NUM_DYFM_VOICES = 8`) zero-allocation DyFM synthesizer with per-voice Attack (`1..2000 ms`) & Release (`10..4000 ms`) envelopes, Sustain Pedal (CC 64), Pitch Bend (±2 semitones), All Notes Off (CC 123), intelligent voice stealing, and a free-running **DyFM Drone** toggle (`dyfm_drone`).
  4. **`SYNTH -> FX` Routing (`synth_feed`)**: routes the 8-voice polyphonic `DyFM` synthesizer (and/or Drone) directly into the front of any of the other 10 classic engines (`TDE`, `TDM`, `MD`, `VK`, `ER`, `DR`, `CCC`, `RPY`, `TDC`, `LQ`), turning the entire suite into a playable polyphonic electroacoustic instrument while preserving classic `handleLQplayingkey` MIDI operator triggering on `LQ` when `synth_feed = false`.

### 4.2 `TDE` — Time Domain Erosion (AL2 `0x000627e4`, `0x000633bc`, `.Abrade` `0x001c3294`) `[DUMP]`
- **Fibonacci / Golden Ratio Scale Cascade (`InitFibonacciErosion`)**:
  $$L_0 = L_{\text{chunk}}, \quad L_k = \lfloor L_{k-1} \cdot 0.6180339887499 \rfloor \quad \text{while } L_k \ge L_{\min}$$
- **All 5 Authentic `TDE FLEWOUERE` (`MENU 148`) Flavors**:
  0. **`Eroysion`**: iterates scales $k = 0 \dots K-1$; for each sub-chunk of length $L_k$, with probability $1/(k+1)$ normalizes the sub-chunk to peak unity (`x / max_abs`, safe noise floor), lifting quiet room tone and tails into crystalline eroded dust.
  1. **`Caustique Eroysion` (`.Abrade`)**: scales each Fibonacci sub-chunk by an overdriven 16-bit write factor (`32767.0 / max_abs` pushed past unity with hard Q15 saturation), creating biting abrasive transients.
  2. **`Sylcke Eroysion`**: deterministic cascade — normalizes every Fibonacci sub-chunk without stochastic skipping, producing smooth silky compression-erosion.
  3. **`Vext Eroysion`**: parallel non-recursive erosion — accumulates eroded Fibonacci layers from the untouched source buffer rather than compounding previous passes.
  4. **`Negatif Eroysion`**: signed squaring $y = x \cdot |x|$ across Fibonacci sub-chunks — inverse erosion that suppresses low-level background and carves sharp peaks out of silence.
- **`[DESIGN]`**: Real-time overlap-add streaming frames (windowed with 15% cosine crossfade) run the exact Fibonacci cascade per grain with zero heap allocation.

### 4.3 `TDM` — Time Domain Mutation (AL1 + AL2 `0x0004e1dc..0x0004ec50`) `[DUMP]`
- **Difference Operator (`.Daleth`, `0x00018c6c`)**: $d_s[n] = s[n] - s[n-1]$, $d_t[n] = t[n] - t[n-1]$.
- **5 Larry Polansky Morphological Mutations** (mutation index $\omega \in [0, 1]$):
  - `USI` (Uniform Signed Interval): $m = d_s + \omega (d_t - d_s)$
  - `ISI` (Irregular Signed Interval): via `Entreatmutation(ω)`, picks $d_t$ with probability $\omega$, else $d_s$
  - `IUI` (Irregular Unsigned Interval): with probability $\omega$, $\operatorname{sign}(d_s)|d_t|$, else $d_s$
  - `UUI` (Uniform Unsigned Interval): $\operatorname{sign}(d_s)\big|d_s + \omega(d_t - d_s)\big|$
  - `LC` (Linear Contour): with probability $\omega$, $\operatorname{sign}(d_t)|d_s|$, else $d_s$
- **Exact Delta-Emphasis & Leaky Integrator**:
  - For $\delta \in [-1, +1]$:
    $$y[n] = \begin{cases} (1 - \delta) m[n] + y[n-1] & \delta \ge 0 \\ m[n] + (1 + \delta) y[n-1] & \delta < 0 \end{cases}$$
  - **Exact `[DUMP]` leaky decay pole**: $y[n] \leftarrow y[n] \times 0.8888089060783386$ (`IEEE-754 f32 0x3f6388f5`).

### 4.4 `MD` — Morphological Disintegration (AL1 `0x000013d8` + AL2 `0x0004c5d4`) `[DUMP]`
Both historically distinct algorithms are preserved:
- **AL 2.0.4 Mode (Golden-Ratio Self-Overdub Disintegration)**:
  - Runs $G$ descending Fibonacci generations ($L_g = \lfloor L_{g-1} \cdot 0.6180339887499 \rfloor$), dividing the memory span into $g+1$ bands.
  - Grabs displaced slices from the circular buffer, applies a **2% linear fade-in/out** (`0.02 * len`), attenuates by $-g \cdot \Delta_{\text{dB}}$ (using `.db` `0x00018d4c`), and overdubs into the output buffer.
- **AL 1.004 Mode (Bar-Napkin Stochastic Derivative Disintegration)**:
  - Computes first-order differences $d_A, d_B$ of Source and Target.
  - `.X_Wheel_of_Fortune` stochastically picks among 5 delta operators ($+d_B$, $-d_B$, $\frac{1}{2}(d_A + d_B)$, $\operatorname{sign}(d_A)|d_B|$, $\operatorname{sign}(d_B)|d_A|$) and integrates through a classic 16-bit right-shift leaky integrator: $y[n] = \frac{1}{2}(y[n-1] + d[n])$.

### 4.5 `VK` — Verwechslung Kaffeetasse (AL1 `0x00003520..0x00003f88`, `0x0003d804`) `[DUMP]`
Exclusive to Argeïphontes Lyre 1.004 (dropped in 2.0, restored here!):
- **Mode 0 (`SimpleRingMod`)**: Q15 fixed-point ring modulation $(A_{q15} \cdot B_{q15}) \gg \text{shift}$.
- **Mode 1 (`Vk_Proc1`)**: Ring mod $(A \cdot B) \gg 15$ with stochastic 1-sample feedback ring modulation (`pA`, `pB` probabilities multiplying by `prev_out`, `prev_A`, or `prev_B`).
- **Mode 2 (`Vk_Proc2` — Wavefolded Interleaved RM)**:
  - Maps 16-bit signed samples to $(0, 1000]$ via `SignedSmapleToDouble_RangeOneToOneThousand`: $u = (s + 32769) \cdot 0.0152587890625$ (`1000 / 65536`).
  - Adds `offset` to $A$ and `offset * ratio` to $B$, reflects repeatedly via `RealSpinAroundALimit_Double` (`while v > limit { v = 2*limit - v }`, clamping lower mirror at `0`), maps back via $s' = v \cdot 65.536 - 32769$.
  - **Interleaves** even samples (folded ring-mod) with odd samples (raw ring-mod)!
- **Mode 3 (`Vk_Proc3` — Ratio-Injected Interleaved RM)**:
  - Odd samples: wavefolded ring-mod.
  - Even samples: $((A \cdot B) \gg 15) + \max(|A/B|, |B/A|)$ (safely clamped against division by zero and bounded to `[-1, 1]`!).

### 4.6 `ER` — Eviscerator Reanimator (AL1 + AL2 `0x00012bb4`, `ChunkRingOverlap` `0x00016968`) `[DUMP]`
- Slices live circular memory into fixed, random, or Floating-Function-modulated chunks (`8 ms .. 750 ms`).
- Slice read pointer: Sequential, Random (50/50 split between unaligned random offset and chunk-grid-aligned offset), or Reverse.
- Optional per-chunk peak normalization (`.Fnorm`), trapezoidal linear `ChunkFadeInAndOut`, and selectable overlap law:
  - **Additive (`ChunkOverlap`)**: sums overlapping tails, clamped to `[-1.0, 0.9999695]`.
  - **Ring-Mod Overload (`ChunkRingOverlap`)**: converts overlapping samples $a, b$ to signed Q15, computes $p = (a_{q15} \cdot b_{q15}) \gg 12$; if $|p| > 32768$, shifts right by 4 (`p >>= 4`), creating the unmistakable brittle glass step-distortion!

### 4.7 `DR` — Dynamic Reamplitudedingly (AL2 `0x0005fc58`) `[DUMP]`
- Segments audio into variable/strange/FF-driven chunks.
- Each chunk triggers with probability $p \in [1, 100]\%$; when triggered, scales the chunk so its peak matches the target percentage (modulated by the Floating Function).
- Optional **`Smooth 10%`** (`NormalizeChunkToPercent_WithSmoothing`) applies 10% linear boundary ramps so adjacent chunks never click.

### 4.8 `CCC` — Convolved Concatenation (AL2 `0x008b60bc`, `CalcDifferential` `0x008b6048`) `[DUMP]`
- `CalcDifferential(d)` for differential $d \in [1, 100]$:
  $$\text{fade\%} = 10 + 0.1 d, \qquad \text{overlap\%} = 5 + 0.4(101 - d)$$
- Takes a chunk of Source and a matching chunk of Target (delayed/reversed/frozen/DyFM), windows the impulse chunk with any of the **9 AL2 windows** (`Kaiser`, `Hamming`, `Carte`, `Rabelais`, `VonHann`, `Ramp`, `Rectangle`, `Sinc`, `Triangle`), performs zero-padded radix-2 FFT convolution (`ConvolveChunks`), peak-normalizes via `.Fnorm` with the exact **`0.005` (`-46 dB`) floor**, applies fade in/out, and overlap-adds into the output stream.

### 4.9 `RPY` — Replacementinglyed (AL2 `0x001c2108`, `RPYReleasesTrigger` `0x001c3000`) `[DUMP]`
- 101-step amplitude threshold table ($0.00 \dots 1.00$) with tolerance $\epsilon$.
- 4 trigger laws: `Within` ($| |x| - T | \le \epsilon$), `Above` ($|x| > T + \epsilon$), `Below` ($|x| < T - \epsilon$), `Outside` ($| |x| - T | > \epsilon$).
- Minimum contiguous run gate (`min_run` samples): once a contiguous run satisfies the condition, that region is spliced/replaced by the Target stream (with optional 1 ms de-click crossfade or raw classic hard-splice).

### 4.10 `TDC` — Time Domain Compression (AL2 `0x0004d76c`, `AmplitudeMeter_tdc` `0x0004db30`, `Gain_tdc` `0x0004dce8`) `[DUMP]`
- `AmplitudeMeter_tdc`: computes mean dB $\frac{1}{N}\sum 20\log_{10}|x[i]|$ across the chunk; if above `threshold_db`, activates `Gain_tdc`.
- **`Gain_tdc` Exact AL2 Transfer Function**:
  $$y = \operatorname{sign}(x) \cdot \left(10^{\frac{20\log_{10}|x|}{20 \cdot R}} - 1.0\right) = \operatorname{sign}(x) \cdot \big(|x|^{1/R} - 1.0\big)$$
  - Notice the iconic `- 1.0` offset discovered directly at `0x0004dd70..0x0004dd9c`! It turns quiet crossings into inverted high-energy spikes — a brutal complementary waveshaper. We provide both **`Classic Invert`** (exact AL2 formula with safe `|x| >= 1e-5` clamp + DC blocker) and **`Smooth Curve`** ($\operatorname{sign}(x)|x|^{1/R}$, clean upward/downward dynamic curve).

### 4.11 `LQ` — Lobster Quadrille (AL2 `0x0099aa5c..0x0099bf78`) `[DUMP]`
Real-time stereo granular sea-dance engine with adaptive edge fades (`len > 100 -> 10%`, `len > 50 -> 25%`, `len <= 50 -> 50%`), optional stochastic pre-mix, optional post-glitch sample-duplication stutter, and **all 21 authentic granular operators** (`callingbackWhyghe`):
0. Pass-through · 1. Decay `0.9x` · 2. Silence drop · 3. Ping-Pong bounce · 4. Reverse · 5. Reverse previous grain · 6. Ghost 50/50 blend with previous grain · 7. Palindrome mirror · 8. Boxcar smear (2..8 taps) · 9. Half-channel hold · 10. Expanding ping-pong stutter (5..50x) · 11. Stereo L/R swap · 12. Sample-dup pitch drop (2..10x) · 13. Stereo attenuation (0.3..0.7x) · 14. Stereo boost (1.1..1.4x) · 15. Left duck (0.4..0.6x) · 16. Right duck (0.4..0.6x) · 17–20. Four cross-channel opposite ramp pans · 21 (20-indexed) 50/50 overdub with previous grain.

---

## 5. Real-Time DAW Architecture & Safety `[DESIGN]`

- **Zero-Allocation Audio Thread**: All circular buffers (2.0 s stereo history @ up to 192 kHz = 384,000 samples/ch), frozen capture buffer, FFT scratch arrays, grain buffers, and 400-sample wavetables are pre-allocated once in `ArgeiphontesEngine::new()`. Verified by `truce::enable_rt_paranoid!()` + negative control test.
- **5 Built-In Target Sources** (eliminating offline 2-file batching):
  `0: Delayed Self` · `1: Reversed Memory` · `2: Frozen Capture` · `3: Cross L/R` · `4: Internal DyFM`
- **I Ching 64-Hexagram Oracle (`iching.rs`)**: Homage to AL 1.004's `i` key / `EasterPram`. Maps all 64 King Wen hexagrams to deterministic PRNG seeds and divinatory parameter mutations.
- **Safety**: `NoDenormals` (FTZ/DAZ on x86_64 & aarch64), non-finite input sanitization (`NaN`/`Inf` -> `0.0`), soft output safety ceiling (`±2.0` tanh-limited / `±4.0` hard guard), sleep-on-silence for idle CPU, instant 1-block **PANIC** (UI button + parameter + MIDI CC 120).

---

## 6. Visual Reference Language `[DUMP]` & `[DESIGN]`

Derived directly from inspection of AL 2.0.4's `PICT` resources (`133, 135, 151, 155, 161, 167, 178, 186, 191, 197, 203`):
- **Palettes**: *Paper* (archival limestone `#ECEBE6`, celadon slate `#9FA39A`, engraving ink `#1F1F1C`, marigold `#F7C948`), *Lamp* (warm vellum `#E5DAC6`, sepia umber `#5C4F3E`, amber marigold `#EAA828`), and *Night* (dark slate `#181A19`, bone `#E4E2DA`, warm gold `#F2C14E`). Venetian crimson `#B83B2E` is reserved strictly for active/live indicators (Freeze, Panic, active trigger LEDs).
- **Procedural Engravings**: Monumental cropped modernist letterforms (`DyFM`, `TDE`, `TDM`, `MD`, `VK`, `ER`, `DR`, `CCC`, `RPY`, `TDC`, `LQ`), fine vertical pinstripe hatching, top-edge numeric telemetry stream, Da Vinci golden-ratio proportion arcs ($\varphi = 0.618034$), interactive marigold `ff` Floating Function stave canvas, and interactive 6-line I Ching Hexagram cast plate. Zero copyrighted bitmaps are used.

# Argeïphontes Lyre — White-Box Audio Archaeology & Engineering Record

> **Historical Source:** Akira Rabelais, *Argeïphontes Lyre* v1.004 (1997, Classic Mac PPC), v2.0.4 (2000–2003, Classic Mac PPC, CodeWarrior `Joy!peff`), v3.b3 Summer (2004, Mac OS X PPC Mach-O), and v5.07 夏 (*five*, 2008–2011, Mac OS X Universal `ppc_7400` + `i386` unstripped Objective-C++ Mach-O). Note: AL 4 was never publicly released (`(unreleased)` on `akirarabelais.com/al-legacy-versions/`).
> **Modern Recreation:** Unified 16-engine real-time Rust (`truce 6.3` + `egui 0.34`) plugin by Jardim Sonoro (`com.jardimsonoro.argeiphontes`).

Every constant, table, and equation below is tagged by provenance:
- **`[DUMP]`** — Read directly from disassembled PowerPC/i386 instructions, TOC/code-pool constants, symbol tables, or Mac OS resource forks (`MENU`, `PICT`, `STR#`) of `Argeïphontes Lyre` 1.004, 2.0.4, 3.b3, and 5.07 (`five`).
- **`[MAN]`** — Taken from the bundled MacRoman manual *Argeïphontes Lyre, Info v1.004* (Akira Rabelais, 1997) and AL 5 UI/help strings.
- **`[INFER]`** — Inferred from call-graph structure, register conventions, or adjacent functions.
- **`[DESIGN]`** — Modern real-time streaming adaptation for zero-allocation DAW audio callbacks.

---

## 1. Binary Inventory `[DUMP]`

All six analyzed executables come directly from Akira Rabelais's classic archives (AL 1–2 inside this repository; AL 3.b3 & AL 5.07 analyzed out-of-tree from `akirarabelais.com/al-legacy-versions/`):

| Binary | Format | Code / Data Size | Recovered Symbols | Role |
|---|---|---|---|---|
| `Argeïphontes Lyre v1.004` | Classic PPC PEF (`Joy!peff`) + `.rsrc` | 0.25 MB / 0.14 MB | 355 | First public release: DyFM, ER, MD, TDM, VK, I Ching (`EasterPram`) |
| `Argeïphontes Lyre 2.0.4` | Classic PPC PEF (`Joy!peff`) + `.rsrc` | 12.42 MB / 17.65 MB | 1,920 | Major expanded edition: ER, DR, CCC, TDE, RPY, TDM, MD, DyFM, LQ, TDC, `ff` |
| `Argeïphontes Recalcitrance` | Classic PPC PEF + `.rsrc` | PEF utility | 178 | Batch file renamer (literary/Finnegans Wake/Lojban vocabularies) |
| `Argeïphontes Type` | Classic PPC PEF + `.rsrc` | PEF utility | 152 | Classic Mac font inspector (`Sangara`, `Amrachushita`, `Vyomapada`) |
| `Argeïphontes Lyre 3.b3 Summer` | Mac OS X PPC Mach-O (`ObjC++`) | 1.9 MB | unstripped | Transition to Cocoa: introduces `Symple Dynamic State Veryabyll`, Genetic `TDM` |
| `Argeïphontes Lyre 夏 5` (`five`) | Mac OS X Universal (`ppc_7400` + `i386`) | 4.8 MB (i386) | 2,384 (100% unstripped) | Peak Cocoa suite: `DSV`, `Addycyon`, `Odranoel`, `Caelique`, `Distorquere`, `DyFM` Exp/JI, `Jayb` `_sinepulsewave`, `AudioNoise` |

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

## 4. Complete DSP Engine Specifications (All 16 Curated AL 1–5 Processors)

### 4.1 `DyFM` — Dynamic FM Synthesis (AL 1, 2 & 5 `0x0004bf5c`, `pa_DyFM_Callback` `0x00993204`, `_DyFMCalcAlt`) `[DUMP]`
- **Tables**: Dual 400-sample wavetables (Modulator and Carrier) + 4 linearly-interpolated 400-point modulation envelopes (`Fm`, `Fc`, `Index`, `Amp`), now including a **7th wavetable** recovered from AL 5's `Jayb` / `Addycyon` `_sinepulsewave` (`0x9b68e`): for $u \in [0, 1)$, $u \le 0.5 \Rightarrow 2u - 1$ (linear ascending ramp), $u > 0.5 \Rightarrow \sin(-2\pi u)$ (inverted sine lobe).
- **Fixed-Point Phase Accumulator**:
  - Table scale: $L_{\text{fp}} = 400 \times 32768 = 13{,}107{,}200$ (`0x00C80000`).
  - **Zero interpolation**: truncated table index `table[(phase >> 15) % 400]` — preserves the raw 1997 stepped harmonic aliasing and shimmer!
- **3-Way Pitch Scaling (`RatioLogToLin_LinToLog` + AL 5 `_calcjustintonationpitch` `0x9af52`)**:
  - `0: 12-EDO` Octave Log mode: $f = 8.175798915643705 \cdot 10^{0.301029995663981 \cdot v} = 8.1758 \cdot 2^v$ Hz (MIDI note 0 reference).
  - `1: 24-EDO 1/4T`: microtonal quarter-tone quantization step $1/24 = 0.0416666667$.
  - `2: Just Intonation` (AL 5 `_calcjustintonationpitch` `0x9af52`): exact 5-limit chromatic ratios `[1, 25/24, 9/8, 6/5, 5/4, 4/3, 45/32, 3/2, 8/5, 5/3, 9/5, 15/8]` anchored to C octaves.
- **Exact Linear & AL 5 Exponential FM Laws**:
  - Linear (AL 1/2):
    $$\Delta f = \operatorname{trunc}\!\big(M[\phi_m \gg 15] \cdot I \cdot F_m\big), \quad \text{inc}_c = \operatorname{trunc}\!\left(\frac{13{,}107{,}200 \cdot (F_c + \Delta f)}{f_s}\right) \bmod 13{,}107{,}200$$
  - Exponential (`dyfm_exp`, AL 5 `_DyFMCalcAlt`): $F_{c,\text{inst}} = F_c \cdot 2^{\text{clamp}(M[\phi_m \gg 15] \cdot I \cdot 0.25,\; -4,\; +4)}$.
  - Output: $y[n] = C[\phi_c \gg 15] \cdot A$.
- **`[DESIGN]` Real-Time DAW Modes (AUv2 `aumf` MIDI-Controlled Effect)**:
  1. *Audio -> Mod*: live audio input drives the FM modulator at audio rate, frequency-modulating the 400-point carrier (while still layering any live MIDI chords played on top).
  2. *Audio -> Car*: DyFM phase-modulates the incoming audio through an interpolated delay line + ring-mod carrier blend.
  3. *Synth / MIDI*: **8-voice polyphonic** (`NUM_DYFM_VOICES = 8`) zero-allocation DyFM synthesizer with per-voice Attack (`1..2000 ms`) & Release (`10..4000 ms`) envelopes, Sustain Pedal (CC 64), Pitch Bend (±2 semitones), All Notes Off (CC 123), intelligent voice stealing, and a free-running **DyFM Drone** toggle (`dyfm_drone`).
  4. **`SYNTH -> FX` Routing (`synth_feed`)**: routes the 8-voice polyphonic `DyFM` synthesizer (and/or Drone) directly into the front of any of the other 15 engines, turning the entire AL 1–5 suite into a playable polyphonic electroacoustic instrument while preserving classic `handleLQplayingkey` MIDI operator triggering on `LQ` when `synth_feed = false`.

### 4.2 `TDE` — Time Domain Erosion (AL2 `0x000627e4`, `0x000633bc`, `.Abrade` `0x001c3294`) `[DUMP]`
- **Fibonacci / Golden Ratio Scale Cascade (`InitFibonacciErosion`)**:
  $$L_0 = L_{\text{chunk}}, \quad L_k = \lfloor L_{k-1} \cdot 0.6180339887499 \rfloor \quad \text{while } L_k \ge L_{\min}$$
- **All 5 Authentic `TDE FLEWOUERE` (`MENU 148`) Flavors**:
  0. **`Eroysion`**: iterates scales $k = 0 \dots K-1$; for each sub-chunk of length $L_k$, with probability $1/(k+1)$ normalizes the sub-chunk to peak unity (`x / max_abs`, safe noise floor), lifting quiet room tone and tails into crystalline eroded dust.
  1. **`Caustique Eroysion` (`.Abrade`)**: scales each Fibonacci sub-chunk by an overdriven 16-bit write factor (`32767.0 / max_abs` pushed past unity with hard Q15 saturation), creating biting abrasive transients.
  2. **`Sylcke Eroysion`**: deterministic cascade — normalizes every Fibonacci sub-chunk without stochastic skipping, producing smooth silky compression-erosion.
  3. **`Vext Eroysion`**: parallel non-recursive erosion — accumulates eroded Fibonacci layers from the untouched source buffer rather than compounding previous passes.
  4. **`Negatif Eroysion`**: signed squaring $y = x \cdot |x|$ across Fibonacci sub-chunks — inverse erosion that suppresses low-level background and carves sharp peaks out of silence.
- **`[DESIGN]`**: Real-time overlap-add grains run the exact Fibonacci cascade per grain with zero heap allocation. Neighbouring grains share 1/12 of their length (at most 512 samples), both erode the same moments of the source, and a raised cosine blends the two readings. At zero depth the engine is a plain delay of one chunk (`a_chunk_engine_with_nothing_to_do_is_a_plain_delay`).

### 4.3 `TDM` — Time Domain Mutation (AL 1/2 `0x0004e1dc..0x0004ec50` & AL 3/5 `MutationChushin` `0x45e6f`) `[DUMP]`
Dual-era selector (`tdm_era`):
- **Era 0 — AL 1/2 Polansky Morphological Mutation**:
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
- **Era 1 — AL 3/5 Genetic Lock/Key Crossover (`MutationChushin::is_young_lady_loves_you` `0x45e6f`, `_Asarguingintothreepiecessaying` `0x45161`)**:
  - Treats streaming stereo Source and Target frames as chromosomes split at golden-ratio (`0.61803399`) Lock/Key loci.
  - Performs chromosome crossover, segment swapping, polarity inversion, and stochastic point mutation scaled by `omega`, `delta_emph`, and the Floating Function, with short cosine crossfades at recombination seams.

### 4.4 `MD` — Morphological Disintegration (AL1 `0x000013d8` + AL2 `0x0004c5d4`) `[DUMP]`
Both historically distinct algorithms are preserved:
- **AL 2.0.4 Mode (Golden-Ratio Self-Overdub Disintegration)**:
  - Runs $G$ descending Fibonacci generations ($L_g = \lfloor L_{g-1} \cdot 0.6180339887499 \rfloor$), dividing the memory span into $g+1$ bands.
  - Grabs displaced slices from the circular buffer (each keeps its own starting point, so it plays at the speed it was recorded), applies a **2% linear fade-in/out** (`0.02 * len`), attenuates by $-g \cdot \Delta_{\text{dB}}$ (using `.db` `0x00018d4c`), and overdubs into the output buffer.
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
- **`[DESIGN]`**: the folder maps silence to a constant, and interleaving that constant with zeros is a loud tone at half the sample rate. After 512 samples of digital silence at both inputs the output closes.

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
- **`[DESIGN]`**: chunks of any length are laid end to end on a timeline (`stream.rs`) and heard late by the longest chunk the settings allow, so nothing is dropped or repeated when the length changes.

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
- **`[DESIGN]`**: the curve has no memory, so the source is stored as it came and bent on its way out; only the verdict (which ratio, or none) waits for the end of the chunk. Verdicts blend over 1/16 of a chunk.

### 4.11 `LQ` — Lobster Quadrille (AL2 `0x0099aa5c..0x0099bf78`) `[DUMP]`
Real-time stereo granular sea-dance engine with adaptive edge fades (`len > 100 -> 10%`, `len > 50 -> 25%`, `len <= 50 -> 50%`), optional stochastic pre-mix, optional post-glitch sample-duplication stutter, and **all 21 authentic granular operators** (`callingbackWhyghe`):
0. Pass-through · 1. Decay `0.9x` · 2. Silence drop · 3. Ping-Pong bounce · 4. Reverse · 5. Reverse previous grain · 6. Ghost 50/50 blend with previous grain · 7. Palindrome mirror · 8. Boxcar smear (2..8 taps) · 9. Half-channel hold · 10. Expanding ping-pong stutter (5..50x) · 11. Stereo L/R swap · 12. Sample-dup pitch drop (2..10x) · 13. Stereo attenuation (0.3..0.7x) · 14. Stereo boost (1.1..1.4x) · 15. Left duck (0.4..0.6x) · 16. Right duck (0.4..0.6x) · 17–20. Four cross-channel opposite ramp pans · 21 (20-indexed) 50/50 overdub with previous grain.

### 4.12 `DSV` — Symple Dynamic State Veryabyll (AL 3.b3 & AL 5.07 `_these_are_city_melts_like_ice` `0x5b7d4`, `_svfA` `0x9a78d`) `[DUMP]`
- **Exact Chamberlin SVF recurrence**:
  $$l \leftarrow l + f \cdot b, \qquad h = x - l - q \cdot b, \qquad b \leftarrow b + f \cdot h, \qquad n = h + l$$
- **Variable Oversampling (`rate = 1x..5x`)**: runs `rate` inner SVF ticks per audio sample with $f = \frac{2\pi f_c}{\text{rate} \cdot f_s}$ and damping $q = q_{\text{pct}} \cdot 0.01$ (lower `q_pct` = sharper resonance).
- **Floating Function Modulation**: continuously sweeps both Center Frequency and Q damping from the marigold `ff` contour (`DynamicStateVeryabyll_center_Function:` / `q_Function:`).

### 4.13 `ADD` — Addycyon, or puttinge to for encrese (AL 5.07 `_ThefirmestfaithisinThefewestwords` `0xcfcdb`, `_derivare` `0xd6e46`, `_yetNonePerceivesItMove` `0xcfc57`, `_muledelayl/r` `0x9b07e`) `[DUMP]`
- **3-Bank 6-Partial 5-Limit Just Intonation Resynthesizer**:
  - 3 fundamental banks + 3 derived Just-Intonation overtones using `_calcjustintonationpitch` (`0x9af52`) ratios `[1, 25/24, 9/8, 6/5, 5/4, 4/3, 45/32, 3/2, 8/5, 5/3, 9/5, 15/8]`; derived partials exceeding `10,000 Hz` fold down by `* 0.5` `[DUMP]`.
  - Selectable AL 5 oscillator waveforms (`Sine`, `Square`, and exact `_sinepulsewave` `0x9b68e`).
  - Per-partial SVF (`LP/BP/HP`) filters live input audio to amplitude-modulate each harmonic partial (harmonic vocoder / additive resynthesis).
- **4-Way Decimating Interpolator (`_theDialStirs` + `_yetNonePerceivesItMove` `0xcfc57`)**: holds 4-point history at decimation stride `1..48` samples and reconstructs via `Linear` (`_iLinear`), `Cosine` (`_iCosine`), `Cubic` (`_iCubic`), or `Hermite` (`_iHermite`, tension = 0, bias = 0 matching `fldz` at `0xcfcb7`).
- **Stereo Feedback `_muledelayl/r` (`0x9b07e`)**: summed harmonic cloud circulates through stereo feedback delay lines.

### 4.14 `ODR` — Odranoel / L'œil sans yeux (AL 5.07 `asoftsheerGossamerempyreumatic:::` `0x4311d`, `euclidselements::` `PrimeA/B/C`, `TheCaretaker::Itsallforgottennow:::` `0x1c444e`) `[DUMP]`
- **7-Tap Prime-Length SVF-in-Loop Echo Matrix**:
  - 7 stereo delay lines whose lengths are locked to distinct prime-ratio spans (`PrimeA/B/C` scaling around base length `12..240 ms`) with stereo `Separation` offset.
  - Each tap feeds through an in-loop Chamberlin SVF (`LP / HP / BP / Notch`) and feedback `Reduction` gain (`10..88%`).
  - `[INFER]` Every loop filter has a fixed damping of 0.55, which lifts its resonance by about 1.8. Above roughly 55% `Reduction` the loop gain passes 1 and the matrix sings on its own near the cutoff, held by a soft ceiling. Two of its three presets ring on after the input stops.
  - **4 Authentic Differential Parallel/Series Topologies**: `Parallel Diff` ($e_0 - e_1 + e_2 - e_3 \dots$), `Series Cascade`, `Pair Subtractive`, and `Caretaker 7-Tap` (`e0 - e1`, `m + e2`, `m2 - e3`, ...).

### 4.15 `CAE` — Caelique Meatus Describent Radio (AL 5.07 `chorus_caelique_exercitus_omnis` `0xc4ec5..0xc6820`) `[DUMP]`
- **8-Voice Orbiting Resonant SVF Chorus**:
  - **Exact AL 5 Frequency Bands**: `Low` (`20..523.251 Hz`), `Mid` (`523.251..1046.50 Hz`), `High` (`1046.50..8372.02 Hz`), and `Full` (`20..kHz_max`).
  - Up to 8 bandpass voices (`Density = 2..8`) running **2x-oversampled** Chamberlin SVFs (`_svfA`) whose target center frequencies glide smoothly along `_Cosine_Interpolate` trajectories.
  - Sinusoidal stereo whirl (`0.5 * sin(whirl) + 0.5`, `0.05..2.5 Hz`), optional dry/fundamental blend (`Fund Gain`), and AL 5 **Channel Disjunction** (`stereoOrbit` independent L/R target orbits).

### 4.16 `DST` — Distorquere, retorquere, obtorquere, contorquere (AL 5.07 `DistorquereChushin` `0xccaeb..0xcd530`, `_foldback` `0x9b325`, `_sixteensweet` `0x9ae6b`) `[DUMP]`
Captures live zero-crossing wave-cycles (`bufferKumaL/R`, pre-allocated; cut at 10.7 ms, which is also how late the engine is heard, so that every cycle comes back whole) and transforms each cycle through **all 6 surrealist AL 5 modes** with peak matching and optional `Opaque` full-cycle vs. half-cycle framing:
0. **`Le Ciel` (`c1275DutyChristians21`)**: asymmetric crest/trough exact `_foldback`:
   $$\operatorname{foldback}(x, t) = \big|\,|\operatorname{fmod}(x - t,\, 4t)| - 2t\,\big| - t \quad (|x| > t)$$
   plus plateau clamping.
1. **`Flots Amers` (`lesFlotsSontAmers`)**: inverted asymmetric wave-cycle foldback.
2. **`Papillons` (`lesPapillonsSeMettentAChanter`)**: `_foldback` followed by Akira's exact butterfly curve $x \cdot |x - 1.0|$ (crest) / $x \cdot |x + 1.0|$ (trough).
3. **`Perturbation` (`perturbationElevationAbaissement`)**: 2x octave-up wave-cycle readout (`step += 2`) folded via `_foldback` and summed into the original cycle.
4. **`Hésitation` (`apresUneLegereHesitation`)**: exact `_sixteensweet` bit-depth reducer `((int)(x * 32768) >> shift) / (32768 >> shift)` with `±0.1` bias and peak matching.
5. **`Loplop` (`Loplop_l_hirondelle_revient`)**: dual parallel 2x-oversampled Chamberlin SVFs (`_svfA` + `_svfB`) per wave-cycle with peak-matched rescaling.

---

## 5. Real-Time DAW Architecture & Safety `[DESIGN]`

- **Zero-Allocation Audio Thread**: All circular buffers (2.0 s stereo history), FFT scratch arrays, grain buffers, wave-cycle buffers, 7-tap prime echo lines, `_muledelayl/r`, and 400-sample wavetables are sized from the sample rate in `set_sample_rate()`, off the audio thread, so a time in ms is the same time at any rate. Verified by `truce::enable_rt_paranoid!()` + negative control test.
- **64-Sample Slices**: Parameters, the Floating Function contour and filter constants are read once per slice. Smoothed parameters glide; mix and output gain ramp per sample. `CAE`, `ADD`, `ODR` and `DSV` run their filters as SIMD lanes, bit-identical to single ones. `fastmath.rs` holds the polynomial `exp2`, `log2`, `sin` and `tanh`, within 3e-7 of libm.
- **Engine and Preset Changes**: the wet signal closes over 3 ms, the next engine starts from a clean slate, and it opens again. A preset also stops held voices.
- **One State per Instance**: the drawn Floating Function, the preset name and the meters live in the parameter store (`Shared`). The first two are saved with the project.
- **Chunk Lag**: `TDE`, `DR`, `TDC` and `CCC` are heard one chunk late and `DST` 10.7 ms late. This is **not** reported to the host as latency.
- **6 Built-In Target Sources** (eliminating offline 2-file batching):
  `0: Delayed Self` · `1: Reversed Memory` · `2: Frozen Capture` · `3: Cross L/R` · `4: Internal DyFM` · `5: Tuned Noise` (envelope-gated AL 5 `AudioNoise` filtered through a Floating-Function-tracked SVF).
- **I Ching 64-Hexagram Oracle (`iching.rs`)**: Homage to AL 1.004's `i` key / `EasterPram`. Maps all 64 King Wen hexagrams to deterministic PRNG seeds. Every reset throws the same dice again, so two bounces of a project match.
- **Safety**: `NoDenormals` (FTZ/DAZ on x86_64 & aarch64), non-finite input sanitization (`NaN`/`Inf` -> `0.0`), soft output safety ceiling (`±2.0` tanh-limited / `±4.0` hard guard), sleep-on-silence for idle CPU, instant **PANIC** (UI button + parameter + MIDI CC 120): 150 ms of exact silence with every memory cleared, then the sound returns by itself.

---

## 6. Visual Reference Language `[DUMP]` & `[DESIGN]`

Derived directly from inspection of AL 2.0.4's `PICT` resources (`133, 135, 151, 155, 161, 167, 178, 186, 191, 197, 203`) and AL 5's typography/nomenclature:
- **Palettes**: *Paper* (archival limestone `#ECEBE6`, celadon slate `#9FA39A`, engraving ink `#1F1F1C`, marigold `#F7C948`), *Lamp* (warm vellum `#E5DAC6`, sepia umber `#5C4F3E`, amber marigold `#EAA828`), and *Night* (dark slate `#181A19`, bone `#E4E2DA`, warm gold `#F2C14E`). Venetian crimson `#B83B2E` is reserved strictly for active/live indicators (Freeze, Panic, active trigger LEDs).
- **Procedural Engravings**: Monumental cropped modernist letterforms across all 16 engines (`DyFM`, `TDE`, `TDM`, `MD`, `VK`, `ER`, `DR`, `CCC`, `RPY`, `TDC`, `LQ`, `DSV`, `ADD`, `ODR`, `CAE`, `DST`), adaptive 16-tab ribbon (`1×16` Wide / `2×8` Compact / `6+5+5` Slim), fine vertical pinstripe hatching, top-edge numeric telemetry stream, Da Vinci golden-ratio proportion arcs ($\varphi = 0.618034$), interactive marigold `ff` Floating Function stave canvas, and interactive 6-line I Ching Hexagram cast plate. Zero copyrighted bitmaps are used.

//! `ODR` — Odranoel / L'œil sans yeux (AL 5.07) `[DUMP]`.
//!
//! White-box recovered from `OdranoelChushin::asoftsheerGossamerempyreumatic:::` (`0x4311d`),
//! `euclidselements::` (`PrimeA/B/C`), and `TheCaretaker::Itsallforgottennow:::` (`0x1c444e`):
//! - **Echo Cell (`Itsallforgottennow`)**: prime-length feedback delay line with an **in-loop
//!   Chamberlin SVF** (`LP / HP / BP / Notch`, selectable via `Ftype`, `Fc`, `Q`):
//!   filters the delayed signal inside the feedback path, outputs `y = reduction * delayed`,
//!   and feeds `buf[w] = input + y` back into the delay line.
//! - **Differential Parallel/Series Matrix (`asoftsheerGossamerempyreumatic`)**:
//!   wires 4 to 7 coprime-length echo cells in Akira's alternating `e0 - e1` differential pairs
//!   and `m + e2`, `m2 - e3` series cascades, with stereo `separation` offsets between L and R!

//!
//! Cells that hear the network at the same instant tick together, both channels at once:
//! cell `c` of the left channel is lane `2c`, of the right channel lane `2c + 1`.

use crate::dsp::dsv::SvfBank;

const NUM_ECHOES: usize = 7;
const LANES: usize = 2 * NUM_ECHOES;
/// Longest echo cell, in seconds (240 ms times the largest prime ratio, with room to spare).
const MAX_CELL_SECONDS: f32 = 0.750;
/// Damping of every in-loop filter.
pub const LOOP_Q: f32 = 0.55;

/// Coprime prime-derived length ratios honoring `OdranoelChushin::euclidselements::` (`PrimeA/B/C`) `[DUMP]`.
const PRIME_RATIOS_L: [f32; NUM_ECHOES] = [1.000, 1.193, 1.417, 1.691, 2.011, 2.389, 2.833];
const PRIME_RATIOS_R: [f32; NUM_ECHOES] = [1.031, 1.237, 1.471, 1.747, 2.069, 2.447, 2.903];

/// Block-constant settings for [`OdranoelProcessor`].
#[derive(Clone, Copy)]
pub struct OdranoelSettings {
    /// `0 = 4-Echo Diff`, `1 = 5-Echo Cascade`, `2 = 6-Echo Parallel`, `3 = 7-Echo Labyrinth`.
    pub topo: i64,
    /// `0 = LP`, `1 = HP`, `2 = BP`, `3 = Notch`.
    pub ftype: i64,
    /// Base prime delay length (`12..240 ms`, times prime ratios up to ~700 ms).
    pub length_ms: f32,
    /// Feedback reduction (`10..88%`).
    pub reduction_pct: f32,
    /// In-loop SVF cutoff (`120..12000 Hz`, modulated by the Floating Function).
    pub fc_hz: f32,
    /// Stereo L/R prime separation (`0..100%`).
    pub separation_pct: f32,
}

/// What each lane needs for one block: tap position, loop gain and filter tuning.
struct Tuning {
    delay: [usize; LANES],
    gain: [f32; LANES],
    fc_scale: [f32; LANES],
    fc_floor: f32,
    ticks_per_s: f32,
    ftype: i64,
}

pub struct OdranoelProcessor {
    sr: f32,
    /// One ring of `cell_len` samples per lane, end to end, all sharing `write`.
    ring: Vec<f32>,
    cell_len: usize,
    /// How much of each ring holds sound from this performance; older samples read as silence.
    filled: [usize; LANES],
    write: usize,
    lp: [f32; LANES],
    bp: [f32; LANES],
}

impl OdranoelProcessor {
    pub fn new() -> Self {
        let mut engine = Self {
            sr: 0.0,
            ring: Vec::new(),
            cell_len: 0,
            filled: [0; LANES],
            write: 0,
            lp: [0.0; LANES],
            bp: [0.0; LANES],
        };
        engine.set_sample_rate(48_000.0);
        engine
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.cell_len = (self.sr * MAX_CELL_SECONDS) as usize;
        self.ring.resize(LANES * self.cell_len, 0.0);
    }

    pub fn reset(&mut self) {
        // Forgetting is enough: no need to wipe two megabytes on the audio thread.
        self.filled = [0; LANES];
        self.write = 0;
        self.lp = [0.0; LANES];
        self.bp = [0.0; LANES];
    }

    /// `N` echo cells from lane `at` on: `TheCaretaker::Itsallforgottennow:::` (`0x1c444e`)
    /// in O(1) circular-buffer form `[DUMP]`.
    #[inline(always)]
    fn tick<const N: usize>(&mut self, at: usize, input: [f32; N], fc_mod: f32, t: &Tuning) -> [f32; N] {
        let mut svf = SvfBank::<N>::default();
        svf.lp.copy_from_slice(&self.lp[at..at + N]);
        svf.bp.copy_from_slice(&self.bp[at..at + N]);
        let mut heard = [0.0_f32; N];
        let mut f = [0.0_f32; N];
        for k in 0..N {
            let d = t.delay[at + k];
            let read = if self.write >= d { self.write - d } else { self.write + self.cell_len - d };
            if d <= self.filled[at + k] {
                heard[k] = self.ring[(at + k) * self.cell_len + read];
            }
            let fc = (fc_mod * t.fc_scale[at + k]).max(t.fc_floor);
            f[k] = (core::f32::consts::TAU * fc / t.ticks_per_s).clamp(0.0005, 1.45);
        }
        // In-loop SVF filter (`LP / HP / BP / Notch`), 2x oversampled
        let y = svf.tick_n(&heard, &f, &[LOOP_Q; N], 2, t.ftype);
        self.lp[at..at + N].copy_from_slice(&svf.lp);
        self.bp[at..at + N].copy_from_slice(&svf.bp);
        let mut out = [0.0_f32; N];
        for k in 0..N {
            out[k] = (y[k] * t.gain[at + k]).clamp(-2.0, 2.0);
            // Exact feedback write `buf[0] = input + y` with soft-saturation safety
            let fb_in = input[k] + out[k];
            self.ring[(at + k) * self.cell_len + self.write] = if fb_in.abs() > 1.25 {
                1.25 * (fb_in * 0.8).tanh()
            } else {
                fb_in
            };
            self.filled[at + k] = (self.filled[at + k] + 1).min(self.cell_len);
        }
        out
    }

    /// Stereo block through AL 5 `Odranoel` (*L'œil sans yeux*).
    pub fn process_block(
        &mut self,
        (in_l, in_r): (&[f32], &[f32]),
        (out_l, out_r): (&mut [f32], &mut [f32]),
        ff: &[f32],
        s: OdranoelSettings,
    ) {
        let n = in_l.len();
        let (in_r, out_l, out_r, ff) = (&in_r[..n], &mut out_l[..n], &mut out_r[..n], &ff[..n]);
        let base_samps = (s.length_ms * 0.001 * self.sr).clamp(16.0, self.sr * 0.25);
        let sep = (s.separation_pct * 0.01).clamp(0.0, 1.0);
        let red = (s.reduction_pct * 0.01).clamp(0.05, 0.88);

        // Per-cell loop gain and filter scale of each topology
        let (gains, scales): ([f32; NUM_ECHOES], [f32; NUM_ECHOES]) = match s.topo {
            0 => ([1.0, 0.96, 0.92, 0.88, 0.0, 0.0, 0.0], [1.0, 0.92, 0.85, 0.78, 0.0, 0.0, 0.0]),
            1 => ([1.0, 0.95, 0.92, 0.90, 0.86, 0.0, 0.0], [1.0, 0.9, 0.82, 0.76, 0.7, 0.0, 0.0]),
            2 => (
                core::array::from_fn(|i| 1.0 - 0.04 * i as f32),
                core::array::from_fn(|i| 1.0 - 0.07 * i as f32),
            ),
            _ => ([1.0, 0.96, 0.93, 0.90, 0.88, 0.85, 0.82], [1.0, 0.94, 0.88, 0.82, 0.75, 0.68, 0.60]),
        };
        let cells = match s.topo {
            0 => 4,
            1 => 5,
            2 => 6,
            _ => 7,
        };
        let mut t = Tuning {
            delay: [16; LANES],
            gain: [0.0; LANES],
            fc_scale: [0.0; LANES],
            fc_floor: if s.topo == 2 { 80.0 } else { 0.0 },
            ticks_per_s: self.sr * 2.0,
            ftype: s.ftype,
        };
        for c in 0..NUM_ECHOES {
            for ch in 0..2 {
                let right = if ch == 0 { PRIME_RATIOS_L[c] } else { PRIME_RATIOS_R[c] };
                let ratio = PRIME_RATIOS_L[c] * (1.0 - sep) + right * sep;
                let k = 2 * c + ch;
                t.delay[k] = ((base_samps * ratio) as usize).clamp(16, self.cell_len - 2);
                t.gain[k] = red * gains[c];
                t.fc_scale[k] = scales[c];
                if c >= cells {
                    // A cell that joins later starts empty instead of replaying an old tail
                    self.filled[k] = 0;
                }
            }
        }

        for i in 0..n {
            let (l, r) = (in_l[i], in_r[i]);
            // Subtle FF modulation on the in-loop SVF cutoff
            let fc = (s.fc_hz * (0.65 + 0.7 * ff[i])).clamp(80.0, self.sr * 0.42);
            let y: [f32; 2] = match s.topo {
                0 => {
                    // Exact 4-echo differential topology from 0x43149 `[DUMP]`:
                    // m = e0(x) - e1(x); m2 = m + e2(m); out = m2 - e3(m2)
                    let e = self.tick::<4>(0, [l, r, l, r], fc, &t);
                    let m = [(e[0] - e[2]) * 0.707, (e[1] - e[3]) * 0.707];
                    let e2 = self.tick::<2>(4, m, fc, &t);
                    let m2 = [(m[0] + e2[0]) * 0.707, (m[1] + e2[1]) * 0.707];
                    let e3 = self.tick::<2>(6, m2, fc, &t);
                    core::array::from_fn(|c| (m2[c] - e3[c]) * 0.78)
                }
                1 => {
                    // 5-echo alternating series/parallel cascade
                    let e = self.tick::<6>(0, [l, r, l, r, l, r], fc, &t);
                    let bus: [f32; 2] = core::array::from_fn(|c| (e[c] - e[2 + c] + e[4 + c]) * 0.58);
                    let e3 = self.tick::<2>(6, bus, fc, &t);
                    let e4 = self.tick::<2>(8, core::array::from_fn(|c| bus[c] - e3[c] * 0.5), fc, &t);
                    core::array::from_fn(|c| (bus[c] + e3[c] * 0.65 - e4[c] * 0.65) * 0.75)
                }
                2 => {
                    // 6-echo lush parallel differential bank
                    let e = self.tick::<12>(0, core::array::from_fn(|k| if k % 2 == 0 { l } else { r }), fc, &t);
                    core::array::from_fn(|c| {
                        (e[c] - e[2 + c] + e[4 + c] - e[6 + c] + e[8 + c] - e[10 + c]) * 0.45
                    })
                }
                _ => {
                    // 7-echo Labyrinth: 4 parallel primes -> 3 cascaded differential diffusers
                    let p = self.tick::<8>(0, [l, r, l, r, l, r, l, r], fc, &t);
                    let a: [f32; 2] = core::array::from_fn(|c| (p[c] - p[2 + c]) * 0.62);
                    let b: [f32; 2] = core::array::from_fn(|c| (p[4 + c] + p[6 + c]) * 0.62);
                    let d = self.tick::<4>(8, [a[0], a[1], b[0], b[1]], fc, &t);
                    let c6 = self.tick::<2>(12, core::array::from_fn(|c| (d[c] - d[2 + c]) * 0.65), fc, &t);
                    core::array::from_fn(|c| {
                        (a[c] * 0.45 + b[c] * 0.45 + d[c] * 0.4 - d[2 + c] * 0.4 + c6[c] * 0.55) * 0.72
                    })
                }
            };
            self.write = if self.write + 1 == self.cell_len { 0 } else { self.write + 1 };
            out_l[i] = y[0].clamp(-1.8, 1.8);
            out_r[i] = y[1].clamp(-1.8, 1.8);
        }
    }
}

impl Default for OdranoelProcessor {
    fn default() -> Self {
        Self::new()
    }
}

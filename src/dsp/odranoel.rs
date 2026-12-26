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

use crate::dsp::dsv::ChamberlinSvf;

const NUM_ECHOES: usize = 7;
/// Up to ~0.75 s per echo cell @ 48 kHz (or ~0.19 s @ 192 kHz), pre-allocated once.
const MAX_CELL_DELAY: usize = 36_000;

/// Coprime prime-derived length ratios honoring `OdranoelChushin::euclidselements::` (`PrimeA/B/C`) `[DUMP]`.
const PRIME_RATIOS_L: [f32; NUM_ECHOES] = [1.000, 1.193, 1.417, 1.691, 2.011, 2.389, 2.833];
const PRIME_RATIOS_R: [f32; NUM_ECHOES] = [1.031, 1.237, 1.471, 1.747, 2.069, 2.447, 2.903];

struct CaretakerCell {
    buf: Vec<f32>,
    write: usize,
    svf: ChamberlinSvf,
}

impl CaretakerCell {
    fn new() -> Self {
        Self {
            buf: vec![0.0; MAX_CELL_DELAY],
            write: 0,
            svf: ChamberlinSvf::default(),
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write = 0;
        self.svf.reset();
    }

    /// Exact `TheCaretaker::Itsallforgottennow:::` (`0x1c444e`) in O(1) circular-buffer form `[DUMP]`.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn tick(&mut self, input: f32, delay_samps: usize, reduction: f32, fc_hz: f32, q: f32, ftype: i64, sr: f32) -> f32 {
        let d = delay_samps.clamp(8, MAX_CELL_DELAY - 2);
        let read = (self.write + MAX_CELL_DELAY - d) % MAX_CELL_DELAY;
        let raw_delayed = self.buf[read];
        // In-loop SVF filter (`LP / HP / BP / Notch`)
        let filtered = self.svf.tick_oversampled(raw_delayed, fc_hz, q, 2, sr, ftype);
        let y = (filtered * reduction).clamp(-2.0, 2.0);
        // Exact feedback write `buf[0] = input + y` with soft-saturation safety
        let fb_in = input + y;
        self.buf[self.write] = if fb_in.abs() > 1.25 {
            1.25 * (fb_in * 0.8).tanh()
        } else {
            fb_in
        };
        self.write = (self.write + 1) % MAX_CELL_DELAY;
        y
    }
}

pub struct OdranoelProcessor {
    sr: f32,
    cells_l: Vec<CaretakerCell>,
    cells_r: Vec<CaretakerCell>,
}

impl OdranoelProcessor {
    pub fn new() -> Self {
        let mut cells_l = Vec::with_capacity(NUM_ECHOES);
        let mut cells_r = Vec::with_capacity(NUM_ECHOES);
        for _ in 0..NUM_ECHOES {
            cells_l.push(CaretakerCell::new());
            cells_r.push(CaretakerCell::new());
        }
        Self {
            sr: 48000.0,
            cells_l,
            cells_r,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        for c in &mut self.cells_l {
            c.reset();
        }
        for c in &mut self.cells_r {
            c.reset();
        }
    }

    /// Processes a stereo sample pair through AL 5 `Odranoel` (*L'œil sans yeux*).
    /// - `topo`: `0 = 4-Echo Diff`, `1 = 5-Echo Cascade`, `2 = 6-Echo Parallel`, `3 = 7-Echo Labyrinth`
    /// - `ftype`: `0 = LP`, `1 = HP`, `2 = BP`, `3 = Notch`
    /// - `length_ms`: base prime delay length (`12..250 ms`, multiplied by prime ratios up to ~700 ms!)
    /// - `reduction_pct`: feedback reduction (`10..88%`)
    /// - `fc_hz`: in-loop SVF cutoff (`120..12000 Hz`, modulated by Floating Function)
    /// - `separation_pct`: stereo L/R prime separation (`0..100%`)
    /// - `ff_val`: Floating Function `[0, 1]`
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        topo: i64,
        ftype: i64,
        length_ms: f32,
        reduction_pct: f32,
        fc_hz: f32,
        separation_pct: f32,
        ff_val: f32,
    ) -> (f32, f32) {
        let base_samps = (length_ms * 0.001 * self.sr).clamp(16.0, 12_000.0);
        let sep = (separation_pct * 0.01).clamp(0.0, 1.0);
        let red = (reduction_pct * 0.01).clamp(0.05, 0.88);
        // Subtle FF modulation on the in-loop SVF cutoff
        let fc_mod = (fc_hz * (0.65 + 0.7 * ff_val)).clamp(80.0, self.sr * 0.42);
        let q = 0.55_f32;

        let run_net = |cells: &mut [CaretakerCell], x: f32, ratios_a: &[f32; 7], ratios_b: &[f32; 7]| -> f32 {
            let mut d = [0usize; NUM_ECHOES];
            for i in 0..NUM_ECHOES {
                let r = ratios_a[i] * (1.0 - sep) + ratios_b[i] * sep;
                d[i] = ((base_samps * r) as usize).clamp(16, MAX_CELL_DELAY - 2);
            }
            match topo {
                0 => {
                    // Exact 4-echo differential topology from 0x43149 `[DUMP]`:
                    // m = e0(x) - e1(x); m2 = m + e2(m); out = m2 - e3(m2)
                    let e0 = cells[0].tick(x, d[0], red, fc_mod, q, ftype, self.sr);
                    let e1 = cells[1].tick(x, d[1], red * 0.96, fc_mod * 0.92, q, ftype, self.sr);
                    let m = (e0 - e1) * 0.707;
                    let e2 = cells[2].tick(m, d[2], red * 0.92, fc_mod * 0.85, q, ftype, self.sr);
                    let m2 = (m + e2) * 0.707;
                    let e3 = cells[3].tick(m2, d[3], red * 0.88, fc_mod * 0.78, q, ftype, self.sr);
                    (m2 - e3) * 0.78
                }
                1 => {
                    // 5-echo alternating series/parallel cascade
                    let e0 = cells[0].tick(x, d[0], red, fc_mod, q, ftype, self.sr);
                    let e1 = cells[1].tick(x, d[1], red * 0.95, fc_mod * 0.9, q, ftype, self.sr);
                    let e2 = cells[2].tick(x, d[2], red * 0.92, fc_mod * 0.82, q, ftype, self.sr);
                    let bus = (e0 - e1 + e2) * 0.58;
                    let e3 = cells[3].tick(bus, d[3], red * 0.90, fc_mod * 0.76, q, ftype, self.sr);
                    let e4 = cells[4].tick(bus - e3 * 0.5, d[4], red * 0.86, fc_mod * 0.7, q, ftype, self.sr);
                    (bus + e3 * 0.65 - e4 * 0.65) * 0.75
                }
                2 => {
                    // 6-echo lush parallel differential bank
                    let mut sum = 0.0_f32;
                    for i in 0..6 {
                        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                        let g = red * (1.0 - 0.04 * i as f32);
                        let fc_i = (fc_mod * (1.0 - 0.07 * i as f32)).max(80.0);
                        sum += sign * cells[i].tick(x, d[i], g, fc_i, q, ftype, self.sr);
                    }
                    sum * 0.45
                }
                _ => {
                    // 7-echo Labyrinth: 4 parallel primes -> 3 cascaded differential diffusers
                    let p0 = cells[0].tick(x, d[0], red, fc_mod, q, ftype, self.sr);
                    let p1 = cells[1].tick(x, d[1], red * 0.96, fc_mod * 0.94, q, ftype, self.sr);
                    let p2 = cells[2].tick(x, d[2], red * 0.93, fc_mod * 0.88, q, ftype, self.sr);
                    let p3 = cells[3].tick(x, d[3], red * 0.90, fc_mod * 0.82, q, ftype, self.sr);
                    let a = (p0 - p1) * 0.62;
                    let b = (p2 + p3) * 0.62;
                    let c4 = cells[4].tick(a, d[4], red * 0.88, fc_mod * 0.75, q, ftype, self.sr);
                    let c5 = cells[5].tick(b, d[5], red * 0.85, fc_mod * 0.68, q, ftype, self.sr);
                    let c6 = cells[6].tick((c4 - c5) * 0.65, d[6], red * 0.82, fc_mod * 0.60, q, ftype, self.sr);
                    (a * 0.45 + b * 0.45 + c4 * 0.4 - c5 * 0.4 + c6 * 0.55) * 0.72
                }
            }
        };

        let out_l = run_net(&mut self.cells_l, in_l, &PRIME_RATIOS_L, &PRIME_RATIOS_L);
        let out_r = run_net(&mut self.cells_r, in_r, &PRIME_RATIOS_L, &PRIME_RATIOS_R);
        (out_l.clamp(-1.8, 1.8), out_r.clamp(-1.8, 1.8))
    }
}

impl Default for OdranoelProcessor {
    fn default() -> Self {
        Self::new()
    }
}

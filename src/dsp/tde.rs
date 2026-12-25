//! Time Domain Erosion (`TDE`) — recovered from AL 2.0.4 `InitFibonacciErosion`
//! (`0x000627e4`), `Process_TDE` (`0x000633bc`), and `.Abrade` (`0x001c3294`) [DUMP].
//!
//! Uses the exact Golden Ratio inverse `PHI_INV = 0.6180339887499` to descend
//! through Fibonacci sub-chunk scales and apply all 5 authentic `TDE FLEWOUERE`
//! (`MENU 148`) flavors:
//! 0: Eroysion (stochastic `1/k` normalization)
//! 1: Caustique Eroysion (`.Abrade` 16-bit write-scale overdrive saturation)
//! 2: Sylcke Eroysion (deterministic full-cascade normalization)
//! 3: Vext Eroysion (parallel non-recursive Fibonacci layer accumulation)
//! 4: Negatif Eroysion (signed squaring `x * |x|`, inverse erosion)

use crate::dsp::rng::KatunRng;
use core::f32::consts::PI;

/// [DUMP] Exact Golden Ratio constant from AL 2.0.4 `InitFibonacciErosion`.
pub const PHI_INV: f64 = 0.618_033_988_749_9;

const MAX_TDE_CHUNK: usize = 32768; // ~680 ms @ 48 kHz
const MAX_SCALES: usize = 24;

pub struct TdeProcessor {
    sr: f32,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    work_l: Vec<f32>,
    work_r: Vec<f32>,
    prev_tail_l: Vec<f32>,
    prev_tail_r: Vec<f32>,
    write_pos: usize,
    read_pos: usize,
    active_len: usize,
    ready: bool,
}

impl TdeProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            in_l: vec![0.0; MAX_TDE_CHUNK],
            in_r: vec![0.0; MAX_TDE_CHUNK],
            out_l: vec![0.0; MAX_TDE_CHUNK],
            out_r: vec![0.0; MAX_TDE_CHUNK],
            work_l: vec![0.0; MAX_TDE_CHUNK],
            work_r: vec![0.0; MAX_TDE_CHUNK],
            prev_tail_l: vec![0.0; 2048],
            prev_tail_r: vec![0.0; 2048],
            write_pos: 0,
            read_pos: 0,
            active_len: 4096,
            ready: false,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.in_l.fill(0.0);
        self.in_r.fill(0.0);
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        self.work_l.fill(0.0);
        self.work_r.fill(0.0);
        self.prev_tail_l.fill(0.0);
        self.prev_tail_r.fill(0.0);
        self.write_pos = 0;
        self.read_pos = 0;
        self.ready = false;
    }

    /// Compute the exact `[DUMP]` descending Fibonacci scale lengths.
    pub fn fibonacci_scales(chunk_len: usize, min_len: usize, out: &mut [usize; MAX_SCALES]) -> usize {
        let mut count = 0usize;
        let mut cur = chunk_len.max(4);
        let floor = min_len.clamp(4, cur);
        while count < MAX_SCALES && cur >= floor {
            out[count] = cur;
            count += 1;
            let next = ((cur as f64) * PHI_INV).trunc() as usize;
            if next >= cur || next < floor {
                break;
            }
            cur = next;
        }
        count.max(1)
    }

    /// Pure slice erosion function (also directly unit-testable!).
    #[allow(clippy::too_many_arguments)]
    pub fn erode_channel(
        src: &[f32],
        dst: &mut [f32],
        work: &mut [f32],
        min_len: usize,
        flavor: usize,
        depth: f32,
        floor_amp: f32,
        rng: &mut KatunRng,
    ) {
        let n = src.len().min(dst.len()).min(work.len());
        if n == 0 {
            return;
        }
        let mut scales = [0usize; MAX_SCALES];
        let num_scales = Self::fibonacci_scales(n, min_len, &mut scales);

        // Quick silence gate: never lift absolute noise floor when source chunk is quiet
        let mut chunk_peak = 0.0_f32;
        for &s in &src[..n] {
            let a = s.abs();
            if a > chunk_peak {
                chunk_peak = a;
            }
        }
        if chunk_peak < floor_amp {
            dst[..n].copy_from_slice(&src[..n]);
            return;
        }

        match flavor {
            0 | 2 => {
                // 0: Eroysion (stochastic 1/(k+1)) | 2: Sylcke (deterministic full cascade)
                dst[..n].copy_from_slice(&src[..n]);
                let deterministic = flavor == 2;
                for (k, &win) in scales[..num_scales].iter().enumerate() {
                    let prob = if deterministic {
                        1.0_f32
                    } else {
                        1.0_f32 / (k as f32 + 1.0)
                    };
                    let mut pos = 0usize;
                    while pos < n {
                        let end = (pos + win).min(n);
                        if deterministic || rng.chance(prob) {
                            let mut pk = 0.0_f32;
                            for &s in &dst[pos..end] {
                                let a = s.abs();
                                if a > pk {
                                    pk = a;
                                }
                            }
                            if pk > floor_amp {
                                let target_scale = (chunk_peak.max(0.55) / pk).min(24.0);
                                let gain = 1.0 + (target_scale - 1.0) * depth;
                                for s in &mut dst[pos..end] {
                                    *s = (*s * gain).clamp(-1.0, 1.0);
                                }
                            }
                        }
                        pos = end;
                    }
                }
            }
            1 => {
                // 1: Caustique Eroysion (`.Abrade` 16-bit write-scale overdrive saturation [DUMP])
                dst[..n].copy_from_slice(&src[..n]);
                let drive = 1.0 + depth * 4.5;
                for (k, &win) in scales[..num_scales].iter().enumerate() {
                    let prob = 1.0_f32 / (k as f32 + 1.0);
                    let mut pos = 0usize;
                    while pos < n {
                        let end = (pos + win).min(n);
                        if rng.chance(prob) {
                            let mut pk = 0.0_f32;
                            for &s in &dst[pos..end] {
                                let a = s.abs();
                                if a > pk {
                                    pk = a;
                                }
                            }
                            if pk > floor_amp {
                                // [DUMP] 32767.0 / max_abs quantized Q15 overdrive
                                let scale_q15 = ((32767.0 / pk) * drive).min(32767.0 * 16.0);
                                for s in &mut dst[pos..end] {
                                    let q = (*s * scale_q15).clamp(-32767.0, 32767.0).trunc();
                                    *s = (q / 32767.0) * 0.72;
                                }
                            }
                        }
                        pos = end;
                    }
                }
            }
            3 => {
                // 3: Vext Eroysion — parallel non-recursive accumulation from untouched source
                dst[..n].fill(0.0);
                let inv_scales = 1.0 / (num_scales as f32).max(1.0);
                for &win in &scales[..num_scales] {
                    work[..n].copy_from_slice(&src[..n]);
                    let mut pos = 0usize;
                    while pos < n {
                        let end = (pos + win).min(n);
                        let mut pk = 0.0_f32;
                        for &s in &work[pos..end] {
                            let a = s.abs();
                            if a > pk {
                                pk = a;
                            }
                        }
                        if pk > floor_amp {
                            let g = 1.0 + ((chunk_peak.max(0.55) / pk).min(20.0) - 1.0) * depth;
                            for i in pos..end {
                                dst[i] += (work[i] * g).clamp(-1.0, 1.0) * inv_scales;
                            }
                        } else {
                            for i in pos..end {
                                dst[i] += work[i] * inv_scales;
                            }
                        }
                        pos = end;
                    }
                }
            }
            _ => {
                // 4: Negatif Eroysion — signed squaring `x * |x|` across Fibonacci passes [DUMP]
                dst[..n].copy_from_slice(&src[..n]);
                let passes = (1 + (depth * (num_scales.min(5) as f32)) as usize).min(num_scales);
                for &win in &scales[..passes] {
                    let mut pos = 0usize;
                    while pos < n {
                        let end = (pos + win).min(n);
                        let mut pk = 0.0_f32;
                        for &s in &dst[pos..end] {
                            let a = s.abs();
                            if a > pk {
                                pk = a;
                            }
                        }
                        if pk > floor_amp {
                            let inv_pk = 1.0 / pk;
                            for s in &mut dst[pos..end] {
                                let norm = *s * inv_pk;
                                let sq = norm * norm.abs(); // [DUMP] x * |x|
                                *s = (*s * (1.0 - depth) + (sq * pk) * depth).clamp(-1.0, 1.0);
                            }
                        }
                        pos = end;
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        flavor: usize,
        chunk_ms: f32,
        min_ms: f32,
        depth: f32,
        floor_db: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        let target_len = ((chunk_ms * 0.001 * self.sr) as usize).clamp(128, MAX_TDE_CHUNK);
        if !self.ready && self.write_pos == 0 {
            self.active_len = target_len;
        }

        self.in_l[self.write_pos] = in_l;
        self.in_r[self.write_pos] = in_r;

        let (yl, yr) = if self.ready {
            (self.out_l[self.read_pos], self.out_r[self.read_pos])
        } else {
            // Smooth zero-latency pass while first chunk collects
            (in_l * 0.5, in_r * 0.5)
        };

        self.write_pos += 1;
        if self.ready {
            self.read_pos = (self.read_pos + 1) % self.active_len.max(1);
        }

        if self.write_pos >= self.active_len {
            let n = self.active_len;
            let min_len = ((min_ms * 0.001 * self.sr) as usize).clamp(8, n / 2);
            let floor_amp = 10.0_f32.powf(floor_db * 0.05);
            let xfade = (n / 12).clamp(16, 512).min(self.prev_tail_l.len());

            // Save end of previous output frame for smooth boundary crossfade [DESIGN]
            if self.ready {
                for i in 0..xfade {
                    let src_idx = n.saturating_sub(xfade) + i;
                    self.prev_tail_l[i] = self.out_l[src_idx];
                    self.prev_tail_r[i] = self.out_r[src_idx];
                }
            }

            Self::erode_channel(
                &self.in_l[..n],
                &mut self.out_l[..n],
                &mut self.work_l[..n],
                min_len,
                flavor,
                depth.clamp(0.0, 1.0),
                floor_amp,
                rng,
            );
            Self::erode_channel(
                &self.in_r[..n],
                &mut self.out_r[..n],
                &mut self.work_r[..n],
                min_len,
                flavor,
                depth.clamp(0.0, 1.0),
                floor_amp,
                rng,
            );

            // Half-cosine crossfade across chunk boundary to prevent hard step clicks
            if self.ready {
                for i in 0..xfade {
                    let t = 0.5 - 0.5 * (PI * i as f32 / xfade as f32).cos();
                    self.out_l[i] = self.prev_tail_l[i] * (1.0 - t) + self.out_l[i] * t;
                    self.out_r[i] = self.prev_tail_r[i] * (1.0 - t) + self.out_r[i] * t;
                }
            }

            self.write_pos = 0;
            self.read_pos = 0;
            self.active_len = target_len;
            self.ready = true;
        }

        (yl, yr)
    }
}

impl Default for TdeProcessor {
    fn default() -> Self {
        Self::new()
    }
}

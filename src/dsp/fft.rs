//! Allocation-free radix-2 complex & real FFT matching AL 2.0.4's `RealFFT` /
//! `ConvolveChunks` (`0x000187bc`) for zero-padded chunk convolution [DESIGN].

use core::f32::consts::TAU;

pub const MAX_FFT_SIZE: usize = 4096;

pub struct Radix2Fft {
    twiddle_cos: [f32; MAX_FFT_SIZE / 2],
    twiddle_sin: [f32; MAX_FFT_SIZE / 2],
}

impl Radix2Fft {
    pub fn new() -> Self {
        let mut twiddle_cos = [0.0_f32; MAX_FFT_SIZE / 2];
        let mut twiddle_sin = [0.0_f32; MAX_FFT_SIZE / 2];
        for i in 0..(MAX_FFT_SIZE / 2) {
            let angle = -TAU * (i as f32) / (MAX_FFT_SIZE as f32);
            twiddle_cos[i] = angle.cos();
            twiddle_sin[i] = angle.sin();
        }
        Self {
            twiddle_cos,
            twiddle_sin,
        }
    }

    /// In-place radix-2 Cooley-Tukey FFT on separate `re[..n]` and `im[..n]`.
    /// `n` must be a power of 2 <= `MAX_FFT_SIZE`.
    pub fn fft_complex(&self, re: &mut [f32], im: &mut [f32], n: usize, inverse: bool) {
        debug_assert!(n.is_power_of_two() && n <= MAX_FFT_SIZE);

        // Bit-reversal permutation
        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }

        let sign = if inverse { -1.0_f32 } else { 1.0_f32 };
        let mut len = 2usize;
        while len <= n {
            let half = len >> 1;
            let stride = MAX_FFT_SIZE / len;
            let mut base = 0usize;
            while base < n {
                for k in 0..half {
                    let idx = k * stride;
                    let wr = self.twiddle_cos[idx];
                    let wi = sign * self.twiddle_sin[idx];

                    let u_idx = base + k;
                    let v_idx = u_idx + half;
                    let vr = re[v_idx];
                    let vi = im[v_idx];

                    let tr = wr * vr - wi * vi;
                    let ti = wr * vi + wi * vr;

                    re[v_idx] = re[u_idx] - tr;
                    im[v_idx] = im[u_idx] - ti;
                    re[u_idx] += tr;
                    im[u_idx] += ti;
                }
                base += len;
            }
            len <<= 1;
        }

        if inverse {
            let inv_n = 1.0 / n as f32;
            for i in 0..n {
                re[i] *= inv_n;
                im[i] *= inv_n;
            }
        }
    }
}

impl Default for Radix2Fft {
    fn default() -> Self {
        Self::new()
    }
}

//! Allocation-free radix-2 complex FFT matching AL 2.0.4's `RealFFT` /
//! `ConvolveChunks` (`0x000187bc`) for zero-padded chunk convolution [DESIGN].
//!
//! Each stage keeps its own contiguous run of twiddles, so the butterflies read memory
//! in order and vectorise. The arithmetic is the plain radix-2 butterfly, unchanged:
//! the output is the same to the last bit as the strided version it replaced
//! (`the_fft_matches_a_plain_radix_2_bit_for_bit`).

use core::f32::consts::TAU;

pub const MAX_FFT_SIZE: usize = 4096;

pub struct Radix2Fft {
    /// Twiddles for the stage with half-length `h` live at `[h..2h]`.
    cos: Vec<f32>,
    sin: Vec<f32>,
}

impl Radix2Fft {
    pub fn new() -> Self {
        let mut cos = vec![0.0_f32; MAX_FFT_SIZE];
        let mut sin = vec![0.0_f32; MAX_FFT_SIZE];
        // The last stage uses every twiddle; the earlier ones take every 2nd, 4th, 8th...
        let last = MAX_FFT_SIZE / 2;
        for k in 0..last {
            let angle = -TAU * (k as f32) / (MAX_FFT_SIZE as f32);
            cos[last + k] = angle.cos();
            sin[last + k] = angle.sin();
        }
        let mut half = last / 2;
        while half > 0 {
            for k in 0..half {
                cos[half + k] = cos[2 * half + 2 * k];
                sin[half + k] = sin[2 * half + 2 * k];
            }
            half /= 2;
        }
        Self { cos, sin }
    }

    /// In-place radix-2 Cooley-Tukey FFT on separate `re[..n]` and `im[..n]`.
    /// `n` must be a power of 2 <= `MAX_FFT_SIZE`.
    pub fn fft_complex(&self, re: &mut [f32], im: &mut [f32], n: usize, inverse: bool) {
        debug_assert!(n.is_power_of_two() && n <= MAX_FFT_SIZE);
        let re = &mut re[..n];
        let im = &mut im[..n];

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
        let mut half = 1usize;
        while half < n {
            let wr = &self.cos[half..2 * half];
            let wi = &self.sin[half..2 * half];
            for (r, i) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
                let (ur, vr) = r.split_at_mut(half);
                let (ui, vi) = i.split_at_mut(half);
                for ((((ur, vr), ui), vi), (&wr, &wi)) in
                    ur.iter_mut().zip(vr).zip(ui).zip(vi).zip(wr.iter().zip(wi))
                {
                    let wi = sign * wi;
                    let tr = wr * *vr - wi * *vi;
                    let ti = wr * *vi + wi * *vr;
                    *vr = *ur - tr;
                    *vi = *ui - ti;
                    *ur += tr;
                    *ui += ti;
                }
            }
            half <<= 1;
        }

        if inverse {
            let inv_n = 1.0 / n as f32;
            for (r, i) in re.iter_mut().zip(im.iter_mut()) {
                *r *= inv_n;
                *i *= inv_n;
            }
        }
    }
}

impl Default for Radix2Fft {
    fn default() -> Self {
        Self::new()
    }
}

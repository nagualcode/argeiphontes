//! Convolved Concatenation (`CCC`) — recovered from AL 2.0.4 `Process_CCC` (`0x008b60bc`),
//! `CalcDifferential` (`0x008b6048`), `ConvolveChunks` (`0x000187bc`), `.Fnorm` (`0x000166d0`),
//! and `CCCOverlap` (`0x008b658c`) [DUMP].
//!
//! Exact `[DUMP]` formulas:
//! - `CalcDifferential(d)`: `fade_pct = 10 + 0.1 * d`, `overlap_pct = 5 + 0.4 * (101 - d)`
//! - Impulse chunk windowed by any of all 9 AL 2.0.4 windows (including `Carte` & `Rabelais`)
//! - Zero-padded radix-2 FFT convolution -> `.Fnorm` (exact `0.005` floor) -> fade -> OLA

use crate::dsp::fastmath::peak_abs;
use crate::dsp::fft::{MAX_FFT_SIZE, Radix2Fft};
use crate::dsp::rng::KatunRng;
use crate::dsp::windows::{WindowType, chunk_fade_in_out, fill_window, fnorm_in_place};
use crate::params::CCC_FFT_SIZES;

const OUT_RING_LEN: usize = 16384;

/// Exact `[DUMP]` AL 2.0.4 `CalcDifferential` (`0x008b6048`).
#[inline]
pub fn calc_differential(d: f32) -> (f32, f32) {
    let diff = d.clamp(1.0, 100.0);
    let fade_pct = 10.0 + 0.1 * diff;
    let overlap_pct = 5.0 + 0.4 * (101.0 - diff);
    (fade_pct, overlap_pct)
}

pub struct CccProcessor {
    fft: Radix2Fft,
    in_src_l: Vec<f32>,
    in_src_r: Vec<f32>,
    in_tgt_l: Vec<f32>,
    in_tgt_r: Vec<f32>,
    win_buf: Vec<f32>,
    /// What `win_buf` holds, when it is a window that never changes.
    win_key: Option<(WindowType, usize)>,
    a_re: Vec<f32>,
    a_im: Vec<f32>,
    b_re: Vec<f32>,
    b_im: Vec<f32>,
    conv_buf: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    in_pos: usize,
    out_read: usize,
    out_write: usize,
}

impl CccProcessor {
    pub fn new() -> Self {
        Self {
            fft: Radix2Fft::new(),
            in_src_l: vec![0.0; MAX_FFT_SIZE],
            in_src_r: vec![0.0; MAX_FFT_SIZE],
            in_tgt_l: vec![0.0; MAX_FFT_SIZE],
            in_tgt_r: vec![0.0; MAX_FFT_SIZE],
            win_buf: vec![0.0; MAX_FFT_SIZE],
            win_key: None,
            a_re: vec![0.0; MAX_FFT_SIZE],
            a_im: vec![0.0; MAX_FFT_SIZE],
            b_re: vec![0.0; MAX_FFT_SIZE],
            b_im: vec![0.0; MAX_FFT_SIZE],
            conv_buf: vec![0.0; MAX_FFT_SIZE],
            out_l: vec![0.0; OUT_RING_LEN],
            out_r: vec![0.0; OUT_RING_LEN],
            in_pos: 0,
            out_read: 0,
            out_write: 0,
        }
    }

    pub fn reset(&mut self) {
        self.in_src_l.fill(0.0);
        self.in_src_r.fill(0.0);
        self.in_tgt_l.fill(0.0);
        self.in_tgt_r.fill(0.0);
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        self.in_pos = 0;
        self.out_read = 0;
        self.out_write = 0;
    }

    /// Zero-padded FFT convolution of `src[..chunk_len]` with windowed `tgt[..chunk_len]`,
    /// followed by `.Fnorm` and `ChunkFadeInAndOut`.
    #[allow(clippy::too_many_arguments)]
    fn convolve_channel(
        fft: &Radix2Fft,
        src: &[f32],
        tgt: &[f32],
        win: &[f32],
        a_re: &mut [f32],
        a_im: &mut [f32],
        b_re: &mut [f32],
        b_im: &mut [f32],
        conv_out: &mut [f32],
        chunk_len: usize,
        norm_floor: f32,
        ir_tilt: f32,
        fade_len: usize,
    ) {
        let fft_n = (chunk_len * 2).min(MAX_FFT_SIZE);
        // Zero-pad both inputs into FFT buffers
        a_re[..fft_n].fill(0.0);
        a_im[..fft_n].fill(0.0);
        b_re[..fft_n].fill(0.0);
        b_im[..fft_n].fill(0.0);

        let src_pk = peak_abs(&src[..chunk_len]);
        for i in 0..chunk_len {
            a_re[i] = src[i] * win[i];
            b_re[i] = tgt[i] * win[i];
        }

        if src_pk < 1e-6 {
            conv_out[..chunk_len].fill(0.0);
            return;
        }

        fft.fft_complex(a_re, a_im, fft_n, false);
        fft.fft_complex(b_re, b_im, fft_n, false);

        // Complex spectral multiply with optional IR brightness tilt
        let half = fft_n / 2;
        let tilt = ir_tilt.clamp(-1.0, 1.0);
        let (a_re, a_im) = (&mut a_re[..fft_n], &mut a_im[..fft_n]);
        let (b_re, b_im) = (&b_re[..fft_n], &b_im[..fft_n]);
        for k in 0..fft_n {
            let bin_dist = if k <= half { k } else { fft_n - k };
            let bin_norm = bin_dist as f32 / half.max(1) as f32;
            let eq = (1.0 + tilt * (bin_norm - 0.35)).clamp(0.15, 2.5);
            let ar = a_re[k];
            let ai = a_im[k];
            let br = b_re[k] * eq;
            let bi = b_im[k] * eq;
            a_re[k] = ar * br - ai * bi;
            a_im[k] = ar * bi + ai * br;
        }

        fft.fft_complex(a_re, a_im, fft_n, true);

        // Copy first `chunk_len` samples (classic AL2 chunk-aligned convolution)
        conv_out[..chunk_len].copy_from_slice(&a_re[..chunk_len]);

        // [DUMP] `.Fnorm` peak normalization with `0.005` floor, scaled smoothly by input peak
        // so silent passages stay quiet while musical transients bloom!
        let _ = fnorm_in_place(&mut conv_out[..chunk_len], norm_floor);
        let env_scale = src_pk.clamp(0.0, 1.0).powf(0.65);
        for s in &mut conv_out[..chunk_len] {
            *s *= env_scale;
        }
        chunk_fade_in_out(&mut conv_out[..chunk_len], fade_len);
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        src_l: f32,
        src_r: f32,
        tgt_l: f32,
        tgt_r: f32,
        fft_idx: usize,
        differential: f32,
        norm_floor: f32,
        ir_tilt_pct: f32,
        window: WindowType,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        let chunk_len = CCC_FFT_SIZES[fft_idx.min(3)];

        self.in_src_l[self.in_pos] = src_l;
        self.in_src_r[self.in_pos] = src_r;
        self.in_tgt_l[self.in_pos] = tgt_l;
        self.in_tgt_r[self.in_pos] = tgt_r;
        self.in_pos += 1;

        if self.in_pos >= chunk_len {
            let eff_diff = (differential * (0.65 + 0.7 * ff_val)).clamp(1.0, 100.0);
            let (fade_pct, overlap_pct) = calc_differential(eff_diff);
            let fade_len = ((chunk_len as f32 * fade_pct * 0.01) as usize).clamp(8, chunk_len / 2);
            let overlap_len = ((chunk_len as f32 * overlap_pct * 0.01) as usize).clamp(0, chunk_len - 32);
            let hop = (chunk_len - overlap_len).max(64);

            // Seven of the nine windows are fixed curves; only Carte and Rabelais throw dice
            let stochastic = matches!(window, WindowType::Carte | WindowType::Rabelais);
            let key = (!stochastic).then_some((window, chunk_len));
            if key.is_none() || key != self.win_key {
                fill_window(&mut self.win_buf, chunk_len, window, rng);
                self.win_key = key;
            }
            let tilt = ir_tilt_pct * 0.01;

            // Left channel
            Self::convolve_channel(
                &self.fft,
                &self.in_src_l,
                &self.in_tgt_l,
                &self.win_buf,
                &mut self.a_re,
                &mut self.a_im,
                &mut self.b_re,
                &mut self.b_im,
                &mut self.conv_buf,
                chunk_len,
                norm_floor,
                tilt,
                fade_len,
            );
            let ola_gain = (hop as f32 / chunk_len as f32).sqrt().clamp(0.45, 1.0);
            let write_base = self.out_read;
            for i in 0..chunk_len {
                let dst = (write_base + i) % OUT_RING_LEN;
                self.out_l[dst] = (self.out_l[dst] + self.conv_buf[i] * ola_gain).clamp(-1.5, 1.5);
            }

            // Right channel
            Self::convolve_channel(
                &self.fft,
                &self.in_src_r,
                &self.in_tgt_r,
                &self.win_buf,
                &mut self.a_re,
                &mut self.a_im,
                &mut self.b_re,
                &mut self.b_im,
                &mut self.conv_buf,
                chunk_len,
                norm_floor,
                tilt,
                fade_len,
            );
            for i in 0..chunk_len {
                let dst = (write_base + i) % OUT_RING_LEN;
                self.out_r[dst] = (self.out_r[dst] + self.conv_buf[i] * ola_gain).clamp(-1.5, 1.5);
            }

            // Shift input buffers by `hop` for continuous overlap-add analysis
            let keep = chunk_len - hop;
            if keep > 0 {
                self.in_src_l.copy_within(hop..chunk_len, 0);
                self.in_src_r.copy_within(hop..chunk_len, 0);
                self.in_tgt_l.copy_within(hop..chunk_len, 0);
                self.in_tgt_r.copy_within(hop..chunk_len, 0);
            }
            self.in_pos = keep;
            self.out_write = (write_base + hop) % OUT_RING_LEN;
        }

        let yl = self.out_l[self.out_read];
        let yr = self.out_r[self.out_read];
        self.out_l[self.out_read] = 0.0;
        self.out_r[self.out_read] = 0.0;
        self.out_read = (self.out_read + 1) % OUT_RING_LEN;
        (yl, yr)
    }
}

impl Default for CccProcessor {
    fn default() -> Self {
        Self::new()
    }
}

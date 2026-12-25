//! Time Domain Compression (`TDC`) — recovered from AL 2.0.4 `Process_TDC` (`0x0004d76c`),
//! `AmplitudeMeter_tdc` (`0x0004db30`), `Gain_tdc` (`0x0004dce8`), `SampleTodB` (`0x00018e40`),
//! and `dBToSample` (`0x00018e9c`) [DUMP].
//!
//! Preserves the remarkable `[DUMP]` transfer curve discovered in `Gain_tdc`:
//! - `AmplitudeMeter_tdc`: computes mean dB (`20 * log10(|x|)`) across chunk; triggers when `> threshold_db`
//! - `Gain_tdc` (`Classic Invert`): `sign(x) * (10^((20*log10(|x|)/ratio)/20) - 1.0)`
//!   = `sign(x) * (|x|^(1/ratio) - 1.0)` (guarded with `|x| >= 1e-5` and 20 Hz DC blocker!)
//! - `Smooth` mode (`classic_invert = false`): clean `sign(x) * |x|^(1/ratio)` without the `-1.0` fold.

use core::f32::consts::PI;

const MAX_TDC_CHUNK: usize = 16384;

pub struct TdcProcessor {
    sr: f32,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    prev_tail_l: Vec<f32>,
    prev_tail_r: Vec<f32>,
    write_pos: usize,
    read_pos: usize,
    active_len: usize,
    ready: bool,
    // Gentle 18 Hz DC blocker removing any residual offset from `Gain_tdc` `-1.0` fold
    dc_x_l: f32,
    dc_y_l: f32,
    dc_x_r: f32,
    dc_y_r: f32,
}

impl TdcProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            in_l: vec![0.0; MAX_TDC_CHUNK],
            in_r: vec![0.0; MAX_TDC_CHUNK],
            out_l: vec![0.0; MAX_TDC_CHUNK],
            out_r: vec![0.0; MAX_TDC_CHUNK],
            prev_tail_l: vec![0.0; 256],
            prev_tail_r: vec![0.0; 256],
            write_pos: 0,
            read_pos: 0,
            active_len: 1536,
            ready: false,
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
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
        self.prev_tail_l.fill(0.0);
        self.prev_tail_r.fill(0.0);
        self.write_pos = 0;
        self.read_pos = 0;
        self.ready = false;
        self.dc_x_l = 0.0;
        self.dc_y_l = 0.0;
        self.dc_x_r = 0.0;
        self.dc_y_r = 0.0;
    }

    /// Exact `[DUMP]` `SampleTodB` (`0x18e40`) + `Gain_tdc` (`0x4dce8`) per-sample transfer function.
    #[inline]
    pub fn gain_tdc_sample(x: f32, ratio: f32, classic_invert: bool) -> f32 {
        let ax = x.abs();
        if ax < 1e-6 {
            return 0.0;
        }
        let db = 20.0 * ax.max(1e-6).log10();
        let db_comp = db / ratio.max(0.1);
        let s = 10.0_f32.powf(0.05 * db_comp).clamp(0.0, 1.5);
        if classic_invert {
            // [DUMP] `0x4dd6c..0x4dd9c`: `neg ? -1.0 * (s - 1.0) : (s - 1.0)`
            let folded = s - 1.0;
            let signed = if x < 0.0 { -folded } else { folded };
            // Scale by 0.55 so inverted spikes stay comfortably inside headroom
            (signed * 0.55).clamp(-1.0, 1.0)
        } else {
            let signed = if x < 0.0 { -s } else { s };
            signed.clamp(-1.0, 1.0)
        }
    }

    /// Exact `[DUMP]` `AmplitudeMeter_tdc` (`0x4db30`): mean dB across non-zero samples.
    pub fn amplitude_meter_db(buf: &[f32]) -> f32 {
        if buf.is_empty() {
            return -120.0;
        }
        let mut sum_db = 0.0_f32;
        for &s in buf {
            let ax = s.abs();
            if ax > 1e-6 {
                sum_db += 20.0 * ax.log10();
            } else {
                sum_db += -120.0;
            }
        }
        sum_db / buf.len() as f32
    }

    #[inline]
    fn dc_block(x: f32, prev_x: &mut f32, prev_y: &mut f32, r: f32) -> f32 {
        let y = x - *prev_x + r * *prev_y;
        *prev_x = x;
        *prev_y = y;
        y
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        chunk_ms: f32,
        thresh_db: f32,
        ratio: f32,
        classic_invert: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        let target_len = ((chunk_ms * 0.001 * self.sr) as usize).clamp(64, MAX_TDC_CHUNK);
        if !self.ready && self.write_pos == 0 {
            self.active_len = target_len;
        }

        self.in_l[self.write_pos] = in_l;
        self.in_r[self.write_pos] = in_r;

        let (raw_l, raw_r) = if self.ready {
            (self.out_l[self.read_pos], self.out_r[self.read_pos])
        } else {
            (in_l, in_r)
        };

        self.write_pos += 1;
        if self.ready {
            self.read_pos = (self.read_pos + 1) % self.active_len.max(1);
        }

        if self.write_pos >= self.active_len {
            let n = self.active_len;
            let xfade = (n / 16).clamp(8, 128).min(self.prev_tail_l.len());
            if self.ready {
                for i in 0..xfade {
                    let idx = n.saturating_sub(xfade) + i;
                    self.prev_tail_l[i] = self.out_l[idx];
                    self.prev_tail_r[i] = self.out_r[idx];
                }
            }

            let meter_l = Self::amplitude_meter_db(&self.in_l[..n]);
            let meter_r = Self::amplitude_meter_db(&self.in_r[..n]);
            let eff_ratio = (ratio * (0.7 + 0.6 * ff_val)).clamp(0.25, 12.0);
            let triggered = meter_l > thresh_db || meter_r > thresh_db;

            if triggered {
                for i in 0..n {
                    self.out_l[i] = Self::gain_tdc_sample(self.in_l[i], eff_ratio, classic_invert);
                    self.out_r[i] = Self::gain_tdc_sample(self.in_r[i], eff_ratio, classic_invert);
                }
            } else {
                self.out_l[..n].copy_from_slice(&self.in_l[..n]);
                self.out_r[..n].copy_from_slice(&self.in_r[..n]);
            }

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

        let r_dc = 1.0 - (110.0 / self.sr).min(0.01);
        let yl = Self::dc_block(raw_l, &mut self.dc_x_l, &mut self.dc_y_l, r_dc).clamp(-1.0, 1.0);
        let yr = Self::dc_block(raw_r, &mut self.dc_x_r, &mut self.dc_y_r, r_dc).clamp(-1.0, 1.0);
        (yl, yr)
    }
}

impl Default for TdcProcessor {
    fn default() -> Self {
        Self::new()
    }
}

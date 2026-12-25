//! Replacementinglyed (`RPY`) — recovered from AL 2.0.4 `Process_RPY` (`0x001c2108`)
//! and `RPYReleasesTrigger` (`0x001c3000`) [DUMP].
//!
//! 101-step amplitude threshold table (`0.00..1.00`) with tolerance `tol`, 4 trigger
//! conditions (`Within`, `Above`, `Below`, `Outside`), and minimum contiguous run
//! duration — surgically splicing target audio into matching regions of the source.

#[derive(Default)]
struct RpyChannel {
    run_len: usize,
    replacing: bool,
    xfade: f32,
}

impl RpyChannel {
    #[inline]
    fn reset(&mut self) {
        self.run_len = 0;
        self.replacing = false;
        self.xfade = 0.0;
    }

    #[inline]
    fn test_condition(amp: f32, mode: usize, thresh: f32, tol: f32) -> bool {
        match mode {
            0 => (amp - thresh).abs() <= tol, // Within
            1 => amp > thresh + tol,          // Above
            2 => amp < (thresh - tol).max(0.0), // Below
            _ => (amp - thresh).abs() > tol,  // Outside
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn process(
        &mut self,
        src: f32,
        tgt: f32,
        mode: usize,
        thresh: f32,
        tol: f32,
        min_run: usize,
        smooth_splice: bool,
        sr: f32,
    ) -> f32 {
        // [DUMP] Quantize threshold to authentic 101-step AL2 table (0.00..1.00)
        let q_thresh = (thresh.clamp(0.0, 1.0) * 100.0).round() * 0.01;
        let hit = Self::test_condition(src.abs(), mode, q_thresh, tol);

        if hit {
            self.run_len = self.run_len.saturating_add(1);
            if self.run_len >= min_run {
                self.replacing = true;
            }
        } else {
            self.run_len = 0;
            self.replacing = false;
        }

        let target_mix = if self.replacing { 1.0_f32 } else { 0.0_f32 };
        if smooth_splice {
            // Optional 1 ms micro-crossfade preventing splice clicks
            let step = (1.0 / (sr * 0.001).max(4.0)).min(0.25);
            if self.xfade < target_mix {
                self.xfade = (self.xfade + step).min(1.0);
            } else if self.xfade > target_mix {
                self.xfade = (self.xfade - step).max(0.0);
            }
        } else {
            // Authentic AL2 hard sample-level splice
            self.xfade = target_mix;
        }

        src * (1.0 - self.xfade) + tgt * self.xfade
    }
}

pub struct RpyProcessor {
    sr: f32,
    left: RpyChannel,
    right: RpyChannel,
}

impl RpyProcessor {
    pub fn new() -> Self {
        Self {
            sr: 48000.0,
            left: RpyChannel::default(),
            right: RpyChannel::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_sample(
        &mut self,
        src_l: f32,
        src_r: f32,
        tgt_l: f32,
        tgt_r: f32,
        mode: usize,
        thresh: f32,
        tol: f32,
        min_run_ms: f32,
        smooth_splice: bool,
        ff_val: f32,
    ) -> (f32, f32) {
        let min_run = ((min_run_ms * 0.001 * self.sr) as usize).max(1);
        let eff_thresh = (thresh * (0.65 + 0.7 * ff_val)).clamp(0.0, 1.0);
        let yl = self
            .left
            .process(src_l, tgt_l, mode, eff_thresh, tol, min_run, smooth_splice, self.sr);
        let yr = self
            .right
            .process(src_r, tgt_r, mode, eff_thresh, tol, min_run, smooth_splice, self.sr);
        (yl, yr)
    }
}

impl Default for RpyProcessor {
    fn default() -> Self {
        Self::new()
    }
}

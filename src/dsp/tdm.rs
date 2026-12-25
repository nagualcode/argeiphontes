//! Time Domain Mutation (`TDM`) — recovered from AL 1.004 and AL 2.0.4
//! `InitProcess_TDM` / `Process_TDM` (`0x0004e1dc..0x0004ec50`) and `.Daleth` (`0x00018c6c`) [DUMP].
//!
//! Implements Larry Polansky's 5 morphological mutations (`USI`, `ISI`, `IUI`, `UUI`, `LC`)
//! operating on first-order `.Daleth` sample differences, reconstructed through Akira's
//! asymmetric Delta-Emphasis integrator and exact `[DUMP]` leaky pole `0.8888089060783386`
//! (`IEEE-754 f32 0x3f6388f5`).

use crate::dsp::rng::KatunRng;

/// [DUMP] Exact leaky integrator pole from `Process_TDM` (`0x3f6388f5`).
pub const TDM_LEAK_POLE: f32 = 0.888_808_9;

#[derive(Default)]
struct TdmChannel {
    prev_src: f32,
    prev_tgt: f32,
    integrator: f32,
}

impl TdmChannel {
    #[inline]
    fn reset(&mut self) {
        self.prev_src = 0.0;
        self.prev_tgt = 0.0;
        self.integrator = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn process(
        &mut self,
        src: f32,
        tgt: f32,
        mut_type: usize,
        omega: f32,
        delta_emph: f32,
        leak_pole: f32,
        rng: &mut KatunRng,
    ) -> f32 {
        // [DUMP] .Daleth first-order difference operator
        let ds = src - self.prev_src;
        let dt = tgt - self.prev_tgt;
        self.prev_src = src;
        self.prev_tgt = tgt;

        let w = omega.clamp(0.0, 1.0);
        // [DUMP] Larry Polansky morphological mutations (USI / ISI / IUI / UUI / LC)
        let m = match mut_type {
            0 => {
                // USI: Uniform Signed Interval
                ds + w * (dt - ds)
            }
            1 => {
                // ISI: Irregular Signed Interval (`Entreatmutation`)
                if rng.chance(w) { dt } else { ds }
            }
            2 => {
                // IUI: Irregular Unsigned Interval
                if rng.chance(w) {
                    dt.abs().copysign(ds)
                } else {
                    ds
                }
            }
            3 => {
                // UUI: Uniform Unsigned Interval
                (ds + w * (dt - ds)).abs().copysign(ds)
            }
            _ => {
                // LC: Linear Contour (direction of target, interval size of source)
                if rng.chance(w) {
                    ds.abs().copysign(dt)
                } else {
                    ds
                }
            }
        };

        // [DUMP] Exact asymmetric Delta-Emphasis integrator + leaky pole
        let d = delta_emph.clamp(-1.0, 1.0);
        let y = if d >= 0.0 {
            (1.0 - d) * m + self.integrator
        } else {
            m + (1.0 + d) * self.integrator
        };
        let leaked = (y * leak_pole.clamp(0.5, 0.995)).clamp(-2.0, 2.0);
        self.integrator = leaked;
        // Compensate Daleth/leaky-pole attenuation and keep rich mutated contours bounded
        (leaked * 2.6).tanh()
    }
}

pub struct TdmProcessor {
    left: TdmChannel,
    right: TdmChannel,
}

impl TdmProcessor {
    pub fn new() -> Self {
        Self {
            left: TdmChannel::default(),
            right: TdmChannel::default(),
        }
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
        mut_type: usize,
        omega_pct: f32,
        delta_emph_pct: f32,
        leak_pole: f32,
        ff_mod_pct: f32,
        ff_val: f32,
        rng: &mut KatunRng,
    ) -> (f32, f32) {
        let base_omega = omega_pct * 0.01;
        let mod_amt = ff_mod_pct * 0.01;
        let eff_omega = (base_omega * (1.0 - mod_amt) + ff_val * mod_amt).clamp(0.0, 1.0);
        let delta = delta_emph_pct * 0.01;

        let yl = self
            .left
            .process(src_l, tgt_l, mut_type, eff_omega, delta, leak_pole, rng);
        let yr = self
            .right
            .process(src_r, tgt_r, mut_type, eff_omega, delta, leak_pole, rng);
        (yl, yr)
    }
}

impl Default for TdmProcessor {
    fn default() -> Self {
        Self::new()
    }
}

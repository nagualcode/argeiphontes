//! Time Domain Mutation (`TDM`) — Dual-Era White-Box Recovery `[DUMP]`:
//! - **Era 0 (`AL 1/2 Polansky`)**: recovered from AL 1.004 & AL 2.0.4
//!   `Process_TDM` (`0x0004e1dc..0x0004ec50`) and `.Daleth` (`0x00018c6c`).
//!   Implements Larry Polansky's 5 morphological mutations (`USI`, `ISI`, `IUI`, `UUI`, `LC`)
//!   on first-order `.Daleth` sample differences, reconstructed through Akira's asymmetric
//!   Delta-Emphasis integrator and exact leaky pole `0.8888089060783386` (`0x3f6388f5`).
//! - **Era 1 (`AL 3/5 Genetic`)**: recovered from AL 3.b3 & AL 5.07
//!   `MutationChushin::is_young_lady_loves_you` (`0x45e6f..0x46851`) and
//!   `_Asarguingintothreepiecessaying` (`0x45161`). Divides Source & Target chromosomes into
//!   golden-ratio (`0.61803399`) Lock/Key loci and performs multi-point genetic crossover,
//!   bit-inversion mutation, and ambition-gated recombination!

use crate::dsp::rng::KatunRng;

/// [DUMP] Exact leaky integrator pole from AL 2 `Process_TDM` (`0x3f6388f5`).
pub const TDM_LEAK_POLE: f32 = 0.888_808_9;
/// [DUMP] Exact golden-ratio locus proportion in AL 5 `_Asarguingintothreepiecessaying` (`0x45249`).
const GA_PHI: f32 = 0.618_034;
const GENE_LEN: usize = 256;

struct TdmChannel {
    prev_src: f32,
    prev_tgt: f32,
    integrator: f32,
    // Pre-allocated AL 3/5 Genetic Algorithm chromosome buffers (zero RT alloc)
    src_gene: Vec<f32>,
    tgt_gene: Vec<f32>,
    out_gene: Vec<f32>,
    gene_pos: usize,
    ga_smooth: f32,
}

impl TdmChannel {
    fn new() -> Self {
        Self {
            prev_src: 0.0,
            prev_tgt: 0.0,
            integrator: 0.0,
            src_gene: vec![0.0; GENE_LEN],
            tgt_gene: vec![0.0; GENE_LEN],
            out_gene: vec![0.0; GENE_LEN],
            gene_pos: 0,
            ga_smooth: 0.0,
        }
    }

    #[inline]
    fn reset(&mut self) {
        self.prev_src = 0.0;
        self.prev_tgt = 0.0;
        self.integrator = 0.0;
        self.src_gene.fill(0.0);
        self.tgt_gene.fill(0.0);
        self.out_gene.fill(0.0);
        self.gene_pos = 0;
        self.ga_smooth = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn process_polansky(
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
            0 => ds + w * (dt - ds), // USI
            1 => if rng.chance(w) { dt } else { ds }, // ISI
            2 => if rng.chance(w) { dt.abs().copysign(ds) } else { ds }, // IUI
            3 => (ds + w * (dt - ds)).abs().copysign(ds), // UUI
            _ => if rng.chance(w) { ds.abs().copysign(dt) } else { ds }, // LC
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
        (leaked * 2.6).tanh()
    }

    /// AL 3/5 Genetic Algorithm Lock/Key chromosome recombination (`is_young_lady_loves_you`) `[DUMP]`.
    fn recombine_chromosomes(
        &mut self,
        mut_type: usize,
        ambition: f32,
        recursion_bias: f32,
        rng: &mut KatunRng,
    ) {
        // Golden-ratio locus span (`0.61803399` from `_Asarguingintothreepiecessaying`!)
        let max_loci = ((GENE_LEN as f32 * GA_PHI) as usize).max(8);
        // Number of recursive crossover loci (2..16) controlled by `delta_emph` / `recursion_bias`
        let n_loci = (2 + ((recursion_bias * 0.5 + 0.5).clamp(0.0, 1.0) * 14.0) as usize).clamp(2, 16);
        let locus_len = (max_loci / n_loci).max(4);

        // Start from Source genome
        self.out_gene.copy_from_slice(&self.src_gene);

        let mut cursor = 0usize;
        for g in 0..n_loci {
            let seg = if g + 1 == n_loci {
                GENE_LEN.saturating_sub(cursor)
            } else {
                let jitter = (rng.next_f32() * locus_len as f32) as usize;
                (locus_len / 2 + jitter).min(GENE_LEN.saturating_sub(cursor))
            };
            if seg == 0 {
                break;
            }
            if rng.chance(ambition) {
                // Choose genetic operator matching the 5 mutation families + AL 5 Lock/Key ops:
                let op = (mut_type + rng.range_usize(0, 2)) % 5;
                match op {
                    0 => {
                        // Direct Lock/Key segment crossover from Target chromosome
                        for i in 0..seg {
                            self.out_gene[cursor + i] = self.tgt_gene[cursor + i];
                        }
                    }
                    1 => {
                        // Reversed chromosome inversion (genetic inversion mutation!)
                        for i in 0..seg {
                            self.out_gene[cursor + i] = self.tgt_gene[cursor + seg - 1 - i];
                        }
                    }
                    2 => {
                        // Polarity-flipped dominant gene crossover
                        for i in 0..seg {
                            let s = self.src_gene[cursor + i];
                            let t = self.tgt_gene[cursor + i];
                            self.out_gene[cursor + i] = if t.abs() > s.abs() { -t } else { s };
                        }
                    }
                    3 => {
                        // Hybrid allele cross-splice (cosine-blended dominance)
                        for i in 0..seg {
                            let u = i as f32 / seg as f32;
                            let w = 0.5 - 0.5 * (u * core::f32::consts::TAU).cos();
                            self.out_gene[cursor + i] =
                                self.src_gene[cursor + i] * (1.0 - w) + self.tgt_gene[cursor + i] * w;
                        }
                    }
                    _ => {
                        // Transposed locus swap from displaced golden-ratio site
                        let donor = (cursor + (GENE_LEN as f32 * GA_PHI) as usize) % GENE_LEN;
                        for i in 0..seg {
                            self.out_gene[cursor + i] = self.tgt_gene[(donor + i) % GENE_LEN];
                        }
                    }
                }
                // Short 4-sample edge micro-fade at splice locus so crossover stays musical
                let fade = seg.min(4);
                for i in 0..fade {
                    let a = (i + 1) as f32 / (fade + 1) as f32;
                    let idx_s = cursor + i;
                    let idx_e = cursor + seg - 1 - i;
                    self.out_gene[idx_s] =
                        self.src_gene[idx_s] * (1.0 - a) + self.out_gene[idx_s] * a;
                    self.out_gene[idx_e] =
                        self.src_gene[idx_e] * (1.0 - a) + self.out_gene[idx_e] * a;
                }
            }
            cursor += seg;
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn process_genetic(
        &mut self,
        src: f32,
        tgt: f32,
        mut_type: usize,
        ambition: f32,
        recursion_bias: f32,
        leak_pole: f32,
        rng: &mut KatunRng,
    ) -> f32 {
        let out = self.out_gene[self.gene_pos];
        self.src_gene[self.gene_pos] = src;
        self.tgt_gene[self.gene_pos] = tgt;
        self.gene_pos += 1;
        if self.gene_pos >= GENE_LEN {
            self.recombine_chromosomes(mut_type, ambition, recursion_bias, rng);
            self.gene_pos = 0;
        }
        // Subtle smoothing governed by leak_pole (higher pole -> sharper raw genetic splices)
        let alpha = ((leak_pole - 0.5) * 1.8).clamp(0.15, 0.98);
        self.ga_smooth += (out - self.ga_smooth) * alpha;
        self.ga_smooth.clamp(-1.8, 1.8)
    }
}

pub struct TdmProcessor {
    left: TdmChannel,
    right: TdmChannel,
}

impl TdmProcessor {
    pub fn new() -> Self {
        Self {
            left: TdmChannel::new(),
            right: TdmChannel::new(),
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
        era: usize,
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

        if era == 1 {
            let yl = self
                .left
                .process_genetic(src_l, tgt_l, mut_type, eff_omega, delta, leak_pole, rng);
            let yr = self
                .right
                .process_genetic(src_r, tgt_r, mut_type, eff_omega, delta, leak_pole, rng);
            (yl, yr)
        } else {
            let yl = self
                .left
                .process_polansky(src_l, tgt_l, mut_type, eff_omega, delta, leak_pole, rng);
            let yr = self
                .right
                .process_polansky(src_r, tgt_r, mut_type, eff_omega, delta, leak_pole, rng);
            (yl, yr)
        }
    }
}

impl Default for TdmProcessor {
    fn default() -> Self {
        Self::new()
    }
}

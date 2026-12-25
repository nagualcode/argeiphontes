//! All 9 classic Argeïphontes Lyre 2.0.4 window functions recovered from
//! `GetWindow` (`0x000172fc`) and `.ino` (`0x000178b8`) [DUMP].

use crate::dsp::rng::KatunRng;
use core::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum WindowType {
    Kaiser = 0,
    Hamming = 1,
    Carte = 2,
    Rabelais = 3,
    VonHann = 4,
    Ramp = 5,
    Rectangle = 6,
    Sinc = 7,
    Triangle = 8,
}

impl WindowType {
    #[inline]
    pub fn from_index(i: i64) -> Self {
        match i.clamp(0, 8) {
            0 => Self::Kaiser,
            1 => Self::Hamming,
            2 => Self::Carte,
            3 => Self::Rabelais,
            4 => Self::VonHann,
            5 => Self::Ramp,
            6 => Self::Rectangle,
            7 => Self::Sinc,
            _ => Self::Triangle,
        }
    }
}

/// 25-term modified Bessel function $I_0(x)$ matching AL2 `.ino` [DUMP].
#[inline]
pub fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    let half_x = 0.5 * x;
    let half_x2 = half_x * half_x;
    for k in 1..=25 {
        let kf = k as f64;
        term *= half_x2 / (kf * kf);
        sum += term;
        if term < 1e-15 * sum {
            break;
        }
    }
    sum
}

/// Fill `out[..len]` with any of the 9 exact AL 2.0.4 window functions [DUMP].
pub fn fill_window(out: &mut [f32], len: usize, kind: WindowType, rng: &mut KatunRng) {
    let n = len.min(out.len());
    if n == 0 {
        return;
    }
    if n == 1 {
        out[0] = 1.0;
        return;
    }
    let nm1 = (n - 1) as f32;
    match kind {
        WindowType::Kaiser => {
            // [DUMP] beta = 6.5 via 25-term modified Bessel I0
            let beta = 6.5_f64;
            let inv_i0 = 1.0 / bessel_i0(beta);
            let half = 0.5 * (n - 1) as f64;
            for (i, slot) in out.iter_mut().take(n).enumerate() {
                let u = (i as f64 - half) / half;
                let arg = (1.0 - u * u).max(0.0).sqrt() * beta;
                *slot = (bessel_i0(arg) * inv_i0) as f32;
            }
        }
        WindowType::Hamming => {
            // [DUMP] 0.54 - 0.46 * cos(2*pi*i/(N-1))
            for (i, slot) in out.iter_mut().take(n).enumerate() {
                *slot = 0.54 - 0.46 * (TAU * i as f32 / nm1).cos();
            }
        }
        WindowType::Carte => {
            // [DUMP] Pure white-noise stochastic window [0, 1]
            for slot in out.iter_mut().take(n) {
                *slot = rng.next_f32();
            }
        }
        WindowType::Rabelais => {
            // [DUMP] Stochastic sample-and-hold: rand [0,1] held for rand_int(1..19) samples
            let mut hold = 0usize;
            let mut val = 0.5_f32;
            for slot in out.iter_mut().take(n) {
                if hold == 0 {
                    val = rng.next_f32();
                    hold = rng.range_usize(1, 19);
                }
                *slot = val;
                hold -= 1;
            }
        }
        WindowType::VonHann => {
            // [DUMP] Authentic AL2/SoundHack quirk: 0.5 - 0.4 * cos(2*pi*i/(N-1)) (floor 0.1, peak 0.9)
            for (i, slot) in out.iter_mut().take(n).enumerate() {
                *slot = 0.5 - 0.4 * (TAU * i as f32 / nm1).cos();
            }
        }
        WindowType::Ramp => {
            // [DUMP] Linear descending ramp 1 - i/N
            let inv_n = 1.0 / n as f32;
            for (i, slot) in out.iter_mut().take(n).enumerate() {
                *slot = 1.0 - i as f32 * inv_n;
            }
        }
        WindowType::Rectangle => {
            // [DUMP] Flat unity boxcar
            out[..n].fill(1.0);
        }
        WindowType::Sinc => {
            // [DUMP] Main lobe sinc(pi * (i - N/2) / (N/2))
            let half = 0.5 * n as f32;
            for (i, slot) in out.iter_mut().take(n).enumerate() {
                let x = PI * (i as f32 - half) / half;
                *slot = if x.abs() < 1e-6 { 1.0 } else { x.sin() / x };
            }
        }
        WindowType::Triangle => {
            // [DUMP] Linear tent 0 -> 1 -> 0
            let half = 0.5 * nm1;
            for (i, slot) in out.iter_mut().take(n).enumerate() {
                *slot = (1.0 - ((i as f32 - half) / half).abs()).max(0.0);
            }
        }
    }
}

/// Linear trapezoidal fade-in and fade-out matching AL2 `ChunkFadeInAndOut` (`0x16798`) [DUMP].
#[inline]
pub fn chunk_fade_in_out(buf: &mut [f32], fade_len: usize) {
    let n = buf.len();
    if n < 2 || fade_len == 0 {
        return;
    }
    let f = fade_len.min(n / 2);
    if f == 0 {
        return;
    }
    let inv = 1.0 / f as f32;
    for i in 0..f {
        let g = i as f32 * inv;
        buf[i] *= g;
        buf[n - 1 - i] *= g;
    }
}

/// Peak normalization matching AL2 `.Fnorm` (`0x166d0`) with exact `0.005` floor [DUMP].
#[inline]
pub fn fnorm_in_place(buf: &mut [f32], floor: f32) -> f32 {
    let mut peak = 0.0_f32;
    for &s in buf.iter() {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
    }
    let denom = peak.max(floor.max(1e-5));
    let scale = 1.0 / denom;
    if peak > floor.max(1e-5) {
        for s in buf.iter_mut() {
            *s *= scale;
        }
    }
    peak
}

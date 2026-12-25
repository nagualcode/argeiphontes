//! Deterministic real-time PRNG replacing Akira Rabelais's `WheelOfTheKatuns`,
//! `WheelOfTheKatunsFloating`, and `Ooop` [DESIGN].

#[derive(Clone, Debug)]
pub struct KatunRng {
    state: u64,
}

impl KatunRng {
    #[inline]
    pub const fn new(seed: u64) -> Self {
        let s = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        Self { state: s }
    }

    #[inline]
    pub fn reseed(&mut self, seed: u64) {
        // SplitMix64 mixing so small hexagram seeds (1..64) diverge immediately
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        self.state = if z == 0 { 0xA5A5_5A5A_1357_9BDF } else { z };
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform float in `[0.0, 1.0)` (replaces `WheelOfTheKatunsFloating`).
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        bits as f32 * (1.0 / 16_777_216.0)
    }

    /// Uniform signed float in `[-1.0, 1.0)`.
    #[inline]
    pub fn next_bipolar(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// Inclusive integer range `[lo, hi]` (replaces `WheelOfTheKatuns(lo, hi)`).
    #[inline]
    pub fn range_usize(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            return lo;
        }
        let span = (hi - lo) + 1;
        lo + ((self.next_u64() as usize) % span)
    }

    /// Inclusive integer range `[lo, hi]` for `i32`.
    #[inline]
    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        let span = (hi - lo) as u64 + 1;
        lo + (self.next_u64() % span) as i32
    }

    /// Returns true with probability `prob` in `[0.0, 1.0]`.
    #[inline]
    pub fn chance(&mut self, prob: f32) -> bool {
        if prob <= 0.0 {
            false
        } else if prob >= 1.0 {
            true
        } else {
            self.next_f32() < prob
        }
    }
}

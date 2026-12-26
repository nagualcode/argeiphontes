//! The way out of the engines that work on whole chunks [DESIGN].
//!
//! Offline, a chunk is rewritten where it lies. Live, it has to be collected first, and
//! chunks of different lengths then take different times to arrive. Playing each one as soon
//! as it is ready drops the end of a long chunk or repeats a stale one whenever the length
//! changes. Here finished chunks are laid end to end on a timeline and heard a fixed lag
//! later, so what comes out is continuous whatever their lengths.

/// Moving to another lag, or from the dry signal to the first chunk, takes this many samples.
const FADE: usize = 256;

pub struct ChunkStream {
    ring: [Vec<f32>; 2],
    /// The moment now arriving at the input, counted from the last reset.
    now: usize,
    /// Where the next chunk will be laid.
    end: usize,
    lag: usize,
    last_lag: usize,
    /// Samples left, out of `fade_len`, of the move from `last_lag` to `lag`.
    fade: usize,
    fade_len: usize,
    /// Samples left of the move from the dry signal to the stream: more than [`FADE`] while
    /// the first chunk is still being collected.
    intro: usize,
}

impl ChunkStream {
    pub fn new() -> Self {
        Self {
            ring: [Vec::new(), Vec::new()],
            now: 0,
            end: 0,
            lag: 0,
            last_lag: 0,
            fade: 0,
            fade_len: 1,
            intro: FADE + 1,
        }
    }

    /// Make room for chunks of up to `max_chunk` samples.
    pub fn set_capacity(&mut self, max_chunk: usize) {
        let len = (2 * max_chunk + 2 * FADE).next_power_of_two();
        for ring in &mut self.ring {
            ring.resize(len, 0.0);
        }
    }

    pub fn reset(&mut self) {
        self.now = 0;
        self.end = 0;
        self.lag = 0;
        self.fade = 0;
        self.intro = FADE + 1;
    }

    /// Promise that no chunk from here on is longer than `lag`, and hear everything that
    /// much late. Call it as a chunk starts.
    pub fn set_lag(&mut self, lag: usize) {
        if self.lag == 0 {
            self.lag = lag;
        } else if lag != self.lag && self.fade == 0 {
            self.last_lag = self.lag;
            self.lag = lag;
            self.fade_len = FADE.min(self.last_lag).min(lag);
            self.fade = self.fade_len;
        }
    }

    /// The lag now promised: a chunk may be this long and no longer.
    pub fn lag(&self) -> usize {
        self.lag
    }

    /// Lay a chunk at the end of the timeline. Its first `overlap` samples blend, on a raised
    /// cosine, with the same moments as the chunk before heard them; the last `keep` stay
    /// open for the next chunk to blend with.
    pub fn lay(&mut self, l: &[f32], r: &[f32], overlap: usize, keep: usize) {
        let mask = self.ring[0].len() - 1;
        for (ring, chunk) in self.ring.iter_mut().zip([l, r]) {
            for (i, &x) in chunk.iter().enumerate() {
                let slot = &mut ring[(self.end + i) & mask];
                *slot = if i < overlap {
                    let t = 0.5 - 0.5 * (core::f32::consts::PI * i as f32 / overlap as f32).cos();
                    *slot * (1.0 - t) + x * t
                } else {
                    x
                };
            }
        }
        self.end += l.len() - keep;
    }

    /// What the timeline holds `lag` samples ago; silence before the beginning.
    #[inline]
    fn at(&self, lag: usize) -> [f32; 2] {
        if lag > self.now {
            return [0.0; 2];
        }
        let i = (self.now - lag) & (self.ring[0].len() - 1);
        [self.ring[0][i], self.ring[1][i]]
    }

    /// Hear one sample. `dry` stands in until the first chunk is ready.
    #[inline]
    pub fn hear(&mut self, dry: (f32, f32)) -> (f32, f32) {
        if self.intro > FADE {
            if self.now < self.lag {
                self.now += 1;
                return dry;
            }
            self.intro = FADE;
        }
        let blend = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let mut y = self.at(self.lag);
        if self.fade > 0 {
            y = blend(y, self.at(self.last_lag), self.fade as f32 / self.fade_len as f32);
            self.fade -= 1;
        }
        if self.intro > 0 {
            y = blend(y, [dry.0, dry.1], self.intro as f32 / FADE as f32);
            self.intro -= 1;
        }
        self.now += 1;
        (y[0], y[1])
    }
}

impl Default for ChunkStream {
    fn default() -> Self {
        Self::new()
    }
}

//! `sim/prng.ts`'s `PRNG` over the engine's exact ports of its two generators.

use vgc_engine_core::ps_rng::{PsBackend, PsRng};

#[derive(Clone, Copy, Debug)]
pub struct Prng {
    b: PsBackend,
}

impl Prng {
    pub fn from_seed(seed: &str) -> Result<Prng, String> {
        PsRng::from_seed_str(seed).map(|r| Prng { b: r.backend() }).map_err(|e| e.to_string())
    }
    #[inline]
    fn next(&mut self) -> u32 {
        self.b.next()
    }
    /// `random(n)`: an integer in `[0, n)`.
    #[inline]
    pub fn random(&mut self, n: u32) -> u32 {
        ((self.next() as u64 * n as u64) >> 32) as u32
    }
    /// `random(from, to)`.
    #[inline]
    pub fn range(&mut self, from: u32, to: u32) -> u32 {
        self.random(to - from) + from
    }
    /// `randomChance(num, den)`; Showdown passes fractional numerators (accuracy in gen 4).
    #[inline]
    pub fn chance(&mut self, num: f64, den: u32) -> bool {
        (self.random(den) as f64) < num
    }
    /// `shuffle(list, start, end)`.
    pub fn shuffle<T: Copy>(&mut self, l: &mut [T]) {
        let end = l.len();
        for start in 0..end.saturating_sub(1) {
            let next = self.range(start as u32, end as u32) as usize;
            l.swap(start, next);
        }
    }
}

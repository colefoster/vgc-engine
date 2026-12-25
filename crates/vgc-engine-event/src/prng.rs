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
    /// `randomChance(1, 2 ** 32)`: only the raw draw 0 will do.
    pub fn one_in_2_pow_32(&mut self) -> bool {
        self.next() == 0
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A generator of gen 5's kind whose first raw draw is `raw`: one step of the LCG, taken back.
    fn first_draw(raw: u32) -> Prng {
        let a = 0x5D58_8B65_6C07_8965u64;
        let inverse = (0..6).fold(a, |x, _| x.wrapping_mul(2u64.wrapping_sub(a.wrapping_mul(x))));
        let seed = ((raw as u64) << 32).wrapping_sub(0x26_9EC3).wrapping_mul(inverse);
        Prng::from_seed(&format!("gen5,{seed:016x}")).unwrap()
    }
    #[test]
    fn one_in_2_pow_32_takes_only_the_draw_0() {
        assert_eq!([0, 1, 2, u32::MAX].map(|raw| first_draw(raw).next()), [0, 1, 2, u32::MAX]);
        assert_eq!([0, 1, 2, u32::MAX].map(|raw| first_draw(raw).one_in_2_pow_32()), [true, false, false, false]);
    }
}

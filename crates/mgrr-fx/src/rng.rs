//! The effect system's random generator.
//!
//! The particle code (`0x00EDCEA0`, `0x00F119C0`) steps a per-emitter
//! 32-bit LCG `x = x * 0x19660D + 0x3C6EF35F` and maps `(x >> 8)` to a
//! symmetric value `1 - (x >> 8) * 2^-23` in (-1, 1]. Uniform [0, 1) values
//! come from a separate engine helper (`0x00DDE300`); we derive them from
//! the same LCG (DEVIATION: different random sequence than the game).

#[derive(Debug, Clone, Copy)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed ^ 0x2545_F491)
    }

    fn step(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        self.0
    }

    /// (-1, 1], the game's symmetric spread.
    pub fn signed(&mut self) -> f32 {
        1.0 - (self.step() >> 8) as f32 * (1.0 / 8_388_608.0)
    }

    /// [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.step() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            let s = r.signed();
            assert!(s > -1.0 && s <= 1.0);
            let u = r.unit();
            assert!((0.0..1.0).contains(&u));
        }
    }
}

// Ported from cubiomes c46948910d rng.h, MIT, Copyright (c) 2020 Cubitect.

pub struct Xoroshiro {
    pub lo: u64,
    pub hi: u64,
}

impl Xoroshiro {
    pub fn from_seed(seed: i64) -> Self {
        fn mix(mut x: u64) -> u64 {
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
            x ^ (x >> 31)
        }

        let lo = seed as u64 ^ 0x6a09e667f3bcc909;
        Self {
            lo: mix(lo),
            hi: mix(lo.wrapping_add(0x9e3779b97f4a7c15)),
        }
    }

    pub fn next_long(&mut self) -> u64 {
        let result = self
            .lo
            .wrapping_add(self.hi)
            .rotate_left(17)
            .wrapping_add(self.lo);
        let hi = self.hi ^ self.lo;
        self.lo = self.lo.rotate_left(49) ^ hi ^ (hi << 21);
        self.hi = hi.rotate_left(28);
        result
    }

    pub fn next_int(&mut self, bound: u32) -> u32 {
        let mut product = (self.next_long() & 0xffff_ffff) * u64::from(bound);
        if (product as u32) < bound {
            let threshold = bound.wrapping_neg() % bound;
            while (product as u32) < threshold {
                product = (self.next_long() & 0xffff_ffff) * u64::from(bound);
            }
        }
        (product >> 32) as u32
    }

    pub fn next_double(&mut self) -> f64 {
        (self.next_long() >> 11) as f64 * 1.1102230246251565e-16
    }

    pub fn next_float(&mut self) -> f32 {
        (self.next_long() >> 40) as f32 / (1 << 24) as f32
    }
}

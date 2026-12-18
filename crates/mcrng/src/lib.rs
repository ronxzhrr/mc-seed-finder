pub mod backend;
pub mod noise;
mod simd;
mod xoroshiro;

pub use xoroshiro::Xoroshiro;

// Big-endian MD5 halves of "octave_-16" through "octave_0", indexed by octave + 16.
pub const OCTAVE_SALTS: [(u64, u64); 17] = [
    (0xc613bf766619f992, 0x954753f86691b86a),
    (0x7eee475a921c6cf5, 0xf2bd39426f8da413),
    (0xfc0027cef9683114, 0xb758d3954dcbfdd3),
    (0xd1fc8a05be565eca, 0xdc2a3915cbdda25b),
    (0xb198de63a8012672, 0x7b84cad43ef7b5a8),
    (0x0fd787bfbc403ec3, 0x74a4a31ca21b48b8),
    (0x36d326eed40efeb2, 0x5be9ce18223c636a),
    (0x082fe255f8be6631, 0x4e96119e22dedc81),
    (0x0ef68ec68504005e, 0x48b6bf93a2789640),
    (0xf11268128982754f, 0x257a1d670430b0aa),
    (0xe51c98ce7d1de664, 0x5f9478a733040c45),
    (0x6d7b49e7e429850a, 0x2e3063c622a24777),
    (0xbd90d5377ba1b762, 0xc07317d419a7548d),
    (0x53d39c6752dac858, 0xbcd1c5a80ab65b3e),
    (0xb4a24d7a84e7677b, 0x023ff9668e89b5c4),
    (0xdffa22b534c5f608, 0xb9b67517d3665ca9),
    (0xd50708086cef4d7c, 0x6e1651ecc7f43309),
];

const MULTIPLIER: i64 = 0x5DEECE66D;
const MASK: i64 = (1 << 48) - 1;

pub struct JavaRandom {
    state: i64,
}

impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        Self {
            state: (seed ^ MULTIPLIER) & MASK,
        }
    }

    pub fn set_seed(&mut self, seed: i64) {
        *self = Self::new(seed);
    }

    #[inline]
    pub fn next(&mut self, bits: u32) -> i32 {
        assert!((1..=32).contains(&bits));
        self.state = self.state.wrapping_mul(MULTIPLIER).wrapping_add(11) & MASK;
        (self.state >> (48 - bits)) as i32
    }

    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    #[inline]
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0);
        if bound & (bound - 1) == 0 {
            return (i64::from(bound).wrapping_mul(i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }

    pub fn next_long(&mut self) -> i64 {
        // Java sign-extends the low word before adding it.
        (i64::from(self.next(32)) << 32).wrapping_add(i64::from(self.next(32)))
    }
}

pub struct RandomSpread {
    pub spacing: i32,
    pub separation: i32,
    pub salt: i64,
    pub triangular: bool,
}

pub const SWAMP_HUT: RandomSpread = RandomSpread {
    spacing: 32,
    separation: 8,
    salt: 14357620,
    triangular: false,
};

pub const MONUMENT: RandomSpread = RandomSpread {
    spacing: 32,
    separation: 5,
    salt: 10387313,
    triangular: true,
};

impl RandomSpread {
    #[inline(always)]
    pub fn chunk_in_region(&self, world_seed: i64, rx: i32, rz: i32) -> (i32, i32) {
        let seed = i64::from(rx)
            .wrapping_mul(341873128712)
            .wrapping_add(i64::from(rz).wrapping_mul(132897987541))
            .wrapping_add(world_seed)
            .wrapping_add(self.salt);
        let mut random = JavaRandom::new(seed);
        (self.chunk(&mut random, rx), self.chunk(&mut random, rz))
    }

    // Specialize the bound and spread type for each structure.
    #[inline(always)]
    fn chunk(&self, random: &mut JavaRandom, region: i32) -> i32 {
        let bound = self.spacing.wrapping_sub(self.separation);
        let first = random.next_int_bound(bound);
        let offset = if self.triangular {
            (first + random.next_int_bound(bound)) / 2
        } else {
            first
        };
        region.wrapping_mul(self.spacing).wrapping_add(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_random_parity() {
        assert_eq!(JavaRandom::new(0).next_int(), -1155484576);
        let mut random = JavaRandom::new(42);
        assert_eq!([(); 3].map(|_| random.next_int_bound(10)), [0, 3, 8]);
        random.set_seed(-123456789);
        assert_eq!([(); 2].map(|_| random.next_int_bound(24)), [13, 5]);
        assert_eq!(JavaRandom::new(1).next_long(), -4964420948893066024);
    }

    #[test]
    fn bounded_power_of_two_and_rejection() {
        assert_eq!(JavaRandom::new(0).next_int_bound(16), 11);
        // The first two draws overflow the signed rejection check.
        assert_eq!(JavaRandom::new(0).next_int_bound(1_073_741_825), 516548029);
    }

    #[test]
    fn monument_parity() {
        assert_eq!(MONUMENT.chunk_in_region(0, 0, 0), (21, 18));
        assert_eq!(MONUMENT.chunk_in_region(0, -1, -1), (-30, -20));
        assert_eq!(
            MONUMENT.chunk_in_region(-4172144997902289642, 2, 7),
            (72, 237)
        );
        // Reject the first draw (i32::MAX), then use 11, 7, 14, 17.
        assert_eq!(MONUMENT.chunk_in_region(142379977372088, 0, 0), (9, 15));
    }

    #[test]
    fn swamp_hut_parity() {
        assert_eq!(SWAMP_HUT.chunk_in_region(0, -1, -1), (-30, -9));
        assert_eq!(
            SWAMP_HUT.chunk_in_region(-4172144997902289642, 0, 0),
            (14, 6)
        );
        assert_eq!(
            SWAMP_HUT.chunk_in_region(140737488355328, -2, 5),
            (-54, 179)
        );
    }
}

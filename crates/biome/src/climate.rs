// Ported from cubiomes c46948910d biomenoise.c and biomenoise.h, MIT, Copyright (c) 2020 Cubitect.

use crate::noise::DoublePerlin;
use crate::spline::{OFFSET, Spline};
use mcrng::Xoroshiro;

/// Normal-sized overworld climate noise for one world seed.
pub struct Noise {
    temperature: DoublePerlin,
    humidity: DoublePerlin,
    continentalness: DoublePerlin,
    erosion: DoublePerlin,
    shift: DoublePerlin,
    weirdness: DoublePerlin,
    offset: &'static Spline,
}

impl Noise {
    pub fn new(seed: i64) -> Self {
        let mut rng = Xoroshiro::from_seed(seed);
        let lo = rng.next_long();
        let hi = rng.next_long();
        // Each climate noise has a separate MD5 salt for its Minecraft resource name.
        let noise = |x: u64, y: u64, first, amplitudes: &[f64]| {
            DoublePerlin::new(
                Xoroshiro {
                    lo: lo ^ x,
                    hi: hi ^ y,
                },
                first,
                amplitudes,
            )
        };
        Self {
            temperature: noise(
                0x5c7e6b29735f0d7f,
                0xf7d86f1bbc734988,
                -10,
                &[1.5, 0., 1., 0., 0., 0.],
            ),
            humidity: noise(
                0x81bb4d22e8dc168e,
                0xf1c8b4bea16303cd,
                -8,
                &[1., 1., 0., 0., 0., 0.],
            ),
            continentalness: noise(
                0x83886c9d0ae3a662,
                0xafa638a61b42e8ad,
                -9,
                &[1., 1., 2., 2., 2., 1., 1., 1., 1.],
            ),
            erosion: noise(
                0xd02491e6058f6fd8,
                0x4792512c94c17a80,
                -9,
                &[1., 1., 0., 1., 1.],
            ),
            shift: noise(
                0x080518cf6af25384,
                0x3f3dfb40a54febd5,
                -3,
                &[1., 1., 1., 0.],
            ),
            weirdness: noise(
                0xefc8ef4d36102b34,
                0x1beeeb324a0f24ea,
                -7,
                &[1., 2., 1., 0., 0., 0.],
            ),
            offset: &OFFSET,
        }
    }

    /// Samples temperature, humidity, continentalness, erosion, depth and
    /// weirdness at quart coordinates, scaled by 10,000 and truncated.
    pub fn climate(&self, qx: i32, qy: i32, qz: i32) -> [i64; 6] {
        let (x, z) = (qx as f64, qz as f64);
        let px = x + self.shift.sample(x, 0.0, z) * 4.0;
        let pz = z + self.shift.sample(z, x, 0.0) * 4.0;
        let c = self.continentalness.sample(px, 0.0, pz) as f32;
        let e = self.erosion.sample(px, 0.0, pz) as f32;
        let w = self.weirdness.sample(px, 0.0, pz) as f32;
        let ridges = -((w.abs() - 0.6666667).abs() - 0.33333334) * 3.0;
        let offset = self.offset.sample(&[c, e, ridges]) + 0.015;
        let d = (1.0 - qy.wrapping_mul(4) as f64 / 128.0 - 83.0 / 160.0 + offset as f64) as f32;
        let t = self.temperature.sample(px, 0.0, pz) as f32;
        let h = self.humidity.sample(px, 0.0, pz) as f32;
        [t, h, c, e, d, w].map(|v| (10000.0_f32 * v) as i64)
    }
}

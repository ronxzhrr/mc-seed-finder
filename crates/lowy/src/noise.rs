//! MIT License
//!
//! Copyright (c) 2026 M33Galaxy, SunnySlopes
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.
//!
//! Raw double Perlin sampling from LowYSwampHutFinderBase 89df28b, rng.c
//! and noise.c. biome::Noise::climate shifts and quantizes its samples,
//! and biome's private DoublePerlin rounds the weights differently.

use mcrng::Xoroshiro;
pub(super) use mcrng::noise::lerp;
use mcrng::noise::{CoordWrap, DOUBLE_PERLIN_SCALE, DoublePerlin, NoiseMode, Octave, OctaveScale};

type Salt = (u64, u64);

// Named streams start from arbitrary state words. Java's all-zero state
// is invalid for xoroshiro128++, so it falls back to a fixed pair.
pub(super) struct Stream(Xoroshiro);

impl Stream {
    pub(super) fn world(seed: i64) -> Self {
        let mut rng = Xoroshiro::from_seed(seed);
        Self::new(rng.next_long(), rng.next_long())
    }

    fn new(lo: u64, hi: u64) -> Self {
        if lo | hi == 0 {
            Self(Xoroshiro {
                lo: 0x9e3779b97f4a7c15,
                hi: 0x6a09e667f3bcc909,
            })
        } else {
            Self(Xoroshiro { lo, hi })
        }
    }

    pub(super) fn named(&self, salt: Salt) -> Self {
        Self::new(self.0.lo ^ salt.0, self.0.hi ^ salt.1)
    }

    pub(super) fn fork(&mut self) -> Self {
        Self::new(self.next(), self.next())
    }

    pub(super) fn at(&self, x: i32, y: i32, z: i32) -> Self {
        // Java's x product wraps before widening. The z product is long.
        let i = i64::from(x.wrapping_mul(3129871)) ^ (i64::from(z) * 116129781) ^ i64::from(y);
        let h = i
            .wrapping_mul(i)
            .wrapping_mul(42317861)
            .wrapping_add(i.wrapping_mul(11));
        self.named(((h >> 16) as u64, 0))
    }

    pub(super) fn next_float(&mut self) -> f32 {
        self.0.next_float()
    }

    fn next(&mut self) -> u64 {
        self.0.next_long()
    }

    pub(super) fn bounded(&mut self, bound: u32) -> usize {
        self.0.next_int(bound) as usize
    }
}

pub(super) struct Noise(DoublePerlin);

impl Noise {
    pub(super) fn new(world: &Stream, salt: Salt, first: i32, weights: &[f64]) -> Self {
        let mut rng = world.named(salt);
        Self(DoublePerlin::new(first, weights, NoiseMode::JAVA, || {
            let base = rng.fork();
            move |octave_salt| base.named(octave_salt).0
        }))
    }

    pub(super) fn sample(&self, x: f64, y: f64, z: f64) -> f64 {
        self.0.sample(x, y, z)
    }

    pub(super) fn unscaled(&self, x: f64, y: f64, z: f64) -> f64 {
        self.0.unscaled(x, y, z)
    }

    // The erosion gate interleaves A/B by nonzero octave. All its weights
    // are 1, so multiplication by persistence has the same rounding here.
    pub(super) fn erosion_passes(&self, x: f64, z: f64, tiers: &mut [Option<f64>; 7]) -> bool {
        const LIMITS: [f64; 7] = [0.05, 0.22, 0.42, 0.45, 0.49, 0.51, 0.55];
        let halves = self.0.halves();
        let amplitude = self.0.amplitude();
        let mut sum = 0.0;
        for i in 0..8 {
            let side = i % 2;
            let scale = if side == 0 { 1.0 } else { DOUBLE_PERLIN_SCALE };
            sum += halves[side][i / 2].sample(
                x * scale,
                0.0,
                z * scale,
                CoordWrap::MaintainPrecision,
                OctaveScale::Split,
            );
            if i > 0 {
                let value = sum * amplitude;
                tiers[i - 1] = Some(value);
                if value < LIMITS[i - 1] {
                    return false;
                }
            }
        }
        true
    }

    /// Evaluates the first erosion tier (`LIMITS[0] = 0.05`) across four hut
    /// climate coordinates bit-exact with `erosion_passes`, returning the raw
    /// two-octave sum for passing lanes so callers never recompute octaves 0–1.
    pub(super) fn erosion_tier0_sums_batch4(&self, xs: [f64; 4], zs: [f64; 4]) -> [Option<f64>; 4] {
        let halves = self.0.halves();
        let amplitude = self.0.amplitude();
        let a = halves[0][0].sample_2d_x4(xs, zs, CoordWrap::MaintainPrecision, OctaveScale::Split);
        let xs_b = [
            xs[0] * DOUBLE_PERLIN_SCALE,
            xs[1] * DOUBLE_PERLIN_SCALE,
            xs[2] * DOUBLE_PERLIN_SCALE,
            xs[3] * DOUBLE_PERLIN_SCALE,
        ];
        let zs_b = [
            zs[0] * DOUBLE_PERLIN_SCALE,
            zs[1] * DOUBLE_PERLIN_SCALE,
            zs[2] * DOUBLE_PERLIN_SCALE,
            zs[3] * DOUBLE_PERLIN_SCALE,
        ];
        let b =
            halves[1][0].sample_2d_x4(xs_b, zs_b, CoordWrap::MaintainPrecision, OctaveScale::Split);
        std::array::from_fn(|i| {
            let sum = a[i] + b[i];
            (sum * amplitude >= 0.05).then_some(sum)
        })
    }

    pub(super) fn erosion_passes_from_tier0(&self, x: f64, z: f64, mut sum: f64) -> bool {
        const LIMITS: [f64; 7] = [0.05, 0.22, 0.42, 0.45, 0.49, 0.51, 0.55];
        let halves = self.0.halves();
        let amplitude = self.0.amplitude();
        for i in 2..8 {
            let side = i % 2;
            let scale = if side == 0 { 1.0 } else { DOUBLE_PERLIN_SCALE };
            sum += halves[side][i / 2].sample(
                x * scale,
                0.0,
                z * scale,
                CoordWrap::MaintainPrecision,
                OctaveScale::Split,
            );
            if sum * amplitude < LIMITS[i - 1] {
                return false;
            }
        }
        true
    }
}

// interp_noise.c. The three legacy octave stacks draw sequentially from
// one stream, starting at frequency 1 in each stack.
pub(super) struct BlendedNoise(Vec<Octave>);

impl BlendedNoise {
    pub(super) fn new(world: &Stream) -> Self {
        let mut rng = world.named((0x1ee555222ef96f14, 0xe2bedfdbebe43d33));
        let octaves = (0..40)
            .map(|i| {
                let q = 1.0 / f64::from(1 << (i % 16));
                Octave::from_xoroshiro(&mut rng.0, q, 1.0, 1.0 / q)
            })
            .collect();
        Self(octaves)
    }

    pub(super) fn sample(&self, x: f64, y: f64, z: f64) -> f64 {
        let x = x * (684.412 * 0.25);
        let z = z * (684.412 * 0.25);
        let y = y * (684.412 * 0.125);
        let stack = |range: std::ops::Range<usize>, horizontal: f64, vertical: f64| {
            self.0[range].iter().fold(0.0, |sum, o| {
                sum + o.sample_smeared(
                    x / horizontal,
                    y / vertical,
                    z / horizontal,
                    684.412 / vertical,
                    CoordWrap::MaintainPrecision,
                    OctaveScale::Split,
                )
            })
        };
        let t = (stack(32..40, 80.0, 160.0) / 10.0 + 1.0) / 2.0;
        let low = if t < 1.0 {
            stack(0..16, 1.0, 1.0) / 512.0
        } else {
            0.0
        };
        let high = if t > 0.0 {
            stack(16..32, 1.0, 1.0) / 512.0
        } else {
            0.0
        };
        lerp(t.clamp(0.0, 1.0), low, high) / 128.0
    }
}

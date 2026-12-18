// MIT License
//
// Copyright (c) 2020 Cubitect
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.
//! Nether climate and complex placement, from cubiomes c46948910d biomenoise.c and finders.c.

use biome::Perlin;
use mcrng::{JavaRandom, RandomSpread};

pub const COMPLEX: RandomSpread = RandomSpread {
    spacing: 27,
    separation: 4,
    salt: 30084232,
    triangular: false,
};

fn chunk_random(seed: i64, cx: i32, cz: i32) -> JavaRandom {
    let mut rng = JavaRandom::new(seed);
    let x = rng.next_long().wrapping_mul(i64::from(cx));
    let z = rng.next_long().wrapping_mul(i64::from(cz));
    JavaRandom::new(seed ^ x ^ z)
}

struct LegacyNoise([[Perlin; 2]; 2]);

impl LegacyNoise {
    fn new(seed: i64) -> Self {
        let mut rng = JavaRandom::new(seed);
        Self(std::array::from_fn(|_| {
            // Legacy initialization walks down from octave 0, skipping 0 through -5.
            for _ in 0..6 * 262 {
                rng.next_int();
            }
            [(1. / 3., 1. / 64.), (2. / 3., 1. / 128.)].map(|(amplitude, frequency)| {
                let offset = std::array::from_fn(|_| {
                    // Java nextDouble uses 53 random bits. Scale the offset by 256.
                    let bits = (i64::from(rng.next(26)) << 27) + i64::from(rng.next(27));
                    bits as f64 / (1_u64 << 45) as f64
                });
                Perlin::from_random(offset, amplitude, frequency, |n| {
                    rng.next_int_bound(n as i32) as u32
                })
            })
        }))
    }

    fn sample(&self, x: f64, z: f64) -> f32 {
        let f = 337. / 331.;
        let [a, b] = &self.0;
        // cubiomes sums each octave group, then adds the two sums.
        let value = (a[0].octave(x, 0., z) + a[1].octave(x, 0., z))
            + (b[0].octave(x * f, 0., z * f) + b[1].octave(x * f, 0., z * f));
        (value * (10. / 9.)) as f32
    }
}

pub struct Nether {
    seed: i64,
    temperature: LegacyNoise,
    humidity: LegacyNoise,
}

impl Nether {
    pub fn new(seed: i64) -> Self {
        Self {
            seed,
            temperature: LegacyNoise::new(seed),
            humidity: LegacyNoise::new(seed.wrapping_add(1)),
        }
    }

    /// Quart coordinates. The Nether climate is independent of height.
    pub fn biome(&self, qx: i32, qz: i32) -> &'static str {
        let (x, z) = (f64::from(qx), f64::from(qz));
        let t = self.temperature.sample(x, z);
        let h = self.humidity.sample(x, z);
        let mut best = f32::INFINITY;
        let mut biome = "";
        for (name, temp, humidity, offset_sq) in [
            ("nether_wastes", 0., 0., 0.),
            ("soul_sand_valley", 0., -0.5, 0.),
            ("crimson_forest", 0.4, 0., 0.),
            ("warped_forest", 0., 0.5, (0.375_f64 * 0.375) as f32),
            ("basalt_deltas", -0.5, 0., (0.175_f64 * 0.175) as f32),
        ] {
            let d = (t - temp) * (t - temp) + (h - humidity) * (h - humidity) + offset_sq;
            if d < best {
                best = d;
                biome = name;
            }
        }
        biome
    }

    /// A bastion roll in basalt deltas falls back to a fortress.
    pub fn is_fortress(&self, cx: i32, cz: i32) -> bool {
        if chunk_random(self.seed, cx, cz).next_int_bound(5) < 2 {
            return true;
        }
        // getVariant restarts the chunk stream after the bastion roll.
        let mut rng = chunk_random(self.seed, cx, cz);
        let rotation = rng.next_int_bound(4);
        let (sx, sz) = [(46, 46), (30, 48), (38, 38), (16, 32)][rng.next_int_bound(4) as usize];
        // Twice the rotated centre relative to the origin: 2 * offset + size - 1.
        let (dx, dz) = match rotation {
            0 => (sx - 1, sz - 1),
            1 => (1 - sz, sx - 1),
            2 => (1 - sx, 1 - sz),
            _ => (sz - 1, 1 - sx),
        };
        // C truncates towards zero before the arithmetic quart shift.
        let quart = |chunk: i32, delta: i64| (((i64::from(chunk) * 32 + delta) / 2) >> 2) as i32;
        self.biome(quart(cx, dx), quart(cz, dz)) == "basalt_deltas"
    }
}

mod fortress;
pub use fortress::{Kind, Piece, pieces, placed_pieces};

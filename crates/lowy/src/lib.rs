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
//! Low-Y swamp hut checks for normal Minecraft Java 1.21.x worlds.
//! Ported from LowYSwampHutFinderBase 89df28b.
//! A phase-1 pass identifies a candidate for terrain checks. It does not establish
//! the actual floor height, biome or absence of flooding.
//!
//! Use [phase1] for a single block origin, or reuse a [Sampler] per seed.
//! [Sampler::phase2] evaluates footprint heights and aquifer flooding.
//! Check biome eligibility separately.
//! [Sampler::terrain] queries arbitrary blocks and columns. [Sampler::noise]
//! samples the named double-Perlin fields directly.

mod noise;
mod phase2;
pub mod veins;

pub use phase2::{Block, Phase2, Terrain};

use noise::{Noise, Stream};
use std::cell::RefCell;
use std::sync::OnceLock;

/// All 1.21.x releases use the oracle's 1.19.x through 26.1 gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V1_21,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gate {
    Erosion,
    Temperature,
    Ridge,
    Entrance60,
    CaveAtMaxHeight,
    LowerCaves,
    UpperCaves,
    Continentalness,
    Floodedness,
}

/// A negative entrance skips the cheese sample at that height.
#[derive(Debug, Default)]
pub struct Cave {
    pub entrance: Option<f64>,
    pub cheese: Option<f64>,
}

/// Phase-1 check heights accepted by [phase1]. The oracle CLI defaults to
/// -40 and clamps anything below -50 to -50.
pub const MAX_HEIGHTS: std::ops::RangeInclusive<i32> = -50..=-40;

/// Gate trace. Unreached samples are None.
#[derive(Debug, Default)]
pub struct Phase1 {
    pub pass: bool,
    pub reject: Option<Gate>,
    /// Interleaved sums after 2 through 8 nonzero Perlin samples.
    pub erosion_tiers: [Option<f64>; 7],
    pub temperature: Option<f64>,
    pub ridge: Option<f64>,
    pub entrance_60: Option<f64>,
    /// Evaluation order: max height, Entrance2 from 0 down to just above
    /// max height, then Entrance at 10..=50. Unreached slots stay default.
    pub caves: [Cave; 11],
    pub continentalness: Option<f64>,
    /// At Y = max height, +10, ..., up to 60, in ascending order.
    pub floodedness: [Option<f64>; 12],
}

/// Evaluate the cheap gates at a hut chunk's block origin, with caves
/// checked down to `max_height` (in [MAX_HEIGHTS]).
/// Each thread retains the last world's tables for successive hut checks.
pub fn phase1(seed: i64, hut_x: i32, hut_z: i32, version: Version, max_height: i32) -> Phase1 {
    thread_local! {
        static LAST: RefCell<Option<(i64, Version, Sampler)>> = const { RefCell::new(None) };
    }
    LAST.with_borrow_mut(|slot| {
        if let Some((s, v, sampler)) = slot
            && (*s, *v) == (seed, version)
        {
            return sampler.phase1(hut_x, hut_z, max_height);
        }
        let (_, _, sampler) = slot.insert((seed, version, Sampler::new(seed, version)));
        sampler.phase1(hut_x, hut_z, max_height)
    })
}

/// Seed-dependent noise tables shared by all queries in one world.
pub struct Sampler {
    seed: i64,
    terrain: OnceLock<Box<phase2::Tables>>,
    named: OnceLock<Box<NamedNoises>>,
    erosion: Noise,
    temperature: Noise,
    ridge: Noise,
    continentalness: Noise,
    cave_entrance: Noise,
    spaghetti_3d_rarity: Noise,
    spaghetti_3d_thickness: Noise,
    spaghetti_3d_1: Noise,
    spaghetti_3d_2: Noise,
    spaghetti_roughness_modulator: Noise,
    spaghetti_roughness: Noise,
    cave_layer: Noise,
    cave_cheese: Noise,
    aquifer_fluid_level_floodedness: Noise,
}

struct NamedNoises {
    calcite: Noise,
    surface: Noise,
    ore_veininess: Noise,
    ore_vein_a: Noise,
    ore_vein_b: Noise,
    ore_gap: Noise,
}

impl Sampler {
    pub fn new(seed: i64, Version::V1_21: Version) -> Self {
        let world = Stream::world(seed);
        // Big-endian MD5 halves of "minecraft:<field name>", then first
        // octave and amplitudes from noise_table.h.
        let noise = |lo, hi, first, weights: &[f64]| Noise::new(&world, (lo, hi), first, weights);
        Self {
            seed,
            terrain: OnceLock::new(),
            named: OnceLock::new(),
            erosion: noise(
                0xd02491e6058f6fd8,
                0x4792512c94c17a80,
                -9,
                &[1., 1., 0., 1., 1.],
            ),
            temperature: noise(
                0x5c7e6b29735f0d7f,
                0xf7d86f1bbc734988,
                -10,
                &[1.5, 0., 1., 0., 0., 0.],
            ),
            ridge: noise(
                0xefc8ef4d36102b34,
                0x1beeeb324a0f24ea,
                -7,
                &[1., 2., 1., 0., 0., 0.],
            ),
            continentalness: noise(
                0x83886c9d0ae3a662,
                0xafa638a61b42e8ad,
                -9,
                &[1., 1., 2., 2., 2., 1., 1., 1., 1.],
            ),
            cave_entrance: noise(0xf1008a17493d9a65, 0xbd1ce09e8bc70ea0, -7, &[0.4, 0.5, 1.]),
            spaghetti_3d_rarity: noise(0xee4780c98d93a439, 0xbe45d334fdb76d2c, -11, &[1.]),
            spaghetti_3d_thickness: noise(0x897e1f20ad2d2b27, 0xf4142f5a58d1d5ab, -8, &[1.]),
            spaghetti_3d_1: noise(0xa5053f53ce3f5840, 0x834fa38a3ded87b7, -7, &[1.]),
            spaghetti_3d_2: noise(0xb9a6367335a0ceef, 0xd61ccfd0fac10ac3, -7, &[1.]),
            spaghetti_roughness_modulator: noise(0xe19387d2ceaf4eaa, 0xcacdcd34e1bc2003, -8, &[1.]),
            spaghetti_roughness: noise(0x7aed57fd327d6591, 0xd495a3593e4d67bd, -5, &[1.]),
            cave_layer: noise(0x4dfe67be2ef51a83, 0x5a4ae8c4423e7206, -8, &[1.]),
            cave_cheese: noise(
                0xb159093bc7baaa50,
                0x53abc45424417c20,
                -8,
                &[0.5, 1., 2., 1., 2., 1., 0., 2., 0.],
            ),
            aquifer_fluid_level_floodedness: noise(
                0x1b5d4f85fdc2d89e,
                0x22c7e3e611bf67c6,
                -7,
                &[1.],
            ),
        }
    }

    /// Sample double-Perlin noise at the given coordinates without rescaling.
    /// Accepts `calcite`, `surface`, `ore_veininess`, `ore_vein_a`, `ore_vein_b`
    /// and `ore_gap`, optionally prefixed with `minecraft:`. Other IDs panic.
    pub fn noise(&self, id: &str, x: f64, y: f64, z: f64) -> f64 {
        let fields = self.named_noises();
        let field = match id.strip_prefix("minecraft:").unwrap_or(id) {
            "calcite" => &fields.calcite,
            "surface" => &fields.surface,
            "ore_veininess" => &fields.ore_veininess,
            "ore_vein_a" => &fields.ore_vein_a,
            "ore_vein_b" => &fields.ore_vein_b,
            "ore_gap" => &fields.ore_gap,
            _ => panic!("unknown noise id {id}"),
        };
        field.sample(x, y, z)
    }

    fn named_noises(&self) -> &NamedNoises {
        self.named.get_or_init(|| {
            let world = Stream::world(self.seed);
            // Same MD5 salts and noise_table.h parameters as in Sampler::new.
            let noise =
                |lo, hi, first, weights: &[f64]| Noise::new(&world, (lo, hi), first, weights);
            Box::new(NamedNoises {
                calcite: noise(0x44109d855bf3fc10, 0x10ceeba63afff149, -9, &[1.; 4]),
                surface: noise(0x4b3097bbe1a7e1ac, 0xf49561571ec10de8, -6, &[1.; 3]),
                ore_veininess: noise(0x6b86c7820a307171, 0xd87fb0fefd9c1624, -8, &[1.]),
                ore_vein_a: noise(0x4cd8d69b9a841649, 0xcdd63f17bfe8f5ed, -7, &[1.]),
                ore_vein_b: noise(0x6b26220b31f7c6c9, 0xae077edebf6aaec1, -7, &[1.]),
                ore_gap: noise(0x9c4cc6b2fb0be4bb, 0xbd5964705573bb5e, -5, &[1.]),
            })
        })
    }

    /// Raw erosion, temperature, ridge and continentalness as in the CLI
    /// probe. The gate's interleaved erosion sum can differ in its last bits.
    pub fn climate(&self, hut_x: i32, hut_z: i32) -> [f64; 4] {
        let (x, z) = climate_coords(hut_x, hut_z);
        [
            &self.erosion,
            &self.temperature,
            &self.ridge,
            &self.continentalness,
        ]
        .map(|noise| noise.sample(x, 0.0, z))
    }

    pub fn phase1(&self, hut_x: i32, hut_z: i32, max_height: i32) -> Phase1 {
        assert!(MAX_HEIGHTS.contains(&max_height), "max_height {max_height}");
        let mut trace = Phase1::default();
        trace.reject = self.check(hut_x, hut_z, max_height, &mut trace);
        trace.pass = trace.reject.is_none();
        trace
    }

    /// Evaluates phase-1 pass/reject across four swamp hut origins using a
    /// 4-wide SIMD batch for the first erosion tier (bit-exact with `phase1`),
    /// reusing the tier-0 sum without recomputing octaves 0–1 on survivors.
    pub fn phase1_batch4(&self, huts: [[i32; 2]; 4], max_height: i32) -> [bool; 4] {
        assert!(MAX_HEIGHTS.contains(&max_height), "max_height {max_height}");
        let mut xs = [0.0; 4];
        let mut zs = [0.0; 4];
        for i in 0..4 {
            let (qx, qz) = climate_coords(huts[i][0], huts[i][1]);
            xs[i] = qx;
            zs[i] = qz;
        }
        let sums = self.erosion.erosion_tier0_sums_batch4(xs, zs);
        std::array::from_fn(|i| {
            let Some(sum0) = sums[i] else {
                return false;
            };
            if !self.erosion.erosion_passes_from_tier0(xs[i], zs[i], sum0) {
                return false;
            }
            let mut trace = Phase1::default();
            self.check_after_erosion(huts[i][0], huts[i][1], xs[i], zs[i], max_height, &mut trace)
                .is_none()
        })
    }

    fn check(&self, hut_x: i32, hut_z: i32, max_height: i32, trace: &mut Phase1) -> Option<Gate> {
        let (qx, qz) = climate_coords(hut_x, hut_z);
        if !self
            .erosion
            .erosion_passes(qx, qz, &mut trace.erosion_tiers)
        {
            return Some(Gate::Erosion);
        }
        self.check_after_erosion(hut_x, hut_z, qx, qz, max_height, trace)
    }

    fn check_after_erosion(
        &self,
        hut_x: i32,
        hut_z: i32,
        qx: f64,
        qz: f64,
        max_height: i32,
        trace: &mut Phase1,
    ) -> Option<Gate> {
        let t = self.temperature.sample(qx, 0.0, qz);
        trace.temperature = Some(t);
        if !(-0.45..=0.2).contains(&t) {
            return Some(Gate::Temperature);
        }
        let r = self.ridge.sample(qx, 0.0, qz);
        trace.ridge = Some(r);
        if r.abs() > 0.42 && r.abs() < 0.91 {
            return Some(Gate::Ridge);
        }

        let x = f64::from(hut_x) + 3.0;
        let z = f64::from(hut_z) + 3.0;
        let entrance = self.entrance(x, 60.0, z);
        trace.entrance_60 = Some(entrance);
        if entrance >= 0.0 {
            return Some(Gate::Entrance60);
        }
        // Within MAX_HEIGHTS the oracle's ladder floor equals max_height.
        let ladder = (0..=4).map(|i| -10 * i).filter(|&y| y > max_height);
        let heights = std::iter::once(max_height)
            .chain(ladder)
            .chain((10..=50).step_by(10));
        for (cave, y) in trace.caves.iter_mut().zip(heights) {
            let entrance = self.entrance(x, f64::from(y), z);
            cave.entrance = Some(entrance);
            if entrance >= 0.0 {
                let cheese = self.cheese(x, f64::from(y), z);
                cave.cheese = Some(cheese);
                if cheese >= 0.0 {
                    return Some(if y == max_height {
                        Gate::CaveAtMaxHeight
                    } else if y <= 0 {
                        Gate::LowerCaves
                    } else {
                        Gate::UpperCaves
                    });
                }
            }
        }
        let c = self.continentalness.sample(qx, 0.0, qz);
        trace.continentalness = Some(c);
        if c < -0.11 {
            return Some(Gate::Continentalness);
        }
        for (slot, y) in trace
            .floodedness
            .iter_mut()
            .zip((max_height..=60).step_by(10))
        {
            let value = self
                .aquifer_fluid_level_floodedness
                .sample(x, f64::from(y) * 0.67, z);
            *slot = Some(value);
            if value > 0.41 {
                return Some(Gate::Floodedness);
            }
        }
        None
    }

    fn spaghetti_3d(&self, x: f64, y: f64, z: f64) -> f64 {
        let rarity = self.spaghetti_3d_rarity.sample(x * 2.0, y, z * 2.0);
        let scale = if rarity < -0.5 {
            0.75
        } else if rarity < 0.0 {
            1.0
        } else if rarity < 0.5 {
            1.5
        } else {
            2.0
        };
        let thickness = self.spaghetti_3d_thickness.sample(x, y, z);
        let h = 0.065 + ((thickness + 1.0) / 2.0) * (0.088 - 0.065);
        let tunnel = |noise: &Noise| {
            let sample = noise.sample(x / scale, y / scale, z / scale);
            (scale * sample).abs() - h
        };
        tunnel(&self.spaghetti_3d_1)
            .max(tunnel(&self.spaghetti_3d_2))
            .clamp(-1.0, 1.0)
    }

    fn entrance(&self, x: f64, y: f64, z: f64) -> f64 {
        let p = self.spaghetti_3d(x, y, z);
        let modulation = self.spaghetti_roughness_modulator.sample(x, y, z);
        let roughness = self.spaghetti_roughness.sample(x, y, z);
        let q = (-0.05 + (-0.05 * modulation)) * (-0.4 + roughness.abs());
        if y <= 0.0 {
            return p + q; // Entrance2
        }
        let raw = self.cave_entrance.sample(x * 0.75, y * 0.5, z * 0.75);
        let delta = ((10.0 + y) / 40.0).clamp(0.0, 1.0);
        (raw + 0.37 + (0.3 + delta * -0.3)).min(p + q)
    }

    fn cheese(&self, x: f64, y: f64, z: f64) -> f64 {
        let layer = self.cave_layer.sample(x, y * 8.0, z);
        let cheese = self.cave_cheese.sample(x, y * 0.6666666666666666, z);
        4.0 * layer * layer + (0.27 + cheese).clamp(-1.0, 1.0)
    }
}

fn climate_coords(x: i32, z: i32) -> (f64, f64) {
    ((f64::from(x) + 8.0) / 4.0, (f64::from(z) + 8.0) / 4.0)
}

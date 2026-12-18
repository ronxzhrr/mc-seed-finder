//! MIT License
//!
//! Copyright (c) 2020 Cubitect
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
//! Large vein placement from xpple/cubiomes c469489, finders.c and rng.h.
//! Applies to normal Overworld terrain, before carvers and without vanilla's
//! possible interpolation of vein noise.

use crate::noise::{Noise, Stream, lerp};
use crate::{Block, NamedNoises, Sampler};

/// IDs from cubiomes' enum Blocks. None leaves the original block intact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i8)]
pub enum VeinBlock {
    None = -1,
    Copper = 6,
    Granite = 13,
    Iron = 16,
    RawCopper = 22,
    RawIron = 23,
    Tuff = 27,
}

#[derive(Clone, Copy, Debug)]
pub enum Ore {
    Iron,
    Copper,
    Both,
}

impl Ore {
    pub fn ranges(self) -> &'static [std::ops::RangeInclusive<i32>] {
        const RANGES: &[std::ops::RangeInclusive<i32>] = &[-60..=-8, 0..=50];
        match self {
            Self::Iron => &RANGES[..1],
            Self::Copper => &RANGES[1..],
            Self::Both => RANGES,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub iron: u32,
    pub copper: u32,
    pub raw_blocks: u32,
    pub filler: u32,
}

impl Counts {
    pub fn ore(&self) -> u32 {
        self.iron + self.copper
    }
}

pub struct Veins<'a> {
    sampler: &'a Sampler,
    fields: &'a NamedNoises,
    pos_random: Stream,
}

fn sample_ore(noise: &Noise, x: f64, y: f64, z: f64) -> f64 {
    // cubiomes xDoublePerlinInit uses 5/6 for one octave. Sampler::noise's
    // (1/6)/0.2 rounds one ULP lower, so apply the factor to the original sum.
    noise.unscaled(x, y, z) * (5.0 / 6.0)
}

fn clamped_map(value: f64, min: f64, max: f64, low: f64, high: f64) -> f64 {
    let t = (value - min) / (max - min);
    if t <= 0.0 {
        low
    } else if t >= 1.0 {
        high
    } else {
        lerp(t, low, high)
    }
}

impl<'a> Veins<'a> {
    pub fn new(sampler: &'a Sampler) -> Self {
        // initOreVeinNoise forks the world stream after XOR with MD5("minecraft:ore").
        let pos_random = Stream::world(sampler.seed)
            .named((0x9b88124de600116d, 0x2ae68055aa4a7761))
            .fork();
        Self {
            sampler,
            fields: sampler.named_noises(),
            pos_random,
        }
    }

    /// getOreVeinBlockAt without terrain. Keep C float literals rounded to
    /// single precision before widening them for double comparisons.
    pub fn vein_block(&self, x: i32, y: i32, z: i32) -> VeinBlock {
        use VeinBlock::*;
        if !(-60..=50).contains(&y) {
            return None;
        }
        let [a, b, c] = [x, y, z].map(f64::from);
        let ridge = |field| sample_ore(field, a * 4., b * 4., c * 4.).abs();
        if ridge(&self.fields.ore_vein_a) >= 0.08_f32 as f64
            || ridge(&self.fields.ore_vein_b) >= 0.08_f32 as f64
        {
            return None;
        }
        let toggle = sample_ore(&self.fields.ore_veininess, a * 1.5, b * 1.5, c * 1.5);
        let (min, max, ore, raw, filler) = if toggle > 0.0 {
            (0, 50, Copper, RawCopper, Granite)
        } else {
            (-60, -8, Iron, RawIron, Tuff)
        };
        let offset = (max - y).min(y - min);
        let strength = toggle.abs();
        if offset < 0 || strength + clamped_map(offset as f64, 0., 20., -0.2, 0.) < 0.4_f32 as f64 {
            return None;
        }
        // Stream::at implements xAtPos, including the wrapping i32 x product.
        let mut rng = self.pos_random.at(x, y, z);
        if rng.next_float() > 0.7 {
            return None;
        }
        let chance = clamped_map(
            strength,
            0.4_f32 as f64,
            0.6_f32 as f64,
            0.1_f32 as f64,
            0.3_f32 as f64,
        );
        if f64::from(rng.next_float()) < chance
            && sample_ore(&self.fields.ore_gap, a, b, c) > -0.3_f32 as f64
        {
            if rng.next_float() < 0.02 { raw } else { ore }
        } else {
            filler
        }
    }

    /// Scan a chunk-aligned square. Only Block::Solid represents replaceable
    /// stone or deepslate. Air, water and lava never contribute to the totals.
    pub fn exact_window(&self, x: i32, z: i32, size: i32, ore: Ore) -> Counts {
        assert!(size > 0 && size % 16 == 0);
        let mut counts = Counts::default();
        let mut terrain = self.sampler.terrain();
        let chunks = (x..x + size)
            .step_by(16)
            .flat_map(|cx| (z..z + size).step_by(16).map(move |cz| (cx, cz)));
        for (cx, cz) in chunks {
            for bx in cx..cx + 16 {
                for bz in cz..cz + 16 {
                    for range in ore.ranges() {
                        for y in range.clone() {
                            let count = match self.vein_block(bx, y, bz) {
                                VeinBlock::None => continue,
                                VeinBlock::Iron => &mut counts.iron,
                                VeinBlock::Copper => &mut counts.copper,
                                VeinBlock::RawIron | VeinBlock::RawCopper => &mut counts.raw_blocks,
                                VeinBlock::Tuff | VeinBlock::Granite => &mut counts.filler,
                            };
                            if terrain.block(bx, y, bz) == Block::Solid {
                                *count += 1;
                            }
                        }
                    }
                }
            }
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Version;

    #[test]
    fn vein_noise_bits_match_cubiomes() {
        let rows = include_str!("../../../tests/fixtures/ore-veins/noises.tsv");
        let mut lines = rows.lines().filter(|line| !line.starts_with('#'));
        for seed in [0, 123456789, -42] {
            let sampler = Sampler::new(seed, Version::V1_21);
            let fields = sampler.named_noises();
            for _ in 0..256 {
                let line = lines.next().unwrap();
                let mut cols = line.split_whitespace();
                assert_eq!(cols.next().unwrap().parse::<i64>().unwrap(), seed);
                let [x, y, z] =
                    std::array::from_fn(|_| cols.next().unwrap().parse::<f64>().unwrap());
                for (noise, scale) in [
                    (&fields.ore_veininess, 1.5),
                    (&fields.ore_vein_a, 4.0),
                    (&fields.ore_vein_b, 4.0),
                    (&fields.ore_gap, 1.0),
                ] {
                    let sample = sample_ore(noise, x * scale, y * scale, z * scale);
                    let expected = cols.next().unwrap().parse::<f64>().unwrap();
                    assert_eq!(sample.to_bits(), expected.to_bits(), "{line}");
                }
                assert!(cols.next().is_none());
            }
        }
        assert!(lines.next().is_none());
    }
}

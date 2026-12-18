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
//! LowYSwampHutFinderBase 89df28b phase2.c and eval.c, normal preset.

mod aquifer;
mod carver;
mod density;
mod terrain;
mod terrain_table;

use crate::Sampler;
use crate::noise::{BlendedNoise, Noise, Stream};
use aquifer::Aquifer;
pub use aquifer::Block;
use carver::Mask;
use density::Density;

/// Exact footprint evaluation, independent of phase 1 and biome eligibility.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phase2 {
    /// North, east, south, west are 0, 1, 2, 3 respectively.
    pub dir: u8,
    /// First free Y above solid or fluid, in x-major order (z varies fastest).
    /// As in eval.c, a fully flooded hut with every pre-carver height at
    /// most 64 reports those heights. All others report carved heights.
    pub heights: [i32; 63],
    /// Columns with aquifer water at Y=62, independent of block density.
    pub flooded_columns: u8,
    /// Integer mean of the 63 heights, truncated toward zero.
    pub avg_y: i32,
}

fn dimensions(dir: u8) -> (i32, i32) {
    if dir & 1 == 0 { (7, 9) } else { (9, 7) }
}

impl Phase2 {
    /// Width along X and length along Z, in blocks.
    pub fn dimensions(&self) -> (i32, i32) {
        dimensions(self.dir)
    }

    /// Inclusive [min, max] block corners after aligning the hut to average
    /// ground height. The origin is the hut chunk's minimum X and Z.
    pub fn hut_box(&self, [x, z]: [i32; 2]) -> [[i32; 3]; 2] {
        let (width, length) = self.dimensions();
        [
            [x, self.avg_y, z],
            [x + width - 1, self.avg_y + 6, z + length - 1],
        ]
    }

    /// Apply the height and flooding gates only.
    pub fn accepts(&self, max_y: i32) -> bool {
        self.avg_y <= max_y && self.flooded_columns < 63
    }
}

pub(super) struct Tables {
    blended: BlendedNoise,
    offset: Noise,
    jagged: Noise,
    spaghetti_2d: Noise,
    spaghetti_2d_elevation: Noise,
    spaghetti_2d_modulator: Noise,
    spaghetti_2d_thickness: Noise,
    pillar: Noise,
    pillar_rareness: Noise,
    pillar_thickness: Noise,
    noodle: Noise,
    noodle_thickness: Noise,
    noodle_ridges: [Noise; 2],
    aquifer: Stream,
    barrier: Noise,
    spread: Noise,
    lava: Noise,
}

impl Tables {
    fn new(seed: i64) -> Self {
        // Named noise salts and octave parameters follow noise_table.h,
        // as in Sampler::new. The remaining fields are shared with phase 1.
        let world = Stream::world(seed);
        let noise = |lo, hi, first, weights: &[f64]| Noise::new(&world, (lo, hi), first, weights);
        Self {
            blended: BlendedNoise::new(&world),
            offset: noise(
                0x080518cf6af25384,
                0x3f3dfb40a54febd5,
                -3,
                &[1., 1., 1., 0.],
            ),
            jagged: noise(0xf902c0a7c9daa994, 0x71ecd96a8da5e503, -16, &[1.; 16]),
            spaghetti_2d: noise(0x34748c98fa19c477, 0x2a02051eb9e9b9cd, -7, &[1.]),
            spaghetti_2d_elevation: noise(0x29dd5fcf38d9edcd, 0x5bb1d7a839f6d4ab, -8, &[1.]),
            spaghetti_2d_modulator: noise(0x95e07097e4685522, 0x0232deaf95eb5fed, -11, &[1.]),
            spaghetti_2d_thickness: noise(0x37e5cb432b85f4c8, 0xe5e16b35b407aebc, -11, &[1.]),
            pillar: noise(0xd4defd1400fa5347, 0xccb6785451feaa1c, -7, &[1., 1.]),
            pillar_rareness: noise(0x8ddd6be7cd4b24d0, 0x0485e8665333197a, -8, &[1.]),
            pillar_thickness: noise(0x1a28cb2542f8308d, 0xc4bba10b7fc7168c, -8, &[1.]),
            noodle: noise(0xd23ce12b0c37e44b, 0x66b1fdfbf6a474f3, -8, &[1.]),
            noodle_thickness: noise(0x2fa49bbe949d4212, 0x5f82c95251d19891, -8, &[1.]),
            noodle_ridges: [
                noise(0x86172ac1315f6026, 0x4a664470c7d7205f, -7, &[1.]),
                noise(0xeb232b4b89fdde91, 0x031ee565ead84e5c, -7, &[1.]),
            ],
            aquifer: world.named((0x7bb15cc403c6ace6, 0x0bdd56bc9d232691)).fork(),
            barrier: noise(0xe170fda6c51d093f, 0x134f3e4bc3f40b0c, -3, &[1.]),
            spread: noise(0x08f136f47cd9aaa2, 0x3666182f5fa0ac6f, -5, &[1.]),
            lava: noise(0x0e5121277ab51b72, 0x2724d8c56aa005ba, -1, &[1.]),
        }
    }
}

#[derive(Clone, Copy)]
struct World<'a> {
    sampler: &'a Sampler,
    tables: &'a Tables,
}

struct Chunk<'a> {
    seed: i64,
    pos: (i32, i32),
    density: Density<'a>,
    aquifer: Aquifer<'a>,
    mask: Option<Mask>,
}

impl<'a> Chunk<'a> {
    fn new(world: World<'a>, (cx, cz): (i32, i32)) -> Self {
        Self {
            seed: world.sampler.seed,
            pos: (cx, cz),
            density: Density::new(world),
            aquifer: Aquifer::new(world, cx, cz),
            mask: None,
        }
    }

    fn block(&mut self, x: i32, y: i32, z: i32) -> Block {
        let density = self.density.at(x, y, z);
        self.aquifer.block(x, y, z, density)
    }

    fn height(&mut self, x: i32, z: i32, upper: i32, carve: bool) -> i32 {
        for y in (-64..upper).rev() {
            let block = self.block(x, y, z);
            if block == Block::Air {
                continue;
            }
            // A carver can turn solid or water into air. Lava stays
            // occupied, and below the carve lava cutoff it writes lava.
            // The aquifer already gives lava below -54, so -54 is the
            // lowest height; the guard mirrors the C code.
            if carve
                && y > -56
                && block != Block::Lava
                && self
                    .mask
                    .get_or_insert_with(|| Mask::new(self.seed, self.pos.0, self.pos.1))
                    .contains(x, y, z)
                && self.aquifer.block(x, y, z, 0.0) == Block::Air
            {
                continue;
            }
            return y + 1;
        }
        -64
    }
}

/// Block-coordinate queries within the world border (|x|, |z| <= 30,000,000).
/// This handle caches one chunk's aquifer, density columns and, once needed,
/// carver mask. For faster sweeps, finish each chunk before moving to the next.
pub struct Terrain<'a> {
    world: World<'a>,
    chunk: Option<Chunk<'a>>,
}

impl<'a> Terrain<'a> {
    fn chunk(&mut self, x: i32, z: i32) -> &mut Chunk<'a> {
        let pos = (x >> 4, z >> 4);
        if self.chunk.as_ref().is_none_or(|c| c.pos != pos) {
            self.chunk = Some(Chunk::new(self.world, pos));
        }
        self.chunk.as_mut().unwrap()
    }

    /// Density and aquifer result before carving. Panics outside Y = -64..=319.
    pub fn block(&mut self, x: i32, y: i32, z: i32) -> Block {
        assert!((-64..=319).contains(&y), "block y {y}");
        self.chunk(x, z).block(x, y, z)
    }

    /// First free Y above the highest solid or fluid after carving.
    pub fn height(&mut self, x: i32, z: i32) -> i32 {
        self.chunk(x, z).height(x, z, 320, true)
    }

    /// First free Y above the highest solid or fluid before carving.
    pub fn height_pre_carver(&mut self, x: i32, z: i32) -> i32 {
        self.chunk(x, z).height(x, z, 320, false)
    }
}

impl Sampler {
    fn world(&self) -> World<'_> {
        World {
            sampler: self,
            tables: self
                .terrain
                .get_or_init(|| Box::new(Tables::new(self.seed))),
        }
    }

    /// Start a terrain sweep sharing this sampler's phase-2 noise tables.
    pub fn terrain(&self) -> Terrain<'_> {
        Terrain {
            world: self.world(),
            chunk: None,
        }
    }

    /// Evaluate a hut's block origin in a normal 1.21.x world. Phase-2
    /// noise tables are initialized once per sampler on first use.
    /// Origins must lie inside the world border (|x|, |z| <= 30,000,000);
    /// beyond it the block arithmetic overflows, as in the C oracle.
    pub fn phase2(&self, hut_x: i32, hut_z: i32) -> Phase2 {
        debug_assert!(hut_x.abs() <= 30_000_000 && hut_z.abs() <= 30_000_000);
        let world = self.world();
        let mut rng = carver::chunk_random(self.seed, hut_x >> 4, hut_z >> 4);
        let dir = rng.next_int_bound(4) as u8;
        let (_, size_z) = dimensions(dir);
        let position = |i: usize| (hut_x + i as i32 / size_z, hut_z + i as i32 % size_z);
        // Actual hut origins are chunk-aligned. Keep separate grids if
        // a diagnostic query straddles a chunk boundary.
        let mut chunks = std::collections::HashMap::new();
        let mut flooded_columns = 0;
        let mut heights = std::array::from_fn(|i| {
            let (x, z) = position(i);
            let pos = (x >> 4, z >> 4);
            let chunk = chunks.entry(pos).or_insert_with(|| Chunk::new(world, pos));
            flooded_columns += u8::from(chunk.aquifer.wet(x, z));
            chunk.height(x, z, 320, false)
        });

        // Match the whole-footprint guard in eval.c. A high column
        // forces carving even for a hut rejected on flooding alone.
        if flooded_columns != 63 || heights.iter().any(|&h| h > 64) {
            for (i, h) in heights.iter_mut().enumerate() {
                let (x, z) = position(i);
                let chunk = chunks.get_mut(&(x >> 4, z >> 4)).unwrap();
                // Carving never fills air above the pre-carver surface.
                *h = chunk.height(x, z, *h, true);
            }
        }
        let avg_y = heights.iter().sum::<i32>() / 63;
        Phase2 {
            dir,
            heights,
            flooded_columns,
            avg_y,
        }
    }
}

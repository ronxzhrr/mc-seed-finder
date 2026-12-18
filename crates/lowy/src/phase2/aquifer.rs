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
//! Aquifer levels and pressure from LowYSwampHutFinderBase 89df28b,
//! aquifer.c. Fluid update scheduling has no effect on the heightmap.

use super::World;
use super::terrain::{Surface, gradient};
use crate::noise::lerp;
use std::collections::HashMap;

/// Pre-carver block classes. Solid is LowY's default block (LYSH_BLOCK_NULL).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Solid,
    Air,
    Water,
    Lava,
}

use Block::*;

const EMPTY: i32 = -32512;

#[derive(Clone, Copy)]
struct Fluid {
    level: i32,
    kind: Block,
}

impl Fluid {
    fn global(y: i32) -> Self {
        if y < -54 {
            Self {
                level: -54,
                kind: Lava,
            }
        } else {
            Self {
                level: 63,
                kind: Water,
            }
        }
    }

    fn at(self, y: i32) -> Block {
        if y < self.level { self.kind } else { Air }
    }
}

struct Center {
    position: [i32; 3],
    fluid: Option<Fluid>,
}

pub(super) struct Aquifer<'a> {
    world: World<'a>,
    surfaces: HashMap<(i32, i32), Surface>,
    centers: Vec<Center>,
    chunk_x: i32,
    chunk_z: i32,
    skip_above: i32,
}

impl<'a> Aquifer<'a> {
    pub fn new(world: World<'a>, cx: i32, cz: i32) -> Self {
        // 3 x 3 neighboring chunks, with 12-block vertical spacing.
        // gy ranges from floor(-63/12)-1 through floor(321/12)+1.
        let mut centers = Vec::with_capacity(35 * 9);
        for gy in -7..=27 {
            for gz in cz - 1..=cz + 1 {
                for gx in cx - 1..=cx + 1 {
                    let mut rng = world.tables.aquifer.at(gx, gy, gz);
                    let position = [
                        gx * 16 + rng.bounded(10) as i32,
                        gy * 12 + rng.bounded(9) as i32,
                        gz * 16 + rng.bounded(10) as i32,
                    ];
                    centers.push(Center {
                        position,
                        fluid: None,
                    });
                }
            }
        }
        let mut aq = Self {
            world,
            centers,
            chunk_x: cx,
            chunk_z: cz,
            surfaces: HashMap::new(),
            skip_above: 0,
        };
        let mut top = -64;
        for dz in (-16..=25).step_by(4) {
            for dx in (-16..=25).step_by(4) {
                top = top.max(aq.surface(cx * 16 + dx, cz * 16 + dz).top);
            }
        }
        aq.skip_above = ((top + 20).div_euclid(12) + 1) * 12 + 10;
        aq
    }

    fn surface(&mut self, x: i32, z: i32) -> Surface {
        let key = (x >> 2, z >> 2);
        *self
            .surfaces
            .entry(key)
            .or_insert_with(|| self.world.surface(key.0, key.1))
    }

    pub fn wet(&mut self, x: i32, z: i32) -> bool {
        self.fluid(x, 62, z).at(62) == Water
    }

    fn fluid(&mut self, x: i32, y: i32, z: i32) -> Fluid {
        const OFFSETS: [(i32, i32); 13] = [
            (0, 0),
            (-2, -1),
            (-1, -1),
            (0, -1),
            (1, -1),
            (-3, 0),
            (-2, 0),
            (-1, 0),
            (1, 0),
            (-2, 1),
            (-1, 1),
            (0, 1),
            (1, 1),
        ];
        let global = Fluid::global(y);
        let mut min_top = i32::MAX;
        let mut has_above = false;
        for (dx, dz) in OFFSETS {
            let top = self.surface(x + dx * 16, z + dz * 16).top;
            let center = dx == 0 && dz == 0;
            if center && y - 12 > top + 8 {
                return global;
            }
            let above = y + 12 > top + 8;
            let surface_fluid = Fluid::global(top + 8);
            if (above || center) && surface_fluid.at(top + 8) != Air {
                if above {
                    return surface_fluid;
                }
                has_above = true;
            }
            min_top = min_top.min(top);
        }
        let surface = self.surface(x, z);
        let depth = gradient(y.into(), -64.0, 320.0, 1.5, -1.5) + surface.offset;
        let t = self.world.tables;
        let level = if surface.erosion < -0.22499999403953552 && depth > 0.8999999761581421 {
            EMPTY
        } else {
            let f = if has_above {
                gradient((min_top + 8 - y).into(), 0.0, 64.0, 1.0, 0.0)
            } else {
                0.0
            };
            let n = self
                .world
                .sampler
                .aquifer_fluid_level_floodedness
                .sample(x.into(), f64::from(y) * 0.67, z.into())
                .clamp(-1.0, 1.0);
            if n > lerp(1.0 - f, -0.3, 0.8) {
                global.level
            } else if n > lerp(1.0 - f, -0.8, 0.4) {
                let fy = y.div_euclid(40);
                let noise = t.spread.sample(
                    (x >> 4).into(),
                    f64::from(fy) * 0.7142857142857143,
                    (z >> 4).into(),
                );
                min_top.min(fy * 40 + 20 + (noise * 10.0 / 3.0).floor() as i32 * 3)
            } else {
                EMPTY
            }
        };
        let mut kind = global.kind;
        if level <= -10 && level != EMPTY && kind != Lava {
            let n = t
                .lava
                .sample((x >> 6).into(), y.div_euclid(40).into(), (z >> 6).into());
            if n.abs() > 0.3 {
                kind = Lava;
            }
        }
        Fluid { level, kind }
    }

    fn status(&mut self, idx: usize) -> Fluid {
        if let Some(s) = self.centers[idx].fluid {
            return s;
        }
        let [x, y, z] = self.centers[idx].position;
        let s = self.fluid(x, y, z);
        self.centers[idx].fluid = Some(s);
        s
    }

    // Only three nearest centers enter pressure. A fourth is used by
    // Minecraft for scheduling fluid ticks after generation.
    fn nearest(&self, x: i32, y: i32, z: i32) -> [(i32, usize); 3] {
        let gx = ((x - 5) >> 4) - self.chunk_x + 1;
        let gy = (y + 1).div_euclid(12) + 7;
        let gz = ((z - 5) >> 4) - self.chunk_z + 1;
        let mut best = [(i32::MAX, 0); 3];
        for i in gx..=gx + 1 {
            for j in gy - 1..=gy + 1 {
                for k in gz..=gz + 1 {
                    let idx = ((j * 3 + k) * 3 + i) as usize;
                    let [a, b, c] = self.centers[idx].position;
                    let d = (a - x).pow(2) + (b - y).pow(2) + (c - z).pow(2);
                    // Later centers win ties, including at negative coordinates.
                    if d <= best[0].0 {
                        best = [(d, idx), best[0], best[1]];
                    } else if d <= best[1].0 {
                        best[2] = best[1];
                        best[1] = (d, idx);
                    } else if d <= best[2].0 {
                        best[2] = (d, idx);
                    }
                }
            }
        }
        best
    }

    pub fn block(&mut self, x: i32, y: i32, z: i32, density: f64) -> Block {
        if density > 0.0 {
            return Solid;
        }
        if y > self.skip_above || y < -54 {
            return Fluid::global(y).at(y);
        }
        let [(d0, i), (d1, j), (d2, k)] = self.nearest(x, y, z);
        let a = self.status(i);
        let result = a.at(y);
        let similarity = |diff: i32| 1.0 - f64::from(diff) / 25.0;
        let s01 = similarity(d1 - d0);
        if s01 <= 0.0 || (result == Water && y == -54) {
            return result;
        }
        let mut barrier = None;
        let noise = &self.world.tables.barrier;
        let mut pressure = |left: Fluid, right: Fluid| {
            if matches!((left.at(y), right.at(y)), (Lava, Water) | (Water, Lava)) {
                return 2.0;
            }
            let delta = (left.level - right.level).abs();
            if delta == 0 {
                return 0.0;
            }
            let mid = 0.5 * f64::from(left.level + right.level);
            let f = (f64::from(y) + 0.5) - mid;
            let n = f64::from(delta) / 2.0 - f.abs();
            let o = if f > 0.0 {
                n / if n > 0.0 { 1.5 } else { 2.5 }
            } else {
                (3.0 + n) / if 3.0 + n > 0.0 { 3.0 } else { 10.0 }
            };
            let inner = if (-2.0..=2.0).contains(&o) {
                *barrier.get_or_insert_with(|| noise.sample(x.into(), f64::from(y) * 0.5, z.into()))
            } else {
                0.0
            };
            2.0 * (inner + o)
        };
        let b = self.status(j);
        if density + s01 * pressure(a, b) > 0.0 {
            return Solid;
        }
        let c = self.status(k);
        let s02 = similarity(d2 - d0);
        let s12 = similarity(d2 - d1);
        if (s02 > 0.0 && density + s01 * s02 * pressure(a, c) > 0.0)
            || (s12 > 0.0 && density + s01 * s12 * pressure(b, c) > 0.0)
        {
            return Solid;
        }
        result
    }
}

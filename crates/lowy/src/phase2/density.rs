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
//! LowYSwampHutFinderBase 89df28b, density.c and phase2.c.

use super::{Tables, World, terrain::Terrain};
use crate::noise::lerp;

fn remap(v: f64, low: f64, high: f64) -> f64 {
    lerp((v + 1.0) / 2.0, low, high)
}

fn slide(t: f64, target: f64, density: f64) -> f64 {
    if t < 0.0 {
        target
    } else if t > 1.0 {
        density
    } else {
        lerp(t, target, density)
    }
}

impl Tables {
    fn spaghetti_2d(&self, x: f64, y: f64, z: f64) -> f64 {
        let v = self.spaghetti_2d_modulator.sample(x * 2.0, y, z * 2.0);
        let scale = if v < -0.75 {
            0.5
        } else if v < -0.5 {
            0.75
        } else if v < 0.5 {
            1.0
        } else if v < 0.75 {
            2.0
        } else {
            3.0
        };
        let h = remap(
            self.spaghetti_2d_thickness.sample(x * 2.0, y, z * 2.0),
            0.6,
            1.3,
        );
        let n = self.spaghetti_2d.sample(x / scale, y / scale, z / scale);
        let elevation = remap(self.spaghetti_2d_elevation.sample(x, 0.0, z), -8.0, 8.0);
        let m = (elevation - y / 8.0).abs() - h;
        (m * m * m)
            .max((scale * n).abs() - 0.083 * h)
            .clamp(-1.0, 1.0)
    }

    fn pillars(&self, x: f64, y: f64, z: f64) -> f64 {
        let rare = remap(self.pillar_rareness.sample(x, y, z), 0.0, 2.0);
        let thick = remap(self.pillar_thickness.sample(x, y, z), 0.0, 1.1);
        let n = self.pillar.sample(x * 25.0, y * 0.3, z * 25.0);
        let pillar = thick.powf(3.0) * (n * 2.0 - rare);
        if pillar > 0.03 {
            pillar
        } else {
            f64::NEG_INFINITY
        }
    }
}

impl World<'_> {
    fn caves(self, x: f64, y: f64, z: f64, g: f64) -> f64 {
        if g < -64.0 {
            return -64.0;
        }
        let s = self.sampler;
        // Phase 2 applies the entrance at negative y too. The roughness
        // and cheese formulas have different rounding from phase 1.
        let entrance = s.cave_entrance.sample(x * 0.75, y * 0.5, z * 0.75)
            + 0.37
            + slide((10.0 + y) / 40.0, 0.3, 0.0);
        let modulation = remap(s.spaghetti_roughness_modulator.sample(x, y, z), 0.0, 0.1);
        let rough = (0.4 - s.spaghetti_roughness.sample(x, y, z).abs()) * modulation;
        let tunnels = entrance.min(s.spaghetti_3d(x, y, z) + rough);
        if g < 1.5625 {
            return g.min(tunnels * 5.0).max(-64.0);
        }

        let layer = s.cave_layer.sample(x, y * 8.0, z);
        let layer = layer * layer * 4.0;
        let cheese = if layer > 64.0 {
            64.0
        } else {
            let p = (s.cave_cheese.sample(x, y / 1.5, z) + 0.27).clamp(-1.0, 1.0);
            p + slide((g - 1.5625) * 1.28, 0.5, 0.0) + layer
        };
        let spaghetti = tunnels.min(self.tables.spaghetti_2d(x, y, z) + rough);
        cheese.min(spaghetti).max(self.tables.pillars(x, y, z))
    }

    fn corner(self, x: f64, y: f64, z: f64, t: &Terrain) -> [f64; 4] {
        let depth = (1.0 - y / 128.0) + t.offset;
        let d = (depth + t.jagged) * t.factor;
        let base = self.tables.blended.sample(x, y, z);
        let g = (if d > 0.0 { d * 4.0 } else { d }) + base;
        let v = self.caves(x, y, z, g);
        let top = slide((32.0 - y / 8.0) / 2.0, -0.078125, v);
        let main = slide((y / 8.0 + 8.0) / 3.0, 0.1171875, top).clamp(-64.0, 64.0);
        if y < -60.0 {
            return [main, 0.0, 0.0, 0.0];
        }
        let thick = -0.07500000000000001 - 0.025 * self.tables.noodle_thickness.sample(x, y, z);
        let scale = 2.6666666666666665;
        let [a, b] = self
            .tables
            .noodle_ridges
            .each_ref()
            .map(|n| n.sample(x * scale, y * scale, z * scale));
        [main, thick, a, b]
    }
}

// Four functions sampled on the shared 5 x 5 corner columns of one chunk.
// All four use 4 x 8 x 4 cells, with y = -64 through 320 inclusive.
type Column = [[f64; 4]; 49];

pub(super) struct Density<'a> {
    world: World<'a>,
    columns: [Option<Box<Column>>; 25],
}

impl<'a> Density<'a> {
    pub fn new(world: World<'a>) -> Self {
        Self {
            world,
            columns: std::array::from_fn(|_| None),
        }
    }

    pub fn at(&mut self, x: i32, y: i32, z: i32) -> f64 {
        let idx = |dx, dz| (((x & 15) / 4 + dx) * 5 + (z & 15) / 4 + dz) as usize;
        for dx in 0..=1 {
            for dz in 0..=1 {
                self.columns[idx(dx, dz)].get_or_insert_with(|| {
                    let bx = (x & !3) + dx * 4;
                    let bz = (z & !3) + dz * 4;
                    let t = self.world.terrain(bx, bz);
                    Box::new(std::array::from_fn(|i| {
                        self.world
                            .corner(bx.into(), (i * 8) as f64 - 64.0, bz.into(), &t)
                    }))
                });
            }
        }
        let i = ((y + 64) / 8) as usize;
        let fx = f64::from(x & 3) / 4.0;
        let fy = f64::from(y & 7) / 8.0;
        let fz = f64::from(z & 3) / 4.0;
        // mc_lerp3 in phase2.c evaluates y first, then x, then z.
        let interpolate = |field: usize| {
            let vertical = |dx, dz| {
                let c = self.columns[idx(dx, dz)].as_ref().unwrap();
                lerp(fy, c[i][field], c[i + 1][field])
            };
            let plane = |dz| lerp(fx, vertical(0, dz), vertical(1, dz));
            lerp(fz, plane(0), plane(1))
        };
        let v = (0.64 * interpolate(0)).clamp(-1.0, 1.0);
        let squeezed = v / 2.0 - v * v * v / 24.0;
        // The noodle selector is evaluated at the block itself.
        if y < -60
            || self
                .world
                .tables
                .noodle
                .sample(x.into(), y.into(), z.into())
                < 0.0
        {
            return squeezed;
        }
        let noodle = interpolate(1) + 1.5 * interpolate(2).abs().max(interpolate(3).abs());
        squeezed.min(noodle)
    }
}

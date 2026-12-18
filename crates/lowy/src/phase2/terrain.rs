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
//! Terrain splines and preliminary surface level (terrain.c, spline.c,
//! column_top.c in LowYSwampHutFinderBase 89df28b).

use super::World;
use super::terrain_table::{FACTOR, NODES, OFFSET, PEAKS};
use crate::noise::lerp;

pub(super) enum Node {
    Constant(f32),
    Spline(usize, &'static [(f32, f32, usize)]),
}

fn spline(index: usize, point: &[f32; 4]) -> f32 {
    let (axis, knots) = match NODES[index] {
        Node::Constant(v) => return v,
        Node::Spline(axis, knots) => (axis, knots),
    };
    let v = point[axis];
    let end = knots.partition_point(|&(loc, _, _)| loc <= v);
    let (x, dx, a) = knots[end.saturating_sub(1)];
    let left = spline(a, point);
    if end == 0 || end == knots.len() {
        return left + dx * (v - x);
    }
    let (y, dy, b) = knots[end];
    let delta = spline(b, point) - left;
    let t = (v - x) / (y - x);
    let p = dx * (y - x) - delta;
    let q = -dy * (y - x) + delta;
    (left + t * delta) + t * (1.0 - t) * (p + t * (q - p))
}

pub(super) struct Terrain {
    pub offset: f64,
    pub factor: f64,
    pub jagged: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Surface {
    pub top: i32,
    pub erosion: f64,
    pub offset: f64,
}

pub(super) fn gradient(y: f64, start: f64, end: f64, low: f64, high: f64) -> f64 {
    lerp(((y - start) / (end - start)).clamp(0.0, 1.0), low, high)
}

impl World<'_> {
    // Quart coordinates. The z shift samples (z, x, 0).
    fn climate(self, x: i32, z: i32) -> [f64; 3] {
        let (x, z) = (f64::from(x), f64::from(z));
        let sx = x + self.tables.offset.sample(x, 0.0, z) * 4.0;
        let sz = z + self.tables.offset.sample(z, x, 0.0) * 4.0;
        let s = self.sampler;
        [&s.continentalness, &s.erosion, &s.ridge].map(|n| n.sample(sx, 0.0, sz))
    }

    pub(super) fn terrain(self, x: i32, z: i32) -> Terrain {
        let [c, e, w] = self.climate(x >> 2, z >> 2);
        let folded = -3.0 * ((w.abs() - 2.0 / 3.0).abs() - 1.0 / 3.0);
        let point = [c as f32, e as f32, folded as f32, w as f32];
        let peaks = f64::from(spline(PEAKS, &point));
        let jagged = if peaks == 0.0 {
            0.0
        } else {
            let n = self
                .tables
                .jagged
                .sample(f64::from(x) * 1500.0, 0.0, f64::from(z) * 1500.0);
            if n > 0.0 { peaks * n } else { peaks * 0.5 * n }
        };
        Terrain {
            offset: f64::from(spline(OFFSET, &point) - 0.50375),
            factor: f64::from(spline(FACTOR, &point)),
            jagged,
        }
    }

    pub(super) fn surface(self, qx: i32, qz: i32) -> Surface {
        // column_top.c folds ridges in f32 but adds the offset in f64.
        // The density path above uses the opposite rounding points.
        let [c, erosion, w] = self.climate(qx, qz);
        let w = w as f32;
        let folded = -3.0 * ((w.abs() - 0.6666667).abs() - 0.33333334);
        let point = [c as f32, erosion as f32, folded, w];
        let offset = -0.5037500262260437 + f64::from(spline(OFFSET, &point));
        let factor = 10.0 + (-10.0 + f64::from(spline(FACTOR, &point)));
        let bound = 128.0 - 128.0 * (1.0 / factor * 0.2734375 - offset);
        let mut top = (bound.clamp(-40.0, 320.0) / 8.0) as i32 * 8;
        while top > -64 {
            let y = f64::from(top);
            let depth = gradient(y, -64.0, 320.0, 1.5, -1.5) + offset;
            let v = depth * factor;
            let cheese = if v > 0.0 { 4.0 * v } else { v };
            let c = (-0.703125 + cheese).clamp(-64.0, 64.0);
            let upper = gradient(y, 240.0, 256.0, 1.0, 0.0);
            let lower = gradient(y, -64.0, -40.0, 0.0, 1.0);
            let slide = -0.078125 + upper * (0.078125 + c);
            if -0.390625 + (0.1171875 + lower * (-0.1171875 + slide)) > 0.0 {
                break;
            }
            top -= 8;
        }
        Surface {
            top,
            erosion,
            offset,
        }
    }
}

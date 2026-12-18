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
//! Cave and canyon masks from LowYSwampHutFinderBase 89df28b carver.c,
//! structure.c and sin_table.h. The mask is set before any replacement
//! check, and no later geometry depends on the replacement. This lets
//! the height scan evaluate replacements lazily, only in hut columns.

use mcrng::JavaRandom;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(super) fn chunk_random(seed: i64, cx: i32, cz: i32) -> JavaRandom {
    let mut r = JavaRandom::new(seed);
    let x = i64::from(cx).wrapping_mul(r.next_long());
    let z = i64::from(cz).wrapping_mul(r.next_long());
    JavaRandom::new(x ^ z ^ seed)
}

// First quadrant of LYSH_MC_SIN as little-endian f32 bits. Reflection
// reproduces the other three exactly, except for the nonzero entry at π.
fn lookup(angle: f32, offset: f64) -> f32 {
    const TABLE: &[u8; 16385 * 4] = include_bytes!("sin-quarter.bin");
    let i = ((f64::from(angle) * 10430.378350470453 + offset) as i64 & 65535) as usize;
    if i == 32768 {
        return f32::from_bits(0x250d3132);
    }
    let j = i & 32767;
    let start = j.min(32768 - j) * 4;
    let value = f32::from_le_bytes(TABLE[start..start + 4].try_into().unwrap());
    if i > 32768 { -value } else { value }
}

fn sin(a: f32) -> f32 {
    lookup(a, 0.0)
}

fn cos(a: f32) -> f32 {
    lookup(a, 16384.0)
}

fn draw(r: &mut JavaRandom) -> f32 {
    r.next(24) as f32 / 16777216.0
}

fn uniform(r: &mut JavaRandom, low: f32, high: f32) -> f32 {
    draw(r) * (high - low) + low
}

#[derive(Clone, Copy)]
struct Position {
    x: f64,
    y: f64,
    z: f64,
}

impl Position {
    fn start(r: &mut JavaRandom, cx: i32, cz: i32, low: i32, high: i32) -> Self {
        Self {
            x: (cx * 16 + r.next_int_bound(16)).into(),
            y: (low + r.next_int_bound(high - low + 1)).into(),
            z: (cz * 16 + r.next_int_bound(16)).into(),
        }
    }
}

#[derive(Clone, Copy)]
struct Cave {
    horizontal: f64,
    vertical: f64,
    floor: f64,
}

enum Shape<'a> {
    Cave(f64),
    Canyon(&'a [f32; 384]),
}

struct Path {
    pos: Position,
    yaw: f32,
    pitch: f32,
    thickness: f32,
    steps: i32,
}

pub(super) struct Mask {
    x: i32,
    z: i32,
    bits: Vec<u64>,
}

impl Mask {
    pub fn new(seed: i64, cx: i32, cz: i32) -> Self {
        let mut mask = Self {
            x: cx * 16,
            z: cz * 16,
            bits: vec![0; 384 * 4],
        };
        for ox in cx - 8..=cx + 8 {
            for oz in cz - 8..=cz + 8 {
                for (i, chance) in [0.15_f32, 0.07, 0.01].into_iter().enumerate() {
                    let mut r = chunk_random(seed.wrapping_add(i as i64), ox, oz);
                    if draw(&mut r) <= chance {
                        if i == 2 {
                            mask.canyon(&mut r, ox, oz);
                        } else {
                            mask.caves(&mut r, ox, oz, if i == 0 { 180 } else { 47 });
                        }
                    }
                }
            }
        }
        mask
    }

    fn index(x: i32, y: i32, z: i32) -> usize {
        (((y + 64) << 8) | ((z & 15) << 4) | (x & 15)) as usize
    }

    pub fn contains(&self, x: i32, y: i32, z: i32) -> bool {
        let i = Self::index(x, y, z);
        self.bits[i >> 6] & (1 << (i & 63)) != 0
    }

    fn ellipsoid(&mut self, p: Position, hr: f64, vr: f64, shape: Shape<'_>) {
        let reach = 16.0 + hr * 2.0;
        if (p.x - f64::from(self.x + 8)).abs() > reach
            || (p.z - f64::from(self.z + 8)).abs() > reach
        {
            return;
        }
        let span = |v: f64, min: i32| {
            ((v - hr).floor() as i32 - 1).max(min)..=((v + hr).floor() as i32).min(min + 15)
        };
        let bottom = ((p.y - vr).floor() as i32 - 1).max(-63);
        let top = ((p.y + vr).floor() as i32 + 1).min(312);
        for x in span(p.x, self.x) {
            let dx = (f64::from(x) + 0.5 - p.x) / hr;
            for z in span(p.z, self.z) {
                let dz = (f64::from(z) + 0.5 - p.z) / hr;
                let horizontal = dx * dx + dz * dz;
                if horizontal >= 1.0 {
                    continue;
                }
                for y in bottom + 1..=top {
                    let dy = (f64::from(y) - 0.5 - p.y) / vr;
                    let skip = match shape {
                        Shape::Cave(floor) => dy <= floor || dx * dx + dy * dy + dz * dz >= 1.0,
                        Shape::Canyon(width) => {
                            horizontal * f64::from(width[(y + 63) as usize]) + dy * dy / 6.0 >= 1.0
                        }
                    };
                    if !skip {
                        let idx = Self::index(x, y, z);
                        self.bits[idx >> 6] |= 1 << (idx & 63);
                    }
                }
            }
        }
    }

    fn caves(&mut self, r: &mut JavaRandom, cx: i32, cz: i32, high: i32) {
        let n = r.next_int_bound(15);
        let n = r.next_int_bound(n + 1);
        for _ in 0..r.next_int_bound(n + 1) {
            let pos = Position::start(r, cx, cz, -56, high);
            let cave = Cave {
                horizontal: uniform(r, 0.7, 1.4).into(),
                vertical: uniform(r, 0.8, 1.3).into(),
                floor: uniform(r, -1.0, -0.4).into(),
            };
            let mut tunnels = 1;
            if r.next_int_bound(4) == 0 {
                let scale = f64::from(uniform(r, 0.1, 0.9));
                let radius = 1.5 + f64::from(1.0 + draw(r) * 6.0);
                let room = Position {
                    x: pos.x + 1.0,
                    ..pos
                };
                self.ellipsoid(room, radius, radius * scale, Shape::Cave(cave.floor));
                tunnels += r.next_int_bound(4);
            }
            for _ in 0..tunnels {
                let yaw = draw(r) * TAU;
                let pitch = (draw(r) - 0.5) / 4.0;
                let mut thickness = draw(r) * 2.0 + draw(r);
                if r.next_int_bound(10) == 0 {
                    thickness *= draw(r) * draw(r) * 3.0 + 1.0;
                }
                let steps = 112 - r.next_int_bound(28);
                let path = Path {
                    pos,
                    yaw,
                    pitch,
                    thickness,
                    steps,
                };
                self.tunnel(r.next_long(), path, 0, cave);
            }
        }
    }

    fn tunnel(&mut self, seed: i64, path: Path, first: i32, cave: Cave) {
        let mut r = JavaRandom::new(seed);
        let branch = r.next_int_bound(path.steps / 2) + path.steps / 4;
        let wide = r.next_int_bound(6) == 0;
        let kind = Tunnel::Cave { cave, branch, wide };
        self.trace(&mut r, path, first, kind);
    }

    fn canyon(&mut self, r: &mut JavaRandom, cx: i32, cz: i32) {
        let pos = Position::start(r, cx, cz, 10, 67);
        let yaw = draw(r) * TAU;
        let pitch = uniform(r, -0.125, 0.125);
        let thickness = draw(r) * 4.0 + draw(r) * 2.0;
        let steps = (112.0 * uniform(r, 0.75, 1.0)) as i32;
        let path = Path {
            pos,
            yaw,
            pitch,
            thickness,
            steps,
        };
        let mut r = JavaRandom::new(r.next_long());
        let mut f = 1.0;
        let width = std::array::from_fn(|i| {
            if i == 0 || r.next_int_bound(3) == 0 {
                f = 1.0 + draw(&mut r) * draw(&mut r);
            }
            f * f
        });
        self.trace(&mut r, path, 0, Tunnel::Canyon(&width));
    }

    fn trace(&mut self, r: &mut JavaRandom, path: Path, first: i32, kind: Tunnel<'_>) {
        let Path {
            mut pos,
            mut yaw,
            mut pitch,
            thickness,
            steps,
        } = path;
        let (mut yaw_drift, mut pitch_drift) = (0.0_f32, 0.0_f32);
        let canyon = matches!(kind, Tunnel::Canyon(_));
        let wide = matches!(kind, Tunnel::Cave { wide: true, .. });
        for i in first..steps {
            let angle = i as f32 * PI / steps as f32;
            let radius = 1.5 + f64::from(sin(angle) * thickness);
            let (hr, vr, shape) = match kind {
                Tunnel::Cave { cave, .. } => (
                    radius * cave.horizontal,
                    radius * cave.vertical,
                    Shape::Cave(cave.floor),
                ),
                Tunnel::Canyon(width) => {
                    let factor = 1.0 - (0.5 - i as f32 / steps as f32).abs() * 2.0;
                    let hr = radius * f64::from(uniform(r, 0.75, 1.0));
                    let vr = f64::from(factor) * (radius * 3.0) * f64::from(uniform(r, 0.75, 1.0));
                    (hr, vr, Shape::Canyon(width))
                }
            };

            let cp = cos(pitch);
            pos.x += f64::from(cos(yaw) * cp);
            pos.y += f64::from(sin(pitch));
            pos.z += f64::from(sin(yaw) * cp);
            let drift = if canyon { 0.05 } else { 0.1 };
            pitch *= if wide { 0.92 } else { 0.7 };
            pitch += pitch_drift * drift;
            yaw += yaw_drift * drift;
            pitch_drift *= if canyon { 0.8 } else { 0.9 };
            yaw_drift *= if canyon { 0.5 } else { 0.75 };
            pitch_drift += (draw(r) - draw(r)) * draw(r) * 2.0;
            yaw_drift += (draw(r) - draw(r)) * draw(r) * 4.0;

            if let Tunnel::Cave { cave, branch, .. } = kind
                && i == branch
                && thickness > 1.0
            {
                for turn in [-FRAC_PI_2, FRAC_PI_2] {
                    let seed = r.next_long();
                    let child = Path {
                        pos,
                        yaw: yaw + turn,
                        pitch: pitch / 3.0,
                        thickness: draw(r) * 0.5 + 0.5,
                        steps,
                    };
                    self.tunnel(seed, child, i, cave);
                }
                return;
            }
            if r.next_int_bound(4) == 0 {
                continue;
            }
            let dx = pos.x - f64::from(self.x + 8);
            let dz = pos.z - f64::from(self.z + 8);
            let remaining = f64::from(steps - i);
            let reach = f64::from(thickness + 2.0 + 16.0);
            if dx * dx + dz * dz - remaining * remaining > reach * reach {
                return;
            }
            self.ellipsoid(pos, hr, vr, shape);
        }
    }
}

enum Tunnel<'a> {
    Cave { cave: Cave, branch: i32, wide: bool },
    Canyon(&'a [f32; 384]),
}

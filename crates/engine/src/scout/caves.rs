//! Known-seed, pre-carver air volume in normal Overworld terrain.

use super::Windows;
use lowy::{Block, Sampler, Terrain};
use serde::Serialize;
use std::collections::VecDeque;

#[cfg(test)]
mod tests;

#[derive(Serialize)]
pub struct Window {
    pub x: i32,
    pub z: i32,
    pub size: i32,
    pub y: [i32; 2],
    pub air: u32,
    /// Both water and lava.
    pub water: u32,
    pub pocket: Pocket,
    pub coarse: u32,
}

#[derive(Serialize)]
pub struct Pocket {
    pub blocks: u32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Inclusive bounds. An empty pocket uses the box origin for all points.
    pub min: [i32; 3],
    pub max: [i32; 3],
}

pub fn scan(windows: &Windows, sampler: &Sampler, y: [i32; 2]) -> Vec<Window> {
    let size = windows.size;
    let [a, b] = y;
    windows.scan(
        |x, z| coarse(&mut sampler.terrain(), x, z, size, y),
        || sampler.terrain(),
        |terrain, x, z, coarse| {
            let mut grid = AirGrid::new([x, a, z], size, b - a);
            let (air, water) = grid.tally(terrain);
            let window = Window {
                x,
                z,
                size,
                y,
                air,
                water,
                pocket: grid.largest(),
                coarse,
            };
            (air, window)
        },
    )
}

// Finish each chunk before moving on so the terrain cache stays hot.
fn coarse(terrain: &mut Terrain<'_>, x: i32, z: i32, size: i32, [a, b]: [i32; 2]) -> u32 {
    let mut air = 0;
    for cx in (x..x + size).step_by(16) {
        for cz in (z..z + size).step_by(16) {
            for bx in (cx..cx + 16).step_by(4) {
                for bz in (cz..cz + 16).step_by(4) {
                    for y in (a..b).step_by(4) {
                        air += u32::from(terrain.block(bx, y, bz) == Block::Air);
                    }
                }
            }
        }
    }
    air
}

/// A set bit means unvisited air. X varies fastest, then Z, then Y.
/// Clearing on discovery avoids a separate visited bitmap.
struct AirGrid {
    origin: [i32; 3],
    width: i32,
    height: i32,
    bits: Vec<u64>,
}

impl AirGrid {
    fn new(origin: [i32; 3], width: i32, height: i32) -> Self {
        let len = (width * width * height) as usize;
        Self {
            origin,
            width,
            height,
            bits: vec![0; len.div_ceil(64)],
        }
    }

    fn index(&self, [x, y, z]: [i32; 3]) -> usize {
        let [ox, oy, oz] = self.origin;
        (((y - oy) * self.width + z - oz) * self.width + x - ox) as usize
    }

    fn point(&self, i: usize) -> [i32; 3] {
        let [x, y, z] = self.origin;
        let w = self.width;
        let i = i as i32;
        [x + i % w, y + i / (w * w), z + i / w % w]
    }

    fn insert(&mut self, point: [i32; 3]) {
        let i = self.index(point);
        self.bits[i / 64] |= 1 << (i % 64);
    }

    fn contains(&self, i: usize) -> bool {
        self.bits[i / 64] & (1 << (i % 64)) != 0
    }

    fn tally(&mut self, terrain: &mut Terrain<'_>) -> (u32, u32) {
        let mut air = 0;
        let mut water = 0;
        let [ox, oy, oz] = self.origin;
        for cx in (ox..ox + self.width).step_by(16) {
            for cz in (oz..oz + self.width).step_by(16) {
                for y in oy..oy + self.height {
                    for z in cz..cz + 16 {
                        for x in cx..cx + 16 {
                            match terrain.block(x, y, z) {
                                Block::Air => {
                                    self.insert([x, y, z]);
                                    air += 1;
                                }
                                Block::Water | Block::Lava => water += 1,
                                Block::Solid => {}
                            }
                        }
                    }
                }
            }
        }
        (air, water)
    }

    fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let w = self.width as usize;
        let plane = w * w;
        let x = i % w;
        let z = i / w % w;
        [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then_some(i + 1),
            (z > 0).then(|| i - w),
            (z + 1 < w).then_some(i + w),
            (i >= plane).then(|| i - plane),
            (i + plane < plane * self.height as usize).then_some(i + plane),
        ]
        .into_iter()
        .flatten()
    }

    fn largest(&mut self) -> Pocket {
        let mut best = Pocket::empty(self.origin);
        let mut queue = VecDeque::new();
        for word in 0..self.bits.len() {
            while self.bits[word] != 0 {
                let start = word * 64 + self.bits[word].trailing_zeros() as usize;
                let pocket = self.fill(start, &mut queue);
                if pocket.blocks > best.blocks {
                    best = pocket;
                }
            }
        }
        best
    }

    fn fill(&mut self, start: usize, queue: &mut VecDeque<u32>) -> Pocket {
        let mut pocket = Pocket::empty(self.point(start));
        self.bits[start / 64] &= !(1 << (start % 64));
        queue.push_back(start as u32);
        while let Some(i) = queue.pop_front() {
            let pos = self.point(i as usize);
            pocket.blocks += 1;
            for (axis, coord) in pos.into_iter().enumerate() {
                pocket.min[axis] = pocket.min[axis].min(coord);
                pocket.max[axis] = pocket.max[axis].max(coord);
            }
            for j in self.neighbors(i as usize) {
                if self.contains(j) {
                    self.bits[j / 64] &= !(1 << (j % 64));
                    queue.push_back(j as u32);
                }
            }
        }
        pocket
    }
}

impl Pocket {
    fn empty([x, y, z]: [i32; 3]) -> Self {
        Self {
            blocks: 0,
            x,
            y,
            z,
            min: [x, y, z],
            max: [x, y, z],
        }
    }
}

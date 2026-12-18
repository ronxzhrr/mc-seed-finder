//! Known-seed surface calcite estimates before carving.

use super::Windows;
use biome::{Noise, Tree};
use lowy::{Block, Sampler, Terrain};
use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
pub struct Window {
    pub x: i32,
    pub z: i32,
    pub size: i32,
    pub columns: u32,
    pub stony_peaks: u32,
    pub coarse: u32,
}

pub fn scan(windows: &Windows, sampler: &Sampler, noise: &Noise, tree: Tree) -> Vec<Window> {
    let size = windows.size;
    let score = |terrain: &mut Terrain<'_>, x, z, step| {
        count(x, z, size, step, |bx, bz| {
            calcite_column(terrain, sampler, noise, tree, bx, bz)
        })
    };
    let hits = windows.scan(
        |x, z| score(&mut sampler.terrain(), x, z, 4),
        || sampler.terrain(),
        |terrain, x, z, coarse| {
            let columns = score(terrain, x, z, 1);
            (columns, (x, z, columns, coarse))
        },
    );

    // Only the reported windows need heights even where calcite noise failed.
    hits.into_par_iter()
        .map_init(
            || sampler.terrain(),
            |terrain, (x, z, columns, coarse)| {
                let stony_peaks = count(x, z, size, 1, |bx, bz| {
                    on_stony_peaks(terrain, noise, tree, bx, bz)
                });
                Window {
                    x,
                    z,
                    size,
                    columns,
                    stony_peaks,
                    coarse,
                }
            },
        )
        .collect()
}

// Unverified vanilla surface rule. The 2D noise test needs no terrain.
fn calcite_column(
    terrain: &mut Terrain<'_>,
    sampler: &Sampler,
    noise: &Noise,
    tree: Tree,
    x: i32,
    z: i32,
) -> bool {
    sampler.noise("calcite", x as f64, 0.0, z as f64).abs() <= 0.0125
        && on_stony_peaks(terrain, noise, tree, x, z)
}

fn on_stony_peaks(terrain: &mut Terrain<'_>, noise: &Noise, tree: Tree, x: i32, z: i32) -> bool {
    // LowY gives the first free Y above solid or fluid. Find the top solid.
    let top = terrain.height_pre_carver(x, z);
    let Some(h) = (-64..top)
        .rev()
        .find(|&y| terrain.block(x, y, z) == Block::Solid)
    else {
        return false;
    };
    tree.biome(&noise.climate(x >> 2, h >> 2, z >> 2)).name() == "stony_peaks"
}

// Finish one chunk at a time to reuse LowY's terrain cache.
fn count(x: i32, z: i32, size: i32, step: usize, mut matches: impl FnMut(i32, i32) -> bool) -> u32 {
    let mut total = 0;
    for cx in (x..x + size).step_by(16) {
        for cz in (z..z + size).step_by(16) {
            for bx in (cx..cx + 16).step_by(step) {
                for bz in (cz..cz + 16).step_by(step) {
                    total += u32::from(matches(bx, bz));
                }
            }
        }
    }
    total
}

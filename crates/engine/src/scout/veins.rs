//! Known-seed large veins. Only ore blocks contribute to either score.

use super::Windows;
use lowy::Sampler;
use lowy::veins::{Counts, Ore, VeinBlock, Veins};

pub struct Window {
    pub x: i32,
    pub z: i32,
    pub coarse: u32,
    pub counts: Counts,
}

pub fn scan(windows: &Windows, sampler: &Sampler, ore: Ore) -> Vec<Window> {
    let veins = Veins::new(sampler);
    let size = windows.size;
    windows.scan(
        |x, z| coarse(&veins, x, z, size, ore),
        || (),
        |_, x, z, coarse| {
            let counts = veins.exact_window(x, z, size, ore);
            (
                counts.ore(),
                Window {
                    x,
                    z,
                    coarse,
                    counts,
                },
            )
        },
    )
}

// Sample from the minimum of each axis and ore band, without terrain.
fn coarse(veins: &Veins<'_>, x: i32, z: i32, size: i32, ore: Ore) -> u32 {
    let mut count = 0;
    for bx in (x..x + size).step_by(4) {
        for bz in (z..z + size).step_by(4) {
            for range in ore.ranges() {
                for y in range.clone().step_by(4) {
                    if matches!(
                        veins.vein_block(bx, y, bz),
                        VeinBlock::Iron | VeinBlock::Copper
                    ) {
                        count += 1;
                    }
                }
            }
        }
    }
    count
}

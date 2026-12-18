//! Whole quart cells below the pre-carver surface, for one known seed.

use super::Windows;
use biome::{Biome, Noise, Tree};
use lowy::Sampler;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

pub struct Window {
    pub x: i32,
    pub z: i32,
    pub cells: u32,
    pub per_biome: BTreeMap<&'static str, u32>,
}

struct World<'a> {
    version: &'a str,
    tree: Tree,
    noise: Noise,
    sampler: &'a Sampler,
}

impl<'a> World<'a> {
    fn new(seed: i64, version: &'a str, sampler: &'a Sampler) -> Result<Self, String> {
        let tree = Tree::for_version(version)
            .ok_or("scout biomes --version must be a supported Java 1.21.x release")?;
        Ok(Self {
            version,
            tree,
            noise: Noise::new(seed),
            sampler,
        })
    }

    fn ids(&self, names: &[String]) -> Result<Vec<Biome>, String> {
        if names.is_empty() || names.iter().any(String::is_empty) {
            return Err("scout biomes --biomes must be a nonempty list of biome names".into());
        }
        crate::biome_ids(
            &spec::Biomes::List(names.to_vec()),
            &[],
            self.tree,
            self.version,
        )
    }

    fn tally(&self, x: i32, z: i32, size: i32, [a, b]: [i32; 2]) -> [u32; 256] {
        let mut counts = [0; 256];
        // Round the lower edge up and the exclusive upper edge down, even below Y=0.
        let first = (a + 3).div_euclid(4);
        if first >= b.div_euclid(4) {
            return counts;
        }
        let mut terrain = self.sampler.terrain();
        // Finish each chunk before moving on to retain LowY's cached columns.
        for cx in (x..x + size).step_by(16) {
            for cz in (z..z + size).step_by(16) {
                for i in cx / 4..cx / 4 + 4 {
                    for j in cz / 4..cz / 4 + 4 {
                        let h = terrain.height_pre_carver(4 * i + 2, 4 * j + 2);
                        for k in first..b.min(h).div_euclid(4) {
                            let id = self.tree.biome(&self.noise.climate(i, k, j));
                            counts[usize::from(id.0)] += 1;
                        }
                    }
                }
            }
        }
        counts
    }
}

pub fn scan(
    windows: &Windows,
    sampler: &Sampler,
    seed: i64,
    version: &str,
    names: &[String],
    y: [i32; 2],
) -> Result<Vec<Window>, String> {
    let world = World::new(seed, version, sampler)?;
    let ids = world.ids(names)?;
    Ok(rank(windows, &ids, |x, z| {
        world.tally(x, z, windows.size, y)
    }))
}

fn rank(
    windows: &Windows,
    ids: &[Biome],
    tally: impl Fn(i32, i32) -> [u32; 256] + Sync,
) -> Vec<Window> {
    // The shortlist score is already exact; the 3N finalists recount once for
    // the per-biome breakdown.
    let pick = |counts: [u32; 256]| ids.iter().map(move |id| counts[usize::from(id.0)]);
    windows.scan(
        |x, z| pick(tally(x, z)).sum(),
        || (),
        |_, x, z, cells| {
            let per_biome = ids
                .iter()
                .map(|id| id.name())
                .zip(pick(tally(x, z)))
                .collect();
            (
                cells,
                Window {
                    x,
                    z,
                    cells,
                    per_biome,
                },
            )
        },
    )
}

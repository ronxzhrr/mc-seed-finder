//! Ocean monument placement, quad geometry and biome viability.
use crate::cluster;
use biome::{Biome, Noise, Tree};
use mcrng::MONUMENT;
use rayon::prelude::*;

mod bases;
pub use bases::quad_bases;

pub(crate) const REGION_BLOCKS: i32 = MONUMENT.spacing * 16;
const MAX_RADIUS: i32 = 160;
// A three-point circle with a non-integer center can round one ulp
// past an exact limit. Keep such ties in both scans and tiers.
const TIE: f64 = 1e-9;

/// Block center of the candidate monument chunk in region (rx, rz).
pub fn monument(seed: i64, rx: i32, rz: i32) -> [i32; 2] {
    let (x, z) = MONUMENT.chunk_in_region(seed, rx, rz);
    [x, z].map(|chunk| chunk.wrapping_mul(16).wrapping_add(8))
}

// Java 1.18+ rules from cubiomes finders.c (MIT, Copyright (c) 2020 Cubitect).
fn is_deep_ocean(biome: Biome) -> bool {
    // Deep ocean and its warm, lukewarm, cold and frozen variants.
    matches!(biome.0, 24 | 47..=50)
}

fn area_viable(noise: &Noise, tree: Tree, center: [i32; 2]) -> bool {
    const RADIUS: i32 = 29;
    const QY: i32 = (63 - RADIUS) >> 2;
    let [[x1, x2], [z1, z2]] = center.map(|v| {
        // Widen before adding the radius, then floor to quart coordinates.
        [-RADIUS, RADIUS].map(|offset| ((i64::from(v) + i64::from(offset)) >> 2) as i32)
    });
    let water = |qx, qz| {
        let biome = tree.biome(&noise.climate(qx, QY, qz));
        // Deep oceans, other oceans and both river variants.
        is_deep_ocean(biome) || matches!(biome.0, 0 | 7 | 10 | 11 | 44..=46)
    };
    // Corners first, as in cubiomes: far apart, so land shows up early.
    [[x1, z1], [x2, z1], [x1, z2], [x2, z2]]
        .iter()
        .all(|&[qx, qz]| water(qx, qz))
        && (z1..=z2).all(|qz| (x1..=x2).all(|qx| water(qx, qz)))
}

/// Checks the deep ocean center and surrounding water at a [`monument`] block center.
pub fn viable(noise: &Noise, tree: Tree, center: [i32; 2]) -> bool {
    let [x, z] = center;
    is_deep_ocean(tree.biome(&noise.climate(x >> 2, 36 >> 2, z >> 2)))
        && area_viable(noise, tree, center)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    L3,
    L2,
}

pub fn tier(radius: f64) -> Option<Tier> {
    if radius <= 128.0 + TIE {
        Some(Tier::L3)
    } else if radius <= f64::from(MAX_RADIUS) + TIE {
        Some(Tier::L2)
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    /// Region with the smallest x and z in this 2×2 window.
    pub window: [i32; 2],
    /// Block centers in row order, increasing x first, then z.
    pub centers: [[i32; 2]; 4],
    pub radius: f64,
    pub tier: Tier,
}

fn too_far(a: [i32; 2], b: [i32; 2]) -> bool {
    // Adjacent regions span at most 1024 blocks per axis.
    let dx = a[0] - b[0];
    let dz = a[1] - b[1];
    dx * dx + dz * dz > (2 * MAX_RADIUS).pow(2)
}

fn quad_at(seed: i64, x: i32, z: i32) -> Option<Quad> {
    // Most windows fail the first diagonal before we need the other two centers.
    let a = monument(seed, x, z);
    let d = monument(seed, x + 1, z + 1);
    if too_far(a, d) {
        return None;
    }
    let b = monument(seed, x + 1, z);
    let c = monument(seed, x, z + 1);
    if too_far(b, c) {
        return None;
    }
    let centers = [a, b, c, d];
    let radius = cluster::smallest_circle(&centers, 4).radius;
    Some(Quad {
        window: [x, z],
        centers,
        radius,
        tier: tier(radius)?,
    })
}

/// Tiered windows whose four regions intersect the inclusive square
/// [-radius, radius] on both axes, sorted by circle radius then window.
pub fn quads_in(seed: i64, radius: i32) -> Vec<Quad> {
    if radius <= 0 {
        return Vec::new();
    }
    let lo = (-radius).div_euclid(REGION_BLOCKS);
    let hi = radius.div_euclid(REGION_BLOCKS);
    // Region hi can only be the second region on its axis.
    let mut quads: Vec<_> = (lo..hi)
        .into_par_iter()
        .flat_map_iter(|z| (lo..hi).filter_map(move |x| quad_at(seed, x, z)))
        .collect();
    quads.sort_unstable_by(|a, b| {
        a.radius
            .total_cmp(&b.radius)
            .then_with(|| a.window.cmp(&b.window))
    });
    quads
}

/// Keeps [`quads_in`] order and requires all four centers to pass the biome
/// checks for the full world seed and the selected version's biome tree.
pub fn viable_quads_in(seed: i64, radius: i32, tree: Tree) -> Vec<Quad> {
    let mut quads = quads_in(seed, radius);
    if !quads.is_empty() {
        let noise = Noise::new(seed);
        quads.retain(|q| q.centers.iter().all(|&p| viable(&noise, tree, p)));
    }
    quads
}

pub(super) struct Cluster {
    pub area: spec::Area,
    pub radius: i32,
    pub min_tier: u8,
    pub tree: Option<Tree>,
}

impl crate::Condition for Cluster {
    fn find(&self, ctx: &crate::SeedCtx, limit: crate::Limit) -> Vec<crate::Match> {
        let regions = crate::touched_regions(self.area, REGION_BLOCKS);
        let max_radius = f64::from(self.radius) + TIE;
        crate::windows(regions, 2)
            .take_while(|_| !ctx.cancelled())
            .filter_map(|[x, z]| {
                let quad = quad_at(ctx.seed, x, z)?;
                let tier = match quad.tier {
                    Tier::L3 => 3,
                    Tier::L2 => 2,
                };
                if tier < self.min_tier
                    || quad.radius > max_radius
                    || !quad.centers.iter().all(|&p| crate::inside(self.area, p))
                {
                    return None;
                }
                if let Some(tree) = self.tree
                    && !quad.centers.iter().all(|&p| viable(ctx.noise(), tree, p))
                {
                    return None;
                }
                Some(crate::Match::Monument {
                    center: cluster::smallest_circle(&quad.centers, 4).center,
                    members: quad.centers.to_vec(),
                    radius: quad.radius,
                    tier,
                    viable: self.tree.map(|_| true),
                    subset: None,
                })
            })
            .take(limit.max_matches())
            .collect()
    }

    fn placement_only(&self) -> bool {
        self.tree.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cluster::smallest_circle, quad::move_to};

    const BASE: i64 = 139_354_573_855_024;
    const CENTERS: [[i32; 2]; 4] = [[360, 392], [600, 296], [408, 552], [600, 536]];

    fn points(seed: i64, x: i32, z: i32) -> [[i32; 2]; 4] {
        [[x, z], [x + 1, z], [x, z + 1], [x + 1, z + 1]].map(|[rx, rz]| monument(seed, rx, rz))
    }

    fn oracle_rows() -> impl Iterator<Item = [&'static str; 8]> {
        include_str!("../../../tests/fixtures/monument/viability.tsv")
            .lines()
            .skip(1)
            .map(|line| line.split('\t').collect::<Vec<_>>().try_into().unwrap())
    }

    #[test]
    fn monument_viability_matches_oracle() {
        let tree = Tree::for_version("1.21.1").unwrap();
        let mut worlds = std::collections::HashMap::new();
        let (mut rows, mut deep, mut accepted) = (0, 0, 0);
        for [seed, rx, rz, x, z, center, is_deep, expected] in oracle_rows() {
            let seed = seed.parse().unwrap();
            let [rx, rz, x, z] = [rx, rz, x, z].map(|v| v.parse().unwrap());
            let noise = worlds.entry(seed).or_insert_with(|| Noise::new(seed));
            let at = format!("seed {seed} region ({rx}, {rz})");
            assert_eq!(monument(seed, rx, rz), [x, z], "{at}");
            let biome = tree.biome(&noise.climate(x >> 2, 9, z >> 2));
            assert_eq!(biome, Biome(center.parse().unwrap()), "{at}");
            assert_eq!(is_deep_ocean(biome), is_deep == "1", "{at}");
            let actual = viable(noise, tree, [x, z]);
            assert_eq!(actual, expected == "1", "{at}");
            rows += 1;
            deep += usize::from(is_deep == "1");
            accepted += usize::from(actual);
        }
        // 3,762 - 3,718 = 44 deep centers fail on the surrounding area alone.
        assert_eq!((worlds.len(), rows, deep, accepted), (70, 8996, 3762, 3718));
    }

    #[test]
    fn viable_quads_use_upper_seed_bits() {
        let tree = Tree::for_version("1.21.1").unwrap();
        let sister = BASE | (141_i64 << 48);
        let noise = Noise::new(sister);
        assert!(CENTERS.iter().all(|&p| viable(&noise, tree, p)));
        let placements = quads_in(BASE, 512);
        assert_eq!(placements.len(), 1);
        assert_eq!(placements[0].centers, CENTERS);
        assert_eq!(quads_in(sister, 512), placements);
        assert!(viable_quads_in(BASE, 512, tree).is_empty());
        assert_eq!(viable_quads_in(sister, 512, tree), placements);
    }

    #[test]
    fn monument_block_centers() {
        assert_eq!(monument(0, 0, 0), [344, 296]);
        assert_eq!(monument(0, -1, -1), [-472, -312]);
        assert_eq!(monument(0, 5, -3), [2648, -1368]);
        assert_eq!(monument(123456789, 0, 0), [264, 344]);
        assert_eq!(monument(-4172144997902289642, 2, 7), [1160, 3800]);
        assert_eq!(monument(140737488355328, -2, 5), [-920, 2824]);
    }

    #[test]
    fn monument_window_radii() {
        let centers = points(BASE, 0, 0);
        assert_eq!(centers, CENTERS);
        let radius = smallest_circle(&centers, 4).radius;
        assert_eq!(radius, 160.0);
        assert_eq!(tier(radius), Some(Tier::L2));

        let centers = points(256_475_931_922_495, 0, 0);
        assert_eq!(centers, [[360, 392], [536, 376], [312, 616], [584, 600]]);
        let radius = smallest_circle(&centers, 4).radius;
        assert_eq!(format!("{radius:.6}"), "166.069517");
        assert_eq!(tier(radius), None);
    }

    #[test]
    fn quads_just_outside_tier_three_round_to_128() {
        // Both synthetic quads fit a circle of radius 128.004, but not 128.
        for centers in [
            [[312, 392], [520, 344], [376, 552], [520, 520]],
            [[312, 424], [568, 424], [424, 552], [520, 520]],
        ] {
            let radius = smallest_circle(&centers, 4).radius;
            assert!(radius > 128.0 && radius <= 128.004);
            assert_eq!((radius * 100.0).round(), 12_800.0);
            assert_eq!(tier(radius), Some(Tier::L2));
        }
    }

    #[test]
    fn monument_tier_limits() {
        assert_eq!(tier(128.0), Some(Tier::L3));
        assert_eq!(tier(128.0001), Some(Tier::L2));
        assert_eq!(tier(160.0), Some(Tier::L2));
        assert_eq!(tier(160.0001), None);
    }

    #[test]
    fn monument_translated_quad() {
        let moved = move_to(BASE, 100, -37);
        let quads = quads_in(moved, 60_000);
        let quad = quads.iter().find(|q| q.window == [100, -37]).unwrap();
        assert_eq!(
            quad.centers,
            CENTERS.map(|[x, z]| [x + 100 * 512, z - 37 * 512])
        );
        assert!((quad.radius - 160.0).abs() < 1e-9);
        assert_eq!(quad.tier, Tier::L2);
    }

    #[test]
    fn monument_regions_need_only_touch_the_square() {
        // Region 1 starts at 512, region -2 ends at -513.
        for (x, edge) in [(0, 512), (-2, 513)] {
            let seed = move_to(BASE, x, -1);
            let found = |r| quads_in(seed, r).iter().any(|q| q.window == [x, -1]);
            assert!(!found(edge - 1));
            assert!(found(edge));
        }
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "4096 monument scans, run in release")]
    fn monument_quads_match_brute_force() {
        // Invert xorshift for the first seed so the brute loop includes a hit
        // at the outer corner, even though almost every scan returns none.
        let mut state = 0x1eda_5076_9a71_60e7_u64;
        let mut total = 0;
        for i in 0..4096 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let seed = state as i64;
            let quads = quads_in(seed, 100_000);
            total += quads.len();
            for quad in &quads {
                let [x, z] = quad.window;
                assert!((-196..195).contains(&x) && (-196..195).contains(&z));
                assert_eq!(quad.centers, points(seed, x, z));
                assert!(quad.radius <= 160.0);
                assert_eq!(quad.radius, smallest_circle(&quad.centers, 4).radius);
                assert_eq!(Some(quad.tier), tier(quad.radius));
            }
            assert!(quads.windows(2).all(|pair| {
                (pair[0].radius, pair[0].window) < (pair[1].radius, pair[1].window)
            }));
            if i < 8 {
                // [-100000, 100000] touches regions -196 through 195.
                let mut expected = Vec::new();
                for x in -196..195 {
                    for z in -196..195 {
                        if smallest_circle(&points(seed, x, z), 4).radius <= 160.0 {
                            expected.push([x, z]);
                        }
                    }
                }
                if i == 0 {
                    assert!(expected.contains(&[-196, 194]));
                }
                let mut actual: Vec<_> = quads.iter().map(|q| q.window).collect();
                actual.sort_unstable();
                assert_eq!(actual, expected, "seed {seed}");
            }
        }
        assert!(total > 1);
    }

    #[test]
    #[ignore = "release timing, run with --ignored --nocapture"]
    fn monument_timing() {
        let start = std::time::Instant::now();
        let quads = quads_in(0, 3_000_000);
        println!(
            "{} quads in {:?} on {} threads",
            quads.len(),
            start.elapsed(),
            rayon::current_num_threads()
        );
        assert!(
            quads.windows(2).all(|pair| {
                (pair[0].radius, pair[0].window) < (pair[1].radius, pair[1].window)
            })
        );
    }
}

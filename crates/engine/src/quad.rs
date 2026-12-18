//! Placement-only quad swamp huts in the 2×2 window starting at region (0, 0).
use crate::{cluster, hut};
use mcrng::{JavaRandom, SWAMP_HUT};
use rayon::prelude::*;
use std::ops::Range;

pub(crate) const X_STEP: i64 = 341_873_128_712;
pub(crate) const Z_STEP: i64 = 132_897_987_541;
pub(crate) const MASK: i64 = (1 << 48) - 1;
const LOW_COUNT: u32 = 1 << 20;

/// Translate a base structure seed to a window starting at (dx, dz).
pub fn move_to(seed: i64, dx: impl Into<i64>, dz: impl Into<i64>) -> i64 {
    seed.wrapping_sub(dx.into().wrapping_mul(X_STEP))
        .wrapping_sub(dz.into().wrapping_mul(Z_STEP))
        & MASK
}

/// Minimum enclosing radius in blocks of the four hut origins at window (0, 0).
pub fn hut_radius(seed: i64) -> f64 {
    let points = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[x, z]| hut(seed, x, z));
    cluster::smallest_circle(&points, 4).radius
}

fn fits(radius: f64, point: impl Fn(i32, i32) -> [i32; 2]) -> bool {
    // Neither diagonal can exceed the diameter. Keep Cluster's point order
    // and inclusive radius comparison for all remaining candidates.
    let too_far = |a: [i32; 2], b: [i32; 2]| {
        let dx = a[0] - b[0];
        let dz = a[1] - b[1];
        f64::from(dx * dx + dz * dz).sqrt() > 2.0 * radius
    };
    let a = point(0, 0);
    let d = point(1, 1);
    if too_far(a, d) {
        return false;
    }
    let b = point(1, 0);
    let c = point(0, 1);
    !too_far(b, c) && cluster::smallest_circle(&[a, b, c, d], 4).radius <= radius
}

/// Low 20 bits that can fit if neither raw draw needs a retry.
/// Each residue modulo 8 has three possible offsets, eight chunks apart.
pub fn low20_table(radius: f64) -> Vec<u32> {
    // The innermost choices lie in [16,23] and [32,39] on each axis.
    // They are nearest to any center in [19,36]^2, which includes all
    // feasible centers for radii up to 13 chunks (208 blocks).
    //
    // Even for larger limits an optimal center lies there. Inward choices
    // give radius <= 11.5*sqrt(2) < 17 chunks. Take a radius-minimizing
    // choice of offsets; its nearest-offset copy has the same smallest
    // circle, so argue about that copy. If x < 19, the right huts
    // are >13 away horizontally, so z must be in [19,36]. Choose each
    // nearest offset. Left huts are then <=4 away horizontally. Any left
    // boundary hut is >12 away vertically, so both cannot be on the
    // boundary (vertical span <=23). A single such hut cannot balance the
    // right huts: to reach the center it needs weight >=13/17, too much
    // to balance vertically. This contradicts the center lying in the
    // convex hull of its boundary points. The other sides are symmetric.
    (0..LOW_COUNT)
        .into_par_iter()
        .filter(|&lo| {
            // The margin keeps quads whose circle ties `radius` but rounds
            // one ulp higher here; `exact` still applies the plain limit.
            fits(radius + 1e-9, |x, z| {
                let seed =
                    i64::from(lo) + SWAMP_HUT.salt + i64::from(x) * X_STEP + i64::from(z) * Z_STEP;
                let mut rng = JavaRandom::new(seed);
                // Raw bits 17..19 depend only on the low 20 seed bits.
                let mut inward = |region| (16 + 16 * region + (rng.next(31) & 7)) * 16;
                [inward(x), inward(z)]
            })
        })
        .collect()
}

fn exact(seed: i64, radius: f64) -> bool {
    fits(radius, |x, z| hut(seed, x, z))
}

// The first rejection must be on draw one or two. The final eight 31-bit
// values are rejected, so there are just 8 * 2^17 possible post-draw states.
// Undo one or two LCG steps and Java's seed scramble to recover every seed
// that might bypass the table, even if the retry itself also rejects.
fn rejected_hits(radius: f64, hi: Range<u32>, table: &[u32]) -> Vec<i64> {
    const MULTIPLIER: i64 = 0x5DEECE66D;
    const INVERSE: i64 = 246_154_705_703_781;
    const _: () = assert!(MULTIPLIER.wrapping_mul(INVERSE) & MASK == 1);
    let mut hits: Vec<_> = (0..LOW_COUNT)
        .into_par_iter()
        .fold(Vec::new, |mut hits, i| {
            let mut state = MASK - i64::from(i);
            for _ in 0..2 {
                state = (state - 11).wrapping_mul(INVERSE) & MASK;
                let base = (state ^ MULTIPLIER) - SWAMP_HUT.salt;
                for offset in [0, X_STEP, Z_STEP, X_STEP + Z_STEP] {
                    let seed = (base - offset) & MASK;
                    if hi.contains(&((seed >> 20) as u32)) && exact(seed, radius) {
                        let lo = (seed as u32) & (LOW_COUNT - 1);
                        if table.binary_search(&lo).is_err() {
                            hits.push(seed);
                        }
                    }
                }
            }
            hits
        })
        .flatten()
        .collect();
    // The same seed can have multiple rejected draws.
    hits.sort_unstable();
    hits.dedup();
    hits
}

/// Emit each matching 48-bit structure seed once, for the given high 28 bits.
/// The callback runs on the caller's thread. Output order is unspecified.
pub fn quad_bases(radius: f64, hi: Range<u32>, mut out: impl FnMut(i64)) {
    assert!(hi.end <= 1 << 28);
    if hi.is_empty() {
        return;
    }
    let table = low20_table(radius);
    if table.len() < LOW_COUNT as usize {
        rejected_hits(radius, hi.clone(), &table)
            .into_iter()
            .for_each(&mut out);
    }
    if table.is_empty() {
        return;
    }
    // Bound buffered results even for radii where almost every seed fits.
    let batch = LOW_COUNT / table.len() as u32;
    for start in hi.clone().step_by(batch as usize) {
        let end = hi.end.min(start + batch);
        let hits: Vec<_> = (start..end)
            .into_par_iter()
            .flat_map_iter(|high| {
                let prefix = i64::from(high) << 20;
                table.iter().map(move |&lo| prefix | i64::from(lo))
            })
            .filter(|&seed| exact(seed, radius))
            .collect();
        hits.into_iter().for_each(&mut out);
    }
}

#[cfg(test)]
mod tests {
    use super::{hut_radius, low20_table, move_to, quad_bases};
    use crate::hut;
    use mcrng::{JavaRandom, SWAMP_HUT};

    #[test]
    #[ignore = "release timing, run with --include-ignored --nocapture"]
    fn quad_timings() {
        use std::time::Instant;
        for (radius, expected) in [(128.0, 136), (116.0, 6)] {
            let start = Instant::now();
            let table = low20_table(radius);
            println!(
                "radius {radius}: {} lows in {:?}",
                table.len(),
                start.elapsed()
            );
            assert_eq!(table.len(), expected);
            assert!(table.windows(2).all(|pair| pair[0] < pair[1]));
        }
        let start = Instant::now();
        let mut hits = Vec::new();
        quad_bases(128.0, 0..1 << 16, |seed| hits.push(seed));
        println!(
            "{} hits in {:?} on {} threads",
            hits.len(),
            start.elapsed(),
            rayon::current_num_threads()
        );
        assert!(hits.iter().all(|&s| hut_radius(s) <= 128.0));
        hits.sort_unstable();
        assert!(hits.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    #[cfg_attr(
        debug_assertions,
        ignore = "16 million minimum circles, run in release"
    )]
    fn quad_bases_match_brute_force() {
        // 240 blocks reaches the 208..260 range of the table proof and
        // yields enough quads that an over-eager table would show up.
        let expected: Vec<_> = (0..1 << 24)
            .filter(|&seed| hut_radius(seed) <= 240.0)
            .collect();
        assert!(!expected.is_empty());
        let mut actual = Vec::new();
        quad_bases(240.0, 0..16, |seed| actual.push(seed));
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }

    #[test]
    fn known_quad_in_a_nonzero_range() {
        // All four origins fit around chunk (27.5, 27.5).
        let seed = 2_820_688_292;
        let hi = (seed >> 20) as u32;
        let mut hits = Vec::new();
        quad_bases(128.0, hi..hi + 1, |s| hits.push(s));
        assert!(hits.contains(&seed));
        assert!(hits.iter().all(|&s| s >> 20 == i64::from(hi)));
    }

    #[test]
    fn move_to_preserves_huts() {
        let mut random = JavaRandom::new(917);
        for _ in 0..10_000 {
            let seed = random.next_long();
            let dx = random.next_int_bound(200_001) - 100_000;
            let dz = random.next_int_bound(200_001) - 100_000;
            let moved = move_to(seed, dx, dz);
            assert!((0..1 << 48).contains(&moved));
            for [rx, rz] in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                let [x, z] = hut(seed, rx, rz);
                assert_eq!(hut(moved, rx + dx, rz + dz), [x + dx * 512, z + dz * 512]);
            }
        }
    }

    #[test]
    fn rejected_draw_uses_full_check() {
        // Invert the first draw from state 2^48 - 972215. Retrying gives
        // (20,23) instead of the optimistic low-bit placement (16,20).
        let seed = 183_045_982_490_023;
        let mut rng = JavaRandom::new(seed + SWAMP_HUT.salt);
        assert!(rng.next(31) > i32::MAX - 8);
        assert_eq!(SWAMP_HUT.chunk_in_region(seed, 0, 0), (20, 23));
        check_recovered(seed, 176.0);

        // Invert the second draw from state 2^48 - 285791 at (1,1).
        let seed = 36_361_749_200_721;
        let mut rng = JavaRandom::new(seed + SWAMP_HUT.salt + super::X_STEP + super::Z_STEP);
        assert!(rng.next(31) <= i32::MAX - 8);
        assert!(rng.next(31) > i32::MAX - 8);
        assert_eq!(SWAMP_HUT.chunk_in_region(seed, 1, 1), (38, 33));
        check_recovered(seed, 200.0);
    }

    fn check_recovered(seed: i64, upper_bound: f64) {
        let radius = hut_radius(seed);
        assert!(radius < upper_bound);
        let lo = (seed & ((1 << 20) - 1)) as u32;
        assert!(!low20_table(radius).contains(&lo));
        let hi = (seed >> 20) as u32;
        let mut matches = Vec::new();
        quad_bases(radius, hi..hi + 1, |s| matches.push(s));
        assert_eq!(matches.iter().filter(|&&s| s == seed).count(), 1);
        assert!(
            matches
                .iter()
                .all(|&s| s >> 20 == i64::from(hi) && hut_radius(s) <= radius)
        );
    }
}

//! Slime chunk coverage on the eight-block AFK grid.

use mcrng::JavaRandom;
use std::cmp::Reverse;
use std::sync::atomic::{AtomicBool, Ordering};

/// Java evaluates both x terms and the z square as signed ints before widening.
#[inline]
pub fn is_slime_chunk(seed: i64, cx: i32, cz: i32) -> bool {
    let mixed = seed
        .wrapping_add(i64::from(cx.wrapping_mul(cx).wrapping_mul(0x4c1906)))
        .wrapping_add(i64::from(cx.wrapping_mul(0x5ac0db)))
        .wrapping_add(i64::from(cz.wrapping_mul(cz)) * 0x4307a7)
        .wrapping_add(i64::from(cz.wrapping_mul(0x5f24f)));
    JavaRandom::new(mixed ^ 0x3ad8025f).next_int_bound(10) == 0
}

/// The four AFK points in one chunk all fit in the same 17×17 chunk window.
/// Each span is a half-open range of columns in one row of that window.
const SIDE: usize = 17;
struct Disc {
    dx: i32,
    dz: i32,
    spans: [(usize, usize); SIDE],
}

impl Disc {
    fn new(dx: i32, dz: i32) -> Self {
        let spans = std::array::from_fn(|row| {
            let z = 16 * (row as i32 - 8) + 8 - dz;
            let width2 = 128_i32.pow(2) - z * z;
            if width2 < 0 {
                return (0, 0);
            }
            let half = width2.isqrt();
            // Column i has centre 16*i - 120, inclusive at both disc edges.
            let lo = (120 + dx - half + 15) / 16;
            let hi = (120 + dx + half) / 16 + 1;
            (lo as usize, hi as usize)
        });
        Self { dx, dz, spans }
    }
}

/// Maximise coverage, then minimise squared distance, x and z in that order.
/// As in a validated spec, the search disc must fit in i32 block coordinates
/// and contain at least one point with both coordinates divisible by eight.
pub fn best_cluster(seed: i64, center: [i32; 2], radius: u32) -> (i32, i32, u32) {
    scan(seed, center, radius, None, &super::NEVER_CANCEL)
        .expect("slime_cluster: no AFK point in search disc")
}

// For a pass/fail query the first point reaching the threshold suffices.
fn scan(
    seed: i64,
    [cx, cz]: [i32; 2],
    radius: u32,
    threshold: Option<u32>,
    cancel: &AtomicBool,
) -> Option<(i32, i32, u32)> {
    let discs = [(0, 0), (8, 0), (0, 8), (8, 8)].map(|(x, z)| Disc::new(x, z));
    let r = radius as i32;
    let r2 = u64::from(radius).pow(2);
    let mut best = None;
    let mut required = threshold.unwrap_or(0);

    // Scan narrow strips to bound memory even for large search radii. Each
    // prefix fits in u16 even summed over all 17 rows (at most 17 * 528).
    const STRIP: usize = 512;
    let left = (cx - r).div_euclid(16);
    let right = (cx + r).div_euclid(16);
    for first in (left..=right).step_by(STRIP) {
        let last = right.min(first + STRIP as i32 - 1);
        let width = (last - first + 1) as usize;
        let near_x = cx.clamp(first * 16, last * 16 + 8);
        let dx2 = u64::from(cx.abs_diff(near_x)).pow(2);
        if dx2 > r2 {
            continue;
        }
        let reach = (r2 - dx2).isqrt() as i32;
        let top = (cz - reach).div_euclid(16);
        let bottom = (cz + reach).div_euclid(16);
        let mut rows: [Vec<u16>; SIDE] = std::array::from_fn(|_| vec![0; width + SIDE]);
        let mut total = vec![0u16; width + SIDE];
        for j in top - 8..=bottom + 8 {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            rows.rotate_left(1);
            let mut count = 0;
            for (i, (old, sum)) in rows[SIDE - 1]
                .iter_mut()
                .zip(&mut total)
                .enumerate()
                .skip(1)
            {
                count += u16::from(is_slime_chunk(seed, first - 8 + i as i32 - 1, j));
                *sum = *sum - *old + count;
                *old = count;
            }
            if j < top + 8 {
                continue;
            }
            for i in 0..width {
                // The whole square is an upper bound for all four discs.
                // Keep equality because a closer point can win a tie.
                if u32::from(total[i + SIDE] - total[i]) < required {
                    continue;
                }
                for disc in &discs {
                    let x = (first + i as i32) * 16 + disc.dx;
                    let z = (j - 8) * 16 + disc.dz;
                    let d2 = u64::from(cx.abs_diff(x)).pow(2) + u64::from(cz.abs_diff(z)).pow(2);
                    if d2 > r2 {
                        continue;
                    }
                    let chunks: u32 = rows
                        .iter()
                        .zip(&disc.spans)
                        .map(|(row, &(lo, hi))| u32::from(row[i + hi] - row[i + lo]))
                        .sum();
                    if chunks < required {
                        continue;
                    }
                    if threshold.is_some() {
                        return Some((x, z, chunks));
                    }
                    let key = (Reverse(chunks), d2, x, z);
                    if best.is_none_or(|prev| key < prev) {
                        best = Some(key);
                        required = chunks;
                    }
                }
            }
        }
    }
    best.map(|(Reverse(chunks), _, x, z)| (x, z, chunks))
}

/// Slime chunks whose centre is within 128 blocks of a player at block (`x`, `z`), as `best_cluster` counts.
pub fn cluster_at(seed: i64, [x, z]: [i32; 2]) -> u32 {
    let near = |v: i32| (v - 136).div_euclid(16)..=(v + 136).div_euclid(16);
    let mut count = 0;
    for cx in near(x) {
        for cz in near(z) {
            let d = |c: i32, p: i32| i64::from(c) * 16 + 8 - i64::from(p);
            if d(cx, x).pow(2) + d(cz, z).pow(2) <= 128 * 128 && is_slime_chunk(seed, cx, cz) {
                count += 1;
            }
        }
    }
    count
}

#[derive(Clone, Copy)]
pub(super) struct SlimeCluster {
    pub center: [i32; 2],
    pub radius: u32,
    pub min_chunks: u32,
}

impl super::Condition for SlimeCluster {
    fn placement_only(&self) -> bool {
        true
    }

    fn find(&self, ctx: &super::SeedCtx, limit: super::Limit) -> Vec<super::Match> {
        // Locate reports the optimum even when it misses the search threshold.
        let threshold = match limit {
            super::Limit::One => Some(self.min_chunks),
            super::Limit::All => None,
        };
        match scan(ctx.seed, self.center, self.radius, threshold, ctx.cancel) {
            Some((x, z, chunks)) => vec![super::Match::SlimeCluster { x, z, chunks }],
            None => Vec::new(),
        }
    }
}

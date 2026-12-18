//! Bound the first diagonal for a whole block of scrambled Java RNG states.
use super::{MAX_RADIUS, TIE, Tier, quad_at};
use crate::quad::{X_STEP, Z_STEP};
use mcrng::{JavaRandom, MONUMENT};
use rayon::prelude::*;
use std::ops::Range;

const WIDTH: usize = 128;
const LOW: i64 = WIDTH as i64 - 1;
const K: i64 = 0x5deece66d;
const M: i64 = 1 << 31;
const BUCKETS: usize = 16;
const SPAN: i64 = M / BUCKETS as i64;
const ROWS: usize = BUCKETS * 27;

struct Tables(Vec<[u8; WIDTH]>);

impl Tables {
    // Unlike huts, no low bits determine the residue modulo 27. Split
    // (seed + salt + region offset) at a block boundary before the XOR.
    // After j LCG steps, adding the scrambled low part adds K^j * low
    // modulo 2^48. In the upper 31 bits this adds delta plus a carry 0/1.
    fn new() -> Self {
        let mut rows = vec![[0; WIDTH]; 8 * ROWS];
        let mut power = 1_i64;
        for draw in 0..4 {
            power = power.wrapping_mul(K);
            // i is the column of every row picked below, not an index into rows.
            #[allow(clippy::needless_range_loop)]
            for i in 0..WIDTH {
                let delta = (power.wrapping_mul((i as i64 ^ K) & LOW) >> 17) & (M - 1);
                for bucket in 0..BUCKETS {
                    let lo = bucket as i64 * SPAN + delta;
                    let hi = lo + SPAN; // includes possible carry
                    let wrap = if lo >= M { M } else { 0 };
                    // Unknown wrap or possible Java rejection: leave cost
                    // zero. Every non-rejected draw among the first four
                    // still contributes, even after one or more retries.
                    if hi - wrap >= M - M % 27 {
                        continue;
                    }
                    for residue in 0..27 {
                        let v = (residue as i64 + delta - wrap).rem_euclid(27) as u8;
                        let row = draw * ROWS + bucket * 27 + residue;
                        // Minimum over v and (v+1)%27 for each corner.
                        rows[row][i] = 25_u8.saturating_sub(v);
                        rows[row + 4 * ROWS][i] = if v == 26 { 0 } else { v };
                    }
                }
            }
        }
        Self(rows)
    }

    #[inline]
    fn costs(&self, start: i64, far: bool) -> [u8; WIDTH] {
        // Clear the low bits of the scrambled initial state.
        let mut rng = JavaRandom::new((start & !LOW) | (K & LOW));
        let [a, b, c, d] = [0, 1, 2, 3].map(|j| {
            let raw = rng.next(31) as usize;
            let bucket = raw / SPAN as usize;
            &self.0[(4 * usize::from(far) + j) * ROWS + bucket * 27 + raw % 27]
        });
        let mut costs = [0; WIDTH];
        for i in 0..WIDTH {
            costs[i] = a[i] + b[i] + c[i] + d[i];
        }
        costs
    }

    fn scan(&self, high: u32, radius: f64, limit: u8) -> Vec<(i64, f64, Tier)> {
        let start = i64::from(high) << 20;
        let end = start + (1 << 20);
        let mut block = (start + MONUMENT.salt) & !LOW;
        // Region (1,1) straddles two aligned blocks. Reuse the second one.
        const OFFSET: i64 = X_STEP + Z_STEP;
        const SHIFT: usize = (OFFSET & LOW) as usize;
        let mut far = [0; 2 * WIDTH];
        far[WIDTH..].copy_from_slice(&self.costs(block + OFFSET, true));
        let mut hits = Vec::new();
        while block < end + MONUMENT.salt {
            let near = self.costs(block, false);
            far.copy_within(WIDTH.., 0);
            far[WIDTH..].copy_from_slice(&self.costs(block + OFFSET + WIDTH as i64, true));
            // Eight independent byte sums (each <= 208). Subtraction sets
            // a high bit for every cost <= limit. Borrow into a neighbor
            // can only add candidates. Recheck all survivors exactly.
            for i in (0..WIDTH).step_by(8) {
                let word = |bytes: &[u8]| u64::from_le_bytes(bytes[..8].try_into().unwrap());
                let sum = word(&near[i..]) + word(&far[SHIFT + i..]);
                let mut bits = sum.wrapping_sub(u64::from_le_bytes([limit + 1; 8]))
                    & !sum
                    & 0x8080_8080_8080_8080;
                while bits != 0 {
                    let seed =
                        block - MONUMENT.salt + i as i64 + i64::from(bits.trailing_zeros() / 8);
                    bits &= bits - 1;
                    if (start..end).contains(&seed)
                        && let Some(q) = quad_at(seed, 0, 0)
                        && q.radius <= radius + TIE
                    {
                        hits.push((seed, q.radius, q.tier));
                    }
                }
            }
            block += WIDTH as i64;
        }
        hits
    }
}

/// Sorted (seed, radius, tier) placements for a half-open range of high 28 bits.
pub fn quad_bases(radius: f64, hi: Range<u32>) -> Vec<(i64, f64, Tier)> {
    assert!((0.0..=f64::from(MAX_RADIUS)).contains(&radius) && hi.end <= 1 << 28);
    // Let C = sum(26 - draw) at (0,0) + sum(draw) at (1,1).
    // In chunks, dx+dz >= 64 - 52 - 1 + C/2 (two far averages can
    // each round down by 1/2). Also dx+dz <= sqrt(2) * diameter.
    // Guard against rounding down across a whole-chunk boundary.
    let span = (std::f64::consts::SQRT_2 * radius / 8.0 + TIE).floor();
    if span < 12.0 || hi.is_empty() {
        return Vec::new();
    }
    let limit = 2 * (span as u8 - 11);
    let tables = Tables::new();
    hi.into_par_iter()
        .flat_map_iter(|high| tables.scan(high, radius, limit))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_include_java_retries_and_wraps() {
        let mut state = 142_379_977_372_088_u64; // first raw draw is i32::MAX
        let tables = Tables::new();
        for _ in 0..4096 {
            let start = (state as i64 + MONUMENT.salt) & !(WIDTH as i64 - 1);
            for far in [false, true] {
                let costs = tables.costs(start, far);
                for (i, cost) in costs.iter().enumerate() {
                    let seed = start + i as i64 - MONUMENT.salt;
                    let mut rng = JavaRandom::new(seed + MONUMENT.salt);
                    let actual: u8 = (0..4)
                        .map(|_| {
                            let v = rng.next_int_bound(27) as u8;
                            if far { v } else { 26 - v }
                        })
                        .sum();
                    assert!(*cost <= actual, "{seed} {far} {cost} > {actual}");
                }
            }
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1) & ((1 << 48) - 1);
        }
    }
}

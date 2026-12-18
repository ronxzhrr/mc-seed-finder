// Ported from cubiomes c46948910d finders.h and finders.c, MIT, Copyright (c) 2020 Cubitect.
//! Trial chamber chunk origins, starting-piece biome check and placement-only quads.

use crate::{
    cluster,
    quad::{MASK, X_STEP, Z_STEP},
};
use biome::{Noise, Tree};
use mcrng::JavaRandom;
use rayon::prelude::*;
use std::ops::Range;

const SALT: i64 = 94_251_327;
const SPACING: i32 = 34;
const RANGE: i32 = 22;
pub(crate) const REGION_BLOCKS: i32 = SPACING * 16;

/// Chunk origin in blocks. Vanilla LINEAR spread retries rejected draws.
#[inline]
pub fn position(seed: i64, rx: i32, rz: i32) -> [i32; 2] {
    let region_seed = seed
        .wrapping_add(SALT)
        .wrapping_add(i64::from(rx).wrapping_mul(X_STEP))
        .wrapping_add(i64::from(rz).wrapping_mul(Z_STEP));
    let mut rng = JavaRandom::new(region_seed);
    [rx, rz].map(|r| {
        let offset = rng.next_int_bound(RANGE);
        r.wrapping_mul(REGION_BLOCKS).wrapping_add(16 * offset)
    })
}

/// Sample the rotated 19×19 start piece at its generated Y. Supply the
/// Overworld noise for the full world seed and the tree for 1.21 or later.
pub fn viable(seed: i64, noise: &Noise, tree: Tree, [x, z]: [i32; 2]) -> bool {
    let mut rng = JavaRandom::new(seed);
    let a = rng.next_long().wrapping_mul(i64::from(x >> 4));
    let b = rng.next_long().wrapping_mul(i64::from(z >> 4));
    rng.set_seed(a ^ b ^ seed);
    let y = rng.next_int_bound(21) - 40;
    let rotation = rng.next_int_bound(4);
    // Centers are ±9 blocks from the origin, or +2/-3 after flooring to quarts.
    let qx = (x >> 2) + if matches!(rotation, 1 | 2) { -3 } else { 2 };
    let qz = (z >> 2) + if rotation >= 2 { -3 } else { 2 };
    // All leaves of a version's Overworld tree already pass isOverworld.
    tree.biome(&noise.climate(qx, y >> 2, qz)).name() != "deep_dark"
}

/// Smallest enclosing radius in blocks at region window (0, 0).
pub fn radius(seed: i64) -> f64 {
    let points = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[x, z]| position(seed, x, z));
    cluster::smallest_circle(&points, 4).radius
}

// 22 has just one factor of two, so the hut low-20 table would only
// constrain parity. Instead split at the 17 bits discarded by next(31).
const LOW: i64 = 1 << 17;
const OFFSETS: [i64; 4] = [SALT, SALT + X_STEP, SALT + Z_STEP, SALT + X_STEP + Z_STEP];
const GAP: i32 = SPACING - (RANGE - 1);

fn draws(seed: i64) -> [i32; 8] {
    let mut raw = [0; 8];
    for (pair, add) in raw.as_chunks_mut::<2>().0.iter_mut().zip(OFFSETS) {
        let mut rng = JavaRandom::new(seed + add);
        *pair = [rng.next(31), rng.next(31)];
    }
    raw
}

// Within a run, each lo + region offset has a fixed carry into bit 17.
// Changing the prefix then adds a fixed multiple of 2^17 to the scrambled
// state. Both LCG steps preserve this property, so each raw draw changes
// by a constant modulo 2^31, obtained by probing the first seed of the run.
struct Run {
    start: i64,
    first: [i32; 8],
    // For each draw and each possible shift mod 22, one bit per low seed.
    masks: [[Vec<u64>; RANGE as usize]; 8],
}

impl Run {
    fn new(start: i64, end: i64, reach: i32) -> Self {
        let words = ((end - start) as usize).div_ceil(64);
        let mut run = Self {
            start,
            first: draws(start),
            masks: std::array::from_fn(|_| std::array::from_fn(|_| vec![0; words])),
        };
        for (index, lo) in (start..end).enumerate() {
            for (axis, raw) in draws(lo).into_iter().enumerate() {
                // Even with the opposite corner as close as possible, both
                // components of the diagonal must be <= reach chunks.
                // The eight draws are x,z for (0,0), (1,0), (0,1), (1,1).
                let high_side = matches!(axis, 2 | 5 | 6 | 7);
                let possible = |offset| {
                    let gap = if high_side {
                        GAP + offset
                    } else {
                        SPACING - offset
                    };
                    gap <= reach
                };
                for (shift, mask) in run.masks[axis].iter_mut().enumerate() {
                    let sum = raw % RANGE + shift as i32;
                    // A wrap of the 31-bit sum subtracts 2^31 ≡ 2 (mod 22).
                    if possible(sum % RANGE) || possible((sum + RANGE - 2) % RANGE) {
                        mask[index / 64] |= 1 << (index % 64);
                    }
                }
            }
        }
        run
    }

    fn scan(&self, prefix: i64, limit: f64, hits: &mut Vec<(i64, f64)>) {
        let base = prefix + self.start;
        let raw = draws(base);
        let [a, b, c, d, e, f, g, h] = std::array::from_fn(|i| {
            let shift = (raw[i] - self.first[i]) & i32::MAX;
            &self.masks[i][(shift % RANGE) as usize]
        });
        for i in 0..a.len() {
            let mut bits = a[i] & b[i] & c[i] & d[i] & e[i] & f[i] & g[i] & h[i];
            while bits != 0 {
                let seed = base + 64 * i as i64 + i64::from(bits.trailing_zeros());
                if let Some(r) = fitting_radius(seed, limit) {
                    hits.push((seed, r));
                }
                bits &= bits - 1;
            }
        }
    }
}

fn fitting_radius(seed: i64, limit: f64) -> Option<f64> {
    let far = |[x, z]: [i32; 2], [u, v]: [i32; 2]| {
        f64::from((x - u).pow(2) + (z - v).pow(2)).sqrt() > 2.0 * limit + 1e-9
    };
    let a = position(seed, 0, 0);
    let d = position(seed, 1, 1);
    if far(a, d) {
        return None;
    }
    let b = position(seed, 1, 0);
    let c = position(seed, 0, 1);
    if far(b, c) {
        return None;
    }
    let r = cluster::smallest_circle(&[a, b, c, d], 4).radius;
    (r <= limit).then_some(r)
}

// The masks use the first two raw draws. A first rejection on either draw
// can change the offsets, so invert both steps from every rejected state.
// Checking the recovered seed with position() also handles repeated retries.
fn rejected_hits(limit: f64, hi: Range<u32>) -> Vec<(i64, f64)> {
    const MULTIPLIER: i64 = 0x5DEECE66D;
    const INVERSE: i64 = 246_154_705_703_781;
    const _: () = assert!(MULTIPLIER.wrapping_mul(INVERSE) & MASK == 1);
    // nextInt(22) rejects the top two 31-bit values, each with 17 free bits.
    let mut hits = Vec::new();
    for i in 0..2 * LOW {
        let mut state = MASK - i;
        for _ in 0..2 {
            state = (state - 11).wrapping_mul(INVERSE) & MASK;
            for offset in OFFSETS {
                let seed = ((state ^ MULTIPLIER) - offset) & MASK;
                if hi.contains(&((seed >> 20) as u32))
                    && let Some(r) = fitting_radius(seed, limit)
                {
                    hits.push((seed, r));
                }
            }
        }
    }
    hits.sort_unstable_by_key(|hit| hit.0);
    hits.dedup_by_key(|hit| hit.0);
    hits
}

/// Sorted, unique (structure seed, radius in blocks) pairs at window (0, 0).
/// As for hut pools, hi selects the upper 28 of the 48 structure seed bits.
pub fn quad_bases(limit: f64, hi: Range<u32>) -> impl Iterator<Item = (i64, f64)> {
    assert!(hi.end <= 1 << 28);
    // One diagonal component spans at least GAP chunks, so bound the other.
    // A small margin only affects pruning. The final comparison is inclusive.
    let reach_sq = (limit / 8.0).powi(2) - f64::from(GAP * GAP);
    let reach = (reach_sq.max(0.0).sqrt() + 1e-9) as i32;
    let mut cuts = vec![0, LOW];
    cuts.extend(OFFSETS.map(|offset| LOW - offset % LOW));
    cuts.sort_unstable();
    cuts.dedup();
    let mut prefixes = i64::from(hi.start) * 8..i64::from(hi.end) * 8;
    if reach < GAP {
        prefixes.end = prefixes.start;
    }
    let runs: Vec<_> = cuts
        .windows(2)
        .filter(|_| !prefixes.is_empty())
        .map(|pair| Run::new(pair[0], pair[1], reach))
        .collect();
    // At reach >= SPACING every mask accepts every offset.
    let retries = if prefixes.is_empty() || reach >= SPACING {
        Vec::new()
    } else {
        rejected_hits(limit, hi)
    };
    // Preserve seed order across parallel scans and bound buffered hits
    // even for very large limits where every seed could fit.
    let batch = if limit <= 240.0 { 256 } else { 8 };
    let end = prefixes.end;
    let scanned = prefixes.step_by(batch).flat_map(move |start| {
        let count = (end - start).min(batch as i64) as usize;
        (0..count)
            .into_par_iter()
            .map(|i| {
                let mut hits = Vec::new();
                for run in &runs {
                    run.scan((start + i as i64) * LOW, limit, &mut hits);
                }
                hits
            })
            .collect::<Vec<_>>()
            .into_iter()
            .flatten()
    });
    // A retry may already have passed the masks. Merge the ordered streams
    // without collecting the full scan or emitting any seed twice.
    let mut scanned = scanned.peekable();
    let mut retries = retries.into_iter().peekable();
    std::iter::from_fn(move || {
        let Some(&(seed, _)) = retries.peek() else {
            return scanned.next();
        };
        if let Some(hit) = scanned.next_if(|&(s, _)| s <= seed) {
            if hit.0 == seed {
                retries.next();
            }
            return Some(hit);
        }
        retries.next()
    })
}

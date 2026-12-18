//! Amethyst geode placement and horizontal AFK coverage. Terrain is unchecked.
//! Placement ported from cubiomes c46948910d finders.c and rng.h
//! (MIT, Copyright (c) 2020 Cubitect).

use crate::{Condition, Limit, Match, SeedCtx};
use mcrng::Xoroshiro;
use serde::Serialize;
use std::cmp::Reverse;

#[derive(Debug, PartialEq, Eq)]
pub struct Geode {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub size: u8,
    pub cracked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Cluster {
    pub x: i32,
    pub z: i32,
    pub geodes: u32,
    pub cracked: u32,
}

pub(super) struct GeodeCluster {
    pub center: [i32; 2],
    pub radius: u32,
    pub min_geodes: u32,
}

impl Condition for GeodeCluster {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        // Only seed filtering can stop early. Locate and --matches need the winner.
        let stop_at = matches!(limit, Limit::One).then_some(self.min_geodes);
        scan(ctx, self.center, self.radius, stop_at)
            .filter(|hit| hit.geodes >= self.min_geodes)
            .map(Match::GeodeCluster)
            .into_iter()
            .collect()
    }
}

// All supported versions use the 1.18+ branch. Compute the two odd multipliers
// of getPopulationSeed once per world, keeping all 64 bits throughout.
struct Placement {
    seed: u64,
    a: u64,
    b: u64,
}

impl Placement {
    fn new(seed: i64) -> Self {
        let mut rng = Xoroshiro::from_seed(seed);
        let mut odd = || {
            // xNextLongJ adds a sign-extended low word.
            let hi = rng.next_long() & 0xffff_ffff_0000_0000;
            let lo = (rng.next_long() >> 32) as i32;
            hi.wrapping_add_signed(i64::from(lo)) | 1
        };
        Self {
            seed: seed as u64,
            a: odd(),
            b: odd(),
        }
    }

    fn attempt(&self, cx: i32, cz: i32) -> Option<Geode> {
        let x = cx.checked_mul(16)?;
        let z = cz.checked_mul(16)?;
        let population = (x as u64)
            .wrapping_mul(self.a)
            .wrapping_add((z as u64).wrapping_mul(self.b))
            ^ self.seed;
        let mut rng = Xoroshiro::from_seed(population.wrapping_add(20002) as i64);
        if rng.next_float() >= 1.0 / 24.0 {
            return None;
        }
        // xNextIntJ uses the high bits for powers of two, rejection for 89.
        let x = x.checked_add((rng.next_long() >> 60) as i32 + 5)?;
        let z = z.checked_add((rng.next_long() >> 60) as i32 + 5)?;
        let y = loop {
            let bits = (rng.next_long() >> 33) as i32;
            let value = bits % 89;
            if bits - value <= i32::MAX - 88 {
                break value - 58 + 5;
            }
        };
        let size = (rng.next_long() >> 63) as u8 + 3;
        rng.next_long();
        rng.next_long();
        Some(Geode {
            x,
            y,
            z,
            size,
            cracked: f64::from(rng.next_float()) < 0.95,
        })
    }
}

/// The chunk's placement attempt, with the +5 centre offsets already applied.
pub fn geodes_in_chunk(seed: i64, version: &str, cx: i32, cz: i32) -> Option<Geode> {
    if !spec::supported_version(version) {
        return None;
    }
    Placement::new(seed).attempt(cx, cz)
}

/// Best point on the 8-block grid in the inclusive disc, or None if empty,
/// outside the i32 block range, above the radius cap, or unsupported.
pub fn best_cluster(seed: i64, version: &str, center: [i32; 2], radius: u32) -> Option<Cluster> {
    if !spec::supported_version(version) {
        return None;
    }
    scan(&SeedCtx::new(seed), center, radius, None)
}

// Group 4x4 chunks per tile. Along either axis their centres range from
// base + 5 to base + 68. Assign the tile AFK grid lines base + 8..=64.
// Even the nearest centre three tiles away is more than 128 blocks away.
const TILE: i64 = 64;
const REACH: i64 = 128;

#[derive(Default)]
struct Row {
    geodes: Vec<Geode>,
    offsets: Vec<usize>,
}

impl Row {
    // Store one tile row contiguously, including two columns of padding.
    fn fill(&mut self, placement: &Placement, left: i64, right: i64, tz: i64, disc: Disc) {
        self.geodes.clear();
        self.offsets.clear();
        // A contributing centre must be within radius + 128 of the search centre.
        let reach = (disc.radius + REACH) as u64;
        let dz = disc.z.abs_diff(disc.z.clamp(tz * TILE + 5, tz * TILE + 68));
        for tx in left - 2..=right + 2 {
            self.offsets.push(self.geodes.len());
            let dx = disc.x.abs_diff(disc.x.clamp(tx * TILE + 5, tx * TILE + 68));
            if dx * dx + dz * dz > reach * reach {
                continue;
            }
            let (cx, cz) = (tx as i32 * 4, tz as i32 * 4);
            for x in cx..cx + 4 {
                for z in cz..cz + 4 {
                    if let Some(g) = placement.attempt(x, z) {
                        self.geodes.push(g);
                    }
                }
            }
        }
        self.offsets.push(self.geodes.len());
    }

    fn window(&self, i: usize) -> &[Geode] {
        &self.geodes[self.offsets[i]..self.offsets[i + 5]]
    }
}

#[derive(Clone, Copy)]
struct Disc {
    x: i64,
    z: i64,
    radius: i64,
}

// A larger rank always wins. Reverse the distance and both coordinates.
type Rank = (u32, u32, Reverse<(u64, i32, i32)>);

impl Disc {
    fn best_in_tile(self, x: i64, z: i64, nearby: &[(i64, i64, bool)]) -> Option<Rank> {
        let mut best = None;
        for u in (8..=TILE).step_by(8) {
            for v in (8..=TILE).step_by(8) {
                let (px, pz) = (x + u, z + v);
                let d2 = self.x.abs_diff(px).pow(2) + self.z.abs_diff(pz).pow(2);
                if d2 > self.radius.pow(2) as u64 {
                    continue;
                }
                let (mut count, mut cracks) = (0, 0);
                for &(dx, dz, cracked) in nearby {
                    if (u - dx).pow(2) + (v - dz).pow(2) <= REACH.pow(2) {
                        count += 1;
                        cracks += u32::from(cracked);
                    }
                }
                best = best.max(Some((count, cracks, Reverse((d2, px as i32, pz as i32)))));
            }
        }
        best
    }
}

fn scan(ctx: &SeedCtx, center: [i32; 2], radius: u32, stop_at: Option<u32>) -> Option<Cluster> {
    if radius > spec::MAX_GEODE_RADIUS {
        return None;
    }
    for v in center {
        v.checked_sub_unsigned(radius)?;
        v.checked_add_unsigned(radius)?;
    }
    let [x, z] = center.map(i64::from);
    let radius = i64::from(radius);
    let disc = Disc { x, z, radius };
    let placement = Placement::new(ctx.seed);
    let mut rows: [Row; 5] = std::array::from_fn(|_| Row::default());
    let mut best = None;
    let mut minimum = stop_at.unwrap_or(0);
    let mut nearby = Vec::new();
    let tile = |v: i64| (v - 1).div_euclid(TILE);
    let left = tile(x - radius);
    let right = tile(x + radius);
    let top = tile(z - radius);
    'rows: for tz in top - 2..=tile(z + radius) + 2 {
        if ctx.cancelled() {
            return None;
        }
        rows.rotate_left(1);
        rows[4].fill(&placement, left, right, tz, disc);
        if tz < top + 2 {
            continue;
        }
        let z = (tz - 2) * TILE;
        for (i, tx) in (left..=right).enumerate() {
            // First bound by the entire 5x5 neighbourhood, then by distance
            // to the AFK rectangle. Keep equal counts for all tie breakers.
            let windows = rows.each_ref().map(|row| row.window(i));
            if windows.iter().map(|w| w.len()).sum::<usize>() < minimum as usize {
                continue;
            }
            let x = tx * TILE;
            nearby.clear();
            for g in windows.into_iter().flatten() {
                let dx = i64::from(g.x) - x;
                let dz = i64::from(g.z) - z;
                let d2 = (dx - dx.clamp(8, TILE)).pow(2) + (dz - dz.clamp(8, TILE)).pow(2);
                if d2 <= REACH.pow(2) {
                    nearby.push((dx, dz, g.cracked));
                }
            }
            if nearby.len() < minimum as usize {
                continue;
            }
            if let Some(rank) = disc.best_in_tile(x, z, &nearby)
                && rank.0 >= minimum
            {
                minimum = rank.0;
                best = best.max(Some(rank));
                if stop_at.is_some() {
                    break 'rows;
                }
            }
        }
    }
    best.map(|(geodes, cracked, Reverse((_, x, z)))| Cluster {
        x,
        z,
        geodes,
        cracked,
    })
}

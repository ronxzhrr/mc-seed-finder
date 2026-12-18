//! Biome discs on a globally aligned grid of block centres.
//! Each padded tile uses horizontal distance sweeps and a vertical
//! lower envelope for the exact squared Euclidean distance transform.
use super::{Condition, Limit, Match, SeedCtx};
use biome::{Noise, Tree};
use nether::Nether;
use rayon::prelude::*;
use spec::{BiomeDisc, Dimension};
use std::cmp::Reverse;

// At scale 4 the largest padding is 512 cells per edge. Even with
// coverage enabled the two u16 grids take about 36 MiB per scan.
const TILE_SIDE: usize = 2048;

#[derive(Clone)]
pub struct Disc {
    config: BiomeDisc,
    tree: Tree,
    wanted: [bool; 256],
}

#[derive(Debug, Clone, Copy)]
pub struct Best {
    pub x: i32,
    pub z: i32,
    pub pure_d2: u64,
    pub coverage: Option<f64>,
}

impl Disc {
    pub fn new(config: &BiomeDisc, version: &str) -> Result<Self, String> {
        config.validate()?;
        let tree =
            Tree::for_version(version).ok_or_else(|| format!("unsupported version {version:?}"))?;
        let mut wanted = [false; 256];
        match config.dimension {
            Dimension::Overworld => {
                let names = spec::Biomes::List(config.biomes.clone());
                for biome in super::biome_ids(&names, &[], tree, version)? {
                    wanted[usize::from(biome.0)] = true;
                }
            }
            Dimension::Nether => {
                for name in &config.biomes {
                    if !matches!(
                        name.as_str(),
                        "nether_wastes"
                            | "soul_sand_valley"
                            | "basalt_deltas"
                            | "crimson_forest"
                            | "warped_forest"
                    ) {
                        return Err(format!("biome {name:?} is not a nether biome"));
                    }
                }
            }
        }
        Ok(Self {
            config: config.clone(),
            tree,
            wanted,
        })
    }

    fn sampler(&self, seed: i64) -> impl Fn(i64, i64) -> bool + Sync + '_ {
        let config = &self.config;
        let sample: Box<dyn Fn(i32, i32) -> bool + Sync + '_> = match config.dimension {
            Dimension::Overworld => {
                let noise = Noise::new(seed);
                let qy = config.y >> 2;
                Box::new(move |qx, qz| {
                    let biome = self.tree.biome(&noise.climate(qx, qy, qz));
                    self.wanted[usize::from(biome.0)]
                })
            }
            Dimension::Nether => {
                let nether = Nether::new(seed);
                Box::new(move |qx, qz| {
                    let biome = nether.biome(qx, qz);
                    config.biomes.iter().any(|name| name == biome)
                })
            }
        };
        move |x, z| sample((x >> 2) as i32, (z >> 2) as i32)
    }

    /// Best qualifying centre, using the locate cap.
    pub fn scan(&self, seed: i64) -> Option<Best> {
        self.find_best(&SeedCtx::new(seed), Limit::All, TILE_SIDE)
    }
}

impl Condition for Disc {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        let Some(best) = self.find_best(ctx, limit, TILE_SIDE) else {
            return Vec::new();
        };
        vec![Match::BiomeDisc {
            x: best.x,
            z: best.z,
            y: self.config.y,
            radius: (best.pure_d2 as f64).sqrt(),
            coverage: best.coverage,
            biomes: self.config.biomes.clone(),
        }]
    }
}

fn square(v: i64) -> u64 {
    v.unsigned_abs().saturating_pow(2)
}

// Inclusive range of cell indices with centres inside [v-r, v+r].
fn bounds(v: i32, r: u32, s: i64) -> [i64; 2] {
    let v = i64::from(v) - s / 2;
    [
        (v - i64::from(r) + s - 1).div_euclid(s),
        (v + i64::from(r)).div_euclid(s),
    ]
}

#[derive(Default)]
struct Row {
    horizontal: Vec<u16>,
    prefix: Vec<u16>,
}

impl Row {
    fn sample(width: usize, coverage: bool, matches: impl Fn(usize) -> bool) -> Self {
        // The two sweeps give exact horizontal distances. MAX means no
        // non-member on the row. Prefix sums are needed only for coverage.
        let mut horizontal = Vec::with_capacity(width);
        let mut prefix = Vec::new();
        if coverage {
            prefix.reserve_exact(width + 1);
            prefix.push(0);
        }
        let mut distance = u16::MAX;
        let mut hits = 0;
        for i in 0..width {
            if matches(i) {
                hits += 1;
                distance = distance.saturating_add(1);
            } else {
                distance = 0;
            }
            horizontal.push(distance);
            if coverage {
                prefix.push(hits);
            }
        }
        for i in (0..width - 1).rev() {
            horizontal[i] = horizontal[i].min(horizontal[i + 1].saturating_add(1));
        }
        Self { horizontal, prefix }
    }
}

struct Parabola {
    row: i64,
    cost: i64,
    start: i64,
}

// Lower envelope of cost[j] + (z-j)² for a column. The first integer z
// where the new parabola wins is the ceiling of their intersection.
// Each row enters and leaves the stack at most once.
// Coordinates are block offsets from the first sampled centre. Between
// columns the nearest non-member is reached via one of the two neighbours.
fn envelope(rows: &[Row], x: i64, s: i64, stack: &mut Vec<Parabola>) {
    let column = (x / s) as usize;
    let offset = x % s;
    stack.clear();
    for (j, row) in rows.iter().enumerate() {
        let left = row.horizontal[column];
        if left == u16::MAX {
            continue;
        }
        let mut d = i64::from(left) * s + offset;
        if offset != 0 {
            d = d.min(i64::from(row.horizontal[column + 1]) * s + s - offset);
        }
        let j = j as i64 * s;
        let cost = d * d;
        let mut start = i64::MIN;
        while let Some(prev) = stack.last() {
            let delta = cost + j * j - prev.cost - prev.row * prev.row;
            let crossing = -(-delta).div_euclid(2 * (j - prev.row));
            if crossing > prev.start {
                start = crossing;
                break;
            }
            stack.pop();
        }
        stack.push(Parabola {
            row: j,
            cost,
            start,
        });
    }
}

// Queries in one column visit z in ascending order.
fn pure_d2(stack: &[Parabola], k: &mut usize, z: i64, cap2: u64) -> u64 {
    while *k + 1 < stack.len() && stack[*k + 1].start <= z {
        *k += 1;
    }
    stack
        .get(*k)
        .map_or(cap2, |p| (p.cost as u64 + square(z - p.row)).min(cap2))
}

// A rectangle of cell indices with exclusive upper bounds.
#[derive(Clone, Copy)]
struct Rect {
    x0: i64,
    z0: i64,
    x1: i64,
    z1: i64,
}

impl Rect {
    fn window([cx, cz]: [i32; 2], radius: u32, scale: i64) -> Self {
        let [x0, x1] = bounds(cx, radius, scale);
        let [z0, z1] = bounds(cz, radius, scale);
        Self {
            x0,
            z0,
            x1: x1 + 1,
            z1: z1 + 1,
        }
    }

    fn expand(self, n: i64) -> Self {
        Self {
            x0: self.x0 - n,
            z0: self.z0 - n,
            x1: self.x1 + n,
            z1: self.z1 + n,
        }
    }

    fn tiles(self, side: usize) -> impl Iterator<Item = Self> {
        (self.z0..self.z1).step_by(side).flat_map(move |z0| {
            (self.x0..self.x1).step_by(side).map(move |x0| Self {
                x0,
                z0,
                x1: self.x1.min(x0 + side as i64),
                z1: self.z1.min(z0 + side as i64),
            })
        })
    }

    fn sample(
        self,
        scale: i64,
        coverage: bool,
        ctx: &SeedCtx,
        matches: impl Fn(i64, i64) -> bool + Sync,
    ) -> Option<Vec<Row>> {
        let width = (self.x1 - self.x0) as usize;
        let height = (self.z1 - self.z0) as usize;
        let mut rows = Vec::with_capacity(height);
        rows.resize_with(height, Row::default);
        let cancel = ctx.cancel;
        rows.par_iter_mut().enumerate().try_for_each(|(j, row)| {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return None;
            }
            let z = (self.z0 + j as i64) * scale + scale / 2;
            *row = Row::sample(width, coverage, |i| {
                let x = (self.x0 + i as i64) * scale + scale / 2;
                matches(x, z)
            });
            Some(())
        })?;
        Some(rows)
    }
}

// Each closed chord fits inside the padded tile. Round its left endpoint
// up and its right endpoint down, including for off-grid block queries.
fn counts(rows: &[Row], x: i64, z: i64, r: u32, s: i64) -> (u64, u64) {
    let r = i64::from(r);
    let mut hits = 0;
    let mut all = 0;
    for j in (z - r + s - 1) / s..=(z + r) / s {
        let half = (r * r - (j * s - z).pow(2)).isqrt();
        let lo = ((x - half + s - 1) / s) as usize;
        let hi = ((x + half) / s + 1) as usize;
        let p = &rows[j as usize].prefix;
        hits += u64::from(p[hi] - p[lo]);
        all += (hi - lo) as u64;
    }
    (hits, all)
}

impl Best {
    fn rank(&self, [x, z]: [i32; 2]) -> (Reverse<u64>, u64, i32, i32) {
        let d = square(i64::from(self.x) - i64::from(x)) + square(i64::from(self.z) - i64::from(z));
        (Reverse(self.pure_d2), d, self.x, self.z)
    }
}

impl Disc {
    // The oracle uses arbitrary block positions in a small square, including
    // points outside the scan circle. Sample the square once, without pruning.
    #[doc(hidden)]
    pub fn point_measurements(
        &self,
        seed: i64,
        coverage_radius: u32,
    ) -> impl FnMut(i32, i32) -> (u64, (u64, u64)) {
        let config = &self.config;
        let s = i64::from(config.scale);
        assert!((1..=2048).contains(&coverage_radius));
        // Off-grid queries need a bracketing column on each side.
        let margin = config.cap.max(coverage_radius).max(config.scale as u32);
        let extent = config.radius + margin;
        let source = Rect::window(config.center, extent, s);
        assert!(source.x1 - source.x0 <= TILE_SIDE as i64);
        assert!(source.z1 - source.z0 <= TILE_SIDE as i64);
        let rows = source
            .sample(s, true, &SeedCtx::new(seed), self.sampler(seed))
            .unwrap();
        let cap2 = u64::from(config.cap).pow(2);
        let mut stack = Vec::new();
        move |x: i32, z: i32| {
            assert!(x.abs_diff(config.center[0]) <= config.radius);
            assert!(z.abs_diff(config.center[1]) <= config.radius);
            let x = i64::from(x) - source.x0 * s - s / 2;
            let z = i64::from(z) - source.z0 * s - s / 2;
            envelope(&rows, x, s, &mut stack);
            let distance = pure_d2(&stack, &mut 0, z, cap2);
            (distance, counts(&rows, x, z, coverage_radius, s))
        }
    }

    fn find_best(&self, ctx: &SeedCtx, limit: Limit, side: usize) -> Option<Best> {
        let config = &self.config;
        let s = i64::from(config.scale);
        let cap = match limit {
            Limit::One => config.min_radius,
            Limit::All => config.cap,
        };
        let margin = cap.max(config.coverage_radius.unwrap_or(0));
        let pad = i64::from(margin) / s;
        let radius2 = u64::from(config.radius).pow(2);
        let min2 = u64::from(config.min_radius).pow(2);
        let cap2 = u64::from(cap).pow(2);
        let sampler = self.sampler(ctx.seed);
        let [cx, cz] = config.center;
        let window = Rect::window(config.center, config.radius, s);
        let mut best: Option<Best> = None;
        let mut stack = Vec::with_capacity(side + 2 * pad as usize);
        let extended2 = (u64::from(config.radius) + u64::from(margin)).pow(2);

        for tile in window.tiles(side) {
            let source = tile.expand(pad);
            let rows = source.sample(s, config.coverage_radius.is_some(), ctx, |x, z| {
                // Outside the expanded disc no sample can influence a candidate.
                square(x - i64::from(cx)) + square(z - i64::from(cz)) > extended2 || sampler(x, z)
            })?;
            for i in tile.x0..tile.x1 {
                if ctx.cancelled() {
                    return None;
                }
                let column = (i - source.x0) * s;
                envelope(&rows, column, s, &mut stack);
                let x = i * s + s / 2;
                let dx2 = square(x - i64::from(cx));
                let mut k = 0;
                for j in tile.z0..tile.z1 {
                    let z = j * s + s / 2;
                    if dx2 + square(z - i64::from(cz)) > radius2 {
                        continue;
                    }
                    let row = (j - source.z0) * s;
                    let pure_d2 = pure_d2(&stack, &mut k, row, cap2);
                    let mut point = Best {
                        x: x as i32,
                        z: z as i32,
                        pure_d2,
                        coverage: None,
                    };
                    if pure_d2 < min2
                        || best.is_some_and(|b| b.rank(config.center) <= point.rank(config.center))
                    {
                        continue;
                    }
                    if let (Some(r), Some(minimum)) = (config.coverage_radius, config.min_coverage)
                    {
                        let (hits, all) = counts(&rows, column, row, r, s);
                        let fraction = hits as f64 / all as f64;
                        if fraction < minimum {
                            continue;
                        }
                        point.coverage = Some(fraction);
                    }
                    if matches!(limit, Limit::One) {
                        return Some(point);
                    }
                    best = Some(point);
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitioned_samples_keep_the_same_best() {
        let spec = spec::parse(
            r#"
            version = "1.21.4"
            area = { min = [0, 0], max = [0, 0] }
            [[condition]]
            type = "biome_disc"
            dimension = "nether"
            biomes = ["soul_sand_valley"]
            center = [102, -434]
            radius = 66
            min_radius = 1
            cap = 127
            coverage_radius = 128
            min_coverage = 0.25
        "#,
        )
        .unwrap();
        let spec::Condition::BiomeDisc(config) = &spec.condition[0] else {
            panic!()
        };
        let disc = Disc::new(config, &spec.version).unwrap();
        // A 33 by 33 subwindow inside the fixture's 512-block disc.
        // Its winner is on the first row in the second 16-cell tile.
        let fixture = include_str!("../../../tests/fixtures/biome-disc/disc.tsv");
        let case = fixture
            .split("\ncase\t")
            .find(|head| head.starts_with("1.21.4\tnether\t0\tsoul_sand_valley\t"))
            .unwrap();
        let best = case
            .lines()
            .find_map(|line| line.strip_prefix("best\t"))
            .unwrap();
        let [x, z, d2, hits, all]: [i32; 5] = best
            .split('\t')
            .map(|n| n.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        for side in [TILE_SIDE, 16] {
            let found = disc.find_best(&SeedCtx::new(0), Limit::All, side).unwrap();
            assert_eq!((found.x, found.z, found.pure_d2), (x, z, d2 as u64));
            assert_eq!(found.coverage, Some(f64::from(hits) / f64::from(all)));
        }

        let mut large = config.clone();
        large.cap = 100_000;
        assert!(Disc::new(&large, &spec.version).is_err());
        large.cap = config.cap;
        large.coverage_radius = Some(100_000);
        assert!(Disc::new(&large, &spec.version).is_err());
    }
}

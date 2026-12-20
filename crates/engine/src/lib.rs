pub mod afk;
pub use mcrng::backend;
pub mod biome_disc;
mod cluster;
mod fortress;
pub mod geode;
pub mod lattice;
pub mod monument;
mod nearby;
pub mod pool;
pub mod quad;
pub mod scout;
pub mod slime;
pub mod trial;

use biome::{Biome, Noise, Tree};
use mcrng::SWAMP_HUT;
use rayon::prelude::*;
use serde::Serialize;
use spec::{Area, Seeds, Spec};
use std::{
    cell::{OnceCell, RefCell},
    collections::{HashMap, HashSet},
    io,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};

#[derive(Clone, Copy)]
pub enum Limit {
    One,
    All,
}

impl Limit {
    fn max_matches(self) -> usize {
        match self {
            Self::One => 1,
            Self::All => usize::MAX,
        }
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Match {
    GeodeCluster(geode::Cluster),
    SlimeCluster {
        x: i32,
        z: i32,
        chunks: u32,
    },
    BiomeDisc {
        x: i32,
        z: i32,
        y: i32,
        radius: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        coverage: Option<f64>,
        biomes: Vec<String>,
    },
    Structure {
        x: i32,
        z: i32,
    },
    Cluster {
        window: [i32; 2],
        radius: f64,
        center: [f64; 2],
        members: Vec<[i32; 2]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        volume: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        afk: Option<[i32; 3]>,
    },
    Monument {
        center: [f64; 2],
        members: Vec<[i32; 2]>,
        radius: f64,
        tier: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        viable: Option<bool>,
        // Member count of a nearby_cluster subset; absent for a full quad.
        #[serde(skip_serializing_if = "Option::is_none")]
        subset: Option<u8>,
    },
    LowYHut {
        x: i32,
        z: i32,
        avg_y: f64,
    },
    Fortress {
        x: i32,
        z: i32,
        crossroads: usize,
        crossroads_total: usize,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        best: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        nearest: bool,
        chain: usize,
        fortresses: Vec<[i32; 2]>,
    },
    Biomes {
        center: [i32; 2],
        radius: u32,
        found: usize,
    },
}

static NEVER_CANCEL: AtomicBool = AtomicBool::new(false);

pub struct SeedCtx<'a> {
    cancel: &'a AtomicBool,
    seed: i64,
    // False when the caller prints no hut volume or AFK point (`search --top` without `--matches`).
    detail: bool,
    noise: OnceCell<Noise>,
    terrain: OnceCell<Box<lowy::Sampler>>,
    // Overlapping cluster windows share huts. A map, not a list: locate over a large area checks millions.
    swamp: RefCell<HashMap<[i32; 2], bool>>,
}

impl<'a> SeedCtx<'a> {
    fn new(seed: i64) -> Self {
        Self::with_cancel(seed, &NEVER_CANCEL)
    }

    fn with_cancel(seed: i64, cancel: &'a AtomicBool) -> Self {
        Self {
            cancel,
            seed,
            detail: true,
            noise: OnceCell::new(),
            terrain: OnceCell::new(),
            swamp: RefCell::new(HashMap::new()),
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn noise(&self) -> &Noise {
        self.noise.get_or_init(|| Noise::new(self.seed))
    }

    fn terrain(&self) -> &lowy::Sampler {
        self.terrain
            .get_or_init(|| Box::new(lowy::Sampler::new(self.seed, lowy::Version::V1_21)))
    }

    // One engine uses one tree, so the cache key needs only the point.
    fn is_swamp(&self, tree: Tree, point: [i32; 2]) -> bool {
        if let Some(&swamp) = self.swamp.borrow().get(&point) {
            return swamp;
        }
        let [x, z] = point;
        let noise = self.noise();
        // Hut positions are chunk origins. Sample the centre at block y=319 as cubiomes does.
        let swamp = tree.biome(&noise.climate(x / 4 + 2, 79, z / 4 + 2)) == Biome::SWAMP;
        self.swamp.borrow_mut().insert(point, swamp);
        swamp
    }
}

pub trait Condition: Send + Sync {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match>;

    /// The placement pass already established the full result for every sister.
    fn placement_only(&self) -> bool {
        false
    }
}

/// A survivor. With `sisters_all`, `seed` is a structure seed (upper 16 bits zero) and every
/// world seed with those low 48 bits matches, so one line stands for all 65536 of them.
pub struct Hit {
    pub seed: i64,
    pub sisters_all: bool,
}

pub struct Engine {
    conditions: Vec<Box<dyn Condition>>,
    // Conditions or partial checks that read only the low 48 bits.
    placement: Vec<Box<dyn Condition>>,
    needs_world_seed: bool,
}

impl Engine {
    pub fn new(spec: &Spec) -> Result<Self, String> {
        let version_tree = Tree::for_version(&spec.version)
            .ok_or_else(|| format!("unsupported version {:?}", spec.version))?;
        let tree = spec.biome_check.then_some(version_tree);
        let mut conditions: Vec<Box<dyn Condition>> = Vec::new();
        let mut placement: Vec<Box<dyn Condition>> = Vec::new();
        let mut needs_world_seed = false;
        for condition in &spec.condition {
            let area = condition.area(spec.area);
            match condition {
                spec::Condition::SlimeCluster {
                    center,
                    radius,
                    min_chunks,
                    ..
                } => {
                    let slime = slime::SlimeCluster {
                        center: *center,
                        radius: *radius,
                        min_chunks: *min_chunks,
                    };
                    conditions.push(Box::new(slime));
                    placement.push(Box::new(slime));
                }
                spec::Condition::BiomeDisc(config) => {
                    let disc = biome_disc::Disc::new(config, &spec.version)?;
                    if config.dimension == spec::Dimension::Nether {
                        placement.push(Box::new(disc.clone()));
                    } else {
                        needs_world_seed = true;
                    }
                    conditions.push(Box::new(disc));
                }
                spec::Condition::Structure { .. } => {
                    let placed = Structure { area, tree: None };
                    conditions.push(Box::new(Structure { area, tree }));
                    placement.push(Box::new(placed));
                    needs_world_seed |= tree.is_some();
                }
                spec::Condition::StructureCluster {
                    structure,
                    count,
                    radius,
                    min_volume,
                    ..
                } => {
                    let trial = structure == "trial_chambers";
                    let blocks = if trial {
                        trial::REGION_BLOCKS
                    } else {
                        REGION_BLOCKS
                    };
                    if touched_regions(area, blocks)
                        .iter()
                        .any(|[lo, hi]| hi - lo < 1)
                    {
                        return Err(format!(
                            "area too small for structure_cluster: must cross a {blocks}-block region border on both axes"
                        ));
                    }
                    let placed = Cluster {
                        trial,
                        area,
                        tree: None,
                        count: *count as usize,
                        min_volume: 0,
                        radius: f64::from(*radius),
                    };
                    // Terrain depends on the upper seed bits even without biome checks.
                    let min_volume = min_volume.unwrap_or(0) as u32;
                    conditions.push(Box::new(Cluster {
                        tree,
                        min_volume,
                        ..placed
                    }));
                    placement.push(Box::new(placed));
                    needs_world_seed |= tree.is_some() || min_volume > 0;
                }
                spec::Condition::NearbyCluster {
                    structure,
                    count,
                    radius,
                    tier,
                    min_volume,
                    ..
                } => {
                    let placed = nearby::Nearby {
                        area,
                        count: usize::from(*count),
                        radius: f64::from(*radius),
                        monument: structure == "monument",
                        tier: tier.unwrap_or(2),
                        tree: None,
                        min_volume: 0,
                    };
                    let min_volume = min_volume.unwrap_or(0);
                    conditions.push(Box::new(nearby::Nearby {
                        tree,
                        min_volume,
                        ..placed
                    }));
                    placement.push(Box::new(placed));
                    needs_world_seed |= tree.is_some() || min_volume > 0;
                }
                spec::Condition::MonumentCluster { tier, radius, .. } => {
                    let blocks = monument::REGION_BLOCKS;
                    if touched_regions(area, blocks)
                        .iter()
                        .any(|[lo, hi]| hi - lo < 1)
                    {
                        return Err(format!(
                            "area too small for monument_cluster: must cross a {blocks}-block region border on both axes"
                        ));
                    }
                    let placed = monument::Cluster {
                        area,
                        radius: *radius,
                        min_tier: *tier as u8,
                        tree: None,
                    };
                    conditions.push(Box::new(monument::Cluster { tree, ..placed }));
                    placement.push(Box::new(placed));
                    needs_world_seed |= tree.is_some();
                }
                spec::Condition::LowYHut {
                    max_avg_y, radius, ..
                } => {
                    let area = Area {
                        min: area.min.map(|v| v.max(-radius)),
                        max: area.max.map(|v| v.min(*radius)),
                    };
                    placement.push(Box::new(Structure { area, tree: None }));
                    conditions.push(Box::new(LowYHut {
                        area,
                        tree,
                        max_avg_y: *max_avg_y,
                    }));
                    needs_world_seed = true;
                }
                spec::Condition::GeodeCluster {
                    center,
                    radius,
                    min_geodes,
                    ..
                } => {
                    conditions.push(Box::new(geode::GeodeCluster {
                        center: *center,
                        radius: *radius,
                        min_geodes: *min_geodes,
                    }));
                    needs_world_seed = true;
                }
                spec::Condition::FortressCrossroads {
                    min_crossroads,
                    biome,
                    biome_clear_radius,
                    ..
                } => {
                    // Placement, generation and legacy Nether noise all use only 48 seed bits.
                    let query = fortress::Crossroads {
                        area,
                        minimum: *min_crossroads as usize,
                        biome: biome.clone(),
                        radius: biome_clear_radius.unwrap_or(0),
                    };
                    placement.push(Box::new(query.clone()));
                    conditions.push(Box::new(query));
                }
                spec::Condition::BiomesPresent {
                    center,
                    radius,
                    scale,
                    y,
                    biomes,
                    exclude,
                    ..
                } => {
                    let wanted = biome_ids(biomes, exclude, version_tree, &spec.version)?;
                    // Same square as `map` draws; spec already rejected sides above 4096.
                    let side = 2 * u64::from(*radius).div_ceil(*scale as u64) + 1;
                    let side =
                        u32::try_from(side).map_err(|_| "invalid radius: too large for scale")?;
                    let view = map::View::centred(center[0], center[1], side, side, *scale, *y)
                        .map_err(|_| "biomes_present: center too close to the block range edge")?;
                    conditions.push(Box::new(BiomesPresent {
                        tree: version_tree,
                        wanted,
                        view,
                        center: *center,
                        radius: *radius,
                    }));
                    needs_world_seed = true;
                }
            }
        }
        Ok(Self {
            conditions,
            placement,
            needs_world_seed,
        })
    }

    /// Like `search_from` starting at the range start, with no checkpoint.
    /// Adds each seed tested to `checked` and ends with Ok once `cancel` is set.
    /// `structure_range` tests 48-bit structure seeds, so `checked` counts those.
    pub fn search_with(
        &self,
        seeds: &Seeds,
        checked: &AtomicU64,
        cancel: &AtomicBool,
        hit: impl Fn(Hit) -> io::Result<()> + Send + Sync,
    ) -> io::Result<()> {
        let ([start, _], _) = range_of(seeds)?;
        self.search_from(seeds, start, checked, cancel, hit, |_| Ok(()))
    }

    /// Tests the range from seed `from` up, in waves of blocks. After each whole wave, with its
    /// hits already sent to `hit`, calls `wave_done` with the seed to resume from.
    /// Stops at the first error `hit` or `wave_done` returns (e.g. a closed stdout) and returns it.
    pub fn search_from(
        &self,
        seeds: &Seeds,
        from: i64,
        checked: &AtomicU64,
        cancel: &AtomicBool,
        hit: impl Fn(Hit) -> io::Result<()> + Send + Sync,
        mut wave_done: impl FnMut(i64) -> io::Result<()>,
    ) -> io::Result<()> {
        let ([_, end], structure) = range_of(seeds)?;
        // Publish counts at hits and block boundaries to keep the hot path local.
        const BLOCK: i128 = 4096;
        // With sister expansion, a chunk's placement checks run in parallel, then each survivor's
        // 65536 sisters run in parallel, survivors in seed order. `next` then never passes
        // a seed whose work is unfinished.
        let sisters = structure && self.needs_world_seed;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(seeds.threads)
            .build()
            .map_err(io::Error::other)?;
        // Waves keep the checkpoint close to the work done: 16 blocks per thread.
        let wave = pool.current_num_threads() as i128 * 16 * BLOCK;
        let end = i128::from(end);
        let mut lo = i128::from(from);
        while lo < end && !cancel.load(Ordering::Relaxed) {
            if sisters {
                let hi = (lo + BLOCK).min(end);
                let survivors: Vec<i64> = pool.install(|| {
                    (lo as i64..hi as i64)
                        .into_par_iter()
                        .filter(|&seed| {
                            !cancel.load(Ordering::Relaxed)
                                && passes(&self.placement, &SeedCtx::with_cancel(seed, cancel))
                        })
                        .collect()
                });
                // Cancel leaves the placement list partial, so the chunk is not counted or reported.
                if cancel.load(Ordering::Relaxed) {
                    return Ok(());
                }
                checked.fetch_add((hi - lo) as u64, Ordering::Relaxed);
                let mut next = lo;
                for seed in survivors {
                    pool.install(|| self.sisters(seed, cancel).try_for_each(&hit))?;
                    // Cancellation leaves this survivor unfinished.
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    next = i128::from(seed) + 1;
                    wave_done(next as i64)?;
                }
                if next < hi {
                    wave_done(hi as i64)?;
                }
                lo = hi;
                continue;
            }
            let hi = (lo + wave).min(end);
            let blocks = (hi - lo + BLOCK - 1) / BLOCK;
            let run = |index: u64| {
                let first = lo + i128::from(index) * BLOCK;
                let last = (first + BLOCK).min(hi);
                let conditions = if structure {
                    &self.placement
                } else {
                    &self.conditions
                };
                let mut tested = 0u64;
                for seed in first as i64..last as i64 {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    tested += 1;
                    if passes(conditions, &SeedCtx::with_cancel(seed, cancel)) {
                        checked.fetch_add(tested, Ordering::Relaxed);
                        tested = 0;
                        hit(Hit {
                            seed,
                            sisters_all: structure,
                        })?;
                    }
                }
                checked.fetch_add(tested, Ordering::Relaxed);
                Ok::<_, io::Error>(())
            };
            pool.install(|| {
                (0..blocks as u64)
                    .into_par_iter()
                    .take_any_while(|_| !cancel.load(Ordering::Relaxed))
                    .try_for_each(run)
            })?;
            // A cancelled block leaves the entire wave open for replay.
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            wave_done(hi as i64)?;
            lo = hi;
        }
        Ok(())
    }

    /// Read bounded waves, testing placements and world seeds in parallel.
    /// Emit in input order, including duplicate seeds. `prepare` runs in
    /// parallel per hit; `hit` gets its result in that same order (one pair,
    /// since the two work together). Blank lines
    /// count for the resume position (lines consumed), but never for search progress.
    pub fn search_rows<P: Send>(
        &self,
        threads: usize,
        mut rows: impl Iterator<Item = io::Result<Option<pool::SeedRow>>>,
        checked: &AtomicU64,
        cancel: &AtomicBool,
        (prepare, mut hit): (
            impl Fn(&Hit) -> P + Sync,
            impl FnMut(Hit, P, &str) -> io::Result<()>,
        ),
        mut line_done: impl FnMut(i64) -> io::Result<()>,
    ) -> io::Result<()> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(io::Error::other)?;
        let mut consumed = 0;
        while !cancel.load(Ordering::Relaxed) {
            let wave = rows.by_ref().take(256).collect::<io::Result<Vec<_>>>()?;
            if wave.is_empty() {
                break;
            }
            let passed: Vec<bool> = pool.install(|| {
                wave.par_iter()
                    .map(|row| {
                        row.as_ref().is_some_and(|row| {
                            let conditions = if row.structure {
                                &self.placement
                            } else {
                                &self.conditions
                            };
                            !cancel.load(Ordering::Relaxed)
                                && passes(conditions, &SeedCtx::with_cancel(row.seed, cancel))
                        })
                    })
                    .collect()
            });
            for (row, passed) in wave.into_iter().zip(passed) {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(());
                }
                if let Some(row) = row {
                    checked.fetch_add(1, Ordering::Relaxed);
                    if passed && row.structure && self.needs_world_seed {
                        // Collect only one family at a time, in upper-bit order.
                        let sisters =
                            pool.install(|| self.sisters(row.seed, cancel).collect::<Vec<_>>());
                        // collect keeps sister order while the preparation runs in parallel.
                        // shortcut: holds a whole family's prepared matches (up to 65536 sisters) before printing; stream in chunks if memory shows up in runs.
                        let prepared: Vec<(Hit, P)> = pool.install(|| {
                            sisters
                                .into_par_iter()
                                .map(|sister| {
                                    let found = prepare(&sister);
                                    (sister, found)
                                })
                                .collect()
                        });
                        for (sister, found) in prepared {
                            if cancel.load(Ordering::Relaxed) {
                                return Ok(());
                            }
                            hit(sister, found, &row.input)?;
                        }
                    } else if passed {
                        let target = Hit {
                            seed: row.seed,
                            sisters_all: row.structure,
                        };
                        let found = prepare(&target);
                        hit(target, found, &row.input)?;
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    return Ok(());
                }
                consumed += 1;
                line_done(consumed)?;
            }
        }
        Ok(())
    }

    /// Parallel check shared by structure ranges and individual structure seeds.
    fn sisters(&self, seed: i64, cancel: &AtomicBool) -> impl ParallelIterator<Item = Hit> {
        (0..65536i64).into_par_iter().filter_map(move |u| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let world = (u << 48) | seed;
            let ctx = SeedCtx::with_cancel(world, cancel);
            self.conditions
                .iter()
                .all(|c| c.placement_only() || !c.find(&ctx, Limit::One).is_empty())
                .then_some(Hit {
                    seed: world,
                    sisters_all: false,
                })
        })
    }

    pub fn locate(&self, seed: i64) -> impl Iterator<Item = (usize, Match)> {
        self.locate_with_cancel(seed, &NEVER_CANCEL, true)
    }

    /// Like `locate`, but allow search to stop inside a large scan. Discard
    /// partial results if cancellation was requested during iteration.
    /// Without `detail`, cluster matches leave `volume` and `afk` as None;
    /// `min_volume` filters still apply.
    pub fn locate_with_cancel<'a>(
        &'a self,
        seed: i64,
        cancel: &'a AtomicBool,
        detail: bool,
    ) -> impl Iterator<Item = (usize, Match)> + 'a {
        let mut ctx = SeedCtx::with_cancel(seed, cancel);
        ctx.detail = detail;
        self.conditions
            .iter()
            .enumerate()
            .flat_map(move |(index, condition)| {
                condition
                    .find(&ctx, Limit::All)
                    .into_iter()
                    .map(move |hit| (index, hit))
            })
    }
}

/// The searched range and whether it holds 48-bit structure seeds.
pub fn range_of(seeds: &Seeds) -> io::Result<([i64; 2], bool)> {
    match (seeds.range, seeds.structure_range) {
        (Some(range), None) => Ok((range, false)),
        (None, Some(range)) => Ok((range, true)),
        _ => Err(io::Error::other("seeds needs range or structure_range")),
    }
}

fn passes(conditions: &[Box<dyn Condition>], ctx: &SeedCtx) -> bool {
    conditions
        .iter()
        .all(|c| !c.find(ctx, Limit::One).is_empty())
}

const REGION_BLOCKS: i32 = 16 * SWAMP_HUT.spacing;

/// Regions the area touches, per axis (x, z), as inclusive [lo, hi].
fn touched_regions(area: Area, blocks: i32) -> [[i32; 2]; 2] {
    let region = |block: i32| block.div_euclid(blocks);
    [0, 1].map(|axis| [region(area.min[axis]), region(area.max[axis])])
}

fn inside(area: Area, [x, z]: [i32; 2]) -> bool {
    (area.min[0]..=area.max[0]).contains(&x) && (area.min[1]..=area.max[1]).contains(&z)
}

fn windows(regions: [[i32; 2]; 2], width: i32) -> impl Iterator<Item = [i32; 2]> {
    let [[min_x, max_x], [min_z, max_z]] = regions;
    (min_x..=max_x - (width - 1))
        .flat_map(move |x| (min_z..=max_z - (width - 1)).map(move |z| [x, z]))
}

fn hut(seed: i64, rx: i32, rz: i32) -> [i32; 2] {
    let (cx, cz) = SWAMP_HUT.chunk_in_region(seed, rx, rz);
    [cx.wrapping_mul(16), cz.wrapping_mul(16)]
}

/// Hut chunk origins in `area` that pass the swamp check when `tree` is Some, in region scan order.
fn huts_matching<'a>(
    ctx: &'a SeedCtx<'_>,
    area: Area,
    tree: Option<Tree>,
) -> impl Iterator<Item = [i32; 2]> + 'a {
    windows(touched_regions(area, REGION_BLOCKS), 1)
        .take_while(|_| !ctx.cancelled())
        .map(|[rx, rz]| hut(ctx.seed, rx, rz))
        .filter(move |&point| inside(area, point))
        .filter(move |&point| tree.is_none_or(|tree| ctx.is_swamp(tree, point)))
}

/// Every hut origin in `area` (swamp only when `tree` is Some), sorted by x then z.
pub fn huts_in(seed: i64, tree: Option<Tree>, area: Area) -> Vec<[i32; 2]> {
    let ctx = SeedCtx::new(seed);
    let mut huts: Vec<_> = huts_matching(&ctx, area, tree).collect();
    huts.sort();
    huts
}

/// Inclusive [min, max] block box of each hut origin from [`huts_in`], aligned to its ground height.
pub fn hut_boxes(seed: i64, huts: &[[i32; 2]]) -> Vec<[[i32; 3]; 2]> {
    let sampler = lowy::Sampler::new(seed, lowy::Version::V1_21);
    huts.iter()
        .map(|&[x, z]| sampler.phase2(x, z).hut_box([x, z]))
        .collect()
}

/// Best AFK spot over the 2 to 4 `boxes` (from [`hut_boxes`]) that can share one 128
/// sphere: ([x, y, z], spawnable blocks). With `at` the player stands at that block column and only
/// the height is searched. None when no two huts are within reach of each other.
pub fn hut_afk(boxes: &[[[i32; 3]; 2]], at: Option<[i32; 2]>) -> Option<([i32; 3], u32)> {
    // Two boxes can share a sphere only when their nearest blocks are at most 256 apart.
    let near: Vec<Vec<bool>> = boxes
        .iter()
        .map(|a| {
            boxes
                .iter()
                .map(|b| {
                    let gap = |i: usize| {
                        i64::from(a[0][i] - b[1][i])
                            .max(i64::from(b[0][i] - a[1][i]))
                            .max(0)
                    };
                    gap(0).pow(2) + gap(1).pow(2) + gap(2).pow(2) <= 256 * 256
                })
                .collect()
        })
        .collect();
    // Extends `chosen` with higher indices that are near every member, visiting each group of 2 to 4
    // that no hut can join: adding a hut never lowers the score, so subsets of those cannot win.
    fn grow(near: &[Vec<bool>], chosen: &mut Vec<usize>, visit: &mut dyn FnMut(&[usize])) {
        let can_join = |chosen: &[usize]| {
            (0..near.len()).any(|k| !chosen.contains(&k) && chosen.iter().all(|&j| near[j][k]))
        };
        if chosen.len() >= 2 && (chosen.len() == 4 || !can_join(chosen)) {
            visit(chosen);
        }
        if chosen.len() == 4 {
            return;
        }
        let start = chosen.last().map_or(0, |&last| last + 1);
        for i in start..near.len() {
            if chosen.iter().all(|&j| near[j][i]) {
                chosen.push(i);
                grow(near, chosen, visit);
                chosen.pop();
            }
        }
    }
    let mut best: Option<([i32; 3], u32)> = None;
    grow(&near, &mut Vec::new(), &mut |group| {
        let group: Vec<_> = group.iter().map(|&i| boxes[i]).collect();
        let (blocks, point) = match at {
            Some(column) => afk::volume_at(&group, column),
            None => afk::subset_volume(&group),
        };
        if best.is_none_or(|(_, b)| blocks > b) {
            best = Some((point, blocks));
        }
    });
    best
}

struct Structure {
    area: Area,
    tree: Option<Tree>,
}

impl Condition for Structure {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        huts_matching(ctx, self.area, self.tree)
            .map(|[x, z]| Match::Structure { x, z })
            .take(limit.max_matches())
            .collect()
    }
}

struct LowYHut {
    area: Area,
    tree: Option<Tree>,
    max_avg_y: i32,
}

impl Condition for LowYHut {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        // Phase 1 targets swamp huts at avg_y <= -40 (oracle ladder floor in -50..=-40).
        // Run it before cubiomes swamp checks and phase 2 so wide scans skip >99.99% of huts
        // without constructing biome noise or carver/aquifer tables.
        let phase1_height = self
            .tree
            .and_then(|_| (self.max_avg_y <= -40).then(|| self.max_avg_y.clamp(-50, -40)));
        let max_matches = limit.max_matches();
        let mut matches = Vec::new();
        let mut push_candidate = |[x, z]: [i32; 2]| -> bool {
            if let Some(tree) = self.tree
                && !ctx.is_swamp(tree, [x, z])
            {
                return false;
            }
            // Phase 2 already truncates the footprint average to a whole block.
            // Same gate as the lowy filter: a fully flooded footprint is no usable hut.
            let footprint = ctx.terrain().phase2(x, z);
            if footprint.accepts(self.max_avg_y) {
                matches.push(Match::LowYHut {
                    x,
                    z,
                    avg_y: f64::from(footprint.avg_y),
                });
                return matches.len() >= max_matches;
            }
            false
        };

        let mut iter = windows(touched_regions(self.area, REGION_BLOCKS), 1)
            .take_while(|_| !ctx.cancelled())
            .map(|[rx, rz]| hut(ctx.seed, rx, rz))
            .filter(|&point| inside(self.area, point));

        if let Some(h) = phase1_height {
            let terrain = ctx.terrain();
            let mut batch = [[0i32; 2]; 4];
            let mut len = 0usize;
            for point in iter {
                batch[len] = point;
                len += 1;
                if len == 4 {
                    let mask = terrain.phase1_batch4(batch, h);
                    for i in 0..4 {
                        if mask[i] && push_candidate(batch[i]) {
                            return matches;
                        }
                    }
                    len = 0;
                }
            }
            for &point in &batch[..len] {
                if terrain.phase1(point[0], point[1], h).pass && push_candidate(point) {
                    return matches;
                }
            }
        } else {
            for point in &mut iter {
                if push_candidate(point) {
                    return matches;
                }
            }
        }
        matches
    }
}

struct Cluster {
    trial: bool,
    area: Area,
    tree: Option<Tree>,
    count: usize,
    min_volume: u32,
    radius: f64,
}

impl Cluster {
    fn fitting_circle(&self, points: &[[i32; 2]]) -> Option<cluster::Circle> {
        if points.len() < self.count {
            return None;
        }
        let circle = cluster::smallest_circle(points, self.count);
        (circle.radius <= self.radius).then_some(circle)
    }
}

impl Condition for Cluster {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        // Overlapping windows share up to 2 regions, so only a pair can repeat; a single hit never does.
        let dedupe = self.count == 2 && matches!(limit, Limit::All);
        let mut seen_pairs = HashSet::new();
        let blocks = if self.trial {
            trial::REGION_BLOCKS
        } else {
            REGION_BLOCKS
        };
        let position = if self.trial { trial::position } else { hut };
        windows(touched_regions(self.area, blocks), 2)
            .take_while(|_| !ctx.cancelled())
            .filter_map(|[x, z]| {
                let mut points = [[0; 2]; 4];
                let mut len = 0;
                for [rx, rz] in [[x, z], [x + 1, z], [x, z + 1], [x + 1, z + 1]] {
                    let point = position(ctx.seed, rx, rz);
                    if inside(self.area, point) {
                        points[len] = point;
                        len += 1;
                    }
                }
                // Removing points cannot improve the minimum radius for a fixed count.
                let mut circle = self.fitting_circle(&points[..len])?;
                if let Some(tree) = self.tree {
                    // A different subset may win, so check the whole window in scan order.
                    let mut kept = 0;
                    for i in 0..len {
                        let viable = if self.trial {
                            trial::viable(ctx.seed, ctx.noise(), tree, points[i])
                        } else {
                            ctx.is_swamp(tree, points[i])
                        };
                        if viable {
                            points[kept] = points[i];
                            kept += 1;
                        }
                    }
                    circle = self.fitting_circle(&points[..kept])?;
                }
                if dedupe {
                    let mut pair = [circle.points[0], circle.points[1]];
                    pair.sort();
                    if !seen_pairs.insert(pair) {
                        return None;
                    }
                }
                // Existence checks only need terrain when filtering on volume; full listings only when printed.
                let mut volume = None;
                let mut afk = None;
                if !self.trial
                    && self.count == 4
                    && (self.min_volume > 0 || (matches!(limit, Limit::All) && ctx.detail))
                {
                    let sampler = ctx.terrain();
                    let boxes = circle
                        .points
                        .map(|[x, z]| sampler.phase2(x, z).hut_box([x, z]));
                    let (score, point) = afk::spawn_volume(&boxes);
                    if score < self.min_volume {
                        return None;
                    }
                    volume = Some(score);
                    afk = Some(point);
                }
                Some(Match::Cluster {
                    volume,
                    afk,
                    window: [x, z],
                    radius: (circle.radius * 10.0).round() / 10.0,
                    center: circle.center,
                    members: circle.points[..self.count].to_vec(),
                })
            })
            .take(limit.max_matches())
            .collect()
    }
}

/// Ids a `biomes_present` condition must find: the listed names or every leaf of `tree`, minus `exclude`.
/// A listed id must be a leaf of `tree`, or it could never be found.
fn biome_ids(
    biomes: &spec::Biomes,
    exclude: &[String],
    tree: Tree,
    version: &str,
) -> Result<Vec<Biome>, String> {
    let leaves = tree.leaves();
    let mut wanted = match biomes {
        spec::Biomes::All(_) => leaves.clone(),
        spec::Biomes::List(names) => names
            .iter()
            .map(|name| {
                let biome = Biome::from_name(name)
                    .ok_or_else(|| format!("biome {name:?} is not an overworld biome"))?;
                if !leaves.contains(&biome) {
                    return Err(format!(
                        "biome {name:?} does not generate in version {version}"
                    ));
                }
                Ok(biome)
            })
            .collect::<Result<_, String>>()?,
    };
    // An excluded name outside the overworld is harmless: it can never be found anyway.
    let excluded: Vec<Biome> = exclude.iter().filter_map(|n| Biome::from_name(n)).collect();
    wanted.retain(|biome| !excluded.contains(biome));
    wanted.sort();
    wanted.dedup();
    if wanted.is_empty() {
        return Err("biomes_present: nothing left to find after exclude".into());
    }
    Ok(wanted)
}

/// Samples the view's pixels inside the disc, row by row, as `map` does.
struct BiomesPresent {
    tree: Tree,
    wanted: Vec<Biome>,
    view: map::View,
    center: [i32; 2],
    radius: u32,
}

impl Condition for BiomesPresent {
    fn find(&self, ctx: &SeedCtx, _limit: Limit) -> Vec<Match> {
        let noise = ctx.noise();
        let view = &self.view;
        let qy = view.y.div_euclid(4);
        let [cx, cz] = self.center.map(i64::from);
        let radius2 = i64::from(self.radius).pow(2);
        let mut seen = [false; 256];
        let mut missing = self.wanted.len();
        for j in 0..view.h as usize {
            if ctx.cancelled() {
                return Vec::new();
            }
            let qz = map::quart(view.z0, view.scale, j);
            for i in 0..view.w as usize {
                let qx = map::quart(view.x0, view.scale, i);
                let dx = 4 * i64::from(qx) - cx;
                let dz = 4 * i64::from(qz) - cz;
                if dx * dx + dz * dz > radius2 {
                    continue;
                }
                let biome = self.tree.biome(&noise.climate(qx, qy, qz));
                if self.wanted.contains(&biome) && !seen[usize::from(biome.0)] {
                    seen[usize::from(biome.0)] = true;
                    missing -= 1;
                    if missing == 0 {
                        return vec![Match::Biomes {
                            center: self.center,
                            radius: self.radius,
                            found: self.wanted.len(),
                        }];
                    }
                }
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn cluster_only_initializes_noise_after_a_geometry_match() {
        let ctx = SeedCtx::new(0);
        let mut cluster = Cluster {
            trial: false,
            area: cluster_spec(0, 1023).area,
            count: 2,
            min_volume: 0,
            radius: 0.0,
            tree: biome::Tree::for_version("1.21.4"),
        };
        assert!(cluster.find(&ctx, Limit::One).is_empty());
        assert!(ctx.noise.get().is_none());
        cluster.radius = 2000.0;
        cluster.find(&ctx, Limit::One);
        assert!(ctx.noise.get().is_some());
    }

    #[test]
    fn every_supported_version_has_a_biome_tree() {
        for version in spec::VERSIONS {
            assert!(Tree::for_version(version).is_some(), "{version}");
        }
    }

    #[test]
    fn inclusive_negative_bounds_override_and_search_intersection() {
        let spec = spec::parse(
            r#"
            version = "1.21"
            biome_check = false
            seeds = { range = [0, 1], threads = 1 }
            area = { min = [-480, -144], max = [-480, -144] }
            [[condition]]
            type = "structure"
            structure = "swamp_hut"
            [[condition]]
            type = "structure"
            structure = "swamp_hut"
            area = { min = [-479, -144], max = [-1, -1] }
        "#,
        )
        .unwrap();
        let engine = Engine::new(&spec).unwrap();
        let indices: Vec<_> = engine.locate(0).map(|(index, _)| index).collect();
        assert_eq!(indices, [0]);
        let hits = Mutex::new(Vec::new());
        engine
            .search_with(
                spec.seeds.as_ref().unwrap(),
                &AtomicU64::new(0),
                &AtomicBool::new(false),
                |hit| {
                    hits.lock().unwrap().push(hit.seed);
                    Ok(())
                },
            )
            .unwrap();
        assert!(hits.into_inner().unwrap().is_empty());
    }

    #[test]
    fn placement_ignores_the_upper_16_bits() {
        let area = Area {
            min: [-4096, -4096],
            max: [4095, 4095],
        };
        let placement = |seed: i64| {
            let found = Structure { area, tree: None }.find(&SeedCtx::new(seed), Limit::All);
            found
                .into_iter()
                .map(|hit| match hit {
                    Match::Structure { x, z } => [x, z],
                    _ => panic!("structure condition returned another match"),
                })
                .collect::<Vec<_>>()
        };
        for s in [0, 2, 13] {
            assert!(!placement(s).is_empty(), "{s}");
            for u in [1i64, 5, 32768, 65535] {
                let world = (u << 48) | s;
                assert_eq!(world < 0, u >= 32768, "u={u}");
                assert_eq!(placement(world), placement(s), "u={u} s={s}");
            }
        }
    }

    #[test]
    fn needs_world_seed_follows_biome_check_and_biomes_present() {
        const STRUCTURE: &str = "[[condition]]\ntype = \"structure\"\nstructure = \"swamp_hut\"";
        const CLUSTER: &str = "[[condition]]\ntype = \"structure_cluster\"\n\
            structure = \"swamp_hut\"\ncount = 2\nradius = 2000";
        const BIOMES: &str = "[[condition]]\ntype = \"biomes_present\"\n\
            center = [0, 0]\nradius = 512\nbiomes = \"all\"";
        const GEODE: &str = "[[condition]]\ntype = \"geode_cluster\"\n\
            center = [0, 0]\nradius = 512\nmin_geodes = 18";
        let needs = |biome_check: bool, condition: &str| {
            let spec = spec::parse(&format!(
                "version = \"1.21.4\"\nbiome_check = {biome_check}\n\
                 area = {{ min = [0, 0], max = [1024, 1024] }}\n{condition}"
            ))
            .unwrap();
            Engine::new(&spec).unwrap().needs_world_seed
        };
        assert!(needs(true, STRUCTURE));
        assert!(needs(true, CLUSTER));
        assert!(!needs(false, STRUCTURE));
        assert!(!needs(false, CLUSTER));
        assert!(needs(false, BIOMES));
        assert!(needs(true, BIOMES));
        assert!(needs(false, GEODE));
        assert!(needs(true, GEODE));
    }

    fn cluster_spec(min: i32, max: i32) -> Spec {
        spec::parse(&format!(
            r#"
            version = "1.21"
            biome_check = false
            area = {{ min = [{min}, {min}], max = [{max}, {max}] }}
            [[condition]]
            type = "structure_cluster"
            structure = "swamp_hut"
            count = 2
            radius = 2000
        "#
        ))
        .unwrap()
    }

    #[test]
    fn cluster_members_stay_inside_unaligned_area() {
        // Excludes the origin, so an unused [0, 0] slot leaking into members would fail.
        let (min, max) = (100, 1300);
        let engine = Engine::new(&cluster_spec(min, max)).unwrap();
        let hits: Vec<_> = engine.locate(0).collect();
        assert!(!hits.is_empty());
        for (_, hit) in hits {
            let Match::Cluster { members, .. } = hit else {
                panic!()
            };
            for point in members {
                assert!(point.iter().all(|v| (min..=max).contains(v)), "{point:?}");
            }
        }
    }

    #[test]
    fn cluster_rejects_area_inside_one_region_per_axis() {
        assert!(Engine::new(&cluster_spec(0, 512)).is_ok());
        assert!(
            Engine::new(&cluster_spec(0, 511))
                .err()
                .unwrap()
                .starts_with("area too small")
        );
    }

    #[test]
    fn locate_without_detail_skips_hut_volume_but_keeps_radius() {
        let spec = spec::parse(
            r#"
            version = "1.21.4"
            biome_check = false
            area = { min = [-2048, -2048], max = [2559, 2559] }
            [[condition]]
            type = "structure_cluster"
            structure = "swamp_hut"
            count = 4
            radius = 300
        "#,
        )
        .unwrap();
        let engine = Engine::new(&spec).unwrap();
        let Match::Cluster {
            volume,
            afk,
            radius,
            ..
        } = engine.locate(0).next().unwrap().1
        else {
            panic!()
        };
        assert!(volume.is_some() && afk.is_some());
        let Match::Cluster {
            volume,
            afk,
            radius: quick_radius,
            ..
        } = engine
            .locate_with_cancel(0, &NEVER_CANCEL, false)
            .next()
            .unwrap()
            .1
        else {
            panic!()
        };
        assert_eq!((volume, afk), (None, None));
        assert_eq!(quick_radius, radius);
    }

    #[test]
    fn search_stops_at_first_hit_error() {
        let spec = cluster_spec(-2048, 2047);
        let seeds = spec::Seeds {
            range: Some([0, 1_000_000]),
            structure_range: None,
            threads: 2,
        };
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let err = Engine::new(&spec)
            .unwrap()
            .search_with(&seeds, &AtomicU64::new(0), &AtomicBool::new(false), |_| {
                calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                Err(io::ErrorKind::BrokenPipe.into())
            })
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
        assert!(calls.into_inner() < 1000);
    }

    #[test]
    fn search_with_cancel_set_checks_no_hit() {
        let engine = Engine::new(&cluster_spec(-2048, 2047)).unwrap();
        let seeds = spec::Seeds {
            range: Some([0, 1000]),
            structure_range: None,
            threads: 2,
        };
        let checked = AtomicU64::new(0);
        let cancel = AtomicBool::new(true);
        let hits = std::sync::atomic::AtomicUsize::new(0);
        engine
            .search_with(&seeds, &checked, &cancel, |_| {
                hits.fetch_add(1, Ordering::Relaxed);
                Ok(())
            })
            .unwrap();
        assert_eq!(hits.into_inner(), 0);
        assert_eq!(checked.into_inner(), 0);
    }

    #[test]
    fn search_with_counts_every_seed_in_range() {
        let engine = Engine::new(&cluster_spec(-2048, 2047)).unwrap();
        let seeds = spec::Seeds {
            range: Some([0, 1000]),
            structure_range: None,
            threads: 2,
        };
        let checked = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        engine
            .search_with(&seeds, &checked, &cancel, |_| Ok(()))
            .unwrap();
        assert_eq!(checked.into_inner(), 1000);
    }

    #[test]
    fn search_with_counts_seeds_across_blocks() {
        let engine = Engine::new(&cluster_spec(-2048, 2047)).unwrap();
        // 10_001 seeds: two full blocks, then a partial one, with a negative start.
        let seeds = spec::Seeds {
            range: Some([-5000, 5001]),
            structure_range: None,
            threads: 2,
        };
        let checked = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        engine
            .search_with(&seeds, &checked, &cancel, |_| Ok(()))
            .unwrap();
        assert_eq!(checked.into_inner(), 10_001);
    }

    #[test]
    fn search_from_starts_at_next_and_reports_wave_ends() {
        let engine = Engine::new(&cluster_spec(-2048, 2047)).unwrap();
        let seeds = spec::Seeds {
            range: Some([0, 1000]),
            structure_range: None,
            threads: 2,
        };
        let checked = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        let mut ends = Vec::new();
        engine
            .search_from(
                &seeds,
                300,
                &checked,
                &cancel,
                |_| Ok(()),
                |next| {
                    ends.push(next);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(checked.into_inner(), 700);
        assert_eq!(ends, [1000]);
    }

    #[test]
    fn cancel_on_first_hit_stops_inside_a_block() {
        let engine = Engine::new(&cluster_spec(-512, 511)).unwrap();
        let seeds = spec::Seeds {
            range: Some([0, 4096]),
            structure_range: None,
            threads: 1,
        };
        let checked = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        let counts = Mutex::new(Vec::new());
        engine
            .search_with(&seeds, &checked, &cancel, |_| {
                counts.lock().unwrap().push(checked.load(Ordering::Relaxed));
                cancel.store(true, Ordering::Relaxed);
                Ok(())
            })
            .unwrap();
        assert_eq!(checked.into_inner(), 1);
        assert_eq!(counts.into_inner().unwrap(), [1]);
    }

    #[test]
    fn cancel_inside_hit_skips_wave_done() {
        let engine = Engine::new(&cluster_spec(-2048, 2047)).unwrap();
        let seeds = spec::Seeds {
            range: Some([0, 1000]),
            structure_range: None,
            threads: 2,
        };
        let cancel = AtomicBool::new(false);
        let hits = std::sync::atomic::AtomicUsize::new(0);
        let mut ends = Vec::new();
        engine
            .search_from(
                &seeds,
                0,
                &AtomicU64::new(0),
                &cancel,
                |_| {
                    hits.fetch_add(1, Ordering::Relaxed);
                    cancel.store(true, Ordering::Relaxed);
                    Ok(())
                },
                |next| {
                    ends.push(next);
                    Ok(())
                },
            )
            .unwrap();
        // The wave must contain a hit, or the test would pass without exercising the cancel.
        assert!(hits.into_inner() > 0);
        assert!(ends.is_empty());
    }

    #[test]
    #[cfg_attr(
        debug_assertions,
        ignore = "about 50 s in debug; run with cargo test --release -- --include-ignored"
    )]
    fn sister_waves_resume_in_order_and_match_plain_search() {
        // Seeds 823 and 824 pass placement here, so one chunk holds two survivors; a small area
        // keeps the sisters' biome checks rare, so the test stays fast in debug builds.
        let spec = spec::parse(
            r#"
            version = "1.21.4"
            area = { min = [0, 0], max = [15, 15] }
            [[condition]]
            type = "structure"
            structure = "swamp_hut"
        "#,
        )
        .unwrap();
        let engine = Engine::new(&spec).unwrap();
        let seeds = spec::Seeds {
            range: None,
            structure_range: Some([823, 825]),
            threads: 0,
        };
        let plain = Mutex::new(Vec::new());
        engine
            .search_with(&seeds, &AtomicU64::new(0), &AtomicBool::new(false), |hit| {
                plain.lock().unwrap().push(hit.seed);
                Ok(())
            })
            .unwrap();
        let found = Mutex::new(Vec::new());
        let mut ends = Vec::new();
        engine
            .search_from(
                &seeds,
                823,
                &AtomicU64::new(0),
                &AtomicBool::new(false),
                |hit| {
                    found.lock().unwrap().push(hit.seed);
                    Ok(())
                },
                |next| {
                    ends.push(next);
                    Ok(())
                },
            )
            .unwrap();
        // Each survivor resumes the checkpoint after itself; seed 824 is the last one, so the end is 825.
        assert_eq!(ends, [824, 825]);
        let mut plain = plain.into_inner().unwrap();
        let mut found = found.into_inner().unwrap();
        plain.sort();
        found.sort();
        assert!(!plain.is_empty());
        assert_eq!(found, plain);
    }

    #[test]
    fn huts_in_lists_seed_zero_huts_sorted() {
        let area = Area {
            min: [-4096, -4096],
            max: [4095, 4095],
        };
        let huts = huts_in(0, Tree::for_version("1.21.4"), area);
        assert_eq!(
            huts,
            [
                [-2400, -2752],
                [-2320, -2544],
                [-1952, -2896],
                [-1824, 304],
                [-1680, 784]
            ]
        );
    }

    #[test]
    fn biomes_present_accepts_spec() {
        let spec = spec::parse(
            r#"
            version = "1.20"
            area = { min = [0, 0], max = [1, 1] }
            [[condition]]
            type = "biomes_present"
            center = [0, 0]
            radius = 20
            biomes = "all"
        "#,
        )
        .unwrap();
        assert!(Engine::new(&spec).is_ok());
    }

    fn biomes_spec(biomes: &str, exclude: &str) -> Spec {
        spec::parse(&format!(
            r#"
            version = "1.21.4"
            biome_check = false
            area = {{ min = [0, 0], max = [1, 1] }}
            [[condition]]
            type = "biomes_present"
            center = [0, 0]
            radius = 512
            scale = 16
            biomes = {biomes}
            exclude = {exclude}
        "#
        ))
        .unwrap()
    }

    #[test]
    fn biomes_present_finds_all_listed_biomes_in_disc() {
        let engine = Engine::new(&biomes_spec(
            r#"["ocean", "beach", "lukewarm_ocean"]"#,
            "[]",
        ))
        .unwrap();
        let hits: Vec<_> = engine.locate(0).collect();
        assert_eq!(hits.len(), 1);
        let Match::Biomes { found, .. } = &hits[0].1 else {
            panic!()
        };
        assert_eq!(*found, 3);
    }

    #[test]
    fn biomes_present_needs_every_listed_biome() {
        let engine = Engine::new(&biomes_spec(
            r#"["ocean", "lukewarm_ocean", "desert"]"#,
            "[]",
        ))
        .unwrap();
        assert!(engine.locate(0).next().is_none());
    }

    #[test]
    fn biomes_present_rejects_biome_the_version_never_makes() {
        let spec = spec::parse(
            r#"
            version = "1.20"
            area = { min = [0, 0], max = [1, 1] }
            [[condition]]
            type = "biomes_present"
            center = [0, 0]
            radius = 512
            scale = 16
            biomes = ["pale_garden"]
        "#,
        )
        .unwrap();
        let err = Engine::new(&spec).err().unwrap();
        assert_eq!(
            err,
            r#"biome "pale_garden" does not generate in version 1.20"#
        );
    }

    #[test]
    fn biomes_present_rejects_centre_at_block_range_edge() {
        let spec = spec::parse(
            r#"
            version = "1.21.4"
            area = { min = [0, 0], max = [1, 1] }
            [[condition]]
            type = "biomes_present"
            center = [-2147483600, 0]
            radius = 512
            scale = 16
            biomes = "all"
        "#,
        )
        .unwrap();
        let err = Engine::new(&spec).err().unwrap();
        assert_eq!(
            err,
            "biomes_present: center too close to the block range edge"
        );
    }

    #[test]
    fn biomes_present_rejects_empty_wanted_set() {
        let err = Engine::new(&biomes_spec(
            r#"["ocean"]"#,
            r#"["ocean", "nether_wastes"]"#,
        ))
        .err()
        .unwrap();
        assert_eq!(err, "biomes_present: nothing left to find after exclude");
    }

    #[test]
    fn low_y_hut_skips_biome_noise_when_phase1_rejects_all() {
        let cond = LowYHut {
            area: Area {
                min: [-50_000, -50_000],
                max: [50_000, 50_000],
            },
            tree: Some(Tree::for_version("1.21.4").unwrap()),
            max_avg_y: -40,
        };
        let ctx = SeedCtx::new(0);
        assert!(cond.find(&ctx, Limit::All).is_empty());
        assert!(
            ctx.noise.get().is_none(),
            "phase1 rejected every hut, so biome noise must stay uninitialized"
        );
    }
}

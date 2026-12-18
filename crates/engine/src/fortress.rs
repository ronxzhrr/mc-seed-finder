use super::{Condition, Limit, Match, SeedCtx, inside, windows};
use nether::{COMPLEX, Nether, Piece, placed_pieces};
use spec::Area;
use std::{cmp::Reverse, collections::HashMap};

#[derive(Clone)]
pub(super) struct Crossroads {
    pub area: Area,
    pub minimum: usize,
    pub biome: Option<String>,
    pub radius: u32,
}

// Each start can reach 112 blocks to a doorway plus a piece up to 19 blocks long.
const MAX_JOIN_DISTANCE: u32 = 2 * (112 + 19) + 1;

fn adjacent(a: &Piece, b: &Piece) -> bool {
    (0..3).all(|i| a.min[i] <= b.max[i] + 1 && b.min[i] <= a.max[i] + 1)
}

// Use the same connected-component calculation for fortress groups and chains.
// Visit indices in insertion order so the first member and group order stay stable.
fn components(links: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; links.len()];
    let mut groups = Vec::new();
    for i in 0..links.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut group = vec![i];
        let mut cursor = 0;
        while cursor < group.len() {
            for &j in &links[group[cursor]] {
                if !seen[j] {
                    seen[j] = true;
                    group.push(j);
                }
            }
            cursor += 1;
        }
        group.sort_unstable();
        groups.push(group);
    }
    groups
}

fn chain(cross: &[&Piece]) -> usize {
    let mut links = vec![Vec::new(); cross.len()];
    for (i, a) in cross.iter().enumerate() {
        for (j, b) in cross[..i].iter().enumerate() {
            if adjacent(a, b) {
                links[i].push(j);
                links[j].push(i);
            }
        }
    }
    components(&links).iter().map(Vec::len).max().unwrap_or(0)
}

fn clear(nether: &Nether, piece: &Piece, biome: &str, radius: u32, ctx: &SeedCtx) -> bool {
    let quarts = |axis: usize| {
        let centre = (piece.min[axis] + piece.max[axis]) >> 1;
        let r = i64::from(radius);
        ((centre - r) >> 2) as i32..=((centre + r) >> 2) as i32
    };
    quarts(0).all(|x| !ctx.cancelled() && quarts(2).all(|z| nether.biome(x, z) == biome))
}

impl Condition for Crossroads {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        let nether = Nether::new(ctx.seed);
        let region = |block: i32| block.div_euclid(16 * COMPLEX.spacing);
        let regions = [0, 1].map(|i| [region(self.area.min[i]), region(self.area.max[i])]);
        let mut starts = Vec::new();
        let mut crossings: Vec<Vec<Piece>> = Vec::new();
        let mut links: Vec<Vec<usize>> = Vec::new();
        let mut previous: HashMap<i32, (usize, Vec<Piece>)> = HashMap::new();
        let mut current = HashMap::new();
        let mut column = regions[0][0];
        for [rx, rz] in windows(regions, 1) {
            if ctx.cancelled() {
                return Vec::new();
            }
            // Only neighbouring 432-block regions can touch. Keep two columns of boxes.
            if rx != column {
                previous = std::mem::take(&mut current);
                column = rx;
            }
            let (cx, cz) = COMPLEX.chunk_in_region(ctx.seed, rx, rz);
            let (Some(x), Some(z)) = (cx.checked_mul(16), cz.checked_mul(16)) else {
                continue;
            };
            if !inside(self.area, [x, z]) || !nether.is_fortress(cx, cz) {
                continue;
            }
            let boxes = placed_pieces(ctx.seed, cx, cz);
            let i = starts.len();
            starts.push([x, z]);
            links.push(Vec::new());
            crossings.push(boxes.iter().copied().filter(Piece::crossroads).collect());
            for (j, other) in [
                previous.get(&(rz - 1)),
                previous.get(&rz),
                previous.get(&(rz + 1)),
                current.get(&(rz - 1)),
            ]
            .into_iter()
            .flatten()
            {
                let [ox, oz] = starts[*j];
                if x.abs_diff(ox) <= MAX_JOIN_DISTANCE
                    && z.abs_diff(oz) <= MAX_JOIN_DISTANCE
                    && boxes.iter().any(|a| other.iter().any(|b| adjacent(a, b)))
                {
                    links[i].push(*j);
                    links[*j].push(i);
                }
            }
            current.insert(rz, (i, boxes));
        }

        let mut matches: Vec<_> = components(&links)
            .into_iter()
            .take_while(|_| !ctx.cancelled())
            .filter_map(|group| {
                let cross: Vec<_> = group.iter().flat_map(|&i| &crossings[i]).collect();
                if cross.len() < self.minimum {
                    return None;
                }
                // Filtering changes the score, but never the group's geometry.
                let crossroads = match &self.biome {
                    None => cross.len(),
                    Some(biome) => cross
                        .iter()
                        .filter(|p| clear(&nether, p, biome, self.radius, ctx))
                        .count(),
                };
                if crossroads < self.minimum {
                    return None;
                }
                let [x, z] = starts[group[0]];
                Some(Match::Fortress {
                    x,
                    z,
                    crossroads,
                    crossroads_total: cross.len(),
                    best: false,
                    nearest: false,
                    chain: chain(&cross),
                    fortresses: group.into_iter().map(|i| starts[i]).collect(),
                })
            })
            .take(limit.max_matches())
            .collect();
        if matches!(limit, Limit::All) {
            mark_groups(&mut matches);
        }
        matches
    }
}

fn mark_groups(groups: &mut [Match]) {
    let keys = groups.iter().enumerate().filter_map(|(i, group)| {
        let Match::Fortress {
            x, z, crossroads, ..
        } = *group
        else {
            return None;
        };
        let distance = u64::from(x.unsigned_abs()).pow(2) + u64::from(z.unsigned_abs()).pow(2);
        Some((Reverse(crossroads), (distance, x, z), i))
    });
    let best = keys.clone().min();
    let nearest = keys.min_by_key(|&(_, position, _)| position);
    if let Some((_, _, i)) = best
        && let Match::Fortress { best, .. } = &mut groups[i]
    {
        *best = true;
    }
    if let Some((_, _, i)) = nearest
        && let Match::Fortress { nearest, .. } = &mut groups[i]
    {
        *nearest = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use nether::Kind;
    use std::sync::atomic::{AtomicBool, AtomicU64};

    #[test]
    fn chain_includes_corner_contacts_and_respects_height_gaps() {
        let point = |x, y, z| Piece {
            kind: Kind::Crossing,
            rot: 0,
            min: [x, y, z],
            max: [x, y, z],
        };
        let a = point(-1, 1, 1);
        let b = point(0, 2, 2);
        let c = point(1, 3, 3);
        let d = point(1, 5, 3);
        assert!(adjacent(&a, &a));
        assert!(!adjacent(&a, &c));
        assert!(!adjacent(&c, &d));
        assert_eq!(chain(&[&a, &c, &d, &b]), 3);
    }

    #[test]
    fn biome_filter_checks_the_start_even_at_radius_zero() {
        let ctx = SeedCtx::new(123456789);
        let area = Area {
            min: [-160, -304],
            max: [-160, -304],
        };
        let query = Crossroads {
            area,
            minimum: 5,
            biome: None,
            radius: 0,
        };
        assert_eq!(query.find(&ctx, Limit::All).len(), 1);
        // All four bridge crossings are in crimson forest, but the start is in Nether wastes.
        let filtered = Crossroads {
            biome: Some("crimson_forest".into()),
            ..query
        };
        assert!(filtered.find(&ctx, Limit::All).is_empty());
        let partial = Crossroads {
            minimum: 4,
            ..filtered
        };
        assert!(matches!(
            partial.find(&ctx, Limit::All).as_slice(),
            [Match::Fortress { crossroads: 4, .. }]
        ));
    }

    #[test]
    fn height_shift_separates_touching_fortresses() {
        // Raw box contact disappears after shifts +5 and -9 in heights.tsv.
        let query = Crossroads {
            area: Area {
                min: [-192, -1136],
                max: [0, -1120],
            },
            minimum: 0,
            biome: None,
            radius: 0,
        };
        let ctx = SeedCtx::new(123456789);
        assert_eq!(query.find(&ctx, Limit::All).len(), 2);
        let joined = Crossroads {
            minimum: 6,
            ..query
        };
        assert!(joined.find(&ctx, Limit::All).is_empty());
    }

    #[test]
    fn condition_area_selects_origins_before_joining_in_region_order() {
        // These two starts share a region column. The larger x comes first.
        let spec = spec::parse(
            r#"
            version = "1.21.4"
            area = { min = [0, 0], max = [0, 0] }
            seeds = { structure_range = [123456789, 123456790], threads = 1 }
            [[condition]]
            type = "fortress_crossroads"
            min_crossroads = 10
            area = { min = [528, -976], max = [640, -832] }
        "#,
        )
        .unwrap();
        let engine = Engine::new(&spec).unwrap();
        let hits: Vec<_> = engine.locate(123456789).collect();
        let [
            (
                0,
                Match::Fortress {
                    x,
                    z,
                    crossroads,
                    chain,
                    fortresses,
                    crossroads_total: 10,
                    best: true,
                    nearest: true,
                },
            ),
        ] = hits.as_slice()
        else {
            panic!("expected a single joined group");
        };
        assert_eq!((*x, *z, *crossroads, *chain), (640, -976, 10, 2));
        assert_eq!(fortresses, &[[640, -976], [528, -832]]);
        let found = AtomicBool::new(false);
        engine
            .search_with(
                spec.seeds.as_ref().unwrap(),
                &AtomicU64::new(0),
                &AtomicBool::new(false),
                |hit| {
                    assert_eq!(hit.seed, 123456789);
                    assert!(hit.sisters_all);
                    assert!(!found.swap(true, std::sync::atomic::Ordering::Relaxed));
                    Ok(())
                },
            )
            .unwrap();
        assert!(found.into_inner());

        let single = Crossroads {
            area: Area {
                min: [529, -976],
                max: [640, -832],
            },
            minimum: 6,
            biome: None,
            radius: 0,
        };
        assert!(single.find(&SeedCtx::new(123456789), Limit::All).is_empty());
    }
}

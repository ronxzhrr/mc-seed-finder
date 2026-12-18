//! A radius <= 256 cannot span two full region steps for either placement.
//! Anchor each subset at its minimum region X and Z, even for the anti-diagonal.
use crate::{
    Area, Condition, Limit, Match, SeedCtx, Tree, afk, cluster, hut, inside, monument,
    touched_regions, windows,
};

pub(super) struct Nearby {
    pub area: Area,
    pub count: usize,
    pub radius: f64,
    pub monument: bool,
    pub tier: u8,
    pub tree: Option<Tree>,
    pub min_volume: u32,
}

impl Condition for Nearby {
    fn find(&self, ctx: &SeedCtx, limit: Limit) -> Vec<Match> {
        let spacing = if self.monument {
            monument::REGION_BLOCKS
        } else {
            crate::REGION_BLOCKS
        };
        let position = if self.monument {
            monument::monument
        } else {
            hut
        };
        let patterns = if self.count == 2 {
            [3, 5, 9, 6]
        } else {
            [7, 11, 13, 14]
        };
        let mut out = Vec::new();
        for [x, z] in windows(touched_regions(self.area, spacing), 1) {
            if ctx.cancelled() {
                break;
            }
            let pts = [[x, z], [x + 1, z], [x, z + 1], [x + 1, z + 1]]
                .map(|[i, j]| position(ctx.seed, i, j));
            let mut valid = [None; 4];
            let mut boxes = [None; 4];
            'subset: for mask in patterns {
                let mut group = [[0; 2]; 3];
                let mut indices = [0; 3];
                let mut n = 0;
                for (i, &p) in pts.iter().enumerate() {
                    if mask & (1 << i) == 0 {
                        continue;
                    }
                    if !inside(self.area, p) {
                        continue 'subset;
                    }
                    indices[n] = i;
                    group[n] = p;
                    n += 1;
                }
                let members = &group[..n];
                let circle = cluster::smallest_circle(members, n);
                if circle.radius > self.radius + 1e-9 {
                    continue;
                }
                let tier = if circle.radius <= 128.0 + 1e-9 { 3 } else { 2 };
                if self.monument && tier < self.tier {
                    continue;
                }
                if let Some(tree) = self.tree {
                    for &i in &indices[..n] {
                        if !*valid[i].get_or_insert_with(|| {
                            if self.monument {
                                monument::viable(ctx.noise(), tree, pts[i])
                            } else {
                                ctx.is_swamp(tree, pts[i])
                            }
                        }) {
                            continue 'subset;
                        }
                    }
                }
                if self.monument {
                    out.push(Match::Monument {
                        center: circle.center,
                        members: members.to_vec(),
                        radius: circle.radius,
                        tier,
                        viable: self.tree.map(|_| true),
                        subset: Some(n as u8),
                    });
                } else {
                    let mut measurement = None;
                    if self.min_volume > 0 || (matches!(limit, Limit::All) && ctx.detail) {
                        let mut bounds = [[[0; 3]; 2]; 3];
                        for (slot, &i) in indices[..n].iter().enumerate() {
                            bounds[slot] = *boxes[i].get_or_insert_with(|| {
                                ctx.terrain().phase2(pts[i][0], pts[i][1]).hut_box(pts[i])
                            });
                        }
                        let result = afk::subset_volume(&bounds[..n]);
                        if result.0 < self.min_volume {
                            continue;
                        }
                        measurement = Some(result);
                    }
                    out.push(Match::Cluster {
                        window: [x, z],
                        center: circle.center,
                        radius: circle.radius,
                        members: members.to_vec(),
                        volume: measurement.map(|v| v.0),
                        afk: measurement.map(|v| v.1),
                    });
                }
                if out.len() == limit.max_matches() {
                    return out;
                }
            }
        }
        out
    }
    fn placement_only(&self) -> bool {
        self.tree.is_none() && self.min_volume == 0
    }
}

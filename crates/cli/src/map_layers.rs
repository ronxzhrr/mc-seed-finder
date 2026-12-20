//! Structure layers of the `map` subcommand: stdout JSON keys appended after the base ones.

use biome::Tree;
use engine::{monument, slime};
use map::View;
use nether::{COMPLEX, Kind, Nether};
use serde_json::{Value, json};
use spec::Area;

#[derive(Default)]
pub struct Layers {
    slime: bool,
    monument: bool,
    hut: bool,
    fortress: bool,
}

impl Layers {
    /// `hut,slime,monument,fortress` in any order.
    pub fn parse(list: &str) -> Result<Self, String> {
        let mut layers = Self::default();
        for name in list.split(',') {
            match name {
                "slime" => layers.slime = true,
                "monument" => layers.monument = true,
                "hut" => layers.hut = true,
                "fortress" => layers.fortress = true,
                _ => return Err(format!("unknown layer {name:?}")),
            }
        }
        Ok(layers)
    }

    pub fn check(&self, nether: bool) -> Result<(), String> {
        for (name, on) in [
            ("slime", self.slime),
            ("monument", self.monument),
            ("hut", self.hut),
        ] {
            if on && nether {
                return Err(format!("layer {name} is overworld only"));
            }
        }
        if self.fortress && !nether {
            return Err("layer fortress is nether only".into());
        }
        Ok(())
    }

    /// `,"key":value` pairs for every requested layer; empty when none is.
    pub fn json(
        &self,
        seed: i64,
        tree: Tree,
        view: &View,
        huts: &[[i32; 2]],
        afk: &Afk,
    ) -> Result<String, String> {
        let (min, max) = view.area()?;
        let area = Area { min, max };
        let mut out = String::new();
        let mut put = |key: &str, value: Value| out.push_str(&format!(",\"{key}\":{value}"));
        if self.slime {
            put("slime", slime_layer(seed, view, area, afk.slime));
        }
        // Too slow (viability per monument) and too dense to read past scale 16.
        if self.monument && view.scale > 16 {
            put("monuments", Value::Null);
            put("monument_afk", Value::Null);
        } else if self.monument {
            let (list, best) = monument_layer(seed, tree, area, afk.monument);
            put("monuments", json!(list));
            put("monument_afk", best);
        }
        if self.hut {
            let boxes = engine::hut_boxes(seed, huts);
            put(
                "hut_afk",
                engine::hut_afk(&boxes, afk.hut).map_or(
                    Value::Null,
                    |([x, y, z], blocks)| json!({"x": x, "y": y, "z": z, "blocks": blocks}),
                ),
            );
            let flat: Vec<_> = boxes
                .iter()
                .map(|[[x0, y0, z0], [x1, y1, z1]]| [x0, y0, z0, x1, y1, z1])
                .collect();
            put("hut_boxes", json!(flat));
        }
        if self.fortress {
            // Past scale 4 a 512-pixel view holds hundreds of thousands of pieces.
            let pieces = (view.scale <= 4).then(|| fortress_layer(seed, area));
            put("fortress", json!(pieces));
        }
        Ok(out)
    }
}

/// Fixed AFK point of each layer from `--afk LAYER:X,Z`; a layer without one searches its view.
#[derive(Default)]
pub struct Afk {
    hut: Option<[i32; 2]>,
    slime: Option<[i32; 2]>,
    monument: Option<[i32; 2]>,
}

impl Afk {
    pub fn set(&mut self, arg: &str) -> Result<(), String> {
        let bad = || "invalid --afk: use LAYER:X,Z".to_string();
        let (layer, point) = arg.split_once(':').ok_or_else(bad)?;
        let (x, z) = crate::parse_pair::<i32>(point, ',').ok_or_else(bad)?;
        let slot = match layer {
            "hut" => &mut self.hut,
            "slime" => &mut self.slime,
            "monument" => &mut self.monument,
            _ => return Err(bad()),
        };
        if slot.replace([x, z]).is_some() {
            return Err(bad());
        }
        Ok(())
    }
}

fn slime_layer(seed: i64, view: &View, area: Area, afk: Option<[i32; 2]>) -> Value {
    let chunks = (view.scale <= 16).then(|| {
        let [cx0, cz0] = area.min.map(|v| v.div_euclid(16));
        let [cx1, cz1] = area.max.map(|v| v.div_euclid(16));
        (cx0..=cx1)
            .flat_map(|cx| (cz0..=cz1).map(move |cz| [cx, cz]))
            .filter(|&[cx, cz]| slime::is_slime_chunk(seed, cx, cz))
            .collect::<Vec<_>>()
    });
    let (x, z, count) = match afk {
        Some(p) => (p[0], p[1], slime::cluster_at(seed, p)),
        None => {
            let centre = [
                view.x0 + (view.w / 2) as i32 * view.scale,
                view.z0 + (view.h / 2) as i32 * view.scale,
            ];
            // 6 > 4 * sqrt 2, so the disc always holds an eight-block grid point.
            let radius = ((view.w.min(view.h) / 2) * view.scale as u32).max(6);
            slime::best_cluster(seed, centre, radius)
        }
    };
    json!({"chunks": chunks, "afk": {"x": x, "z": z, "count": count}})
}

/// Viable monument centres touching the view, and the AFK spot over those within 128 of it.
fn monument_layer(
    seed: i64,
    tree: Tree,
    area: Area,
    afk: Option<[i32; 2]>,
) -> (Vec<[i32; 2]>, Value) {
    let reach = Area {
        min: area.min.map(|v| v.saturating_sub(128)),
        max: area.max.map(|v| v.saturating_add(128)),
    };
    let centres = monument::monuments_in(seed, tree, reach);
    let in_view: Vec<_> = centres
        .iter()
        .copied()
        .filter(|c| (0..2).all(|i| c[i] - 29 <= area.max[i] && c[i] + 28 >= area.min[i]))
        .collect();
    if in_view.is_empty() {
        return (in_view, Value::Null);
    }
    let (columns, [x, z]) = match afk {
        Some(p) => (monument::afk_score(&centres, p), p),
        None => monument::afk_area(&centres),
    };
    let count = centres
        .iter()
        .filter(|&&c| monument::afk_score(&[c], [x, z]) > 0)
        .count();
    let best = json!({"x": x, "z": z, "area": columns, "count": count});
    (in_view, best)
}

/// Fortress pieces touching the view, from every fortress start within reach of it.
fn fortress_layer(seed: i64, area: Area) -> Vec<Value> {
    // A fortress reaches at most 112 blocks from its start chunk; 19 more for a piece's own size.
    const REACH: i64 = 112 + 19;
    let nether = Nether::new(seed);
    let regions = |axis: usize| {
        let chunk = |v: i32, edge: i64| (i64::from(v) + edge).div_euclid(16);
        let span = i64::from(COMPLEX.spacing);
        (chunk(area.min[axis], -REACH).div_euclid(span) as i32)
            ..=(chunk(area.max[axis], REACH).div_euclid(span) as i32)
    };
    let mut out = Vec::new();
    for rx in regions(0) {
        for rz in regions(1) {
            let (cx, cz) = COMPLEX.chunk_in_region(seed, rx, rz);
            if !nether.is_fortress(cx, cz) {
                continue;
            }
            let pieces = nether::placed_pieces(seed, cx, cz);
            // Groups a fortress's pieces for the panel: the centre of its start piece.
            let start = pieces.iter().find(|p| p.kind == Kind::Start).map_or(
                [i64::from(cx) * 16, i64::from(cz) * 16],
                |p| {
                    [
                        (p.min[0] + p.max[0]).div_euclid(2),
                        (p.min[2] + p.max[2]).div_euclid(2),
                    ]
                },
            );
            for piece in pieces {
                let touches = |i: usize| {
                    piece.min[i * 2] <= i64::from(area.max[i])
                        && piece.max[i * 2] >= i64::from(area.min[i])
                };
                let Some((kind, group)) = kind_group(piece.kind) else {
                    continue;
                };
                if touches(0) && touches(1) {
                    let [x0, y0, z0] = piece.min;
                    let [x1, y1, z1] = piece.max;
                    out.push(
                        json!({"kind": kind, "group": group, "box": [x0, y0, z0, x1, y1, z1], "start": start}),
                    );
                }
            }
        }
    }
    out
}

/// Snake-case kind and panel group of a fortress piece; the closed end cap is left out.
fn kind_group(kind: Kind) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        Kind::Start => ("start", "crossroads"),
        Kind::Crossing => ("crossing", "crossroads"),
        Kind::Bridge => ("bridge", "bridge"),
        Kind::Stairs => ("stairs", "bridge"),
        Kind::Entrance => ("entrance", "bridge"),
        Kind::Room => ("room", "bridge"),
        Kind::Throne => ("throne", "spawner"),
        Kind::WartRoom => ("wart_room", "wart"),
        Kind::Corridor => ("corridor", "corridor"),
        Kind::CorridorCrossing => ("corridor_crossing", "corridor"),
        Kind::RightTurn => ("right_turn", "corridor"),
        Kind::LeftTurn => ("left_turn", "corridor"),
        Kind::CorridorStairs => ("corridor_stairs", "corridor"),
        Kind::Balcony => ("balcony", "corridor"),
        Kind::End => return None,
    })
}

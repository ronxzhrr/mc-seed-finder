use biome::{Noise, Tree};
use engine::{monument, slime};
use nether::{COMPLEX, Nether};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    process::Command,
    process::Output,
};

/// A fresh folder per test; `map` runs the CLI inside it.
struct Run(PathBuf);

impl Run {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "map-layers-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn raw(&self, seed: i64, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
            .args(["map", "--version", "1.21.4", "--seed", &seed.to_string()])
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn map(&self, seed: i64, args: &[&str]) -> Value {
        let out = self.raw(seed, args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn fails(&self, seed: i64, args: &[&str]) -> String {
        let out = self.raw(seed, args);
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        String::from_utf8(out.stderr).unwrap()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn points(value: &Value) -> Vec<[i64; 2]> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|p| [p[0].as_i64().unwrap(), p[1].as_i64().unwrap()])
        .collect()
}

// @S1
#[test]
fn no_layers_keeps_the_old_keys() {
    let run = Run::new();
    let json = run.map(
        1,
        &[
            "--center", "0,0", "--size", "64x64", "--scale", "4", "--out", "a.png",
        ],
    );
    let keys: Vec<_> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut expected = ["path", "width", "height", "scale", "x0", "z0", "y", "huts"];
    expected.sort_unstable();
    assert_eq!(keys, expected);
}

// @S2
#[test]
fn slime_chunks_and_best_afk_point() {
    let run = Run::new();
    let json = run.map(
        3,
        &[
            "--layers", "slime", "--scale", "4", "--size", "128x128", "--center", "0,0", "--out",
            "a.png",
        ],
    );
    // The view is blocks -256..=255, so chunks -16..=15 on each axis.
    let mut expected = Vec::new();
    for cx in -16..16 {
        for cz in -16..16 {
            if slime::is_slime_chunk(3, cx, cz) {
                expected.push([i64::from(cx), i64::from(cz)]);
            }
        }
    }
    assert!(expected.len() > 30);
    let mut got = points(&json["slime"]["chunks"]);
    got.sort_unstable();
    assert_eq!(got, expected);
    let (x, z, count) = slime::best_cluster(3, [0, 0], 256);
    let afk = &json["slime"]["afk"];
    assert_eq!(
        (afk["x"].as_i64(), afk["z"].as_i64(), afk["count"].as_u64()),
        (Some(x.into()), Some(z.into()), Some(count.into()))
    );
}

// @S3
#[test]
fn slime_chunks_are_null_when_zoomed_out() {
    let run = Run::new();
    let json = run.map(
        3,
        &[
            "--layers", "slime", "--scale", "64", "--size", "8x8", "--center", "0,0", "--out",
            "a.png",
        ],
    );
    assert!(json["slime"]["chunks"].is_null());
    assert_eq!(
        json["slime"]["afk"]["count"].as_u64(),
        Some(u64::from(slime::best_cluster(3, [0, 0], 256).2))
    );
}

#[test]
fn dense_layers_are_null_when_zoomed_out() {
    let run = Run::new();
    let json = run.map(
        3,
        &[
            "--layers", "monument", "--scale", "64", "--size", "8x8", "--center", "0,0", "--out",
            "a.png",
        ],
    );
    assert!(json["monuments"].is_null() && json["monument_afk"].is_null());
    let json = run.map(
        3,
        &[
            "--layers", "monument", "--scale", "16", "--size", "8x8", "--center", "0,0", "--out",
            "a.png",
        ],
    );
    assert!(json["monuments"].is_array());
    for (scale, null) in [("16", true), ("4", false)] {
        let json = run.map(
            3,
            &[
                "--dimension",
                "nether",
                "--layers",
                "fortress",
                "--scale",
                scale,
                "--size",
                "8x8",
                "--out",
                "n.png",
            ],
        );
        assert_eq!(json["fortress"].is_null(), null, "scale {scale}");
    }
}

// A seed whose 2x2 monument window is viable (engine monument tests), at the view below.
const MONUMENT_SEED: i64 = 139_354_573_855_024 | (141_i64 << 48);
const MONUMENT_VIEW: [&str; 6] = ["--center", "480,470", "--size", "128x128", "--scale", "4"];

fn viable_centres(seed: i64) -> Vec<[i32; 2]> {
    let tree = Tree::for_version("1.21.4").unwrap();
    let noise = Noise::new(seed);
    let mut out = Vec::new();
    for rx in -3..4 {
        for rz in -3..4 {
            let c = monument::monument(seed, rx, rz);
            if monument::viable(&noise, tree, c) {
                out.push(c);
            }
        }
    }
    out
}

// Columns within 128 blocks of `p`, counted one by one.
fn columns_near(centres: &[[i32; 2]], p: [i32; 2]) -> u32 {
    let mut n = 0;
    for &[cx, cz] in centres {
        for x in cx - 29..cx + 29 {
            for z in cz - 29..cz + 29 {
                n += u32::from((x - p[0]).pow(2) + (z - p[1]).pow(2) <= 128 * 128);
            }
        }
    }
    n
}

// @S4
#[test]
fn monuments_and_their_afk_area() {
    let run = Run::new();
    let mut args = vec!["--layers", "monument", "--out", "a.png"];
    args.extend(MONUMENT_VIEW);
    let json = run.map(MONUMENT_SEED, &args);
    // The view is blocks 224..=735 on x and 212..=723 on z; a footprint reaches 29 / 28 around its centre.
    let in_view: Vec<_> = viable_centres(MONUMENT_SEED)
        .into_iter()
        .filter(|&[x, z]| (196..=764).contains(&x) && (184..=752).contains(&z))
        .map(|[x, z]| [i64::from(x), i64::from(z)])
        .collect();
    assert_eq!(in_view.len(), 4);
    assert_eq!(points(&json["monuments"]), in_view);

    let best = &json["monument_afk"];
    let centres: Vec<_> = in_view.iter().map(|c| c.map(|v| v as i32)).collect();
    let point = [
        best["x"].as_i64().unwrap() as i32,
        best["z"].as_i64().unwrap() as i32,
    ];
    let area = best["area"].as_u64().unwrap() as u32;
    assert_eq!(area, columns_near(&centres, point));
    // Radius 160 > 128: one 128 circle clips the quad, but still holds more than two footprints' worth.
    assert!((2 * 3364..13456).contains(&area), "{area}");
    let touching = centres
        .iter()
        .filter(|&&c| columns_near(&[c], point) > 0)
        .count();
    assert_eq!(best["count"].as_u64(), Some(touching as u64));
}

// @S4
#[test]
fn monument_afk_is_null_without_monuments() {
    let run = Run::new();
    let json = run.map(
        MONUMENT_SEED,
        &[
            "--layers",
            "monument",
            "--center",
            "100000,100000",
            "--size",
            "8x8",
            "--scale",
            "4",
            "--out",
            "a.png",
        ],
    );
    assert_eq!(json["monuments"].as_array().unwrap().len(), 0);
    assert!(json["monument_afk"].is_null());
}

// Seed with four swamp huts in window (0,0); lowy `quad_volume` has the 1323 block optimum.
const HUT_SEED: i64 = (5_i64 << 48) | 321_121_327;

// @S5
#[test]
fn hut_afk_of_a_quad() {
    let run = Run::new();
    let json = run.map(
        HUT_SEED,
        &[
            "--layers", "hut", "--center", "470,440", "--size", "128x128", "--scale", "4", "--out",
            "a.png",
        ],
    );
    assert_eq!(json["huts"].as_array().unwrap().len(), 4);
    let afk = &json["hut_afk"];
    assert_eq!(
        [
            afk["blocks"].as_u64(),
            afk["x"].as_u64(),
            afk["y"].as_u64(),
            afk["z"].as_u64()
        ],
        [Some(1323), Some(439), Some(47), Some(438)]
    );
}

// @S5
#[test]
fn hut_afk_is_null_for_one_hut() {
    let run = Run::new();
    let json = run.map(
        HUT_SEED,
        &[
            "--layers", "hut", "--center", "372,340", "--size", "16x16", "--scale", "4", "--out",
            "a.png",
        ],
    );
    assert_eq!(json["huts"].as_array().unwrap().len(), 1);
    assert!(json["hut_afk"].is_null());
}

// @S6
#[test]
fn afk_flag_scores_a_fixed_point() {
    let run = Run::new();

    let json = run.map(
        HUT_SEED,
        &[
            "--layers",
            "hut,slime",
            "--afk",
            "hut:439,438",
            "--center",
            "470,440",
            "--size",
            "128x128",
            "--scale",
            "4",
            "--out",
            "a.png",
        ],
    );
    // Only the hut layer is pinned: slime still searches its view.
    assert_ne!(
        (
            json["slime"]["afk"]["x"].as_i64(),
            json["slime"]["afk"]["z"].as_i64()
        ),
        (Some(439), Some(438))
    );
    let afk = &json["hut_afk"];
    assert_eq!(
        [
            afk["blocks"].as_u64(),
            afk["x"].as_u64(),
            afk["y"].as_u64(),
            afk["z"].as_u64()
        ],
        [Some(1323), Some(439), Some(47), Some(438)]
    );

    // Off the 8-block grid: the count is what chunk centres within 128 of the point give.
    let json = run.map(
        3,
        &[
            "--layers",
            "slime",
            "--afk",
            "slime:101,-203",
            "--center",
            "0,0",
            "--size",
            "32x32",
            "--scale",
            "4",
            "--out",
            "a.png",
        ],
    );
    let mut count = 0;
    for cx in -20..20 {
        for cz in -30..10 {
            let (dx, dz) = (cx * 16 + 8 - 101, cz * 16 + 8 + 203);
            count += u32::from(dx * dx + dz * dz <= 128 * 128 && slime::is_slime_chunk(3, cx, cz));
        }
    }
    assert!(count > 0);
    let afk = &json["slime"]["afk"];
    assert_eq!(
        [afk["x"].as_i64(), afk["z"].as_i64(), afk["count"].as_i64()],
        [Some(101), Some(-203), Some(count.into())]
    );

    let mut args = vec![
        "--layers",
        "monument",
        "--afk",
        "monument:400,400",
        "--out",
        "a.png",
    ];
    args.extend(MONUMENT_VIEW);
    let json = run.map(MONUMENT_SEED, &args);
    let centres = viable_centres(MONUMENT_SEED);
    let best = &json["monument_afk"];
    assert_eq!(
        (best["x"].as_i64(), best["z"].as_i64()),
        (Some(400), Some(400))
    );
    assert_eq!(
        best["area"].as_u64(),
        Some(columns_near(&centres, [400, 400]).into())
    );
    assert!(best["count"].as_u64().unwrap() >= 1);
}

#[test]
fn afk_flag_needs_a_known_layer_once() {
    let run = Run::new();
    for bad in ["439,438", "dragon:1,2", "hut:1", "hut:a,b", "hut:1,2:3"] {
        let err = run.fails(0, &["--layers", "hut", "--afk", bad, "--out", "a.png"]);
        assert_eq!(err.trim(), "invalid --afk: use LAYER:X,Z", "{bad}");
    }
    let err = run.fails(
        0,
        &["--afk", "hut:1,2", "--afk", "hut:3,4", "--out", "a.png"],
    );
    assert_eq!(err.trim(), "invalid --afk: use LAYER:X,Z");
    let err = run.fails(0, &["--afk"]);
    assert_eq!(err.trim(), "invalid --afk: use LAYER:X,Z");
}

#[test]
fn hut_boxes_cover_their_huts() {
    let run = Run::new();
    let json = run.map(
        HUT_SEED,
        &[
            "--layers", "hut", "--center", "470,440", "--size", "128x128", "--scale", "4", "--out",
            "a.png",
        ],
    );
    let huts = points(&json["huts"]);
    let boxes = json["hut_boxes"].as_array().unwrap();
    assert_eq!(boxes.len(), huts.len());
    assert_eq!(huts.len(), 4);
    for (hut, b) in huts.iter().zip(boxes) {
        let b: Vec<_> = b
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let (dx, dz) = (b[3] - b[0] + 1, b[5] - b[2] + 1);
        assert!([(7, 9), (9, 7)].contains(&(dx, dz)), "{b:?}");
        assert!(b[0] <= hut[0] && hut[0] <= b[3] && b[2] <= hut[1] && hut[1] <= b[5]);
    }
}

// @S7
#[test]
fn nether_view_has_fortress_pieces() {
    let run = Run::new();
    let json = run.map(
        0,
        &[
            "--dimension",
            "nether",
            "--layers",
            "fortress",
            "--center",
            "0,0",
            "--size",
            "256x256",
            "--scale",
            "4",
            "--ids",
            "g.bin",
            "--out",
            "n.ppm",
        ],
    );
    assert_eq!(json["huts"].as_array().unwrap().len(), 0);

    // Biomes: ids from the Nether noise, painted with the shared colour table.
    let grid = fs::read(run.0.join("g.bin")).unwrap();
    let nether = Nether::new(0);
    let names = json["biomes"].as_object().unwrap();
    for (j, row) in grid.chunks(256).enumerate() {
        for (i, &id) in row.iter().enumerate() {
            // One pixel is one quart at scale 4; the view starts at block -512.
            let (qx, qz) = (-512 / 4 + i as i32, -512 / 4 + j as i32);
            assert_eq!(names[&id.to_string()], nether.biome(qx, qz));
        }
    }
    let bytes = fs::read(run.0.join("n.ppm")).unwrap();
    let header = "P6\n256 256\n255\n".len();
    for (pixel, id) in bytes[header..].as_chunks::<3>().0.iter().zip(&grid) {
        assert_eq!(pixel, &map::COLOURS[usize::from(*id)]);
    }

    // The view is blocks -512..=511. Search more regions than the CLI needs.
    let mut expected = BTreeSet::new();
    for rx in -6..6 {
        for rz in -6..6 {
            let (cx, cz) = COMPLEX.chunk_in_region(0, rx, rz);
            if !nether.is_fortress(cx, cz) {
                continue;
            }
            for p in nether::placed_pieces(0, cx, cz) {
                let (group, kind) = match p.kind as u8 {
                    0 => ("crossroads", "start"),
                    2 => ("crossroads", "crossing"),
                    1 => ("bridge", "bridge"),
                    3 => ("bridge", "room"),
                    4 => ("bridge", "stairs"),
                    6 => ("bridge", "entrance"),
                    5 => ("spawner", "throne"),
                    13 => ("wart", "wart_room"),
                    14 => continue,
                    k => (
                        "corridor",
                        [
                            "corridor",
                            "corridor_crossing",
                            "right_turn",
                            "left_turn",
                            "corridor_stairs",
                            "balcony",
                        ][usize::from(k) - 7],
                    ),
                };
                if p.min[0] <= 511 && p.max[0] >= -512 && p.min[2] <= 511 && p.max[2] >= -512 {
                    let [a, b, c] = p.min;
                    let [d, e, f] = p.max;
                    expected.insert(format!("{kind} {group} {a} {b} {c} {d} {e} {f}"));
                }
            }
        }
    }
    assert!(expected.len() > 20);
    let got: BTreeSet<_> = json["fortress"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let b: Vec<_> = p["box"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            format!(
                "{} {} {} {} {} {} {} {}",
                p["kind"].as_str().unwrap(),
                p["group"].as_str().unwrap(),
                b[0],
                b[1],
                b[2],
                b[3],
                b[4],
                b[5]
            )
        })
        .collect();
    assert_eq!(got.len(), json["fortress"].as_array().unwrap().len());
    assert_eq!(got, expected);
}

// @S7
#[test]
fn layers_must_match_the_dimension() {
    let run = Run::new();
    for layer in ["slime", "monument", "hut"] {
        let err = run.fails(
            0,
            &["--dimension", "nether", "--layers", layer, "--out", "a.png"],
        );
        assert_eq!(err.trim(), format!("layer {layer} is overworld only"));
    }
    let err = run.fails(0, &["--layers", "fortress", "--out", "a.png"]);
    assert_eq!(err.trim(), "layer fortress is nether only");
    let err = run.fails(0, &["--layers", "slime,dragon", "--out", "a.png"]);
    assert_eq!(err.trim(), "unknown layer \"dragon\"");
    assert!(!run.0.join("a.png").exists());
}

// @S12
#[test]
fn every_zoom_step_renders() {
    let run = Run::new();
    for scale in [1, 2, 8, 32, 128] {
        let json = run.map(
            3,
            &[
                "--layers",
                "slime",
                "--scale",
                &scale.to_string(),
                "--size",
                "16x16",
                "--center",
                "0,0",
                "--out",
                "a.png",
            ],
        );
        assert_eq!(json["scale"].as_i64(), Some(scale), "scale {scale}");
        // Slime chunks are left out above scale 16.
        assert_eq!(
            json["slime"]["chunks"].is_null(),
            scale > 16,
            "scale {scale}"
        );
    }
}

// @S12
#[test]
fn zoom_step_rejects_other_scales() {
    let run = Run::new();
    for bad in ["3", "0", "512"] {
        let err = run.fails(3, &["--scale", bad, "--out", "a.png"]);
        assert_eq!(
            err.trim(),
            "invalid --scale: use 1, 2, 4, 8, 16, 32, 64, 128 or 256",
            "{bad}"
        );
    }
}

// @S12
#[test]
fn dense_layers_are_null_at_the_new_zoom_steps() {
    let run = Run::new();
    let json = run.map(
        3,
        &[
            "--layers", "monument", "--scale", "32", "--size", "8x8", "--out", "a.png",
        ],
    );
    assert!(json["monuments"].is_null() && json["monument_afk"].is_null());
    let json = run.map(
        3,
        &[
            "--dimension",
            "nether",
            "--layers",
            "fortress",
            "--scale",
            "8",
            "--size",
            "8x8",
            "--out",
            "a.png",
        ],
    );
    assert!(json["fortress"].is_null());
}

// @S12
#[test]
fn fortress_pieces_name_their_start() {
    let run = Run::new();
    let json = run.map(
        0,
        &[
            "--dimension",
            "nether",
            "--layers",
            "fortress",
            "--center",
            "0,0",
            "--size",
            "256x256",
            "--scale",
            "4",
            "--out",
            "n.png",
        ],
    );
    let pieces = json["fortress"].as_array().unwrap();
    // Each piece's box -> centre of its own fortress's start piece, from the engine.
    let nether = Nether::new(0);
    let mut start_of = BTreeMap::new();
    for rx in -6..6 {
        for rz in -6..6 {
            let (cx, cz) = COMPLEX.chunk_in_region(0, rx, rz);
            if nether.is_fortress(cx, cz) {
                let placed = nether::placed_pieces(0, cx, cz);
                let first = &placed[0];
                let start = [
                    (first.min[0] + first.max[0]) / 2,
                    (first.min[2] + first.max[2]) / 2,
                ];
                for p in &placed {
                    let b = [p.min[0], p.min[1], p.min[2], p.max[0], p.max[1], p.max[2]];
                    if let Some(other) = start_of.insert(b, start) {
                        assert_eq!(other, start, "two fortresses share the box {b:?}");
                    }
                }
            }
        }
    }
    assert!(!pieces.is_empty());
    for p in pieces {
        let b: Vec<i64> = p["box"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let start = [
            p["start"][0].as_i64().unwrap(),
            p["start"][1].as_i64().unwrap(),
        ];
        let own = start_of.get(&[b[0], b[1], b[2], b[3], b[4], b[5]]);
        assert_eq!(own, Some(&start), "{p}");
    }
}

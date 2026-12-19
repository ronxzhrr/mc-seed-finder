use biome::{Noise, Tree};
use engine::{lattice, pool, quad, trial};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

const POSITIONS: &str = include_str!("../../../tests/fixtures/trial/positions.tsv");
const QUADS: &str = include_str!("../../../tests/fixtures/trial/quads.tsv");

#[test]
fn trial_positions_match_cubiomes() {
    let mut noise = None;
    let mut rows = 0;
    for line in POSITIONS.lines().skip(1) {
        let mut row = line.split_ascii_whitespace();
        let tree = Tree::for_version(row.next().unwrap()).unwrap();
        let seed: i64 = row.next().unwrap().parse().unwrap();
        let [rx, rz, x, z, ok] =
            std::array::from_fn(|_| row.next().unwrap().parse::<i32>().unwrap());
        assert!(row.next().is_none());
        if noise.as_ref().map(|(s, _)| *s) != Some(seed) {
            noise = Some((seed, Noise::new(seed)));
        }
        assert_eq!(trial::position(seed, rx, rz), [x, z], "{line}");
        let viable = trial::viable(seed, &noise.as_ref().unwrap().1, tree, [x, z]);
        assert_eq!(viable, ok == 1, "{line}");
        let base = quad::move_to(seed, -rx, -rz);
        assert_eq!(
            lattice::windows_of(seed, base, 6),
            Some([rx.into(), rz.into()])
        );
        assert_eq!(trial::position(base, 0, 0), [x - rx * 544, z - rz * 544]);
        rows += 1;
    }
    assert_eq!(rows, 3 * (3 * 13 * 13 + 2));
}

fn directory(name: &str) -> PathBuf {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "trial-{name}-{}-{}",
        std::process::id(),
        now.as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn run(dir: &std::path::Path, args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    let (want, empty) = if code == 0 {
        (out.stdout, out.stderr)
    } else {
        (out.stderr, out.stdout)
    };
    assert!(empty.is_empty());
    String::from_utf8(want).unwrap()
}

#[test]
fn trial_quads_match_brute_force() {
    let dir = directory("pool");
    let path = dir.join("out/pools/L0_trial.bin");
    let args = ["pool", "trial-quads", "--radius", "240", "--hi", "42..43"];
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path.with_extension("part"), [0xff; 8192]).unwrap();
    let busy = fs::File::open(path.with_extension("part")).unwrap();
    busy.try_lock().unwrap();
    run(&dir, &args, 2);
    drop(busy);
    assert!(!path.exists());
    assert_eq!(fs::read(path.with_extension("part")).unwrap(), [0xff; 8192]);
    let summary = run(&dir, &args, 0);
    let expected: Vec<_> = (42 << 20..43 << 20)
        .filter_map(|seed| {
            let r = trial::radius(seed);
            (r <= 240.).then(|| pool::Record {
                seed48: seed as u64,
                score: (r * 100.).round() as u32,
                meta: 0,
            })
        })
        .collect();
    assert!(!expected.is_empty());
    let data = fs::read(&path).unwrap();
    let actual = pool::records(&data[..])
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(actual, expected);
    assert_eq!(
        summary,
        format!(
            "trial-quads radius 240 hi 42..43: {} bases\n",
            expected.len()
        )
    );
    run(&dir, &args, 2);
    assert_eq!(fs::read(&path).unwrap(), data);
    assert!(!path.with_extension("part").exists());
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);

    // A stop between publication and cleanup can leave a second link to
    // the finished pool. Reusing that name must never truncate the pool.
    fs::hard_link(&path, path.with_extension("part")).unwrap();
    run(
        &dir,
        &[
            "pool",
            "trial-quads",
            "--radius",
            "128",
            "--hi",
            "0..1",
            "--out",
            "out/pools/L0_trial.other",
        ],
        2,
    );
    assert_eq!(fs::read(&path).unwrap(), data);

    check_tight_slice(200_968_239, 210_730_472_382_167, 160.0);
    // Inverted LCG states, checked with the vanilla C oracle. The first x
    // retry bypasses the masks. The z and final x retries pass both scans
    // and must appear just once after merging.
    assert_eq!(trial::position(56_021_025_986_249, 0, 1), [320, 560]);
    check_tight_slice(53_425_813, 56_021_025_986_249, 192.0);
    assert_eq!(trial::position(252_190_356_142_589, 0, 0), [288, 336]);
    check_tight_slice(240_507_465, 252_190_356_142_589, 192.0);
    assert_eq!(trial::position(264_297_223_516_638, 1, 1), [544, 592]);
    check_tight_slice(252_053_473, 264_297_223_516_638, 192.0);
    assert_eq!(trial::quad_bases(0.0, 0..1 << 28).next(), None);
    run(
        &dir,
        &[
            "pool",
            "trial-quads",
            "--radius",
            "128",
            "--hi",
            "0..1",
            "--out",
            "empty.bin",
        ],
        0,
    );
    assert_eq!(fs::metadata(dir.join("empty.bin")).unwrap().len(), 0);
    fs::remove_dir_all(dir).unwrap();
}

// Brute force every seed, skipping circles only if a diagonal cannot fit.
fn check_tight_slice(hi: i64, witness: i64, max_radius: f64) {
    let mut tight = Vec::new();
    for seed in (hi << 20)..((hi + 1) << 20) {
        let [x, z] = trial::position(seed, 0, 0);
        let [u, v] = trial::position(seed, 1, 1);
        if (x - u).pow(2) + (z - v).pow(2) <= 384 * 384 {
            let r = trial::radius(seed);
            if r <= 192.0 {
                tight.push((seed, r));
            }
        }
    }
    assert!(tight.iter().any(|&(s, r)| s == witness && r <= max_radius));
    for limit in [160.0, 192.0] {
        let expected: Vec<_> = tight.iter().copied().filter(|&(_, r)| r <= limit).collect();
        let found: Vec<_> = trial::quad_bases(limit, hi as u32..hi as u32 + 1).collect();
        assert_eq!(found, expected);
    }
}

#[test]
fn trial_cluster_search() {
    let dir = directory("search");
    let spec = |version: &str, check: bool| {
        format!(
            r#"
version = "{version}"
biome_check = {check}
seeds = {{ range = [0, 256], threads = 1 }}
area = {{ min = [-2176, -2176], max = [2175, 2175] }}
[[condition]]
type = "structure_cluster"
structure = "trial_chambers"
count = 4
radius = 260
"#
        )
    };
    for check in [false, true] {
        let name = if check { "checked.toml" } else { "placed.toml" };
        let unverified = if check {
            json!(["jigsaw"])
        } else {
            json!(["biome", "jigsaw"])
        };
        fs::write(dir.join(name), spec("1.21.4", check)).unwrap();
        let mut expected = Vec::new();
        for line in QUADS.lines().skip(1) {
            let row: Vec<_> = line.split_ascii_whitespace().collect();
            let int = |i: usize| row[i].parse::<i32>().unwrap();
            let float = |i: usize| row[i].parse::<f64>().unwrap();
            let out = run(&dir, &["locate", name, "--seed", row[0]], 0);
            if check && int(6) == 0 {
                assert!(out.is_empty());
                continue;
            }
            expected.push(json!({"seed": int(0)}));
            let mut hit: Value = serde_json::from_str(&out).unwrap();
            let mut members: Vec<[i32; 2]> = serde_json::from_value(hit["members"].take()).unwrap();
            let mut points = [7, 9, 11, 13].map(|i| [int(i), int(i + 1)]);
            members.sort();
            points.sort();
            assert_eq!(members, points);
            let center: [f64; 2] = serde_json::from_value(hit["center"].take()).unwrap();
            for (i, value) in center.iter().enumerate() {
                assert!((value - float(i + 4)).abs() < 1e-9);
            }
            assert_eq!(
                hit,
                json!({
                    "condition": 0, "window": [int(1), int(2)],
                    "radius": (float(3) * 10.).round() / 10., "center": null, "members": null,
                    "unverified": unverified
                })
            );
        }
        assert_eq!(expected.len(), if check { 9 } else { 11 });
        let actual: Vec<Value> = run(&dir, &["search", name], 0)
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(actual, expected);
        let details = run(&dir, &["search", name, "--matches"], 0);
        assert_eq!(details.lines().count(), expected.len());
        for line in details.lines() {
            let hit: Value = serde_json::from_str(line).unwrap();
            assert_eq!(hit["matches"][0]["unverified"], unverified);
        }
    }
    for version in ["1.20", "1.20.6"] {
        assert_eq!(
            spec::parse(&spec(version, false)).err().unwrap(),
            "trial_chambers needs version 1.21 or later"
        );
    }
    let small = spec("1.21", false)
        .replace("-2176", "0")
        .replace("2175", "543");
    let err = engine::Engine::new(&spec::parse(&small).unwrap())
        .err()
        .unwrap();
    assert!(err.contains("544-block"));
    assert!(engine::Engine::new(&spec::parse(&small.replace("543", "544")).unwrap()).is_ok());
    fs::remove_dir_all(dir).unwrap();
}

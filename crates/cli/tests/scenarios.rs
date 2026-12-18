use serde_json::{Value, json};
use std::process::Command;

fn run(command: &str, fixture: &str, extra: &[&str], code: i32) -> String {
    let path = format!("tests/specs/{fixture}.toml");
    let mut args = vec![command, &path];
    args.extend_from_slice(extra);
    run_args(&args, code)
}

fn run_args(args: &[&str], code: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    if code == 0 {
        assert!(output.stderr.is_empty(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    } else {
        assert!(output.stdout.is_empty(), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

#[test]
fn biome_at_block() {
    assert_eq!(
        run_args(
            &[
                "biome",
                "--version",
                "1.21.1",
                "--seed",
                "123456789",
                "--at",
                "860220,16,708904"
            ],
            0
        ),
        "{\"x\":860220,\"y\":16,\"z\":708904,\"biome\":\"plains\"}\n"
    );
}

#[test]
fn biome_preserves_order_and_floors_negative_blocks() {
    // Opposite corners of the pale_garden cell in diffs.tsv.
    let out = run_args(
        &[
            "biome",
            "--version",
            "1.21.4",
            "--seed",
            "0",
            "--at",
            "-79553,67,-25237",
            "--at",
            "-79556,64,-25240",
        ],
        0,
    );
    assert_eq!(
        out,
        concat!(
            "{\"x\":-79553,\"y\":67,\"z\":-25237,\"biome\":\"pale_garden\"}\n",
            "{\"x\":-79556,\"y\":64,\"z\":-25240,\"biome\":\"pale_garden\"}\n"
        )
    );
}

#[test]
fn biome_rejects_invalid_coordinates_before_printing() {
    for invalid in ["1,2", "1,2,3,4", "1,x,3"] {
        let err = run_args(
            &[
                "biome",
                "--version",
                "1.21.4",
                "--seed",
                "0",
                "--at",
                "0,0,0",
                "--at",
                invalid,
            ],
            2,
        );
        assert!(err.contains("invalid --at"), "{err}");
    }
}

#[test]
fn check_all_types() {
    assert_eq!(
        run("check", "valid-all-types", &[], 0),
        "ok: 4 condition(s), version 1.21.4\n"
    );
}

#[test]
fn check_errors() {
    assert_eq!(
        run("check", "bad-type", &[], 2),
        "unknown condition type \"foo\"\n"
    );
    assert_eq!(
        run("check", "bad-version", &[], 2),
        "unsupported version \"1.19.2\"\n"
    );
}

fn locate_one(fixture: &str, seed: &str) -> Value {
    let stdout = run("locate", fixture, &["--seed", seed], 0);
    assert_eq!(stdout.lines().count(), 1);
    serde_json::from_str(&stdout).unwrap()
}

#[test]
fn locate_region_hut() {
    assert_eq!(
        locate_one("hut-region", "123456789"),
        json!({"condition": 0, "x": 1600, "z": -3328, "unverified": ["biome"]})
    );
}

#[test]
fn search_huts() {
    let stdout = run("search", "hut-search", &[], 0);
    let mut seeds: Vec<_> = stdout
        .lines()
        .map(|line| {
            let hit: Value = serde_json::from_str(line).unwrap();
            hit["seed"].as_i64().unwrap()
        })
        .collect();
    seeds.sort_unstable();
    assert_eq!(seeds, [0, 2, 5, 7, 8, 13]);
}

#[test]
fn locate_quad() {
    let hit = locate_one("quad-hut", "0");
    assert_eq!(hit["window"], json!([-4, 1]));
    assert_eq!(hit["radius"], 240.1);
    assert_eq!(hit["center"].as_array().unwrap().len(), 2);
    assert_eq!(hit["members"].as_array().unwrap().len(), 4);
    assert_eq!(hit["unverified"], json!(["biome"]));
}

#[test]
fn search_and_locate_fortresses() {
    let stdout = run("search", "fortress-only", &[], 0);
    let mut seeds: Vec<_> = stdout
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["seed"]
                .as_i64()
                .unwrap()
        })
        .collect();
    seeds.sort_unstable();
    assert_eq!(seeds, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 15]);
    assert_eq!(
        locate_one("fortress-only", "0"),
        json!({"condition": 0, "x": 240, "z": 32, "crossroads": 5, "chain": 2,
               "crossroads_total": 5, "best": true, "nearest": true,
               "unverified": ["height"], "fortresses": [[240, 32]]})
    );
}

fn quad_pool_path(label: &str) -> String {
    std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quad-huts-{}-{label}.bin", std::process::id()))
        .to_str()
        .unwrap()
        .to_owned()
}

#[test]
fn quad_pool_known_seed_and_no_overwrite() {
    let path = quad_pool_path("known");
    let args = [
        "pool",
        "quad-huts",
        "--radius",
        "128",
        "--hi",
        "2690..2691",
        "--out",
        &path,
    ];
    let summary = run_args(&args, 0);
    let data = std::fs::read(&path).unwrap();
    assert_eq!(data.len() % 16, 0);
    assert_eq!(
        summary,
        format!(
            "quad-huts radius 128 hi 2690..2691: {} bases\n",
            data.len() / 16
        )
    );
    let mut seeds = Vec::new();
    for record in engine::pool::records(data.as_slice()) {
        let record = record.unwrap();
        assert_eq!(record.seed48 >> 20, 2690);
        let radius = engine::quad::hut_radius(record.seed48 as i64);
        assert!(radius <= 128.0);
        assert_eq!(record.score, (radius * 100.0).round() as u32);
        assert_eq!(record.meta, 0);
        seeds.push(record.seed48);
    }
    assert!(seeds.contains(&2_820_688_292));
    assert!(seeds.windows(2).all(|w| w[0] < w[1]));

    assert!(!run_args(&args, 2).is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), data);
    std::fs::remove_file(path).unwrap();
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "16 million minimum circles, run in release"
)]
fn quad_pool_matches_brute_force() {
    let path = quad_pool_path("brute");
    run_args(
        &[
            "pool",
            "quad-huts",
            "--radius",
            "240",
            "--hi",
            "0..16",
            "--out",
            &path,
        ],
        0,
    );
    let data = std::fs::read(&path).unwrap();
    let actual: Vec<_> = engine::pool::records(data.as_slice())
        .map(|record| {
            let record = record.unwrap();
            let seed = record.seed48 as i64;
            let radius = engine::quad::hut_radius(seed);
            assert_eq!(record.score, (radius * 100.0).round() as u32);
            assert_eq!(record.meta, 0);
            seed
        })
        .collect();
    let expected: Vec<_> = (0..1 << 24)
        .filter(|&seed| engine::quad::hut_radius(seed) <= 240.0)
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(actual, expected);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn quad_pool_checks_arguments_before_creating_output() {
    let path = quad_pool_path("invalid");
    for (radius, hi) in [
        ("NaN", "0..1"),
        ("inf", "0..1"),
        ("-1", "0..1"),
        ("128", "1..0"),
        ("128", "0..268435457"),
        ("128", "0..1..2"),
    ] {
        let err = run_args(
            &[
                "pool",
                "quad-huts",
                "--radius",
                radius,
                "--hi",
                hi,
                "--out",
                &path,
            ],
            2,
        );
        assert!(!err.is_empty());
        assert!(!std::path::Path::new(&path).exists());
    }
    assert!(run_args(&["pool", "quad-huts", "--help"], 0).contains("out/pools/L0_witch.bin"));
}

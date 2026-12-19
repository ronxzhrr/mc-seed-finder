use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const FIXTURE: &str = include_str!("../../../tests/fixtures/biome-disc/disc.tsv");

fn run(command: &str, version: &str, fields: &str, args: &[&str], code: i32) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "biome-disc-{}-{}.toml",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(
        &path,
        format!(
            r#"
        version = "{version}"
        biome_check = false
        area = {{ min = [0, 0], max = [0, 0] }}
        seeds = {{ range = [0, 64] }}
        [[condition]]
        type = "biome_disc"
        {fields}
    "#
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .arg(command)
        .arg(&path)
        .args(args)
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    if code == 0 {
        assert!(output.stderr.is_empty(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    } else {
        assert!(output.stdout.is_empty());
        String::from_utf8(output.stderr).unwrap()
    }
}

#[test]
fn search_biome_disc() {
    let fields = r#"
        dimension = "nether"
        biomes = ["soul_sand_valley"]
        center = [0, 0]
        radius = 256
        min_radius = 128
    "#;
    let result = run("search", "1.21.4", fields, &[], 0);
    let mut found: Vec<i64> = result
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["seed"]
                .as_i64()
                .unwrap()
        })
        .collect();
    found.sort_unstable();
    let expected = FIXTURE
        .lines()
        .filter_map(|l| l.strip_prefix("pass\t"))
        .map(|n| n.parse::<i64>().unwrap())
        .collect::<Vec<_>>();
    assert!(!expected.is_empty() && expected.len() < 64);
    assert_eq!(found, expected);
}

#[test]
fn locate_biome_disc() {
    let mut count = 0;
    for case in FIXTURE.split("\ncase\t").skip(1) {
        let (head, rows) = case.split_once('\n').unwrap();
        let fields: Vec<_> = head.split('\t').collect();
        let [version, dimension, seed, names, y, scale, radius, cap] = fields[..] else {
            panic!()
        };
        let biomes = names.split(',').collect::<Vec<_>>();
        let spec = format!(
            r#"
            dimension = "{dimension}"
            biomes = {biomes:?}
            center = [0, 0]
            radius = {radius}
            min_radius = 1
            y = {y}
            scale = {scale}
            cap = {cap}
            coverage_radius = 128
            min_coverage = 0.25
        "#
        );
        let best = rows.lines().find_map(|l| l.strip_prefix("best\t")).unwrap();
        let [x, z, d2, hits, all] = best_values(best);
        let expected = json!({
            "condition": 0, "x": x, "z": z,
            "y": y.parse::<i32>().unwrap(), "radius": f64::from(d2).sqrt(),
            "coverage": f64::from(hits) / f64::from(all),
            "biomes": biomes, "unverified": ["voronoi"]
        });
        let out = run("locate", version, &spec, &["--seed", seed], 0);
        assert_eq!(out, format!("{expected}\n"));
        count += 1;
    }
    assert_eq!(count, 5);
}

fn best_values(best: &str) -> [i32; 5] {
    best.split('\t')
        .map(|n| n.parse().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[test]
fn biome_disc_rejects_bad_specs() {
    for (fields, reason) in [
        ("biomes = ['basalt_deltas']", "overworld"),
        ("biomes = ['river']\ndimension = 'nether'", "nether"),
        ("biomes = ['pale_garden']", "does not generate"),
        ("biomes = []", "biomes"),
        ("biomes = ['river']\nscale = 8", "scale"),
        ("biomes = ['river']\ncap = 12", "cap"),
        (
            "biomes = ['river']\ncoverage_radius = 128\nmin_coverage = 1.1",
            "min_coverage",
        ),
        (
            "biomes = ['river']\ncoverage_radius = 128\nmin_coverage = -0.01",
            "min_coverage",
        ),
        ("biomes = ['river']\ncoverage_radius = 128", "min_coverage"),
        ("biomes = ['river']\nmin_coverage = 0.1", "coverage_radius"),
    ] {
        let spec = format!("center = [0, 0]\nradius = 32\nmin_radius = 16\n{fields}");
        for command in ["locate", "check"] {
            let args: &[&str] = if command == "locate" {
                &["--seed", "0"]
            } else {
                &[]
            };
            let error = run(command, "1.20", &spec, args, 2);
            assert!(error.contains(reason), "{error}");
        }
    }
}

#[test]
fn locate_ties_and_empty_window() {
    // All five Nether biomes qualify. The four nearest centres are tied at cap.
    let fields = r#"
        id = "all"
        dimension = "nether"
        biomes = ["basalt_deltas", "crimson_forest", "nether_wastes", "warped_forest", "soul_sand_valley"]
        center = [-4, 8]
        min_radius = 512
    "#;
    let locate = |r| {
        let spec = format!("{fields}\nradius = {r}");
        run("locate", "1.21.4", &spec, &["--seed", "0"], 0)
    };
    assert_eq!(locate(2), "");
    let hit: Value = serde_json::from_str(&locate(3)).unwrap();
    assert_eq!(hit["condition"], "all");
    assert!(hit.get("type").is_none());
    assert_eq!(hit["x"], -6);
    assert_eq!(hit["z"], 6);
    assert_eq!(hit["y"], 64);
    assert_eq!(hit["radius"], 512.0);
    assert!(hit.get("coverage").is_none());
}

#[test]
fn coverage_changes_the_winner() {
    let fixture = include_str!("../../../tests/fixtures/biome-disc/filtered.tsv");
    let [x, z, d2, hits, all] = best_values(
        fixture
            .lines()
            .find_map(|l| l.strip_prefix("best\t"))
            .unwrap(),
    );
    let fields = r#"
        biomes = ["river"]
        center = [0, 0]
        y = -56
        radius = 512
        cap = 256
        min_radius = 1
        coverage_radius = 128
        min_coverage = 0.41
    "#;
    let expected = json!({
        "condition": 0, "x": x, "z": z, "y": -56,
        "radius": f64::from(d2).sqrt(), "coverage": f64::from(hits) / f64::from(all),
        "biomes": ["river"], "unverified": ["voronoi"]
    });
    let result = run("locate", "1.21.4", fields, &["--seed", "0"], 0);
    assert_eq!(result, format!("{expected}\n"));
}

#[test]
fn biome_disc_checks_full_integer_ranges() {
    for (key, lo, hi) in [
        ("radius", 0, 100_000),
        ("min_radius", 1, 2048),
        ("cap", 1, 2048),
        ("coverage_radius", 1, 2048),
    ] {
        for value in [
            i64::MIN,
            -1,
            lo - 1,
            hi + 1,
            100_000,
            4_294_967_297,
            i64::MAX,
        ] {
            if (lo..=hi).contains(&value) {
                continue;
            }
            let mut spec =
                String::from("biomes = ['river']\ncenter = [0, 0]\nmin_coverage = 0.5\n");
            for (field, default) in [
                ("radius", 0),
                ("min_radius", 1),
                ("cap", 2048),
                ("coverage_radius", 1),
            ] {
                let n = if field == key { value } else { default };
                spec.push_str(&format!("{field} = {n}\n"));
            }
            let error = run("check", "1.21.4", &spec, &[], 2);
            assert_eq!(error, format!("biome_disc {key} must be {lo}..={hi}\n"));
        }
    }
    for (radius, size) in [(0, 1), (100_000, 2048)] {
        let spec = format!(
            r#"
            biomes = ["river"]
            center = [0, 0]
            radius = {radius}
            min_radius = {size}
            cap = {size}
            coverage_radius = {size}
            min_coverage = 1.0
        "#
        );
        run("check", "1.21.4", &spec, &[], 0);
    }
}

#[test]
fn biome_disc_rejects_zero_minimum_and_local_area() {
    for (fields, reason) in [
        ("min_radius = 0", "biome_disc min_radius"),
        (
            "min_radius = 1\narea = { min = [0, 0], max = [1, 1] }",
            "unknown field `area`",
        ),
    ] {
        let spec = format!("biomes = ['river']\ncenter = [2, 2]\nradius = 0\n{fields}");
        let error = run("search", "1.21.4", &spec, &[], 2);
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn biome_disc_search_matches_use_condition_id() {
    let spec = r#"
        id = "all"
        dimension = "nether"
        biomes = ["basalt_deltas", "crimson_forest", "nether_wastes", "warped_forest", "soul_sand_valley"]
        center = [2, -2]
        radius = 0
        min_radius = 1
        cap = 1
        coverage_radius = 1
        min_coverage = 1.0
    "#;
    let result = run("search", "1.21.4", spec, &["--matches"], 0);
    assert_eq!(result.lines().count(), 64);
    for line in result.lines() {
        let seed: Value = serde_json::from_str(line).unwrap();
        let hit = &seed["matches"][0];
        assert_eq!(hit["condition"], "all");
        assert!(hit.get("type").is_none());
        assert_eq!(hit["radius"], 1.0);
        assert_eq!(hit["coverage"], 1.0);
    }
}

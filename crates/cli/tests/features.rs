use serde_json::{Value, json};
use std::{fs, process::Command};

fn cli(spec: &str, args: &[&str], code: i32) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "features-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap()
    ));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("spec.toml"), spec).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(code), "{result:?}");
    let output = if code == 0 {
        result.stdout
    } else {
        result.stderr
    };
    String::from_utf8(output).unwrap()
}

fn locate(spec: &str, seed: i64) -> Vec<Value> {
    let args = ["locate", "spec.toml", "--seed", &seed.to_string()];
    cli(spec, &args, 0)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn search(spec: &str, seed: i64) -> Vec<Value> {
    let spec = format!("{spec}\n[seeds]\nrange=[{seed},{}]", seed + 1);
    cli(&spec, &["search", "spec.toml", "--matches"], 0)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

const QUAD: &str = "version='1.21.4'
area={min=[0,0], max=[1023,1023]}
[[condition]]
type='structure_cluster'
id='witch'
structure='swamp_hut'
count=4
radius=128";

#[test]
fn witch_volume_and_afk_use_ground_heights() {
    // Independent player-row sweep in lowy/tests/quad_volume.rs.
    let seed = 1_407_375_204_674_607_i64;
    let hits = locate(QUAD, seed);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["condition"], "witch");
    assert_eq!(hits[0]["volume"], 1323);
    assert_eq!(hits[0]["afk"], json!([439, 47, 438]));
    let inclusive = format!("{QUAD}\nmin_volume=1323");
    assert_eq!(
        search(&inclusive, seed),
        [json!({"seed": seed, "matches": hits})]
    );
    let spec = format!("{QUAD}\n[seeds]\nrange=[{seed},{}]", seed + 1);
    let ranked = cli(&spec, &["search", "spec.toml", "--top", "1"], 0);
    let summary: Value = serde_json::from_str(ranked.lines().last().unwrap()).unwrap();
    assert_eq!(summary["top"][0]["score"], hits[0]["radius"]);
    let strict = format!("{QUAD}\nmin_volume=1324");
    assert!(locate(&strict, seed).is_empty());
    assert!(search(&strict, seed).is_empty());
}

#[test]
fn structure_seed_lines_leave_out_sister_terrain() {
    // Sisters share huts but not terrain, so a "sisters":"all" line has no volume.
    let base = 1_407_375_204_674_607_i64 & 0xffff_ffff_ffff;
    let spec = format!(
        "biome_check=false\n{QUAD}\n[seeds]\nstructure_range=[{base},{}]",
        base + 1
    );
    let out = cli(&spec, &["search", "spec.toml", "--matches"], 0);
    let hits: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["sisters"], "all");
    let found = &hits[0]["matches"][0];
    assert_eq!(found["condition"], "witch");
    assert!(found.get("volume").is_none());
    assert!(found.get("afk").is_none());
}

#[test]
fn witch_volume_rejects_other_clusters() {
    let pair = QUAD.replace("count=4", "count=2");
    let hits = locate(&pair, 1_407_375_204_674_607);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].get("volume").is_none());
    assert!(hits[0].get("afk").is_none());
    for invalid in [
        QUAD.replace("count=4", "count=2"),
        QUAD.replace("swamp_hut", "trial_chambers"),
    ] {
        let spec = format!("{invalid}\nmin_volume=0");
        assert!(cli(&spec, &["check", "spec.toml"], 2).contains("min_volume"));
    }
}

const MONUMENT: &str = "version='1.21.1'
area={min=[0,0], max=[1023,1023]}
[[condition]]
id='ocean'
type='monument_cluster'
count=4
radius=1024";

#[test]
fn monument_quads_follow_cubiomes() {
    // The original viability grid has no qualifying quad. Its supplement
    // uses the same columns and cubiomes calls on two known pool placements.
    let fixture = include_str!("../../../tests/fixtures/god-seed-features/monuments.tsv");
    let rows: Vec<Vec<i64>> = fixture
        .lines()
        .skip(1)
        .map(|line| {
            line.split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(rows.len(), 16);
    for quad in rows.as_chunks::<4>().0 {
        let seed = quad[0][0];
        let viable = quad.iter().all(|row| row[7] == 1);
        let members: Vec<_> = quad.iter().map(|row| [row[3], row[4]]).collect();
        let base = seed & ((1 << 48) - 1);
        let pool = include_str!("../../../tests/fixtures/pool-join/bases.tsv")
            .lines()
            .skip(1)
            .map(|line| {
                let mut fields = line.split_whitespace();
                [(); 3].map(|_| fields.next().unwrap().parse::<i64>().unwrap())
            })
            .find(|row| row[0] == base)
            .unwrap();
        let [_, score, tier] = pool;
        let unchecked = format!("biome_check=false\n{MONUMENT}");
        let hits = locate(&unchecked, seed);
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit["condition"], "ocean");
        assert_eq!(hit["members"], json!(members));
        assert_eq!(hit["tier"], tier);
        let centiblocks = (hit["radius"].as_f64().unwrap() * 100.0).round() as i64;
        assert_eq!(centiblocks, score);
        if tier == 2 {
            // The diameter from (600,296) to (408,552) is 320 blocks.
            assert_eq!(hit["center"], json!([504.0, 424.0]));
        }
        assert_eq!(hit["unverified"], json!(["biome"]));
        assert_eq!(
            locate(&format!("{unchecked}\ntier=3"), seed).len(),
            usize::from(tier == 3)
        );
        let checked = locate(MONUMENT, seed);
        assert_eq!(checked.len(), usize::from(viable));
        if viable {
            assert_eq!(checked[0]["members"], json!(members));
            assert_eq!(checked[0]["tier"], tier);
            assert_eq!(checked[0]["viable"], true);
            assert_eq!(
                search(MONUMENT, seed),
                [json!({"seed": seed, "matches": checked})]
            );
        } else {
            assert!(search(MONUMENT, seed).is_empty());
        }
    }
}

#[test]
fn monument_bounds_and_errors() {
    // Four viable monuments from the original oracle grid. Two centers
    // are 624 blocks apart on X alone, so they cannot meet either tier.
    let grid = include_str!("../../../tests/fixtures/monument/viability.tsv");
    let mut viable = Vec::new();
    for line in grid.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let [seed, rx, rz, x, z, _, _, ok] =
            [(); 8].map(|_| fields.next().unwrap().parse::<i64>().unwrap());
        if seed == 1 && (2..=3).contains(&rx) && (-4..=-3).contains(&rz) && ok == 1 {
            viable.push([x, z]);
        }
    }
    assert_eq!(viable.len(), 4);
    assert_eq!(viable[2][0] - viable[0][0], 624);
    let wide = MONUMENT
        .replace(
            "min=[0,0], max=[1023,1023]",
            "min=[1024,-2048], max=[2047,-1025]",
        )
        .replace("radius=1024", "radius=2048");
    assert!(locate(&wide, 1).is_empty());

    let seed = 39_827_326_290_057_520;
    let edge = MONUMENT.replace("radius=1024", "radius=160");
    assert_eq!(locate(&edge, seed).len(), 1);
    assert!(locate(&MONUMENT.replace("radius=1024", "radius=159"), seed).is_empty());
    assert!(locate(&MONUMENT.replace("1023,1023", "599,1023"), seed).is_empty());

    // Translated quad far from origin must match when inside area, even with radius=160.
    let shifted = engine::quad::move_to(seed & ((1 << 48) - 1), 10, -7);
    let far = format!(
        "biome_check=false\n{}",
        MONUMENT
            .replace(
                "min=[0,0], max=[1023,1023]",
                "min=[5120,-3584], max=[6143,-2561]"
            )
            .replace("radius=1024", "radius=160")
    );
    let far_hits = locate(&far, shifted);
    assert_eq!(far_hits.len(), 1);
    assert_eq!(far_hits[0]["tier"], 2);
    assert!(locate(&far.replace("radius=160", "radius=159"), shifted).is_empty());

    for invalid in [
        MONUMENT.replace("count=4", "count=2"),
        format!("{MONUMENT}\ntier=4"),
    ] {
        cli(&invalid, &["check", "spec.toml"], 2);
    }
    let narrow = MONUMENT.replace("1023,1023", "400,1023");
    let err = cli(&narrow, &["locate", "spec.toml", "--seed", "1"], 2);
    assert!(err.contains("area too small for monument_cluster"), "{err}");
}

#[test]
fn monument_cluster_consumes_pool_seeds() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("features-pool-seeds-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let base = 39_827_326_290_057_520_i64 & ((1 << 48) - 1);
    let shifted = engine::quad::move_to(base, 8, -9);
    fs::write(
        dir.join("seeds.jsonl"),
        format!(
            "{{\"seed48\":{shifted},\"a_window\":[0,0],\"b_window\":[8,-9],\"a_score\":12000,\"a_meta\":0,\"b_score\":16000,\"b_meta\":2}}\n"
        ),
    )
    .unwrap();
    let spec = "version='1.21.4'
biome_check=false
[seeds]
file='seeds.jsonl'
[area]
min=[-5120,-5120]
max=[5119,5119]
[[condition]]
id='ocean'
type='monument_cluster'
count=4
radius=160
tier=2";
    fs::write(dir.join("spec.toml"), spec).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .current_dir(&dir)
        .args(["search", "spec.toml", "--matches"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let out = String::from_utf8(result.stdout).unwrap();
    let hits: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["seed"], shifted);
    assert_eq!(hits[0]["sisters"], "all");
    assert_eq!(hits[0]["matches"][0]["condition"], "ocean");
    assert_eq!(hits[0]["matches"][0]["tier"], 2);
    assert_eq!(hits[0]["in"]["b_window"], json!([8, -9]));
}

#[test]
fn low_y_huts_match_footprints() {
    let heights = include_str!("../../lowy/tests/fixtures/footprints.txt");
    let biomes = include_str!("../../../tests/fixtures/god-seed-features/huts.tsv");
    let mut swamp_heights = Vec::new();
    let mut rejected = false;
    assert_eq!(heights.lines().count(), 419);
    assert_eq!(biomes.lines().count(), 420);
    for (line, biome) in heights.lines().zip(biomes.lines().skip(1)) {
        let row: Vec<i64> = line
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect();
        let [seed, x, z] = [row[0], row[1], row[2]];
        let avg = row[4..67].iter().sum::<i64>() / 63;
        let mut fields = biome.split_whitespace();
        let oracle = [(); 4].map(|_| fields.next().unwrap().parse::<i64>().unwrap());
        assert_eq!(oracle[..3], row[..3]);
        let swamp = oracle[3] == 6;
        if avg > 0 || (!swamp && rejected) {
            continue;
        }
        let radius = x.abs().max(z.abs());
        let spec = format!(
            "version='1.21.4'\narea={{min=[{x},{z}],max=[{x},{z}]}}\n\
             [[condition]]\nid='deep'\ntype='low_y_hut'\nradius={radius}"
        );
        let inclusive = format!("{spec}\nmax_avg_y={avg}");
        let expected = json!({"condition":"deep","x":x,"z":z,"avg_y":avg as f64,
                              "unverified":["surface"]});
        if !swamp {
            assert!(locate(&inclusive, seed).is_empty());
            let unchecked = format!("biome_check=false\n{inclusive}");
            let hits = locate(&unchecked, seed);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0]["avg_y"], expected["avg_y"]);
            assert_eq!(hits[0]["unverified"], json!(["biome"]));
            rejected = true;
            continue;
        }
        swamp_heights.push(avg);
        assert_eq!(locate(&inclusive, seed), std::slice::from_ref(&expected));
        assert_eq!(locate(&spec, seed).len(), usize::from(avg <= -40));
        assert!(locate(&format!("{spec}\nmax_avg_y={}", avg - 1), seed).is_empty());
        let smaller = inclusive.replace(
            &format!("radius={radius}"),
            &format!("radius={}", radius - 1),
        );
        assert!(locate(&smaller, seed).is_empty());
        if avg == -47 {
            assert_eq!(
                search(&spec, seed),
                [json!({"seed":seed,"matches":[expected]})]
            );
        }
    }
    assert!(rejected);
    assert_eq!(swamp_heights, [-30, -16, -47, -45]);
}

#[test]
fn low_y_bad_height_exits_two() {
    let spec = "version='1.21.4'\narea={min=[0,0],max=[1,1]}\n\
                [[condition]]\ntype='low_y_hut'\nradius=1\nmax_avg_y=-65";
    assert!(cli(spec, &["check", "spec.toml"], 2).contains("max_avg_y"));
}

#[test]
fn low_y_hut_wide_scan_finds_deep_hut() {
    let spec = "version='1.21.4'
area={min=[-200000,-200000], max=[200000,200000]}
[[condition]]
id='deep'
type='low_y_hut'
radius=200000
max_avg_y=-40";
    let hits = locate(spec, -143_551_518_615_525_778);
    assert_eq!(
        hits,
        [json!({"condition":"deep","x":15008,"z":-2784,"avg_y":-54.0,"unverified":["surface"]})]
    );
}

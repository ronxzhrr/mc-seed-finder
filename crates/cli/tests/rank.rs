use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const HITS: &str = include_str!("../../../tests/fixtures/rank/hits.jsonl");
const CONFIRMED: &str = include_str!("../../../tests/fixtures/rank/confirmed.jsonl");

struct Run(PathBuf);

impl Run {
    fn new(input: &str) -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let thread = std::thread::current().id();
        let name = format!("rank-{}-{id}-{thread:?}", std::process::id());
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("hits"), input).unwrap();
        fs::write(path.join("confirmed"), CONFIRMED).unwrap();
        Self(path)
    }

    fn cli(&self, args: &[&str], code: i32) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
            .current_dir(&self.0)
            .args(["rank", "--in", "hits"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        assert!(out.stdout.is_empty());
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
        stderr
    }

    fn rows(&self, args: &[&str]) -> Vec<Value> {
        self.cli(&[args, &["--out", "rank.jsonl"]].concat(), 0);
        fs::read_to_string(self.0.join("rank.jsonl"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

fn ids(rows: &[Value]) -> Vec<i64> {
    rows.iter().map(|r| r["seed"].as_i64().unwrap()).collect()
}

fn near(actual: &Value, expected: f64) {
    assert!(
        (actual.as_f64().unwrap() - expected).abs() < 1e-10,
        "{actual} != {expected}"
    );
}

fn tagged(row: &Value, tag: &str) -> bool {
    row["tags"].as_array().unwrap().iter().any(|t| t == tag)
}

#[test]
fn empirical_scores_and_merge() {
    let rows = Run::new(HITS).rows(&["--in", "confirmed"]);
    assert_eq!(ids(&rows), [1, 2, 5, 4, 3]);
    // All 8 categories are active at weight 1, so each owns 12.5 of the
    // 100-point ideal ceiling. Empirical p stays as a diagnostic only.
    let share = 12.5;
    let q_witch_1 = 0.90 + (16. / 144.) * 0.10;
    let q_lowy_2 = (15_f64 / 18.).powf(1.5);
    let q_lowy_3 = (12_f64 / 18.).powf(1.5);
    let scores = [
        share * (q_witch_1 + 1. + 1. + 0.90 + 1.),
        share * (0.45 * 0.625 + q_lowy_2 + 1. + 1.),
        share * 2.75,
        share * (0.225 + 0.70 + 0.5 + 0.5 + 0.5),
        share * (0.225 + 0.70 + q_lowy_3 + 0.36 + 0.5),
    ];
    let ideals = [
        scores[0],
        share * (0.45 + q_lowy_2 + 1. + 1.),
        scores[2],
        scores[3],
        scores[4],
    ];
    for i in 0..scores.len() {
        near(&rows[i]["score"], scores[i]);
        near(&rows[i]["ideal_score"], ideals[i]);
        assert_eq!(rows[i]["buckets"]["overall"], i + 1);
    }
    // (row, key, value, p, q, d, ideal_score, score).
    for (i, key, value, p, q, d, ideal_score, score) in [
        (
            0,
            "witch",
            1764.,
            0.2,
            q_witch_1,
            1.,
            share * q_witch_1,
            share * q_witch_1,
        ),
        (0, "trial", 100., 0.2, 1., 1., share, share),
        (0, "fortress", 9., 0.2, 0.90, 1., share * 0.90, share * 0.90),
        (
            1,
            "witch",
            882.,
            0.4,
            0.45,
            0.625,
            share * 0.45,
            share * 0.45 * 0.625,
        ),
        (
            1,
            "low_y",
            -55.,
            0.4,
            q_lowy_2,
            1.,
            share * q_lowy_2,
            share * q_lowy_2,
        ),
        (1, "monument", 3., 0.4, 1., 1., share, share),
        (2, "slime", 35., 0.2, 1., 1., share, share),
        (2, "geode", 21., 0.2, 1., 1., share, share),
        (
            2,
            "biome_disc",
            128.,
            0.2,
            0.75,
            1.,
            share * 0.75,
            share * 0.75,
        ),
        (3, "biome_disc", 64., 0.4, 0.5, 1., share * 0.5, share * 0.5),
        (3, "trial", 0., 0.8, 0., 1., 0., 0.),
        (4, "monument", 2., 0.8, 0.70, 1., share * 0.70, share * 0.70),
    ] {
        let c = &rows[i]["categories"][key];
        for (k, expected) in [
            ("value", value),
            ("p", p),
            ("q", q),
            ("d", d),
            ("ideal_score", ideal_score),
            ("score", score),
        ] {
            near(&c[k], expected);
        }
    }
    assert_eq!(rows[2]["categories"].as_object().unwrap().len(), 3);
    assert!(rows[2]["buckets"].get("max_trial").is_none());
    assert_eq!(rows[0]["in"]["source"], "pool");
    assert_eq!(rows[0]["future"], 17);
    assert_eq!(rows[0]["stagec"]["total"]["vault"], 45);
}

#[test]
fn rare_category_counts_all_seeds() {
    // Four seeds across five lines, one full-quality geode hit: diagnostic
    // P=1/4 while ideal ceiling assigns 100 to the single active category.
    let input = r#"{"seed":1,"matches":[{"geodes":20}]}
{"seed":1,"matches":[]}
{"seed":2,"matches":[]}
{"seed":3,"matches":[]}
{"seed":4,"matches":[]}"#;
    let rows = Run::new(input).rows(&[]);
    near(&rows[0]["categories"]["geode"]["p"], 0.25);
    near(&rows[0]["ideal_score"], 100.);
    near(&rows[0]["score"], 100.);
}

#[test]
fn retention_and_hub_geometry() {
    let rows = Run::new(HITS).rows(&["--in", "confirmed", "--top", "1"]);
    // Seed 1 dominates 2, which survives only through jackpot. Seed 3's
    // acute triangle has center (3,7/8), radius 25/8 < 4 < 5 < 10.
    // Seed 4 is dominated by 3. Seed 5 only wins the river bucket.
    assert_eq!(ids(&rows), [1, 2, 5, 3]);
    assert_eq!(
        rows[0]["buckets"],
        json!({"overall":1,"ultra_low_y":1,"max_trial":1,"best_monument":1})
    );
    assert_eq!(rows[1]["buckets"], json!({}));
    assert_eq!(rows[2]["buckets"], json!({"lowy_river":1}));
    assert_eq!(rows[3]["buckets"], json!({"compact_hub":1}));
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(tagged(r, "jackpot"), i == 0 || i == 1);
        assert_eq!(tagged(r, "pareto"), i == 0 || i == 3);
        for bucket in r["buckets"].as_object().unwrap().keys() {
            assert!(tagged(r, bucket));
        }
    }
}

#[test]
fn pareto_and_best_match() {
    // A distant 8 loses to 7 at the origin: D(400000)=1/3, so 0.8/3 < 0.7.
    // Two active categories (witch, fortress) share 50 points each.
    // Seed 2 trades witch volume for crossroads and wins no bucket.
    let input = r#"{"seed":1,"matches":[{"crossroads":8,"x":400000,"z":0},{"crossroads":7,"x":0,"z":0}]}
{"seed":2,"matches":[{"volume":882},{"crossroads":7}]}
{"seed":3,"matches":[{"volume":1764},{"crossroads":4}]}
{"seed":4,"matches":[{"volume":441},{"crossroads":1}]}"#;
    let rows = Run::new(input).rows(&["--top", "1"]);
    assert_eq!(ids(&rows), [3, 2, 1]);
    near(&rows[2]["score"], 35.);
    near(&rows[2]["ideal_score"], 35.);
    near(&rows[2]["categories"]["fortress"]["value"], 7.);
    assert!(tagged(&rows[1], "pareto"));
    assert_eq!(rows[1]["buckets"], json!({}));
}

#[test]
fn sister_cap_and_ties() {
    // Same low 48 bits, lower score for seed 7. Tied winners sort by signed seed.
    let input = r#"{"seed":7,"matches":[{"chunks":1}]}
{"seed":281474976710663,"matches":[{"chunks":30}]}
{"seed":-281474976710649,"matches":[{"chunks":30}]}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(ids(&rows), [-281474976710649, 281474976710663]);
    near(&rows[0]["categories"]["slime"]["p"], 2. / 3.);
    let run = Run::new(input);
    fs::write(run.0.join("cap.toml"), "sister_cap = 1").unwrap();
    assert_eq!(
        ids(&run.rows(&["--config", "cap.toml"])),
        [-281474976710649]
    );
}

#[test]
fn sisters_compete_in_each_list() {
    // All three trade witch volume for trial count. The weakest overall
    // misses the capped frontier but ranks first by trial count.
    let input = r#"{"seed":7,"matches":[{"volume":1764}],"stagec":{"total":{"trial_spawner":1}}}
{"seed":281474976710663,"matches":[{"volume":882}],"stagec":{"total":{"trial_spawner":2}}}
{"seed":562949953421319,"matches":[{"volume":1}],"stagec":{"total":{"trial_spawner":3}}}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(ids(&rows), [7, 281474976710663, 562949953421319]);
    assert!(tagged(&rows[0], "pareto"));
    assert!(tagged(&rows[1], "pareto"));
    assert!(!tagged(&rows[2], "pareto"));
    assert_eq!(rows[2]["buckets"], json!({"max_trial":1}));
    assert_eq!(rows[1]["buckets"], json!({"overall":2,"max_trial":2}));
    assert_eq!(rows[0]["buckets"], json!({"overall":1}));
}

#[test]
fn jackpot_sisters_bypass_the_cap() {
    // The two ordinary sisters tie on the frontier. The other two qualify
    // by tier or depth and should each leave both places available.
    let input = r#"{"seed":7,"matches":[{"tier":3},{"volume":1}]}
{"seed":281474976710663,"matches":[{"volume":2}]}
{"seed":562949953421319,"matches":[{"volume":2}]}
{"seed":844424930131975,"matches":[{"avg_y":-55}]}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(rows.len(), 4);
    for row in &rows {
        assert!(tagged(row, "overall"));
        assert!(tagged(row, "pareto"));
        assert_eq!(
            tagged(row, "jackpot"),
            row["seed"] == 7 || row["seed"] == 844424930131975_i64
        );
    }
}

#[test]
fn missing_all_axes_has_no_frontier() {
    let input = r#"{"seed":1,"matches":[{"chunks":30}]}
{"seed":2,"matches":[{"geodes":10}]}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| !tagged(row, "pareto")));
    assert_eq!(ids(&Run::new(input).rows(&["--top", "1"])), [1]);
}

#[test]
fn each_threshold_awards_jackpot() {
    let input = r#"{"seed":1,"matches":[{"avg_y":-60}]}
{"seed":2,"matches":[{"tier":3}]}
{"seed":3,"matches":[],"stagec":{"total":{"trial_spawner":80}}}
{"seed":4,"matches":[{"avg_y":-54},{"tier":2}],"stagec":{"total":{"trial_spawner":79}}}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(rows.len(), 4);
    for row in &rows {
        assert_eq!(tagged(row, "jackpot"), row["seed"] != 4);
    }
}

#[test]
fn config_overrides_and_errors() {
    let run = Run::new(HITS);
    let config = "top = 1\nd0 = 25000\n[w]\nwitch = 3.0\n[jackpot]\navg_y = -56\ntier = 3\ntrial_spawner = 90\n";
    fs::write(run.0.join("rank.toml"), config).unwrap();
    let args = ["--in", "confirmed", "--config", "rank.toml"];
    let rows = run.rows(&args);
    // Seed 2 misses both stricter thresholds but still qualifies on tier alone.
    // Active weight = 3 + 7 = 10 -> witch owns 30 points, each other owns 10.
    assert_eq!(ids(&rows), [1, 2, 3, 5]);
    assert!(tagged(&rows[1], "jackpot"));
    assert_eq!(rows[1]["buckets"], json!({}));
    let q_witch_1 = 0.90 + (16. / 144.) * 0.10;
    near(&rows[0]["score"], 30. * q_witch_1 + 39.);
    // --top wins over config. At 4*d0, D=1/3. Witch ideal=13.5, score=4.5.
    run.cli(&[&args[..], &["--top", "5", "--out", "all"]].concat(), 0);
    let all = fs::read_to_string(run.0.join("all")).unwrap();
    assert_eq!(all.lines().count(), 5);
    let second: Value = serde_json::from_str(all.lines().nth(1).unwrap()).unwrap();
    assert_eq!(second["seed"], 2);
    near(&second["categories"]["witch"]["ideal_score"], 13.5);
    near(&second["categories"]["witch"]["score"], 4.5);
    let errors = [
        "unknown=1",
        "[w]\nwitches=1",
        "[jackpot]\ntiers=3",
        "d0=0",
        "top=-1",
        "min_ideal_score=-1",
        "min_ideal_score=101",
    ];
    for (i, invalid) in errors.iter().enumerate() {
        let name = format!("bad{i}.toml");
        fs::write(run.0.join(&name), invalid).unwrap();
        run.cli(&["--config", &name], 2);
    }
    run.cli(&["--top", "0"], 2);
    run.cli(&["--min-ideal-score", "-1"], 2);
    run.cli(&["--min-ideal-score", "101"], 2);
    run.cli(&["--min-ideal-score", "nan"], 2);
}

#[test]
fn default_output_and_summary() {
    let run = Run::new(HITS);
    let summary = run.cli(&["--in", "confirmed", "--top", "1"], 0);
    for count in [
        "read=5",
        "kept=4",
        "overall=1",
        "ultra_low_y=1",
        "max_trial=1",
        "best_monument=1",
        "compact_hub=1",
        "lowy_river=1",
    ] {
        assert!(summary.contains(count), "{summary}");
    }
    let mut dirs = fs::read_dir(run.0.join("out")).unwrap();
    let path = dirs.next().unwrap().unwrap().path();
    let name = path.file_name().unwrap().to_str().unwrap();
    assert_eq!(name.len(), 20);
    assert!(name.ends_with("-rank") && name.as_bytes()[8] == b'-');
    let digits = name[..8].bytes().chain(name[9..15].bytes());
    assert!(digits.into_iter().all(|b| b.is_ascii_digit()));
    let data = fs::read_to_string(path.join("L4_godseeds.jsonl")).unwrap();
    assert_eq!(data.lines().count(), 4);
}

#[test]
fn missing_axes_and_metadata() {
    // Seed 10 wins witch. Seed 20 has a real zero crossroads value,
    // strictly better than a missing one. Both dominate the empty seed.
    let input = r#"{"seed":10,"matches":[{"volume":100}],"in":{"a":true}}
{"seed":20,"matches":[{"crossroads":0}]}
{"seed":10,"matches":[{"volume":50,"extra":7}],"in":{"b":2}}
{"seed":30,"matches":[]}"#;
    let rows = Run::new(input).rows(&["--top", "1"]);
    assert_eq!(ids(&rows), [10, 20]);
    assert!(rows.iter().all(|r| tagged(r, "pareto")));
    assert_eq!(rows[0]["in"], json!({"a":true,"b":2}));
    assert_eq!(rows[0]["matches"][1]["extra"], 7);
}

#[test]
fn repeated_members_have_finite_hub() {
    // With binary roundoff, 0.1 can lie just outside the circle centered
    // at 0.2 through 0.3. The repeated endpoint must not form a triangle.
    let input = r#"{"seed":1,"matches":[{"members":[[0.1,0]]}]}
{"seed":2,"matches":[{"members":[[0,0]]}]}
{"seed":3,"matches":[{"members":[[0,0],[2,0]]}]}"#;
    let run = Run::new(input);
    fs::write(
        run.0.join("extra"),
        r#"{"seed":1,"matches":[{"members":[[0.1,0],[0.3,0]]}]}"#,
    )
    .unwrap();
    let rows = run.rows(&["--in", "extra"]);
    // Radii in seed order are 0.1, 0, 1.
    assert_eq!(ids(&rows), [1, 2, 3]);
    assert_eq!(rows[0]["buckets"]["compact_hub"], 2);
    assert_eq!(rows[1]["buckets"]["compact_hub"], 1);
    assert_eq!(rows[2]["buckets"]["compact_hub"], 3);
}

#[test]
fn merge_keeps_distinct_matches_once() {
    let run = Run::new(r#"{"seed":1,"matches":[{"condition":"a","volume":100}]}"#);
    fs::write(
        run.0.join("extra"),
        r#"{"seed":1,"matches":[{"volume":100,"condition":"a"},{"condition":"b","volume":100}]}"#,
    )
    .unwrap();
    let rows = run.rows(&["--in", "extra", "--in", "hits"]);
    assert_eq!(ids(&rows), [1]);
    assert_eq!(
        rows[0]["matches"],
        json!([{"condition":"a","volume":100},{"condition":"b","volume":100}])
    );
}

#[test]
fn lowy_river_requires_deep_disc() {
    // The larger surface disc still scores in biome_disc. Only the deep
    // discs compete in lowy_river, including the boundary at -40.
    let input = r#"{"seed":1,"matches":[{"biomes":["river"],"radius":100,"y":64}]}
{"seed":2,"matches":[{"biomes":["river"],"radius":10,"y":-40}]}
{"seed":3,"matches":[{"biomes":["river"],"radius":20,"y":-39},{"biomes":["river"],"radius":5,"y":-50}]}
{"seed":4,"matches":[{"biomes":["river"],"radius":30}]}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(rows.len(), 4);
    for row in rows {
        match row["seed"].as_i64().unwrap() {
            1 | 4 => assert!(!tagged(&row, "lowy_river")),
            2 => assert_eq!(row["buckets"]["lowy_river"], 1),
            3 => assert_eq!(row["buckets"]["lowy_river"], 2),
            _ => unreachable!(),
        }
        assert!(row["categories"]["biome_disc"].is_object());
    }
}

#[test]
fn bucket_order_and_members() {
    // Smaller monument radius wins a tier tie. Hubs span all clusters,
    // so seed 1's radius is 10 and seed 2's is 5. Only 1 has river.
    let input = r#"{"seed":1,"matches":[{"tier":3,"radius":2,"members":[[0,0],[4,0]]},
{"members":[[10,0],[20,0]]},{"biomes":["river"],"radius":12,"y":-40}]}
{"seed":2,"matches":[{"tier":3,"radius":5,"members":[[0,0],[10,0]]},
{"biomes":["plains"],"radius":64,"y":-56}]}"#;
    let rows = Run::new(&input.replace(",\n", ",")).rows(&[]);
    assert_eq!(ids(&rows), [2, 1]);
    assert_eq!(rows[1]["buckets"]["best_monument"], 1);
    assert_eq!(rows[0]["buckets"]["compact_hub"], 1);
    assert_eq!(rows[1]["buckets"]["lowy_river"], 1);
    assert!(rows[0]["buckets"].get("lowy_river").is_none());
}

#[test]
fn ideal_monument_radius_and_tier_gap() {
    // All-L2 batch: p=1 must not zero out scores; tighter radius scores higher.
    let all_l2 = r#"{"seed":1,"matches":[{"tier":2,"radius":160}]}
{"seed":2,"matches":[{"tier":2,"radius":144}]}
{"seed":3,"matches":[{"tier":2,"radius":128}]}
{"seed":4,"matches":[{"tier":2}]}"#;
    let rows = Run::new(all_l2).rows(&[]);
    assert_eq!(ids(&rows), [3, 2, 1, 4]);
    near(&rows[0]["score"], 70.);
    near(&rows[1]["score"], 50.);
    near(&rows[2]["score"], 30.);
    near(&rows[3]["score"], 30.);
    near(&rows[0]["categories"]["monument"]["p"], 1.);
    assert!(rows[0]["categories"]["monument"]["score"].as_f64().unwrap() > 0.);

    // L3 keeps a 15-point jump above L2 and rewards radius down to 64.
    let mixed = r#"{"seed":1,"matches":[{"tier":2,"radius":128}]}
{"seed":2,"matches":[{"tier":3,"radius":128}]}
{"seed":3,"matches":[{"tier":3,"radius":96}]}
{"seed":4,"matches":[{"tier":3,"radius":64}]}
{"seed":5,"matches":[{"tier":3}]}"#;
    let rows = Run::new(mixed).rows(&[]);
    assert_eq!(ids(&rows), [4, 3, 2, 5, 1]);
    near(&rows[0]["score"], 100.);
    near(&rows[1]["score"], 92.5);
    near(&rows[2]["score"], 85.);
    near(&rows[3]["score"], 85.);
    near(&rows[4]["score"], 70.);
}

#[test]
fn monument_subsets_do_not_score_as_quads() {
    // A nearby pair or triple carries tier but is not an L3 quad farm.
    let input = r#"{"seed":1,"matches":[{"tier":3,"radius":64,"subset":2,"members":[[0,0],[64,0]]}]}
{"seed":2,"matches":[{"tier":3,"radius":64,"subset":3,"members":[[0,0],[64,0],[0,64]]}]}
{"seed":3,"matches":[{"tier":3,"radius":64}]}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(rows.len(), 3);
    let row = |seed: i64| rows.iter().find(|r| r["seed"] == seed).unwrap();
    near(&row(3)["score"], 100.);
    for seed in [1, 2] {
        assert!(row(seed)["categories"].get("monument").is_none());
        assert!(row(seed)["score"].as_f64().unwrap() < 85.);
    }
}

#[test]
fn witch_full_volume_low_y_tiebreak() {
    // Below full volume (1763 at y=-64) earns no low-Y bonus and loses to 1764.
    // At full volume (1764), lower AFK y strictly improves q up to 1.0 at y=-64.
    let input = r#"{"seed":1,"matches":[{"volume":1763,"afk":[0,-64,0]}]}
{"seed":2,"matches":[{"volume":1764}]}
{"seed":3,"matches":[{"volume":1764,"afk":[0,73,0]}]}
{"seed":4,"matches":[{"volume":1764,"afk":[0,66,0]}]}
{"seed":5,"matches":[{"volume":1764,"afk":[0,59,0]}]}
{"seed":6,"matches":[{"volume":1764,"afk":[0,-64,0]}]}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(ids(&rows), [6, 5, 4, 3, 2, 1]);
    near(&rows[0]["score"], 100.);
    near(&rows[1]["score"], 90. + (21. / 144.) * 10.);
    near(&rows[2]["score"], 90. + (14. / 144.) * 10.);
    near(&rows[3]["score"], 90. + (7. / 144.) * 10.);
    near(&rows[4]["score"], 90.);
    near(&rows[5]["score"], (1763. / 1764.) * 90.);
    // Only seed 6 is Pareto-optimal when witch is the sole axis.
    assert!(tagged(&rows[0], "pareto"));
    assert!(rows[1..].iter().all(|r| !tagged(r, "pareto")));
}

#[test]
fn fortress_and_lowy_curves() {
    let fortress = r#"{"seed":1,"matches":[{"crossroads":4}]}
{"seed":2,"matches":[{"crossroads":5}]}
{"seed":3,"matches":[{"crossroads":5,"chain":3}]}
{"seed":4,"matches":[{"crossroads":5,"chain":5}]}
{"seed":5,"matches":[{"crossroads":6}]}
{"seed":6,"matches":[{"crossroads":8}]}
{"seed":7,"matches":[{"crossroads":10}]}"#;
    let rows = Run::new(fortress).rows(&[]);
    assert_eq!(ids(&rows), [7, 6, 5, 4, 3, 2, 1]);
    for (i, expected) in [100., 80., 60., 50., 47.5, 45., 36.]
        .into_iter()
        .enumerate()
    {
        near(&rows[i]["score"], expected);
    }

    let lowy = r#"{"seed":1,"matches":[{"avg_y":-40}]}
{"seed":2,"matches":[{"avg_y":-49}]}
{"seed":3,"matches":[{"avg_y":-58}]}
{"seed":4,"matches":[{"avg_y":-64}]}"#;
    let rows = Run::new(lowy).rows(&[]);
    assert_eq!(ids(&rows), [3, 4, 2, 1]);
    near(&rows[0]["score"], 100.);
    near(&rows[1]["score"], 100.);
    near(&rows[2]["score"], 100. * 0.5_f64.powf(1.5));
    near(&rows[3]["score"], 0.);
    // Raw avg_y still breaks ties in ultra_low_y and Pareto.
    assert_eq!(rows[1]["buckets"]["ultra_low_y"], 1);
    assert_eq!(rows[0]["buckets"]["ultra_low_y"], 2);
    assert!(tagged(&rows[1], "pareto"));
    assert!(!tagged(&rows[0], "pareto"));
}

#[test]
fn ideal_score_batch_independence_and_audit_gate() {
    let target = r#"{"seed":1,"matches":[{"volume":1764,"afk":[0,59,0]},{"tier":2,"radius":144}]}"#;
    let solo = Run::new(target).rows(&[]);
    let batch = format!(
        "{target}\n\
         {{\"seed\":2,\"matches\":[{{\"volume\":1764,\"afk\":[0,66,0]}},{{\"tier\":2,\"radius\":158}}]}}\n\
         {{\"seed\":3,\"matches\":[{{\"volume\":1000}},{{\"tier\":2,\"radius\":160}}]}}"
    );
    let multi = Run::new(&batch).rows(&[]);
    assert_eq!(multi[0]["seed"], 1);
    near(
        &multi[0]["ideal_score"],
        solo[0]["ideal_score"].as_f64().unwrap(),
    );
    near(&multi[0]["score"], solo[0]["score"].as_f64().unwrap());

    // Audit gate uses pure ideal_score (ignoring distance decay) and always keeps jackpots.
    let gated = r#"{"seed":1,"matches":[{"volume":1764,"afk":[400000,59,0]},{"tier":2,"radius":144}]}
{"seed":2,"matches":[{"volume":882},{"tier":2,"radius":160}]}
{"seed":3,"matches":[{"volume":100},{"tier":3,"radius":128}]}"#;
    let run = Run::new(gated);
    fs::write(run.0.join("gate.toml"), "min_ideal_score = 70.0\n").unwrap();
    // Seed 1: ideal=(91.4583 + 50)/2 = 70.729 >= 70 (even though distant score < 70).
    // Seed 2: ideal=(45 + 30)/2 = 37.5 < 70 -> dropped.
    // Seed 3: ideal=(5.1 + 85)/2 = 45.05 < 70, but tier 3 jackpot -> kept!
    let rows = run.rows(&["--config", "gate.toml"]);
    assert_eq!(ids(&rows), [3, 1]);
    assert!(tagged(&rows[0], "jackpot"));
    assert!(rows[1]["ideal_score"].as_f64().unwrap() >= 70.);
    assert!(rows[1]["score"].as_f64().unwrap() < 70.);

    // CLI --min-ideal-score beats config.
    let run2 = Run::new(gated);
    fs::write(run2.0.join("gate.toml"), "min_ideal_score = 70.0\n").unwrap();
    let stricter = run2.rows(&["--config", "gate.toml", "--min-ideal-score", "80"]);
    assert_eq!(ids(&stricter), [3]);
}

#[test]
fn trial_rank_uses_effective_towers_only_after_complete_analysis() {
    let input = r#"{"seed":1,"matches":[],"stagec":{"total":{"trial_spawner":80,"effective_trial_spawner":1,"vault":999}}}
{"seed":2,"matches":[],"stagec":{"total":{"trial_spawner":2}}}
{"seed":3,"matches":[],"stagec":{"total":{"trial_spawner":90,"effective_trial_spawner":null}}}"#;
    let rows = Run::new(input).rows(&[]);
    assert_eq!(ids(&rows), [2, 1, 3]);
    near(&rows[1]["categories"]["trial"]["value"], 1.);
    assert!(rows[2]["categories"].get("trial").is_none());
    assert!(!tagged(&rows[2], "jackpot"));
}

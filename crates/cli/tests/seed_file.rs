use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

const HUT: &str = include_str!("../../../tests/specs/hut-search.toml");
const FILE: &str = "file = 'seeds.jsonl'";

struct Run(PathBuf);

impl Run {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "seeds-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn cli(&self, args: &[&str], code: i32) -> (String, String) {
        let result = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        (
            String::from_utf8(result.stdout).unwrap(),
            String::from_utf8(result.stderr).unwrap(),
        )
    }

    fn search(&self, source: &str, args: &[&str]) -> String {
        self.write("spec.toml", &HUT.replace("range = [0, 16]", source));
        let (out, err) = self.cli(&[&["search", "spec.toml"], args].concat(), 0);
        assert!(err.is_empty(), "{err}");
        out
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn rows(text: &str) -> Vec<Value> {
    text.lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}

#[test]
fn world_file_matches_range() {
    let run = Run::new();
    let mut input = String::new();
    let mut expected = String::new();
    for line in include_str!("../../../tests/fixtures/seed-file/huts.tsv")
        .lines()
        .skip(1)
    {
        let mut fields = line.split_whitespace().map(|v| v.parse::<i64>().unwrap());
        let [seed, x, z] = [(); 3].map(|_| fields.next().unwrap());
        let row = format!("{}\n", json!({"seed":seed}));
        input.push_str(&row);
        if x <= 95 && z <= 511 {
            expected.push_str(&row);
        }
    }
    run.write("seeds.jsonl", &input);
    assert_eq!(run.search("range = [0, 3]", &[]), expected);
    assert_eq!(run.search(FILE, &[]), expected);
    let absolute = format!("file = '{}'", run.0.join("seeds.jsonl").display());
    assert_eq!(run.search(&absolute, &[]), expected);
}

#[test]
fn structure_file_matches_range() {
    let run = Run::new();
    run.write("seeds.jsonl", r#"{"seed48":2}"#);
    let expected = "{\"seed\":2,\"sisters\":\"all\"}\n";
    assert_eq!(run.search("structure_range = [2, 3]", &[]), expected);
    assert_eq!(run.search(FILE, &[]), expected);
}

#[test]
fn file_matches_keep_fields_in_order() {
    let run = Run::new();
    let input = r#"{"seed":2,"x":[1,null,{"seed48":2}],"ok":true}

{"seed48":0,"id":"hut"}
{"seed":2}"#;
    fs::create_dir(run.0.join("specs")).unwrap();
    run.write("specs/seeds.jsonl", input);
    let spec = HUT
        .replace("range = [0, 16]", FILE)
        .replace("threads = 0", "threads = 3");
    run.write("specs/test.toml", &spec);
    let hits = rows(&run.cli(&["search", "specs/test.toml", "--matches"], 0).0);
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0]["seed"], 2);
    assert_eq!(hits[0]["in"], json!({"x":[1,null,{"seed48":2}],"ok":true}));
    assert_eq!(hits[1]["seed"], 0);
    assert_eq!(hits[1]["sisters"], "all");
    assert_eq!(hits[1]["in"], json!({"id":"hut"}));
    assert_eq!(hits[2]["seed"], 2);
    assert_eq!(hits[2]["in"], json!({}));
    assert_eq!(hits[0]["matches"], hits[2]["matches"]);
    assert_eq!(hits[0]["matches"][0]["x"], 80);
    assert_eq!(hits[0]["matches"][0]["z"], 160);
}

#[test]
fn bad_seed_rows_name_the_line() {
    let run = Run::new();
    run.write("spec.toml", &HUT.replace("range = [0, 16]", FILE));
    for bad in [
        "{",
        "[]",
        "{}",
        r#"{"seed":0,"seed48":2}"#,
        r#"{"seed":null}"#,
        r#"{"seed":1,"seed":2}"#,
        r#"{"seed":0,}"#,
        r#"{"seed":0}{}"#,
        r#"{"seed":0,"x":[1,]}"#,
        r#"{"seed":9223372036854775808}"#,
        r#"{"seed":-9223372036854775809}"#,
        r#"{"seed48":-1}"#,
        r#"{"seed48":281474976710656}"#,
        r#"{"seed48":1.2}"#,
    ] {
        run.write("seeds.jsonl", &format!("{{\"seed\":1}}\n  \n{bad}\n"));
        let (_, err) = run.cli(&["search", "spec.toml"], 2);
        assert!(err.starts_with("seeds file line 3: "), "{bad}: {err}");
    }
    run.write(
        "seeds.jsonl",
        r#"{"seed":9223372036854775807}
{"seed":-9223372036854775808}
{"seed48":281474976710655}"#,
    );
    run.search(FILE, &[]);
}

#[test]
fn check_defers_opening_seed_file() {
    let run = Run::new();
    run.write("spec.toml", &HUT.replace("range = [0, 16]", FILE));
    run.cli(&["check", "spec.toml"], 0);
    assert!(
        run.cli(&["search", "spec.toml"], 2)
            .1
            .contains("seeds.jsonl")
    );
}

#[test]
fn file_checkpoint_rejects_edits() {
    let run = Run::new();
    let input = "{\"seed\":0}\n\n{\"seed\":2}\n";
    run.write("seeds.jsonl", input);
    let flags = ["--checkpoint", "cp"];
    assert_eq!(rows(&run.search(FILE, &flags)).len(), 2);
    let mut cp: Value =
        serde_json::from_str(&fs::read_to_string(run.0.join("cp")).unwrap()).unwrap();
    assert_eq!(cp["next"], 3);
    assert_eq!(cp["mode"], "file");
    assert!(cp["path"].as_str().unwrap().ends_with("seeds.jsonl"));
    assert_eq!(cp["bytes"], input.len());
    // printf '{"seed":0}\n\n{"seed":2}\n' | sha256sum
    assert_eq!(
        cp["sha256"],
        "977c1e8efdb52a4082e9189479bae59125029b6f436d71efbc7d2fc399a4e66c"
    );
    assert!(run.search(FILE, &flags).is_empty());
    cp["next"] = json!(1);
    run.write("cp", &cp.to_string());
    assert_eq!(run.search(FILE, &flags), "{\"seed\":2}\n");
    for changed in [input.replace('0', "2"), format!("{input}{{")] {
        run.write("seeds.jsonl", &changed);
        let (_, err) = run.cli(&["search", "spec.toml", "--checkpoint", "cp"], 2);
        assert!(
            err.contains("checkpoint") && err.contains("seeds file"),
            "{err}"
        );
    }
}

#[test]
fn file_checkpoint_restores_top() {
    let run = Run::new();
    let spec = include_str!("../../../tests/specs/quad-hut.toml");
    run.write(
        "spec.toml",
        &format!("{spec}\n[seeds]\n{FILE}\nthreads = 2"),
    );
    run.write(
        "seeds.jsonl",
        "{\"seed48\":0}\n{\"seed\":281474976710656}\n",
    );
    let args = [
        "search",
        "spec.toml",
        "--checkpoint",
        "cp",
        "--top",
        "2",
        "--live",
        "--progress",
        "1",
    ];
    let (out, log) = run.cli(&args, 0);
    let events = rows(&log);
    assert_eq!(events.iter().filter(|v| v["event"] == "hit").count(), 2);
    let hits = rows(&out);
    assert_eq!(hits[2]["complete"], true);
    assert_eq!(hits[2]["top"][0]["sisters"], "all");
    assert_eq!(hits[2]["top"][1]["seed"], 281474976710656_i64);
    assert_eq!(rows(&run.cli(&args, 0).0), [hits[2].clone()]);
}

#[test]
fn pool_seeds_feed_search() {
    let run = Run::new();
    let joined = json!({"a":0,"b":0,"ra":0,"rb":0,"seeds":1,"offset":[0,0],
        "a_score":9,"a_meta":1,"b_score":12,"b_meta":3});
    run.write("joined", &joined.to_string());
    run.cli(
        &["pool", "seeds", "--in", "joined", "--out", "seeds.jsonl"],
        0,
    );
    let hits = rows(&run.search(FILE, &["--matches"]));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["sisters"], "all");
    assert_eq!(
        hits[0]["in"],
        json!({"a_window":[0,0],"b_window":[0,0],
            "a_score":9,"a_meta":1,"b_score":12,"b_meta":3})
    );
}

#[test]
fn file_expands_sisters_in_upper_bit_order() {
    let run = Run::new();
    run.write("seeds.jsonl", r#"{"seed48":0,"family":17}"#);
    let spec = HUT
        .replace("range = [0, 16]", FILE)
        .replace("biome_check = false", "biome_check = true");
    run.write("spec.toml", &spec);
    let (out, err) = run.cli(&["search", "spec.toml", "--matches"], 0);
    assert!(err.is_empty());
    let hits = rows(&out);
    let expected: Vec<i64> = include_str!("../../../tests/fixtures/seed-file/sisters.tsv")
        .lines()
        .skip(1)
        .map(|upper| upper.parse::<i64>().unwrap() << 48)
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(hits.len(), expected.len());
    for (hit, seed) in hits.iter().zip(expected) {
        assert_eq!(hit["seed"], seed);
        assert!(hit.get("sisters").is_none());
        assert_eq!(hit["in"], json!({"family":17}));
    }
}

#[test]
fn file_matches_keep_hit_order_across_threads() {
    let run = Run::new();
    run.write(
        "seeds.jsonl",
        "{\"seed48\":0,\"family\":17}\n{\"seed48\":0,\"family\":17}\n",
    );
    let spec = HUT
        .replace("range = [0, 16]", FILE)
        .replace("biome_check = false", "biome_check = true");
    run.write("serial.toml", &spec.replace("threads = 0", "threads = 1"));
    run.write("parallel.toml", &spec.replace("threads = 0", "threads = 4"));
    let (serial, err) = run.cli(&["search", "serial.toml", "--matches"], 0);
    assert!(err.is_empty(), "{err}");
    let (parallel, _) = run.cli(&["search", "parallel.toml", "--matches"], 0);
    assert_eq!(parallel, serial);
    let hits = rows(&parallel);
    // The cubiomes sister list, twice: duplicate rows repeat their hits in file order.
    let upper = include_str!("../../../tests/fixtures/seed-file/sisters.tsv")
        .lines()
        .skip(1)
        .map(|upper| upper.parse::<i64>().unwrap() << 48);
    let expected: Vec<i64> = upper.clone().chain(upper).collect();
    let seeds: Vec<i64> = hits
        .iter()
        .map(|hit| hit["seed"].as_i64().unwrap())
        .collect();
    assert_eq!(seeds, expected);
    assert!(
        hits.iter()
            .any(|hit| hit["matches"].as_array().is_some_and(|m| !m.is_empty()))
    );
}

#[test]
fn file_metadata_preserves_number_precision() {
    let run = Run::new();
    let input = r#"{"n":18446744073709551617,"se\u0065d":0,"more":[0.1234567890123456789]}"#;
    run.write("seeds.jsonl", input);
    let hit = run.search(FILE, &["--matches"]);
    assert!(hit.contains("18446744073709551617"), "{hit}");
    assert!(hit.contains("0.1234567890123456789"), "{hit}");
    assert!(rows(&hit)[0]["in"].get("seed").is_none());
}

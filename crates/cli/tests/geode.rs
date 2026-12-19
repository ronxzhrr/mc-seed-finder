use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn with_spec(command: &str, input: &str, args: &[&str]) -> std::process::Output {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "geode-{}-{}.toml",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&path, input).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .arg(command)
        .arg(&path)
        .args(args)
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    output
}

fn run(command: &str, args: &[&str]) -> Vec<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args([command, "tests/specs/geode-cluster.toml"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn oracle() -> Vec<(i64, Option<Value>)> {
    let mut rows = Vec::new();
    for line in include_str!("../../../tests/fixtures/geode/cli.tsv")
        .lines()
        .skip(2)
    {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [version, seed, cx, cz, radius, x, z, count, cracked] = fields[..] else {
            panic!("{line}");
        };
        assert_eq!([version, cx, cz, radius], ["1.21.4", "-107", "311", "512"]);
        let seed = seed.parse::<i64>().unwrap();
        assert_eq!(seed, rows.len() as i64);
        let [x, z, geodes, cracked] = [x, z, count, cracked].map(|v| v.parse::<i32>().unwrap());
        let hit = (geodes >= 18).then(|| {
            json!({
                "condition": 0, "x": x, "z": z,
                "geodes": geodes, "cracked": cracked, "unverified": ["terrain"]
            })
        });
        rows.push((seed, hit));
    }
    assert_eq!(rows.len(), 64);
    assert_eq!(rows.iter().filter(|(_, hit)| hit.is_some()).count(), 34);
    rows
}

#[test]
fn search_geode_cluster() {
    let expected: Vec<_> = oracle()
        .into_iter()
        .filter_map(|(seed, hit)| hit.map(|line| json!({"seed": seed, "matches": [line]})))
        .collect();
    let mut actual = run("search", &["--matches"]);
    actual.sort_by_key(|line| line["seed"].as_i64().unwrap());
    assert_eq!(actual, expected);
}

#[test]
fn locate_geode_cluster() {
    for (seed, expected) in oracle() {
        let actual = run("locate", &["--seed", &seed.to_string()]);
        assert_eq!(actual, expected.as_slice(), "seed {seed}");
    }
}

#[test]
fn geode_match_uses_id_or_index() {
    let input = include_str!("../../../tests/specs/geode-cluster.toml");
    let condition = &input[input.find("[[condition]]").unwrap()..];
    let spec = format!("{input}\nid = \"afk\"\n{condition}");
    let output = with_spec("locate", &spec, &["--seed", "1"]);
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let mut expected = oracle()[1].1.clone().unwrap();
    let lines = String::from_utf8(output.stdout).unwrap();
    let mut rows = lines.lines();
    for id in [json!("afk"), json!(1)] {
        expected["condition"] = id;
        let row: Value = serde_json::from_str(rows.next().unwrap()).unwrap();
        assert_eq!(row, expected);
    }
    assert_eq!(rows.next(), None);
}

#[test]
fn geode_radius_limit() {
    let input = include_str!("../../../tests/specs/geode-cluster.toml");
    let check = |radius| {
        let spec = input.replace("radius = 512", &format!("radius = {radius}"));
        with_spec("check", &spec, &[])
    };
    for radius in [0, 100_000] {
        let output = check(radius);
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
    }
    for radius in [100_001, i64::from(u32::MAX), i64::MAX] {
        let output = check(radius);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, b"geode_cluster radius must be 0..=100000\n");
    }
}

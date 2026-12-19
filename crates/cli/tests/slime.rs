use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

const SPEC: &str = r#"
version = "1.21.4"
seeds = { range = [0, 64], threads = 1 }
area = { min = [0, 0], max = [0, 0] }

[[condition]]
type = "slime_cluster"
center = [0, 0]
radius = 1024
min_chunks = 38
"#;

fn invoke(command: &str, spec: &str, extra: &[&str], code: i32) -> Output {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "slime-{}-{}.toml",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&path, spec).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .arg(command)
        .arg(&path)
        .args(extra)
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    output
}

fn run(command: &str, spec: &str, extra: &[&str], code: i32) -> Vec<Value> {
    let output = invoke(command, spec, extra, code);
    if code != 0 {
        assert!(
            output.stdout.is_empty() && !output.stderr.is_empty(),
            "{output:?}"
        );
        return Vec::new();
    }
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn passing_seeds() -> impl Iterator<Item = i64> {
    include_str!("../../../tests/fixtures/slime/search.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.parse().unwrap())
}

fn oracle_match(condition: Value) -> Value {
    let row: Vec<i64> = include_str!("../../../tests/fixtures/slime/best.tsv")
        .lines()
        .find(|line| line.starts_with("0\t"))
        .unwrap()
        .split_whitespace()
        .map(|field| field.parse().unwrap())
        .collect();
    assert_eq!(&row[..4], &[0, 0, 0, 1024]);
    json!({"condition":condition,"x":row[4],"z":row[5],"chunks":row[6]})
}

#[test]
fn search_slime_cluster() {
    let expected: Vec<_> = passing_seeds().map(|seed| json!({"seed":seed})).collect();
    assert_eq!(expected.len(), 24);
    assert_eq!(run("search", SPEC, &[], 0), expected);
}

#[test]
fn locate_slime_cluster() {
    let expected = oracle_match(json!(0));
    assert_eq!(
        run("locate", SPEC, &["--seed", "0"], 0),
        std::slice::from_ref(&expected)
    );
    let single = SPEC.replace("[0, 64]", "[0, 1]");
    assert_eq!(
        run("search", &single, &["--matches"], 0),
        [json!({"seed":0,"matches":[expected]})]
    );
    let above = single.replace("min_chunks = 38", "min_chunks = 40");
    assert!(run("search", &above, &[], 0).is_empty());
    assert_eq!(run("locate", &above, &["--seed", "0"], 0), [expected]);

    let (_, second) = single.split_once("[[condition]]").unwrap();
    let pair = format!("{single}id = \"farm\"\n[[condition]]{second}");
    let matches = [oracle_match(json!("farm")), oracle_match(json!(1))];
    assert_eq!(run("locate", &pair, &["--seed", "0"], 0), matches);
    assert_eq!(
        run("search", &pair, &["--matches"], 0),
        [json!({"seed":0,"matches":matches})]
    );
}

#[test]
fn slime_structure_range() {
    let spec = SPEC.replace("range =", "structure_range =");
    let expected: Vec<_> = passing_seeds()
        .map(|seed| json!({"seed":seed,"sisters":"all"}))
        .collect();
    assert_eq!(run("search", &spec, &[], 0), expected);
    let single = spec.replace("[0, 64]", "[0, 1]");
    assert_eq!(
        run("search", &single, &["--matches"], 0),
        [json!({"seed":0,"sisters":"all","matches":[oracle_match(json!(0))]})]
    );
}

#[test]
fn slime_invalid_spec() {
    let limit = invoke("check", &SPEC.replace("1024", "100000"), &[], 0);
    assert!(limit.stderr.is_empty());
    for radius in ["100001", "4294967296", "9223372036854775807"] {
        let over = invoke("check", &SPEC.replace("1024", radius), &[], 2);
        assert!(over.stdout.is_empty());
        assert_eq!(
            String::from_utf8(over.stderr).unwrap(),
            "slime_cluster radius must be 0..=100000\n"
        );
    }
    for bad in [
        format!("{SPEC}extra = 0"),
        SPEC.replace("1024", "-1"),
        SPEC.replace("1024", "4294967295"),
        SPEC.replace("38", "-1"),
        SPEC.replace("center = [0, 0]", "center = [1]"),
        SPEC.replace("center = [0, 0]", "center = [2147483647, 0]"),
        SPEC.replace("center = [0, 0]", "center = [4, -4]")
            .replace("1024", "5"),
    ] {
        run("check", &bad, &[], 2);
    }
}

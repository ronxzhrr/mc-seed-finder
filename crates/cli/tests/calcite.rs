use serde_json::{Value, json};
use std::process::Command;

fn run(args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .args(["scout", "calcite"])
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
fn scout_calcite_cli_contract() {
    let args = ["--seed", "0", "--version", "1.21.4"];
    let output = run(
        &[
            &args[..],
            &["--center", "1312,2464", "--radius", "64", "--top", "5"],
        ]
        .concat(),
        0,
    );
    let mut order = Vec::new();
    for line in output.lines() {
        let hit: Value = serde_json::from_str(line).unwrap();
        assert_eq!(hit.as_object().unwrap().len(), 7);
        assert_eq!(hit["size"], 64);
        assert_eq!(
            hit["unverified"],
            json!(["calcite_rule", "voronoi", "carvers"])
        );
        let int = |key: &str| hit[key].as_i64().unwrap();
        let (x, z) = (int("x"), int("z"));
        assert_eq!((x % 64, z % 64), (0, 0));
        let distance = (x + 32 - 1312).pow(2) + (z + 32 - 2464).pow(2);
        assert!(distance <= 64 * 64);
        let (columns, peaks, coarse) = (int("columns"), int("stony_peaks"), int("coarse"));
        assert!((0..=4096).contains(&peaks));
        assert!((0..=peaks).contains(&columns));
        assert!((0..=columns.min(256)).contains(&coarse));
        order.push((-columns, distance, x, z));
    }
    assert_eq!(order.len(), 5);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(order[0].0 < order[4].0);

    assert_eq!(
        run(&[&args[..], &["--radius", "10001"]].concat(), 2).trim(),
        "scout calcite --radius must be 0..=10000"
    );
    for version in ["1.20.6", "1.21.12", "26.1"] {
        assert!(
            run(&["--seed", "0", "--version", version, "--radius", "0"], 2).contains("--version")
        );
    }
    for (flag, value) in [
        ("--window", "17"),
        ("--top", "101"),
        ("--ore", "both"),
        ("--y", "0..16"),
    ] {
        assert!(run(&[&args[..], &[flag, value]].concat(), 2).contains(flag));
    }
    assert!(run(&["--help"], 0).contains("scout calcite --seed S --version V"));
}

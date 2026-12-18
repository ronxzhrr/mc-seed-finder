use serde_json::{Value, json};
use std::process::Command;

fn invoke(args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .args(["scout", "veins"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    if code == 0 {
        assert!(out.stderr.is_empty());
        String::from_utf8(out.stdout).unwrap()
    } else {
        assert!(out.stdout.is_empty());
        String::from_utf8(out.stderr).unwrap().trim().to_owned()
    }
}

#[test]
fn scout_veins_cli_contract() {
    let stdout = invoke(
        &[
            "--seed",
            "5",
            "--version",
            "1.18",
            "--radius",
            "128",
            "--window",
            "64",
            "--top",
            "2",
        ],
        0,
    );
    let rows: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    let mut coarse: Vec<_> = include_str!("../../../tests/fixtures/ore-veins/coarse.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split_whitespace();
            // The raw column stays in the fixture; scores count ore blocks only.
            let [x, z, ore, _raw] =
                std::array::from_fn(|_| fields.next().unwrap().parse::<i64>().unwrap());
            (ore, x, z)
        })
        .collect();
    assert_eq!(coarse.len(), 12);
    coarse.sort_unstable_by_key(|row| std::cmp::Reverse(row.0));
    // Both leading windows have raw hits. Exact ranking reverses their order.
    assert!(rows[0]["coarse"].as_u64().unwrap() < rows[1]["coarse"].as_u64().unwrap());
    let mut keys = Vec::new();
    for row in rows {
        assert_eq!(row.as_object().unwrap().len(), 10);
        let x = row["x"].as_i64().unwrap();
        let z = row["z"].as_i64().unwrap();
        assert_eq!((x % 64, z % 64), (0, 0));
        let d = (x + 32).pow(2) + (z + 32).pow(2);
        assert!(d <= 128 * 128);
        assert_eq!(row["size"], 64);
        let count = |name: &str| row[name].as_u64().unwrap();
        assert_eq!(count("ore"), count("iron") + count("copper"));
        assert!(count("ore") > 0 && count("coarse") > 0);
        assert!(coarse[..6].contains(&(count("coarse") as i64, x, z)));
        assert!(count("ore") + count("raw_blocks") + count("filler") <= 64 * 64 * 104);
        assert_eq!(
            row["unverified"],
            json!(["interpolation", "carvers", "terrain_version"])
        );
        keys.push((std::cmp::Reverse(count("ore")), d, x, z));
    }
    assert!(keys[0] < keys[1]);

    let args = ["--seed", "-42", "--version", "1.21.4"];
    for (flag, value, error) in [
        (
            "--radius",
            "10001",
            "scout veins --radius must be 0..=10000",
        ),
        ("--radius", "-1", "scout veins --radius must be 0..=10000"),
        (
            "--window",
            "17",
            "scout veins --window must be 16..=256 and a multiple of 16",
        ),
        (
            "--window",
            "272",
            "scout veins --window must be 16..=256 and a multiple of 16",
        ),
        ("--top", "0", "scout veins --top must be 1..=100"),
        ("--top", "101", "scout veins --top must be 1..=100"),
        (
            "--ore",
            "gold",
            "scout veins --ore must be iron, copper or both",
        ),
        (
            "--center",
            "-2147483648,0",
            "scout veins --center must be within the world border",
        ),
        ("--center", "-4,2,3", "scout veins --center must be X,Z"),
    ] {
        assert_eq!(invoke(&[&args[..], &[flag, value]].concat(), 2), error);
    }
    for version in ["1.17.1", "1.9", "invalid"] {
        assert_eq!(
            invoke(&["--seed", "1", "--version", version], 2),
            "scout veins --version must be 1.18+"
        );
    }
    for bad in [
        &["--seed", "3"][..],
        &["--version", "1.20"],
        &["--seed", "1", "--version", "1.21", "--seed", "2"],
        &["--seed", "1", "--version", "1.21", "--x", "1"],
    ] {
        assert!(!invoke(bad, 2).is_empty());
    }

    assert!(invoke(&[&args[..], &["--radius", "0"]].concat(), 0).is_empty());
    for (ore, excluded) in [("iron", "copper"), ("copper", "iron")] {
        let single = ["--radius", "0", "--center", "-32,32", "--ore", ore];
        let stdout = invoke(&[&args[..], &single].concat(), 0);
        let row: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!((&row["x"], &row["z"]), (&json!(-64), &json!(0)));
        assert_eq!(row[excluded], 0);
    }
}

#[test]
fn scout_veins_breaks_ties_by_distance_then_origin() {
    let stdout = invoke(
        &[
            "--seed",
            "14",
            "--version",
            "1.19.4",
            "--radius",
            "14",
            "--window",
            "16",
            "--center",
            "2,0",
        ],
        0,
    );
    let rows: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 4);
    for (row, (x, z)) in rows.iter().zip([(0, -16), (0, 0), (-16, -16), (-16, 0)]) {
        assert_eq!(row["ore"], 0);
        assert_eq!(row["x"], x);
        assert_eq!(row["z"], z);
    }
}

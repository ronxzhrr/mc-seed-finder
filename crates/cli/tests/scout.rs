use serde_json::{Value, json};
use std::process::Command;

fn invoke(args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    let (text, empty) = if code == 0 {
        (out.stdout, out.stderr)
    } else {
        (out.stderr, out.stdout)
    };
    assert!(empty.is_empty());
    String::from_utf8(text).unwrap().trim().to_owned()
}

#[test]
fn scout_help_and_validation() {
    assert!(invoke(&[], 2).contains("scout <biomes|calcite|caves|veins> (see scout --help)"));
    let help = invoke(&["scout", "--help"], 0);
    for (cmd, extra, other) in [("caves", "--y", "--ore"), ("veins", "--ore", "--y")] {
        assert!(help.contains(&format!("scout {cmd}")));
        let sub = invoke(&["scout", cmd, "--help"], 0);
        assert!(sub.contains(extra) && sub.contains("--radius"));
        if cmd == "veins" {
            assert!(sub.contains("ore blocks") && sub.contains("raw blocks"));
        }
        let args = ["scout", cmd, "--seed", "-42", "--version", "1.21"];
        for (flag, value, expected) in [
            ("--center", "1,x", "X,Z"),
            ("--top", "x", "1..=100"),
            ("--radius", "x", "0..=10000"),
            ("--window", "x", "16..=256 and a multiple of 16"),
        ] {
            assert_eq!(
                invoke(&[&args[..], &[flag, value]].concat(), 2),
                format!("scout {cmd} {flag} must be {expected}")
            );
        }
        assert!(invoke(&[&args[..], &[other, "1"]].concat(), 2).contains(other));
    }
}

#[test]
fn scout_terrain_versions() {
    for version in ["1.18.2", "1.20.6", "1.21", "1.21.11", "26.1"] {
        let args = [
            "--version",
            version,
            "--seed",
            "0",
            "--window",
            "16",
            "--radius",
            "0",
            "--center",
            "8,8",
        ];
        let line = invoke(&[&["scout", "veins"][..], &args].concat(), 0);
        let row: Value = serde_json::from_str(&line).unwrap();
        if matches!(version, "1.21" | "1.21.11") {
            assert_eq!(row["unverified"], json!(["interpolation", "carvers"]));
        } else {
            assert_eq!(
                row["unverified"],
                json!(["interpolation", "carvers", "terrain_version"])
            );
            assert!(invoke(&[&["scout", "caves"][..], &args].concat(), 2).contains("1.21"));
        }
    }
}

#[test]
fn scout_caves_prefers_diagonal_to_farther_axis() {
    // Equal sky counts. The four diagonals at distance sqrt(512) beat (-32, 0).
    let output = invoke(
        &[
            "scout",
            "caves",
            "--seed",
            "-42",
            "--version",
            "1.21",
            "--center",
            "8,8",
            "--window",
            "16",
            "--y",
            "319..320",
            "--radius",
            "32",
            "--top",
            "9",
        ],
        0,
    );
    let origins: Vec<_> = output
        .lines()
        .map(|line| {
            let row: Value = serde_json::from_str(line).unwrap();
            (row["x"].as_i64().unwrap(), row["z"].as_i64().unwrap())
        })
        .collect();
    assert_eq!(
        origins,
        [
            (0, 0),
            (-16, 0),
            (0, -16),
            (0, 16),
            (16, 0),
            (-16, -16),
            (-16, 16),
            (16, -16),
            (16, 16),
        ]
    );
}

#[test]
fn scout_veins_coarse_excludes_raw() {
    let output = invoke(
        &[
            "scout",
            "veins",
            "--seed",
            "5",
            "--version",
            "1.21",
            "--radius",
            "128",
            "--top",
            "12",
        ],
        0,
    );
    let mut expected = std::collections::BTreeMap::new();
    for line in include_str!("../../../tests/fixtures/ore-veins/coarse.tsv")
        .lines()
        .skip(1)
    {
        let mut fields = line.split_whitespace();
        let [x, z, ore, _raw] =
            std::array::from_fn(|_| fields.next().unwrap().parse::<i64>().unwrap());
        assert!(expected.insert((x, z), ore).is_none());
    }
    assert_eq!(expected.len(), 12);
    for line in output.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let origin = (row["x"].as_i64().unwrap(), row["z"].as_i64().unwrap());
        assert_eq!(row["coarse"], expected.remove(&origin).unwrap());
    }
    assert!(expected.is_empty());
}

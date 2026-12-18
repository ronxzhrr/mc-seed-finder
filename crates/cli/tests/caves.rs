use lowy::{Block, Sampler, Version};
use serde_json::{Value, json};
use std::process::Command;

fn run(args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .args(["scout", "caves"])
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

fn rows(args: &[&str]) -> Vec<Value> {
    run(args, 0)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn int(v: &Value) -> i32 {
    v.as_i64().unwrap().try_into().unwrap()
}

#[test]
fn scout_caves_cli_contract() {
    let hits = rows(&[
        "--seed",
        "123456789",
        "--version",
        "1.21.4",
        "--radius",
        "128",
        "--window",
        "64",
        "--top",
        "2",
    ]);
    assert_eq!(hits.len(), 2);
    let sampler = Sampler::new(123456789, Version::V1_21);
    let mut terrain = sampler.terrain();
    let mut order = Vec::new();
    for hit in &hits {
        let (x, z) = (int(&hit["x"]), int(&hit["z"]));
        assert_eq!((x % 64, z % 64), (0, 0));
        assert!((x + 32).pow(2) + (z + 32).pow(2) <= 128 * 128);
        assert_eq!(hit["size"], 64);
        assert_eq!(hit["y"], json!([-64, 64]));
        assert_eq!(hit["unverified"], json!(["carvers"]));
        let air = int(&hit["air"]);
        assert!(int(&hit["water"]) >= 0 && int(&hit["coarse"]) > 0);
        order.push((-air, (x + 32).pow(2) + (z + 32).pow(2), x, z));
        let p = &hit["pocket"];
        assert!((1..=air).contains(&int(&p["blocks"])));
        let member = [int(&p["x"]), int(&p["y"]), int(&p["z"])];
        assert_eq!(terrain.block(member[0], member[1], member[2]), Block::Air);
        for i in 0..3 {
            let min = int(&p["min"][i]);
            let max = int(&p["max"][i]);
            assert!(min >= [x, -64, z][i] && max < [x + 64, 64, z + 64][i]);
            assert!((min..=max).contains(&member[i]));
        }
    }
    assert!(order[0] < order[1]);
    let (_, _, x, z) = order[0];
    let (mut air, mut water, mut coarse) = (0, 0, 0);
    for cx in (x..x + 64).step_by(16) {
        for cz in (z..z + 64).step_by(16) {
            for bx in cx..cx + 16 {
                for bz in cz..cz + 16 {
                    for y in -64..64 {
                        match terrain.block(bx, y, bz) {
                            Block::Air => {
                                air += 1;
                                coarse += i32::from((bx | bz | y) & 3 == 0);
                            }
                            Block::Water | Block::Lava => water += 1,
                            Block::Solid => {}
                        }
                    }
                }
            }
        }
    }
    assert_eq!(hits[0]["air"], air);
    assert_eq!(hits[0]["water"], water);
    assert_eq!(hits[0]["coarse"], coarse);

    // At the top of the world, equal scores isolate alignment, radius and ties.
    let sky = rows(&[
        "--seed",
        "-42",
        "--version",
        "1.21",
        "--radius",
        "26",
        "--center",
        "-1,0",
        "--window",
        "16",
        "--y",
        "319..400",
    ]);
    let origins: Vec<_> = sky
        .iter()
        .map(|hit| {
            assert_eq!(hit["y"], json!([319, 320]));
            assert_eq!(hit["air"], 256);
            assert_eq!(hit["pocket"]["blocks"], 256);
            (int(&hit["x"]), int(&hit["z"]))
        })
        .collect();
    assert_eq!(
        origins,
        [
            (-16, -16),
            (-16, 0),
            (0, -16),
            (0, 0),
            (-32, -16),
            (-32, 0),
            (-16, -32),
            (-16, 16),
            (0, -32),
            (0, 16),
        ]
    );
    let one = rows(&[
        "--seed",
        "0",
        "--version",
        "1.21",
        "--radius",
        "0",
        "--center",
        "-32,32",
        "--y",
        "-80..-63",
    ]);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0]["y"], json!([-64, -63]));
    assert_eq!(one[0]["size"], 64);
    assert_eq!(one[0]["pocket"]["blocks"], 0);
    assert_eq!(one[0]["air"], 0);
    assert!(rows(&["--seed", "0", "--version", "1.21", "--radius", "0"]).is_empty());

    for (flag, value, message) in [
        (
            "--radius",
            "10001",
            "scout caves --radius must be 0..=10000",
        ),
        ("--radius", "-1", "scout caves --radius must be 0..=10000"),
        ("--top", "0", "--top"),
        ("--top", "101", "--top"),
        ("--window", "17", "--window"),
        ("--window", "272", "--window"),
        ("--window", "0", "--window"),
        ("--y", "320..321", "--y"),
        ("--y", "10..0", "--y"),
        ("--center", "1,2,3", "--center"),
        ("--seed", "1", "--seed"),
        ("--unknown", "1", "--unknown"),
    ] {
        let error = run(&["--seed", "0", "--version", "1.21", flag, value], 2);
        assert!(error.contains(message), "{error}");
        if flag == "--radius" {
            assert_eq!(error.trim(), message);
        }
    }
    assert!(run(&["--version", "1.21"], 2).contains("--seed"));
    assert!(run(&["--seed", "0"], 2).contains("--version"));
    assert!(run(&["--seed", "0", "--version", "1.17", "--radius", "0"], 2).contains("1.21"));
}

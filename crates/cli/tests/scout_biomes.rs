use serde_json::{Value, json};
use std::process::Command;

fn run(args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .args(["scout", "biomes", "--seed", "155"])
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
    String::from_utf8(text).unwrap()
}

fn rows(args: &[&str]) -> Vec<Value> {
    run(&[&["--version", "1.21.4"][..], args].concat(), 0)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn scout_biomes_cli_contract() {
    let hits = rows(&[
        "--biomes",
        "desert,eroded_badlands,lush_caves",
        "--radius",
        "128",
    ]);
    assert_eq!(hits.len(), 10);
    let mut order = Vec::new();
    for hit in &hits {
        let x = hit["x"].as_i64().unwrap();
        let z = hit["z"].as_i64().unwrap();
        let d2 = (x + 32).pow(2) + (z + 32).pow(2);
        assert!(d2 <= 128 * 128);
        assert_eq!((x % 64, z % 64), (0, 0));
        let counts = &hit["per_biome"];
        let desert = counts["desert"].as_u64().unwrap();
        let eroded = counts["eroded_badlands"].as_u64().unwrap();
        let lush = counts["lush_caves"].as_u64().unwrap();
        let cells = desert + eroded + lush;
        assert_eq!(
            *hit,
            json!({
                "x": x, "z": z, "size": 64, "y": [-64, 320],
                "biomes": ["desert", "eroded_badlands", "lush_caves"],
                "cells": cells, "blocks": cells * 64,
                "per_biome": {"desert": desert, "eroded_badlands": eroded, "lush_caves": lush},
                "unverified": ["voronoi"]
            })
        );
        order.push((std::cmp::Reverse(cells), d2, x, z));
    }
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(hits[0]["cells"].as_u64().unwrap() > 0);

    let one = |y| {
        let hits = rows(&[
            "--biomes",
            "desert,lush_caves,eroded_badlands",
            "--center",
            "-8,8",
            "--radius",
            "0",
            "--window",
            "16",
            "--top",
            "1",
            "--y",
            y,
        ]);
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0]["x"].as_i64(), hits[0]["z"].as_i64()),
            (Some(-16), Some(0))
        );
        assert_eq!(hits[0]["size"], 16);
        hits.into_iter().next().unwrap()
    };
    assert_eq!(one("-80..400")["y"], json!([-64, 320]));
    assert_eq!(one("-63..-57")["cells"], 0);
    assert_eq!(one("-63..-53")["per_biome"], one("-60..-56")["per_biome"]);
    assert!(rows(&["--biomes", "desert", "--radius", "0"]).is_empty());

    // At the oracle's winning badlands site, the interval contains just
    // one complete layer. Both partial layers must be discarded.
    let layer = |y| {
        let hits = rows(&[
            "--biomes",
            "eroded_badlands",
            "--center",
            "-32,-96",
            "--radius",
            "0",
            "--y",
            y,
        ]);
        assert_eq!(hits.len(), 1);
        hits[0]["cells"].as_u64().unwrap()
    };
    let whole = layer("-60..-56");
    assert!((1..=256).contains(&whole));
    assert_eq!(layer("-63..-53"), whole);
    assert_eq!(layer("-63..-57"), 0);

    for (args, expected) in [
        (&["--biomes", "desert,unknown_biome"][..], "unknown_biome"),
        (&["--biomes", "nether_wastes"], "nether_wastes"),
        (&["--biomes", ""], "--biomes"),
        (&["--biomes", ","], "--biomes"),
        (&["--biomes", "desert,"], "--biomes"),
        (&[], "--biomes"),
        (
            &["--biomes", "desert", "--radius", "4001"],
            "scout biomes --radius must be 0..=4000",
        ),
        (&["--biomes", "desert", "--top", "101"], "--top"),
        (&["--biomes", "desert", "--window", "17"], "--window"),
        (&["--biomes", "desert", "--y", "320..350"], "--y"),
    ] {
        let error = run(&[&["--version", "1.21.4"][..], args].concat(), 2);
        assert!(error.contains(expected), "{error}");
        if expected.contains("--radius") {
            assert_eq!(error.trim(), expected);
        }
    }
    for v in ["1.20.6", "1.21.99", "26.1"] {
        assert!(run(&["--version", v, "--biomes", "desert"], 2).contains("--version"));
    }
    assert!(run(&["--version", "1.21.3", "--biomes", "pale_garden"], 2).contains("pale_garden"));
}

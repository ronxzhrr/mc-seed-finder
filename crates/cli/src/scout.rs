use engine::biome_disc::Disc;
use engine::scout::calcite;
use engine::scout::{Windows, caves, veins};
use lowy::veins::Ore;
use lowy::{Sampler, Version};
use serde_json::json;
use spec::{BiomeDisc, Dimension};
use std::collections::HashMap;
use std::io::{self, Write};

const USAGE: &str = "\
mc-seed-finder scout all --seed S --version V [--center X,Z] [--radius R] [--window W] [--top N]
mc-seed-finder scout biomes --seed S --version V --biomes a[,b...] [--center X,Z] [--radius R] [--y A..B] [--window W] [--top N]
mc-seed-finder scout calcite --seed S --version V [--center X,Z] [--radius R] [--window W] [--top N]
mc-seed-finder scout caves --seed S --version V [--center X,Z] [--radius R] [--window W] [--top N] [--y A..B]
mc-seed-finder scout veins --seed S --version V [--center X,Z] [--radius R] [--window W] [--top N] [--ore iron|copper|both]";

const HELP: &str = "\
Center defaults to 0,0. Window is a multiple of 16 in 16..=256 (default 64),
and top is 1..=100 (default 10; 5 for scout all).
All requires Java 1.21.x and outputs a combined megaproject report (caves,
veins, calcite, geodes, quarry biomes, and low-Y river), each JSON line tagged
with \"scout\". When --radius is omitted, each category uses its own default.
Biomes require Java 1.21.x and a list of Overworld biomes. Radius is 0..=4000
(default 512). Count whole 4x4x4 cells below the highest solid or fluid block
before carving, within
--y A..B (default and limits -64..320, upper bound excluded).
Calcite, caves and veins allow radius 0..=10000 and sample every fourth block
on each axis, then count the best 3N windows in full.
Calcite requires Java 1.21.x and ranks estimated surface calcite columns in
stony peaks before carving. The rule is unverified. Radius defaults to 4000.
Caves require Java 1.21.x and rank by air before carving. Defaults are radius
2000 and --y -64..64 (upper bound excluded). water counts water and lava.
Veins require Java 1.18+ and use 1.21 terrain. Defaults are radius 4000 and
--ore both. Both passes score ore blocks only and exclude raw blocks.";

fn pair(value: &str, separator: &str) -> Option<[i32; 2]> {
    let (a, b) = value.split_once(separator)?;
    Some([a.parse().ok()?, b.parse().ok()?])
}

fn flags<'a>(cmd: &str, args: &'a [String]) -> Result<HashMap<&'a str, &'a str>, String> {
    let mut flags = HashMap::new();
    let mut args = args.iter().map(String::as_str);
    while let Some(flag) = args.next() {
        match (cmd, flag) {
            (_, "--seed" | "--version" | "--center" | "--radius" | "--window" | "--top")
            | ("biomes", "--biomes" | "--y")
            | ("caves", "--y")
            | ("veins", "--ore") => {}
            _ => return Err(format!("scout {cmd} unexpected argument {flag:?}")),
        }
        let value = args
            .next()
            .filter(|s| !s.starts_with("--") && !s.is_empty())
            .ok_or_else(|| format!("scout {cmd} {flag} must have a value"))?;
        if flags.insert(flag, value).is_some() {
            return Err(format!("scout {cmd} {flag} must be specified only once"));
        }
    }
    Ok(flags)
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    let cmd = command.as_str();
    if args == ["--help"]
        || (matches!(cmd, "all" | "biomes" | "calcite" | "caves" | "veins") && rest == ["--help"])
    {
        println!("{USAGE}\n\n{HELP}");
        return Ok(());
    }
    let default_radius = match cmd {
        "all" => "2000",
        "biomes" => "512",
        "calcite" => "4000",
        "caves" => "2000",
        "veins" => "4000",
        _ => return Err(USAGE.into()),
    };
    let flags = flags(cmd, rest)?;
    let value = |flag: &str, default| flags.get(flag).copied().unwrap_or(default);
    let seed = value("--seed", "")
        .parse()
        .map_err(|_| format!("scout {cmd} --seed must be a signed 64-bit integer"))?;
    let version = value("--version", "");
    let is_121 = version == "1.21" || version.starts_with("1.21.");
    let supported = spec::supported_version(version);
    if matches!(cmd, "all" | "biomes" | "calcite" | "caves") {
        if !supported || !is_121 {
            return Err(format!(
                "scout {cmd} --version must be a supported Java 1.21.x release"
            ));
        }
    } else if !supported
        && !matches!(
            version,
            "1.18" | "1.18.1" | "1.18.2" | "1.19" | "1.19.1" | "1.19.2" | "1.19.3" | "1.19.4"
        )
    {
        return Err("scout veins --version must be 1.18+".into());
    }

    let center = pair(value("--center", "0,0"), ",")
        .ok_or_else(|| format!("scout {cmd} --center must be X,Z"))?;
    if center.iter().any(|c| c.unsigned_abs() > 30_000_000) {
        return Err(format!(
            "scout {cmd} --center must be within the world border"
        ));
    }
    let max_radius = if cmd == "biomes" { 4000 } else { 10000 };
    let explicit_radius = flags.contains_key("--radius");
    let radius = value("--radius", default_radius)
        .parse()
        .ok()
        .filter(|r| (0..=max_radius).contains(r))
        .ok_or_else(|| format!("scout {cmd} --radius must be 0..={max_radius}"))?;
    let size = value("--window", "64")
        .parse()
        .ok()
        .filter(|w| (16..=256).contains(w) && w % 16 == 0)
        .ok_or_else(|| format!("scout {cmd} --window must be 16..=256 and a multiple of 16"))?;
    let default_top = if cmd == "all" { "5" } else { "10" };
    let top = value("--top", default_top)
        .parse()
        .ok()
        .filter(|n| (1..=100).contains(n))
        .ok_or_else(|| format!("scout {cmd} --top must be 1..=100"))?;
    let windows = Windows {
        center,
        radius,
        size,
        top,
    };
    let sampler = Sampler::new(seed, Version::V1_21);
    let mut out = io::stdout().lock();
    match cmd {
        "all" => {
            let tree = biome::Tree::for_version(version)
                .ok_or_else(|| format!("unsupported version {version:?}"))?;
            let noise = biome::Noise::new(seed);
            let win_for = |default_r: i32, cap: i32| Windows {
                center,
                radius: if explicit_radius {
                    radius.min(cap)
                } else {
                    default_r
                },
                size,
                top,
            };
            for window in caves::scan(&win_for(2000, 10000), &sampler, [-64, 64]) {
                let mut line = json!(window);
                line["scout"] = json!("caves");
                line["unverified"] = json!(["carvers"]);
                crate::output(writeln!(out, "{line}"))?;
            }
            for window in veins::scan(&win_for(4000, 10000), &sampler, Ore::Both) {
                let counts = window.counts;
                let line = json!({
                    "scout": "veins", "x": window.x, "z": window.z, "size": size,
                    "ore": counts.ore(), "raw_blocks": counts.raw_blocks,
                    "iron": counts.iron, "copper": counts.copper, "filler": counts.filler,
                    "coarse": window.coarse, "unverified": ["interpolation", "carvers"]
                });
                crate::output(writeln!(out, "{line}"))?;
            }
            for window in calcite::scan(&win_for(4000, 10000), &sampler, &noise, tree) {
                let mut line = json!(window);
                line["scout"] = json!("calcite");
                line["unverified"] = json!(["calcite_rule", "voronoi", "carvers"]);
                crate::output(writeln!(out, "{line}"))?;
            }
            let geode_r = if explicit_radius { radius as u32 } else { 4000 };
            if let Some(cluster) = engine::geode::best_cluster(seed, version, center, geode_r) {
                let mut line = json!(cluster);
                line["scout"] = json!("geodes");
                line["unverified"] = json!(["terrain"]);
                crate::output(writeln!(out, "{line}"))?;
            }
            let quarry: Vec<String> = [
                "eroded_badlands",
                "ice_spikes",
                "lush_caves",
                "dripstone_caves",
                "desert",
            ]
            .into_iter()
            .map(String::from)
            .collect();
            for window in engine::scout::biomes::scan(
                &win_for(512, 4000),
                &sampler,
                seed,
                version,
                &quarry,
                [-64, 320],
            )? {
                let line = json!({
                    "scout": "biomes", "x": window.x, "z": window.z, "size": size,
                    "y": [-64, 320], "biomes": quarry,
                    "cells": window.cells, "blocks": window.cells * 64,
                    "per_biome": window.per_biome, "unverified": ["voronoi"]
                });
                crate::output(writeln!(out, "{line}"))?;
            }
            let river_r = if explicit_radius { radius as u32 } else { 2048 };
            let disc_cfg = BiomeDisc {
                id: None,
                dimension: Dimension::Overworld,
                biomes: vec!["river".into()],
                center,
                radius: river_r,
                y: -56,
                scale: 4,
                min_radius: 1,
                cap: 512,
                coverage_radius: None,
                min_coverage: None,
            };
            if let Some(best) = Disc::new(&disc_cfg, version)?.scan(seed) {
                let line = json!({
                    "scout": "lowy_river", "x": best.x, "z": best.z, "y": -56,
                    "radius": ((best.pure_d2 as f64).sqrt() * 100.0).round() / 100.0,
                    "biomes": ["river"], "unverified": ["voronoi"]
                });
                crate::output(writeln!(out, "{line}"))?;
            }
        }
        "biomes" => {
            let y = pair(value("--y", "-64..320"), "..")
                .ok_or("scout biomes --y must be A..B")?
                .map(|v| v.clamp(-64, 320));
            if y[0] >= y[1] {
                return Err(
                    "scout biomes --y must be a nonempty range after clipping to -64..320".into(),
                );
            }
            let mut names: Vec<String> = Vec::new();
            for name in value("--biomes", "").split(',') {
                if !names.iter().any(|seen| seen == name) {
                    names.push(name.to_owned());
                }
            }
            for window in engine::scout::biomes::scan(&windows, &sampler, seed, version, &names, y)?
            {
                let line = json!({
                    "x": window.x, "z": window.z, "size": size, "y": y, "biomes": names,
                    "cells": window.cells, "blocks": window.cells * 64,
                    "per_biome": window.per_biome, "unverified": ["voronoi"]
                });
                crate::output(writeln!(out, "{line}"))?;
            }
        }
        "calcite" => {
            let tree = biome::Tree::for_version(version)
                .ok_or_else(|| format!("unsupported version {version:?}"))?;
            let noise = biome::Noise::new(seed);
            for window in calcite::scan(&windows, &sampler, &noise, tree) {
                let mut line = json!(window);
                line["unverified"] = json!(["calcite_rule", "voronoi", "carvers"]);
                crate::output(writeln!(out, "{line}"))?;
            }
        }
        "caves" => {
            let y = pair(value("--y", "-64..64"), "..")
                .ok_or("scout caves --y must be A..B")?
                .map(|v| v.clamp(-64, 320));
            if y[0] >= y[1] {
                return Err(
                    "scout caves --y must be a nonempty range after clipping to -64..320".into(),
                );
            }
            for window in caves::scan(&windows, &sampler, y) {
                let mut line = json!(window);
                line["unverified"] = json!(["carvers"]);
                crate::output(writeln!(out, "{line}"))?;
            }
        }
        "veins" => {
            let ore = match value("--ore", "both") {
                "iron" => Ore::Iron,
                "copper" => Ore::Copper,
                "both" => Ore::Both,
                _ => return Err("scout veins --ore must be iron, copper or both".into()),
            };
            let mut unverified = vec!["interpolation", "carvers"];
            if !is_121 {
                unverified.push("terrain_version");
            }
            for window in veins::scan(&windows, &sampler, ore) {
                let counts = window.counts;
                let line = json!({
                    "x": window.x, "z": window.z, "size": size,
                    "ore": counts.ore(), "raw_blocks": counts.raw_blocks,
                    "iron": counts.iron, "copper": counts.copper, "filler": counts.filler,
                    "coarse": window.coarse, "unverified": unverified
                });
                crate::output(writeln!(out, "{line}"))?;
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

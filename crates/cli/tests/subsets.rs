use serde_json::Value;
use std::{collections::HashSet, fs, process::Command};

fn run(kind: &str, count: usize, extra: &str, seed: i64) -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "subset-{}-{kind}-{count}-{seed}-{}.toml",
        std::process::id(),
        extra.len()
    ));
    fs::write(&path,format!("version='1.21.4'\narea={{min=[0,0],max=[1023,1023]}}\n[[condition]]\ntype='nearby_cluster'\nstructure='{kind}'\ncount={count}\nradius=128\n{extra}")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
        .arg("locate")
        .arg(path)
        .args(["--seed", &seed.to_string()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let hits: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let mut seen = HashSet::new();
    for h in &hits {
        let mut points: Vec<[i32; 2]> = serde_json::from_value(h["members"].clone()).unwrap();
        assert_eq!(points.len(), count);
        points.sort();
        assert!(seen.insert(points));
        assert!(h["radius"].as_f64().unwrap() <= 128.00000001);
    }
    hits
}

#[test]
fn all_monument_subsets_and_biomes() {
    for (n, expected) in [(2, 6), (3, 4)] {
        let hits = run("monument", n, "tier=3", 15074279630606440);
        assert_eq!(hits.len(), expected);
        assert!(hits.iter().all(|h| h["tier"] == 3 && h["viable"] == true));
        assert!(hits.iter().all(|h| h["subset"] == n));
        assert!(run("monument", n, "tier=3", 156105864941672).is_empty());
    }
}

#[test]
fn hut_subsets_exact_volume() {
    for (n, expected) in [(2, 6), (3, 4)] {
        let hits = run("swamp_hut", n, "", 1407375204674607);
        assert_eq!(hits.len(), expected);
        let max = 441 * n;
        assert!(
            hits.iter()
                .all(|h| h["volume"].as_u64().unwrap() <= max as u64 && h["afk"].is_array())
        );
        let full = run(
            "swamp_hut",
            n,
            &format!("min_volume={max}"),
            1407375204674607,
        );
        assert!(!full.is_empty());
        assert_eq!(
            full,
            hits.into_iter()
                .filter(|h| h["volume"] == max)
                .collect::<Vec<_>>()
        );
    }
}

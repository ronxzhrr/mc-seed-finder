use serde_json::Value;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
}

#[test]
fn presets_list_check_and_locate_work() {
    let list = bin().arg("presets").output().unwrap();
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let list_text = String::from_utf8(list.stdout).unwrap();
    for name in [
        "god-seed",
        "quad-witch",
        "quad-monument",
        "quad-trial",
        "fortress-ssv",
        "low-y-hut",
    ] {
        assert!(
            list_text.contains(name),
            "missing preset {name} in:\n{list_text}"
        );
        let check = bin().args(["check", "--preset", name]).output().unwrap();
        assert!(
            check.status.success(),
            "preset {name} failed check: {}",
            String::from_utf8_lossy(&check.stderr)
        );
        assert!(String::from_utf8_lossy(&check.stdout).starts_with("ok:"));
    }

    // Unknown preset exits 2 and lists available presets.
    let bad = bin()
        .args(["check", "--preset", "nonexistent"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(
        err.contains("unknown preset") && err.contains("god-seed"),
        "{err}"
    );

    // Locate works directly with a preset (no TOML file needed).
    let loc = bin()
        .args(["locate", "--preset", "fortress-ssv", "--seed", "0"])
        .output()
        .unwrap();
    assert!(
        loc.status.success(),
        "{}",
        String::from_utf8_lossy(&loc.stderr)
    );
    let stdout = String::from_utf8(loc.stdout).unwrap();
    assert!(!stdout.is_empty(), "expected fortress-ssv hits on seed 0");
    let first: Value = serde_json::from_str(stdout.lines().next().unwrap()).unwrap();
    assert!(first["crossroads"].as_u64().unwrap() >= 5);
}

#[test]
fn scout_all_returns_tagged_megaproject_report() {
    let out = bin()
        .args([
            "scout",
            "all",
            "--seed",
            "0",
            "--version",
            "1.21.4",
            "--center",
            "0,0",
            "--radius",
            "128",
            "--top",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(!rows.is_empty());
    let kinds: Vec<&str> = rows
        .iter()
        .map(|r| {
            r["scout"]
                .as_str()
                .expect("every scout all row carries scout kind")
        })
        .collect();
    for expected in ["caves", "veins", "calcite", "geodes", "biomes"] {
        assert!(
            kinds.contains(&expected),
            "missing scout category {expected} in {kinds:?}"
        );
    }

    // Non-1.21 version rejected cleanly with exit 2.
    let bad = bin()
        .args(["scout", "all", "--seed", "0", "--version", "1.20.4"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

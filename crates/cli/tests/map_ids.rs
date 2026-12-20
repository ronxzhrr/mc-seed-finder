use biome::Biome;
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

/// A fresh folder per test; `map` runs the CLI inside it.
struct Run(PathBuf);

impl Run {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "map-ids-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn map(&self, args: &[&str]) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
            .args([
                "map",
                "--version",
                "1.21.4",
                "--seed",
                "0",
                "--center",
                "0,0",
            ])
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// RGB pixels of a binary PPM written by `map --out X.ppm`, row 0 north.
fn ppm(path: PathBuf, w: usize, h: usize) -> Vec<[u8; 3]> {
    let bytes = fs::read(path).unwrap();
    let header = format!("P6\n{w} {h}\n255\n").len();
    bytes[header..].as_chunks::<3>().0.to_vec()
}

#[test]
fn ids_grid_and_biome_names() {
    let run = Run::new();
    let stdout = run.map(&[
        "--size", "8x4", "--scale", "16", "--ids", "g.bin", "--out", "m.ppm",
    ]);
    let grid = fs::read(run.0.join("g.bin")).unwrap();
    assert_eq!(grid.len(), 32);

    let json: Value = serde_json::from_str(stdout.trim()).unwrap();
    let names = json["biomes"].as_object().unwrap();
    let mut ids = grid.clone();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(names.len(), ids.len());
    for id in ids {
        assert_eq!(names[&id.to_string()], Biome(id).name());
    }

    // Row-major, north first: the PPM pixel at each index has that biome's colour.
    for (pixel, id) in ppm(run.0.join("m.ppm"), 8, 4).iter().zip(&grid) {
        assert_eq!(pixel, &map::COLOURS[usize::from(*id)]);
    }
}

#[test]
fn stdout_without_ids_is_unchanged() {
    let run = Run::new();
    let stdout = run.map(&["--size", "8x4", "--scale", "16", "--out", "p.ppm"]);
    assert_eq!(
        stdout,
        "{\"path\":\"p.ppm\",\"width\":8,\"height\":4,\"scale\":16,\"x0\":-64,\"z0\":-32,\"y\":64,\"huts\":[]}\n"
    );
}

#[test]
fn no_huts_keeps_only_biome_colours_and_stdout_huts() {
    let run = Run::new();
    // Centre 0,0 at 512x512 and scale 16 has five huts in seed 0.
    let with = run.map(&["--size", "512x512", "--ids", "g.bin", "--out", "with.ppm"]);
    let without = run.map(&[
        "--size",
        "512x512",
        "--ids",
        "h.bin",
        "--no-huts",
        "--out",
        "without.ppm",
    ]);
    let huts: Value = serde_json::from_str(with.trim()).unwrap();
    assert!(!huts["huts"].as_array().unwrap().is_empty());
    let plain: Value = serde_json::from_str(without.trim()).unwrap();
    assert_eq!(huts["huts"], plain["huts"]);

    let grid = fs::read(run.0.join("h.bin")).unwrap();
    assert_eq!(grid.len(), 512 * 512);
    let image = ppm(run.0.join("without.ppm"), 512, 512);
    for (pixel, id) in image.iter().zip(&grid) {
        assert_eq!(pixel, &map::COLOURS[usize::from(*id)]);
    }

    // The default image differs from the no-huts one only where a black marker was painted.
    let marked = ppm(run.0.join("with.ppm"), 512, 512);
    let changed: Vec<_> = marked.iter().zip(&image).filter(|(a, b)| a != b).collect();
    assert!(!changed.is_empty());
    assert!(changed.iter().all(|(a, _)| **a == [0, 0, 0]));
}

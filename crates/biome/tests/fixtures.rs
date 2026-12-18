use biome::{Noise, Tree};
use mcrng::Xoroshiro;
use std::collections::HashMap;
use std::path::Path;

fn rows<const N: usize>(file: &str, expected: usize, mut check: impl FnMut([&str; N])) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/biome")
        .join(file);
    let data = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for line in data.lines().skip(1) {
        let fields = line.split('\t').collect::<Vec<_>>();
        check(fields.try_into().unwrap());
        count += 1;
    }
    assert_eq!(count, expected, "{file}");
}

#[test]
fn xoroshiro() {
    rows("xoroshiro.tsv", 6, |[seed, a, b, c, d]| {
        let mut rng = Xoroshiro::from_seed(seed.parse().unwrap());
        for value in [a, b, c, d] {
            assert_eq!(
                rng.next_long() as i64,
                value.parse::<i64>().unwrap(),
                "seed {seed}"
            );
        }
    });
}

fn points(mut check: impl FnMut(&str, i64, [i32; 3], [i64; 6], &str)) {
    rows(
        "points.tsv",
        1920,
        |[version, seed, x, y, z, t, h, c, e, d, w, name]| {
            let coords = [x, y, z].map(|v| v.parse().unwrap());
            let np = [t, h, c, e, d, w].map(|v| v.parse().unwrap());
            check(version, seed.parse().unwrap(), coords, np, name);
        },
    );
}

#[test]
fn climate() {
    let mut worlds = HashMap::new();
    points(|version, seed, [x, y, z], np, _| {
        let noise = worlds.entry(seed).or_insert_with(|| Noise::new(seed));
        assert_eq!(
            noise.climate(x, y, z),
            np,
            "{version} seed {seed} at {x},{y},{z}"
        );
    });
}

#[test]
fn biome() {
    points(|version, seed, coords, np, name| {
        let biome = Tree::for_version(version).unwrap().biome(&np);
        assert_eq!(biome.name(), name, "{version} seed {seed} at {coords:?}");
    });
}

#[test]
fn diffs() {
    rows("diffs.tsv", 15, |[seed, x, y, z, a, name_a, b, name_b]| {
        let [qx, qy, qz] = [x, y, z].map(|v| v.parse().unwrap());
        let np = Noise::new(seed.parse().unwrap()).climate(qx, qy, qz);
        for (version, name) in [(a, name_a), (b, name_b)] {
            let biome = Tree::for_version(version).unwrap().biome(&np);
            assert_eq!(biome.name(), name, "{version} seed {seed} at {x},{y},{z}");
        }
    });
}

// Regenerate using the commands in tools/lowy-oracle/blocks.c.
use lowy::{Block, Sampler, Version};
use std::time::Instant;

fn rows(data: &str) -> impl Iterator<Item = &str> {
    assert!(data.len() < 1_000_000);
    data.lines().filter(|line| !line.starts_with('#'))
}

#[test]
fn blocks_match_oracle() {
    let mut rows = rows(include_str!("fixtures/blocks.tsv"));
    let classes = [Block::Solid, Block::Air, Block::Water, Block::Lava];
    let mut seen = [false; 4];
    for seed in [0, 123456789, -42] {
        let sampler = Sampler::new(seed, Version::V1_21);
        let mut terrain = sampler.terrain();
        for _ in 0..4096 {
            let line = rows.next().unwrap();
            let mut fields = line.split('\t');
            assert_eq!(fields.next().unwrap().parse::<i64>().unwrap(), seed);
            let [x, y, z] = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
            let class = fields.next().unwrap().parse::<usize>().unwrap();
            assert!(fields.next().is_none());
            assert_eq!(terrain.block(x, y, z), classes[class], "{line}");
            seen[class] = true;
        }
    }
    assert!(rows.next().is_none());
    assert_eq!(seen, [true; 4]);
}

#[test]
fn heights_match_oracle() {
    let mut rows = rows(include_str!("fixtures/heights.tsv"));
    let mut changed = 0;
    for seed in [0, 123456789, -42] {
        let sampler = Sampler::new(seed, Version::V1_21);
        let mut terrain = sampler.terrain();
        for _ in 0..1024 {
            let line = rows.next().unwrap();
            let mut fields = line.split('\t');
            assert_eq!(fields.next().unwrap().parse::<i64>().unwrap(), seed);
            let [x, z, height, pre] =
                std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
            assert!(fields.next().is_none());
            assert_eq!(terrain.height(x, z), height, "{line}");
            // A cached carver mask must not affect either pre-carver query.
            assert_eq!(terrain.height_pre_carver(x, z), pre, "{line}");
            if pre != height {
                changed += 1;
                assert_ne!(terrain.block(x, pre - 1, z), Block::Air, "{line}");
                assert_eq!(terrain.height(x, z), height, "{line}");
            }
        }
    }
    assert!(rows.next().is_none());
    assert!(changed > 0);
}

#[test]
fn named_noises_match_oracle() {
    let mut rows = rows(include_str!("fixtures/noises.tsv"));
    for seed in [0, 123456789] {
        let sampler = Sampler::new(seed, Version::V1_21);
        for id in [
            "calcite",
            "surface",
            "ore_veininess",
            "ore_vein_a",
            "ore_vein_b",
            "ore_gap",
        ] {
            for _ in 0..1500 {
                let line = rows.next().unwrap();
                let mut fields = line.split('\t');
                assert_eq!(fields.next().unwrap().parse::<i64>().unwrap(), seed);
                assert_eq!(fields.next(), Some(id));
                let [x, y, z, value] =
                    std::array::from_fn(|_| fields.next().unwrap().parse::<f64>().unwrap());
                assert!(fields.next().is_none());
                assert_eq!(
                    sampler.noise(id, x, y, z).to_bits(),
                    value.to_bits(),
                    "{line}"
                );
            }
        }
    }
    assert!(rows.next().is_none());
}

#[test]
fn strip_matches_oracle() {
    let mut rows = rows(include_str!("fixtures/strip.tsv"));
    let classes = [Block::Solid, Block::Air, Block::Water, Block::Lava];
    let sampler = Sampler::new(451, Version::V1_21);
    let mut terrain = sampler.terrain();
    for range in [-18..=-14, -2..=1] {
        for x in range.clone() {
            for z in range.clone() {
                let height = terrain.height(x, z);
                let pre = terrain.height_pre_carver(x, z);
                for y in [-64, -40, 0, 62, 63, 100] {
                    let line = rows.next().unwrap();
                    let mut fields = line.split('\t');
                    let point =
                        std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
                    assert_eq!(point, [451, x, z, y], "{line}");
                    let class = fields.next().unwrap().parse::<usize>().unwrap();
                    assert_eq!(terrain.block(x, y, z), classes[class], "{line}");
                    let heights =
                        std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
                    assert_eq!(heights, [height, pre], "{line}");
                    assert!(fields.next().is_none());
                }
            }
        }
    }
    assert!(rows.next().is_none());
}

#[test]
fn full_chunk_block_sweep() {
    let sampler = Sampler::new(0, Version::V1_21);
    let mut terrain = sampler.terrain();
    let start = Instant::now();
    let mut occupied = 0;
    for x in -16..0 {
        for z in 0..16 {
            for y in -64..320 {
                occupied += usize::from(terrain.block(x, y, z) != Block::Air);
            }
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    assert!(occupied > 0 && occupied < 98_304);
    eprintln!("{ms:.3} ms/chunk (98,304 block calls, {occupied} non-air)");
}

use lowy::veins::{Counts, Ore, VeinBlock, Veins};
use lowy::{Block, Sampler, Version};

#[test]
fn vein_blocks_match_cubiomes() {
    let ids = include_bytes!("../../../tests/fixtures/ore-veins/ids.bin");
    assert_eq!(ids.len(), 300_000);
    // Keep the xorshift64 sequence in sync with tools/vein-oracle/oracle.c.
    let mut state = 1_u64;
    let mut draw = |min: i32, count: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        min + (state % count) as i32
    };
    let mut seen = std::collections::BTreeSet::new();
    let (by_seed, remainder) = ids.as_chunks::<100_000>();
    assert!(remainder.is_empty());
    for (seed, expected) in [0, 123456789, -42].into_iter().zip(by_seed) {
        let sampler = Sampler::new(seed, Version::V1_21);
        let veins = Veins::new(&sampler);
        for &id in expected {
            let x = draw(-30_000, 60_001);
            let y = draw(-64, 125);
            let z = draw(-30_000, 60_001);
            assert_eq!(
                veins.vein_block(x, y, z) as i8,
                id as i8,
                "{seed} at {x},{y},{z}"
            );
            seen.insert(id as i8);
        }
    }
    assert_eq!(seen, [-1, 6, 13, 16, 22, 23, 27].into());
}

#[test]
fn vein_window_count_is_exact() {
    let sampler = Sampler::new(123456789, Version::V1_21);
    let veins = Veins::new(&sampler);
    // Windows around each raw block in the cubiomes fixture.
    for (x0, z0, kind) in [(3008, 656, Ore::Copper), (-28128, 25888, Ore::Iron)] {
        let mut terrain = sampler.terrain();
        let mut expected = Counts::default();
        for x in x0..x0 + 16 {
            for z in z0..z0 + 16 {
                for y in -60..=50 {
                    if terrain.block(x, y, z) != Block::Solid {
                        continue;
                    }
                    match veins.vein_block(x, y, z) {
                        VeinBlock::Iron => expected.iron += 1,
                        VeinBlock::Copper => expected.copper += 1,
                        VeinBlock::RawCopper | VeinBlock::RawIron => expected.raw_blocks += 1,
                        VeinBlock::Granite | VeinBlock::Tuff => expected.filler += 1,
                        VeinBlock::None => (),
                    }
                }
            }
        }
        assert!(expected.raw_blocks > 0 && expected.filler > 0);
        assert_eq!(veins.exact_window(x0, z0, 16, Ore::Both), expected);
        let selected = veins.exact_window(x0, z0, 16, kind);
        assert!(selected.raw_blocks > 0);
        match kind {
            Ore::Iron => assert!(selected.iron > 0 && selected.copper == 0),
            Ore::Copper => assert!(selected.copper > 0 && selected.iron == 0),
            Ore::Both => unreachable!(),
        }
    }
}

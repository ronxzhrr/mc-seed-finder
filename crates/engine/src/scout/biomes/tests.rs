use super::*;
use std::sync::OnceLock;

#[test]
fn biome_volume_matches_oracle() {
    let fixture = include_str!("../../../../../tests/fixtures/biome-volume/windows.tsv");
    let mut rows = fixture.lines().filter(|line| !line.starts_with('#'));
    let names = [
        "eroded_badlands",
        "desert",
        "ice_spikes",
        "windswept_gravelly_hills",
        "mangrove_swamp",
        "lush_caves",
        "dripstone_caves",
    ];
    let mut found = [false; 7];
    let windows = Windows {
        center: [0, 0],
        radius: 512,
        size: 64,
        top: 3,
    };
    for seed in [155, 209, 463] {
        let sampler = Sampler::new(seed, lowy::Version::V1_21);
        let world = World::new(seed, "1.21.4", &sampler).unwrap();
        // Each tally covers every biome. Reuse it across the seven independent
        // rankings over the same 16 by 16 grid of possible window origins.
        let grid: Vec<_> = (0..256).map(|_| OnceLock::new()).collect();
        for (i, name) in names.iter().enumerate() {
            let ids = world.ids(&[name.to_string()]).unwrap();
            let hits = rank(&windows, &ids, |x, z| {
                let index = (x / 64 + 8) * 16 + z / 64 + 8;
                *grid[index as usize].get_or_init(|| world.tally(x, z, 64, [-64, 320]))
            });
            assert_eq!(hits.len(), 3);
            for hit in hits {
                let expected = rows.next().unwrap();
                assert_eq!(
                    format!("{seed}\t{name}\t{}\t{}\t{}", hit.x, hit.z, hit.cells),
                    expected
                );
                assert_eq!(hit.per_biome[*name], hit.cells);
                found[i] |= hit.cells > 0;
            }
        }
    }
    assert!(rows.next().is_none());
    assert!(found.into_iter().all(|present| present));
}

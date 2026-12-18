use biome::{Noise, Tree};
use engine::scout::{Windows, calcite};
use lowy::{Sampler, Version};

#[test]
fn calcite_columns_match_pieces() {
    let data = include_str!("../../../tests/fixtures/calcite/windows.tsv");
    let mut rows = data.lines().skip(1);
    let tree = Tree::for_version("1.21.4").unwrap();
    for seed in [0, 1, 2] {
        let line = rows.next().unwrap();
        let mut fields = line.split_whitespace();
        assert_eq!(fields.next().unwrap().parse::<i64>().unwrap(), seed);
        let [x, z] = std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
        let expected = std::array::from_fn(|_| fields.next().unwrap().parse::<u32>().unwrap());
        assert!(fields.next().is_none());
        assert!(expected[0] > 0 && expected[0] < expected[1] && expected[1] < 4096);
        let windows = Windows {
            center: [x + 32, z + 32],
            radius: 0,
            size: 64,
            top: 1,
        };
        let sampler = Sampler::new(seed, Version::V1_21);
        let hits = calcite::scan(&windows, &sampler, &Noise::new(seed), tree);
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!((hit.x, hit.z, hit.size), (x, z, 64));
        assert_eq!(
            [hit.columns, hit.stony_peaks, hit.coarse],
            expected,
            "{line}"
        );
    }
    assert!(rows.next().is_none());
}

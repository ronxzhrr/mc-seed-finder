use super::*;
use lowy::Version;
use std::collections::BTreeMap;

#[test]
fn cave_tally_matches_oracle() {
    let fixture = include_str!("../../../../../tests/fixtures/cave-volume/chunks.tsv");
    let mut seeds = BTreeMap::new();
    for row in fixture.lines().skip(1) {
        let mut fields = row.split_ascii_whitespace();
        let seed: i64 = fields.next().unwrap().parse().unwrap();
        let [cx, cz, air, water] =
            std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
        assert!(fields.next().is_none());
        let chunks = seeds
            .entry(seed)
            .or_insert_with(std::collections::BTreeSet::new);
        assert!(chunks.insert((cx, cz)));
        let sampler = Sampler::new(seed, Version::V1_21);
        let mut grid = AirGrid::new([cx * 16, -64, cz * 16], 16, 384);
        let counts = grid.tally(&mut sampler.terrain());
        assert_eq!(counts, (air as u32, water as u32), "{row}");
    }
    assert_eq!(seeds.len(), 3);
    assert!(seeds.values().all(|chunks| chunks.len() == 8));
}

#[test]
fn pocket_flood_fill_on_synthetic_grid() {
    let mut grid = AirGrid::new([-8, -3, 20], 6, 5);
    // Two interior pockets touch diagonally. The third runs along two edges.
    let small = [[-7, -2, 21], [-6, -2, 21]];
    let middle = [[-5, -1, 21], [-5, 0, 21], [-5, 0, 22]];
    let edge = [[-8, -3, 25], [-7, -3, 25], [-7, -2, 25], [-7, -2, 24]];
    for point in small.into_iter().chain(middle).chain(edge) {
        grid.insert(point);
    }
    for (points, blocks, min, max) in [
        (&small[..], 2, [-7, -2, 21], [-6, -2, 21]),
        (&middle[..], 3, [-5, -1, 21], [-5, 0, 22]),
        (&edge[..], 4, [-8, -3, 24], [-7, -2, 25]),
    ] {
        let pocket = grid.fill(grid.index(points[0]), &mut VecDeque::new());
        assert_eq!((pocket.blocks, pocket.min, pocket.max), (blocks, min, max));
        assert!(points.contains(&[pocket.x, pocket.y, pocket.z]));
    }
    for point in small.into_iter().chain(middle).chain(edge) {
        grid.insert(point);
    }
    let largest = grid.largest();
    assert_eq!(largest.blocks, 4);
    assert!(edge.contains(&[largest.x, largest.y, largest.z]));
    assert_eq!(grid.largest().blocks, 0);
}

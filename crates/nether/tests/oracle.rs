use nether::{COMPLEX, Nether};
use std::collections::HashMap;

#[test]
fn nether_quarts() {
    let mut worlds = HashMap::new();
    let rows = include_str!("../../../tests/fixtures/fortress/nether.tsv");
    for row in rows.lines().skip(1) {
        let f: Vec<_> = row.split('\t').collect();
        let seed = f[1].parse().unwrap();
        let nether = worlds.entry(seed).or_insert_with(|| Nether::new(seed));
        let biome = nether.biome(f[2].parse().unwrap(), f[3].parse().unwrap());
        assert_eq!(biome, f[4], "{row}");
    }
}

#[test]
fn placement_and_bastion_fallback() {
    let rows = include_str!("../../../tests/fixtures/fortress/fortress.tsv");
    for row in rows.lines().skip(1) {
        let f: Vec<_> = row.split('\t').collect();
        let seed = f[1].parse().unwrap();
        let (cx, cz) = COMPLEX.chunk_in_region(seed, f[2].parse().unwrap(), f[3].parse().unwrap());
        let origin = (f[4].parse().unwrap(), f[5].parse().unwrap());
        assert_eq!((cx * 16, cz * 16), origin, "{row}");
        assert_eq!(
            Nether::new(seed).is_fortress(cx, cz),
            f[6] == "fortress",
            "{row}"
        );
    }
}

#[test]
fn every_piece_in_generation_order() {
    let rows = include_str!("../../../tests/fixtures/fortress/pieces.tsv");
    let negative = include_str!("../../../tests/fixtures/fortress/pieces-negative.tsv");
    let mut actual = Vec::new().into_iter();
    let mut count = 0;
    for row in rows.lines().skip(1).chain(negative.lines().skip(1)) {
        let f: Vec<_> = row.split('\t').collect();
        if f[4] == "0" {
            assert_eq!(actual.len(), 0, "extra pieces before {row}");
            let seed = f[1].parse().unwrap();
            let (cx, cz) =
                COMPLEX.chunk_in_region(seed, f[2].parse().unwrap(), f[3].parse().unwrap());
            actual = nether::pieces(seed, cx, cz).into_iter();
        }
        count += 1;
        let piece = actual.next().expect("missing piece");
        let expected: Vec<i64> = f[5..].iter().map(|v| v.parse().unwrap()).collect();
        let [x, y, z] = piece.min;
        let [u, v, w] = piece.max;
        let got = [piece.kind as i64, i64::from(piece.rot), x, y, z, u, v, w];
        assert_eq!(got.as_slice(), expected, "{row}");
    }
    assert_eq!(actual.len(), 0);
    assert_eq!(count, 19362);
}

#[test]
fn bastion_variants_match_cubiomes() {
    let mut worlds = HashMap::new();
    let mut changed = [0; 2];
    let mut seen = [[false; 4]; 4];
    for row in include_str!("../../../tests/fixtures/fortress/variants.tsv")
        .lines()
        .skip(1)
    {
        let f: Vec<_> = row.split('\t').collect();
        let seed = f[0].parse().unwrap();
        let nether = worlds.entry(seed).or_insert_with(|| Nether::new(seed));
        let (cx, cz) = COMPLEX.chunk_in_region(seed, f[1].parse().unwrap(), f[2].parse().unwrap());
        assert_eq!(
            (cx * 16, cz * 16),
            (f[3].parse().unwrap(), f[4].parse().unwrap())
        );
        seen[f[5].parse::<usize>().unwrap()][f[6].parse::<usize>().unwrap()] = true;
        if f[7] != f[8] {
            changed[f[7].parse::<usize>().unwrap()] += 1;
        }
        assert_eq!(nether.is_fortress(cx, cz), f[8] == "1", "{row}");
    }
    assert_eq!(seen, [[true; 4]; 4]);
    assert_eq!(changed, [30, 22]);
}

#[test]
fn shift_every_box_after_generation() {
    for row in include_str!("../../../tests/fixtures/fortress/heights.tsv")
        .lines()
        .skip(1)
    {
        let f: Vec<_> = row.split('\t').collect();
        let seed = f[1].parse().unwrap();
        let (cx, cz) = COMPLEX.chunk_in_region(seed, f[2].parse().unwrap(), f[3].parse().unwrap());
        let shift: i64 = f[4].parse().unwrap();
        let raw = nether::pieces(seed, cx, cz);
        let placed = nether::placed_pieces(seed, cx, cz);
        assert_eq!(raw.len(), placed.len());
        for (mut expected, got) in raw.into_iter().zip(placed) {
            expected.min[1] += shift;
            expected.max[1] += shift;
            assert_eq!((got.min, got.max), (expected.min, expected.max), "{row}");
        }
    }
}

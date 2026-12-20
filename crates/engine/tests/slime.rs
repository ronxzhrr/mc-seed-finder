use engine::slime::{best_cluster, is_slime_chunk};

fn rows<const N: usize>(file: &str) -> impl Iterator<Item = [i64; N]> {
    file.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split_whitespace().map(|v| v.parse().unwrap());
            let row = std::array::from_fn(|_| fields.next().unwrap());
            assert!(fields.next().is_none());
            row
        })
}

#[test]
fn slime_chunks_match_cubiomes() {
    let mut n = 0;
    for file in [
        include_str!("../../../tests/fixtures/slime/chunks-0.tsv"),
        include_str!("../../../tests/fixtures/slime/chunks-1.tsv"),
    ] {
        for [seed, cx, cz, slime] in rows(file) {
            assert_eq!(
                is_slime_chunk(seed, cx as i32, cz as i32),
                slime == 1,
                "seed {seed}, chunk {cx},{cz}"
            );
            n += 1;
        }
    }
    assert_eq!(n, 10 * (64 * 64 + 11 * 11));
}

#[test]
fn best_cluster_matches_oracle() {
    let cases = rows(include_str!("../../../tests/fixtures/slime/best.tsv")).collect::<Vec<_>>();
    let edges = rows(include_str!("../../../tests/fixtures/slime/edges.tsv")).collect::<Vec<_>>();
    assert_eq!(cases.len(), 6);
    assert_eq!(edges.len(), 7);
    for [seed, cx, cz, radius, x, z, chunks] in cases.into_iter().chain(edges) {
        let expected = (x as i32, z as i32, chunks as u32);
        for sister in [seed, seed ^ (0x1234 << 48)] {
            assert_eq!(
                best_cluster(sister, [cx as i32, cz as i32], radius as u32),
                expected,
                "seed {sister}, center {cx},{cz}, radius {radius}"
            );
        }
    }
}

#[test]
fn cluster_at_matches_best_cluster_on_a_point() {
    // A zero radius at an eight-block grid point scores just that point.
    for (seed, x, z) in [
        (0, 0, 0),
        (1, 96, -40),
        (-7, -1024, 2048),
        (123456789, 8, 8),
    ] {
        assert_eq!(
            engine::slime::cluster_at(seed, [x, z]),
            best_cluster(seed, [x, z], 0).2
        );
    }
}

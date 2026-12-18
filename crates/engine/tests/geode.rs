use engine::geode::{Cluster, Geode, best_cluster, geodes_in_chunk};

#[test]
fn geode_positions_match_cubiomes() {
    let data = include_str!("../../../tests/fixtures/geode/positions.tsv");
    let rows = data.lines().skip(2).map(|line| {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [seed, cx, cz, x, y, z, size, cracked] = fields[..] else {
            panic!("{line}");
        };
        let key = (
            seed.parse::<i64>().unwrap(),
            cx.parse::<i32>().unwrap(),
            cz.parse::<i32>().unwrap(),
        );
        let geode = Geode {
            x: x.parse().unwrap(),
            y: y.parse().unwrap(),
            z: z.parse().unwrap(),
            size: size.parse().unwrap(),
            cracked: match cracked {
                "0" => false,
                "1" => true,
                _ => panic!("{line}"),
            },
        };
        (key, geode)
    });
    assert_eq!(rows.clone().count(), 1_347);
    for version in ["1.20", "1.21.4", "26.4"] {
        let mut positions = rows.clone().peekable();
        let mut checked = 0;
        for seed in [0, 123456789, -4172144997902289642, i64::MIN] {
            for offset in [0, 50_000] {
                for cx in offset - 32..offset + 32 {
                    for cz in -offset - 32..-offset + 32 {
                        // Only present chunks have rows. Check every gap for absence.
                        let expected = positions
                            .next_if(|(key, _)| *key == (seed, cx, cz))
                            .map(|(_, geode)| geode);
                        assert_eq!(
                            geodes_in_chunk(seed, version, cx, cz),
                            expected,
                            "{version} seed {seed} chunk {cx},{cz}"
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 32_768);
        assert_eq!(positions.next(), None);
    }
}

#[test]
fn geode_cluster_matches_oracle() {
    let rows = include_str!("../../../tests/fixtures/geode/clusters.tsv")
        .lines()
        .skip(2);
    assert_eq!(rows.clone().count(), 8);
    for line in rows {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [version, seed, cx, cz, radius, x, z, geodes, cracked] = fields[..] else {
            panic!("{line}");
        };
        let center = [cx, cz].map(|s| s.parse().unwrap());
        let expected = Cluster {
            x: x.parse().unwrap(),
            z: z.parse().unwrap(),
            geodes: geodes.parse().unwrap(),
            cracked: cracked.parse().unwrap(),
        };
        let actual = best_cluster(
            seed.parse().unwrap(),
            version,
            center,
            radius.parse().unwrap(),
        );
        assert_eq!(actual, Some(expected), "{line}");
    }
}

#[test]
fn geode_ties_prefer_lower_x_then_lower_z() {
    // The last two oracle discs straddle tile rows. For the first, the
    // smaller x wins even though the other point has a smaller z.
    for (center, radius, winner, other, count) in [
        ([-236, -252], 6, [-240, -248], [-232, -256], 13),
        ([-128, -60], 4, [-128, -64], [-128, -56], 11),
    ] {
        let score = |[x, z]: [i32; 2]| Cluster {
            x,
            z,
            geodes: count,
            cracked: count,
        };
        let distance = |[x, z]: [i32; 2]| (x - center[0]).pow(2) + (z - center[1]).pow(2);
        assert_eq!(distance(winner), distance(other));
        assert!(distance(winner) <= (radius as i32).pow(2));
        for point in [winner, other] {
            assert_eq!(best_cluster(0, "1.20", point, 0), Some(score(point)));
        }
        assert_eq!(best_cluster(0, "1.20", center, radius), Some(score(winner)));
    }
}

#[test]
fn geode_grid_includes_the_boundary_and_can_be_empty() {
    for version in spec::VERSIONS {
        assert_eq!(best_cluster(0, version, [-203, -84], 4), None);
        // Both points are five blocks away. z=-88 covers 16 geodes, z=-80 covers 14.
        let best = best_cluster(0, version, [-203, -84], 5);
        assert_eq!(
            best,
            Some(Cluster {
                x: -200,
                z: -88,
                geodes: 16,
                cracked: 16
            })
        );
        assert_eq!(best_cluster(0, version, [-200, -88], 0), best);
    }
}

#[test]
fn geode_cluster_checks_the_full_seed_and_block_range() {
    let input = include_str!("../../../tests/specs/geode-cluster.toml")
        .replace("center = [-107, 311]", "center = [0, 0]");
    let engine = engine::Engine::new(&spec::parse(&input).unwrap()).unwrap();
    // The two origin cases in clusters.tsv have the same low 48 bits, with
    // counts 16 and 18 respectively. This also exercises the inclusive minimum.
    assert_eq!(engine.locate(0).count(), 0);
    assert_eq!(engine.locate(i64::MIN).count(), 1);
    let invalid = input.replace("radius = 512", "radius = 4294967295");
    assert!(spec::parse(&invalid).is_err());
    let outside = input.replace("center = [0, 0]", "center = [2147483647, 0]");
    assert_eq!(
        spec::parse(&outside).err().as_deref(),
        Some("geode_cluster: search disc exceeds the block range")
    );
    assert!(best_cluster(0, "1.20", [i32::MAX, 0], 512).is_none());
    assert!(best_cluster(0, "1.20", [0, 0], 100_001).is_none());
}

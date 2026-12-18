// Normal 1.19.x~26.1, LowYSwampHutFinderBase 89df28b. Regenerate with
// tools/lowy-oracle/fixture-footprint.sh. No biome check in this gate.
use lowy::{Sampler, Version};
use mcrng::SWAMP_HUT;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const FIXTURE: &str = include_str!("fixtures/footprints.txt");

// @S1
#[test]
fn low_hut_truncates_toward_zero() {
    let p = Sampler::new(-143551518615525778, Version::V1_21).phase2(12008512, -681920);
    assert_eq!(p.dir, 1);
    assert_eq!(p.dimensions(), (9, 7));
    assert_eq!(p.heights.iter().sum::<i32>(), -2979);
    assert_eq!(p.avg_y, -47);
    assert_eq!(p.flooded_columns, 0);
    assert!(p.accepts(-40));
    assert!(p.accepts(-47));
    assert!(!p.accepts(-48));
}

// @S2
#[test]
fn flooded_hut_is_rejected() {
    let p = Sampler::new(0, Version::V1_21).phase2(-5119968, 29993040);
    assert_eq!(p.heights.iter().sum::<i32>(), 3969);
    assert_eq!(p.avg_y, 63);
    assert_eq!(p.flooded_columns, 63);
    assert!(!p.accepts(-40));
    assert!(!p.accepts(63));
}

// @S3
#[test]
fn every_footprint_matches_oracle() {
    let mut samplers = HashMap::new();
    let mut huts = HashSet::new();
    let (mut low, mut flooded, mut dry_high, mut partial) = (0, 0, 0, 0);
    let mut elapsed = Duration::ZERO;
    for line in FIXTURE.lines() {
        let mut fields = line.split_ascii_whitespace();
        let seed: i64 = fields.next().unwrap().parse().unwrap();
        let mut next = || fields.next().unwrap().parse::<i32>().unwrap();
        let (x, z, dir) = (next(), next(), next());
        let heights: [i32; 63] = std::array::from_fn(|_| next());
        let (wet, accepted) = (next(), next());
        assert!(fields.next().is_none());
        assert!(huts.insert((seed, x, z)));
        let (cx, cz) = SWAMP_HUT.chunk_in_region(seed, x.div_euclid(512), z.div_euclid(512));
        assert_eq!((x, z), (cx * 16, cz * 16));

        let sampler = samplers
            .entry(seed)
            .or_insert_with(|| Sampler::new(seed, Version::V1_21));
        let start = Instant::now();
        let p = sampler.phase2(x, z);
        elapsed += start.elapsed();
        let avg = heights.iter().sum::<i32>() / 63;
        assert_eq!(i32::from(p.dir), dir, "{seed} {x} {z}");
        assert_eq!(p.heights, heights, "{seed} {x} {z}");
        assert_eq!(p.avg_y, avg, "{seed} {x} {z}");
        assert_eq!(i32::from(p.flooded_columns), wet, "{seed} {x} {z}");
        assert_eq!(i32::from(p.accepts(-40)), accepted, "{seed} {x} {z}");
        assert_eq!(p.accepts(avg), wet < 63);
        assert!(!p.accepts(avg - 1));
        low += usize::from(avg <= -40);
        flooded += usize::from(wet == 63);
        dry_high += usize::from(wet == 0 && avg > -40);
        partial += usize::from((1..63).contains(&wet));
    }
    assert!(FIXTURE.len() < 2_000_000);
    assert!(samplers.len() >= 5 && huts.len() >= 300);
    assert!(low >= 30 && flooded >= 30 && dry_high >= 30 && partial > 0);
    eprintln!(
        "{} huts, {} seeds, {low} low, {flooded} flooded, {dry_high} dry above -40, \
         {partial} partially wet, {:?}/hut",
        huts.len(),
        samplers.len(),
        elapsed / huts.len() as u32
    );
}

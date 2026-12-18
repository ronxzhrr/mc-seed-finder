// LowYSwampHutFinderBase 89df28b, normal 1.19.x~26.1, max height -50,
// gcc -O3 -ffp-contract=off. Rows are stratified by rejection gate to cover
// rare survivors. Each JSON array is seed, block x/z, pass, reject code,
// four raw climate probes, then the doubles compared by phase1_check_ex
// in execution order (%.17g). Erosion prefixes come from tiered_y0 with
// n_tier truncated at each reached tier. Skipped samples have no entry.
use lowy::{Gate, Sampler, Version, phase1};
use mcrng::SWAMP_HUT;
use std::collections::{HashMap, HashSet};

const FIXTURE: &str = include_str!("fixtures/phase1.jsonl");
const VERSION: Version = Version::V1_21;

struct Row {
    seed: i64,
    x: i32,
    z: i32,
    pass: bool,
    reject: Option<Gate>,
    values: Vec<f64>,
}

fn rows() -> impl Iterator<Item = Row> {
    FIXTURE.lines().map(|line| {
        let mut fields = line
            .strip_prefix('[')
            .unwrap()
            .strip_suffix(']')
            .unwrap()
            .split(',');
        Row {
            seed: fields.next().unwrap().parse().unwrap(),
            x: fields.next().unwrap().parse().unwrap(),
            z: fields.next().unwrap().parse().unwrap(),
            pass: match fields.next().unwrap() {
                "1" => true,
                "0" => false,
                _ => panic!("invalid verdict"),
            },
            reject: gate(fields.next().unwrap()),
            values: fields.map(|field| field.parse().unwrap()).collect(),
        }
    })
}

fn gate(code: &str) -> Option<Gate> {
    match code {
        "0" => Some(Gate::Erosion),
        "1" => Some(Gate::Temperature),
        "2" => Some(Gate::Ridge),
        "4" => Some(Gate::Entrance60),
        "5" => Some(Gate::CaveAtMaxHeight),
        "6" => Some(Gate::LowerCaves),
        "7" => Some(Gate::UpperCaves),
        "8" => Some(Gate::Continentalness),
        "9" => Some(Gate::Floodedness),
        "10" => None,
        _ => panic!("unknown oracle gate"),
    }
}

// Oracle verdicts at other max heights for the same hut origins, from
// tools/lowy-oracle/fixture.sh: "seed x z reject" per line. -45 is off the
// 10-block grid, so it pins the ladder and floodedness start heights.
#[test]
fn verdicts_at_other_heights_match_oracle() {
    for (fixture, height) in [
        (include_str!("fixtures/verdicts-40.txt"), -40),
        (include_str!("fixtures/verdicts-45.txt"), -45),
    ] {
        let mut changed = 0;
        let mut passes = 0;
        for (line, row) in fixture.lines().zip(rows()) {
            let f: Vec<&str> = line.split(' ').collect();
            let (seed, x, z) = (
                f[0].parse().unwrap(),
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
            );
            assert_eq!((seed, x, z), (row.seed, row.x, row.z));
            let expected = gate(f[3]);
            let result = phase1(seed, x, z, VERSION, height);
            assert_eq!(result.reject, expected, "{height}: {seed} ({x}, {z})");
            changed += usize::from(expected != row.reject);
            passes += usize::from(result.pass);
        }
        // Each fixture must exercise the height change, not repeat the -50 verdicts.
        assert!(changed >= 90, "{height}: {changed}");
        assert!(passes >= 150, "{height}: {passes}");
    }
}

#[test]
fn distinct_hut_origins_and_gate_coverage() {
    let mut seeds = HashSet::new();
    let mut huts = HashSet::new();
    let mut gates = HashSet::new();
    let mut passes = 0;
    for row in rows() {
        let (seed, x, z) = (row.seed, row.x, row.z);
        seeds.insert(seed);
        assert!(huts.insert((seed, x, z)));
        let width = SWAMP_HUT.spacing * 16;
        let (cx, cz) = SWAMP_HUT.chunk_in_region(seed, x.div_euclid(width), z.div_euclid(width));
        assert_eq!((x, z), (cx * 16, cz * 16));
        assert_eq!(row.pass, row.reject.is_none());
        gates.insert(row.reject);
        passes += usize::from(row.pass);
    }
    assert!(FIXTURE.len() < 2_000_000);
    assert!(seeds.len() >= 5);
    assert!(huts.len() >= 5000);
    assert!(passes >= 200);
    assert_eq!(gates.len(), 10);
}

// @S1
#[test]
fn verdict_and_first_rejection_match_oracle() {
    for row in rows() {
        let (seed, x, z) = (row.seed, row.x, row.z);
        let result = phase1(seed, x, z, VERSION, -50);
        assert_eq!(
            (result.pass, result.reject),
            (row.pass, row.reject),
            "{seed} ({x}, {z})"
        );
    }
}

// @S2
#[test]
fn every_sample_matches_oracle_bits() {
    let mut samplers = HashMap::new();
    for row in rows() {
        let (seed, x, z) = (row.seed, row.x, row.z);
        let sampler = samplers
            .entry(seed)
            .or_insert_with(|| Sampler::new(seed, VERSION));
        let result = sampler.phase1(x, z, -50);
        let caves = result
            .caves
            .into_iter()
            .flat_map(|c| [c.entrance, c.cheese]);
        let mut actual = sampler
            .climate(x, z)
            .into_iter()
            .chain(result.erosion_tiers.into_iter().flatten())
            .chain(result.temperature)
            .chain(result.ridge)
            .chain(result.entrance_60)
            .chain(caves.flatten())
            .chain(result.continentalness)
            .chain(result.floodedness.into_iter().flatten());
        for (i, expected) in row.values.into_iter().enumerate() {
            assert_eq!(
                actual.next().map(f64::to_bits),
                Some(expected.to_bits()),
                "{seed} ({x}, {z}) sample {i}, expected {expected:?}"
            );
        }
        assert_eq!(actual.next(), None, "{seed} ({x}, {z}) extra sample");
    }
}

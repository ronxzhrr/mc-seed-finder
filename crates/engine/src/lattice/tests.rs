use super::{BASIS, Index, join, window_of, windows_of};
use crate::{
    huts_in,
    monument::{monument, quads_in},
    quad::{MASK, X_STEP, Z_STEP, hut_radius, move_to, quad_bases},
};
use mcrng::JavaRandom;
use spec::Area;
use std::{collections::HashMap, hint::black_box, time::Instant};

fn random_window(rng: &mut JavaRandom, radius: i32) -> [i32; 2] {
    [(); 2].map(|_| rng.next_int_bound(2 * radius + 1) - radius)
}

#[test]
fn window_of_roundtrip() {
    let mut rng = JavaRandom::new(937);
    for _ in 0..10_000 {
        let [x, z] = random_window(&mut rng, 20_000).map(i64::from);
        assert_eq!(window_of((x * X_STEP + z * Z_STEP) & MASK), [x, z]);
    }
}

#[test]
fn basis_is_reduced() {
    let [u, v] = BASIS;
    let m = 1_i128 << 48;
    for [x, z] in BASIS {
        assert_eq!((x * i128::from(X_STEP) + z * i128::from(Z_STEP)) % m, 0);
    }
    assert_eq!((u[0] * v[1] - u[1] * v[0]).abs(), m);
    let dot = |a: [i128; 2], b: [i128; 2]| a[0] * b[0] + a[1] * b[1];
    assert!(dot(u, u) <= dot(v, v));
    assert!(2 * dot(u, v).abs() <= dot(u, u));

    // For any shorter vector w = i*u + j*v, |j| = |det(u,w)| / m < 1.
    // Thus w is a multiple of u and cannot be strictly shorter unless zero.
    let l = u[0].abs().max(u[1].abs());
    assert!((u[0].abs() + u[1].abs()) * l < m);
    println!("shortest infinity norm L = {l}");
    assert_eq!(l, 12_354_965);
    assert!(l > 2 * 2 * 5_860);
}

#[test]
fn shortest_across_the_whole_torus() {
    let mut rng = JavaRandom::new(238);
    let [u, v] = BASIS;
    for _ in 0..10_000 {
        let [x, z] = random_window(&mut rng, 30_000_000);
        let d = move_to(0, -x, -z);
        let [a, b] = window_of(d);
        assert_eq!(move_to(d, a as i32, b as i32), 0);
        // Start from the known solution, independently of the solver's rounding.
        for i in -6..=6 {
            for j in -6..=6 {
                let dx = i128::from(x) + i * u[0] + j * v[0];
                let dz = i128::from(z) + i * u[1] + j * v[1];
                assert!(i128::from(a.abs().max(b.abs())) <= dx.abs().max(dz.abs()));
            }
        }
    }
}

#[test]
fn windows_match_move_to() {
    let mut rng = JavaRandom::new(912);
    for _ in 0..10_000 {
        let p = rng.next_long();
        let [x, z] = random_window(&mut rng, 20_000);
        let t = move_to(p, x, z);
        let r = i64::from(x.abs().max(z.abs()));
        let w = [x, z].map(i64::from);
        assert_eq!(windows_of(t, p, r), Some(w));
        assert_eq!(windows_of(t, p, r - 1), None);
        assert_eq!(windows_of(p, move_to(p, -x, -z), r), Some(w));
    }
    assert_eq!(
        windows_of(i64::MIN, i64::MAX, i64::MAX),
        Some(window_of(-1))
    );
}

fn square(r: i32) -> impl Iterator<Item = [i32; 2]> {
    (-r..=r).flat_map(move |x| (-r..=r).map(move |z| [x, z]))
}

#[test]
fn index_matches_brute_force() {
    let mut rng = JavaRandom::new(304);
    let mut seeds: Vec<_> = (0..200).map(|_| rng.next_long() & MASK).collect();
    seeds.push(0); // Both torus coordinates wrap here.
    let mut pool: Vec<_> = (0..2_000).map(|_| rng.next_long() & MASK).collect();
    // Independent random bases almost never hit. Plant random hits too.
    for &t in &seeds {
        let [x, z] = random_window(&mut rng, 40);
        pool.push(move_to(t, -x, -z));
    }
    pool.extend([0, 0, move_to(0, -40, 40), move_to(0, 41, 0)]);
    let index = Index::new(&pool);
    for t in seeds {
        // Invert move_to at every window, then compare by seed equality.
        let scan: HashMap<_, _> = square(40)
            .map(|[x, z]| (move_to(t, -x, -z), [x, z].map(i64::from)))
            .collect();
        let expected: Vec<_> = pool
            .iter()
            .enumerate()
            .filter_map(|(i, p)| scan.get(p).map(|&w| (i, w)))
            .collect();
        let mut actual: Vec<_> = index.near(t, 40).collect();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }
    assert_eq!(index.near(0, 0).count(), 2);
    assert_eq!(index.near(0, i64::MAX).count(), pool.len());
    assert_eq!(Index::new(&[]).near(0, 40).count(), 0);
}

#[test]
fn join_matches_brute_force() {
    let mut rng = JavaRandom::new(33);
    let mut a = Vec::new();
    let mut b = Vec::new();
    for i in 0..300 {
        let t = rng.next_long();
        let [x, z] = random_window(&mut rng, 30);
        a.push(move_to(t, -x, -z));
        let [x, z] = random_window(&mut rng, 30);
        b.push(if i % 2 == 0 {
            move_to(t, -x, -z)
        } else {
            rng.next_long() & MASK
        });
    }

    // Enumerate ALL possible seeds for each pool separately, then intersect
    // on seed equality. No lattice, relative offset or rectangle arithmetic.
    let mut left = HashMap::new();
    for (i, &p) in a.iter().enumerate() {
        for [x, z] in square(30) {
            assert!(left.insert(move_to(p, x, z), i).is_none());
        }
    }
    let mut expected = Vec::new();
    for (j, &q) in b.iter().enumerate() {
        for [x, z] in square(30) {
            let t = move_to(q, x, z);
            if let Some(&i) = left.get(&t) {
                expected.push((i, j, t));
            }
        }
    }
    assert!(expected.len() >= 150);
    expected.sort_unstable();
    let mut actual = Vec::new();
    for f in join(&a, 30, &b, 30) {
        actual.extend(f.seeds(a[f.a], 30, 30).map(|t| (f.a, f.b, t)));
    }
    actual.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn asymmetric_join_at_the_corner() {
    let p = move_to(7, -2, 2);
    let q = move_to(7, 3, -3);
    for (a, b) in [(vec![p, p], vec![q]), (vec![p], vec![q, q])] {
        let pairs = join(&a, 2, &b, 3);
        assert_eq!(pairs.len(), 2);
        for f in pairs {
            assert_eq!(f.offset, [5, -5]);
            assert_eq!(f.seeds(p, 2, 3).collect::<Vec<_>>(), [7]);
        }
        assert!(join(&a, 2, &b, 2).is_empty());
    }
}

fn huts(t: i64, x: i32, z: i32) -> Vec<[i32; 2]> {
    let min = [x * 512, z * 512];
    let area = Area {
        min,
        max: min.map(|c| c + 1023),
    };
    huts_in(t, None, area)
        .into_iter()
        .map(|[a, b]| [a - min[0], b - min[1]])
        .collect()
}

#[test]
fn real_pools_join() {
    const R: i64 = 5_860;
    let mut a = Vec::new();
    quad_bases(128.0, 0..64, |p| a.push(p));
    a.sort_unstable();
    assert_eq!(a.len(), 3);
    // Cached (seed, window) rows from quads_in(seed, 11720*512) for the
    // sorted hut bases followed by seeds 0..13. Recheck each at the origin.
    let mut b = Vec::new();
    let mut expected = Vec::new();
    let rows = include_str!("../../../../tests/fixtures/monument/windows.tsv");
    for line in rows.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let seed = fields.next().unwrap().parse().unwrap();
        let [x, z] = [(); 2].map(|_| fields.next().unwrap().parse::<i32>().unwrap());
        if let Ok(i) = a.binary_search(&seed) {
            expected.push((i, b.len(), [-x, -z].map(i64::from)));
        }
        let q = move_to(seed, -x, -z);
        assert!(
            quads_in(q, 512)
                .iter()
                .any(|quad| quad.window == [0, 0] && quad.radius <= 160.0)
        );
        b.push(q);
    }
    assert_eq!(b.len(), 292);
    assert_eq!(expected.len(), 53);
    let start = Instant::now();
    let families = join(&a, R, &b, R);
    println!(
        "{} huts x {} monuments: {} families in {:?}",
        a.len(),
        b.len(),
        families.len(),
        start.elapsed()
    );
    let mut actual: Vec<_> = families.iter().map(|f| (f.a, f.b, f.offset)).collect();
    actual.sort_unstable();
    assert_eq!(actual, expected);

    for f in families {
        let p = a[f.a];
        let q = b[f.b];
        assert!(hut_radius(p) <= 128.0);
        let origins = huts(p, 0, 0);
        assert_eq!(origins.len(), 4);
        let [dx, dz] = f.offset;
        let mut seeds = f.seeds(p, R, R);
        // Independently walk the first 100 positions of the intersection,
        // comparing all eight placements with their verified origin shapes.
        for z in (-R).max(dz - R)..(-R).max(dz - R) + 100 {
            let x = (-R).max(dx - R);
            assert!(x <= R.min(dx + R) && z <= R.min(dz + R));
            let t = seeds.next().unwrap();
            assert_eq!(t, move_to(p, x as i32, z as i32));
            assert_eq!(huts(t, x as i32, z as i32), origins);
            let [u, v] = [(x - dx) as i32, (z - dz) as i32];
            assert_eq!(t, move_to(q, u, v));
            for [i, j] in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                let [cx, cz] = monument(q, i, j);
                assert_eq!(monument(t, u + i, v + j), [cx + 512 * u, cz + 512 * v]);
            }
        }
    }
}

#[test]
#[ignore = "release timing, run with --ignored --nocapture"]
fn lattice_timings() {
    let mut rng = JavaRandom::new(1234);
    let pool: Vec<_> = (0..1_000_000).map(|_| rng.next_long() & MASK).collect();
    let start = Instant::now();
    for &p in &pool {
        black_box(window_of(p));
    }
    println!(
        "window_of: {:.2} ns/call",
        start.elapsed().as_nanos() as f64 / pool.len() as f64
    );
    let start = Instant::now();
    let index = Index::new(&pool);
    println!("build 1M: {:?}", start.elapsed());
    let queries: Vec<_> = (0..1_000_000).map(|_| rng.next_long() & MASK).collect();
    let start = Instant::now();
    let hits: usize = queries.iter().map(|&t| index.near(t, 5_860).count()).sum();
    let elapsed = start.elapsed();
    println!(
        "near 1M at R=5860: {elapsed:?}, {:.2} ns/query, {hits} hits",
        elapsed.as_nanos() as f64 / queries.len() as f64
    );
}

use engine::afk::{spawn_volume, volume_at};
use mcrng::JavaRandom;

type Hut = [[i32; 3]; 2];

// @S1
#[test]
fn flat_huts_fit_spawn_shell() {
    // The origin reaches all four boxes and is at least 64 blocks from each.
    let huts =
        [[-80, -80], [-80, 64], [64, -80], [64, 64]].map(|[x, z]| [[x, 0, z], [x + 6, 6, z + 8]]);
    assert_eq!(spawn_volume(&huts).0, 1764);
}

// @S2
#[test]
fn inner_radius_excludes_middle_hut() {
    // Reaching even one block of each end hut forces x=0 and y,z inside
    // their shared cross section (nearest faces at x=±128). Every middle
    // block is then at most sqrt(3² + 6² + 8²) < 24 away. Missing either
    // end also caps the score at 3*441. (32,0,0) reaches the middle and
    // both positive-x huts in full, attaining that bound.
    let huts = [-134, -3, 61, 128].map(|x| [[x, -3, -4], [x + 6, 3, 4]]);
    assert_eq!(spawn_volume(&huts).0, 1323);

    // With single-block ends only the origin reaches both. It loses the
    // blocks at distance 23 and 24. Dropping one end caps the score at five, and
    // (32,0,0) gets all five. Ignoring the inner radius would give six.
    let boxes = [
        [[-128, 0, 0]; 2],
        [[128, 0, 0]; 2],
        [[0, 0, 23], [0, 0, 24]],
        [[0, 0, -24], [0, 0, -23]],
    ];
    assert_eq!(spawn_volume(&boxes).0, 5);
}

#[test]
fn shell_boundaries_match_java() {
    // Only the origin reaches both ends (d = 128 counts), but it loses both
    // blocks at d = 24 (Java needs d² > 576). One end plus both middle
    // blocks gives 3 elsewhere; counting d = 24 would give 4 at the origin.
    let boxes = [[-128, 0, 0], [128, 0, 0], [0, 24, 0], [0, 0, -24]].map(|p| [p, p]);
    let best = spawn_volume(&boxes);
    assert_eq!(best.0, 3);
    assert_eq!(best, exhaustive(&boxes));
    // d² = 577 just outside the inner shell counts.
    let boxes = [[-128, 0, 0], [128, 0, 0], [0, 1, 24], [0, 0, -24]].map(|p| [p, p]);
    assert_eq!(spawn_volume(&boxes), exhaustive(&boxes));
}

#[test]
fn partial_coverage_breaks_ties_by_player_position() {
    // At most four of the six end blocks fit in a 256-block diameter.
    // Four require exactly that diameter, hence y=z=0. The leftmost
    // possible center is x=-1, which also covers both interior blocks.
    let boxes =
        [(-129, -127), (127, 129), (-40, -40), (40, 40)].map(|(a, b)| [[a, 0, 0], [b, 0, 0]]);
    assert_eq!(spawn_volume(&boxes), (6, [-1, 0, 0]));
}

// Scores every player position within 128 of some block. Per (y, x) row a
// Z difference array adds each block's outer interval (576 < d² <= 128²
// needs |dz| <= isqrt(128² - dxy) and not |dz| <= isqrt(576 - dxy)).
// Scanning y, x, z ascending with a strict > keeps the lowest tie.
fn exhaustive(boxes: &[Hut; 4]) -> (u32, [i32; 3]) {
    let mut blocks = Vec::new();
    for &[[x0, y0, z0], [x1, y1, z1]] in boxes {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    blocks.push([x, y, z]);
                }
            }
        }
    }
    let lo = [0, 1, 2].map(|i| blocks.iter().map(|b| b[i]).min().unwrap() - 128);
    let hi = [0, 1, 2].map(|i| blocks.iter().map(|b| b[i]).max().unwrap() + 128);
    let len = (hi[2] - lo[2] + 2) as usize;
    let mut best = (0, [0; 3]);
    let mut diff = vec![0i32; len];
    for py in lo[1]..=hi[1] {
        for px in lo[0]..=hi[0] {
            diff.fill(0);
            let mut span = |z: i32, r: i32, v: i32| {
                diff[(z - r - lo[2]) as usize] += v;
                diff[(z + r + 1 - lo[2]) as usize] -= v;
            };
            for &[x, y, z] in &blocks {
                let dxy = (x - px).pow(2) + (y - py).pow(2);
                if dxy > 128 * 128 {
                    continue;
                }
                span(z, ((128 * 128 - dxy) as u32).isqrt() as i32, 1);
                if dxy <= 576 {
                    span(z, ((576 - dxy) as u32).isqrt() as i32, -1);
                }
            }
            let mut count = 0;
            for (i, d) in diff[..len - 1].iter().enumerate() {
                count += d;
                if count as u32 > best.0 {
                    best = (count as u32, [px, py, lo[2] + i as i32]);
                }
            }
        }
    }
    best
}

// @S3
#[test]
#[cfg_attr(debug_assertions, ignore = "exhaustive AFK search, run in release")]
fn spawn_volume_matches_exhaustive() {
    let mut random = JavaRandom::new(718);
    for _ in 0..200 {
        let boxes = std::array::from_fn(|_| {
            let lo = [(); 3].map(|_| random.next_int_bound(62) - 32);
            let hi = lo.map(|v| v + random.next_int_bound(3));
            [lo, hi]
        });
        assert_eq!(spawn_volume(&boxes), exhaustive(&boxes), "{boxes:?}");
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "exhaustive AFK search, run in release")]
fn spawn_volume_matches_exhaustive_when_spread() {
    // Huts up to 300 blocks apart: no position covers them all, so the
    // optimum is partial and the inner shell cuts into it.
    let mut random = JavaRandom::new(20261216);
    let mut partial = 0;
    for _ in 0..40 {
        let boxes: [Hut; 4] = std::array::from_fn(|_| {
            let lo = [(); 3].map(|_| random.next_int_bound(300) - 150);
            let hi = lo.map(|v| v + random.next_int_bound(3));
            [lo, hi]
        });
        let total: u32 = boxes
            .iter()
            .map(|[a, b]| (0..3).map(|i| (b[i] - a[i] + 1) as u32).product::<u32>())
            .sum();
        let expected = exhaustive(&boxes);
        partial += usize::from(expected.0 < total);
        assert_eq!(spawn_volume(&boxes), expected, "{boxes:?}");
    }
    assert!(partial >= 10, "only {partial} partial optima");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "exhaustive AFK search, run in release")]
fn real_quad_boxes_match_exhaustive() {
    // Hut boxes of seed 1407375204674607 from lowy phase 2 (lowy quad_volume test).
    let boxes = [
        [[368, 71, 336], [376, 77, 342]],
        [[368, 63, 512], [374, 69, 520]],
        [[512, 63, 528], [518, 69, 536]],
        [[576, 63, 368], [584, 69, 374]],
    ];
    assert_eq!(spawn_volume(&boxes), (1323, [439, 47, 438]));
    assert_eq!(exhaustive(&boxes), (1323, [439, 47, 438]));
}

#[test]
fn volume_at_scores_a_fixed_column() {
    let boxes = [
        [[368, 71, 336], [376, 77, 342]],
        [[368, 63, 512], [374, 69, 520]],
        [[512, 63, 528], [518, 69, 536]],
        [[576, 63, 368], [584, 69, 374]],
    ];
    // The optimum's own column reaches the optimum at some height.
    assert_eq!(volume_at(&boxes, [439, 438]), (1323, [439, 47, 438]));
    assert_eq!(volume_at(&boxes, [439 + 400, 438]).0, 0);
}

//! Exact spawn-shell coverage for inclusive hut boxes.

type Point = [i32; 3];
type Bounds = [Point; 2];

const INNER2: u32 = 24 * 24;
const RADIUS: i32 = 128;
const OUTER2: u32 = (RADIUS * RADIUS) as u32;

/// Maximum number of hut blocks more than 24 and at most 128 blocks from the
/// player's feet (Java `NaturalSpawner` rejects d² <= 576, despawns past 128),
/// and the winning [x, y, z] block, breaking ties by lowest (y, x, z).
/// The player and spawn positions both add (0.5, 0, 0.5), so offsets cancel.
pub fn spawn_volume(boxes: &[[[i32; 3]; 2]; 4]) -> (u32, [i32; 3]) {
    subset_volume(boxes)
}

pub fn subset_volume(boxes: &[Bounds]) -> (u32, Point) {
    debug_assert!((2..=4).contains(&boxes.len()));
    // Outside this cell every block is farther than 128 on at least one axis.
    let mut lo = boxes[0][0];
    let mut hi = boxes[0][1];
    for [a, b] in boxes {
        for i in 0..3 {
            lo[i] = lo[i].min(a[i]);
            hi[i] = hi[i].max(b[i]);
        }
    }
    let center = [0, 1, 2].map(|i| lo[i].midpoint(hi[i]));
    let mut best = (upper_bound(boxes, [center, center]), center);
    let lo = lo.map(|v| v.saturating_sub(RADIUS));
    let hi = hi.map(|v| v.saturating_add(RADIUS));
    search(boxes, [lo, hi], &mut best);
    best
}

/// Like [`subset_volume`] for a player fixed at block column (`x`, `z`): only the height is searched.
/// A score of 0 reports the middle of the height range.
pub fn volume_at(boxes: &[Bounds], [x, z]: [i32; 2]) -> (u32, Point) {
    debug_assert!((2..=4).contains(&boxes.len()));
    let lo = boxes.iter().map(|b| b[0][1]).min().unwrap();
    let hi = boxes.iter().map(|b| b[1][1]).max().unwrap();
    let mut best = (0, [x, lo.midpoint(hi), z]);
    for y in lo.saturating_sub(RADIUS)..=hi.saturating_add(RADIUS) {
        let score = upper_bound(boxes, [[x, y, z]; 2]);
        if score > best.0 {
            best = (score, [x, y, z]);
        }
    }
    best
}

fn tie_key([x, y, z]: Point) -> Point {
    [y, x, z]
}

fn search(boxes: &[Bounds], [lo, hi]: Bounds, best: &mut (u32, Point)) {
    let bound = upper_bound(boxes, [lo, hi]);
    // lo is the earliest tie in this cell, even when splitting X or Z first.
    if bound < best.0 || (bound == best.0 && tie_key(lo) >= tie_key(best.1)) {
        return;
    }
    if lo == hi {
        *best = (bound, lo);
        return;
    }

    // Bisect the longest side into disjoint integer intervals.
    let axis = (0..3).max_by_key(|&i| lo[i].abs_diff(hi[i])).unwrap();
    let mut left_hi = hi;
    let mut right_lo = lo;
    // Round down also for adjacent negative coordinates.
    left_hi[axis] = lo[axis] + (lo[axis].abs_diff(hi[axis]) / 2) as i32;
    right_lo[axis] = left_hi[axis] + 1;
    search(boxes, [lo, left_hi], best);
    search(boxes, [right_lo, hi], best);
}

// Minimum and maximum squared separation of two intervals. Capping distances
// beyond the shell preserves both comparisons even across the i32 extremes.
fn separation(a: i32, b: i32, c: i32, d: i32) -> (u32, u32) {
    let near = if b < c {
        b.abs_diff(c)
    } else if d < a {
        d.abs_diff(a)
    } else {
        0
    };
    let far = a.abs_diff(d).max(b.abs_diff(c));
    let square = |v: u32| v.min(RADIUS as u32 + 1).pow(2);
    (square(near), square(far))
}

// A block can count only if its nearest player is within 128 and its farthest
// is at least 24 away. Different blocks may require different players, so
// this is an upper bound. At a singleton cell both tests use the same player
// for every block, giving the exact score.
fn upper_bound(boxes: &[Bounds], [lo, hi]: Bounds) -> u32 {
    let mut count = 0;
    for &[a, b] in boxes {
        let mut near = 0;
        let mut far = 0;
        for i in 0..3 {
            let (min, max) = separation(a[i], b[i], lo[i], hi[i]);
            near += min;
            far += max;
        }
        if near > OUTER2 || far <= INNER2 {
            continue;
        }
        if near > INNER2 && far <= OUTER2 {
            count += (0..3).map(|i| a[i].abs_diff(b[i]) + 1).product::<u32>();
            continue;
        }

        // For partial huts, count a whole Z interval at a time.
        let overlap = |start: i32, end: i32| {
            let first = start.max(a[2]);
            let last = end.min(b[2]);
            if first > last {
                0
            } else {
                first.abs_diff(last) + 1
            }
        };
        for x in a[0]..=b[0] {
            let (nx, fx) = separation(x, x, lo[0], hi[0]);
            for y in a[1]..=b[1] {
                let (ny, fy) = separation(y, y, lo[1], hi[1]);
                // Union of outer intervals over player Z, then subtract the
                // intersection of strict inner intervals (d² <= 24² - 1).
                if nx + ny <= OUTER2 {
                    let r = (OUTER2 - nx - ny).isqrt() as i32;
                    count += overlap(lo[2].saturating_sub(r), hi[2].saturating_add(r));
                }
                if fx + fy <= INNER2 {
                    let r = (INNER2 - fx - fy).isqrt() as i32;
                    count -= overlap(hi[2].saturating_sub(r), lo[2].saturating_add(r));
                }
            }
        }
    }
    count
}

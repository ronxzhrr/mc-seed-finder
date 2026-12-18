//! Smallest enclosing circle of all structure members, in the horizontal plane.

pub(super) type Point = [f64; 2];

fn distance([x, z]: Point, [u, v]: Point) -> f64 {
    (x - u).hypot(z - v)
}

fn diameter([x, z]: Point, [u, v]: Point) -> Point {
    [x.midpoint(u), z.midpoint(v)]
}

fn circumcenter([x, z]: Point, b: Point, c: Point) -> Point {
    let [bx, bz] = [b[0] - x, b[1] - z];
    let [cx, cz] = [c[0] - x, c[1] - z];
    let det = 2.0 * (bx * cz - bz * cx);
    let bb = bx * bx + bz * bz;
    let cc = cx * cx + cz * cz;
    [x + (bb * cz - cc * bz) / det, z + (bx * cc - cx * bb) / det]
}

fn outside(point: Point, center: Point, radius: f64) -> bool {
    distance(point, center) > radius * (1.0 + 1e-9)
}

pub(super) fn radius(points: &mut Vec<Point>) -> Option<f64> {
    points.sort_unstable_by(super::compare);
    points.dedup();
    let mut center = *points.first()?;
    let mut r = 0.0;
    // An outside point must be on the new boundary. Re-scan the prefix
    // with that point fixed, then with two fixed. Three determine the circle.
    for (i, &a) in points.iter().enumerate().skip(1) {
        if !outside(a, center, r) {
            continue;
        }
        center = a;
        r = 0.0;
        for (j, &b) in points[..i].iter().enumerate() {
            if !outside(b, center, r) {
                continue;
            }
            center = diameter(a, b);
            r = distance(a, center);
            for &c in &points[..j] {
                if outside(c, center, r) {
                    center = circumcenter(a, b, c);
                    r = distance(a, center);
                }
            }
        }
    }
    Some(r)
}

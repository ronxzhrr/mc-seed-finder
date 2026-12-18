type Point = [i32; 2];

pub(super) struct Circle {
    pub center: [f64; 2],
    pub radius: f64,
    /// Nearest first; only the first `count` are the chosen subset.
    pub points: [Point; 4],
}

// A minimum circle is supported by a diameter or three boundary points.
// At each candidate center the nearest 'count' points give the best subset.
// Needs count <= points.len() <= 4. No heap use: this runs per window per seed.
pub(super) fn smallest_circle(points: &[Point], count: usize) -> Circle {
    let mut best = Circle {
        center: [0.0; 2],
        radius: f64::INFINITY,
        points: [[0; 2]; 4],
    };
    let mut consider = |center: [f64; 2]| {
        let mut buf = [(0.0, [0; 2]); 4];
        let ranked = &mut buf[..points.len()];
        for (slot, &point) in ranked.iter_mut().zip(points) {
            let dx = f64::from(point[0]) - center[0];
            let dz = f64::from(point[1]) - center[1];
            *slot = (dx * dx + dz * dz, point);
        }
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
        let radius = ranked[count - 1].0.sqrt();
        if radius < best.radius {
            best = Circle {
                center,
                radius,
                points: buf.map(|(_, point)| point),
            };
        }
    };

    for (i, a) in points.iter().enumerate() {
        let [x, z] = a.map(f64::from);
        for (j, b) in points.iter().enumerate().skip(i + 1) {
            let bx = f64::from(b[0]) - x;
            let bz = f64::from(b[1]) - z;
            consider([x + bx / 2.0, z + bz / 2.0]);

            for c in &points[j + 1..] {
                // Solve the perpendicular bisectors relative to a.
                let cx = f64::from(c[0]) - x;
                let cz = f64::from(c[1]) - z;
                let det = 2.0 * (bx * cz - bz * cx);
                if det != 0.0 {
                    let b2 = bx * bx + bz * bz;
                    let c2 = cx * cx + cz * cz;
                    consider([x + (b2 * cz - c2 * bz) / det, z + (bx * c2 - cx * b2) / det]);
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_subset_and_circumcenter() {
        let points = [[0, 0], [6, 0], [3, 4], [100, 100]];
        let pair = smallest_circle(&points, 2);
        assert_eq!(pair.radius, 2.5);
        let triple = smallest_circle(&points, 3);
        assert_eq!(triple.center, [3.0, 0.875]);
        assert_eq!(triple.radius, 3.125);
    }

    #[test]
    fn fewer_than_four_points() {
        let pair = smallest_circle(&[[0, 0], [6, 8]], 2);
        assert_eq!((pair.center, pair.radius), ([3.0, 4.0], 5.0));
        let triple = smallest_circle(&[[0, 0], [6, 0], [3, 4]], 3);
        assert_eq!((triple.center, triple.radius), ([3.0, 0.875], 3.125));
    }

    #[test]
    fn collinear_points() {
        let circle = smallest_circle(&[[-5, 0], [-1, 0], [0, 0], [5, 0]], 4);
        assert_eq!(circle.center, [0.0, 0.0]);
        assert_eq!(circle.radius, 5.0);
    }
}

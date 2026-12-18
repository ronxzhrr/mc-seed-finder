//! Region windows for 48-bit RandomSpread structure seeds.
//!
//! Two windows for the same difference differ by a lattice vector. The shortest
//! nonzero vector has infinity norm 12,354,965. Thus 2R < 12,354,965 guarantees
//! uniqueness. For R = 5,860 the margin is 12,343,245 windows, or 12,331,525
//! for a join with R1 + R2 = 11,720. Radii here count regions, not blocks.

use crate::quad::{MASK, X_STEP, Z_STEP};

const MODULUS: i128 = 1 << 48;

// Newton lifting from one correct bit. Each step squares the error.
const INVERSE: i128 = {
    let mut inv = 1;
    let mut bits = 1;
    while bits < 48 {
        let factor = (2 - Z_STEP as i128 * inv).rem_euclid(MODULUS);
        inv = (inv * factor).rem_euclid(MODULUS);
        bits *= 2;
    }
    inv
};

type Vector = [i128; 2];

const fn dot(a: Vector, b: Vector) -> i128 {
    a[0] * b[0] + a[1] * b[1]
}

// Gauss reduction preserves the lattice. Keep the determinant positive so
// dividing by it in the coordinate transform is just a shift.
const BASIS: [Vector; 2] = {
    let mut u = [1, (-(X_STEP as i128) * INVERSE).rem_euclid(MODULUS)];
    let mut v = [0, MODULUS];
    loop {
        if dot(v, v) < dot(u, u) {
            (u, v) = (v, [-u[0], -u[1]]);
        }
        let norm = dot(u, u);
        let k = (dot(u, v) + norm / 2).div_euclid(norm);
        if k == 0 {
            break [u, v];
        }
        v = [v[0] - k * u[0], v[1] - k * u[1]];
    }
};

const U: Vector = BASIS[0];
const V: Vector = BASIS[1];

// Apply the inverse basis to the solution (0, d/B), keeping the fractional
// coefficients scaled by 2^48. Only the low 48 product bits matter.
fn coordinates(d: i64) -> [i64; 2] {
    const C: [i64; 2] = [(-V[0] * INVERSE) as i64, (U[0] * INVERSE) as i64];
    C.map(|c| c.wrapping_mul(d) & MASK)
}

fn norm([x, z]: [i64; 2]) -> i64 {
    x.abs().max(z.abs())
}

/// A minimum-infinity-norm solution of x * X_STEP + z * Z_STEP = d mod 2^48.
/// Ties are resolved deterministically. The upper 16 bits of d are ignored.
pub fn window_of(d: i64) -> [i64; 2] {
    let [s, t] = coordinates(d).map(|c| {
        let half = MODULUS / 2;
        (i128::from(c) + half).rem_euclid(MODULUS) - half
    });
    let origin = [0, 1].map(|i| ((s * U[i] + t * V[i]) >> 48) as i64);

    // Rounding gives norm <= max_i (|U_i| + |V_i|)/2. For any point at
    // least as close, each inverse-basis coefficient has magnitude < 3/2
    // by the row sums below. Relative to the rounded coefficients in
    // [-1/2, 1/2), only shifts -1, 0, 1 are possible on either axis.
    const _: () = {
        let width = U[0].abs() + V[0].abs();
        let height = U[1].abs() + V[1].abs();
        let diameter = if width > height { width } else { height };
        assert!(diameter * (V[0].abs() + V[1].abs()) < 3 * MODULUS);
        assert!(diameter * (U[0].abs() + U[1].abs()) < 3 * MODULUS);
    };
    let mut best = origin;
    for i in -1..=1 {
        for j in -1..=1 {
            let candidate = [0, 1].map(|k| origin[k] + (i * U[k] + j * V[k]) as i64);
            if norm(candidate) < norm(best) {
                best = candidate;
            }
        }
    }
    best
}

/// The closest window where seed `t` has base `p`, within the inclusive square.
pub fn windows_of(t: i64, p: i64, radius: i64) -> Option<[i64; 2]> {
    let w = window_of(p.wrapping_sub(t));
    (norm(w) <= radius).then_some(w)
}

/// Uniform grid on the reduced basis's fundamental parallelogram. About one
/// entry per cell on average, with a single flat allocation for all entries.
pub struct Index {
    side: usize,
    starts: Vec<usize>,
    entries: Vec<(usize, i64)>,
}

impl Index {
    /// Build in linear time and space. Duplicate bases retain separate indices.
    pub fn new(bases: &[i64]) -> Self {
        let side = bases.len().isqrt().max(1);
        let cell = |p| {
            let [i, j] = coordinates(p).map(|c| ((i128::from(c) * side as i128) >> 48) as usize);
            i * side + j
        };
        let mut starts = vec![0; side * side + 1];
        for &p in bases {
            starts[cell(p)] += 1;
        }
        // Prefix sums give exclusive ends. Fill each cell backwards so
        // its cursor becomes the start and the sentinel stays at len.
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut entries = vec![(0, 0); bases.len()];
        for (i, &p) in bases.iter().enumerate().rev() {
            let cursor = &mut starts[cell(p)];
            *cursor -= 1;
            entries[*cursor] = (i, p);
        }
        Self {
            side,
            starts,
            entries,
        }
    }

    // Project the query square onto each inverse-basis row. Round both
    // endpoints down to cells, wrapping once at most to avoid duplicates.
    fn candidates(&self, t: i64, radius: i64) -> impl Iterator<Item = (usize, i64)> + '_ {
        let side = self.side;
        let cells = move |center: i64, row: Vector| {
            let span = (i128::from(radius) * (row[0].abs() + row[1].abs())).clamp(0, MODULUS);
            let bucket = |c: i128| (c * side as i128) >> 48;
            let lo = bucket(i128::from(center) - span);
            let hi = bucket(i128::from(center) + span);
            let count = side.min((hi - lo + 1) as usize);
            let first = lo.rem_euclid(side as i128) as usize;
            (first..first + count).map(move |i| i % side)
        };
        let [s, t] = coordinates(t);
        cells(s, V).flat_map(move |i| {
            cells(t, U).flat_map(move |j| {
                let k = i * side + j;
                self.entries[self.starts[k]..self.starts[k + 1]]
                    .iter()
                    .copied()
            })
        })
    }

    /// Each matching input index and its closest window, once. Expected
    /// O(1 + hits) for uniformly distributed bases.
    pub fn near(&self, t: i64, radius: i64) -> impl Iterator<Item = (usize, [i64; 2])> + '_ {
        self.candidates(t, radius)
            .filter_map(move |(i, p)| windows_of(t, p, radius).map(|w| (i, w)))
    }
}

/// One pair of input indices and the displacement of the first window
/// relative to the second, i.e. w1 - w2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Family {
    pub a: usize,
    pub b: usize,
    pub offset: [i64; 2],
}

impl Family {
    /// Inclusive bounds on the first window, in the order used by `seeds`.
    pub fn bounds(&self, ra: i64, rb: i64) -> [std::ops::RangeInclusive<i64>; 2] {
        self.offset.map(|d| {
            let lo = ra.saturating_neg().max(d.saturating_sub(rb));
            let hi = ra.min(d.saturating_add(rb));
            lo..=hi
        })
    }

    /// Area of the intersection without iterating over either axis.
    pub fn seed_count(&self, ra: i64, rb: i64) -> u128 {
        self.bounds(ra, rb)
            .into_iter()
            .map(|axis| {
                if axis.is_empty() {
                    0
                } else {
                    u128::from(axis.start().abs_diff(*axis.end())) + 1
                }
            })
            .product()
    }

    /// Translate `a_base` for the intersection of the two inclusive squares,
    /// in increasing x then z order. Pass the same radii used for [`join`].
    pub fn seeds(&self, a_base: i64, ra: i64, rb: i64) -> impl Iterator<Item = i64> + use<> {
        let [xs, zs] = self.bounds(ra, rb);
        xs.flat_map(move |x| {
            let base = a_base.wrapping_sub(x.wrapping_mul(X_STEP));
            zs.clone()
                .map(move |z| base.wrapping_sub(z.wrapping_mul(Z_STEP)) & MASK)
        })
    }
}

/// One family per pair whose closest displacement fits the sum of the radii.
/// Below the uniqueness limit this covers every common seed. At larger radii
/// a pair can have other displacements, and only the shortest is returned.
pub fn join(a: &[i64], ra: i64, b: &[i64], rb: i64) -> Vec<Family> {
    let mut families = Vec::new();
    try_join(a, ra, b, rb, |family| {
        families.push(family);
        Ok::<_, std::convert::Infallible>(())
    })
    .unwrap();
    families
}

/// Stream the same families in the same order as [`join`], stopping on error.
pub fn try_join<E>(
    a: &[i64],
    ra: i64,
    b: &[i64],
    rb: i64,
    mut emit: impl FnMut(Family) -> Result<(), E>,
) -> Result<(), E> {
    if ra < 0 || rb < 0 || a.is_empty() || b.is_empty() {
        return Ok(());
    }
    let radius = ra.saturating_add(rb);
    let drive_a = a.len() <= b.len();
    let (small, large) = if drive_a { (a, b) } else { (b, a) };
    let index = Index::new(large);
    for (i, &p) in small.iter().enumerate() {
        for (j, _) in index.candidates(p, radius) {
            let (ai, bi) = if drive_a { (i, j) } else { (j, i) };
            if let Some(offset) = windows_of(b[bi], a[ai], radius) {
                emit(Family {
                    a: ai,
                    b: bi,
                    offset,
                })?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

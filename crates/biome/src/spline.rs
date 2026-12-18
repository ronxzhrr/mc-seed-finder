// Ported from cubiomes c46948910d biomenoise.c and biomenoise.h, MIT, Copyright (c) 2020 Cubitect.

use crate::noise::lerp;
use std::sync::LazyLock;

// All seeds and all six trees use the same terrain offset spline.
pub(crate) static OFFSET: LazyLock<Spline> = LazyLock::new(|| {
    let coast = land(-0.15, 0.0, 0.0, 0.1, 0.0, -0.03, false);
    Spline::new(
        Axis::Continentalness,
        vec![
            knot(-1.10, Fixed(0.044)),
            knot(-1.02, Fixed(-0.2222)),
            knot(-0.51, Fixed(-0.2222)),
            knot(-0.44, Fixed(-0.12)),
            knot(-0.18, Fixed(-0.12)),
            knot(-0.16, coast.clone()),
            knot(-0.15, coast),
            knot(-0.10, land(-0.10, 0.03, 0.1, 0.1, 0.01, -0.03, false)),
            knot(0.25, land(-0.10, 0.03, 0.1, 0.7, 0.01, -0.03, true)),
            knot(1.00, land(-0.05, 0.03, 0.1, 1.0, 0.01, 0.01, true)),
        ],
    )
});

#[derive(Clone, Copy)]
enum Axis {
    Continentalness,
    Erosion,
    Ridges,
}

#[derive(Clone)]
pub(crate) struct Spline {
    axis: Axis,
    knots: Vec<Knot>,
}

#[derive(Clone)]
enum Value {
    Fixed(f32),
    Curve(Spline),
}
use Value::{Curve, Fixed};

#[derive(Clone)]
struct Knot {
    location: f32,
    value: Value,
    derivative: f32,
}

fn knot(location: f32, value: Value) -> Knot {
    Knot {
        location,
        value,
        derivative: 0.0,
    }
}

fn point(location: f32, value: f32, derivative: f32) -> Knot {
    Knot {
        location,
        value: Fixed(value),
        derivative,
    }
}

impl Knot {
    fn sample(&self, inputs: &[f32; 3]) -> f32 {
        match &self.value {
            Fixed(value) => *value,
            Curve(spline) => spline.sample(inputs),
        }
    }
}

impl Spline {
    fn new(axis: Axis, knots: Vec<Knot>) -> Self {
        Self { axis, knots }
    }

    pub(crate) fn sample(&self, inputs: &[f32; 3]) -> f32 {
        let x = inputs[self.axis as usize];
        let i = self.knots.partition_point(|p| p.location < x);
        if i == 0 || i == self.knots.len() {
            let edge = &self.knots[i.saturating_sub(1)];
            return edge.sample(inputs) + edge.derivative * (x - edge.location);
        }
        let a = &self.knots[i - 1];
        let b = &self.knots[i];
        let width = b.location - a.location;
        let t = (x - a.location) / width;
        let from = a.sample(inputs);
        let to = b.sample(inputs);
        let p = a.derivative * width - (to - from);
        let q = -b.derivative * width + (to - from);
        // rng.h's lerp takes doubles. The weight t*(1-t) is still a C float.
        (lerp(t as f64, from as f64, to as f64)
            + (t * (1.0 - t)) as f64 * lerp(t as f64, p as f64, q as f64)) as f32
    }
}

fn offset(weirdness: f32, continentalness: f32) -> f32 {
    let scale = 1.0 - (1.0 - continentalness) * 0.5;
    let bias = 0.5 * (1.0 - continentalness);
    let value = (weirdness + 1.17) * 0.46082947 * scale - bias;
    value.max(if weirdness < -0.7 { -0.2222 } else { 0.0 })
}

// createSpline_38219
fn ridge(f: f32, plateau: bool) -> Value {
    let low = offset(-1.0, f);
    let high = offset(1.0, f);
    let scale = 1.0 - (1.0 - f) * 0.5;
    let pivot = (0.5 * (1.0 - f)) / (0.46082947 * scale) - 1.17;
    let knots = if -0.65 < pivot && pivot < 1.0 {
        let left = offset(-0.75, f);
        let middle = offset(pivot, f);
        let slope = (high - middle) / (1.0 - pivot);
        vec![
            point(-1.0, low, (left - low) * 4.0),
            point(-0.75, left, 0.0),
            point(-0.65, offset(-0.65, f), 0.0),
            point(pivot - 0.01, middle, 0.0),
            point(pivot, middle, slope),
            point(1.0, high, slope),
        ]
    } else {
        let slope = (high - low) * 0.5;
        if plateau {
            vec![
                point(-1.0, low.max(0.2), 0.0),
                point(0.0, lerp(0.5, low as f64, high as f64) as f32, slope),
                point(1.0, high, slope),
            ]
        } else {
            vec![point(-1.0, low, slope), point(1.0, high, slope)]
        }
    };
    Curve(Spline::new(Axis::Ridges, knots))
}

fn flat(f: f32, g: f32, h: f32, i: f32, j: f32, min_slope: f32) -> Value {
    let left = (0.5 * (g - f)).max(min_slope);
    let middle = 5.0 * (h - g);
    Curve(Spline::new(
        Axis::Ridges,
        vec![
            point(-1.0, f, left),
            point(-0.4, g, left.min(middle)),
            point(0.0, h, middle),
            point(0.4, i, 2.0 * (i - h)),
            point(1.0, j, 0.7 * (j - i)),
        ],
    ))
}

fn land(f: f32, g: f32, h: f32, i: f32, j: f32, k: f32, plateau: bool) -> Value {
    let half = 0.5 * i;
    let base = flat(f, j, j, g, h, 0.5);
    let mut knots = vec![
        knot(
            -0.85,
            ridge(lerp(i as f64, 0.6_f32 as f64, 1.5) as f32, plateau),
        ),
        knot(
            -0.7,
            ridge(lerp(i as f64, 0.6_f32 as f64, 1.0) as f32, plateau),
        ),
        knot(-0.4, ridge(i, plateau)),
        knot(-0.35, flat(f - 0.15, half, half, half, i * 0.6, 0.5)),
        knot(-0.1, flat(f, j * i, g * i, half, i * 0.6, 0.5)),
        knot(0.2, base.clone()),
    ];
    if plateau {
        let shelf = Curve(Spline::new(
            Axis::Ridges,
            vec![
                knot(-1.0, Fixed(f)),
                knot(-0.4, base.clone()),
                knot(0.0, Fixed(h + 0.07)),
            ],
        ));
        knots.extend([
            knot(0.4, base.clone()),
            knot(0.45, shelf.clone()),
            knot(0.55, shelf),
            knot(0.58, base),
        ]);
    }
    knots.push(knot(0.7, flat(-0.02, k, k, g, h, 0.0)));
    Curve(Spline::new(Axis::Erosion, knots))
}

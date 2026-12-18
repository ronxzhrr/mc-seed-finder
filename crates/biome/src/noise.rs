// Ported from cubiomes c46948910d noise.c, noise.h and rng.h, MIT, Copyright (c) 2020 Cubitect.

use mcrng::Xoroshiro;
pub(crate) use mcrng::noise::lerp;
use mcrng::noise::{CoordWrap, DoublePerlin as CoreDoublePerlin, NoiseMode, Octave, OctaveScale};

pub struct Perlin(Octave);

impl Perlin {
    /// Shuffle with the caller's bounded RNG so legacy and modern octaves share the sampler.
    pub fn from_random(
        offset: [f64; 3],
        amplitude: f64,
        lacunarity: f64,
        next_int: impl FnMut(u32) -> u32,
    ) -> Self {
        Self(Octave::from_random(
            offset, lacunarity, amplitude, 1.0, next_int,
        ))
    }

    pub fn octave(&self, x: f64, y: f64, z: f64) -> f64 {
        self.0
            .sample(x, y, z, CoordWrap::None, OctaveScale::PreMultiplied)
    }
}

pub(crate) struct DoublePerlin(CoreDoublePerlin);

impl DoublePerlin {
    pub(crate) fn new(mut rng: Xoroshiro, first: i32, amplitudes: &[f64]) -> Self {
        Self(CoreDoublePerlin::new(
            first,
            amplitudes,
            NoiseMode::CUBIOMES,
            || {
                let lo = rng.next_long();
                let hi = rng.next_long();
                move |(x, y)| Xoroshiro {
                    lo: lo ^ x,
                    hi: hi ^ y,
                }
            },
        ))
    }

    pub(crate) fn sample(&self, x: f64, y: f64, z: f64) -> f64 {
        self.0.sample(x, y, z)
    }
}

// Shared Perlin / DoublePerlin core for cubiomes (`biome`/`nether`) and Java 1.21 (`lowy`).
// Cubiomes mode ported from cubiomes c46948910d noise.c (MIT, Copyright (c) 2020 Cubitect).
// Java mode (1e7 coordinate wrap, smeared Y, split octave scaling, Java amplitude formula)
// ported from LowYSwampHutFinderBase 89df28b noise.c (MIT, Copyright (c) 2026 M33Galaxy, SunnySlopes).
// License texts: ../LICENSE-cubiomes and ../LICENSE-lowyswamphut.

use crate::{OCTAVE_SALTS, Xoroshiro};

/// Frequency ratio between the two octave stacks of a `DoublePerlin` noise (`337 / 331`).
pub const DOUBLE_PERLIN_SCALE: f64 = 337.0 / 331.0;

/// Coordinate wrap rule applied before adding the per-octave offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordWrap {
    /// Direct coordinate addition (`cubiomes` / `biome` / `nether`).
    None,
    /// Java `ImprovedNoise.maintainPrecision` wrap for `|v| >= 1e7` (`lowy`).
    MaintainPrecision,
}

/// Multiplication order for an octave's weight and persistence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctaveScale {
    /// Pre-multiply `(weight * persistence)` once, then `amplitude * value` (`cubiomes`).
    PreMultiplied,
    /// Multiply `(weight * value) * persistence` on each sample (Java / `lowy`).
    Split,
}

/// Final amplitude factor formula for `DoublePerlin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoubleAmplitude {
    /// `(5.0 * span) / (3.0 * (span + 1.0))` (`cubiomes`).
    Cubiomes,
    /// `(1.0 / 6.0) / (0.1 * (1.0 + 1.0 / span))` (Java / `lowy`).
    Java,
}

/// Bit-exact rounding and wrapping modes for `DoublePerlin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoiseMode {
    pub wrap: CoordWrap,
    pub octave_scale: OctaveScale,
    pub double_amplitude: DoubleAmplitude,
}

impl NoiseMode {
    pub const CUBIOMES: Self = Self {
        wrap: CoordWrap::None,
        octave_scale: OctaveScale::PreMultiplied,
        double_amplitude: DoubleAmplitude::Cubiomes,
    };

    pub const JAVA: Self = Self {
        wrap: CoordWrap::MaintainPrecision,
        octave_scale: OctaveScale::Split,
        double_amplitude: DoubleAmplitude::Java,
    };
}

#[inline(always)]
pub fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

#[inline(always)]
pub fn gradient(index: u8, x: f64, y: f64, z: f64) -> f64 {
    const X: [f64; 16] = [
        1., -1., 1., -1., 1., -1., 1., -1., 0., 0., 0., 0., 1., 0., -1., 0.,
    ];
    const Y: [f64; 16] = [
        1., 1., -1., -1., 0., 0., 0., 0., 1., -1., 1., -1., 1., -1., 1., -1.,
    ];
    const Z: [f64; 16] = [
        0., 0., 0., 0., 1., 1., -1., -1., 1., 1., -1., -1., 0., 1., 0., -1.,
    ];
    let i = usize::from(index & 15);
    X[i] * x + Y[i] * y + Z[i] * z
}

/// Lattice coordinate modulo 256, fractional position, and fade weight.
#[inline(always)]
pub fn lattice(value: f64) -> (u8, f64, f64) {
    let whole = value.floor();
    let d = value - whole;
    let fade = d * d * d * (d * (d * 6.0 - 15.0) + 10.0);
    (whole as i32 as u8, d, fade)
}

#[inline(always)]
pub fn axis(v: f64, offset: f64, wrap: CoordWrap) -> (u8, f64, f64) {
    let v = match wrap {
        CoordWrap::None => v,
        CoordWrap::MaintainPrecision => {
            const PERIOD: f64 = 33554432.0;
            if v.abs() < 1.0e7 {
                v
            } else {
                v - (v / PERIOD + 0.5).floor() * PERIOD
            }
        }
    };
    lattice(v + offset)
}

/// Single Perlin permutation table and coordinate offset shared across octaves.
pub struct PerlinCore {
    pub(crate) permutation: [u8; 257],
    pub(crate) offset: [f64; 3],
    pub(crate) zero_y: (u8, f64, f64),
}

impl PerlinCore {
    pub fn from_random(offset: [f64; 3], mut next_int: impl FnMut(u32) -> u32) -> Self {
        let mut permutation = std::array::from_fn(|i| i as u8);
        for i in 0..256 {
            let j = next_int(256 - i as u32) as usize;
            permutation.swap(i, i + j);
        }
        permutation[256] = permutation[0];
        Self {
            permutation,
            offset,
            zero_y: lattice(offset[1]),
        }
    }

    pub fn from_xoroshiro(rng: &mut Xoroshiro) -> Self {
        let offset = std::array::from_fn(|_| rng.next_double() * 256.0);
        Self::from_random(offset, |bound| rng.next_int(bound))
    }

    #[inline(always)]
    pub fn sample(&self, x: f64, y: f64, z: f64, wrap: CoordWrap) -> f64 {
        self.sample_smeared(x, y, z, 0.0, wrap)
    }

    #[inline(always)]
    pub fn sample_smeared(
        &self,
        x: f64,
        y: f64,
        z: f64,
        smear_scaled: f64,
        wrap: CoordWrap,
    ) -> f64 {
        if crate::backend::use_simd() {
            crate::simd::sample_smeared(self, x, y, z, smear_scaled, wrap)
        } else {
            self.sample_smeared_scalar(x, y, z, smear_scaled, wrap)
        }
    }

    #[inline(always)]
    pub fn sample_smeared_scalar(
        &self,
        x: f64,
        y: f64,
        z: f64,
        smear_scaled: f64,
        wrap: CoordWrap,
    ) -> f64 {
        let (hx, fx, tx) = axis(x, self.offset[0], wrap);
        let (hy, y_frac, ty) = if y == 0.0 {
            self.zero_y
        } else {
            axis(y, self.offset[1], wrap)
        };
        let (hz, fz, tz) = axis(z, self.offset[2], wrap);

        // BlendedNoise snaps the gradient displacement while keeping the original fade.
        let fy = if smear_scaled == 0.0 {
            y_frac
        } else {
            let n = if y >= 0.0 && y < y_frac { y } else { y_frac };
            y_frac - (n / smear_scaled + 1.0000000116860974e-7).floor() * smear_scaled
        };

        let p = &self.permutation;
        let a = p[hx as usize].wrapping_add(hy) as usize;
        let b = p[hx as usize + 1].wrapping_add(hy) as usize;
        let aa = p[a].wrapping_add(hz) as usize;
        let ab = p[a + 1].wrapping_add(hz) as usize;
        let ba = p[b].wrapping_add(hz) as usize;
        let bb = p[b + 1].wrapping_add(hz) as usize;

        let plane = |i: usize, z: f64| {
            let bottom = lerp(
                tx,
                gradient(p[aa + i], fx, fy, z),
                gradient(p[ba + i], fx - 1.0, fy, z),
            );
            let top = lerp(
                tx,
                gradient(p[ab + i], fx, fy - 1.0, z),
                gradient(p[bb + i], fx - 1.0, fy - 1.0, z),
            );
            lerp(ty, bottom, top)
        };
        lerp(tz, plane(0, fz), plane(1, fz - 1.0))
    }

    /// Evaluates four 2D (`y == 0.0`) Perlin samples bit-exact with `sample(xs[i], 0.0, zs[i], wrap)`.
    #[inline(always)]
    pub fn sample_2d_x4(&self, xs: [f64; 4], zs: [f64; 4], wrap: CoordWrap) -> [f64; 4] {
        if crate::backend::use_simd() {
            crate::simd::sample_2d_x4(self, xs, zs, wrap)
        } else {
            [
                self.sample_smeared_scalar(xs[0], 0.0, zs[0], 0.0, wrap),
                self.sample_smeared_scalar(xs[1], 0.0, zs[1], 0.0, wrap),
                self.sample_smeared_scalar(xs[2], 0.0, zs[2], 0.0, wrap),
                self.sample_smeared_scalar(xs[3], 0.0, zs[3], 0.0, wrap),
            ]
        }
    }
}

/// One Perlin octave with frequency and weight/persistence metadata.
pub struct Octave {
    core: PerlinCore,
    frequency: f64,
    weight: f64,
    persistence: f64,
    amplitude: f64,
}

impl Octave {
    pub fn from_random(
        offset: [f64; 3],
        frequency: f64,
        weight: f64,
        persistence: f64,
        next_int: impl FnMut(u32) -> u32,
    ) -> Self {
        Self {
            core: PerlinCore::from_random(offset, next_int),
            frequency,
            weight,
            persistence,
            amplitude: weight * persistence,
        }
    }

    pub fn from_xoroshiro(
        rng: &mut Xoroshiro,
        frequency: f64,
        weight: f64,
        persistence: f64,
    ) -> Self {
        Self {
            core: PerlinCore::from_xoroshiro(rng),
            frequency,
            weight,
            persistence,
            amplitude: weight * persistence,
        }
    }

    #[inline(always)]
    pub fn sample(&self, x: f64, y: f64, z: f64, wrap: CoordWrap, scale: OctaveScale) -> f64 {
        let f = self.frequency;
        let value = self.core.sample(x * f, y * f, z * f, wrap);
        self.apply_scale(value, scale)
    }

    #[inline(always)]
    pub fn sample_smeared(
        &self,
        x: f64,
        y: f64,
        z: f64,
        smear: f64,
        wrap: CoordWrap,
        scale: OctaveScale,
    ) -> f64 {
        let f = self.frequency;
        let value = self
            .core
            .sample_smeared(x * f, y * f, z * f, smear * f, wrap);
        self.apply_scale(value, scale)
    }

    #[inline(always)]
    pub fn sample_2d_x4(
        &self,
        xs: [f64; 4],
        zs: [f64; 4],
        wrap: CoordWrap,
        scale: OctaveScale,
    ) -> [f64; 4] {
        let f = self.frequency;
        let values = self.core.sample_2d_x4(
            [xs[0] * f, xs[1] * f, xs[2] * f, xs[3] * f],
            [zs[0] * f, zs[1] * f, zs[2] * f, zs[3] * f],
            wrap,
        );
        [
            self.apply_scale(values[0], scale),
            self.apply_scale(values[1], scale),
            self.apply_scale(values[2], scale),
            self.apply_scale(values[3], scale),
        ]
    }

    #[inline(always)]
    fn apply_scale(&self, value: f64, scale: OctaveScale) -> f64 {
        match scale {
            OctaveScale::PreMultiplied => self.amplitude * value,
            OctaveScale::Split => (self.weight * value) * self.persistence,
        }
    }
}

/// Pair of octave stacks combined with Minecraft's `337 / 331` frequency ratio.
pub struct DoublePerlin {
    halves: [Vec<Octave>; 2],
    amplitude: f64,
    mode: NoiseMode,
}

impl DoublePerlin {
    /// Builds both octave stacks. `fork_half` is called once per half and returns
    /// a closure that derives each octave's `Xoroshiro` from its MD5 salt.
    pub fn new<F>(
        first: i32,
        amplitudes: &[f64],
        mode: NoiseMode,
        mut fork_half: impl FnMut() -> F,
    ) -> Self
    where
        F: FnMut((u64, u64)) -> Xoroshiro,
    {
        let len = amplitudes.len();
        let active = amplitudes.iter().filter(|&&a| a != 0.0).count();
        let halves = std::array::from_fn(|_| {
            let mut make_octave = fork_half();
            let mut frequency = 1.0 / (1u32 << -first) as f64;
            let mut persistence = (1u32 << (len - 1)) as f64 / ((1u32 << len) - 1) as f64;
            let mut octaves = Vec::with_capacity(active);
            for (i, &weight) in amplitudes.iter().enumerate() {
                if weight != 0.0 {
                    let salt = OCTAVE_SALTS[(16 + first) as usize + i];
                    let mut rng = make_octave(salt);
                    octaves.push(Octave::from_xoroshiro(
                        &mut rng,
                        frequency,
                        weight,
                        persistence,
                    ));
                }
                // A silent octave still advances frequency and persistence.
                frequency *= 2.0;
                persistence *= 0.5;
            }
            octaves
        });
        let start = amplitudes.iter().position(|&a| a != 0.0).unwrap();
        let end = amplitudes.iter().rposition(|&a| a != 0.0).unwrap();
        let span = (end - start + 1) as f64;
        let amplitude = match mode.double_amplitude {
            DoubleAmplitude::Cubiomes => (5.0 * span) / (3.0 * (span + 1.0)),
            DoubleAmplitude::Java => (1.0 / 6.0) / (0.1 * (1.0 + 1.0 / span)),
        };
        Self {
            halves,
            amplitude,
            mode,
        }
    }

    pub fn halves(&self) -> &[Vec<Octave>; 2] {
        &self.halves
    }

    pub fn amplitude(&self) -> f64 {
        self.amplitude
    }

    pub fn unscaled(&self, x: f64, y: f64, z: f64) -> f64 {
        let sum = |octaves: &[Octave], x, y, z, wrap, scale| {
            octaves
                .iter()
                .fold(0.0, |acc, o| acc + o.sample(x, y, z, wrap, scale))
        };
        let eval = |wrap, scale| {
            let a = sum(&self.halves[0], x, y, z, wrap, scale);
            let b = sum(
                &self.halves[1],
                x * DOUBLE_PERLIN_SCALE,
                y * DOUBLE_PERLIN_SCALE,
                z * DOUBLE_PERLIN_SCALE,
                wrap,
                scale,
            );
            a + b
        };
        // Constant arms let the compiler specialise the two modes callers use (not benchmarked).
        match (self.mode.wrap, self.mode.octave_scale) {
            (CoordWrap::None, OctaveScale::PreMultiplied) => {
                eval(CoordWrap::None, OctaveScale::PreMultiplied)
            }
            (CoordWrap::MaintainPrecision, OctaveScale::Split) => {
                eval(CoordWrap::MaintainPrecision, OctaveScale::Split)
            }
            (wrap, scale) => eval(wrap, scale),
        }
    }

    pub fn sample(&self, x: f64, y: f64, z: f64) -> f64 {
        self.unscaled(x, y, z) * self.amplitude
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_constant_matches_java_literal() {
        assert_eq!(
            DOUBLE_PERLIN_SCALE.to_bits(),
            1.0181268882175227_f64.to_bits()
        );
    }

    #[test]
    fn explicit_modes_preserve_bit_differences() {
        let make = |double_amplitude| {
            let mut rng = Xoroshiro::from_seed(42);
            DoublePerlin::new(
                -3,
                &[1.0],
                NoiseMode {
                    wrap: CoordWrap::None,
                    octave_scale: OctaveScale::PreMultiplied,
                    double_amplitude,
                },
                || {
                    let lo = rng.next_long();
                    let hi = rng.next_long();
                    move |(x, y)| Xoroshiro {
                        lo: lo ^ x,
                        hi: hi ^ y,
                    }
                },
            )
        };
        assert_ne!(
            make(DoubleAmplitude::Cubiomes).amplitude().to_bits(),
            make(DoubleAmplitude::Java).amplitude().to_bits()
        );

        let mut rng = Xoroshiro::from_seed(7);
        let oct = Octave::from_xoroshiro(&mut rng, 1.0, 1.0, 1.0);
        let no_wrap = oct.sample(
            2.0e7,
            0.5,
            -2.0e7,
            CoordWrap::None,
            OctaveScale::PreMultiplied,
        );
        let wrapped = oct.sample(
            2.0e7,
            0.5,
            -2.0e7,
            CoordWrap::MaintainPrecision,
            OctaveScale::PreMultiplied,
        );
        assert_ne!(no_wrap.to_bits(), wrapped.to_bits());

        let mut rng = Xoroshiro::from_seed(99);
        let oct = Octave::from_xoroshiro(&mut rng, 1.0, 1.5, 16.0 / 31.0);
        let differs = (0..1000).any(|i| {
            let x = f64::from(i) * 0.137;
            let z = f64::from(i) * 0.293;
            let a = oct.sample(x, 0.25, z, CoordWrap::None, OctaveScale::PreMultiplied);
            let b = oct.sample(x, 0.25, z, CoordWrap::None, OctaveScale::Split);
            a.to_bits() != b.to_bits()
        });
        assert!(differs);
    }

    #[test]
    fn zero_y_cache_matches_axis() {
        let mut rng = Xoroshiro::from_seed(12345);
        let core = PerlinCore::from_xoroshiro(&mut rng);
        for wrap in [CoordWrap::None, CoordWrap::MaintainPrecision] {
            assert_eq!(core.zero_y, axis(0.0, core.offset[1], wrap));
        }
    }

    #[test]
    fn simd_kernels_are_bit_exact_with_scalar() {
        let mut rng = Xoroshiro::from_seed(0x5eed_cafe_1234);
        let core = PerlinCore::from_xoroshiro(&mut rng);
        let mut xs = [0.0; 4];
        let mut zs = [0.0; 4];
        for batch in 0..2500 {
            for lane in 0..4 {
                let idx = batch * 4 + lane;
                // Mix normal coords, negative coords, and |v| >= 1e7 wrap edge cases.
                let scale = match idx % 5 {
                    0 => 1.0,
                    1 => 137.37,
                    2 => -9876.54321,
                    3 => 1.0e7 + f64::from(idx as i32) * 17.25,
                    _ => -3.5e7 - f64::from(idx as i32) * 19.75,
                };
                xs[lane] = (f64::from((idx as i32) - 5000) * 0.37123) + scale;
                zs[lane] = (f64::from((idx as i32) - 2500) * -0.61987) - scale * 0.5;
            }
            for wrap in [CoordWrap::None, CoordWrap::MaintainPrecision] {
                let simd_batch = crate::simd::sample_2d_x4(&core, xs, zs, wrap);
                for lane in 0..4 {
                    let scalar_2d = core.sample_smeared_scalar(xs[lane], 0.0, zs[lane], 0.0, wrap);
                    let simd_2d =
                        crate::simd::sample_smeared(&core, xs[lane], 0.0, zs[lane], 0.0, wrap);
                    assert_eq!(
                        simd_2d.to_bits(),
                        scalar_2d.to_bits(),
                        "2D single mismatch wrap={wrap:?} x={} z={}",
                        xs[lane],
                        zs[lane]
                    );
                    assert_eq!(
                        simd_batch[lane].to_bits(),
                        scalar_2d.to_bits(),
                        "2D batch mismatch wrap={wrap:?} lane={lane} x={} z={}",
                        xs[lane],
                        zs[lane]
                    );

                    let y = (f64::from((batch * 4 + lane) as i32) * 0.193) - 64.0;
                    for smear in [0.0, 4.277575] {
                        let scalar_3d =
                            core.sample_smeared_scalar(xs[lane], y, zs[lane], smear, wrap);
                        let simd_3d =
                            crate::simd::sample_smeared(&core, xs[lane], y, zs[lane], smear, wrap);
                        assert_eq!(
                            simd_3d.to_bits(),
                            scalar_3d.to_bits(),
                            "3D mismatch wrap={wrap:?} smear={smear} x={} y={y} z={}",
                            xs[lane],
                            zs[lane]
                        );
                    }
                }
            }
        }
    }
}

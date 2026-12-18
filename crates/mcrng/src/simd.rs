//! Zero-dependency IEEE-754 bit-exact SIMD Perlin kernels (`aarch64` NEON and `x86_64` AVX2).
//!
//! Uses only non-FMA `add`/`sub`/`mul`/`floor` vector instructions in the exact
//! scalar operation order so every sample matches the scalar implementation bit for bit.

use crate::noise::{CoordWrap, PerlinCore};

pub(crate) const GX: [f64; 16] = [
    1., -1., 1., -1., 1., -1., 1., -1., 0., 0., 0., 0., 1., 0., -1., 0.,
];
pub(crate) const GY: [f64; 16] = [
    1., 1., -1., -1., 0., 0., 0., 0., 1., -1., 1., -1., 1., -1., 1., -1.,
];
pub(crate) const GZ: [f64; 16] = [
    0., 0., 0., 0., 1., 1., -1., -1., 1., 1., -1., -1., 0., 1., 0., -1.,
];

#[cfg(target_arch = "aarch64")]
mod neon {
    use super::{GX, GY, GZ};
    use crate::noise::{CoordWrap, PerlinCore, axis, lerp};
    use core::arch::aarch64::*;

    #[inline(always)]
    unsafe fn load2(a: f64, b: f64) -> float64x2_t {
        let pair = [a, b];
        unsafe { vld1q_f64(pair.as_ptr()) }
    }

    #[inline(always)]
    unsafe fn lerp2(t: float64x2_t, a: float64x2_t, b: float64x2_t) -> float64x2_t {
        unsafe { vaddq_f64(a, vmulq_f64(t, vsubq_f64(b, a))) }
    }

    #[inline(always)]
    unsafe fn axis2(
        v: float64x2_t,
        offset: float64x2_t,
        wrap: CoordWrap,
    ) -> ([u8; 2], float64x2_t, float64x2_t) {
        unsafe {
            let v = match wrap {
                CoordWrap::None => v,
                CoordWrap::MaintainPrecision => {
                    const PERIOD: f64 = 33554432.0;
                    const INV_PERIOD: f64 = 1.0 / PERIOD;
                    let limit = vdupq_n_f64(1.0e7);
                    let period = vdupq_n_f64(PERIOD);
                    let inv_period = vdupq_n_f64(INV_PERIOD);
                    let half = vdupq_n_f64(0.5);
                    let abs_v = vabsq_f64(v);
                    let mask = vcltq_f64(abs_v, limit);
                    let q = vrndmq_f64(vaddq_f64(vmulq_f64(v, inv_period), half));
                    let wrapped = vsubq_f64(v, vmulq_f64(q, period));
                    vbslq_f64(mask, v, wrapped)
                }
            };
            let shifted = vaddq_f64(v, offset);
            let whole = vrndmq_f64(shifted);
            let d = vsubq_f64(shifted, whole);
            let d2 = vmulq_f64(d, d);
            let d3 = vmulq_f64(d2, d);
            let p1 = vsubq_f64(vmulq_f64(d, vdupq_n_f64(6.0)), vdupq_n_f64(15.0));
            let p2 = vaddq_f64(vmulq_f64(d, p1), vdupq_n_f64(10.0));
            let fade = vmulq_f64(d3, p2);
            let mut w = [0.0; 2];
            vst1q_f64(w.as_mut_ptr(), whole);
            ([w[0] as i32 as u8, w[1] as i32 as u8], d, fade)
        }
    }

    #[inline(always)]
    unsafe fn grad_pair(
        i0: usize,
        i1: usize,
        vx: float64x2_t,
        vy: float64x2_t,
        vz: float64x2_t,
    ) -> float64x2_t {
        unsafe {
            let gx = load2(GX[i0], GX[i1]);
            let gy = load2(GY[i0], GY[i1]);
            let gz = load2(GZ[i0], GZ[i1]);
            let xy = vaddq_f64(vmulq_f64(gx, vx), vmulq_f64(gy, vy));
            vaddq_f64(xy, vmulq_f64(gz, vz))
        }
    }

    #[inline(always)]
    pub(crate) fn sample_smeared(
        core: &PerlinCore,
        x: f64,
        y: f64,
        z: f64,
        smear_scaled: f64,
        wrap: CoordWrap,
    ) -> f64 {
        // SAFETY: NEON is always available on aarch64.
        unsafe {
            let ([hx, hz], d_xz, t_xz) =
                axis2(load2(x, z), load2(core.offset[0], core.offset[2]), wrap);
            let (hy, y_frac, ty) = if y == 0.0 {
                core.zero_y
            } else {
                axis(y, core.offset[1], wrap)
            };
            let fy = if smear_scaled == 0.0 {
                y_frac
            } else {
                let n = if y >= 0.0 && y < y_frac { y } else { y_frac };
                y_frac - (n / smear_scaled + 1.0000000116860974e-7).floor() * smear_scaled
            };

            let fx = vgetq_lane_f64::<0>(d_xz);
            let fz = vgetq_lane_f64::<1>(d_xz);
            let tx = vgetq_lane_f64::<0>(t_xz);
            let tz = vgetq_lane_f64::<1>(t_xz);

            let p = &core.permutation;
            let a = p[hx as usize].wrapping_add(hy) as usize;
            let b = p[hx as usize + 1].wrapping_add(hy) as usize;
            let aa = p[a].wrapping_add(hz) as usize;
            let ab = p[a + 1].wrapping_add(hz) as usize;
            let ba = p[b].wrapping_add(hz) as usize;
            let bb = p[b + 1].wrapping_add(hz) as usize;

            let v_fx0 = vdupq_n_f64(fx);
            let v_fx1 = vdupq_n_f64(fx - 1.0);
            let v_fy = load2(fy, fy - 1.0);
            let v_fz0 = vdupq_n_f64(fz);
            let v_fz1 = vdupq_n_f64(fz - 1.0);
            let v_tx = vdupq_n_f64(tx);

            let g_a0 = grad_pair(
                usize::from(p[aa] & 15),
                usize::from(p[ab] & 15),
                v_fx0,
                v_fy,
                v_fz0,
            );
            let g_b0 = grad_pair(
                usize::from(p[ba] & 15),
                usize::from(p[bb] & 15),
                v_fx1,
                v_fy,
                v_fz0,
            );
            let plane0_bt = lerp2(v_tx, g_a0, g_b0);

            let g_a1 = grad_pair(
                usize::from(p[aa + 1] & 15),
                usize::from(p[ab + 1] & 15),
                v_fx0,
                v_fy,
                v_fz1,
            );
            let g_b1 = grad_pair(
                usize::from(p[ba + 1] & 15),
                usize::from(p[bb + 1] & 15),
                v_fx1,
                v_fy,
                v_fz1,
            );
            let plane1_bt = lerp2(v_tx, g_a1, g_b1);

            let bottom = vuzp1q_f64(plane0_bt, plane1_bt);
            let top = vuzp2q_f64(plane0_bt, plane1_bt);
            let planes = lerp2(vdupq_n_f64(ty), bottom, top);

            lerp(tz, vgetq_lane_f64::<0>(planes), vgetq_lane_f64::<1>(planes))
        }
    }

    #[inline(always)]
    pub(crate) fn sample_2d_x2(
        core: &PerlinCore,
        xs: [f64; 2],
        zs: [f64; 2],
        wrap: CoordWrap,
    ) -> [f64; 2] {
        // SAFETY: NEON is always available on aarch64.
        unsafe {
            let (hx, fx, tx) = axis2(vld1q_f64(xs.as_ptr()), vdupq_n_f64(core.offset[0]), wrap);
            let (hz, fz, tz) = axis2(vld1q_f64(zs.as_ptr()), vdupq_n_f64(core.offset[2]), wrap);
            let (hy, fy, ty) = core.zero_y;

            let p = &core.permutation;
            let lookup = |i: usize| {
                let a = p[hx[i] as usize].wrapping_add(hy) as usize;
                let b = p[hx[i] as usize + 1].wrapping_add(hy) as usize;
                let aa = p[a].wrapping_add(hz[i]) as usize;
                let ab = p[a + 1].wrapping_add(hz[i]) as usize;
                let ba = p[b].wrapping_add(hz[i]) as usize;
                let bb = p[b + 1].wrapping_add(hz[i]) as usize;
                [
                    usize::from(p[aa] & 15),
                    usize::from(p[ba] & 15),
                    usize::from(p[ab] & 15),
                    usize::from(p[bb] & 15),
                    usize::from(p[aa + 1] & 15),
                    usize::from(p[ba + 1] & 15),
                    usize::from(p[ab + 1] & 15),
                    usize::from(p[bb + 1] & 15),
                ]
            };
            let h0 = lookup(0);
            let h1 = lookup(1);

            let one = vdupq_n_f64(1.0);
            let fx1 = vsubq_f64(fx, one);
            let fz1 = vsubq_f64(fz, one);
            let v_fy0 = vdupq_n_f64(fy);
            let v_fy1 = vdupq_n_f64(fy - 1.0);
            let v_ty = vdupq_n_f64(ty);

            let b0 = lerp2(
                tx,
                grad_pair(h0[0], h1[0], fx, v_fy0, fz),
                grad_pair(h0[1], h1[1], fx1, v_fy0, fz),
            );
            let t0 = lerp2(
                tx,
                grad_pair(h0[2], h1[2], fx, v_fy1, fz),
                grad_pair(h0[3], h1[3], fx1, v_fy1, fz),
            );
            let plane0 = lerp2(v_ty, b0, t0);

            let b1 = lerp2(
                tx,
                grad_pair(h0[4], h1[4], fx, v_fy0, fz1),
                grad_pair(h0[5], h1[5], fx1, v_fy0, fz1),
            );
            let t1 = lerp2(
                tx,
                grad_pair(h0[6], h1[6], fx, v_fy1, fz1),
                grad_pair(h0[7], h1[7], fx1, v_fy1, fz1),
            );
            let plane1 = lerp2(v_ty, b1, t1);

            let res = lerp2(tz, plane0, plane1);
            let mut out = [0.0; 2];
            vst1q_f64(out.as_mut_ptr(), res);
            out
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use super::{GX, GY, GZ};
    use crate::noise::{CoordWrap, PerlinCore, axis, lerp};
    use core::arch::x86_64::*;

    #[inline(always)]
    unsafe fn lerp4(t: __m256d, a: __m256d, b: __m256d) -> __m256d {
        unsafe { _mm256_add_pd(a, _mm256_mul_pd(t, _mm256_sub_pd(b, a))) }
    }

    #[inline(always)]
    unsafe fn axis4(v: __m256d, offset: __m256d, wrap: CoordWrap) -> ([u8; 4], __m256d, __m256d) {
        unsafe {
            let v = match wrap {
                CoordWrap::None => v,
                CoordWrap::MaintainPrecision => {
                    const PERIOD: f64 = 33554432.0;
                    const INV_PERIOD: f64 = 1.0 / PERIOD;
                    let sign_mask = _mm256_set1_pd(-0.0);
                    let abs_v = _mm256_andnot_pd(sign_mask, v);
                    let lt_mask = _mm256_cmp_pd::<_CMP_LT_OQ>(abs_v, _mm256_set1_pd(1.0e7));
                    let q = _mm256_floor_pd(_mm256_add_pd(
                        _mm256_mul_pd(v, _mm256_set1_pd(INV_PERIOD)),
                        _mm256_set1_pd(0.5),
                    ));
                    let wrapped = _mm256_sub_pd(v, _mm256_mul_pd(q, _mm256_set1_pd(PERIOD)));
                    _mm256_blendv_pd(wrapped, v, lt_mask)
                }
            };
            let shifted = _mm256_add_pd(v, offset);
            let whole = _mm256_floor_pd(shifted);
            let d = _mm256_sub_pd(shifted, whole);
            let d2 = _mm256_mul_pd(d, d);
            let d3 = _mm256_mul_pd(d2, d);
            let p1 = _mm256_sub_pd(_mm256_mul_pd(d, _mm256_set1_pd(6.0)), _mm256_set1_pd(15.0));
            let p2 = _mm256_add_pd(_mm256_mul_pd(d, p1), _mm256_set1_pd(10.0));
            let fade = _mm256_mul_pd(d3, p2);
            let mut w = [0.0; 4];
            _mm256_storeu_pd(w.as_mut_ptr(), whole);
            (
                [
                    w[0] as i32 as u8,
                    w[1] as i32 as u8,
                    w[2] as i32 as u8,
                    w[3] as i32 as u8,
                ],
                d,
                fade,
            )
        }
    }

    #[inline(always)]
    unsafe fn grad4(idx: [usize; 4], vx: __m256d, vy: __m256d, vz: __m256d) -> __m256d {
        unsafe {
            let gx = _mm256_setr_pd(GX[idx[0]], GX[idx[1]], GX[idx[2]], GX[idx[3]]);
            let gy = _mm256_setr_pd(GY[idx[0]], GY[idx[1]], GY[idx[2]], GY[idx[3]]);
            let gz = _mm256_setr_pd(GZ[idx[0]], GZ[idx[1]], GZ[idx[2]], GZ[idx[3]]);
            let xy = _mm256_add_pd(_mm256_mul_pd(gx, vx), _mm256_mul_pd(gy, vy));
            _mm256_add_pd(xy, _mm256_mul_pd(gz, vz))
        }
    }

    #[target_feature(enable = "avx2")]
    pub(crate) unsafe fn sample_smeared(
        core: &PerlinCore,
        x: f64,
        y: f64,
        z: f64,
        smear_scaled: f64,
        wrap: CoordWrap,
    ) -> f64 {
        let (hx, fx, tx) = axis(x, core.offset[0], wrap);
        let (hy, y_frac, ty) = if y == 0.0 {
            core.zero_y
        } else {
            axis(y, core.offset[1], wrap)
        };
        let (hz, fz, tz) = axis(z, core.offset[2], wrap);
        let fy = if smear_scaled == 0.0 {
            y_frac
        } else {
            let n = if y >= 0.0 && y < y_frac { y } else { y_frac };
            y_frac - (n / smear_scaled + 1.0000000116860974e-7).floor() * smear_scaled
        };

        let p = &core.permutation;
        let a = p[hx as usize].wrapping_add(hy) as usize;
        let b = p[hx as usize + 1].wrapping_add(hy) as usize;
        let aa = p[a].wrapping_add(hz) as usize;
        let ab = p[a + 1].wrapping_add(hz) as usize;
        let ba = p[b].wrapping_add(hz) as usize;
        let bb = p[b + 1].wrapping_add(hz) as usize;

        unsafe {
            let v_fx0 = _mm256_set1_pd(fx);
            let v_fx1 = _mm256_set1_pd(fx - 1.0);
            let v_fy = _mm256_setr_pd(fy, fy - 1.0, fy, fy - 1.0);
            let v_fz = _mm256_setr_pd(fz, fz, fz - 1.0, fz - 1.0);

            let left = grad4(
                [
                    usize::from(p[aa] & 15),
                    usize::from(p[ab] & 15),
                    usize::from(p[aa + 1] & 15),
                    usize::from(p[ab + 1] & 15),
                ],
                v_fx0,
                v_fy,
                v_fz,
            );
            let right = grad4(
                [
                    usize::from(p[ba] & 15),
                    usize::from(p[bb] & 15),
                    usize::from(p[ba + 1] & 15),
                    usize::from(p[bb + 1] & 15),
                ],
                v_fx1,
                v_fy,
                v_fz,
            );
            let x_lerped = lerp4(_mm256_set1_pd(tx), left, right);
            let p0_bt = _mm256_castpd256_pd128(x_lerped);
            let p1_bt = _mm256_extractf128_pd::<1>(x_lerped);
            let bottom = _mm_unpacklo_pd(p0_bt, p1_bt);
            let top = _mm_unpackhi_pd(p0_bt, p1_bt);
            let planes = _mm_add_pd(bottom, _mm_mul_pd(_mm_set1_pd(ty), _mm_sub_pd(top, bottom)));
            let mut pair = [0.0; 2];
            _mm_storeu_pd(pair.as_mut_ptr(), planes);
            lerp(tz, pair[0], pair[1])
        }
    }

    #[target_feature(enable = "avx2")]
    pub(crate) unsafe fn sample_2d_x4(
        core: &PerlinCore,
        xs: [f64; 4],
        zs: [f64; 4],
        wrap: CoordWrap,
    ) -> [f64; 4] {
        unsafe {
            let (hx, fx, tx) = axis4(
                _mm256_loadu_pd(xs.as_ptr()),
                _mm256_set1_pd(core.offset[0]),
                wrap,
            );
            let (hz, fz, tz) = axis4(
                _mm256_loadu_pd(zs.as_ptr()),
                _mm256_set1_pd(core.offset[2]),
                wrap,
            );
            let (hy, fy, ty) = core.zero_y;

            let p = &core.permutation;
            let mut idx = [[0usize; 4]; 8];
            for i in 0..4 {
                let a = p[hx[i] as usize].wrapping_add(hy) as usize;
                let b = p[hx[i] as usize + 1].wrapping_add(hy) as usize;
                let aa = p[a].wrapping_add(hz[i]) as usize;
                let ab = p[a + 1].wrapping_add(hz[i]) as usize;
                let ba = p[b].wrapping_add(hz[i]) as usize;
                let bb = p[b + 1].wrapping_add(hz[i]) as usize;
                idx[0][i] = usize::from(p[aa] & 15);
                idx[1][i] = usize::from(p[ba] & 15);
                idx[2][i] = usize::from(p[ab] & 15);
                idx[3][i] = usize::from(p[bb] & 15);
                idx[4][i] = usize::from(p[aa + 1] & 15);
                idx[5][i] = usize::from(p[ba + 1] & 15);
                idx[6][i] = usize::from(p[ab + 1] & 15);
                idx[7][i] = usize::from(p[bb + 1] & 15);
            }

            let one = _mm256_set1_pd(1.0);
            let fx1 = _mm256_sub_pd(fx, one);
            let fz1 = _mm256_sub_pd(fz, one);
            let v_fy0 = _mm256_set1_pd(fy);
            let v_fy1 = _mm256_set1_pd(fy - 1.0);
            let v_ty = _mm256_set1_pd(ty);

            let b0 = lerp4(
                tx,
                grad4(idx[0], fx, v_fy0, fz),
                grad4(idx[1], fx1, v_fy0, fz),
            );
            let t0 = lerp4(
                tx,
                grad4(idx[2], fx, v_fy1, fz),
                grad4(idx[3], fx1, v_fy1, fz),
            );
            let plane0 = lerp4(v_ty, b0, t0);

            let b1 = lerp4(
                tx,
                grad4(idx[4], fx, v_fy0, fz1),
                grad4(idx[5], fx1, v_fy0, fz1),
            );
            let t1 = lerp4(
                tx,
                grad4(idx[6], fx, v_fy1, fz1),
                grad4(idx[7], fx1, v_fy1, fz1),
            );
            let plane1 = lerp4(v_ty, b1, t1);

            let res = lerp4(tz, plane0, plane1);
            let mut out = [0.0; 4];
            _mm256_storeu_pd(out.as_mut_ptr(), res);
            out
        }
    }
}

#[inline(always)]
pub(crate) fn sample_smeared(
    core: &PerlinCore,
    x: f64,
    y: f64,
    z: f64,
    smear_scaled: f64,
    wrap: CoordWrap,
) -> f64 {
    #[cfg(target_arch = "aarch64")]
    {
        neon::sample_smeared(core, x, y, z, smear_scaled, wrap)
    }
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: callers only enter this module when `backend::use_simd()` verified AVX2.
        unsafe { avx2::sample_smeared(core, x, y, z, smear_scaled, wrap) }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        core.sample_smeared_scalar(x, y, z, smear_scaled, wrap)
    }
}

#[inline(always)]
pub(crate) fn sample_2d_x4(
    core: &PerlinCore,
    xs: [f64; 4],
    zs: [f64; 4],
    wrap: CoordWrap,
) -> [f64; 4] {
    #[cfg(target_arch = "aarch64")]
    {
        let lo = neon::sample_2d_x2(core, [xs[0], xs[1]], [zs[0], zs[1]], wrap);
        let hi = neon::sample_2d_x2(core, [xs[2], xs[3]], [zs[2], zs[3]], wrap);
        [lo[0], lo[1], hi[0], hi[1]]
    }
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: callers only enter this module when `backend::use_simd()` verified AVX2.
        unsafe { avx2::sample_2d_x4(core, xs, zs, wrap) }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        [
            core.sample_smeared_scalar(xs[0], 0.0, zs[0], 0.0, wrap),
            core.sample_smeared_scalar(xs[1], 0.0, zs[1], 0.0, wrap),
            core.sample_smeared_scalar(xs[2], 0.0, zs[2], 0.0, wrap),
            core.sample_smeared_scalar(xs[3], 0.0, zs[3], 0.0, wrap),
        ]
    }
}

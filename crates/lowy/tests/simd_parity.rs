use lowy::{Sampler, Version};
use mcrng::backend::{ActiveBackend, set_active};

#[test]
fn lowy_phase1_batch_and_phase2_match_scalar_bits() {
    let sampler = Sampler::new(-143551518615525778, Version::V1_21);
    let mut huts = Vec::with_capacity(256);
    for i in 0..256i32 {
        let x = (i - 128) * 512 + ((i * 37) & 255);
        let z = (i - 64) * -512 + ((i * 53) & 255);
        huts.push([x, z]);
    }
    // Include a known low-Y hut origin on this seed.
    huts[0] = [15008, -2784];

    set_active(ActiveBackend::Scalar);
    let scalar_p1: Vec<_> = huts
        .iter()
        .map(|&[x, z]| sampler.phase1(x, z, -40))
        .collect();
    let scalar_climate: Vec<_> = huts.iter().map(|&[x, z]| sampler.climate(x, z)).collect();
    let scalar_p2 = sampler.phase2(15008, -2784);

    set_active(ActiveBackend::Simd);
    for (chunk_idx, &batch) in huts.as_chunks::<4>().0.iter().enumerate() {
        let mask = sampler.phase1_batch4(batch, -40);
        for lane in 0..4 {
            let idx = chunk_idx * 4 + lane;
            let [x, z] = batch[lane];
            let simd_p1 = sampler.phase1(x, z, -40);
            assert_eq!(simd_p1.pass, scalar_p1[idx].pass);
            assert_eq!(simd_p1.reject, scalar_p1[idx].reject);
            assert_eq!(
                mask[lane], scalar_p1[idx].pass,
                "batch4 mismatch at idx={idx} {x},{z}"
            );
            for (a, b) in simd_p1
                .erosion_tiers
                .iter()
                .zip(&scalar_p1[idx].erosion_tiers)
            {
                assert_eq!(a.map(f64::to_bits), b.map(f64::to_bits));
            }
            let c = sampler.climate(x, z);
            for axis in 0..4 {
                assert_eq!(c[axis].to_bits(), scalar_climate[idx][axis].to_bits());
            }
        }
    }
    let simd_p2 = sampler.phase2(15008, -2784);
    assert_eq!(simd_p2.avg_y, scalar_p2.avg_y);
    assert_eq!(simd_p2.flooded_columns, scalar_p2.flooded_columns);
    assert_eq!(simd_p2.heights, scalar_p2.heights);
}

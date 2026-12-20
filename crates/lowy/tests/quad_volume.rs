// Compile the pure geometry here so neither library needs the other.
#[path = "../../engine/src/afk.rs"]
#[allow(dead_code, reason = "this test uses only spawn_volume")]
mod afk;

use biome::{Biome, Noise, Tree};
use lowy::{Sampler, Version};
use mcrng::SWAMP_HUT;
use std::time::Instant;

// @S4
#[test]
fn real_quad_uses_average_ground_heights() {
    // engine::quad::quad_bases(128.0, 0..65536, ...) yielded 321121327.
    // Upper 16 bits of 5 give swamp at all four origins in window (0,0).
    let seed = (5_i64 << 48) | 321_121_327;
    let tree = Tree::for_version("1.21.4").unwrap();
    let noise = Noise::new(seed);
    let sampler = Sampler::new(seed, Version::V1_21);
    let boxes = [[0, 0], [0, 1], [1, 1], [1, 0]].map(|[rx, rz]| {
        let (cx, cz) = SWAMP_HUT.chunk_in_region(seed, rx, rz);
        assert_eq!(
            tree.biome(&noise.climate(4 * cx + 2, 79, 4 * cz + 2)),
            Biome::SWAMP
        );
        let (x, z) = (cx * 16, cz * 16);
        let p = sampler.phase2(x, z);
        let bounds = p.hut_box([x, z]);
        let (dx, dz) = if p.dir & 1 == 0 { (6, 8) } else { (8, 6) };
        assert_eq!(bounds, [[x, p.avg_y, z], [x + dx, p.avg_y + 6, z + dz]]);
        bounds
    });
    assert_eq!(boxes.map(|[lo, _]| lo[1]), [71, 63, 63, 63]);
    let start = Instant::now();
    let (score, point) = afk::spawn_volume(&boxes);
    eprintln!(
        "seed {seed} {boxes:?} score {score} AFK {point:?} {:?}/quad",
        start.elapsed()
    );
    assert!((1..=1764).contains(&score));
    // Cross-checked by sweeping every player row with a Z difference array.
    assert_eq!((score, point), (1323, [439, 47, 438]));
}

use biome::Tree;
use map::{View, biomes};
use std::collections::HashMap;

#[test]
fn grid_rows_match_cubiomes() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/map/grid.tsv"
    );
    let data = std::fs::read_to_string(path).unwrap();
    // Key: version, seed, scale. Value: the rows of one 16 x 16 view.
    let mut groups: HashMap<(&str, i64, i32), Vec<[&str; 9]>> = HashMap::new();
    for line in data.lines().skip(1) {
        let row: [&str; 9] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let key = (row[0], row[1].parse().unwrap(), row[2].parse().unwrap());
        groups.entry(key).or_default().push(row);
    }
    let mut checked = 0;
    for ((version, seed, scale), rows) in &groups {
        let first = rows[0];
        let view = View {
            x0: first[3].parse().unwrap(),
            z0: first[4].parse().unwrap(),
            w: 16,
            h: 16,
            scale: *scale,
            y: first[5].parse().unwrap(),
        };
        let tree = Tree::for_version(version).unwrap();
        let got = biomes(*seed, tree, &view);
        for row in rows {
            assert_eq!(
                row[3..6],
                first[3..6],
                "{version} seed {seed} scale {scale}"
            );
            let i: usize = row[6].parse().unwrap();
            let j: usize = row[7].parse().unwrap();
            let want: u8 = row[8].parse().unwrap();
            assert_eq!(
                got[j * 16 + i].0,
                want,
                "{version} seed {seed} scale {scale} i {i} j {j}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 16384);
}

#[test]
fn centred_view_origin() {
    let view = View::centred(0, 0, 512, 512, 16, 64).unwrap();
    assert_eq!((view.x0, view.z0), (-4096, -4096));
}

#[test]
fn centred_rejects_bad_scale_and_size() {
    let scale = View::centred(0, 0, 16, 16, 3, 64).err();
    assert_eq!(
        scale.as_deref(),
        Some("invalid --scale: use 1, 2, 4, 8, 16, 32, 64, 128 or 256")
    );
    let size = View::centred(0, 0, 5000, 10, 16, 64).err();
    assert_eq!(size.as_deref(), Some("invalid --size: each side 1..=4096"));
}

#[test]
fn fine_scales_repeat_the_quart_biome() {
    let tree = Tree::for_version("1.21.1").unwrap();
    let coarse = biomes(1, tree, &View::centred(-8, -8, 8, 8, 4, 64).unwrap());
    assert_eq!(coarse.len(), 64);
    for scale in [1, 2] {
        let n = 32 / scale as u32;
        let view = View::centred(-8, -8, n, n, scale, 64).unwrap();
        // Both views start at block -24, so pixel (i, j) falls in quart cell (i*scale/4, j*scale/4).
        assert_eq!((view.x0, view.z0), (-24, -24));
        let fine = biomes(1, tree, &view);
        let side = n as usize;
        for j in 0..side {
            for i in 0..side {
                let want = coarse[(j * scale as usize / 4) * 8 + i * scale as usize / 4];
                assert_eq!(fine[j * side + i], want, "scale {scale} i {i} j {j}");
            }
        }
    }
}

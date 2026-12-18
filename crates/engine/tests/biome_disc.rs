use engine::biome_disc::Disc;

const FIXTURE: &str = include_str!("../../../tests/fixtures/biome-disc/disc.tsv");

fn cases() -> impl Iterator<Item = (Disc, i64, &'static str)> {
    FIXTURE.split("\ncase\t").skip(1).map(|case| {
        let (head, rows) = case.split_once('\n').unwrap();
        let fields: Vec<_> = head.split('\t').collect();
        let [version, dimension, seed, names, y, scale, radius, cap] = fields[..] else {
            panic!("{head}");
        };
        let biomes = names.split(',').collect::<Vec<_>>();
        let parsed = spec::parse(&format!(
            r#"
            version = "{version}"
            area = {{ min = [0, 0], max = [0, 0] }}
            [[condition]]
            type = "biome_disc"
            dimension = "{dimension}"
            biomes = {biomes:?}
            y = {y}
            scale = {scale}
            center = [0, 0]
            radius = {radius}
            min_radius = 1
            cap = {cap}
        "#
        ))
        .unwrap();
        let spec::Condition::BiomeDisc(config) = &parsed.condition[0] else {
            panic!()
        };
        (
            Disc::new(config, version).unwrap(),
            seed.parse().unwrap(),
            rows,
        )
    })
}

fn row(line: &str) -> [i64; 5] {
    line.split('\t')
        .skip(1)
        .map(|n| n.parse().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[test]
fn disc_points_match_oracle() {
    let mut total = 0;
    for (disc, seed, rows) in cases() {
        let mut measure = disc.point_measurements(seed, 128);
        let mut count = 0;
        for line in rows.lines().filter(|l| l.starts_with("point\t")) {
            let [x, z, d2, hits, all] = row(line);
            let (x, z) = (x as i32, z as i32);
            let (distance, counts) = measure(x, z);
            assert_eq!(distance, d2 as u64, "{line}");
            assert_eq!(counts, (hits as u64, all as u64), "{line}");
            count += 1;
        }
        assert_eq!(count, 100);
        total += count;
    }
    assert_eq!(total, 500);
}

#[test]
fn disc_scan_matches_oracle() {
    let mut count = 0;
    for (disc, seed, rows) in cases() {
        let [x, z, d2, ..] = row(rows.lines().find(|l| l.starts_with("best\t")).unwrap());
        assert!(d2 > 0);
        let best = disc.scan(seed).unwrap();
        assert_eq!(
            (best.x, best.z, best.pure_d2),
            (x as i32, z as i32, d2 as u64)
        );
        count += 1;
    }
    assert_eq!(count, 5);
}

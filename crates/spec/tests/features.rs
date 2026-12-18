fn parse(condition: &str) -> Result<spec::Spec, String> {
    spec::parse(&format!(
        "version = '1.21.4'\narea = {{min=[0,0], max=[1023,1023]}}\n[[condition]]\n{condition}"
    ))
}

#[test]
fn min_volume_only_for_four_huts() {
    let quad = "type='structure_cluster'\nstructure='swamp_hut'\ncount=4\nradius=128";
    for value in [0, 1323, 1764] {
        parse(&format!("{quad}\nmin_volume={value}")).unwrap();
    }
    for invalid in [
        format!("{quad}\nmin_volume=-1"),
        format!("{quad}\nmin_volume=1765"),
        format!("{}\nmin_volume=0", quad.replace("count=4", "count=3")),
        format!("{}\nmin_volume=0", quad.replace("count=4", "count=256")),
        format!(
            "{}\nmin_volume=1",
            quad.replace("swamp_hut", "trial_chambers")
        ),
    ] {
        let error = parse(&invalid).err().unwrap();
        assert!(error.contains("min_volume"), "{error}");
    }
}

#[test]
fn monument_count_tier_and_radius() {
    let quad = "type='monument_cluster'\ncount=4\nradius=1024";
    for tier in ["", "\ntier=2", "\ntier=3"] {
        parse(&format!("{quad}{tier}")).unwrap();
    }
    for (condition, key) in [
        (quad.replace("count=4", "count=3"), "count"),
        (quad.replace("count=4", "count=5"), "count"),
        (quad.replace("count=4", ""), "count"),
        (format!("{quad}\ntier=1"), "tier"),
        (format!("{quad}\ntier=4"), "tier"),
        (quad.replace("radius=1024", "radius=-1"), "radius"),
        (quad.replace("radius=1024", ""), "radius"),
    ] {
        let error = parse(&condition).err().unwrap();
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn low_y_height_and_radius() {
    let hut = "type='low_y_hut'\nradius=12008512";
    for height in ["", "\nmax_avg_y=-64", "\nmax_avg_y=-40", "\nmax_avg_y=0"] {
        parse(&format!("{hut}{height}")).unwrap();
    }
    for (condition, key) in [
        (format!("{hut}\nmax_avg_y=-65"), "max_avg_y"),
        (format!("{hut}\nmax_avg_y=1"), "max_avg_y"),
        (hut.replace("12008512", "-1"), "radius"),
        ("type='low_y_hut'".into(), "radius"),
    ] {
        let error = parse(&condition).err().unwrap();
        assert!(error.contains(key), "{error}");
    }
}

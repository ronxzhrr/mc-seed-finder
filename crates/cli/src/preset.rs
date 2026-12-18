//! Built-in TOML search and locate presets for zero-config CLI runs.

pub struct Preset {
    pub name: &'static str,
    pub summary: &'static str,
    pub toml: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "god-seed",
        summary: "Tier 1-2 god seed: 4x trial chambers (r<=160), low-Y hut (<= -40), and joined fortress",
        toml: r#"version = "1.21.4"
biome_check = true

[seeds]
range = [0, 100000]
threads = 0

[area]
min = [-100000, -100000]
max = [100000, 100000]

[[condition]]
id = "quad_trial"
type = "structure_cluster"
structure = "trial_chambers"
count = 4
radius = 160

[[condition]]
id = "fortress"
type = "fortress_crossroads"
min_crossroads = 5
area = { min = [-12500, -12500], max = [12500, 12500] }

[[condition]]
id = "low_y_hut"
type = "low_y_hut"
radius = 300000
max_avg_y = -40
area = { min = [-300000, -300000], max = [300000, 300000] }
"#,
    },
    Preset {
        name: "quad-witch",
        summary: "4-hut swamp cluster within 128 blocks (48-bit structure range)",
        toml: r#"version = "1.21.4"
biome_check = true

[seeds]
structure_range = [0, 1000000]
threads = 0

[area]
min = [-100000, -100000]
max = [100000, 100000]

[[condition]]
id = "quad_witch"
type = "structure_cluster"
structure = "swamp_hut"
count = 4
radius = 128
"#,
    },
    Preset {
        name: "quad-monument",
        summary: "4-monument deep-ocean cluster (L2/L3 within 160 blocks)",
        toml: r#"version = "1.21.4"
biome_check = true

[seeds]
structure_range = [0, 1000000]
threads = 0

[area]
min = [-100000, -100000]
max = [100000, 100000]

[[condition]]
id = "quad_monument"
type = "monument_cluster"
count = 4
tier = 2
radius = 160
"#,
    },
    Preset {
        name: "quad-trial",
        summary: "4-chamber trial cluster within 160 blocks",
        toml: r#"version = "1.21.4"
biome_check = true

[seeds]
structure_range = [0, 1000000]
threads = 0

[area]
min = [-100000, -100000]
max = [100000, 100000]

[[condition]]
id = "quad_trial"
type = "structure_cluster"
structure = "trial_chambers"
count = 4
radius = 160
"#,
    },
    Preset {
        name: "fortress-ssv",
        summary: "5+ crossroads Nether fortress inside soul sand valley (±12.5k Nether)",
        toml: r#"version = "1.21.4"
biome_check = true

[seeds]
range = [0, 100000]
threads = 0

[area]
min = [-12500, -12500]
max = [12500, 12500]

[[condition]]
id = "fortress_ssv"
type = "fortress_crossroads"
min_crossroads = 5
biome = "soul_sand_valley"
"#,
    },
    Preset {
        name: "low-y-hut",
        summary: "Low-Y swamp hut (avg_y <= -40) within ±300,000 blocks",
        toml: r#"version = "1.21.4"
biome_check = true

[seeds]
range = [0, 10000]
threads = 0

[area]
min = [-300000, -300000]
max = [300000, 300000]

[[condition]]
id = "low_y_hut"
type = "low_y_hut"
radius = 300000
max_avg_y = -40
"#,
    },
];

pub fn get(name: &str) -> Result<&'static Preset, String> {
    PRESETS
        .iter()
        .find(|preset| preset.name == name)
        .ok_or_else(|| {
            let names: Vec<_> = PRESETS.iter().map(|p| p.name).collect();
            format!("unknown preset {name:?}; available: {}", names.join(", "))
        })
}

pub fn list() -> String {
    let mut out = String::new();
    for preset in PRESETS {
        out.push_str(&format!("{:<15} {}\n", preset.name, preset.summary));
    }
    out
}

use serde::Deserialize;
use std::collections::HashSet;

mod biome_disc;
pub use biome_disc::{BiomeDisc, Dimension};

pub const VERSIONS: &[&str] = &[
    "1.20", "1.20.1", "1.20.2", "1.20.3", "1.20.4", "1.20.5", "1.20.6", "1.21", "1.21.1", "1.21.2",
    "1.21.3", "1.21.4", "1.21.5", "1.21.6", "1.21.7", "1.21.8", "1.21.9", "1.21.10", "1.21.11",
    "26.1", "26.2", "26.3", "26.4",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub version: String,
    #[serde(default = "yes")]
    pub biome_check: bool,
    pub seeds: Option<SeedInput>,
    pub area: Area,
    pub condition: Vec<Condition>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(from = "SeedFields")]
pub struct SeedInput {
    pub file: Option<String>,
    ranges: Seeds,
}

// A flat TOML struct preserves line and column information on type errors.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeedFields {
    range: Option<[i64; 2]>,
    structure_range: Option<[i64; 2]>,
    file: Option<String>,
    #[serde(default)]
    threads: usize,
}

impl From<SeedFields> for SeedInput {
    fn from(fields: SeedFields) -> Self {
        Self {
            file: fields.file,
            ranges: Seeds {
                range: fields.range,
                structure_range: fields.structure_range,
                threads: fields.threads,
            },
        }
    }
}

// Range callers (including the TUI) can keep using the existing Seeds type.
impl std::ops::Deref for SeedInput {
    type Target = Seeds;

    fn deref(&self) -> &Seeds {
        &self.ranges
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seeds {
    #[serde(default)]
    pub range: Option<[i64; 2]>,
    #[serde(default)]
    pub structure_range: Option<[i64; 2]>,
    #[serde(default)]
    pub threads: usize,
}

/// Structure seeds are the low 48 bits of a world seed, so `structure_range` ends at 2^48.
const STRUCTURE_SEEDS_END: i64 = 1 << 48;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Biomes {
    All(String),
    List(Vec<String>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    BiomeDisc(BiomeDisc),
    Structure {
        id: Option<String>,
        area: Option<Area>,
        structure: String,
    },
    StructureCluster {
        id: Option<String>,
        area: Option<Area>,
        structure: String,
        count: i64,
        radius: u32,
        min_volume: Option<i64>,
    },
    NearbyCluster {
        id: Option<String>,
        area: Option<Area>,
        structure: String,
        count: u8,
        radius: u32,
        tier: Option<u8>,
        min_volume: Option<u32>,
    },
    MonumentCluster {
        id: Option<String>,
        area: Option<Area>,
        count: i64,
        #[serde(default = "default_tier")]
        tier: i64,
        radius: i32,
    },
    LowYHut {
        id: Option<String>,
        area: Option<Area>,
        #[serde(default = "default_max_avg_y")]
        max_avg_y: i32,
        radius: i32,
    },
    GeodeCluster {
        id: Option<String>,
        area: Option<Area>,
        center: [i32; 2],
        #[serde(deserialize_with = "geode_radius")]
        radius: u32,
        min_geodes: u32,
    },
    SlimeCluster {
        id: Option<String>,
        center: [i32; 2],
        #[serde(deserialize_with = "slime_radius")]
        radius: u32,
        min_chunks: u32,
    },
    FortressCrossroads {
        id: Option<String>,
        area: Option<Area>,
        min_crossroads: i64,
        biome: Option<String>,
        biome_clear_radius: Option<u32>,
    },
    BiomesPresent {
        id: Option<String>,
        area: Option<Area>,
        center: [i32; 2],
        radius: u32,
        #[serde(default = "default_scale")]
        scale: i32,
        #[serde(default = "default_y")]
        y: i32,
        biomes: Biomes,
        #[serde(default)]
        exclude: Vec<String>,
    },
}

pub const MAX_GEODE_RADIUS: u32 = 100_000;
const GEODE_RADIUS_ERROR: &str = "geode_cluster radius must be 0..=100000";

fn geode_radius<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    // Check before narrowing so even TOML integers above u32::MAX get the same error.
    let radius = i64::deserialize(de)?;
    if !(0..=i64::from(MAX_GEODE_RADIUS)).contains(&radius) {
        return Err(serde::de::Error::custom(GEODE_RADIUS_ERROR));
    }
    Ok(radius as u32)
}

const SLIME_RADIUS_ERROR: &str = "slime_cluster radius must be 0..=100000";

fn slime_radius<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    // Check the full TOML integer before narrowing to the engine's u32.
    let radius = i64::deserialize(de)?;
    if !(0..=100_000).contains(&radius) {
        return Err(serde::de::Error::custom(SLIME_RADIUS_ERROR));
    }
    Ok(radius as u32)
}

fn default_tier() -> i64 {
    2
}

fn default_max_avg_y() -> i32 {
    -40
}

fn default_scale() -> i32 {
    16
}

fn default_y() -> i32 {
    64
}

impl Condition {
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::BiomeDisc(disc) => disc.id.as_deref(),
            Self::Structure { id, .. }
            | Self::StructureCluster { id, .. }
            | Self::NearbyCluster { id, .. }
            | Self::MonumentCluster { id, .. }
            | Self::LowYHut { id, .. }
            | Self::GeodeCluster { id, .. }
            | Self::SlimeCluster { id, .. }
            | Self::FortressCrossroads { id, .. }
            | Self::BiomesPresent { id, .. } => id.as_deref(),
        }
    }

    pub fn area(&self, default: Area) -> Area {
        match self {
            Self::SlimeCluster { .. } | Self::BiomeDisc(_) => default,
            Self::Structure { area, .. }
            | Self::StructureCluster { area, .. }
            | Self::NearbyCluster { area, .. }
            | Self::MonumentCluster { area, .. }
            | Self::LowYHut { area, .. }
            | Self::GeodeCluster { area, .. }
            | Self::FortressCrossroads { area, .. }
            | Self::BiomesPresent { area, .. } => area.unwrap_or(default),
        }
    }

    fn validate(&self, version: &str) -> Result<(), String> {
        match self {
            Self::SlimeCluster { center, radius, .. } => {
                let r = i64::from(*radius);
                let mut nearest2 = 0;
                for coord in center.map(i64::from) {
                    if coord - r < i64::from(i32::MIN) || coord + r > i64::from(i32::MAX) {
                        return Err(
                            "slime_cluster: center too close to the block range edge".into()
                        );
                    }
                    let offset = coord.rem_euclid(8);
                    nearest2 += offset.min(8 - offset).pow(2);
                }
                if nearest2 > r * r {
                    return Err(
                        "slime_cluster: radius contains no point on the 8-block grid".into(),
                    );
                }
            }
            Self::BiomeDisc(disc) => disc.validate()?,
            Self::StructureCluster {
                structure,
                count,
                min_volume: Some(value),
                ..
            } if structure != "swamp_hut" || *count != 4 || !(0..=1764).contains(value) => {
                return Err("min_volume must be 0..=1764 and needs four swamp_hut members".into());
            }
            Self::StructureCluster { count, .. } if !(2..=4).contains(count) => {
                return Err("cluster count must be 2..=4".into());
            }
            Self::StructureCluster { structure, .. } if structure == "trial_chambers" => {
                if version.starts_with("1.20") {
                    return Err("trial_chambers needs version 1.21 or later".into());
                }
            }
            Self::Structure { structure, .. } | Self::StructureCluster { structure, .. } => {
                if structure != "swamp_hut" {
                    return Err(format!("unknown structure {structure:?}"));
                }
            }
            Self::NearbyCluster {
                structure,
                count,
                radius,
                tier,
                min_volume,
                ..
            } => {
                if !matches!(count, 2 | 3) {
                    return Err("nearby_cluster count must be 2 or 3".into());
                }
                match structure.as_str() {
                    "monument"
                        if matches!(tier, None | Some(2 | 3))
                            && min_volume.is_none()
                            && *radius <= 160 => {}
                    "swamp_hut"
                        if tier.is_none()
                            && min_volume.unwrap_or(0) <= u32::from(*count) * 441
                            && *radius <= 256 => {}
                    "monument" => {
                        return Err(
                            "monument needs tier 2/3, radius <= 160 and no min_volume".into()
                        );
                    }
                    "swamp_hut" => {
                        return Err(
                            "hut needs radius <= 256, min_volume <= 441 per hut and no tier".into(),
                        );
                    }
                    _ => return Err("nearby_cluster requires monument or swamp_hut".into()),
                }
            }
            Self::MonumentCluster {
                count,
                tier,
                radius,
                ..
            } => {
                if *count != 4 {
                    return Err("monument_cluster count must be 4".into());
                }
                if !matches!(tier, 2 | 3) {
                    return Err("monument_cluster tier must be 2 or 3".into());
                }
                if *radius < 0 {
                    return Err("monument_cluster radius must be nonnegative".into());
                }
            }
            Self::LowYHut {
                max_avg_y, radius, ..
            } => {
                if !(-64..=0).contains(max_avg_y) {
                    return Err("low_y_hut max_avg_y must be -64..=0".into());
                }
                if *radius < 0 {
                    return Err("low_y_hut radius must be nonnegative".into());
                }
            }
            Self::GeodeCluster { center, radius, .. } => {
                if center.iter().any(|v| {
                    v.checked_sub_unsigned(*radius).is_none()
                        || v.checked_add_unsigned(*radius).is_none()
                }) {
                    return Err("geode_cluster: search disc exceeds the block range".into());
                }
            }
            Self::FortressCrossroads {
                min_crossroads,
                biome,
                biome_clear_radius,
                ..
            } => {
                if !(0..=10).contains(min_crossroads) {
                    return Err("min_crossroads must be 0..=10".into());
                }
                if biome_clear_radius.is_some() && biome.is_none() {
                    return Err("biome_clear_radius needs biome".into());
                }
                if biome_clear_radius.is_some_and(|r| r > 512) {
                    return Err("biome_clear_radius must be 0..=512".into());
                }
                if let Some(name) = biome {
                    check_biome(name)?;
                }
            }
            Self::BiomesPresent {
                radius,
                scale,
                biomes,
                exclude,
                ..
            } => {
                if !matches!(scale, 4 | 16 | 64 | 256) {
                    return Err("invalid scale: use 4, 16, 64 or 256".into());
                }
                // Side length of the sampled square, in pixels (see the design's D1 geometry).
                if 2 * u64::from(*radius).div_ceil(*scale as u64) + 1 > 4096 {
                    return Err("invalid radius: too large for scale".into());
                }
                match biomes {
                    Biomes::All(value) if value != "all" => {
                        return Err("expected \"all\" or a list of biomes".into());
                    }
                    Biomes::All(_) => {}
                    Biomes::List(names) => names.iter().try_for_each(|name| check_biome(name))?,
                }
                exclude.iter().try_for_each(|name| check_biome(name))?;
            }
        }
        Ok(())
    }
}

fn check_biome(name: &str) -> Result<(), String> {
    const BIOMES: &str = "
        badlands bamboo_jungle basalt_deltas beach birch_forest cherry_grove cold_ocean
        crimson_forest dappled_forest dark_forest deep_cold_ocean deep_dark deep_frozen_ocean deep_lukewarm_ocean
        deep_ocean desert dripstone_caves end_barrens end_highlands end_midlands eroded_badlands
        flower_forest forest frozen_ocean frozen_peaks frozen_river grove ice_caves ice_spikes jagged_peaks
        jungle lukewarm_ocean lush_caves mangrove_swamp meadow mushroom_fields nether_wastes
        ocean old_growth_birch_forest old_growth_pine_taiga old_growth_spruce_taiga pale_garden
        plains river savanna savanna_plateau small_end_islands snowy_beach snowy_plains
        snowy_slopes snowy_taiga soul_sand_valley sparse_jungle stony_peaks stony_shore
        sulfur_caves sunflower_plains swamp taiga the_end the_void warm_ocean warped_forest
        windswept_forest windswept_gravelly_hills windswept_hills windswept_savanna wooded_badlands";
    if BIOMES.split_ascii_whitespace().any(|id| id == name) {
        Ok(())
    } else {
        Err(format!("unknown biome {name:?}"))
    }
}

pub fn supported_version(v: &str) -> bool {
    VERSIONS.contains(&v)
}

fn check_area(area: Area) -> Result<(), String> {
    if area.min[0] > area.max[0] || area.min[1] > area.max[1] {
        return Err("area min exceeds max".into());
    }
    Ok(())
}

fn check_seeds(seeds: &SeedInput) -> Result<(), String> {
    if let Some(path) = &seeds.file {
        return match (seeds.range, seeds.structure_range) {
            (Some(_), Some(_)) => {
                Err("seeds: use only one of range, structure_range or file".into())
            }
            (Some(_), None) => Err("seeds: use range or file, not both".into()),
            (None, Some(_)) => Err("seeds: use structure_range or file, not both".into()),
            _ if path.is_empty() => Err("seeds.file needs a path".into()),
            _ => Ok(()),
        };
    }
    match (seeds.range, seeds.structure_range) {
        (Some(_), Some(_)) => Err("seeds: use range or structure_range, not both".into()),
        (None, None) => Err("seeds needs range or structure_range".into()),
        (Some([start, end]), None) if start >= end => {
            Err("seeds.range start must be below end".into())
        }
        (None, Some([start, end]))
            if !(0 <= start && start < end && end <= STRUCTURE_SEEDS_END) =>
        {
            Err("seeds.structure_range must lie in 0..=281474976710656 with start below end".into())
        }
        _ => Ok(()),
    }
}

pub fn parse(input: &str) -> Result<Spec, String> {
    let spec: Spec = toml::from_str(input).map_err(|err: toml::de::Error| {
        let message = err.message();
        if message == GEODE_RADIUS_ERROR
            || message == SLIME_RADIUS_ERROR
            || message.starts_with("biome_disc ")
        {
            return message.to_owned();
        }
        if let Some((name, _)) = message
            .strip_prefix("unknown variant `")
            .and_then(|s| s.split_once('`'))
        {
            return format!("unknown condition type {name:?}");
        }
        match err.span() {
            Some(span) => {
                let before = &input[..span.start];
                let line = before.matches('\n').count() + 1;
                let column = before[before.rfind('\n').map_or(0, |i| i + 1)..]
                    .chars()
                    .count()
                    + 1;
                format!("line {line}, column {column}: {message}")
            }
            None => message.to_owned(),
        }
    })?;
    if !supported_version(&spec.version) {
        return Err(format!("unsupported version {:?}", spec.version));
    }
    check_area(spec.area)?;
    if spec.condition.is_empty() {
        return Err("spec needs at least one [[condition]]".into());
    }
    if let Some(seeds) = &spec.seeds {
        check_seeds(seeds)?;
    }
    let mut ids = HashSet::new();
    for condition in &spec.condition {
        if let Some(id) = condition.id()
            && !ids.insert(id)
        {
            return Err(format!("duplicate condition id {id:?}"));
        }
        check_area(condition.area(spec.area))?;
        condition.validate(&spec.version)?;
    }
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = include_str!("../../../tests/specs/valid-all-types.toml");

    #[test]
    fn biome_check_defaults_on() {
        assert!(parse(VALID).unwrap().biome_check);
        assert!(
            !parse(&format!("biome_check = false\n{VALID}"))
                .unwrap()
                .biome_check
        );
        assert!(parse(&format!("biome_check = 1\n{VALID}")).is_err());
    }

    #[test]
    fn supported_versions() {
        for version in ["1.20", "1.20.6", "1.21", "1.21.11", "26.1", "26.4"] {
            assert!(supported_version(version));
            assert!(parse(&VALID.replace("1.21.4", version)).is_ok());
        }
        for version in ["1.20.7", "1.21.12", "26", "26.5"] {
            assert!(!supported_version(version));
            assert!(parse(&VALID.replace("1.21.4", version)).is_err());
        }
    }

    #[test]
    fn reject_invalid_conditions_and_bounds() {
        for (from, to) in [
            ("swamp_hut", "unknown"),
            ("deep_dark", "unknown"),
            ("soul_sand_valley", "unknown"),
            ("count = 4", "count = 1"),
            ("count = 4", "count = 5"),
            ("max = [95", "max = [-1"),
            ("threads = 0", "extra = 1"),
            (
                "type = \"structure\"",
                "type = \"structure\"\nid = \"quad\"",
            ),
        ] {
            assert!(parse(&VALID.replace(from, to)).is_err(), "{to}");
        }
        assert!(parse(&format!("{VALID}\nextra = 1")).is_err());
        assert!(parse(&VALID.replace("\"all\"", "[\"plains\", \"forest\"]")).is_ok());
    }

    #[test]
    fn fortress_threshold_and_radius() {
        let spec = include_str!("../../../tests/specs/fortress-only.toml");
        for value in [0, 10] {
            assert!(parse(&spec.replace("= 5", &format!("= {value}"))).is_ok());
        }
        for value in [-1, 11] {
            assert_eq!(
                parse(&spec.replace("= 5", &format!("= {value}")))
                    .err()
                    .unwrap(),
                "min_crossroads must be 0..=10"
            );
        }
        assert!(parse(&spec.replace("min_crossroads", "min_count")).is_err());
        assert_eq!(
            parse(&format!("{spec}\nbiome_clear_radius = 0"))
                .err()
                .unwrap(),
            "biome_clear_radius needs biome"
        );
    }

    #[test]
    fn fortress_clear_radius_is_bounded() {
        let spec = include_str!("../../../tests/specs/fortress-only.toml");
        let with_radius =
            |r| format!("{spec}\nbiome = \"soul_sand_valley\"\nbiome_clear_radius = {r}");
        assert!(parse(&with_radius(512)).is_ok());
        assert_eq!(
            parse(&with_radius(513)).err().unwrap(),
            "biome_clear_radius must be 0..=512"
        );
    }

    #[test]
    fn reject_empty_conditions_and_ranges() {
        let base = "version = \"1.21\"\narea = { min = [0, 0], max = [1, 1] }\n";
        assert_eq!(
            parse(&format!("{base}condition = []")).err().unwrap(),
            "spec needs at least one [[condition]]"
        );
        for range in ["[10, 0]", "[5, 5]"] {
            let spec = VALID.replace("[0, 1000000]", range);
            assert_eq!(
                parse(&spec).err().unwrap(),
                "seeds.range start must be below end",
                "{range}"
            );
        }
    }

    #[test]
    fn seeds_accept_file() {
        let input = VALID.replace("range = [0, 1000000]", r#"file = "pool.jsonl""#);
        let spec = parse(&input.replace("threads = 0", "threads = 3")).unwrap();
        assert_eq!(spec.seeds.unwrap().threads, 3);
        assert!(parse(&input.replace("pool.jsonl", "")).is_err());
    }

    #[test]
    fn seed_file_excludes_ranges() {
        for key in ["range", "structure_range"] {
            let input = VALID.replace(
                "range = [0, 1000000]",
                &format!("{key} = [0, 16]\nfile = 'pool.jsonl'"),
            );
            assert_eq!(
                parse(&input).err().unwrap(),
                format!("seeds: use {key} or file, not both")
            );
        }
    }

    #[test]
    fn seeds_take_exactly_one_range_kind() {
        let both = VALID.replace(
            "range = [0, 1000000]",
            "range = [0, 1000000]\nstructure_range = [0, 16]",
        );
        assert_eq!(
            parse(&both).err().unwrap(),
            "seeds: use range or structure_range, not both"
        );
        let neither = VALID.replace("range = [0, 1000000]", "");
        assert_eq!(
            parse(&neither).err().unwrap(),
            "seeds needs range or structure_range"
        );
        let structure = |range: &str| {
            VALID.replace(
                "range = [0, 1000000]",
                &format!("structure_range = {range}"),
            )
        };
        assert!(parse(&structure("[0, 16]")).is_ok());
        assert!(parse(&structure("[0, 281474976710656]")).is_ok());
        for range in ["[-1, 16]", "[16, 16]", "[0, 281474976710657]"] {
            assert_eq!(
                parse(&structure(range)).err().unwrap(),
                "seeds.structure_range must lie in 0..=281474976710656 with start below end",
                "{range}"
            );
        }
    }

    #[test]
    fn biomes_present_scale_and_radius_bounds() {
        let spec = |extra: &str, radius: u32| {
            format!(
                "version = \"1.21.4\"\narea = {{ min = [0, 0], max = [1, 1] }}\n\
                 [[condition]]\ntype = \"biomes_present\"\ncenter = [0, 0]\n\
                 radius = {radius}\nbiomes = \"all\"\n{extra}\n"
            )
        };
        assert!(parse(&spec("", 512)).is_ok());
        assert!(parse(&spec("scale = 4\ny = 0", 512)).is_ok());
        assert_eq!(
            parse(&spec("scale = 8", 512)).err().unwrap(),
            "invalid scale: use 4, 16, 64 or 256"
        );
        // 2 * ceil(radius / 4) + 1 is 4095 at 8188 and 4097 at 8189.
        assert!(parse(&spec("scale = 4", 8188)).is_ok());
        assert_eq!(
            parse(&spec("scale = 4", 8189)).err().unwrap(),
            "invalid radius: too large for scale"
        );
    }

    #[test]
    fn type_errors_name_line_and_column() {
        let err = parse(&VALID.replace("radius = 128", "radius = \"x\""))
            .err()
            .unwrap();
        // Tagged conditions are buffered, so toml points at their [[condition]] header.
        assert_eq!(
            err,
            "line 11, column 1: invalid type: string \"x\", expected u32"
        );
        let err = parse(&VALID.replace("range = [0, 1000000]", "range = 5"))
            .err()
            .unwrap();
        assert!(err.starts_with("line 4, column 9: "), "{err}");
        // Columns count characters: `x` is the 16th character, the 20th byte.
        let err = parse("version = \"中中\" x").err().unwrap();
        assert!(err.starts_with("line 1, column 16: "), "{err}");
    }
}

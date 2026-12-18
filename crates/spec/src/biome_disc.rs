use super::{check_biome, default_y};
use serde::{Deserialize, Deserializer, de};

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub enum Dimension {
    #[default]
    Overworld,
    Nether,
}

impl TryFrom<String> for Dimension {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        match value.as_str() {
            "overworld" => Ok(Self::Overworld),
            "nether" => Ok(Self::Nether),
            _ => Err(format!("biome_disc: unknown dimension {value:?}")),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BiomeDisc {
    pub id: Option<String>,
    #[serde(default)]
    pub dimension: Dimension,
    pub biomes: Vec<String>,
    #[serde(default = "default_y")]
    pub y: i32,
    #[serde(default = "quart")]
    pub scale: i32,
    pub center: [i32; 2],
    #[serde(deserialize_with = "radius")]
    pub radius: u32,
    #[serde(deserialize_with = "min_radius")]
    pub min_radius: u32,
    #[serde(default = "default_cap", deserialize_with = "cap")]
    pub cap: u32,
    #[serde(default, deserialize_with = "coverage_radius")]
    pub coverage_radius: Option<u32>,
    pub min_coverage: Option<f64>,
}

fn quart() -> i32 {
    4
}

fn default_cap() -> u32 {
    512
}

// Check TOML integers before narrowing, and enforce the same bounds on
// programmatically constructed discs before sizing the engine's buffers.
fn checked(key: &str, value: i64) -> Result<u32, String> {
    let (lo, hi) = if key == "radius" {
        (0, 100_000)
    } else {
        (1, 2048)
    };
    if !(lo..=hi).contains(&value) {
        return Err(format!("biome_disc {key} must be {lo}..={hi}"));
    }
    Ok(value as u32)
}

fn radius<'de, D: Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    checked("radius", i64::deserialize(de)?).map_err(de::Error::custom)
}

fn min_radius<'de, D: Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    checked("min_radius", i64::deserialize(de)?).map_err(de::Error::custom)
}

fn cap<'de, D: Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    checked("cap", i64::deserialize(de)?).map_err(de::Error::custom)
}

fn coverage_radius<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u32>, D::Error> {
    checked("coverage_radius", i64::deserialize(de)?)
        .map(Some)
        .map_err(de::Error::custom)
}

impl BiomeDisc {
    pub fn validate(&self) -> Result<(), String> {
        checked("radius", self.radius.into())?;
        checked("min_radius", self.min_radius.into())?;
        checked("cap", self.cap.into())?;
        if let Some(r) = self.coverage_radius {
            checked("coverage_radius", r.into())?;
        }
        if !matches!(self.scale, 4 | 16) {
            return Err("biome_disc: scale must be 4 or 16".into());
        }
        if self.biomes.is_empty() {
            return Err("biome_disc: biomes must not be empty".into());
        }
        self.biomes.iter().try_for_each(|name| check_biome(name))?;
        if self.cap < self.min_radius {
            return Err("biome_disc: cap must be >= min_radius".into());
        }
        if self.coverage_radius.is_some() != self.min_coverage.is_some() {
            return Err("biome_disc: supply coverage_radius and min_coverage together".into());
        }
        if self.min_coverage.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
            return Err("biome_disc: min_coverage must be in 0..=1".into());
        }
        let margin = self.cap.max(self.coverage_radius.unwrap_or(0));
        let extent = i64::from(self.radius) + i64::from(margin);
        for v in self.center.map(i64::from) {
            if v - extent < i64::from(i32::MIN) || v + extent > i64::from(i32::MAX) {
                return Err("biome_disc: center too close to the block range edge".into());
            }
        }
        Ok(())
    }
}

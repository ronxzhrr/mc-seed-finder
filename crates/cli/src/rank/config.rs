use super::score::CATEGORIES;
use serde_json::Value;

pub(super) struct Config {
    pub w: [f64; 8],
    pub d0: f64,
    pub top: usize,
    pub sister_cap: usize,
    pub min_ideal_score: f64,
    pub avg_y: f64,
    pub tier: f64,
    pub trial_spawner: f64,
}

fn number(value: &Value, key: &str) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("invalid {key}"))
}

fn positive(value: &Value, key: &str) -> Result<usize, String> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("invalid {key}"))
}

impl Config {
    pub fn load(path: Option<&str>) -> Result<Self, String> {
        let mut config = Self {
            w: [1.0; 8],
            d0: 100_000.0,
            top: 20,
            sister_cap: 2,
            min_ideal_score: 0.0,
            avg_y: -55.0,
            tier: 3.0,
            trial_spawner: 80.0,
        };
        let Some(path) = path else {
            return Ok(config);
        };
        let data = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let input: Value = toml::from_str(&data).map_err(|e| format!("{path}: {e}"))?;
        for (key, value) in input.as_object().ok_or("expected config table")? {
            match key.as_str() {
                "top" => config.top = positive(value, key)?,
                "sister_cap" => config.sister_cap = positive(value, key)?,
                "min_ideal_score" => {
                    config.min_ideal_score = number(value, key)?;
                    if !(0.0..=100.0).contains(&config.min_ideal_score) {
                        return Err("min_ideal_score must be 0..=100".into());
                    }
                }
                "d0" => {
                    config.d0 = number(value, key)?;
                    if config.d0 <= 0.0 {
                        return Err("d0 must be positive".into());
                    }
                }
                "w" => {
                    for (name, weight) in value.as_object().ok_or("expected [w] table")? {
                        let i = CATEGORIES
                            .iter()
                            .position(|c| c.name() == name)
                            .ok_or_else(|| format!("unknown weight {name}"))?;
                        config.w[i] = number(weight, name)?;
                        if config.w[i] < 0.0 {
                            return Err(format!("negative weight {name}"));
                        }
                    }
                }
                "jackpot" => {
                    let thresholds = value.as_object().ok_or("expected [jackpot] table")?;
                    for (name, threshold) in thresholds {
                        let n = number(threshold, name)?;
                        match name.as_str() {
                            "avg_y" => config.avg_y = n,
                            "tier" => config.tier = n,
                            "trial_spawner" => config.trial_spawner = n,
                            _ => return Err(format!("unknown jackpot threshold {name}")),
                        }
                    }
                }
                _ => return Err(format!("unknown rank key {key}")),
            }
        }
        Ok(config)
    }
}

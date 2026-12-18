use super::{Config, Seed, hub::Point};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Category {
    Witch,
    Monument,
    Trial,
    Fortress,
    LowY,
    Slime,
    Geode,
    BiomeDisc,
}
use Category::*;

pub(super) const CATEGORIES: [Category; 8] = [
    Witch, Monument, Trial, Fortress, LowY, Slime, Geode, BiomeDisc,
];

impl Category {
    pub(super) fn name(self) -> &'static str {
        match self {
            Witch => "witch",
            Monument => "monument",
            Trial => "trial",
            Fortress => "fortress",
            LowY => "low_y",
            Slime => "slime",
            Geode => "geode",
            BiomeDisc => "biome_disc",
        }
    }

    // Larger always means better, including for the empirical distribution.
    fn merit(self, value: f64) -> f64 {
        if self == LowY { -value } else { value }
    }
}

pub(super) struct Sample {
    category: Category,
    value: f64,
    q: f64,
    distance: f64,
}

fn pair(point: &Value) -> Option<Point> {
    match point.as_array()?.as_slice() {
        [x, z] | [x, _, z] => Some([x.as_f64()?, z.as_f64()?]),
        _ => None,
    }
}

fn position(hit: &Value) -> Option<Point> {
    Some([hit["x"].as_f64()?, hit["z"].as_f64()?])
}

fn distance([x, z]: Point) -> f64 {
    x.hypot(z)
}

fn nearest(hit: &Value) -> Option<f64> {
    hit["members"]
        .as_array()?
        .iter()
        .filter_map(|m| pair(m).or_else(|| position(m)))
        .map(distance)
        .min_by(f64::total_cmp)
}

fn afk_y(point: &Value) -> Option<f64> {
    match point.as_array().map(Vec::as_slice) {
        Some([_, y, _]) => y.as_f64(),
        _ => point["y"].as_f64(),
    }
}

fn witch_quality(volume: f64, y: Option<f64>) -> f64 {
    let vol_q = (volume / 1764.0).clamp(0.0, 1.0) * 0.90;
    let y_bonus = if volume >= 1764.0 {
        y.map_or(0.0, |y| ((80.0 - y) / 144.0).clamp(0.0, 1.0) * 0.10)
    } else {
        0.0
    };
    (vol_q + y_bonus).clamp(0.0, 1.0)
}

fn monument_quality(tier: f64, radius: Option<f64>) -> f64 {
    if tier >= 3.0 {
        let t = radius.map_or(0.0, |r| ((128.0 - r) / 64.0).clamp(0.0, 1.0));
        0.85 + 0.15 * t
    } else if tier >= 2.0 {
        let t = radius.map_or(0.0, |r| ((160.0 - r) / 32.0).clamp(0.0, 1.0));
        0.30 + 0.40 * t
    } else {
        0.0
    }
}

fn lowy_quality(avg_y: f64) -> f64 {
    ((-40.0 - avg_y) / 18.0).clamp(0.0, 1.0).powf(1.5)
}

fn fortress_quality(crossroads: f64, chain: Option<f64>) -> f64 {
    if crossroads > 5.0 {
        (0.50 + 0.50 * ((crossroads - 5.0) / 5.0).clamp(0.0, 1.0)).clamp(0.0, 1.0)
    } else {
        let base = (crossroads / 5.0).clamp(0.0, 1.0) * 0.45;
        let chain_bonus = if crossroads >= 5.0 {
            chain.map_or(0.0, |c| ((c - 1.0) / 4.0).clamp(0.0, 1.0) * 0.05)
        } else {
            0.0
        };
        (base + chain_bonus).clamp(0.0, 1.0)
    }
}

impl Seed {
    fn add(&mut self, category: Category, value: f64, quality: f64, distance: f64) {
        let q = quality.clamp(0.0, 1.0);
        let best = &mut self.best[category as usize];
        *best = best.max(category.merit(value));
        let best_q = &mut self.best_q[category as usize];
        *best_q = best_q.max(q);
        self.samples.push(Sample {
            category,
            value,
            q,
            distance,
        });
    }

    pub(super) fn observe(&mut self, hit: &Value) {
        if let Some(members) = hit["members"].as_array() {
            self.members.extend(members.iter().filter_map(pair));
        }
        let d = position(hit)
            .map(distance)
            .or_else(|| nearest(hit))
            .or_else(|| pair(&hit["center"]).map(distance))
            .unwrap_or(0.0);
        if let Some(volume) = hit["volume"].as_f64() {
            let afk = pair(&hit["afk"]).or_else(|| position(&hit["afk"]));
            let q = witch_quality(volume, afk_y(&hit["afk"]));
            self.add(Witch, volume, q, afk.map_or(d, distance));
        }
        // Tier scores only full quads; a 2- or 3-monument subset is not an L2/L3 farm.
        if let Some(tier) = hit["tier"].as_f64()
            && hit["subset"].is_null()
        {
            let radius = hit["radius"].as_f64();
            if tier >= self.best[Monument as usize] {
                let r = radius.unwrap_or(f64::INFINITY);
                self.monument_radius = if tier > self.best[Monument as usize] {
                    r
                } else {
                    self.monument_radius.min(r)
                };
            }
            self.add(Monument, tier, monument_quality(tier, radius), d);
        }
        if let Some(y) = hit["avg_y"].as_f64() {
            self.add(LowY, y, lowy_quality(y), d);
        }
        if let Some(crossroads) = hit["crossroads"].as_f64() {
            let q = fortress_quality(crossroads, hit["chain"].as_f64());
            self.add(Fortress, crossroads, q, d);
        }
        for (category, key, scale) in [(Slime, "chunks", 30.0), (Geode, "geodes", 20.0)] {
            if let Some(value) = hit[key].as_f64() {
                self.add(category, value, value / scale, d);
            }
        }
        if let Some(biomes) = hit["biomes"].as_array()
            && let Some(radius) = hit["radius"].as_f64()
        {
            let quality = hit["coverage"].as_f64().unwrap_or(radius / 128.0);
            self.add(BiomeDisc, radius, quality, d);
            if hit["y"].as_f64().is_some_and(|y| y <= -40.0)
                && biomes.iter().any(|name| name == "river")
            {
                self.river = self.river.max(radius);
            }
        }
    }

    pub(super) fn confirm(&mut self, stagec: &Value) {
        // Missing keys identify legacy confirmations. Explicit null means incomplete.
        let total = &stagec["total"];
        let towers = total
            .get("effective_trial_spawner")
            .unwrap_or(&total["trial_spawner"]);
        if let Some(count) = towers.as_f64() {
            self.add(Trial, count, count / 80.0, nearest(stagec).unwrap_or(0.0));
        }
    }
}

pub(super) fn score(seeds: &mut [Seed], config: &Config) {
    let total = seeds.len() as f64;
    let active_weight: f64 = CATEGORIES
        .iter()
        .filter(|&&c| seeds.iter().any(|s| s.best[c as usize].is_finite()))
        .map(|&c| config.w[c as usize])
        .sum();
    let mut raw_scores = vec![0.0; seeds.len()];
    let mut raw_ideals = vec![0.0; seeds.len()];
    for category in CATEGORIES {
        let i = category as usize;
        let mut population: Vec<_> = seeds
            .iter()
            .map(|seed| seed.best[i])
            .filter(|v| v.is_finite())
            .collect();
        if population.is_empty() {
            continue;
        }
        population.sort_unstable_by(f64::total_cmp);
        let share = if active_weight > 0.0 {
            100.0 * config.w[i] / active_weight
        } else {
            0.0
        };
        for (idx, seed) in seeds.iter_mut().enumerate() {
            if !seed.best[i].is_finite() {
                continue;
            }
            let mut winner = None;
            for sample in seed.samples.iter().filter(|s| s.category == category) {
                let Sample {
                    value, q, distance, ..
                } = *sample;
                let merit = category.merit(value);
                let worse = population.partition_point(|&v| v < merit);
                let p = (population.len() - worse) as f64 / total;
                let d = 0.25 + 0.75 / (1.0 + (distance / config.d0).powf(1.5));
                let ideal_score = share * q;
                let score = ideal_score * d;
                let key = (score, ideal_score, merit, q, d);
                if winner.as_ref().is_none_or(|(best, _)| key > *best) {
                    winner = Some((key, p));
                }
            }
            if let Some(((score, ideal_score, merit, q, d), p)) = winner {
                raw_ideals[idx] += config.w[i] * q;
                raw_scores[idx] += config.w[i] * q * d;
                let value = category.merit(merit);
                seed.row["categories"][category.name()] = json!({
                    "value": value,
                    "q": q,
                    "p": p,
                    "d": d,
                    "ideal_score": ideal_score,
                    "score": score,
                });
            }
        }
    }
    if active_weight > 0.0 {
        for (idx, seed) in seeds.iter_mut().enumerate() {
            seed.ideal_score = 100.0 * raw_ideals[idx] / active_weight;
            seed.score = 100.0 * raw_scores[idx] / active_weight;
        }
    }
}

mod config;
mod hub;
mod score;

use config::Config;
use score::{Category::*, Sample};
use serde_json::{Value, json};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};

const USAGE: &str = "mc-seed-finder rank --in FILE [--in FILE ...] [--config rank.toml] [--top K] [--min-ideal-score N] [--out FILE]";
const MISSING: f64 = f64::NEG_INFINITY;

struct Seed {
    id: i64,
    row: Value,
    samples: Vec<Sample>,
    best: [f64; 8],
    best_q: [f64; 8],
    members: Vec<hub::Point>,
    monument_radius: f64,
    river: f64,
    hub: f64,
    score: f64,
    ideal_score: f64,
    tags: Vec<&'static str>,
}

// Preserve distinct metadata keys from each input, including nested "in"
// fields. Later lines replace a conflicting scalar or array.
fn merge_fields(dst: &mut Value, src: Value) {
    match (dst, src) {
        (Value::Object(dst), Value::Object(src)) => {
            for (key, value) in src {
                merge_fields(dst.entry(key).or_insert(Value::Null), value);
            }
        }
        (dst, value) => *dst = value,
    }
}

impl Seed {
    fn new(id: i64) -> Self {
        Self {
            id,
            row: json!({"seed":id,"matches":[]}),
            samples: Vec::new(),
            best: [MISSING; 8],
            best_q: [MISSING; 8],
            members: Vec::new(),
            monument_radius: f64::INFINITY,
            river: MISSING,
            hub: MISSING,
            score: 0.0,
            ideal_score: 0.0,
            tags: Vec::new(),
        }
    }

    fn merge(&mut self, mut line: Value) -> Result<(), String> {
        let hits = line["matches"].as_array_mut().ok_or("expected matches")?;
        for hit in hits.drain(..) {
            if !hit.is_object() {
                return Err("expected match object".into());
            }
            if !self.row["matches"].as_array().unwrap().contains(&hit) {
                self.observe(&hit);
                self.row["matches"].as_array_mut().unwrap().push(hit);
            }
        }
        self.confirm(&line["stagec"]);
        line.as_object_mut().unwrap().remove("matches");
        merge_fields(&mut self.row, line);
        Ok(())
    }

    fn axes(&self) -> [f64; 6] {
        let best = self.best;
        [
            self.best_q[Witch as usize],
            best[LowY as usize],
            best[Trial as usize],
            self.best_q[Monument as usize],
            best[Fortress as usize],
            self.hub,
        ]
    }
}

fn read(inputs: &[&str]) -> Result<Vec<Seed>, String> {
    let mut seeds = BTreeMap::new();
    for path in inputs {
        let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
        for (i, line) in BufReader::new(file).lines().enumerate() {
            let location = format!("{path}:{}", i + 1);
            let line = line.map_err(|e| format!("{location}: {e}"))?;
            if line.trim().is_empty() {
                continue;
            }
            let hit: Value = serde_json::from_str(&line).map_err(|e| format!("{location}: {e}"))?;
            let id = hit["seed"]
                .as_i64()
                .ok_or_else(|| format!("{location}: expected i64 seed"))?;
            seeds
                .entry(id)
                .or_insert_with(|| Seed::new(id))
                .merge(hit)
                .map_err(|e| format!("{location}: {e}"))?;
        }
    }
    Ok(seeds.into_values().collect())
}

fn compare<const N: usize>(a: &[f64; N], b: &[f64; N]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.total_cmp(y))
        .find(|order| !order.is_eq())
        .unwrap_or(Ordering::Equal)
}

fn pareto(seeds: &[Seed]) -> Vec<bool> {
    // A strict dominator must sort earlier. Keep only distinct frontier
    // vectors for comparisons, but tag every seed tied on all six axes.
    let mut selected = vec![false; seeds.len()];
    let mut order: Vec<_> = seeds
        .iter()
        .map(Seed::axes)
        .enumerate()
        .filter(|(_, axes)| *axes != [MISSING; 6])
        .collect();
    order.sort_unstable_by(|(_, a), (_, b)| compare(b, a));
    let mut frontier: Vec<[f64; 6]> = Vec::new();
    for (index, axes) in order {
        if frontier.last() != Some(&axes) {
            if frontier.iter().any(|v| (0..6).all(|i| v[i] >= axes[i])) {
                continue;
            }
            frontier.push(axes);
        }
        selected[index] = true;
    }
    selected
}

fn sister_limit(cap: usize) -> impl FnMut(&Seed) -> bool {
    let mut sisters = HashMap::new();
    move |seed| {
        if seed.tags.contains(&"jackpot") {
            return true;
        }
        let count = sisters.entry(seed.id & 0xffff_ffff_ffff).or_insert(0);
        *count += 1;
        *count <= cap
    }
}

const BUCKETS: [&str; 6] = [
    "overall",
    "ultra_low_y",
    "max_trial",
    "best_monument",
    "compact_hub",
    "lowy_river",
];

fn bucket(seed: &Seed, name: &str) -> [f64; 2] {
    match name {
        "overall" => [seed.score, 0.0],
        "ultra_low_y" => [seed.best[LowY as usize], 0.0],
        "max_trial" => [seed.best[Trial as usize], 0.0],
        "best_monument" => [seed.best[Monument as usize], -seed.monument_radius],
        "compact_hub" => [seed.hub, 0.0],
        "lowy_river" => [seed.river, 0.0],
        _ => unreachable!(),
    }
}

fn rank(seeds: &mut Vec<Seed>, config: &Config) -> String {
    for seed in seeds.iter_mut() {
        seed.row["categories"] = json!({});
        seed.row["buckets"] = json!({});
    }
    score::score(seeds, config);
    seeds.sort_unstable_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.ideal_score.total_cmp(&a.ideal_score))
            .then(a.id.cmp(&b.id))
    });

    for seed in seeds.iter_mut() {
        seed.hub = hub::radius(&mut seed.members).map_or(MISSING, |r| -r);
        if -seed.best[LowY as usize] <= config.avg_y
            || seed.best[Monument as usize] >= config.tier
            || seed.best[Trial as usize] >= config.trial_spawner
        {
            seed.tags.push("jackpot");
        }
    }
    if config.min_ideal_score > 0.0 {
        seeds.retain(|s| s.tags.contains(&"jackpot") || s.ideal_score >= config.min_ideal_score);
    }
    // Compute dominance over all seeds, then cap the frontier in score order.
    let mut admit = sister_limit(config.sister_cap);
    let frontier = pareto(seeds);
    for (seed, selected) in seeds.iter_mut().zip(frontier) {
        if selected && admit(seed) {
            seed.tags.push("pareto");
        }
    }

    let mut counts = String::new();
    for name in BUCKETS {
        let mut eligible: Vec<_> = seeds
            .iter_mut()
            .filter(|s| bucket(s, name)[0] != MISSING)
            .collect();
        // Stable ties retain the global score and signed seed order.
        eligible.sort_by(|a, b| compare(&bucket(b, name), &bucket(a, name)));
        let mut admit = sister_limit(config.sister_cap);
        let mut count = 0;
        for seed in eligible.into_iter().filter(|s| admit(s)).take(config.top) {
            count += 1;
            seed.row["buckets"][name] = json!(count);
            seed.tags.push(name);
        }
        counts.push_str(&format!(" {name}={count}"));
    }
    seeds.retain(|s| !s.tags.is_empty());
    counts
}

#[cfg(unix)]
fn default_path() -> Result<PathBuf, String> {
    // SAFETY: localtime_r writes into a valid tm and we check its result.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return Err("cannot read local time".into());
        }
        tm
    };
    Ok(PathBuf::from(format!(
        "out/{:04}{:02}{:02}-{:02}{:02}{:02}-rank/L4_godseeds.jsonl",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )))
}

// shortcut: no local time off Unix, so rank needs --out there; add localtime_s when a Windows user needs the default path
#[cfg(not(unix))]
fn default_path() -> Result<PathBuf, String> {
    Err("local time needs Unix; pass --out".into())
}

fn write(path: &Path, seeds: &mut [Seed]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = BufWriter::new(File::create_new(path)?);
    for seed in seeds {
        seed.row["score"] = json!(seed.score);
        seed.row["ideal_score"] = json!(seed.ideal_score);
        seed.row["tags"] = json!(seed.tags);
        serde_json::to_writer(&mut out, &seed.row)?;
        writeln!(out)?;
    }
    out.flush()
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{USAGE}");
        println!("Rank search hits and confirmed trials. K defaults to 20 per bucket.");
        println!("Use a new output file. Default: out/YYYYMMDD-HHMMSS-rank/L4_godseeds.jsonl");
        return Ok(());
    }
    let mut inputs = Vec::new();
    let mut config = None;
    let mut top = None;
    let mut min_ideal_score = None;
    let mut out = None;
    let mut args = args.iter().map(String::as_str);
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .filter(|s| !s.starts_with("--") && !s.is_empty())
            .ok_or_else(|| format!("missing value for {flag}"))?;
        match flag {
            "--in" => inputs.push(value),
            "--config" if config.is_none() => config = Some(value),
            "--top" if top.is_none() => top = Some(value),
            "--min-ideal-score" if min_ideal_score.is_none() => min_ideal_score = Some(value),
            "--out" if out.is_none() => out = Some(PathBuf::from(value)),
            _ => return Err(format!("unexpected argument {flag:?}")),
        }
    }
    if inputs.is_empty() {
        return Err(USAGE.into());
    }
    let mut config = Config::load(config)?;
    if let Some(k) = top {
        config.top = k.parse().ok().filter(|&n| n > 0).ok_or("invalid --top")?;
    }
    if let Some(m) = min_ideal_score {
        config.min_ideal_score = m
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))
            .ok_or("invalid --min-ideal-score")?;
    }
    let mut seeds = read(&inputs)?;
    let read = seeds.len();
    let counts = rank(&mut seeds, &config);
    let path = out.map_or_else(default_path, Ok)?;
    write(&path, &mut seeds).map_err(|e| format!("{}: {e}", path.display()))?;
    eprintln!("read={read} kept={}{counts}", seeds.len());
    Ok(())
}

mod map_layers;
mod pool;
mod preset;
mod rank;
mod scout;
mod search;

use biome::{Biome, Noise, Tree};
use engine::Engine;
use serde_json::{Value, json};
use spec::Area;
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    path::Path,
    process::{self, ExitCode},
    str::FromStr,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{}", message.replace(['\r', '\n'], " "));
            ExitCode::from(2)
        }
    }
}

fn strip_backend_flag(
    raw: impl IntoIterator<Item = String>,
) -> Result<(Option<String>, Vec<String>), String> {
    let mut backend = None;
    let mut rest = Vec::new();
    let mut iter = raw.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "--backend" {
            if backend.is_some() {
                return Err("duplicate --backend".into());
            }
            let value = iter
                .next()
                .ok_or_else(|| "missing value for --backend".to_string())?;
            backend = Some(value);
        } else if let Some(value) = arg.strip_prefix("--backend=") {
            if backend.is_some() {
                return Err("duplicate --backend".into());
            }
            backend = Some(value.to_string());
        } else {
            rest.push(arg);
        }
    }
    Ok((backend, rest))
}

fn run() -> Result<(), String> {
    let (backend_flag, args) = strip_backend_flag(env::args().skip(1))?;
    let requested_backend = engine::backend::requested_from_env_and_flag(backend_flag.as_deref())?;
    if let [command, rest @ ..] = args.as_slice()
        && command == "pool"
    {
        return pool::run(rest, requested_backend);
    }
    let active_backend = engine::backend::resolve(requested_backend)?;
    engine::backend::set_active(active_backend);
    if let [command, rest @ ..] = args.as_slice()
        && command == "scout"
    {
        return scout::run(rest);
    }
    let usage = "expected [--backend auto|scalar|simd|gpu|hybrid] check <spec|--preset NAME>, search <spec|--preset NAME> [--matches] [--checkpoint PATH] [--top K] [--progress SECS] [--live], locate <spec|--preset NAME> --seed <seed>, presets, biome --version V --seed S [--dimension overworld|nether] --at X,Y,Z [--at X,Y,Z ...], scout <biomes|calcite|caves|veins> (see scout --help), scout all, rank (see rank --help) or pool <quad-huts|trial-quads|monument-quads|join|seeds> (see pool --help). K and SECS must be positive integers. With --live, --top or --progress, search logs hits and progress (default 10 s) to stderr. elapsed_s and since_last_s restart on resume.";
    if let [command, rest @ ..] = args.as_slice()
        && command == "presets"
    {
        if rest.is_empty() || rest == ["--help"] {
            return output(io::stdout().lock().write_all(preset::list().as_bytes()));
        }
        return Err("usage: mc-seed-finder presets".into());
    }
    if let [command, rest @ ..] = args.as_slice()
        && command == "rank"
    {
        return rank::run(rest);
    }
    if let [command, rest @ ..] = args.as_slice()
        && command == "biome"
    {
        return run_biome(rest);
    }
    if let [command, rest @ ..] = args.as_slice()
        && command == "map"
    {
        return run_map(rest);
    }
    if let [command, rest @ ..] = args.as_slice()
        && command == "tui"
    {
        return run_tui(rest);
    }
    let [command, rest @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    if !matches!(command.as_str(), "check" | "search" | "locate") {
        return Err(usage.into());
    }
    let (spec_text, spec_path, extra): (String, &Path, &[String]) = match rest {
        [flag, name, tail @ ..] if flag == "--preset" => {
            (preset::get(name)?.toml.to_owned(), Path::new("."), tail)
        }
        [flag, tail @ ..] if flag.starts_with("--preset=") => {
            let name = &flag["--preset=".len()..];
            (preset::get(name)?.toml.to_owned(), Path::new("."), tail)
        }
        [path, tail @ ..] if !path.starts_with("--") => (
            fs::read_to_string(path).map_err(|e| e.to_string())?,
            Path::new(path),
            tail,
        ),
        _ => return Err(usage.into()),
    };
    let spec = spec::parse(&spec_text)?;
    match (command.as_str(), extra) {
        ("check", []) => {
            for condition in &spec.condition {
                if let spec::Condition::BiomeDisc(disc) = condition {
                    engine::biome_disc::Disc::new(disc, &spec.version)?;
                }
            }
            println!(
                "ok: {} condition(s), version {}",
                spec.condition.len(),
                spec.version
            );
        }
        ("search", flags) => search::run(&spec, spec_path, flags, usage)?,
        ("locate", [flag, seed]) if flag == "--seed" => {
            let seed = seed.parse().map_err(|_| "invalid seed")?;
            let engine = Engine::new(&spec)?;
            let mut out = io::stdout().lock();
            for (index, hit) in engine.locate(seed) {
                let line = locate_line(&spec, index, hit);
                output(writeln!(out, "{line}"))?;
            }
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}

/// One object shared by `locate` and `search --matches`.
fn locate_line(spec: &spec::Spec, index: usize, hit: engine::Match) -> Value {
    let mut line = json!(hit);
    line["condition"] = spec.condition[index]
        .id()
        .map_or_else(|| json!(index), |id| json!(id));
    if matches!(spec.condition[index], spec::Condition::BiomeDisc(_)) {
        line["unverified"] = json!(["voronoi"]);
        return line;
    }
    if let spec::Condition::FortressCrossroads { biome, .. } = &spec.condition[index] {
        line["unverified"] = if biome.is_some() {
            json!(["height", "voronoi"])
        } else {
            json!(["height"])
        };
        return line;
    }
    if matches!(hit, engine::Match::SlimeCluster { .. }) {
        return line;
    }
    // Chambers sample the start piece at its generated Y, before jigsaw expansion.
    if matches!(&spec.condition[index], spec::Condition::StructureCluster { structure, .. }
        if structure == "trial_chambers")
    {
        line["unverified"] = if spec.biome_check {
            json!(["jigsaw"])
        } else {
            json!(["biome", "jigsaw"])
        };
        return line;
    }
    // biomes_present samples at y, so the real surface is what stays unchecked.
    let biomes = matches!(spec.condition[index], spec::Condition::BiomesPresent { .. });
    let unverified = if matches!(hit, engine::Match::GeodeCluster(_)) {
        "terrain"
    } else if spec.biome_check || biomes {
        "surface"
    } else {
        "biome"
    };
    line["unverified"] = json!([unverified]);
    line
}

fn parse_at(value: &str) -> Result<[i32; 3], &'static str> {
    let mut parts = value.split(',');
    let mut point = [0; 3];
    for coord in &mut point {
        *coord = parts
            .next()
            .ok_or("invalid --at")?
            .parse()
            .map_err(|_| "invalid --at")?;
    }
    if parts.next().is_some() {
        return Err("invalid --at");
    }
    Ok(point)
}

fn run_biome(args: &[String]) -> Result<(), String> {
    let mut version = None;
    let mut seed = None;
    let mut dimension = None;
    let mut points = Vec::new();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--version" if version.is_none() => {
                version = Some(args.next().ok_or("missing --version")?)
            }
            "--seed" if seed.is_none() => {
                seed = Some(
                    args.next()
                        .ok_or("invalid seed")?
                        .parse()
                        .map_err(|_| "invalid seed")?,
                );
            }
            "--dimension" if dimension.is_none() => {
                dimension = Some(args.next().ok_or("missing --dimension")?.as_str());
            }
            "--at" => points.push(parse_at(args.next().ok_or("invalid --at")?)?),
            _ => return Err(format!("unexpected argument {flag:?}")),
        }
    }
    let version = version.ok_or("missing --version")?;
    let tree =
        Tree::for_version(version).ok_or_else(|| format!("unsupported version {version:?}"))?;
    let seed = seed.ok_or("missing --seed")?;
    if points.is_empty() {
        return Err("missing --at X,Y,Z".into());
    }
    let sample: Box<dyn Fn(i32, i32, i32) -> &'static str> = match dimension {
        None | Some("overworld") => {
            let noise = Noise::new(seed);
            Box::new(move |x, y, z| tree.biome(&noise.climate(x, y, z)).name())
        }
        Some("nether") => {
            let nether = nether::Nether::new(seed);
            Box::new(move |x, _, z| nether.biome(x, z))
        }
        Some(other) => return Err(format!("unknown dimension {other:?}")),
    };
    let mut out = io::stdout().lock();
    for [x, y, z] in points {
        let [qx, qy, qz] = [x, y, z].map(|v| v.div_euclid(4));
        let name = sample(qx, qy, qz);
        output(writeln!(
            out,
            r#"{{"x":{x},"y":{y},"z":{z},"biome":"{name}"}}"#
        ))?;
    }
    Ok(())
}

/// Parses `a<sep>b`, e.g. `0,0` or `512x512`.
fn parse_pair<T: FromStr>(value: &str, sep: char) -> Option<(T, T)> {
    let (a, b) = value.split_once(sep)?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn run_map(args: &[String]) -> Result<(), String> {
    let mut tree = None;
    let mut seed = None;
    let mut center: (i32, i32) = (0, 0);
    let mut size = (512, 512);
    let mut scale: i32 = 16;
    let mut y: i32 = 64;
    let mut out = None;
    let mut ids = None;
    let mut no_huts = false;
    let mut layers = None;
    let mut nether = false;
    let mut afk = None;
    let mut args = args.iter();
    // Each flag is checked as it is read, so the first bad argument wins.
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--version" => {
                let version = args.next().ok_or("missing --version")?;
                tree = Some(
                    Tree::for_version(version)
                        .ok_or_else(|| format!("unsupported version {version:?}"))?,
                );
            }
            "--seed" => {
                seed = Some(
                    args.next()
                        .and_then(|v| v.parse::<i64>().ok())
                        .ok_or("invalid seed")?,
                );
            }
            "--center" => {
                center = args
                    .next()
                    .and_then(|v| parse_pair::<i32>(v, ','))
                    .ok_or("invalid --center: use X,Z")?;
            }
            "--size" => {
                size = args
                    .next()
                    .and_then(|v| parse_pair::<u32>(v, 'x'))
                    .filter(|&(w, h)| (1..=4096).contains(&w) && (1..=4096).contains(&h))
                    .ok_or("invalid --size: each side 1..=4096")?;
            }
            "--scale" => {
                scale = args
                    .next()
                    .and_then(|v| v.parse::<i32>().ok())
                    .filter(|&s| matches!(s, 4 | 16 | 64 | 256))
                    .ok_or("invalid --scale: use 4, 16, 64 or 256")?;
            }
            "--y" => {
                y = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("invalid --y")?;
            }
            "--out" => {
                let path = args.next().ok_or("missing --out")?;
                if !matches!(
                    Path::new(path).extension().and_then(|e| e.to_str()),
                    Some("png" | "ppm")
                ) {
                    return Err("invalid --out: use .png or .ppm".into());
                }
                out = Some(path.clone());
            }
            "--ids" => ids = Some(args.next().ok_or("missing --ids")?.clone()),
            "--no-huts" => no_huts = true,
            "--layers" => {
                layers = Some(map_layers::Layers::parse(
                    args.next().ok_or("missing --layers")?,
                )?);
            }
            "--dimension" => {
                nether = match args.next().map(String::as_str) {
                    Some("overworld") => false,
                    Some("nether") => true,
                    _ => return Err("invalid --dimension: use overworld or nether".into()),
                };
            }
            "--afk" => {
                afk = Some(
                    args.next()
                        .and_then(|v| parse_pair::<i32>(v, ','))
                        .map(|(x, z)| [x, z])
                        .ok_or("invalid --afk: use X,Z")?,
                );
            }
            _ => return Err(format!("unexpected argument {flag:?}")),
        }
    }
    let tree = tree.ok_or("missing --version")?;
    let seed = seed.ok_or("missing --seed")?;
    if let Some(layers) = &layers {
        layers.check(nether)?;
    }
    let path = match out {
        Some(path) => path,
        None => map::default_out(seed)?,
    };
    let (w, h) = size;
    let view = map::View::centred(center.0, center.1, w, h, scale, y)?;
    let (min, max) = view.area()?;
    let area = Area { min, max };
    let (huts, biomes) = if nether {
        (Vec::new(), map::nether_biomes(seed, &view))
    } else {
        (
            engine::huts_in(seed, Some(tree), area),
            map::biomes(seed, tree, &view),
        )
    };
    let drawn: &[[i32; 2]] = if no_huts { &[] } else { &huts };
    let rgb = map::rgb(&view, &biomes, drawn);
    let png = Path::new(&path).extension().and_then(|e| e.to_str()) == Some("png");
    let bytes = if png {
        map::encode_png(w, h, &rgb)
    } else {
        map::encode_ppm(w, h, &rgb)
    };
    if let Some(dir) = Path::new(&path).parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let names = match &ids {
        Some(ids_path) => {
            let grid: Vec<u8> = biomes.iter().map(|b| b.0).collect();
            if let Some(dir) = Path::new(ids_path).parent() {
                fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            fs::write(ids_path, &grid).map_err(|e| e.to_string())?;
            let name = |id: u8| {
                if nether {
                    map::NETHER_BIOMES
                        .iter()
                        .find(|(i, _)| *i == id)
                        .map_or("unknown", |(_, n)| n)
                } else {
                    Biome(id).name()
                }
            };
            let present: BTreeMap<String, &str> =
                grid.iter().map(|&id| (id.to_string(), name(id))).collect();
            format!(r#","biomes":{}"#, json!(present))
        }
        None => String::new(),
    };
    let layers = match &layers {
        Some(layers) => layers.json(seed, tree, &view, &huts, afk)?,
        None => String::new(),
    };
    let mut stdout = io::stdout().lock();
    output(writeln!(
        stdout,
        r#"{{"path":{},"width":{w},"height":{h},"scale":{scale},"x0":{},"z0":{},"y":{y},"huts":{}{names}{layers}}}"#,
        json!(&path),
        view.x0,
        view.z0,
        json!(huts)
    ))
}

/// `tui [SPEC.toml] [--version V --seed S] [--frame WxH] [--keys "TOKENS"] [--wait]`
fn run_tui(args: &[String]) -> Result<(), String> {
    let mut spec_path = None;
    let mut version = None;
    let mut seed = None;
    let mut frame = None;
    let mut keys = None;
    let mut wait = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" if version.is_none() => {
                version = Some(args.next().ok_or("missing --version")?.clone())
            }
            "--seed" if seed.is_none() => {
                seed = Some(
                    args.next()
                        .and_then(|v| v.parse::<i64>().ok())
                        .ok_or("invalid seed")?,
                );
            }
            "--frame" if frame.is_none() => {
                frame = Some(
                    args.next()
                        .and_then(|v| parse_pair::<usize>(v, 'x'))
                        .filter(|&(w, h)| (1..=1000).contains(&w) && (1..=1000).contains(&h))
                        .ok_or("invalid --frame: use WxH, 1..=1000")?,
                );
            }
            "--keys" if keys.is_none() => keys = Some(args.next().ok_or("missing --keys")?.clone()),
            "--wait" if !wait => wait = true,
            path if spec_path.is_none() && !path.starts_with("--") => {
                spec_path = Some(path.to_string())
            }
            _ => return Err(format!("unexpected argument {arg:?}")),
        }
    }
    if frame.is_none() && (keys.is_some() || wait) {
        return Err("--keys and --wait need --frame WxH".into());
    }
    let start = match (spec_path, version, seed) {
        (Some(path), None, None) => tui::Start::Search(spec::parse(
            &fs::read_to_string(path).map_err(|e| e.to_string())?,
        )?),
        (None, Some(version), Some(seed)) => tui::Start::Map { version, seed },
        _ => return Err("tui needs SPEC.toml, or --version V --seed S".into()),
    };
    match frame {
        Some((w, h)) => {
            let keys = tui::parse_keys(keys.as_deref().unwrap_or(""))?;
            let text = tui::test_frame(start, w, h, &keys, wait)?;
            output(io::stdout().lock().write_all(text.as_bytes()))
        }
        None => tui::run_terminal(start),
    }
}

/// A closed stdout (e.g. `| head`) ends the run cleanly; other write errors are errors.
fn output(result: io::Result<()>) -> Result<(), String> {
    match result {
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => process::exit(0),
        other => other.map_err(|err| err.to_string()),
    }
}

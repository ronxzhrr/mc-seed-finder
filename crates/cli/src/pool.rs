use engine::{
    backend::{self, Backend},
    lattice,
    monument::{self, Tier},
    pool::{self, Joined, Record},
    quad, trial,
};
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
#[cfg(windows)]
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::{
    env,
    fs::{self, File},
    io::{self, BufReader, BufWriter, Write},
    ops::Range,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

const HUTS: &str = "out/pools/L0_witch.bin";
const TRIALS: &str = "out/pools/L0_trial.bin";
const MONUMENTS: &str = "out/pools/L0_monument.bin";
const JOINED: &str = "out/pools/L1_struct.jsonl";
// Infinity norm of the shortest nonzero vector in engine::lattice.
const JOIN_DIAMETER_LIMIT: i128 = 12_354_965;
const USAGE: &str = "mc-seed-finder pool <quad-huts|trial-quads> --radius R --hi A..B [--out FILE]
mc-seed-finder [--backend auto|scalar|simd|gpu|hybrid] pool monument-quads --radius R --hi A..B [--out FILE]
mc-seed-finder pool join --a FILE --ra RA --b FILE --rb RB [--out FILE]
mc-seed-finder pool seeds --in FILE [--limit N] [--out FILE]";

fn high_bits(value: &str) -> Option<Range<u32>> {
    let (start, end) = value.split_once("..")?;
    let range = start.parse().ok()?..end.parse().ok()?;
    (range.start <= range.end && range.end <= 1 << 28).then_some(range)
}

pub fn run(args: &[String], requested_backend: Backend) -> Result<(), String> {
    let Some((cmd, args)) = args.split_first() else {
        return Err(USAGE.into());
    };
    let allowed: &[&str] = match cmd.as_str() {
        "quad-huts" | "trial-quads" | "monument-quads" => &["--radius", "--hi"],
        "join" => &["--a", "--ra", "--b", "--rb"],
        "seeds" => &["--in", "--limit"],
        "--help" if args.is_empty() => &[],
        _ => return Err(USAGE.into()),
    };
    if cmd == "--help" || args == ["--help"] {
        println!("{USAGE}");
        println!("R is in blocks (0..=160 for monuments). A..B selects high 28 bits, excluding B.");
        println!("RA and RB are nonnegative integer radii in regions (512 blocks each).");
        println!("For a unique join offset, 2*(RA+RB) must be below {JOIN_DIAMETER_LIMIT}.");
        println!(
            "For monument-quads, --backend gpu uses macOS Metal or Linux CUDA; --backend hybrid splits CPU + GPU."
        );
        println!(
            "Use new output files. Defaults are {HUTS}, {TRIALS}, {MONUMENTS}, {JOINED}, and stdout."
        );
        return Ok(());
    }
    if cmd != "monument-quads" {
        let active = backend::resolve(requested_backend)?;
        backend::set_active(active);
    }
    let mut flags = std::collections::HashMap::new();
    let mut args = args.iter().map(String::as_str);
    while let Some(flag) = args.next() {
        if flag != "--out" && !allowed.contains(&flag) {
            return Err(format!("unexpected argument {flag:?}"));
        }
        let value = args
            .next()
            .filter(|s| !s.starts_with("--") && !s.is_empty())
            .ok_or_else(|| format!("missing value for {flag}"))?;
        if flags.insert(flag, value).is_some() {
            return Err(format!("duplicate {flag}"));
        }
    }
    let get = |name: &str| {
        flags
            .get(name)
            .copied()
            .ok_or_else(|| format!("missing {name}"))
    };
    let out = flags.get("--out").copied();
    if cmd == "join" {
        let radius = |name| {
            get(name)?
                .parse::<i64>()
                .ok()
                .filter(|&n| n >= 0)
                .ok_or_else(|| format!("invalid {name}"))
        };
        let (a, b) = (get("--a")?, get("--b")?);
        let (ra, rb) = (radius("--ra")?, radius("--rb")?);
        if 2 * (i128::from(ra) + i128::from(rb)) >= JOIN_DIAMETER_LIMIT {
            return Err(format!(
                "invalid --ra/--rb: 2*(ra+rb) must be below {JOIN_DIAMETER_LIMIT}"
            ));
        }
        let path = out.unwrap_or(JOINED);
        return atomic(Path::new(path), |writer| join(writer, a, ra, b, rb))
            .map_err(|e| format!("{path}: {e}"));
    }
    if cmd == "seeds" {
        let input = get("--in")?;
        let limit = flags
            .get("--limit")
            .map(|n| n.parse::<u64>())
            .transpose()
            .map_err(|_| "invalid --limit")?;
        if let Some(path) = out {
            return atomic(Path::new(path), |writer| seeds(writer, input, limit))
                .map_err(|e| format!("{path}: {e}"));
        }
        let mut writer = BufWriter::new(io::stdout().lock());
        return super::output(seeds(&mut writer, input, limit).and_then(|()| writer.flush()));
    }
    let monuments = cmd == "monument-quads";
    let radius = get("--radius")?
        .parse::<f64>()
        .ok()
        .filter(|&r| r >= 0.0 && r.is_finite() && (!monuments || r <= 160.0))
        .ok_or("invalid --radius")?;
    let Range { start, end } = high_bits(get("--hi")?).ok_or("invalid --hi A..B")?;
    let trials = cmd == "trial-quads";
    let path = out.unwrap_or(match cmd.as_str() {
        "monument-quads" => MONUMENTS,
        "trial-quads" => TRIALS,
        _ => HUTS,
    });
    let count = if monuments {
        write_monument_pool(Path::new(path), radius, start..end, requested_backend)?
    } else {
        write_pool(Path::new(path), radius, start..end, trials)
            .map_err(|e| format!("{path}: {e}"))?
    };
    super::output(writeln!(
        io::stdout().lock(),
        "{cmd} radius {radius} hi {start}..{end}: {count} bases"
    ))
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let mut part = self.0.as_os_str().to_os_string();
        part.push(".part");
        let _ = fs::remove_file(PathBuf::from(part));
    }
}

fn gpu_helper_meta() -> (&'static str, &'static str) {
    #[cfg(target_os = "macos")]
    {
        ("monument-quads-metal", "bash tools/metal/build.sh")
    }
    #[cfg(target_os = "windows")]
    {
        ("monument-quads-cuda.exe", "tools\\cuda\\build.cmd")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        ("monument-quads-cuda", "bash tools/cuda/build.sh")
    }
}

fn find_gpu_bin() -> Result<PathBuf, String> {
    let (bin_name, build_hint) = gpu_helper_meta();
    if let Ok(explicit) = env::var("MC_GPU_BIN") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Ok(path);
            }
            return Err(format!("MC_GPU_BIN={trimmed:?} does not exist"));
        }
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(bin_name);
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    let release = Path::new("target/release").join(bin_name);
    if release.is_file() {
        return Ok(release);
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(format!(
        "GPU helper {bin_name} not found; build it with `{build_hint}` or set MC_GPU_BIN=/path/to/{bin_name} (or use --backend auto|simd|scalar for pure CPU)"
    ))
}

fn hybrid_gpu_fraction() -> Result<f64, String> {
    let default = if cfg!(target_os = "macos") {
        0.26
    } else {
        0.85
    };
    match env::var("MC_GPU_SPLIT") {
        Ok(val) if !val.trim().is_empty() => {
            let frac: f64 = val
                .trim()
                .parse()
                .ok()
                .filter(|v: &f64| v.is_finite() && (0.0..=1.0).contains(v))
                .ok_or_else(|| "invalid MC_GPU_SPLIT: expected float in 0.0..=1.0".to_string())?;
            Ok(frac)
        }
        _ => Ok(default),
    }
}

fn compute_hybrid_split(hi: Range<u32>, gpu_frac: f64) -> u32 {
    let total = hi.end - hi.start;
    if total == 0 || gpu_frac <= 0.0 {
        return hi.end;
    }
    if gpu_frac >= 1.0 {
        return hi.start;
    }
    let mut gpu_hi = (f64::from(total) * gpu_frac).round() as u32;
    if total >= 2 {
        gpu_hi = gpu_hi.clamp(1, total - 1);
    } else {
        gpu_hi = gpu_hi.min(total);
    }
    hi.end - gpu_hi
}

fn unique_gpu_tmp(target: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("L0_monument");
    dir.join(format!(".{stem}.gpu.{}.{seq}.tmp", std::process::id()))
}

fn spawn_gpu_helper(
    gpu_bin: &Path,
    radius: f64,
    hi: Range<u32>,
    out_tmp: &Path,
) -> io::Result<Child> {
    Command::new(gpu_bin)
        .args([
            "--radius",
            &format!("{radius}"),
            "--hi",
            &format!("{}..{}", hi.start, hi.end),
            "--out",
        ])
        .arg(out_tmp)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
}

fn finish_gpu_helper(
    child: Child,
    out_tmp: &Path,
    writer: &mut BufWriter<&File>,
) -> io::Result<usize> {
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("GPU helper exited with {}", output.status)
        } else {
            format!("GPU helper failed: {stderr}")
        };
        return Err(io::Error::other(detail));
    }
    let meta = fs::metadata(out_tmp)?;
    if meta.len() % 16 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("GPU output length {} is not a multiple of 16", meta.len()),
        ));
    }
    let mut reader = File::open(out_tmp)?;
    io::copy(&mut reader, writer)?;
    Ok((meta.len() / 16) as usize)
}

fn write_monument_cpu_range(
    writer: &mut BufWriter<&File>,
    radius: f64,
    hi: Range<u32>,
) -> io::Result<usize> {
    let mut count = 0;
    for lo in (hi.start..hi.end).step_by(4096) {
        for (seed, r, tier) in monument::quad_bases(radius, lo..hi.end.min(lo + 4096)) {
            monument_record(seed, r, tier).write_to(writer)?;
            count += 1;
        }
    }
    Ok(count)
}

fn write_monument_pool(
    path: &Path,
    radius: f64,
    hi: Range<u32>,
    requested_backend: Backend,
) -> Result<usize, String> {
    match requested_backend {
        Backend::Auto | Backend::Scalar | Backend::Simd => {
            let active = backend::resolve(requested_backend)?;
            backend::set_active(active);
            atomic(path, |writer| write_monument_cpu_range(writer, radius, hi))
                .map_err(|e| format!("{}: {e}", path.display()))
        }
        Backend::Gpu => {
            let gpu_bin = find_gpu_bin()?;
            atomic(path, |writer| {
                let tmp = TempFile(unique_gpu_tmp(path));
                let child = spawn_gpu_helper(&gpu_bin, radius, hi, &tmp.0)?;
                finish_gpu_helper(child, &tmp.0, writer)
            })
            .map_err(|e| format!("{}: {e}", path.display()))
        }
        Backend::Hybrid => {
            let active = backend::resolve(Backend::Auto)?;
            backend::set_active(active);
            let gpu_bin = find_gpu_bin()?;
            let gpu_frac = hybrid_gpu_fraction()?;
            let split = compute_hybrid_split(hi.clone(), gpu_frac);
            atomic(path, |writer| {
                let gpu_task = if split < hi.end {
                    let tmp = TempFile(unique_gpu_tmp(path));
                    let child = spawn_gpu_helper(&gpu_bin, radius, split..hi.end, &tmp.0)?;
                    Some((child, tmp))
                } else {
                    None
                };
                let cpu_res = if hi.start < split {
                    write_monument_cpu_range(writer, radius, hi.start..split)
                } else {
                    Ok(0)
                };
                match (cpu_res, gpu_task) {
                    (Ok(cpu_count), Some((child, tmp))) => {
                        let gpu_count = finish_gpu_helper(child, &tmp.0, writer)?;
                        Ok(cpu_count + gpu_count)
                    }
                    (Ok(cpu_count), None) => Ok(cpu_count),
                    (Err(err), Some((mut child, _tmp))) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        Err(err)
                    }
                    (Err(err), None) => Err(err),
                }
            })
            .map_err(|e| format!("{}: {e}", path.display()))
        }
    }
}

fn monument_record(seed: i64, radius: f64, tier: Tier) -> Record {
    let score = (radius * 100.0).round() as u32;
    let meta = match tier {
        Tier::L3 => 3,
        Tier::L2 => 2,
    };
    Record {
        seed48: seed as u64,
        score,
        meta,
    }
}

fn read_pool(path: &str) -> io::Result<(Vec<Record>, Vec<i64>)> {
    let mut rows = Vec::new();
    let mut bases = Vec::new();
    for record in pool::records(BufReader::new(File::open(path)?)) {
        let row = record?;
        if row.seed48 >= 1 << 48 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid 48-bit base",
            ));
        }
        rows.push(row);
        bases.push(row.seed48 as i64);
    }
    Ok((rows, bases))
}

fn join(out: &mut impl Write, a: &str, ra: i64, b: &str, rb: i64) -> io::Result<()> {
    let (left, a_bases) = read_pool(a)?;
    let (right, b_bases) = read_pool(b)?;
    lattice::try_join(&a_bases, ra, &b_bases, rb, |family| {
        let (p, q) = (left[family.a], right[family.b]);
        let row = Joined {
            a: p.seed48,
            a_score: p.score,
            a_meta: p.meta,
            b: q.seed48,
            b_score: q.score,
            b_meta: q.meta,
            offset: family.offset,
            seeds: family.seed_count(ra, rb),
            ra,
            rb,
        };
        pool::write_json_line(out, &row)
    })
}

fn seeds(out: &mut impl Write, path: &str, mut limit: Option<u64>) -> io::Result<()> {
    let input = BufReader::new(File::open(path)?);
    if limit == Some(0) {
        return Ok(());
    }
    for row in pool::json_lines::<Joined>(input) {
        for seed in row?.expand()? {
            pool::write_json_line(out, &seed)?;
            if let Some(remaining) = &mut limit {
                *remaining -= 1;
                if *remaining == 0 {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn open_part_nofollow(part: &Path) -> io::Result<File> {
    File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW)
        .open(part)
}

#[cfg(unix)]
fn part_link_count(file: &File) -> io::Result<u64> {
    Ok(file.metadata()?.nlink())
}

#[cfg(windows)]
#[repr(C)]
struct FileTime {
    low_date_time: u32,
    high_date_time: u32,
}

#[cfg(windows)]
#[repr(C)]
struct ByHandleFileInformation {
    file_attributes: u32,
    creation_time: FileTime,
    last_access_time: FileTime,
    last_write_time: FileTime,
    volume_serial_number: u32,
    file_size_high: u32,
    file_size_low: u32,
    number_of_links: u32,
    file_index_high: u32,
    file_index_low: u32,
}

#[cfg(windows)]
fn file_info(file: &File) -> io::Result<ByHandleFileInformation> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(
            file: *mut std::ffi::c_void,
            info: *mut ByHandleFileInformation,
        ) -> i32;
    }
    let mut info = std::mem::MaybeUninit::<ByHandleFileInformation>::uninit();
    // SAFETY: `file` owns a valid Win32 handle and `info` is a valid out-pointer.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `GetFileInformationByHandle` succeeded and initialized `info`.
    Ok(unsafe { info.assume_init() })
}

#[cfg(windows)]
fn open_part_nofollow(part: &Path) -> io::Result<File> {
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(part)?;
    let info = file_info(&file)?;
    if info.file_attributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY) != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pool side file is not a regular file",
        ));
    }
    Ok(file)
}

#[cfg(windows)]
fn part_link_count(file: &File) -> io::Result<u64> {
    Ok(u64::from(file_info(file)?.number_of_links))
}

// Only publish a flushed, synced file. The format has no record count, so
// a cut-off file would look complete: write a side file and link it into
// place only after a full flush.
#[cfg(any(unix, windows))]
fn atomic<T>(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<&File>) -> io::Result<T>,
) -> io::Result<T> {
    // Fail early on a rerun, but don't leave an empty pool if the scan is interrupted.
    if path.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // Reuse an interrupted run's side file. Lock before truncating and keep
    // the lock through publication so another writer cannot corrupt the pool.
    let mut part = path.with_extension("part");
    if part == path {
        part = path.with_added_extension("part");
    }
    let file = open_part_nofollow(&part)?;
    file.try_lock()?;
    // A publish followed by an interruption can leave the side file linked
    // to a completed pool. Never truncate a published or unlinked file.
    if part_link_count(&file)? != 1 || path.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    file.set_len(0)?;
    let mut writer = BufWriter::new(&file);
    let written = write(&mut writer).and_then(|value| {
        writer.flush()?;
        file.sync_all()?;
        fs::hard_link(&part, path)?;
        // Published: the link count now refuses other writers. Windows locks are
        // mandatory, so readers of the new pool would fail while we hold it.
        file.unlock()?;
        Ok(value)
    });
    drop(writer);
    fs::remove_file(&part)?;
    drop(file);
    written
}

#[cfg(not(any(unix, windows)))]
fn atomic<T>(
    _path: &Path,
    _write: impl FnOnce(&mut BufWriter<&File>) -> io::Result<T>,
) -> io::Result<T> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "pool publication is unsupported on this platform",
    ))
}

fn write_pool(path: &Path, radius: f64, hi: Range<u32>, trial: bool) -> io::Result<usize> {
    atomic(path, |writer| {
        let rows: Box<dyn Iterator<Item = (i64, f64)>> = if trial {
            Box::new(trial::quad_bases(radius, hi))
        } else {
            let mut seeds = Vec::new();
            quad::quad_bases(radius, hi, |seed| seeds.push(seed));
            seeds.sort_unstable();
            Box::new(seeds.into_iter().map(|seed| (seed, quad::hut_radius(seed))))
        };
        let mut count = 0;
        for (seed, r) in rows {
            Record {
                seed48: seed as u64,
                score: (r * 100.0).round() as u32,
                meta: 0,
            }
            .write_to(&mut *writer)?;
            count += 1;
        }
        Ok(count)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn monument_meta_uses_unrounded_radius() {
        // Synthetic quad in chunks: (19,24), (32,21), (23,34), (32,32).
        // The first three define the circle, with squared sides 178, 116, 250.
        let r = 8.0 * (178.0_f64 * 116.0 * 250.0).sqrt() / 142.0;
        assert!(r > 128.0);
        let row = monument_record(0, r, monument::tier(r).unwrap());
        assert_eq!((row.score, row.meta), (12_800, 2));
        let tie = monument_record(0, 128.0, monument::tier(128.0).unwrap());
        assert_eq!((tie.score, tie.meta), (12_800, 3));
    }

    #[test]
    fn stale_side_file_is_replaced_and_removed() {
        let dir = std::env::temp_dir().join(format!("quad-pool-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("L0_witch.bin");
        let part = path.with_extension("part");
        fs::write(&part, [0xff; 20]).unwrap();
        assert_eq!(write_pool(&path, 128.0, 2690..2691, false).unwrap(), 1);
        assert_eq!(fs::read(&path).unwrap().len(), 16);
        assert!(!part.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hybrid_split_covers_full_range() {
        assert_eq!(compute_hybrid_split(0..0, 0.28), 0);
        assert_eq!(compute_hybrid_split(10..11, 0.28), 11);
        assert_eq!(compute_hybrid_split(10..11, 0.85), 10);
        assert_eq!(compute_hybrid_split(10..12, 0.01), 11);
        assert_eq!(compute_hybrid_split(10..12, 0.99), 11);
        assert_eq!(compute_hybrid_split(0..100, 0.0), 100);
        assert_eq!(compute_hybrid_split(0..100, 1.0), 0);
        assert_eq!(compute_hybrid_split(100..200, 0.28), 172);
    }
}

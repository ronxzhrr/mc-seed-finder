use super::{locate_line, output};
use engine::{Engine, Hit, Match, pool};
use serde_json::{Value, json};
use spec::{Condition, Spec};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Seek, Write},
    num::{NonZeroU64, NonZeroUsize},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

static CANCEL: AtomicBool = AtomicBool::new(false);
// Set once the checkpoint and final summary are written; the console close handler waits for it.
#[cfg(windows)]
static FINISHED: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn cancel(_: libc::c_int) {
    CANCEL.store(true, Ordering::Relaxed);
}

#[cfg(windows)]
unsafe extern "system" fn cancel_console(ctrl_type: u32) -> i32 {
    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;
    const CTRL_CLOSE_EVENT: u32 = 2;
    // Match Unix SA_RESETHAND: first signal requests graceful stop; a second
    // signal falls through to the default handler (0 = FALSE) to kill the process.
    if matches!(
        ctrl_type,
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT
    ) && !CANCEL.swap(true, Ordering::Relaxed)
    {
        // Windows ends the process once a close handler returns (about 5 s at most),
        // so wait here for the search to save its checkpoint.
        if ctrl_type == CTRL_CLOSE_EVENT {
            for _ in 0..45 {
                if FINISHED.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        return 1;
    }
    0
}

#[cfg(unix)]
fn install_cancel_handler() -> Result<(), String> {
    for signal in [libc::SIGINT, libc::SIGTERM] {
        // SAFETY: zeroed is a valid sigaction; the handler has C ABI and only stores to a
        // static atomic. SA_RESETHAND: a second signal kills the process, no SA_RESTART so
        // a blocked write returns instead of hiding the cancel.
        let failed = unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = cancel as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_RESETHAND;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(signal, &action, std::ptr::null_mut()) != 0
        };
        if failed {
            return Err(io::Error::last_os_error().to_string());
        }
    }
    Ok(())
}

#[cfg(windows)]
fn install_cancel_handler() -> Result<(), String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }
    // SAFETY: `cancel_console` has system ABI and only accesses the static atomic `CANCEL`.
    if unsafe { SetConsoleCtrlHandler(Some(cancel_console), 1) } == 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn install_cancel_handler() -> Result<(), String> {
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
struct Flags<'a> {
    matches: bool,
    live: bool,
    checkpoint: Option<&'a str>,
    top: Option<NonZeroUsize>,
    progress: Option<NonZeroU64>,
}

fn search_flags(args: &[String]) -> Option<Flags<'_>> {
    let mut flags = Flags::default();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--matches" if !flags.matches => flags.matches = true,
            "--live" if !flags.live => flags.live = true,
            "--checkpoint" if flags.checkpoint.is_none() => flags.checkpoint = Some(args.next()?),
            "--top" if flags.top.is_none() => flags.top = Some(args.next()?.parse().ok()?),
            "--progress" if flags.progress.is_none() => {
                flags.progress = Some(args.next()?.parse().ok()?)
            }
            _ => return None,
        }
    }
    Some(flags)
}

#[derive(Debug)]
struct Entry {
    seed: i64,
    score: f64,
    sisters_all: bool,
}

impl Entry {
    fn json(&self) -> Value {
        let mut value = json!({"seed": self.seed, "score": self.score});
        if self.sisters_all {
            value["sisters"] = json!("all");
        }
        value
    }
}

#[derive(Debug, Default)]
struct Ranking {
    k: usize,
    entries: Vec<Entry>,
    descending: bool,
}

impl Ranking {
    fn json(&self) -> Value {
        Value::Array(self.entries.iter().map(Entry::json).collect())
    }

    /// A cancelled wave can contribute to the best so far but will run again
    /// from its start. A replayed entry keeps its rank without becoming a new best.
    fn insert(&mut self, entry: Entry) -> (Option<usize>, bool) {
        let pos = self.entries.binary_search_by(|e| {
            let order = e.score.total_cmp(&entry.score);
            let order = if self.descending {
                order.reverse()
            } else {
                order
            };
            order.then(e.seed.cmp(&entry.seed))
        });
        match pos {
            Ok(i) => (Some(i + 1), false),
            Err(i) if i < self.k => {
                self.entries.insert(i, entry);
                self.entries.truncate(self.k);
                (Some(i + 1), i == 0)
            }
            _ => (None, false),
        }
    }
}

// SHA-256 (FIPS 180-4). Count physical lines in the same pass, including
// an unterminated final line. Only checkpointed file searches do this pass.
fn fingerprint(mut input: impl Read) -> io::Result<(String, u64, i64)> {
    let mut state = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut bytes = 0u64;
    let mut lines = 0;
    let mut last = b'\n';
    let mut block = [0; 64];
    let mut used = 0;
    loop {
        let n = input.read(&mut block[used..])?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        lines += block[used..used + n]
            .iter()
            .filter(|&&b| b == b'\n')
            .count() as i64;
        used += n;
        last = block[used - 1];
        if used == 64 {
            compress(&mut state, &block);
            used = 0;
        }
    }
    block[used] = 0x80;
    block[used + 1..].fill(0);
    if used >= 56 {
        compress(&mut state, &block);
        block.fill(0);
    }
    block[56..].copy_from_slice(&bytes.wrapping_mul(8).to_be_bytes());
    compress(&mut state, &block);
    let hash = state.iter().map(|word| format!("{word:08x}")).collect();
    Ok((hash, bytes, lines + i64::from(last != b'\n')))
}

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut w = [0u32; 64];
    for (word, bytes) in w.iter_mut().zip(block.as_chunks::<4>().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for i in 16..64 {
        let x = w[i - 15];
        let y = w[i - 2];
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (k, word) in K.into_iter().zip(w) {
        let sum1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let sum0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let t1 = h
            .wrapping_add(sum1)
            .wrapping_add((e & f) ^ (!e & g))
            .wrapping_add(k)
            .wrapping_add(word);
        let t2 = sum0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (word, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *word = word.wrapping_add(value);
    }
}

fn seed_row((index, line): (usize, io::Result<String>)) -> io::Result<Option<pool::SeedRow>> {
    line.map_err(|e| e.to_string())
        .and_then(|line| pool::seed_row(&line))
        .map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("seeds file line {}: {e}", index + 1),
            )
        })
}

struct SeedFile {
    reader: BufReader<fs::File>,
    stamp: Value,
    lines: i64,
}

impl SeedFile {
    fn open(spec: &Path, name: &str, checkpoint: Option<&str>) -> Result<Self, String> {
        // Resolve against the supplied spec path, even when the spec itself is a symlink.
        let path = spec.with_file_name(name);
        let error = |e| format!("seeds file {}: {e}", path.display());
        let mut reader = BufReader::new(fs::File::open(&path).map_err(error)?);
        let mut stamp = Value::Null;
        let mut lines = 0;
        if let Some(cp) = checkpoint {
            let absolute = fs::canonicalize(&path).map_err(error)?;
            for output in [cp.to_owned(), format!("{cp}.tmp")] {
                if fs::canonicalize(output).is_ok_and(|p| p == absolute) {
                    return Err("checkpoint would overwrite the seeds file".into());
                }
            }
            let (sha256, bytes, count) = fingerprint(&mut reader).map_err(error)?;
            reader.rewind().map_err(error)?;
            lines = count;
            stamp = json!({"path": absolute, "bytes": bytes, "sha256": sha256});
        }
        Ok(Self {
            reader,
            stamp,
            lines,
        })
    }
}

fn resume_from(
    text: &str,
    mode: &str,
    range: [i64; 2],
    k: Option<usize>,
    descending: bool,
    stamp: Option<&Value>,
) -> Result<(i64, Ranking), String> {
    let saved: Value =
        serde_json::from_str(text).map_err(|e| format!("invalid checkpoint: {e}"))?;
    if let Some(stamp) = stamp
        && (saved["mode"] != "file"
            || saved["path"] != stamp["path"]
            || saved["bytes"] != stamp["bytes"]
            || saved["sha256"] != stamp["sha256"])
    {
        return Err("checkpoint does not match the seeds file".into());
    }
    if saved["mode"] != mode || saved["range"] != json!(range) {
        return Err("checkpoint does not match the spec's seeds".into());
    }
    let next = saved["next"]
        .as_i64()
        .filter(|next| (range[0]..=range[1]).contains(next))
        .ok_or("invalid checkpoint: next is outside the range")?;
    if saved["k"] != json!(k) || saved.get("top").is_some() != k.is_some() {
        return Err("checkpoint does not match --top (use the same K or a new checkpoint)".into());
    }
    // Radius ranks lowest first, crossroads highest first; never mix them.
    if k.is_some() && (saved["order"] == "desc") != descending {
        return Err("checkpoint ranks by another score (use a new checkpoint)".into());
    }
    let mut ranking = Ranking {
        descending,
        ..Ranking::default()
    };
    if let Some(k) = k {
        ranking.k = k;
        let invalid = "invalid checkpoint: malformed top ranking";
        let rows = saved["top"].as_array().ok_or(invalid)?;
        if rows.len() > k {
            return Err(invalid.into());
        }
        let mut seen = std::collections::HashSet::new();
        for row in rows {
            let seed = row["seed"].as_i64().ok_or(invalid)?;
            let score = row["score"].as_f64().filter(|s| *s >= 0.0).ok_or(invalid)?;
            let sisters_all = row["sisters"] == "all";
            // Expanded sisters are signed world seeds in a 48-bit search range.
            let key = if mode == "structure_range" {
                seed & ((1 << 48) - 1)
            } else {
                seed
            };
            if row.get("sisters").is_some()
                && (!sisters_all || mode == "range" || !(0..1 << 48).contains(&seed))
            {
                return Err(invalid.into());
            }
            // File bounds are line indices, independent of the seed values.
            if (mode != "file" && !(range[0]..range[1]).contains(&key)) || !seen.insert(seed) {
                return Err(invalid.into());
            }
            ranking.insert(Entry {
                seed,
                score,
                sisters_all,
            });
        }
    }
    Ok((next, ranking))
}

fn save_checkpoint(
    path: &str,
    mode: &str,
    range: [i64; 2],
    next: i64,
    ranking: &Ranking,
    stamp: Option<&Value>,
) -> io::Result<()> {
    let mut saved = stamp.cloned().unwrap_or_default();
    saved["mode"] = json!(mode);
    saved["range"] = json!(range);
    saved["next"] = json!(next);
    if ranking.k > 0 {
        saved["k"] = json!(ranking.k);
        saved["top"] = ranking.json();
        if ranking.descending {
            saved["order"] = json!("desc");
        }
    }
    let temp = format!("{path}.tmp");
    let mut file = fs::File::create(&temp)?;
    file.write_all(saved.to_string().as_bytes())?;
    file.sync_all()?;
    fs::rename(temp, path)
}

struct Log {
    // Plain search keeps stderr empty (pinned contract); ranked runs always log.
    live: bool,
    start: Instant,
    last_hit: Duration,
    last_checked: u64,
    hits: u64,
    ranking: Ranking,
}

impl Log {
    fn hit(&mut self, hit: Hit, score: Option<f64>, checked: u64) {
        let elapsed = self.start.elapsed();
        let mut event = json!({
            "event": "hit", "seed": hit.seed, "elapsed_s": elapsed.as_secs_f64(),
            "since_last_s": (elapsed - self.last_hit).as_secs_f64(),
            "checked_since_last": checked - self.last_checked,
        });
        if let Some(score) = score {
            let (rank, best) = self.ranking.insert(Entry {
                seed: hit.seed,
                score,
                sisters_all: hit.sisters_all,
            });
            event["rank"] = json!(rank);
            if best {
                event["best"] = json!(true);
            }
        }
        self.last_checked = checked;
        self.last_hit = elapsed;
        self.hits += 1;
        if self.live {
            eprintln!("{event}");
        }
    }

    fn progress(&self, checked: u64) {
        let elapsed = self.start.elapsed().as_secs_f64();
        let event = json!({
            "event": "progress", "elapsed_s": elapsed, "checked": checked,
            "rate_per_s": checked as f64 / elapsed, "hits": self.hits,
            "best_score": self.ranking.entries.first().map(|e| e.score),
        });
        eprintln!("{event}");
    }
}

pub(super) fn run(
    spec: &Spec,
    spec_path: &Path,
    args: &[String],
    usage: &str,
) -> Result<(), String> {
    let flags = search_flags(args).ok_or(usage)?;
    let k = flags.top.map(NonZeroUsize::get);
    // Mixed specs retain their existing minimum cluster radius score.
    let clusters = spec
        .condition
        .iter()
        .any(|c| matches!(c, Condition::StructureCluster { .. }));
    let fortress = !clusters
        && spec
            .condition
            .iter()
            .any(|c| matches!(c, Condition::FortressCrossroads { .. }));
    if k.is_some() && !clusters && !fortress {
        return Err("--top needs a structure_cluster condition or fortress_crossroads".into());
    }
    let engine = Engine::new(spec)?;
    let seeds = spec.seeds.as_ref().ok_or("search requires [seeds]")?;
    let mut file = seeds
        .file
        .as_deref()
        .map(|name| SeedFile::open(spec_path, name, flags.checkpoint))
        .transpose()?;
    let (range, mode) = if let Some(file) = &file {
        ([0, file.lines], "file")
    } else {
        let (range, structure) = engine::range_of(seeds).map_err(|e| e.to_string())?;
        (
            range,
            if structure {
                "structure_range"
            } else {
                "range"
            },
        )
    };
    let stamp = file.as_ref().map(|f| f.stamp.clone());
    let mut next = range[0];
    let mut ranking = Ranking {
        k: k.unwrap_or(0),
        descending: fortress,
        entries: Vec::new(),
    };
    if let Some(path) = flags.checkpoint {
        match fs::read_to_string(path) {
            Ok(text) => {
                (next, ranking) = resume_from(&text, mode, range, k, fortress, stamp.as_ref())?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    let live = flags.live || k.is_some() || flags.progress.is_some();
    // Plain search keeps the default signal behaviour (killed = non-zero exit).
    if live || flags.checkpoint.is_some() {
        install_cancel_handler()?;
    }
    let checked = AtomicU64::new(0);
    let start = Instant::now();
    let log = Mutex::new(Log {
        live,
        start,
        last_hit: Duration::ZERO,
        last_checked: 0,
        hits: 0,
        ranking,
    });
    // Locating is the slow part: it runs in parallel per hit, and emit prints in hit order.
    let locate = |hit: &Hit| {
        let mut matches = Vec::new();
        let mut score: Option<f64> = None;
        if flags.matches || k.is_some() {
            for (index, found) in engine.locate_with_cancel(hit.seed, &CANCEL, flags.matches) {
                if CANCEL.load(Ordering::Relaxed) {
                    break;
                }
                if k.is_some() {
                    match found {
                        Match::Cluster { radius, .. } => {
                            score = Some(score.map_or(radius, |s| s.min(radius)));
                        }
                        Match::Fortress { crossroads, .. } if fortress => {
                            let count = crossroads as f64;
                            score = Some(score.map_or(count, |s| s.max(count)));
                        }
                        _ => {}
                    }
                }
                if flags.matches {
                    let mut line = locate_line(spec, index, found);
                    if hit.sisters_all {
                        // Terrain differs per sister; these came from the seed with upper bits 0.
                        let line = line.as_object_mut().unwrap();
                        line.remove("volume");
                        line.remove("afk");
                    }
                    matches.push(line);
                }
            }
        }
        (matches, score)
    };
    let emit = |hit: Hit, (matches, score): (Vec<Value>, Option<f64>), input: Option<&str>| {
        let sisters = if hit.sisters_all {
            r#","sisters":"all""#
        } else {
            ""
        };
        let details = if flags.matches {
            let mut details = format!(",\"matches\":{}", Value::Array(matches));
            if let Some(input) = input {
                details.push_str(&format!(",\"in\":{input}"));
            }
            details
        } else {
            String::new()
        };
        // Keep stdout order, rank and both clocks in sync across Rayon workers.
        let mut log = log.lock().unwrap();
        if CANCEL.load(Ordering::Relaxed) {
            return Ok(());
        }
        writeln!(
            io::stdout().lock(),
            "{{\"seed\":{}{sisters}{details}}}",
            hit.seed
        )?;
        log.hit(hit, score, checked.load(Ordering::Relaxed));
        Ok(())
    };
    let mut saved_at = start;
    let from = next;
    let mut wave_done = |end| {
        next = end;
        if let Some(path) = flags.checkpoint
            && end != range[1]
            && saved_at.elapsed() >= Duration::from_secs(1)
        {
            save_checkpoint(
                path,
                mode,
                range,
                end,
                &log.lock().unwrap().ranking,
                stamp.as_ref(),
            )?;
            saved_at = Instant::now();
        }
        Ok(())
    };
    let interval = Duration::from_secs(flags.progress.map_or(10, NonZeroU64::get));
    output(thread::scope(|scope| {
        // A wave or sister expansion may outlast several heartbeats. Disconnect
        // the channel to wake the reporter immediately on any search exit.
        let (done, rx) = mpsc::channel::<()>();
        let report = || {
            log.lock()
                .unwrap()
                .progress(checked.load(Ordering::Relaxed))
        };
        if live {
            scope.spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(interval) {
                    report();
                }
            });
        }
        let result = if let Some(file) = &mut file {
            let rows = file.reader.by_ref().lines().enumerate().skip(from as usize);
            engine.search_rows(
                seeds.threads,
                rows.map(seed_row),
                &checked,
                &CANCEL,
                (&locate, |hit, found, fields| emit(hit, found, Some(fields))),
                |consumed| wave_done(from + consumed),
            )
        } else {
            engine.search_from(
                seeds,
                from,
                &checked,
                &CANCEL,
                |hit| {
                    let found = locate(&hit);
                    emit(hit, found, None)
                },
                wave_done,
            )
        };
        drop(done);
        result
    }))?;
    let ranking = log.into_inner().unwrap().ranking;
    if let Some(path) = flags.checkpoint
        && (from != range[1] || file.is_some())
    {
        output(save_checkpoint(
            path,
            mode,
            range,
            next,
            &ranking,
            stamp.as_ref(),
        ))?;
    }
    if k.is_some() {
        output(writeln!(
            io::stdout().lock(),
            "{}",
            // complete=false: stopped by a signal; resume with the same --checkpoint.
            json!({"top": ranking.json(), "complete": !CANCEL.load(Ordering::Relaxed)})
        ))?;
    }
    #[cfg(windows)]
    FINISHED.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_answers() {
        for (input, expected) in [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ] {
            assert_eq!(fingerprint(input.as_bytes()).unwrap().0, expected);
        }
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            fingerprint(million.as_slice()).unwrap().0,
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn checkpoint_resumes_at_next_and_rejects_other_seeds() {
        let text = r#"{"mode":"structure_range","range":[0,16],"next":8}"#;
        assert_eq!(
            resume_from(text, "structure_range", [0, 16], None, false, None).map(|(next, _)| next),
            Ok(8)
        );
        let mismatch = "checkpoint does not match the spec's seeds";
        assert_eq!(
            resume_from(text, "structure_range", [0, 15], None, false, None).unwrap_err(),
            mismatch
        );
        assert_eq!(
            resume_from(text, "range", [0, 16], None, false, None).unwrap_err(),
            mismatch
        );
        let past_end = r#"{"mode":"range","range":[0,16],"next":17}"#;
        assert!(resume_from(past_end, "range", [0, 16], None, false, None).is_err());
    }

    #[test]
    fn replayed_wave_does_not_duplicate_a_saved_best() {
        let text = r#"{"mode":"range","range":[-10,5],"next":-3,"k":2,
                       "top":[{"seed":-1,"score":12.5}]}"#;
        let (next, mut ranking) =
            resume_from(text, "range", [-10, 5], Some(2), false, None).unwrap();
        assert_eq!(next, -3);
        let tied = |seed| Entry {
            seed,
            score: 12.5,
            sisters_all: false,
        };
        assert_eq!(ranking.insert(tied(-1)), (Some(1), false));
        assert_eq!(ranking.insert(tied(0)), (Some(2), false));
        assert_eq!(ranking.insert(tied(-2)), (Some(1), true));
        assert_eq!(ranking.insert(tied(1)), (None, false));
        assert_eq!(
            ranking.json(),
            json!([{"seed": -2, "score": 12.5}, {"seed": -1, "score": 12.5}])
        );
    }

    #[test]
    fn checkpoint_rejects_the_other_ranking_order() {
        let other = "checkpoint ranks by another score (use a new checkpoint)";
        let asc = r#"{"mode":"range","range":[0,16],"next":8,"k":1,"top":[]}"#;
        assert_eq!(
            resume_from(asc, "range", [0, 16], Some(1), true, None).unwrap_err(),
            other
        );
        let desc = r#"{"mode":"range","range":[0,16],"next":8,"k":1,"order":"desc","top":[]}"#;
        assert_eq!(
            resume_from(desc, "range", [0, 16], Some(1), false, None).unwrap_err(),
            other
        );
        assert!(resume_from(desc, "range", [0, 16], Some(1), true, None).is_ok());
    }

    #[test]
    fn fortress_ranking_resumes_highest_first() {
        let text = r#"{"mode":"range","range":[0,16],"next":8,"k":2,"order":"desc",
                       "top":[{"seed":6,"score":5},{"seed":4,"score":1}]}"#;
        let (_, mut ranking) = resume_from(text, "range", [0, 16], Some(2), true, None).unwrap();
        let hit = |seed, score| Entry {
            seed,
            score,
            sisters_all: false,
        };
        assert_eq!(ranking.insert(hit(11, 1.)), (None, false));
        assert_eq!(ranking.insert(hit(12, 5.)), (Some(2), false));
        assert_eq!(ranking.insert(hit(13, 10.)), (Some(1), true));
        assert_eq!(
            ranking.json(),
            json!([{"seed":13,"score":10.0},{"seed":6,"score":5.0}])
        );
    }

    #[test]
    fn search_flags_take_each_once_in_any_order() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(search_flags(&args(&[])), Some(Flags::default()));
        assert_eq!(
            search_flags(&args(&["--checkpoint", "p.json", "--matches"])),
            Some(Flags {
                matches: true,
                checkpoint: Some("p.json"),
                ..Flags::default()
            })
        );
        assert_eq!(search_flags(&args(&["--matches", "--matches"])), None);
        assert_eq!(search_flags(&args(&["--live", "--live"])), None);
        assert_eq!(
            search_flags(&args(&["--live"])),
            Some(Flags {
                live: true,
                ..Flags::default()
            })
        );
        assert_eq!(search_flags(&args(&["--checkpoint"])), None);
        assert_eq!(search_flags(&args(&["--bogus"])), None);
        for flag in ["--top", "--progress"] {
            assert_eq!(search_flags(&args(&[flag, "0"])), None);
            assert_eq!(search_flags(&args(&[flag, "1", flag, "2"])), None);
        }
    }
}

use engine::{
    huts_in, lattice,
    monument::{Tier, monument, tier},
    pool::{Record, records},
    quad::move_to,
};
use serde_json::{Value, json};
use spec::Area;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Run(PathBuf);

impl Run {
    fn new() -> Self {
        // The clock can repeat across parallel tests (microseconds on macOS).
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "pool-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn cli(&self, args: &[&str], code: i32) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
            .current_dir(&self.0)
            .arg("pool")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        if code == 0 {
            assert!(output.stderr.is_empty(), "{output:?}");
            String::from_utf8(output.stdout).unwrap()
        } else {
            assert!(output.stdout.is_empty(), "{output:?}");
            assert!(!output.stderr.is_empty());
            String::from_utf8(output.stderr).unwrap()
        }
    }

    fn input(&self, name: &str, rows: &[Record]) {
        let mut file = fs::File::create_new(self.0.join(name)).unwrap();
        for row in rows {
            row.write_to(&mut file).unwrap();
        }
    }

    fn scan(&self, radius: &str, hi: &str) -> Vec<Record> {
        let path = self.0.join("out/pools/L0_monument.bin");
        self.cli(&["monument-quads", "--radius", radius, "--hi", hi], 0);
        records(&fs::read(path).unwrap()[..])
            .collect::<Result<_, _>>()
            .unwrap()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

type Points = [[i32; 2]; 4];

fn oracle() -> Vec<(Record, Points)> {
    include_str!("../../../tests/fixtures/pool-join/bases.tsv")
        .lines()
        .skip(1)
        .map(|line| {
            let mut fields = line.split_whitespace();
            let row = Record {
                seed48: fields.next().unwrap().parse().unwrap(),
                score: fields.next().unwrap().parse().unwrap(),
                meta: fields.next().unwrap().parse().unwrap(),
            };
            let points = [(); 4].map(|_| [(); 2].map(|_| fields.next().unwrap().parse().unwrap()));
            (row, points)
        })
        .collect()
}

// By Helly's theorem, four equal disks intersect iff every triple intersects.
// A triple needs its longest half-side (obtuse or right) or circumradius (acute).
fn radius(p: Points) -> f64 {
    let square = |i: usize, j: usize| {
        let [x, z] = p[i];
        (x - p[j][0]).pow(2) + (z - p[j][1]).pow(2)
    };
    let mut r2 = 0.0_f64;
    for [i, j, k] in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
        let mut sides = [square(i, j), square(j, k), square(i, k)];
        sides.sort_unstable();
        let [a, b, c] = sides.map(f64::from);
        r2 = r2.max(if a + b <= c {
            c / 4.0
        } else {
            a * b * c / (4.0 * a * b - (a + b - c).powi(2))
        });
    }
    r2.sqrt()
}

const REGIONS: Points = [[0, 0], [1, 0], [0, 1], [1, 1]];

#[test]
fn monument_quads_match_brute_force() {
    let actual = Run::new().scan("160", "829..857");
    let mut expected = Vec::new();
    for seed in (829_i64 << 20)..(857_i64 << 20) {
        let p = REGIONS.map(|[x, z]| monument(seed, x, z));
        // A diameter is a lower bound. Avoid the more expensive triple
        // computation when the first and last centers alone rule out a hit.
        if (p[3][0] - p[0][0]).pow(2) + (p[3][1] - p[0][1]).pow(2) > 320 * 320 {
            continue;
        }
        let r = radius(p);
        if r <= 160.0 {
            expected.push((
                Record {
                    seed48: seed as u64,
                    score: (r * 100.0).round() as u32,
                    meta: if r <= 128.0 { 3 } else { 2 },
                },
                p,
            ));
        }
    }
    assert!(expected.len() >= 5);
    assert_eq!(expected, oracle()[4..]);
    assert_eq!(actual, expected.iter().map(|v| v.0).collect::<Vec<_>>());
}

#[test]
fn monument_pool_tiers() {
    let fixture = oracle();
    for (r, row) in [
        (128, fixture[2].0),
        (160, fixture[3].0),
        (160, fixture[4].0),
    ] {
        let hi = row.seed48 >> 20;
        let range = if row == fixture[4].0 {
            "829..857".to_owned()
        } else {
            format!("{hi}..{}", hi + 1)
        };
        let rows = Run::new().scan(&r.to_string(), &range);
        assert!(rows.contains(&row));
        assert!(rows.windows(2).all(|w| w[0].seed48 < w[1].seed48));
        for record in rows {
            assert!(record.score <= r * 100);
            let points = REGIONS.map(|[x, z]| monument(record.seed48 as i64, x, z));
            let actual_radius = radius(points);
            assert_eq!(record.score, (actual_radius * 100.0).round() as u32);
            assert_eq!(
                record.meta,
                match tier(actual_radius).unwrap() {
                    Tier::L3 => 3,
                    Tier::L2 => 2,
                }
            );
        }
    }
    let hi = fixture[3].0.seed48 >> 20;
    assert!(
        !Run::new()
            .scan("159.99", &format!("{hi}..{}", hi + 1))
            .contains(&fixture[3].0)
    );

    let (row, points) = fixture[2];
    let hi = row.seed48 >> 20;
    let range = format!("{hi}..{}", hi + 1);
    let r = radius(points);
    assert!(
        Run::new()
            .scan(&(r - 5e-10).to_string(), &range)
            .contains(&row)
    );
    assert!(
        !Run::new()
            .scan(&(r - 2e-9).to_string(), &range)
            .contains(&row)
    );
}

fn lines(s: &str) -> Vec<Value> {
    s.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

const JOIN: &[&str] = &["join", "--a", "a", "--b", "b", "--ra", "2", "--rb", "4"];

#[test]
fn join_requires_unique_displacement() {
    let run = Run::new();
    run.input("a", &[]);
    run.input("b", &[]);
    let join = |ra, rb, code| {
        run.cli(
            &[
                "join", "--a", "a", "--b", "b", "--ra", ra, "--rb", rb, "--out", "joined",
            ],
            code,
        )
    };
    for (ra, rb) in [
        ("6177482", "1"),
        ("0", "6177483"),
        ("9223372036854775807", "1"),
    ] {
        assert_eq!(
            join(ra, rb, 2),
            "invalid --ra/--rb: 2*(ra+rb) must be below 12354965\n"
        );
        assert!(!run.0.join("joined").exists());
    }
    join("6177481", "1", 0);
    assert!(run.0.join("joined").is_file());
}

#[test]
fn join_jsonl_matches_lattice() {
    let run = Run::new();
    let a = [7, 19, 40];
    let mut b = [move_to(7, -6, 6), move_to(7, 3, 1), 19, move_to(40, 7, 0)];
    b.sort();
    let pool = |seeds: &[i64]| {
        seeds
            .iter()
            .enumerate()
            .map(|(i, &s)| Record {
                seed48: s as u64,
                score: 90 + i as u32,
                meta: 3 + i as u32,
            })
            .collect::<Vec<_>>()
    };
    let (left, right) = (pool(&a), pool(&b));
    run.input("a", &left);
    run.input("b", &right);
    run.cli(JOIN, 0);
    let actual = lines(&fs::read_to_string(run.0.join("out/pools/L1_struct.jsonl")).unwrap());
    let expected: Vec<_> = lattice::join(&a, 2, &b, 4)
        .into_iter()
        .map(|f| {
            let (p, q) = (left[f.a], right[f.b]);
            json!({"a": p.seed48, "a_score": p.score, "a_meta": p.meta,
            "b": q.seed48, "b_score": q.score, "b_meta": q.meta, "offset": f.offset,
            "seeds": f.seeds(a[f.a], 2, 4).count(), "ra": 2, "rb": 4})
        })
        .collect();
    assert_eq!(expected.len(), 3);
    assert_eq!(actual, expected);
}

#[test]
fn seeds_stream_has_both_features() {
    let run = Run::new();
    let fixture = oracle();
    let [(a, huts), (b, monuments)] = [fixture[0], fixture[1]];
    run.input("a", &[a]);
    run.input("b", &[b]);
    run.cli(
        &[
            "join", "--a", "a", "--ra", "5860", "--b", "b", "--rb", "5860", "--out", "joined",
        ],
        0,
    );
    let rows = lines(&run.cli(&["seeds", "--in", "joined", "--limit", "200"], 0));
    assert_eq!(rows.len(), 200);
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        let seed = row["seed48"].as_i64().unwrap();
        assert!(seen.insert(seed));
        let [x, z]: [i32; 2] = serde_json::from_value(row["a_window"].clone()).unwrap();
        let [u, v]: [i32; 2] = serde_json::from_value(row["b_window"].clone()).unwrap();
        assert_eq!(
            row,
            json!({"seed48": seed, "a_window": [x, z], "b_window": [u, v],
                "a_score": a.score, "a_meta": a.meta, "b_score": b.score, "b_meta": b.meta})
        );
        assert!([x, z, u, v].iter().all(|c| c.abs() <= 5860));
        assert_eq!(move_to(a.seed48 as i64, x, z), seed);
        assert_eq!(move_to(b.seed48 as i64, u, v), seed);
        let min = [x * 512, z * 512];
        let area = Area {
            min,
            max: min.map(|c| c + 1023),
        };
        let mut expected = huts.map(|[i, j]| [i + min[0], j + min[1]]);
        expected.sort();
        let actual = huts_in(seed, None, area);
        assert_eq!(actual, expected);
        assert!(radius(actual.try_into().unwrap()) <= 128.0);
        let centers = REGIONS.map(|[i, j]| monument(seed, u + i, v + j));
        assert_eq!(centers, monuments.map(|[i, j]| [i + 512 * u, j + 512 * v]));
        assert!(radius(centers) <= 160.0);
    }
}

#[test]
fn pool_seeds_stops_at_limit() {
    let run = Run::new();
    let row = oracle()[0].0;
    run.input("a", &[row]);
    run.input("b", &[row]);
    run.cli(JOIN, 0);
    let path = "out/pools/L1_struct.jsonl";
    let family = fs::read_to_string(run.0.join(path)).unwrap();
    fs::write(run.0.join("stream"), format!("{family}{family}invalid\n")).unwrap();
    for n in [0, 1, 26, 50] {
        let text = run.cli(&["seeds", "--in", "stream", "--limit", &n.to_string()], 0);
        let expected: Vec<_> = (0..2).flat_map(|_| (-2..=2).flat_map(|x| (-2..=2).map(move |z|
            json!({"seed48": move_to(row.seed48 as i64, x, z), "a_window": [x, z], "b_window": [x, z],
                "a_score": row.score, "a_meta": row.meta, "b_score": row.score, "b_meta": row.meta})
        ))).take(n).collect();
        assert_eq!(lines(&text), expected);
    }
    run.cli(&["seeds", "--in", "stream", "--out", "bad"], 2);
    assert!(!run.0.join("bad").exists());
    run.cli(&["seeds", "--in", path, "--out", "good"], 0);
    assert_eq!(
        lines(&fs::read_to_string(run.0.join("good")).unwrap()).len(),
        25
    );
}

#[test]
fn pool_join_cli_errors() {
    let run = Run::new();
    let path = run.0.join("taken");
    fs::write(&path, b"preserve").unwrap();
    run.input("a", &[]);
    run.input("b", &[]);
    for args in [
        &["monument-quads", "--radius", "160", "--hi", "0..1"][..],
        JOIN,
        &["seeds", "--in", "a"],
    ] {
        run.cli(&[args, &["--out", "taken"]].concat(), 2);
        assert_eq!(fs::read(&path).unwrap(), b"preserve");
    }
    for (r, hi) in [
        ("-1", "0..1"),
        ("160.1", "0..1"),
        ("NaN", "0..1"),
        ("128", "3..2"),
        ("128", "0..268435457"),
        ("128", "no"),
    ] {
        let err = run.cli(
            &["monument-quads", "--radius", r, "--hi", hi, "--out", "bad"],
            2,
        );
        assert!(err.contains("--radius") || err.contains("--hi"));
    }
    assert!(
        run.cli(
            &[
                "join", "--a", "a", "--b", "b", "--ra", "-1", "--rb", "4", "--out", "bad"
            ],
            2
        )
        .contains("--ra")
    );
    assert!(
        run.cli(&["seeds", "--in", "a", "--limit", "-1", "--out", "bad"], 2)
            .contains("--limit")
    );
    fs::write(run.0.join("truncated"), [1; 15]).unwrap();
    run.cli(
        &[
            "join",
            "--a",
            "truncated",
            "--b",
            "b",
            "--ra",
            "1",
            "--rb",
            "4",
            "--out",
            "bad",
        ],
        2,
    );
    assert!(!run.0.join("bad").exists());
}

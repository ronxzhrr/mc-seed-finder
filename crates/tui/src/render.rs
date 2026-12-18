//! Background workers: map rendering and PNG export, and seed searches.

use biome::{Noise, Tree};
use spec::Area;
use std::{
    fs,
    panic::{self, AssertUnwindSafe},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

/// Block height of every map sample (quart 16 = y 64).
pub const Y: i32 = 64;
/// Side of an exported PNG, in pixels.
pub const EXPORT_SIDE: u32 = 512;

/// What to draw: `w` x `h` pixels of `scale` blocks centred on `centre`.
#[derive(Clone, Copy)]
pub struct Req {
    pub seed: i64,
    pub tree: Tree,
    pub centre: (i32, i32),
    pub scale: i32,
    pub w: u32,
    pub h: u32,
}

/// A rendered frame: `w` x `h` RGB pixels, row 0 north, and the biome at the centre.
pub struct Shown {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<[u8; 3]>,
    pub biome: &'static str,
}

pub enum Job {
    Frame(Req),
    Save(Req, String),
}

pub enum Reply {
    Frame(Result<Shown, String>),
    Saved(Result<String, String>),
}

/// Owns the render thread. `pending` counts jobs sent but not yet finished.
pub struct Renderer {
    jobs: Sender<Job>,
    replies: Receiver<Reply>,
    pending: Arc<AtomicUsize>,
}

impl Renderer {
    pub fn new() -> Self {
        let (jobs, job_rx) = mpsc::channel();
        let (reply_tx, replies) = mpsc::channel();
        let pending = Arc::new(AtomicUsize::new(0));
        let counter = pending.clone();
        thread::spawn(move || work(job_rx, reply_tx, counter));
        Self {
            jobs,
            replies,
            pending,
        }
    }

    pub fn send(&self, job: Job) {
        self.pending.fetch_add(1, Ordering::SeqCst);
        let _ = self.jobs.send(job);
    }

    pub fn busy(&self) -> bool {
        self.pending.load(Ordering::SeqCst) > 0
    }

    /// Every reply that has arrived so far, oldest first.
    pub fn replies(&self) -> impl Iterator<Item = Reply> + '_ {
        self.replies.try_iter()
    }
}

/// Runs jobs in order. Queued frames collapse to the newest one; exports all run.
fn work(jobs: Receiver<Job>, replies: Sender<Reply>, pending: Arc<AtomicUsize>) {
    while let Ok(first) = jobs.recv() {
        let mut batch = vec![first];
        batch.extend(jobs.try_iter());
        let newest_frame = batch.iter().rposition(|job| matches!(job, Job::Frame(_)));
        for (i, job) in batch.into_iter().enumerate() {
            match job {
                Job::Frame(req) if Some(i) == newest_frame => {
                    let _ = replies.send(Reply::Frame(caught(|| frame(req))));
                }
                Job::Frame(_) => {}
                Job::Save(req, path) => {
                    let _ = replies.send(Reply::Saved(caught(|| save(req, &path))));
                }
            }
            // Sent before the count drops, so a reader that sees zero also sees the reply.
            pending.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Runs one job. A panic becomes an error reply, so the worker lives on and `pending` drops.
fn caught<T>(job: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(job))
        .unwrap_or_else(|_| Err("internal error: render job panicked".into()))
}

fn frame(req: Req) -> Result<Shown, String> {
    let rgb = sample(req)?;
    let pixels = rgb.chunks(3).map(|p| [p[0], p[1], p[2]]).collect();
    Ok(Shown {
        w: req.w as usize,
        h: req.h as usize,
        pixels,
        biome: biome_at(req.seed, req.tree, req.centre),
    })
}

fn save(req: Req, path: &str) -> Result<String, String> {
    let rgb = sample(req)?;
    if let Some(dir) = Path::new(path).parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(path, map::encode_png(req.w, req.h, &rgb)).map_err(|e| e.to_string())?;
    Ok(path.to_string())
}

/// RGB bytes for the view described by `req`, with hut markers.
fn sample(req: Req) -> Result<Vec<u8>, String> {
    let view = map::View::centred(req.centre.0, req.centre.1, req.w, req.h, req.scale, Y)?;
    let (min, max) = view.area()?;
    let huts = engine::huts_in(req.seed, Some(req.tree), Area { min, max });
    let biomes = map::biomes(req.seed, req.tree, &view);
    Ok(map::rgb(&view, &biomes, &huts))
}

/// Overworld biome name at the centre's quart (y 64), as the status line shows it.
pub fn biome_at(seed: i64, tree: Tree, (x, z): (i32, i32)) -> &'static str {
    let noise = Noise::new(seed);
    tree.biome(&noise.climate(x.div_euclid(4), Y.div_euclid(4), z.div_euclid(4)))
        .name()
}

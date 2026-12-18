//! App state for both screens. Keys go in, cells come out; the workers do the sampling.

use crate::render::{EXPORT_SIDE, Job, Renderer, Reply, Req, Shown, Y};
use biome::Tree;
use engine::Engine;
use spec::Spec;
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// A key the screens understand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Esc,
    Char(char),
    /// Ctrl-C: quits from any screen.
    Interrupt,
}

/// One terminal cell: a character and its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
}

/// Where the app opens.
pub enum Start {
    /// The search screen, for a spec with `[seeds]`.
    Search(Spec),
    /// The map screen for one seed, centred on 0,0.
    Map { version: String, seed: i64 },
}

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];

pub struct App {
    spec: Option<Spec>,
    engine: Option<Arc<Engine>>,
    search: Option<SearchScreen>,
    map: Option<MapScreen>,
    on_map: bool,
    /// Terminal size last given to `resize`.
    size: (usize, usize),
    renderer: Renderer,
    quit: bool,
}

struct MapScreen {
    seed: i64,
    version: String,
    tree: Tree,
    centre: (i32, i32),
    scale: i32,
    /// Opened from a search hit: `q` goes back to the search instead of quitting.
    from_search: bool,
    /// Text typed after `g`, while the go-to prompt is open.
    goto: Option<String>,
    /// Message from the last export, shown until the next key.
    saved: Option<String>,
    /// Why the view cannot be drawn or moved, shown until the view changes successfully.
    error: Option<String>,
    shown: Option<Shown>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Stopped,
    Running,
    Done,
}

struct SearchScreen {
    hits: Vec<i64>,
    selected: usize,
    state: State,
    /// Seeds tested in the current run.
    checked: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    hit_rx: Option<Receiver<i64>>,
    worker: Option<JoinHandle<()>>,
    started: Instant,
    /// Run time, frozen when the run stops or ends.
    took: Duration,
}

impl App {
    pub fn new(start: Start) -> Result<App, String> {
        let renderer = Renderer::new();
        match start {
            Start::Search(spec) => {
                if spec.seeds.is_none() {
                    return Err("search requires [seeds]".into());
                }
                if spec.seeds.as_ref().is_some_and(|s| s.file.is_some()) {
                    return Err("tui does not read a seeds file; use search".into());
                }
                let engine = Engine::new(&spec)?;
                Ok(App {
                    spec: Some(spec),
                    engine: Some(Arc::new(engine)),
                    search: Some(SearchScreen::new()),
                    map: None,
                    on_map: false,
                    size: (0, 0),
                    renderer,
                    quit: false,
                })
            }
            Start::Map { version, seed } => {
                let tree = Tree::for_version(&version)
                    .ok_or_else(|| format!("unsupported version {version:?}"))?;
                Ok(App {
                    spec: None,
                    engine: None,
                    search: None,
                    map: Some(MapScreen::new(seed, version, tree, (0, 0), false)),
                    on_map: true,
                    size: (0, 0),
                    renderer,
                    quit: false,
                })
            }
        }
    }

    /// True once `q` has quit the app.
    pub fn quit(&self) -> bool {
        self.quit
    }

    /// Sets the frame size; a map screen asks for a new render when it changes.
    pub fn resize(&mut self, w: usize, h: usize) {
        if self.size != (w, h) {
            self.size = (w, h);
            self.request();
        }
    }

    pub fn key(&mut self, key: Key) {
        if key == Key::Interrupt {
            self.quit = true;
        } else if self.on_map {
            self.map_key(key)
        } else {
            self.search_key(key)
        }
    }

    /// Takes in finished renders, exports and search hits. Never blocks.
    pub fn poll(&mut self) {
        for reply in self.renderer.replies() {
            match (reply, self.map.as_mut()) {
                // A late render of an older view must not clear a newer error, so Ok leaves `error` alone.
                (Reply::Frame(Ok(shown)), Some(screen)) => screen.shown = Some(shown),
                (Reply::Frame(Err(message)), Some(screen)) => screen.error = Some(message),
                (Reply::Saved(result), Some(screen)) => {
                    screen.saved = Some(match result {
                        Ok(path) => format!("saved {path}"),
                        Err(message) => message,
                    })
                }
                _ => {}
            }
        }
        if let Some(search) = self.search.as_mut() {
            search.poll();
        }
    }

    /// Polls until the map render is done, and the search too when `all`.
    pub fn settle(&mut self, all: bool) {
        loop {
            self.poll();
            if self.idle(all) {
                self.poll();
                return;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn idle(&self, all: bool) -> bool {
        let search_idle = self
            .search
            .as_ref()
            .is_none_or(|s| s.worker.as_ref().is_none_or(|h| h.is_finished()));
        !self.renderer.busy() && (!all || search_idle)
    }

    /// Asks the render worker for the current map view at the current size.
    fn request(&self) {
        let (w, h) = self.size;
        if !self.on_map || w == 0 || h == 0 {
            return;
        }
        if let Some(screen) = self.map.as_ref() {
            self.renderer
                .send(Job::Frame(screen.req(w as u32, pixel_rows(h) as u32)));
        }
    }

    fn map_key(&mut self, key: Key) {
        let Some(screen) = self.map.as_mut() else {
            return;
        };
        screen.saved = None;
        if screen.goto.is_some() {
            return self.goto_key(key);
        }
        match key {
            Key::Left | Key::Right | Key::Up | Key::Down => self.pan(key),
            Key::Char('+') => {
                screen.scale = (screen.scale * 4).min(256);
                screen.error = None;
                self.request();
            }
            Key::Char('-') => {
                screen.scale = (screen.scale / 4).max(4);
                screen.error = None;
                self.request();
            }
            Key::Char('g') => screen.goto = Some(String::new()),
            Key::Char('e') => self.save(),
            Key::Char('q') => {
                if screen.from_search {
                    self.on_map = false;
                } else {
                    self.quit = true;
                }
            }
            _ => {}
        }
    }

    fn goto_key(&mut self, key: Key) {
        let Some(screen) = self.map.as_mut() else {
            return;
        };
        match key {
            Key::Char(c) => {
                if let Some(text) = screen.goto.as_mut() {
                    text.push(c);
                }
            }
            Key::Esc => screen.goto = None,
            Key::Enter => {
                let typed = screen.goto.take().unwrap_or_default();
                if let Some(centre) = parse_centre(&typed) {
                    self.move_to(centre);
                }
            }
            _ => {}
        }
    }

    /// Moves the centre by a quarter of the view, on the arrow's axis.
    fn pan(&mut self, key: Key) {
        let (w, h) = self.size;
        let Some(screen) = self.map.as_mut() else {
            return;
        };
        let scale = i64::from(screen.scale);
        let dx = w as i64 * scale / 4;
        let dz = pixel_rows(h) as i64 * scale / 4;
        let (sx, sz) = match key {
            Key::Left => (-dx, 0),
            Key::Right => (dx, 0),
            Key::Up => (0, -dz),
            _ => (0, dz),
        };
        let clamp = |c: i32, step: i64| {
            (i64::from(c) + step).clamp(i32::MIN.into(), i32::MAX.into()) as i32
        };
        let centre = (clamp(screen.centre.0, sx), clamp(screen.centre.1, sz));
        self.move_to(centre);
    }

    /// Centres the map on `centre`, or keeps the old centre and shows why the view cannot go there.
    fn move_to(&mut self, centre: (i32, i32)) {
        let (w, h) = self.size;
        let Some(screen) = self.map.as_mut() else {
            return;
        };
        let view = map::View::centred(
            centre.0,
            centre.1,
            w as u32,
            pixel_rows(h) as u32,
            screen.scale,
            Y,
        )
        .and_then(|view| view.area());
        match view {
            Ok(_) => {
                screen.centre = centre;
                screen.error = None;
                self.request();
            }
            Err(message) => screen.error = Some(message),
        }
    }

    /// Starts a PNG export of the current view; the file path comes back through `poll`.
    fn save(&mut self) {
        let Some(screen) = self.map.as_mut() else {
            return;
        };
        match map::default_out(screen.seed) {
            Ok(path) => self
                .renderer
                .send(Job::Save(screen.req(EXPORT_SIDE, EXPORT_SIDE), path)),
            Err(message) => screen.saved = Some(message),
        }
    }

    fn search_key(&mut self, key: Key) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        match key {
            Key::Char('s') if search.state == State::Running => search.stop(),
            Key::Char('s') => {
                let seeds = self
                    .spec
                    .as_ref()
                    .and_then(|spec| spec.seeds.as_ref())
                    .map(|seeds| spec::Seeds {
                        range: seeds.range,
                        structure_range: seeds.structure_range,
                        threads: seeds.threads,
                    });
                if let (Some(seeds), Some(engine)) = (seeds, self.engine.clone()) {
                    search.start(engine, seeds);
                }
            }
            Key::Up => search.selected = search.selected.saturating_sub(1),
            Key::Down => {
                if search.selected + 1 < search.hits.len() {
                    search.selected += 1;
                }
            }
            Key::Enter => {
                if let Some(seed) = search.hits.get(search.selected).copied() {
                    self.open_hit(seed);
                }
            }
            Key::Char('q') => self.quit = true,
            _ => {}
        }
    }

    /// Opens a search hit on the map screen, centred on the spec's area.
    fn open_hit(&mut self, seed: i64) {
        let Some(spec) = self.spec.as_ref() else {
            return;
        };
        let (min, max) = (spec.area.min, spec.area.max);
        let centre = (mid(min[0], max[0]), mid(min[1], max[1]));
        let version = spec.version.clone();
        let Some(tree) = Tree::for_version(&version) else {
            return;
        };
        self.map = Some(MapScreen::new(seed, version, tree, centre, true));
        self.on_map = true;
        self.request();
    }

    /// The frame as `h` rows of `w` cells, the last row being the status line.
    pub fn frame(&self, w: usize, h: usize) -> Vec<Vec<Cell>> {
        if h == 0 {
            return Vec::new();
        }
        let body = h - 1;
        let (mut rows, status) = if self.on_map {
            (self.map_rows(w, body), self.map_status())
        } else {
            (self.search_rows(w, body), self.search_status())
        };
        rows.push(text_row(&status, w));
        rows
    }

    fn map_rows(&self, w: usize, body: usize) -> Vec<Vec<Cell>> {
        let shown = self.map.as_ref().and_then(|screen| screen.shown.as_ref());
        // Each cell is two pixels: the top one is the foreground, the bottom one the background.
        let pixel = |i: usize, y: usize| {
            shown
                .filter(|s| i < s.w && y < s.h)
                .map_or(BLACK, |s| s.pixels[y * s.w + i])
        };
        (0..body)
            .map(|j| {
                (0..w)
                    .map(|i| Cell {
                        ch: '▀',
                        fg: pixel(i, 2 * j),
                        bg: pixel(i, 2 * j + 1),
                    })
                    .collect()
            })
            .collect()
    }

    fn map_status(&self) -> String {
        let Some(screen) = self.map.as_ref() else {
            return String::new();
        };
        if let Some(typed) = &screen.goto {
            return format!("go to: {typed}");
        }
        if let Some(saved) = &screen.saved {
            return saved.clone();
        }
        let biome = screen.shown.as_ref().map_or("…", |s| s.biome);
        let detail = screen.error.as_deref().unwrap_or(biome);
        format!(
            "seed {} · {} · 1:{} · centre {},{} · {detail}",
            screen.seed, screen.version, screen.scale, screen.centre.0, screen.centre.1
        )
    }

    fn search_rows(&self, w: usize, body: usize) -> Vec<Vec<Cell>> {
        let Some(search) = self.search.as_ref() else {
            return vec![blank_row(w); body];
        };
        // Scroll just far enough that the selected hit is the last visible row.
        let top = (search.selected + 1).saturating_sub(body);
        let mut rows: Vec<Vec<Cell>> = search
            .hits
            .iter()
            .enumerate()
            .skip(top)
            .take(body)
            .map(|(i, seed)| {
                let prefix = if i == search.selected { "> " } else { "  " };
                text_row(&format!("{prefix}seed {seed}"), w)
            })
            .collect();
        rows.resize(body, blank_row(w));
        rows
    }

    fn search_status(&self) -> String {
        self.search
            .as_ref()
            .map_or_else(String::new, |s| s.status())
    }
}

impl MapScreen {
    fn new(seed: i64, version: String, tree: Tree, centre: (i32, i32), from_search: bool) -> Self {
        Self {
            seed,
            version,
            tree,
            centre,
            scale: 16,
            from_search,
            goto: None,
            saved: None,
            error: None,
            shown: None,
        }
    }

    fn req(&self, w: u32, h: u32) -> Req {
        Req {
            seed: self.seed,
            tree: self.tree,
            centre: self.centre,
            scale: self.scale,
            w,
            h,
        }
    }
}

impl SearchScreen {
    fn new() -> Self {
        Self {
            hits: Vec::new(),
            selected: 0,
            state: State::Stopped,
            checked: Arc::new(AtomicU64::new(0)),
            cancel: Arc::new(AtomicBool::new(false)),
            hit_rx: None,
            worker: None,
            started: Instant::now(),
            took: Duration::ZERO,
        }
    }

    /// Starts a fresh run: no hits, a new counter.
    fn start(&mut self, engine: Arc<Engine>, seeds: spec::Seeds) {
        let (tx, rx) = mpsc::channel();
        let checked = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (count, stop) = (checked.clone(), cancel.clone());
        self.worker = Some(thread::spawn(move || {
            let _ = engine.search_with(&seeds, &count, &stop, |hit| {
                tx.send(hit.seed).map_err(io::Error::other)
            });
        }));
        self.hits.clear();
        self.selected = 0;
        self.state = State::Running;
        self.checked = checked;
        self.cancel = cancel;
        self.hit_rx = Some(rx);
        self.started = Instant::now();
        self.took = Duration::ZERO;
    }

    fn stop(&mut self) {
        self.poll();
        if self.state == State::Done {
            return;
        }
        self.cancel.store(true, Ordering::SeqCst);
        self.hit_rx = None;
        self.took = self.started.elapsed();
        self.state = State::Stopped;
    }

    fn poll(&mut self) {
        let Some(rx) = self.hit_rx.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(seed) => {
                    let at = self.hits.partition_point(|&hit| hit < seed);
                    // A hit above the marker shifts it down, so the marker stays on the same seed.
                    if !self.hits.is_empty() && at <= self.selected {
                        self.selected += 1;
                    }
                    self.hits.insert(at, seed);
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.hit_rx = None;
                    self.state = State::Done;
                    self.took = self.started.elapsed();
                    return;
                }
            }
        }
    }

    fn status(&self) -> String {
        let seeds = self.checked.load(Ordering::SeqCst);
        let took = match self.state {
            State::Running => self.started.elapsed(),
            _ => self.took,
        };
        let rate = if took.is_zero() {
            0
        } else {
            (seeds as f64 / took.as_secs_f64()) as u64
        };
        let state = match self.state {
            State::Stopped => "stopped",
            State::Running => "running",
            State::Done => "done",
        };
        format!(
            "{state} · {} · {seeds} seeds · {rate} seeds/s",
            hits_text(self.hits.len())
        )
    }
}

/// Parses the `--keys` text: `Left Right Up Down Enter Esc`, or one character per token.
pub fn parse_keys(text: &str) -> Result<Vec<Key>, String> {
    text.split_whitespace()
        .map(|token| match token {
            "Left" => Ok(Key::Left),
            "Right" => Ok(Key::Right),
            "Up" => Ok(Key::Up),
            "Down" => Ok(Key::Down),
            "Enter" => Ok(Key::Enter),
            "Esc" => Ok(Key::Esc),
            _ => {
                let mut chars = token.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Ok(Key::Char(c)),
                    _ => Err(format!("unknown key {token:?}")),
                }
            }
        })
        .collect()
}

/// `N hit` or `N hits`.
fn hits_text(n: usize) -> String {
    if n == 1 {
        "1 hit".into()
    } else {
        format!("{n} hits")
    }
}

/// Map pixel rows for a frame of `h` rows: one status line, two pixels per map row.
fn pixel_rows(h: usize) -> usize {
    (2 * h.saturating_sub(1)).max(1)
}

/// Midpoint of two block coordinates, rounded down.
fn mid(a: i32, b: i32) -> i32 {
    (i64::from(a) + i64::from(b)).div_euclid(2) as i32
}

/// Parses `X,Z` from the go-to prompt.
fn parse_centre(text: &str) -> Option<(i32, i32)> {
    let (x, z) = text.split_once(',')?;
    Some((x.trim().parse().ok()?, z.trim().parse().ok()?))
}

fn blank_row(w: usize) -> Vec<Cell> {
    text_row("", w)
}

/// One status-style row: `text` padded or cut to `w` characters.
fn text_row(text: &str, w: usize) -> Vec<Cell> {
    text.chars()
        .chain(std::iter::repeat(' '))
        .take(w)
        .map(|ch| Cell {
            ch,
            fg: WHITE,
            bg: BLACK,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH_SPEC: &str = include_str!("../../../tests/specs/hut-biome-search.toml");

    fn map_app() -> App {
        let mut app = App::new(Start::Map {
            version: "1.21.4".into(),
            seed: 0,
        })
        .unwrap();
        app.resize(80, 24);
        app
    }

    fn keys(app: &mut App, text: &str) {
        for key in parse_keys(text).unwrap() {
            app.key(key);
        }
        app.settle(true);
    }

    fn status(app: &App) -> String {
        let frame = app.frame(80, 24);
        frame[23]
            .iter()
            .map(|c| c.ch)
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    #[test]
    fn zoom_clamps_at_one_to_four_and_one_to_two_fifty_six() {
        let mut app = map_app();
        keys(&mut app, "+ + + +");
        assert!(status(&app).contains("· 1:256 ·"));
        keys(&mut app, "- - - - - - - - - -");
        assert!(status(&app).contains("· 1:4 ·"));
    }

    #[test]
    fn right_pans_a_quarter_view_width() {
        let mut app = map_app();
        keys(&mut app, "Right");
        assert!(status(&app).contains("centre 320,0"));
    }

    #[test]
    fn status_names_seed_version_scale_centre_and_biome() {
        let mut app = map_app();
        app.settle(false);
        assert_eq!(status(&app), "seed 0 · 1.21.4 · 1:16 · centre 0,0 · river");
    }

    #[test]
    fn frame_is_width_by_height_cells() {
        let app = map_app();
        let frame = app.frame(80, 24);
        assert_eq!(frame.len(), 24);
        assert!(frame.iter().all(|row| row.len() == 80));
    }

    #[test]
    fn hit_count_wording() {
        assert_eq!(hits_text(0), "0 hits");
        assert_eq!(hits_text(1), "1 hit");
        assert_eq!(hits_text(2), "2 hits");
    }

    #[test]
    fn go_to_jumps_on_good_text_and_ignores_bad_text() {
        let mut app = map_app();
        keys(&mut app, "g 3 , 4 Enter");
        assert!(status(&app).contains("centre 3,4"));
        keys(&mut app, "g x Enter");
        assert!(status(&app).contains("centre 3,4"));
    }

    #[test]
    fn go_to_prompt_shows_typed_text_and_esc_cancels() {
        let mut app = map_app();
        keys(&mut app, "g 1 2");
        assert_eq!(status(&app), "go to: 12");
        keys(&mut app, "Esc");
        assert!(status(&app).contains("centre 0,0"));
    }

    #[test]
    fn search_rejects_a_seeds_file() {
        let toml = SEARCH_SPEC.replacen("range = [0, 2]", "file = \"x.jsonl\"", 1);
        let spec = spec::parse(&toml).unwrap();
        let err = App::new(Start::Search(spec)).err().unwrap();
        assert_eq!(err, "tui does not read a seeds file; use search");
    }

    #[test]
    fn search_starts_stopped_and_sorts_hits() {
        let spec = spec::parse(SEARCH_SPEC).unwrap();
        let mut app = App::new(Start::Search(spec)).unwrap();
        app.resize(80, 24);
        assert_eq!(status(&app), "stopped · 0 hits · 0 seeds · 0 seeds/s");
        keys(&mut app, "s");
        assert!(status(&app).starts_with("done · 1 hit · 2 seeds"));
    }

    #[test]
    fn go_to_out_of_range_keeps_centre_and_shows_error() {
        let mut app = map_app();
        keys(&mut app, "g - 2 1 4 7 4 8 3 6 4 8 , 0 Enter");
        assert!(status(&app).contains("centre 0,0"));
        assert!(status(&app).contains("invalid --center: view leaves the block"));
    }

    #[test]
    fn ctrl_c_quits_from_either_screen() {
        let mut app = map_app();
        app.key(Key::Interrupt);
        assert!(app.quit());
        let spec = spec::parse(SEARCH_SPEC).unwrap();
        let mut app = App::new(Start::Search(spec)).unwrap();
        app.key(Key::Interrupt);
        assert!(app.quit());
    }

    #[test]
    fn new_hit_above_selection_keeps_marker_on_same_seed() {
        let mut search = SearchScreen::new();
        let (tx, rx) = mpsc::channel();
        search.hit_rx = Some(rx);
        tx.send(10).unwrap();
        search.poll();
        assert_eq!(search.selected, 0);
        tx.send(30).unwrap();
        search.poll();
        search.selected = 1;
        tx.send(20).unwrap();
        search.poll();
        assert_eq!(search.hits, vec![10, 20, 30]);
        assert_eq!(search.hits[search.selected], 30);
    }

    #[test]
    fn stop_after_run_ended_keeps_done_and_hits() {
        let mut search = SearchScreen::new();
        let (tx, rx) = mpsc::channel();
        tx.send(7).unwrap();
        drop(tx);
        search.hit_rx = Some(rx);
        search.state = State::Running;
        search.stop();
        assert!(search.state == State::Done);
        assert_eq!(search.hits, vec![7]);
    }

    #[test]
    fn parse_keys_accepts_tokens_and_rejects_unknown_ones() {
        assert_eq!(
            parse_keys("Left a Enter Esc").unwrap(),
            vec![Key::Left, Key::Char('a'), Key::Enter, Key::Esc]
        );
        assert!(parse_keys("").unwrap().is_empty());
        assert!(parse_keys("xy").is_err());
        assert!(parse_keys("Home").is_err());
    }
}

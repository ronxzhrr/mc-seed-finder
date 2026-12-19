//! Terminal screens for browsing biome maps and running searches.

mod app;
mod render;
#[cfg(any(unix, windows))]
mod terminal;

pub use app::{App, Cell, Key, Start, parse_keys};
#[cfg(any(unix, windows))]
pub use terminal::run_terminal;

/// Interactive terminal mode requires Unix or Windows; `--frame` still works everywhere.
#[cfg(not(any(unix, windows)))]
pub fn run_terminal(_start: Start) -> Result<(), String> {
    Err("tui is unsupported on this platform; use --frame WxH".into())
}

/// Test mode: the frame as `h` lines of `w` characters after `keys`, each line ending in `\n`.
/// With `wait`, every worker is idle after each key; otherwise only the map render is awaited.
pub fn test_frame(
    start: Start,
    w: usize,
    h: usize,
    keys: &[Key],
    wait: bool,
) -> Result<String, String> {
    let mut app = App::new(start)?;
    app.resize(w, h);
    for &key in keys {
        app.key(key);
        if wait {
            app.settle(true);
        }
    }
    app.settle(wait);
    Ok(app
        .frame(w, h)
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| cell.ch)
                .chain(['\n'])
                .collect::<String>()
        })
        .collect())
}

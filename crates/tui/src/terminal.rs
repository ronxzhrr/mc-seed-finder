//! Interactive mode: raw terminal, alternate screen, one full frame per loop.

use crate::{App, Cell, Key, Start};
use std::{
    io::{self, IsTerminal, Write},
    mem, panic, thread,
};

/// Runs the app on the real terminal until `q`. The terminal is restored on every exit path.
pub fn run_terminal(start: Start) -> Result<(), String> {
    if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return Err("tui needs a terminal; use --frame WxH".into());
    }
    let mut app = App::new(start)?;
    let _raw = Raw::enter()?;
    let mut last = (0, 0);
    // The frame last written; an unchanged frame is not sent again.
    let mut drawn = Vec::new();
    loop {
        let (w, h) = window_size();
        if (w, h) != last {
            app.resize(w, h);
            last = (w, h);
        }
        // VMIN 0 and VTIME 1 make this read return after at most 100 ms with no input.
        let mut buf = [0u8; 64];
        // SAFETY: `buf` is valid for `buf.len()` bytes; the return value is checked below.
        let n = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
        if n > 0 {
            for key in keys(&buf[..n as usize]) {
                app.key(key);
            }
        }
        app.poll();
        if app.quit() {
            return Ok(());
        }
        let frame = app.frame(w, h);
        if frame != drawn {
            write_frame(&frame)?;
            drawn = frame;
        }
    }
}

/// Raw mode and the alternate screen, undone on drop and by the panic hook.
struct Raw {
    orig: libc::termios,
}

impl Raw {
    fn enter() -> Result<Raw, String> {
        // SAFETY: `termios` is plain data that tcgetattr fills in; the return value is checked.
        let mut orig: libc::termios = unsafe { mem::zeroed() };
        if unsafe { libc::tcgetattr(0, &mut orig) } != 0 {
            return Err("cannot read terminal settings".into());
        }
        let mut raw = orig;
        // SAFETY: `raw` is a valid termios taken from tcgetattr.
        unsafe { libc::cfmakeraw(&mut raw) };
        raw.c_cc[libc::VMIN] = 0;
        raw.c_cc[libc::VTIME] = 1;
        // SAFETY: `raw` is a valid termios for fd 0.
        if unsafe { libc::tcsetattr(0, libc::TCSANOW, &raw) } != 0 {
            return Err("cannot set terminal to raw mode".into());
        }
        // Built before any write, so a failed write below still restores the terminal on drop.
        let guard = Raw { orig };
        let saved = orig;
        let ui = thread::current().id();
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            // Only a panic on the UI thread leaves the terminal broken; workers are caught.
            if thread::current().id() == ui {
                restore(&saved);
            }
            previous(info);
        }));
        write_bytes(b"\x1b[?1049h\x1b[?25l")?;
        Ok(guard)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        restore(&self.orig);
    }
}

/// Puts back the saved settings and leaves the alternate screen. Safe to call twice.
fn restore(orig: &libc::termios) {
    // SAFETY: `orig` is the termios that was read from fd 0 before raw mode.
    unsafe { libc::tcsetattr(0, libc::TCSANOW, orig) };
    let _ = write_bytes(b"\x1b[?25h\x1b[?1049l");
}

fn write_bytes(bytes: &[u8]) -> Result<(), String> {
    let mut out = io::stdout().lock();
    out.write_all(bytes)
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}

/// Terminal size as (columns, rows), or 80x24 when the query fails.
fn window_size() -> (usize, usize) {
    // SAFETY: `ws` is plain data that TIOCGWINSZ fills in; the return value is checked.
    let mut ws: libc::winsize = unsafe { mem::zeroed() };
    let ok = unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut ws as *mut libc::winsize) } == 0;
    if ok && ws.ws_col > 0 && ws.ws_row > 0 {
        (ws.ws_col as usize, ws.ws_row as usize)
    } else {
        (80, 24)
    }
}

/// Keys in a read: arrows, Enter, a lone Esc, Ctrl-C and printable ASCII. Other bytes are dropped.
fn keys(bytes: &[u8]) -> Vec<Key> {
    let mut keys = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            0x1b if bytes.get(i + 1) == Some(&b'[') => {
                // ESC [ and one final byte; only the arrow finals are mapped.
                keys.extend(match bytes.get(i + 2) {
                    Some(b'A') => Some(Key::Up),
                    Some(b'B') => Some(Key::Down),
                    Some(b'C') => Some(Key::Right),
                    Some(b'D') => Some(Key::Left),
                    _ => None,
                });
                i += 3;
            }
            0x1b => {
                keys.push(Key::Esc);
                i += 1;
            }
            b'\r' | b'\n' => {
                keys.push(Key::Enter);
                i += 1;
            }
            0x03 => {
                keys.push(Key::Interrupt);
                i += 1;
            }
            c @ 0x20..=0x7e => {
                keys.push(Key::Char(char::from(c)));
                i += 1;
            }
            _ => i += 1,
        }
    }
    keys
}

/// Draws the whole frame in one write, cursor home first, lines ended with CRLF.
fn write_frame(frame: &[Vec<Cell>]) -> Result<(), String> {
    let mut out = String::from("\x1b[H");
    for (y, row) in frame.iter().enumerate() {
        // Colours carry over from cell to cell; each row ends with a reset, so every row starts unset.
        let mut colours = None;
        for cell in row {
            if colours != Some((cell.fg, cell.bg)) {
                let [fr, fg, fb] = cell.fg;
                let [br, bg, bb] = cell.bg;
                out += &format!("\x1b[38;2;{fr};{fg};{fb}m\x1b[48;2;{br};{bg};{bb}m");
                colours = Some((cell.fg, cell.bg));
            }
            out.push(cell.ch);
        }
        out += "\x1b[0m";
        if y + 1 < frame.len() {
            out += "\r\n";
        }
    }
    write_bytes(out.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_c_is_an_interrupt_key() {
        assert_eq!(keys(b"\x03q"), vec![Key::Interrupt, Key::Char('q')]);
    }
}

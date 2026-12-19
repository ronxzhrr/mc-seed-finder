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
        for key in read_keys() {
            app.key(key);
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

#[cfg(unix)]
mod platform {
    use super::{Key, keys, mem, panic, thread, write_bytes};

    /// Raw mode and the alternate screen, undone on drop and by the panic hook.
    pub(super) struct Raw {
        orig: libc::termios,
    }

    impl Raw {
        pub(super) fn enter() -> Result<Raw, String> {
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

    /// Reads up to one 100 ms batch of keys from stdin (VMIN 0, VTIME 1).
    pub(super) fn read_keys() -> Vec<Key> {
        let mut buf = [0u8; 64];
        // SAFETY: `buf` is valid for `buf.len()` bytes; the return value is checked below.
        let n = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
        if n > 0 {
            keys(&buf[..n as usize])
        } else {
            Vec::new()
        }
    }

    /// Terminal size as (columns, rows), or 80x24 when the query fails.
    pub(super) fn window_size() -> (usize, usize) {
        // SAFETY: `ws` is plain data that TIOCGWINSZ fills in; the return value is checked.
        let mut ws: libc::winsize = unsafe { mem::zeroed() };
        let ok = unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut ws as *mut libc::winsize) } == 0;
        if ok && ws.ws_col > 0 && ws.ws_row > 0 {
            (ws.ws_col as usize, ws.ws_row as usize)
        } else {
            (80, 24)
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::{Key, mem, panic, thread, translate_win_key, write_bytes};
    use std::ffi::c_void;

    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
    const ENABLE_LINE_INPUT: u32 = 0x0002;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;
    const ENABLE_WINDOW_INPUT: u32 = 0x0008;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    const DISABLE_NEWLINE_AUTO_RETURN: u32 = 0x0008;
    const WAIT_OBJECT_0: u32 = 0;
    const KEY_EVENT: u16 = 0x0001;

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct Coord {
        x: i16,
        y: i16,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct SmallRect {
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct ConsoleScreenBufferInfo {
        size: Coord,
        cursor_position: Coord,
        attributes: u16,
        window: SmallRect,
        maximum_window_size: Coord,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct KeyEventRecord {
        key_down: i32,
        repeat_count: u16,
        virtual_key_code: u16,
        virtual_scan_code: u16,
        unicode_char: u16,
        control_key_state: u32,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    union InputEvent {
        key_event: KeyEventRecord,
        _pad: [u32; 4],
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct InputRecord {
        event_type: u16,
        event: InputEvent,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
        fn GetConsoleScreenBufferInfo(
            handle: *mut c_void,
            info: *mut ConsoleScreenBufferInfo,
        ) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
        fn ReadConsoleInputW(
            handle: *mut c_void,
            buffer: *mut InputRecord,
            length: u32,
            read: *mut u32,
        ) -> i32;
    }

    fn std_handle(kind: u32) -> Option<*mut c_void> {
        // SAFETY: `GetStdHandle` accepts standard handle constants and returns a handle or sentinel.
        let handle = unsafe { GetStdHandle(kind) };
        if handle.is_null() || handle == (-1isize) as *mut c_void {
            None
        } else {
            Some(handle)
        }
    }

    /// Raw console mode and alternate screen, undone on drop and by the panic hook.
    pub(super) struct Raw {
        orig_in: u32,
        orig_out: u32,
    }

    impl Raw {
        pub(super) fn enter() -> Result<Raw, String> {
            let stdin = std_handle(STD_INPUT_HANDLE)
                .ok_or_else(|| "cannot open console input handle".to_string())?;
            let stdout = std_handle(STD_OUTPUT_HANDLE)
                .ok_or_else(|| "cannot open console output handle".to_string())?;
            let mut orig_in = 0u32;
            let mut orig_out = 0u32;
            // SAFETY: valid console handles and out-pointers; return values are checked.
            if unsafe { GetConsoleMode(stdin, &mut orig_in) } == 0
                || unsafe { GetConsoleMode(stdout, &mut orig_out) } == 0
            {
                return Err("cannot read console mode".into());
            }
            let vt_out = orig_out | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
            // SAFETY: `stdout` is a valid console handle.
            let vt_ok = unsafe {
                SetConsoleMode(stdout, vt_out | DISABLE_NEWLINE_AUTO_RETURN) != 0
                    || SetConsoleMode(stdout, vt_out) != 0
            };
            if !vt_ok {
                return Err("cannot enable virtual terminal output".into());
            }
            let raw_in = (orig_in
                & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT))
                | ENABLE_WINDOW_INPUT;
            // SAFETY: `stdin` is a valid console handle.
            if unsafe { SetConsoleMode(stdin, raw_in) } == 0 {
                // SAFETY: restore output mode before returning error.
                unsafe { SetConsoleMode(stdout, orig_out) };
                return Err("cannot set console to raw mode".into());
            }
            let guard = Raw { orig_in, orig_out };
            let ui = thread::current().id();
            let previous = panic::take_hook();
            panic::set_hook(Box::new(move |info| {
                if thread::current().id() == ui {
                    restore(orig_in, orig_out);
                }
                previous(info);
            }));
            write_bytes(b"\x1b[?1049h\x1b[?25l")?;
            Ok(guard)
        }
    }

    impl Drop for Raw {
        fn drop(&mut self) {
            restore(self.orig_in, self.orig_out);
        }
    }

    fn restore(orig_in: u32, orig_out: u32) {
        let _ = write_bytes(b"\x1b[?25h\x1b[?1049l");
        if let Some(stdin) = std_handle(STD_INPUT_HANDLE) {
            // SAFETY: `orig_in` was read from `GetConsoleMode` before entering raw mode.
            unsafe { SetConsoleMode(stdin, orig_in) };
        }
        if let Some(stdout) = std_handle(STD_OUTPUT_HANDLE) {
            // SAFETY: `orig_out` was read from `GetConsoleMode` before entering raw mode.
            unsafe { SetConsoleMode(stdout, orig_out) };
        }
    }

    /// Waits up to 100 ms for console input events and translates key presses.
    pub(super) fn read_keys() -> Vec<Key> {
        let Some(stdin) = std_handle(STD_INPUT_HANDLE) else {
            return Vec::new();
        };
        // SAFETY: `stdin` is a valid console input handle.
        if unsafe { WaitForSingleObject(stdin, 100) } != WAIT_OBJECT_0 {
            return Vec::new();
        }
        let mut records: [InputRecord; 32] = unsafe { mem::zeroed() };
        let mut count = 0u32;
        // SAFETY: `records` has space for `records.len()` items; `count` receives the amount read.
        let ok = unsafe {
            ReadConsoleInputW(
                stdin,
                records.as_mut_ptr(),
                records.len() as u32,
                &mut count,
            )
        };
        if ok == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for record in &records[..count as usize] {
            if record.event_type == KEY_EVENT {
                // SAFETY: `event_type == KEY_EVENT` selects the `key_event` union variant.
                let ev = unsafe { record.event.key_event };
                if ev.key_down != 0
                    && let Some(key) = translate_win_key(
                        ev.virtual_key_code,
                        ev.unicode_char,
                        ev.control_key_state,
                    )
                {
                    let repeats = usize::from(ev.repeat_count.clamp(1, 16));
                    for _ in 0..repeats {
                        out.push(key);
                    }
                }
            }
        }
        out
    }

    /// Terminal viewport size as (columns, rows), or 80x24 when the query fails.
    pub(super) fn window_size() -> (usize, usize) {
        let Some(stdout) = std_handle(STD_OUTPUT_HANDLE) else {
            return (80, 24);
        };
        let mut info = ConsoleScreenBufferInfo::default();
        // SAFETY: `stdout` is a valid console handle and `info` is a valid out-pointer.
        let ok = unsafe { GetConsoleScreenBufferInfo(stdout, &mut info) } != 0;
        let w = i32::from(info.window.right) - i32::from(info.window.left) + 1;
        let h = i32::from(info.window.bottom) - i32::from(info.window.top) + 1;
        if ok && w > 0 && h > 0 {
            (w as usize, h as usize)
        } else {
            (80, 24)
        }
    }
}

use platform::{Raw, read_keys, window_size};

fn write_bytes(bytes: &[u8]) -> Result<(), String> {
    let mut out = io::stdout().lock();
    out.write_all(bytes)
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}

/// Keys in a Unix byte read: arrows, Enter, a lone Esc, Ctrl-C and printable ASCII.
#[cfg(any(unix, test))]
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

/// Translates a Windows `KEY_EVENT_RECORD` into a TUI `Key`.
#[cfg(any(windows, test))]
fn translate_win_key(vk: u16, ch: u16, ctrl_state: u32) -> Option<Key> {
    const RIGHT_CTRL_PRESSED: u32 = 0x0004;
    const LEFT_CTRL_PRESSED: u32 = 0x0008;
    const VK_RETURN: u16 = 0x0D;
    const VK_ESCAPE: u16 = 0x1B;
    const VK_LEFT: u16 = 0x25;
    const VK_UP: u16 = 0x26;
    const VK_RIGHT: u16 = 0x27;
    const VK_DOWN: u16 = 0x28;

    let ctrl = ctrl_state & (RIGHT_CTRL_PRESSED | LEFT_CTRL_PRESSED) != 0;
    if ch == 0x03 || (ctrl && vk == u16::from(b'C')) {
        return Some(Key::Interrupt);
    }
    match vk {
        VK_UP => Some(Key::Up),
        VK_DOWN => Some(Key::Down),
        VK_LEFT => Some(Key::Left),
        VK_RIGHT => Some(Key::Right),
        VK_RETURN => Some(Key::Enter),
        VK_ESCAPE => Some(Key::Esc),
        _ if (0x20..=0x7e).contains(&ch) => Some(Key::Char(char::from(ch as u8))),
        _ => None,
    }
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

    #[test]
    fn windows_key_events_map_to_tui_keys() {
        assert_eq!(translate_win_key(0x26, 0, 0), Some(Key::Up));
        assert_eq!(translate_win_key(0x28, 0, 0), Some(Key::Down));
        assert_eq!(translate_win_key(0x25, 0, 0), Some(Key::Left));
        assert_eq!(translate_win_key(0x27, 0, 0), Some(Key::Right));
        assert_eq!(translate_win_key(0x0D, b'\r' as u16, 0), Some(Key::Enter));
        assert_eq!(translate_win_key(0x1B, 0x1B, 0), Some(Key::Esc));
        assert_eq!(
            translate_win_key(b'C' as u16, 0x03, 0x0008),
            Some(Key::Interrupt)
        );
        assert_eq!(
            translate_win_key(b'C' as u16, 0, 0x0004),
            Some(Key::Interrupt)
        );
        assert_eq!(
            translate_win_key(b'Q' as u16, b'q' as u16, 0),
            Some(Key::Char('q'))
        );
        assert_eq!(translate_win_key(0x10, 0, 0), None);
    }
}

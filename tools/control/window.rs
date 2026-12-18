//! Windows GUI entry point, built next to mc-seed-finder.exe by build-windows.cmd.
#![windows_subsystem = "windows"]
use std::{
    env,
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
    process::Command,
};

const BAKED_PYTHONW: Option<&str> = option_env!("SEED_FINDER_PYTHONW");

fn resolve_pythonw(
    folder: &Path,
    path_var: Option<&OsStr>,
    baked: Option<&str>,
) -> io::Result<PathBuf> {
    if let Some(candidate) = baked.map(Path::new)
        && candidate.is_absolute()
        && candidate.is_file()
    {
        return Ok(candidate.to_path_buf());
    }
    if let Some(paths) = path_var {
        for dir in env::split_paths(paths) {
            if !dir.is_absolute() || dir == folder {
                continue;
            }
            let candidate = dir.join("pythonw.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "Could not locate pythonw.exe on PATH.",
    ))
}

fn start(folder: &Path) -> io::Result<()> {
    let engine = folder.join("mc-seed-finder.exe");
    let root = folder
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::other("Expected target/release"))?;
    let panel = root.join("tools/control/panel.py");
    if !engine.is_file() || !panel.is_file() {
        return Err(io::Error::other(
            "Keep SeedFinder.exe in the project target/release directory.",
        ));
    }
    let path_var = env::var_os("PATH");
    let pythonw = resolve_pythonw(folder, path_var.as_deref(), BAKED_PYTHONW)?;
    let status = Command::new(pythonw)
        .current_dir(root)
        .arg("-I")
        .arg(panel)
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("Panel exited with {status}")));
    }
    Ok(())
}

#[cfg(windows)]
fn report(message: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            owner: *mut std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            flags: u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let text = wide(message);
    let title = wide("Seed Finder");
    // SAFETY: both NUL-terminated buffers outlive the synchronous dialog.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10);
    }
}

fn main() {
    let result = env::current_exe().and_then(|exe| {
        start(
            exe.parent()
                .ok_or_else(|| io::Error::other("Missing application directory"))?,
        )
    });
    if let Err(error) = result {
        let msg = format!(
            "Could not open Seed Finder. Check that Python 3.10+ with Tk and pythonw.exe are on PATH.\n\n{error}"
        );
        #[cfg(windows)]
        report(&msg);
        #[cfg(not(windows))]
        eprintln!("{msg}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "mc-seed-finder-window-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn skips_launcher_dir_and_relative_path_entries() {
        let root = scratch("path");
        let app_dir = root.join("release");
        let py_dir = root.join("python");
        fs::create_dir_all(&app_dir).unwrap();
        fs::create_dir_all(&py_dir).unwrap();
        fs::write(app_dir.join("pythonw.exe"), b"decoy").unwrap();
        let real = py_dir.join("pythonw.exe");
        fs::write(&real, b"real").unwrap();

        let joined = env::join_paths([Path::new("."), &app_dir, &py_dir]).unwrap();
        let found = resolve_pythonw(&app_dir, Some(joined.as_os_str()), None).unwrap();
        assert_eq!(found, real);

        let baked_only = resolve_pythonw(&app_dir, None, real.to_str()).unwrap();
        assert_eq!(baked_only, real);

        let missing_baked =
            resolve_pythonw(&app_dir, Some(joined.as_os_str()), Some("/nonexistent/pythonw.exe"))
                .unwrap();
        assert_eq!(missing_baked, real);

        fs::remove_dir_all(&root).unwrap();
    }
}

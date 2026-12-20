//! Biome map rendering: sampling, colours and image encoding. No file I/O.

mod colours;

use biome::{Biome, Noise, Tree};
use rayon::prelude::*;
use std::path::Path;

pub use colours::COLOURS;

/// Blocks per pixel a view may use.
pub const SCALES: [i32; 9] = [1, 2, 4, 8, 16, 32, 64, 128, 256];

/// A pixel grid over the world: `w` x `h` pixels of `scale` blocks, north row first.
pub struct View {
    pub x0: i32,
    pub z0: i32,
    pub w: u32,
    pub h: u32,
    pub scale: i32,
    pub y: i32,
}

impl View {
    /// Centres a `w` x `h` view on block (`x`, `z`), aligned to `scale`.
    pub fn centred(x: i32, z: i32, w: u32, h: u32, scale: i32, y: i32) -> Result<View, String> {
        if !SCALES.contains(&scale) {
            return Err("invalid --scale: use 1, 2, 4, 8, 16, 32, 64, 128 or 256".into());
        }
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
            return Err("invalid --size: each side 1..=4096".into());
        }
        let origin = |c: i32, n: u32| {
            let s = i64::from(scale);
            i32::try_from(i64::from(c).div_euclid(s) * s - i64::from(n / 2) * s)
                .map_err(|_| "invalid --center: view leaves the block range".to_string())
        };
        Ok(View {
            x0: origin(x, w)?,
            z0: origin(z, h)?,
            w,
            h,
            scale,
            y,
        })
    }

    /// Inclusive block bounds (min, max) of the view, or an error when its far edge leaves i32.
    pub fn area(&self) -> Result<([i32; 2], [i32; 2]), String> {
        let far = |origin: i32, n: u32| {
            i32::try_from(i64::from(origin) + i64::from(n) * i64::from(self.scale) - 1)
                .map_err(|_| "invalid --center: view leaves the block range".to_string())
        };
        Ok((
            [self.x0, self.z0],
            [far(self.x0, self.w)?, far(self.z0, self.h)?],
        ))
    }
}

/// Biome at each pixel, row-major with row 0 north. Rows are sampled in parallel.
pub fn biomes(seed: i64, tree: Tree, view: &View) -> Vec<Biome> {
    let noise = Noise::new(seed);
    let (s, w) = (view.scale, view.w as usize);
    let qy = view.y.div_euclid(4);
    let mut out = vec![Biome(0); w * view.h as usize];
    out.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
        let qz = quart(view.z0, s, j);
        for (i, pixel) in row.iter_mut().enumerate() {
            let qx = quart(view.x0, s, i);
            *pixel = tree.biome(&noise.climate(qx, qy, qz));
        }
    });
    out
}

/// Cubiomes ids (and `COLOURS` rows) of the five Nether biomes.
pub const NETHER_BIOMES: [(u8, &str); 5] = [
    (8, "nether_wastes"),
    (170, "soul_sand_valley"),
    (171, "crimson_forest"),
    (172, "warped_forest"),
    (173, "basalt_deltas"),
];

/// Nether biome at each pixel, laid out like [`biomes`]; the view's `y` is ignored.
pub fn nether_biomes(seed: i64, view: &View) -> Vec<Biome> {
    let nether = nether::Nether::new(seed);
    let (s, w) = (view.scale, view.w as usize);
    let mut out = vec![Biome(0); w * view.h as usize];
    out.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
        let qz = quart(view.z0, s, j);
        for (i, pixel) in row.iter_mut().enumerate() {
            let name = nether.biome(quart(view.x0, s, i), qz);
            *pixel = Biome(NETHER_BIOMES.iter().find(|(_, n)| *n == name).unwrap().0);
        }
    });
    out
}

/// Quart index at the centre of pixel `k` along an axis that starts at `origin`.
pub fn quart(origin: i32, scale: i32, k: usize) -> i32 {
    if scale < 4 {
        // Several pixels share a quart; `origin` is a multiple of `scale`.
        return (origin + k as i32 * scale).div_euclid(4);
    }
    (origin / scale + k as i32) * (scale / 4) + (scale / 4) / 2
}

/// RGB bytes for the view, with a black 3x3 marker on each hut inside it.
pub fn rgb(view: &View, biomes: &[Biome], huts: &[[i32; 2]]) -> Vec<u8> {
    let mut out: Vec<u8> = biomes
        .iter()
        .flat_map(|b| COLOURS[usize::from(b.0)])
        .collect();
    let (s, w, h) = (i64::from(view.scale), i64::from(view.w), i64::from(view.h));
    for &[hx, hz] in huts {
        let dx = i64::from(hx) - i64::from(view.x0);
        let dz = i64::from(hz) - i64::from(view.z0);
        if !(0..w * s).contains(&dx) || !(0..h * s).contains(&dz) {
            continue;
        }
        let (i, j) = (dx / s, dz / s);
        for y in j - 1..=j + 1 {
            for x in i - 1..=i + 1 {
                if (0..w).contains(&x) && (0..h).contains(&y) {
                    let p = ((y * w + x) * 3) as usize;
                    out[p..p + 3].fill(0);
                }
            }
        }
    }
    out
}

/// 8-bit RGB PNG of `rgb` (w x h x 3 bytes).
pub fn encode_png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(rgb).expect("png data");
    writer.finish().expect("png finish");
    out
}

/// Binary PPM (P6) of `rgb` (w x h x 3 bytes).
pub fn encode_ppm(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(rgb);
    out
}

/// Default PNG path for a map of `seed`: `out/YYYYMMDD-HHMMSS-map-<seed>/map.png`, local time.
/// A second run in the same second gets `-2`, `-3`, … so an older run is never overwritten.
pub fn default_out(seed: i64) -> Result<String, String> {
    let name = free_name(Path::new("out"), &format!("{}-map-{seed}", run_stamp()?))?;
    Ok(format!("out/{name}/map.png"))
}

/// `name`, or the first of `name-2`, `name-3`, … with no folder under `base` yet.
fn free_name(base: &Path, name: &str) -> Result<String, String> {
    let mut candidate = name.to_string();
    let mut n = 1;
    while base
        .join(&candidate)
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        n += 1;
        candidate = format!("{name}-{n}");
    }
    Ok(candidate)
}

/// Local time as `YYYYMMDD-HHMMSS` for run folder names.
#[cfg(unix)]
pub fn run_stamp() -> Result<String, String> {
    // SAFETY: `tm` is a valid out-parameter; `localtime_r` returns null on failure, checked below.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return Err("cannot read local time".into());
        }
        tm
    };
    Ok(format_stamp(
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
    ))
}

/// Local time as `YYYYMMDD-HHMMSS` for run folder names via Win32 `GetLocalTime`.
#[cfg(windows)]
pub fn run_stamp() -> Result<String, String> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }
    let mut st = std::mem::MaybeUninit::<SystemTime>::uninit();
    // SAFETY: `GetLocalTime` initializes all fields of a valid `SYSTEMTIME` out-pointer.
    let st = unsafe {
        GetLocalTime(st.as_mut_ptr());
        st.assume_init()
    };
    Ok(format_stamp(
        i32::from(st.year),
        i32::from(st.month),
        i32::from(st.day),
        i32::from(st.hour),
        i32::from(st.minute),
        i32::from(st.second),
    ))
}

#[cfg(not(any(unix, windows)))]
pub fn run_stamp() -> Result<String, String> {
    Err("local time is unsupported on this platform; pass --out".into())
}

fn format_stamp(year: i32, month: i32, day: i32, hour: i32, min: i32, sec: i32) -> String {
    format!("{year:04}{month:02}{day:02}-{hour:02}{min:02}{sec:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn hut_markers_clip_to_view() {
        let view = View {
            x0: 0,
            z0: 0,
            w: 3,
            h: 3,
            scale: 4,
            y: 64,
        };
        // Plains is not black, so every black pixel is a marker.
        // Hut (0,0) paints 2x2 at the corner, hut (8,8) paints 2x2 overlapping by one,
        // hut (-1,0) lies outside the view.
        let bytes = rgb(&view, &[Biome(1); 9], &[[0, 0], [8, 8], [-1, 0]]);
        let black = bytes
            .chunks(3)
            .filter(|p| p.iter().all(|&c| c == 0))
            .count();
        assert_eq!(black, 7);
    }

    #[test]
    fn free_name_skips_existing_run_folders() {
        let base = std::env::temp_dir().join(format!("map-free-name-{}", std::process::id()));
        fs::create_dir_all(base.join("stamp-map-7")).unwrap();
        fs::create_dir_all(base.join("stamp-map-7-2")).unwrap();
        assert_eq!(free_name(&base, "stamp-map-8").unwrap(), "stamp-map-8");
        assert_eq!(free_name(&base, "stamp-map-7").unwrap(), "stamp-map-7-3");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn view_area_is_inclusive_and_fails_past_i32() {
        let view = View::centred(0, 0, 80, 46, 16, 64).unwrap();
        let (min, max) = view.area().unwrap();
        assert_eq!(min, [view.x0, view.z0]);
        assert_eq!(max, [view.x0 + 80 * 16 - 1, view.z0 + 46 * 16 - 1]);
        let edge = View::centred(i32::MAX - 100, 0, 80, 46, 16, 64).unwrap();
        assert!(edge.area().is_err());
    }

    #[test]
    fn encoders_write_expected_headers() {
        let png = encode_png(2, 3, &[0; 18]);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..24], &[0, 0, 0, 2, 0, 0, 0, 3]);
        assert_eq!((png[24], png[25]), (8, 2)); // 8-bit, RGB
        assert_eq!(
            encode_ppm(2, 1, &[1, 2, 3, 4, 5, 6]),
            b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06"
        );
    }

    #[test]
    fn run_stamp_has_expected_layout() {
        assert_eq!(format_stamp(2026, 2, 5, 9, 8, 7), "20260205-090807");
        let stamp = run_stamp().unwrap();
        let bytes = stamp.as_bytes();
        assert_eq!(bytes.len(), 15);
        assert_eq!(bytes[8], b'-');
        assert!(bytes[..8].iter().all(u8::is_ascii_digit));
        assert!(bytes[9..].iter().all(u8::is_ascii_digit));
    }
}

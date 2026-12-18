use std::sync::atomic::{AtomicU8, Ordering};

/// Requested compute backend from `--backend` or `MC_BACKEND`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Auto,
    Scalar,
    Simd,
    Gpu,
    Hybrid,
}

/// Active CPU execution backend resolved for this process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveBackend {
    Scalar,
    Simd,
}

const UNINIT: u8 = 0;
const SCALAR: u8 = 1;
const SIMD: u8 = 2;

static ACTIVE: AtomicU8 = AtomicU8::new(UNINIT);

/// Returns whether this CPU supports the zero-dependency SIMD backend
/// (`aarch64` NEON or `x86_64` AVX2).
#[inline]
pub fn simd_supported() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        true
    }
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        false
    }
}

/// Name of the compiled/detected SIMD instruction set, or `"scalar"`.
pub fn simd_arch_name() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        "neon"
    }
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            "avx2"
        } else {
            "scalar"
        }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        "scalar"
    }
}

pub fn parse(value: &str) -> Result<Backend, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "auto" => Ok(Backend::Auto),
        "scalar" => Ok(Backend::Scalar),
        "simd" => Ok(Backend::Simd),
        "gpu" => Ok(Backend::Gpu),
        "hybrid" => Ok(Backend::Hybrid),
        _ => Err("invalid --backend: use auto, scalar, simd, gpu or hybrid".into()),
    }
}

pub fn resolve(requested: Backend) -> Result<ActiveBackend, String> {
    match requested {
        Backend::Auto => Ok(if simd_supported() {
            ActiveBackend::Simd
        } else {
            ActiveBackend::Scalar
        }),
        Backend::Scalar => Ok(ActiveBackend::Scalar),
        Backend::Simd => {
            if simd_supported() {
                Ok(ActiveBackend::Simd)
            } else {
                Err("simd backend is not supported on this CPU; use --backend scalar or auto".into())
            }
        }
        Backend::Gpu | Backend::Hybrid => Err(
            "gpu/hybrid backend is only supported for 'pool monument-quads' (macOS Metal / Linux CUDA); use --backend auto|scalar|simd for CPU commands"
                .into(),
        ),
    }
}

pub fn set_active(backend: ActiveBackend) {
    let raw = match backend {
        ActiveBackend::Scalar => SCALAR,
        ActiveBackend::Simd => SIMD,
    };
    ACTIVE.store(raw, Ordering::Relaxed);
}

#[inline(always)]
pub fn active() -> ActiveBackend {
    match ACTIVE.load(Ordering::Relaxed) {
        SCALAR => ActiveBackend::Scalar,
        SIMD => ActiveBackend::Simd,
        _ => {
            let resolved = if simd_supported() {
                ActiveBackend::Simd
            } else {
                ActiveBackend::Scalar
            };
            set_active(resolved);
            resolved
        }
    }
}

#[inline(always)]
pub fn use_simd() -> bool {
    active() == ActiveBackend::Simd
}

/// Parse requested backend with CLI flag taking precedence over `MC_BACKEND`.
pub fn requested_from_env_and_flag(flag: Option<&str>) -> Result<Backend, String> {
    let env_val = std::env::var("MC_BACKEND").ok();
    match flag {
        Some(v) => parse(v),
        None => match env_val.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(v) => parse(v),
            None => Ok(Backend::Auto),
        },
    }
}

/// Resolve and activate CPU backend with CLI flag taking precedence over `MC_BACKEND`.
pub fn init_from_env_and_flag(flag: Option<&str>) -> Result<ActiveBackend, String> {
    let chosen = requested_from_env_and_flag(flag)?;
    let active = resolve(chosen)?;
    set_active(active);
    Ok(active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_resolve_contract() {
        assert_eq!(parse("auto").unwrap(), Backend::Auto);
        assert_eq!(parse("SCALAR").unwrap(), Backend::Scalar);
        assert_eq!(parse(" simd ").unwrap(), Backend::Simd);
        assert_eq!(parse("gpu").unwrap(), Backend::Gpu);
        assert_eq!(parse("HYBRID").unwrap(), Backend::Hybrid);
        assert!(parse("llvmpipe").is_err());

        assert_eq!(resolve(Backend::Scalar).unwrap(), ActiveBackend::Scalar);
        let auto = resolve(Backend::Auto).unwrap();
        assert_eq!(
            auto,
            if simd_supported() {
                ActiveBackend::Simd
            } else {
                ActiveBackend::Scalar
            }
        );
        assert!(
            resolve(Backend::Gpu)
                .unwrap_err()
                .contains("pool monument-quads")
        );
        assert!(
            resolve(Backend::Hybrid)
                .unwrap_err()
                .contains("pool monument-quads")
        );
    }
}

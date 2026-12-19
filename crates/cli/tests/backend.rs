use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mc-seed-finder"))
}

#[test]
fn backend_flag_and_env_validation() {
    // Unknown backend -> exit 2
    let out = bin()
        .args([
            "--backend",
            "bogus",
            "biome",
            "--version",
            "1.21.4",
            "--seed",
            "0",
            "--at",
            "0,64,0",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("invalid --backend"));

    // GPU and hybrid backends are rejected on CPU-only subcommands -> exit 2
    for mode in ["gpu", "hybrid"] {
        let out = bin()
            .args([
                "biome",
                "--backend",
                mode,
                "--version",
                "1.21.4",
                "--seed",
                "0",
                "--at",
                "0,64,0",
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("pool monument-quads"));
    }

    // Missing explicit MC_GPU_BIN on pool monument-quads -> exit 2
    let unused_out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("mc-seed-finder-unused-{}.bin", std::process::id()));
    let out = bin()
        .env("MC_GPU_BIN", "/nonexistent/monument-quads-gpu")
        .args([
            "--backend",
            "gpu",
            "pool",
            "monument-quads",
            "--radius",
            "160",
            "--hi",
            "0..4",
            "--out",
            unused_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("MC_GPU_BIN"));

    // Invalid MC_BACKEND env var -> exit 2
    let out = bin()
        .env("MC_BACKEND", "llvmpipe")
        .args([
            "biome",
            "--version",
            "1.21.4",
            "--seed",
            "0",
            "--at",
            "0,64,0",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));

    // CLI --backend overrides invalid MC_BACKEND? No, CLI overrides valid/invalid env:
    let out = bin()
        .env("MC_BACKEND", "gpu")
        .args([
            "--backend",
            "scalar",
            "biome",
            "--version",
            "1.21.4",
            "--seed",
            "0",
            "--at",
            "0,64,0",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn scalar_and_simd_cli_outputs_are_identical() {
    let run_with = |backend: &str, args: &[&str]| {
        let out = bin()
            .env_remove("MC_BACKEND")
            .arg("--backend")
            .arg(backend)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "backend={backend} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };

    // 1. Overworld biome sampling across diverse coords
    let biome_args = [
        "biome",
        "--version",
        "1.21.4",
        "--seed",
        "123456789",
        "--at",
        "0,64,0",
        "--at",
        "860220,16,708904",
        "--at",
        "-123456,-48,654321",
    ];
    let s = run_with("scalar", &biome_args);
    let a = run_with("auto", &biome_args);
    assert_eq!(s, a);
    if engine::backend::simd_supported() {
        assert_eq!(s, run_with("simd", &biome_args));
    }

    // 2. low_y_hut locate (exercises phase1 batching + phase2 + biome)
    let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("backend-lowy-{}.toml", std::process::id()));
    std::fs::write(
        &tmp,
        "version = \"1.21.4\"\n[area]\nmin = [-50000, -50000]\nmax = [50000, 50000]\n[[condition]]\ntype = \"low_y_hut\"\nradius = 50000\nmax_avg_y = -40\n",
    )
    .unwrap();
    let locate_args = [
        "locate",
        tmp.to_str().unwrap(),
        "--seed",
        "-143551518615525778",
    ];
    let s_loc = run_with("scalar", &locate_args);
    assert!(
        !s_loc.is_empty(),
        "expected known low-Y huts on fixture seed"
    );
    if engine::backend::simd_supported() {
        assert_eq!(s_loc, run_with("simd", &locate_args));
    }
    let _ = std::fs::remove_file(&tmp);
}

#[cfg(any(unix, windows))]
#[test]
fn hybrid_and_gpu_pool_dispatch_matches_cpu_bytes() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("backend-hybrid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Stand-in helper that delegates to CPU mc-seed-finder so this test runs on
    // GPU-less CI runners while exercising the exact subprocess + atomic merge contract.
    let exe = env!("CARGO_BIN_EXE_mc-seed-finder");
    #[cfg(unix)]
    let helper = {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("mock-gpu-helper.sh");
        std::fs::write(
            &path,
            format!("#!/bin/sh\nexec \"{exe}\" --backend scalar pool monument-quads \"$@\"\n"),
        )
        .unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).unwrap();
        path
    };
    #[cfg(windows)]
    let helper = {
        let path = dir.join("mock-gpu-helper.cmd");
        std::fs::write(
            &path,
            format!("@echo off\r\n\"{exe}\" --backend scalar pool monument-quads %*\r\n"),
        )
        .unwrap();
        path
    };

    let cpu_out = dir.join("cpu.bin");
    let gpu_out = dir.join("gpu.bin");
    let hyb_out = dir.join("hybrid.bin");

    // Range containing known L3 monument base 156105864941672 (hi = 148874154)
    let hi = "148874152..148874156";
    for (mode, path) in [
        ("scalar", &cpu_out),
        ("gpu", &gpu_out),
        ("hybrid", &hyb_out),
    ] {
        let out = bin()
            .env_remove("MC_BACKEND")
            .env("MC_GPU_BIN", &helper)
            .env("MC_GPU_SPLIT", "0.5")
            .args([
                "--backend",
                mode,
                "pool",
                "monument-quads",
                "--radius",
                "160",
                "--hi",
                hi,
                "--out",
                path.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "mode={mode} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let cpu_bytes = std::fs::read(&cpu_out).unwrap();
    assert!(!cpu_bytes.is_empty(), "expected L3 monument base in range");
    assert_eq!(cpu_bytes, std::fs::read(&gpu_out).unwrap());
    assert_eq!(cpu_bytes, std::fs::read(&hyb_out).unwrap());

    let _ = std::fs::remove_dir_all(&dir);
}

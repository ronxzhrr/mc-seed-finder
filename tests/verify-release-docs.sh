#!/usr/bin/env bash
# Pinned check: public documentation, structure references, TOML examples,
# macOS+Linux+Windows CI/release workflows, and privacy hygiene.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

if command -v python3 >/dev/null 2>&1 && python3 -c "import sys" >/dev/null 2>&1; then
    PYTHON=python3
else
    PYTHON=python
fi

"$PYTHON" -I - <<'PY'
import os
import pathlib
import re
import subprocess
import sys

root = pathlib.Path(".")

# 1. Core public docs
readme_path = root / "README.md"
spec_doc_path = root / "docs/spec-format.md"
arch_doc_path = root / "docs/architecture.md"
ref_readme_path = root / "docs/ref/README.md"

for p in [readme_path, spec_doc_path, arch_doc_path, ref_readme_path]:
    assert p.is_file(), f"missing required doc: {p}"

readme = readme_path.read_text(encoding="utf-8")
for needle in [
    "Not an official Minecraft product",
    "MIT License",
    "docs/spec-format.md",
    "docs/architecture.md",
    "docs/ref/README.md",
    "THIRD_PARTY_NOTICES.md",
    "Windows",
]:
    assert needle in readme, f"README.md missing {needle!r}"

spec_doc = spec_doc_path.read_text(encoding="utf-8")
for needle in [
    "--backend",
    "MC_BACKEND",
    "MC_GPU_BIN",
    "MC_GPU_SPLIT",
    "hybrid",
    "tools/metal/build.sh",
    "tools/cuda/build.sh",
    "--preset",
    "presets",
    "scout all",
    "god-seed",
    "quad-witch",
    "quad-monument",
    "quad-trial",
    "fortress-ssv",
    "low-y-hut",
]:
    assert needle in spec_doc, f"docs/spec-format.md missing {needle!r}"

arch_doc = arch_doc_path.read_text(encoding="utf-8")
for needle in [
    "mcrng",
    "biome",
    "nether",
    "lowy",
    "spec",
    "engine",
    "map",
    "tui",
    "mc-seed-finder",
    "L0",
    "L1",
    "L4",
    "L5",
    "MC_BACKEND",
]:
    assert needle in arch_doc, f"docs/architecture.md missing {needle!r}"

# 2. Structure reference docs (README + all 20 linked structure refs)
ref_readme = ref_readme_path.read_text(encoding="utf-8")
linked_refs = sorted(set(re.findall(r"\(\./([a-z0-9-]+\.md)\)", ref_readme)))
assert len(linked_refs) == 20, f"expected 20 structure ref links in docs/ref/README.md, got {len(linked_refs)}"
ref_files = [ref_readme_path]
for name in linked_refs:
    p = root / "docs/ref" / name
    assert p.is_file(), f"missing structure ref doc: {p}"
    ref_files.append(p)
actual_ref_mds = sorted((root / "docs/ref").glob("*.md"))
assert len(actual_ref_mds) == 21, f"expected 21 markdown files in docs/ref/, got {len(actual_ref_mds)}"

# 3. Validate all examples/*.toml against mc-seed-finder check
expected_examples = [
    "examples/god-seed.toml",
    "examples/quad-witch.toml",
    "examples/quad-monument.toml",
    "examples/fortress-ssv.toml",
    "examples/low-y-hut.toml",
]
for rel in expected_examples:
    assert (root / rel).is_file(), f"missing example spec: {rel}"

example_files = sorted((root / "examples").glob("*.toml"))
assert len(example_files) >= 5, f"expected >= 5 examples/*.toml, got {len(example_files)}"

ext = ".exe" if os.name == "nt" else ""
release_bin = root / f"target/release/mc-seed-finder{ext}"
if release_bin.is_file():
    base_cmd = [str(release_bin)]
else:
    base_cmd = ["cargo", "run", "--locked", "--release", "-p", "mc-seed-finder", "--"]

for ex in example_files:
    proc = subprocess.run(
        [*base_cmd, "check", str(ex)],
        capture_output=True,
        text=True,
    )
    assert proc.returncode == 0, (
        f"mc-seed-finder check failed for {ex} (exit {proc.returncode}): "
        f"{proc.stderr.strip() or proc.stdout.strip()}"
    )

# 4. Validate GitHub Actions CI and Release workflows (macOS + Linux + Windows)
ci_path = root / ".github/workflows/ci.yml"
rel_path = root / ".github/workflows/release.yml"
for wf in [ci_path, rel_path]:
    assert wf.is_file(), f"missing workflow: {wf}"
    text = wf.read_text(encoding="utf-8")
    assert "\t" not in text, f"{wf} contains tab characters"
    try:
        import yaml  # type: ignore

        parsed = yaml.safe_load(text)
        assert isinstance(parsed, dict) and "jobs" in parsed, f"{wf}: invalid YAML workflow root"
    except ModuleNotFoundError:
        # Stdlib-only structural sanity check when PyYAML is not installed.
        lines = text.splitlines()
        assert any(l.startswith("name:") for l in lines), f"{wf}: missing top-level name"
        assert any(l.startswith("on:") for l in lines), f"{wf}: missing top-level on"
        assert any(l.startswith("jobs:") for l in lines), f"{wf}: missing top-level jobs"

ci_text = ci_path.read_text(encoding="utf-8")
for needle in [
    "ubuntu-latest",
    "macos-latest",
    "windows-latest",
    "cargo fmt --check",
    "cargo clippy --locked --workspace --all-targets -- -D warnings",
    "cargo test --locked --release --workspace",
    "tools/control/window.rs",
    "bash tests/verify-workspace-metadata.sh",
    "bash tests/verify-repo-hygiene.sh",
    "bash tests/verify-simd-backend.sh",
    "bash tests/verify-cli-ergonomics.sh",
    "bash tests/verify-cuda-monument-core.sh",
    "bash tools/metal/build.sh",
    "bash tests/verify-release-docs.sh",
    "bash tests/verify-windows-support.sh",
    "python -I -m unittest discover -s tests/control",
    "python -I -m unittest discover -s tests/stagec",
]:
    assert needle in ci_text, f"{ci_path} missing {needle!r}"

rel_text = rel_path.read_text(encoding="utf-8")
for needle in [
    "macos-arm64",
    "macos-latest",
    "aarch64-apple-darwin",
    "linux-x86_64",
    "ubuntu-latest",
    "x86_64-unknown-linux-gnu",
    "linux-arm64",
    "ubuntu-24.04-arm",
    "aarch64-unknown-linux-gnu",
    "windows-x86_64",
    "windows-latest",
    "x86_64-pc-windows-msvc",
    ".zip",
    "THIRD_PARTY_NOTICES.md",
    "SHA256SUMS.txt",
    "softprops/action-gh-release@v2",
]:
    assert needle in rel_text, f"{rel_path} missing {needle!r}"

# 5. Privacy, secret, and broken-link hygiene across all release docs, examples, and workflows
forbidden_patterns = [
    ("personal home path", re.compile(r"/(?:Users|home)/")),
    ("scratch/private dotdir", re.compile(r"\.claude-[a-z0-9_-]+", re.IGNORECASE)),
    ("broken relative plan link", re.compile(r"\.\./plans/")),
    ("email address", re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")),
    ("token or secret", re.compile(r"\b(?:ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{20,})\b")),
    ("internal-only colab reference", re.compile(r"\bcolab\b", re.IGNORECASE)),
]
scan_files = [
    readme_path,
    spec_doc_path,
    arch_doc_path,
    root / "tools/cuda/README.md",
    root / "tools/metal/README.md",
    *actual_ref_mds,
    *example_files,
    ci_path,
    rel_path,
]
assert not (root / "tools/cuda/colab_monument_pool.ipynb").exists(), (
    "colab_monument_pool.ipynb is internal-only and must not be tracked in the public tree"
)
for f in scan_files:
    text = f.read_text(encoding="utf-8")
    for label, pat in forbidden_patterns:
        match = pat.search(text)
        assert not match, f"forbidden {label} ({match.group(0)!r}) found in {f}"

print(
    f"PASS release docs (docs=3, ref={len(actual_ref_mds)}, "
    f"examples={len(example_files)}, workflows=2, privacy=clean)"
)
PY

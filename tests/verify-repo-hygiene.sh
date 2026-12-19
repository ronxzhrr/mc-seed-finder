#!/usr/bin/env bash
# Pinned check: tracked code, scripts, and public docs contain no personal/machine
# paths, secret patterns, or secret files, and shell scripts pass syntax checks.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

if command -v python3 >/dev/null 2>&1 && python3 -c "import sys" >/dev/null 2>&1; then
    PYTHON=python3
else
    PYTHON=python
fi

"$PYTHON" -I - <<'PY'
import pathlib
import re
import subprocess
import sys

tracked = subprocess.check_output(
    ["git", "ls-files", "-z"], text=False
).split(b"\0")
paths = [p.decode("utf-8") for p in tracked if p]

# 1. Forbid tracked secret or Minecraft server jar files anywhere in the repo.
bad_file_re = re.compile(
    r"(^|/)(\.env(\..+)?|id_rsa.*|credentials.*|cookies.*|secrets.*|\.netrc|\.npmrc)$"
    r"|\.(pem|key|token|p8|p12|session|secret|jar)$",
    re.IGNORECASE,
)
bad_files = [
    p for p in paths
    if bad_file_re.search(p) and not p.endswith(".env.example")
]
if bad_files:
    sys.exit("FAIL forbidden tracked files:\n  " + "\n  ".join(bad_files))

# 2. Scan public docs, crates, tests, tools, and design for personal paths and secrets.
# Patterns are assembled to avoid self-matching this verifier script.
forbidden_patterns = [
    ("macOS user home path", re.compile("/Us" + "ers/")),
    ("Linux user home path", re.compile("/ho" + "me/")),
    ("scratch path", re.compile(r"\.claude-" + r"scratch")),
    ("local machine email", re.compile(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.local\b", re.IGNORECASE)),
    ("private key header", re.compile("-----BEGIN [A-Z ]*" + "PRIVATE KEY-----")),
    (
        "credential token",
        re.compile(
            r"\b("
            + "ghp_" + r"[A-Za-z0-9]{20,}|"
            + "github_pat_" + r"[A-Za-z0-9_]{20,}|"
            + "AKIA" + r"[0-9A-Z]{16}|"
            + "sk-" + r"[A-Za-z0-9]{20,})\b"
        ),
    ),
]

scan_prefixes = ("crates/", "tests/", "tools/", "design/")
scan_roots = {
    "CONTRIBUTING.md",
    "README.md",
    "THIRD_PARTY_NOTICES.md",
    "CHANGELOG.md",
    "Cargo.toml",
}
# Include untracked new public files in this working tree if present.
candidate_set = {
    p for p in paths
    if p != "CLAUDE.md" and (p.startswith(scan_prefixes) or p in scan_roots)
}
for extra in ("CONTRIBUTING.md", "tests/verify-repo-hygiene.sh"):
    if pathlib.Path(extra).is_file():
        candidate_set.add(extra)

violations = []
scanned = 0
for rel in sorted(candidate_set):
    file_path = pathlib.Path(rel)
    if not file_path.is_file():
        continue
    raw = file_path.read_bytes()
    if b"\0" in raw:
        continue
    scanned += 1
    text = raw.decode("utf-8", errors="replace")
    for lineno, line in enumerate(text.splitlines(), 1):
        for label, rx in forbidden_patterns:
            if rx.search(line):
                violations.append(f"{rel}:{lineno}: matched forbidden {label}")

if violations:
    sys.exit("FAIL hygiene scan:\n  " + "\n  ".join(violations))

# 3. Verify CONTRIBUTING.md is present, clean of internal tooling refs, and complete.
contrib_path = pathlib.Path("CONTRIBUTING.md")
if not contrib_path.is_file():
    sys.exit("FAIL missing CONTRIBUTING.md")
contrib = contrib_path.read_text(encoding="utf-8")
for required in (
    "cargo test --locked",
    "cargo fmt --check",
    "cargo clippy --locked --workspace --all-targets -- -D warnings",
    "Conventional Commits",
    "MIT",
    "CUBIOMES_DIR",
    "LOWY_ORACLE_DIR",
):
    if required not in contrib:
        sys.exit(f"FAIL CONTRIBUTING.md missing {required!r}")

internal_refs = [
    "ws docs " + "link",
    "new_repo" + ".py",
    "docs-" + "wiki",
    "savi" + "our",
]
for forbidden in internal_refs:
    if forbidden in contrib:
        sys.exit(f"FAIL CONTRIBUTING.md contains internal reference {forbidden!r}")

print(f"PASS hygiene scan ({scanned} text files, zero forbidden paths/secrets)")
PY

# 4. Syntax-check shell scripts in tests/ and tools/lowy-oracle/.
sh_count=0
for script in tests/verify-*.sh; do
    bash -n "$script"
    sh_count=$((sh_count + 1))
done
for script in tools/lowy-oracle/build*.sh tools/lowy-oracle/fixture*.sh; do
    sh -n "$script"
    sh_count=$((sh_count + 1))
done

# 5. Verify lowy-oracle build scripts fail cleanly with a usage message when unset.
for script in tools/lowy-oracle/build.sh tools/lowy-oracle/build-blocks.sh tools/lowy-oracle/build-footprint.sh; do
    set +e
    err="$(env -u LOWY_ORACLE_DIR sh "$script" 2>&1)"
    code=$?
    set -e
    if [ "$code" -ne 2 ] || [[ "$err" != *"usage:"* ]]; then
        echo "FAIL $script did not emit usage error on missing args (exit=$code, output=$err)" >&2
        exit 1
    fi
done

echo "PASS repo hygiene ($sh_count shell scripts syntax-checked, oracle usage checks passed)"

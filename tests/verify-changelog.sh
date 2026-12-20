#!/usr/bin/env bash
# CHANGELOG.md is tracked, keeps an Unreleased section and links no private plan files.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
git ls-files --error-unmatch CHANGELOG.md >/dev/null
grep -qx '## Unreleased' CHANGELOG.md
if grep -n 'plans/' CHANGELOG.md; then
  echo "CHANGELOG.md links private plan files" >&2
  exit 1
fi
echo "changelog ok"

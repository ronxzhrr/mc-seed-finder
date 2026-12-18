"""Require every fake-server match confirmation test."""
from pathlib import Path
import re
import subprocess
import sys

if not Path("tests/stagec").is_dir():
    sys.exit("FAIL missing tests/stagec")

required = {
    "test_confirm_locate_batch",
    "test_confirm_top",
    "test_confirm_box_and_height",
    "test_confirm_seed_errors",
    "test_confirm_incomplete",
    "test_confirm_missing_members",
    "test_confirm_search_order",
    "test_confirm_timeout_and_eula",
    "test_confirm_invalid_input",
}
result = subprocess.run(
    ["python3", "-I", "-m", "unittest", "discover", "-v", "-p", "test_confirm.py"], cwd="tests/stagec",
    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
passed = set(re.findall(r"^(test_\w+) \([^)]+\) \.\.\. ok$", result.stdout, re.MULTILINE))
for name in sorted(required - passed):
    sys.exit(f"FAIL missing passing test {name}")
print("PASS stagec confirm")

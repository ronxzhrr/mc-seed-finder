"""Require the region reader and fake server acceptance tests."""
from pathlib import Path
import re
import subprocess
import sys

if not Path("tests/stagec").is_dir():
    sys.exit("FAIL missing tests/stagec")

required = {
    "test_counts_synthetic_region",
    "test_surface_and_air",
    "test_missing_and_partial",
    "test_bad_compression",
    "test_server_fake",
    "test_timeout_before_done",
    "test_invalid_input",
    "test_explicit_eula_flag",
    "test_timeout_during_save",
    "test_sparse_sections",
    "test_torn_read_retried",
    "test_torn_read_after_stop",
    "test_shutdown_timeout",
    "test_server_timing",
    "test_existing_world_without_seed",
    "test_java_on_path",
    "test_java_not_found",
    "test_system_temp_directory",
    "test_external_chunks",
    "test_missing_external_chunk",
    "test_y_range",
}
result = subprocess.run(
    ["python3", "-I", "-m", "unittest", "-v"], cwd="tests/stagec",
    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
passed = set(re.findall(r"^(test_\w+) \([^)]+\) \.\.\. ok$", result.stdout, re.MULTILINE))
for name in sorted(required - passed):
    sys.exit(f"FAIL missing passing test {name}")
print("PASS stagec tally")

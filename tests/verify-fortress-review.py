"""Require each fortress regression to run and pass, including on a filtered test run."""
import subprocess
import sys
import tempfile
from pathlib import Path

required = [
    ("nether", "--test oracle", "bastion_variants_match_cubiomes"),
    ("nether", "--test oracle", "every_piece_in_generation_order"),
    ("nether", "--test oracle", "shift_every_box_after_generation"),
    ("engine", "--lib", "fortress::tests::biome_filter_checks_the_start_even_at_radius_zero"),
    ("engine", "--lib", "fortress::tests::condition_area_selects_origins_before_joining_in_region_order"),
    ("engine", "--lib", "fortress::tests::height_shift_separates_touching_fortresses"),
    ("spec", "--lib", "tests::fortress_clear_radius_is_bounded"),
    ("mc-seed-finder", "--test scenarios", "search_and_locate_fortresses"),
    ("mc-seed-finder", "--bin mc-seed-finder", "search::tests::fortress_ranking_resumes_highest_first"),
]
for package, target, name in required:
    result = subprocess.run(
        ["cargo", "test", "--locked", "-p", package, *target.split(), name, "--", "--exact"],
        stdout=subprocess.PIPE, text=True,
    )
    print(result.stdout, end="")
    if result.returncode or f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")

with tempfile.TemporaryDirectory() as tmp:
    spec = Path(tmp) / "radius.toml"
    spec.write_text(Path("tests/specs/fortress-ranked.toml").read_text() + "biome_clear_radius = 513\n")
    check = subprocess.run(["target/debug/mc-seed-finder", "check", spec], capture_output=True, text=True)
    if check.returncode != 2 or "biome_clear_radius must be 0..=512" not in check.stderr:
        sys.exit(f"FAIL radius limit: {check}")
print("PASS fortress review")

"""Require every rank acceptance case, even when a test filter matches nothing."""
import subprocess
import sys

required = (
    "empirical_scores_and_merge",
    "rare_category_counts_all_seeds",
    "retention_and_hub_geometry",
    "pareto_and_best_match",
    "sister_cap_and_ties",
    "sisters_compete_in_each_list",
    "jackpot_sisters_bypass_the_cap",
    "missing_all_axes_has_no_frontier",
    "each_threshold_awards_jackpot",
    "config_overrides_and_errors",
    "default_output_and_summary",
    "missing_axes_and_metadata",
    "repeated_members_have_finite_hub",
    "merge_keeps_distinct_matches_once",
    "lowy_river_requires_deep_disc",
    "bucket_order_and_members",
    "ideal_monument_radius_and_tier_gap",
    "witch_full_volume_low_y_tiebreak",
    "fortress_and_lowy_curves",
    "ideal_score_batch_independence_and_audit_gate",
)
for name in required:
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-p", "mc-seed-finder",
         "--test", "rank", "--", "--exact", name],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS rank")

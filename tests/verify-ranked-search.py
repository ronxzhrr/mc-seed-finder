"""Ranked search through the release binary. Plain --matches supplies the score oracle.

Use a rare quad for the longer runs. Measure throughput during the heartbeat
check so the interrupt lands inside the range even on fast machines.
"""
import json
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

BIN = "target/release/mc-seed-finder"
SPEC = Path(__file__).with_name("specs") / "ranked-search.toml"
TOP = ["--top", "5"]


def lines(data):
    return [json.loads(line) for line in data.splitlines()]


def search(spec, *flags):
    result = subprocess.run([BIN, "search", spec, *flags], capture_output=True, timeout=60)
    assert result.returncode == 0, result.stderr[:300]
    return lines(result.stdout), lines(result.stderr)


def check_log(rows, events, scores=None):
    hits = [e for e in events if e["event"] == "hit"]
    assert [e["seed"] for e in hits] == [r["seed"] for r in rows]
    elapsed = [e["elapsed_s"] for e in events]
    assert elapsed == sorted(elapsed)
    last = 0
    previous_seed = -1
    top = []
    for event in hits:
        assert event["since_last_s"] >= 0 and event["checked_since_last"] >= 0
        assert abs(event["since_last_s"] - (event["elapsed_s"] - last)) < 1e-6
        last = event["elapsed_s"]
        if scores is None:
            assert "rank" not in event and "best" not in event
        else:
            seed = event["seed"]
            # The fixture starts at zero and fits in a single worker block.
            assert event["checked_since_last"] == seed - previous_seed
            previous_seed = seed
            top = sorted(top + [seed], key=lambda s: (scores[s], s))[:5]
            assert event["rank"] == (top.index(seed) + 1 if seed in top else None)
            assert event.get("best", False) is (seed == top[0])


def interrupt(spec, *flags, checkpoint=None):
    # Pipes can fill before the test sends the signal.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        p = subprocess.Popen([BIN, "search", spec, *flags], stdout=out, stderr=err)
        try:
            if checkpoint is None:
                time.sleep(3.1)
                p.terminate()
            else:
                deadline = time.monotonic() + 30
                while not checkpoint.exists() or json.loads(checkpoint.read_text())["next"] <= 0:
                    assert p.poll() is None and time.monotonic() < deadline, "no live checkpoint"
                    time.sleep(0.01)
                p.send_signal(signal.SIGINT)
            assert p.wait(timeout=2) == 0, p.returncode
        finally:
            if p.poll() is None:
                p.kill()
                p.wait()
        out.seek(0)
        err.seek(0)
        return lines(out.read()), lines(err.read())


def verify(tmp):
    silent, silent_log = search(SPEC, "--matches")
    assert silent_log == [], "plain search must keep stderr empty"
    plain, log = search(SPEC, "--matches", "--live")
    assert plain == silent
    scores = {r["seed"]: min(m["radius"] for m in r["matches"] if "members" in m) for r in plain}
    assert len(scores) > 5
    want = [{"seed": s, "score": scores[s], "sisters": "all"}
            for s in sorted(scores, key=lambda s: (scores[s], s))[:5]]
    ranked, ranked_log = search(SPEC, *TOP)
    assert ranked[-1] == {"top": want, "complete": True}, ranked[-1]
    assert ranked[:-1] == [{"seed": r["seed"], "sisters": "all"} for r in plain]
    print("PASS S1 rank by minimum radius then seed")
    check_log(plain, log)
    check_log(ranked[:-1], ranked_log, scores)
    combined, _ = search(SPEC, "--matches", *TOP)
    assert combined == plain + [{"top": want, "complete": True}]

    plain_cp = tmp / "plain.json"
    ranked_cp = tmp / "ranked.json"
    search(SPEC, "--checkpoint", plain_cp)
    search(SPEC, *TOP, "--checkpoint", ranked_cp)
    for path, flags in [(plain_cp, TOP), (ranked_cp, []), (ranked_cp, ["--top", "4"])]:
        p = subprocess.run([BIN, "search", SPEC, "--checkpoint", path, *flags], capture_output=True)
        assert p.returncode == 2 and b"--top" in p.stderr and b"checkpoint" in p.stderr
    p = subprocess.run([BIN, "search", "tests/specs/hut-search.toml", *TOP], capture_output=True)
    assert p.returncode == 2 and b"--top needs a structure_cluster condition" in p.stderr
    p = subprocess.run([BIN, "search", SPEC, "--top", "0"], capture_output=True)
    assert p.returncode == 2 and b"--top" in p.stderr

    quad = SPEC.read_text().replace("count = 2", "count = 4").replace("radius = 150", "radius = 235")
    long = tmp / "long.toml"
    long.write_text(quad.replace("1024", "100000000000"))
    rows, log = interrupt(long, "--progress", "1")
    check_log(rows, log)
    progress = [e for e in log if e["event"] == "progress"]
    assert len(progress) >= 2
    for e in progress:
        assert e["checked"] > 0 and e["rate_per_s"] > 0
        assert 0 <= e["hits"] <= len(rows) and e["best_score"] is None
    print("PASS S4 hit log and progress during search")

    end = max(262144, int(progress[-1]["rate_per_s"] * 2.5))
    spec = tmp / "resume.toml"
    spec.write_text(quad.replace("1024", str(end)))
    a, b = tmp / "a.json", tmp / "b.json"
    full, full_log = search(spec, *TOP, "--checkpoint", a, "--progress", "1")
    assert full[-1]["complete"] is True
    assert len(full[-1]["top"]) == 5 and json.loads(a.read_text())["next"] == end
    assert any(e["event"] == "progress" and e["best_score"] is not None for e in full_log)
    args = [*TOP, "--checkpoint", b]
    stopped, _ = interrupt(spec, *args, checkpoint=b)
    saved = json.loads(b.read_text())
    assert 0 < saved["next"] < end and stopped[-1] == {"top": saved["top"], "complete": False}
    print("PASS S3 SIGINT saves a live checkpoint and prints the ranking within 2 s")
    resumed, _ = search(spec, *args)
    assert all(r["seed"] >= saved["next"] for r in resumed[:-1])
    assert resumed[-1] == full[-1] and json.loads(b.read_text()) == json.loads(a.read_text())
    again, _ = search(spec, *args)
    assert again == [full[-1]]
    print("PASS S2 resumed ranking matches uninterrupted search")


try:
    with tempfile.TemporaryDirectory() as tmp:
        verify(Path(tmp))
except (AssertionError, subprocess.TimeoutExpired, ValueError, KeyError, IndexError) as e:
    print(f"FAIL ranked search: {e!r}")
    sys.exit(1)
sys.exit(0)

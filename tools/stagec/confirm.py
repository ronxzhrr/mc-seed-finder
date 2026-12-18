"""Add saved block counts to ranked locate or search --matches JSON lines."""
import argparse
from itertools import islice
import json
from pathlib import Path
import re
import sys
import time
from zipfile import BadZipFile, ZipFile
import zlib

# Isolated mode (-I) omits the script's directory from the import path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import server
import tally


def jar_version(path):
    try:
        with ZipFile(path) as jar:
            version = json.loads(jar.read("version.json"))["id"]
            if isinstance(version, str) and version:
                return version
    except (OSError, BadZipFile, KeyError, TypeError, ValueError, RuntimeError, EOFError, zlib.error):
        pass
    return None  # unknown version stays visible as null instead of a guessed folder name


def clusters(row):
    """Collect member-bearing matches in their original order, including search wrappers."""
    if not isinstance(row, dict):
        raise ValueError("expected a match object with members")
    matches = row.get("matches", [row])
    if not isinstance(matches, list) or not all(isinstance(hit, dict) for hit in matches):
        raise ValueError("expected an array of matches")
    hits = [hit for hit in matches if "members" in hit]
    if not hits:
        raise ValueError("missing members")
    for hit in hits:
        members = hit["members"]
        if not isinstance(members, list) or not members or not all(
            isinstance(pair, list) and len(pair) == 2 and all(type(n) is int for n in pair)
            for pair in members
        ):
            raise ValueError("expected nonempty members with integer [x, z] pairs")
        if not isinstance(hit.get("unverified", []), list):
            raise ValueError("expected an unverified array")
    return hits


def read_matches(args):
    rows = []
    batches = {}
    # Decode only selected lines, so a bad byte past --top cannot spoil the batch.
    with args.matches.open("rb") as stream:
        for number, line in enumerate(islice(stream, args.top), 1):
            try:
                row = json.loads(line.decode("utf-8"))
                hits = clusters(row)
                seed = row.get("seed", args.seed)
                if seed is None:
                    raise ValueError("missing seed (pass --seed for locate)")
                server.validate_seed(seed)
                if args.seed is not None and args.seed != seed:
                    raise ValueError("seed conflicts with --seed")
            except ValueError as error:
                raise ValueError(f"{args.matches}: line {number}: {error}") from error
            rows.append(row)
            batches.setdefault(seed, []).append((row, hits))
    return rows, batches


def count_members(args, seed, batch, started):
    """Generate and tally a shared member once, even across overlapping matches."""
    # shortcut: a 256-block box can include another structure or miss outlying chamber pieces.
    half = args.box // 2
    windows = {(x, z): (x - half, z - half, args.box) for _, hits in batch
               for hit in hits for x, z in hit["members"]}
    options = argparse.Namespace(**vars(args))
    options.seed, options.world = seed, args.worlds / str(seed)
    chunks = server.run(options, windows.values(), started)
    region = options.world / "world" / "region"
    results = {}
    for (x, z), window in windows.items():
        result = tally.tally(region, window, args.ymin, args.ymax)
        counts = {name: result["counts"].get("minecraft:" + name, 0) for name in args.blocks}
        results[x, z] = dict(x=x, z=z, complete=result["complete"], counts=counts)
    return results, chunks


def confirm_seed(args, seed, batch, version):
    started = time.monotonic()
    results, chunks = count_members(args, seed, batch, started)
    for row, hits in batch:
        members = [results[x, z] for hit in hits for x, z in hit["members"]]
        total = {name: sum(m["counts"][name] for m in members) for name in args.blocks}
        if all(m["complete"] for m in members):
            for hit in hits:
                if "jigsaw" in hit.get("unverified", []):
                    hit["unverified"].remove("jigsaw")
                    if not hit["unverified"]:
                        del hit["unverified"]
        row["stagec"] = dict(version=version, box=args.box, y=[args.ymin, args.ymax],
                             members=members, total=total)
    elapsed = time.monotonic() - started
    print(f"confirm: seed {seed}, {len(results)} windows, {chunks} chunks, {elapsed:.3f} s",
          file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(prog="confirm", description=__doc__, allow_abbrev=False)
    server.add_server_options(parser, 1800)
    parser.add_argument("--worlds", type=Path, required=True, help="parent of per-seed worlds")
    parser.add_argument("--matches", type=Path, required=True, help="ranked JSON lines")
    parser.add_argument("--seed", type=int, help="required for seedless locate lines")
    parser.add_argument("--top", type=int, help="read only the first N lines (default all)")
    parser.add_argument("--blocks", default="trial_spawner,vault",
                        help="comma-separated block names without minecraft: (default %(default)s)")
    parser.add_argument("--box", type=int, default=256, help="box width in blocks (default 256)")
    parser.add_argument("--ymin", type=int, default=-64)
    parser.add_argument("--ymax", type=int, default=40)
    args = parser.parse_args()
    try:
        if args.top is not None and args.top < 0:
            raise ValueError("--top must be nonnegative")
        if args.box <= 0:
            raise ValueError("--box must be positive")
        if not -64 <= args.ymin <= args.ymax <= 319:
            raise ValueError("y range must be within -64..319")
        args.blocks = args.blocks.split(",")
        if not all(re.fullmatch(r"[a-z0-9_./-]+", name) for name in args.blocks):
            raise ValueError("--blocks requires block names without minecraft:")
        if args.seed is not None:
            server.validate_seed(args.seed)
        server.validate_options(args)
        rows, batches = read_matches(args)
        version = jar_version(args.jar)
        for seed, batch in batches.items():
            confirm_seed(args, seed, batch, version)
        for row in rows:
            print(json.dumps(row))
    except server.DeadlineExpired as error:
        print(f"confirm: seed {seed}, {error}", file=sys.stderr)
        return 3
    except (OSError, ValueError, LookupError, TypeError, RecursionError) as error:
        print(f"confirm: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())

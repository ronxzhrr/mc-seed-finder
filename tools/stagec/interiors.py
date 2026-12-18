"""Bounded Java Edition interior reports for ranked search --matches JSONL.

Use rank --min-ideal-score and a search cluster count/radius first. The strict
gate here also applies to jackpots. --top caps eligible seeds in input order.
For trial-only searches use --trial-only on raw search --matches data.
Run rank again on the output for effective counts. Do not mix the old and
new confirmations of the same seed. No server starts without --generate.
"""
import argparse
from collections import Counter
from functools import lru_cache
from itertools import islice
import json
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import confirm
import server
import tally

ROOMS = {"chamber", "hallway", "corridor", "intersection"}
MAX_MEMBERS = 16
MAX_PIECES = 4096
MAX_LINES = 100000


def check_time(deadline):
    if time.monotonic() >= deadline:
        raise TimeoutError("interior analysis deadline exceeded")


def select(lines, threshold, top, kind):
    if not 1 <= top <= 100:
        raise ValueError("invalid top")
    seen = set()
    for line in islice(lines, MAX_LINES):
        row = json.loads(line)
        seed = row["seed"]
        server.validate_seed(seed)
        score = row["ideal_score"]
        if type(score) not in (float, int) or not 0 <= score <= 100:
            raise ValueError("expected ranked ideal_score in 0..100")
        if score < threshold or seed in seen:
            continue
        members = {}
        for hit in row["matches"]:
            if kind == "trial":
                if "jigsaw" not in hit.get("unverified", []) and hit.get("structure") != "trial_chambers":
                    continue
            elif "tier" not in hit:
                continue
            for x, z in hit["members"]:
                if not all(type(v) is int and abs(v) <= 30000000 for v in (x, z)):
                    raise ValueError("invalid member coordinates")
                members[x, z] = None
                if len(members) > MAX_MEMBERS:
                    raise ValueError("more than 16 members, narrow search before analysis")
        if members:
            seen.add(seed)
            yield row, list(members)
            if len(seen) >= top:
                return


def full(read, cx, cz):
    chunk = read(cx, cz)
    if not chunk or chunk.get("Status") != "minecraft:full":
        raise ValueError(f"missing or incomplete chunk {cx},{cz}")
    return chunk


def children(read, x, z, kind):
    starts = full(read, x // 16, z // 16)["structures"]["starts"]
    start = starts.get("minecraft:" + kind, starts.get(kind, {}))
    pieces = start.get("Children", [])
    if not 0 < len(pieces) <= MAX_PIECES:
        raise ValueError(f"missing or excessive {kind} pieces at {x},{z}")
    for piece in pieces:
        a, b, c, d, e, f = piece["BB"]
        if not (x-128 <= a <= d < x+128 and z-128 <= c <= f < z+128
                and -64 <= b <= e <= 319):
            raise ValueError("structure outside analysis bounds")
    return pieces


def inside(box, pos):
    x, y, z = pos
    return box[0] <= x <= box[3] and box[1] <= y <= box[4] and box[2] <= z <= box[5]


def blocks(read, boxes, targets):
    # Index each piece by chunk. A tower may belong to a room and its
    # nested spawner template, but its block position is visited only once.
    index = {}
    assignments = 0
    matched = 0
    for i, (a, b, c, d, e, f) in enumerate(boxes):
        for cx in range(a // 16, d // 16 + 1):
            for cz in range(c // 16, f // 16 + 1):
                assignments += 1
                if assignments > 16384:
                    raise ValueError("excessive piece overlap")
                index.setdefault((cx, cz), []).append(i)
    for (cx, cz), candidates in sorted(index.items()):
        if len(candidates) > 1024:
            raise ValueError("excessive pieces in one chunk")
        chunk = full(read, cx, cz)
        levels = set()
        for section in chunk["sections"]:
            if section["Y"] in levels:
                raise ValueError("duplicate vertical section")
            levels.add(section["Y"])
            states = section.get("block_states")
            if not states:
                continue
            palette = states["palette"]
            if not any(p["Name"] in targets for p in palette):
                continue
            cells = palette * 4096 if len(palette) == 1 else tally.unpack_states(palette, states["data"])
            for j, cell in enumerate(cells):
                if cell["Name"] not in targets:
                    continue
                xyz = [16*cx + j%16, 16*section["Y"] + j//256, 16*cz + (j//16)%16]
                owners = [i for i in candidates if inside(boxes[i], xyz)]
                if owners:
                    matched += 1
                    if matched > 8192:
                        raise ValueError("too many interior blocks")
                    yield xyz, cell, owners


def location(piece):
    return piece.get("pool_element", {}).get("location", "").removeprefix("minecraft:trial_chambers/")


def trial(read, x, z, chamber_8, encounter_4):
    pieces = children(read, x, z, "trial_chambers")
    names = [location(p) for p in pieces]
    boxes = [p["BB"] for p in pieces]
    rooms = {}
    for i, name in enumerate(names):
        parts = name.split("/")
        if len(parts) == 2 and parts[0] in ROOMS:
            rooms[i] = dict(id=i, template=name, box=boxes[i], rotation=pieces[i].get("rotation"),
                            trial_spawner=0, normal_vault=0, ominous_vault=0)
    if not rooms:
        raise ValueError("missing room templates")
    switches = {"chamber/chamber_8": chamber_8, "hallway/encounter_4": encounter_4}
    towers, vaults = [], []
    entities = {}
    previous_chunk = None
    targets = {"minecraft:trial_spawner", "minecraft:vault"}
    for xyz, cell, owners in blocks(read, boxes, targets):
        enclosing = [i for i in owners if i in rooms]
        if len(enclosing) > 1:
            raise ValueError(f"ambiguous room at {xyz}")
        room = rooms[enclosing[0]] if enclosing else None
        name = room["template"] if room else None
        item = dict(xyz=xyz, room=name, room_id=room["id"] if room else None)
        if cell["Name"] == "minecraft:vault":
            value = cell.get("Properties", {}).get("ominous")
            if value not in ("true", "false"):
                raise ValueError(f"unknown vault variant at {xyz}")
            ominous = value == "true"
            key = "ominous_vault" if ominous else "normal_vault"
            vaults.append(dict(item, ominous=ominous))
        else:
            templates = [names[i] for i in owners if names[i].startswith("spawner/")]
            template = templates[0] if templates else ""
            family = template.split("/")[1] if template else "unknown"
            chunk_key = (xyz[0] // 16, xyz[2] // 16)
            if previous_chunk != chunk_key:
                chunk = full(read, *chunk_key)
                entities = {(e["x"], e["y"], e["z"]): e for e in chunk.get("block_entities", [])
                            if e.get("id") == "minecraft:trial_spawner"}
                previous_chunk = chunk_key
            config = entities.get(tuple(xyz), {}).get("normal_config")
            if isinstance(config, str):
                item["normal_config"] = config
                prefix = "minecraft:trial_chamber/"
                if config.startswith(prefix):
                    family = config[len(prefix):].split("/")[0]
            if room is None and family in ("unknown", "slow_ranged"):
                raise ValueError(f"unresolved tower at {xyz}")
            if name in switches:
                family = "slow_ranged"
            towers.append(dict(item, type=family, template=template or None,
                               included=switches.get(name, True)))
            key = "trial_spawner"
        if room:
            room[key] += 1
    ominous = sum(v["ominous"] for v in vaults)
    counts = dict(trial_spawner=len(towers), effective_trial_spawner=sum(t["included"] for t in towers),
                  vault=len(vaults), normal_vault=len(vaults)-ominous, ominous_vault=ominous)
    return dict(x=x, z=z, complete=True, counts=counts, rooms=list(rooms.values()),
                pieces=[dict(id=i, template=names[i], box=boxes[i], rotation=p.get("rotation"))
                        for i, p in enumerate(pieces)],
                templates=Counter(names), spawners=towers, vaults=vaults,
                spawner_types=Counter(t["type"] for t in towers))


def monument(read, x, z):
    """Map saved wet sponges to the monument's rotated 8 x 4 x 8 room grid."""
    start = children(read, x, z, "monument")[0]
    box, orientation = start["BB"], start["O"]
    if orientation not in range(4):
        raise ValueError("unknown monument orientation")
    a, b, c, d, _, f = box
    # Smaller custom footprints may omit the outer wings.
    standard = d-a == f-c == 57
    offset_u, offset_v = (9, 22) if standard else (0, 0)
    rooms, gold = {}, []
    targets = {"minecraft:wet_sponge", "minecraft:gold_block"}
    for xyz, cell, _ in blocks(read, [box], targets):
        if cell["Name"] == "minecraft:gold_block":
            gold.append(xyz)
            continue
        px, py, pz = xyz
        # Java horizontal indices: south, west, north, east. The room grid
        # starts 9 blocks across and 22 blocks forward in building space.
        u, v = ((px-a, pz-c), (pz-c, d-px), (px-a, f-pz), (pz-c, px-a))[orientation]
        grid = ((u-offset_u)//8, (py-b)//4, (v-offset_v)//8)
        rooms.setdefault(grid, []).append(xyz)
    counts = dict(wet_sponge=sum(map(len, rooms.values())), sponge_rooms=len(rooms),
                  gold_block=len(gold))
    return dict(x=x, z=z, complete=True, box=box, standard_grid=standard, orientation=orientation,
                facing=("south", "west", "north", "east")[orientation],
                sponge_rooms=[dict(grid=key, wet_sponges=points) for key, points in sorted(rooms.items())],
                gold=gold, counts=counts)



class TrialBest:
    """Compare raw effective totals even above the ranking ceiling."""
    def __init__(self, target):
        self.target = target
        self.seed = self.count = None

    def observe(self, row):
        report = row["stagec"]
        if not report["complete"]:
            return False
        count = report["total"]["effective_trial_spawner"]
        if self.count is None or count > self.count:
            self.seed, self.count = row["seed"], count
        return self.target is not None and count >= self.target


def shortlist(lines, top, minimum, radius):
    """Trial-only inputs lack a rank axis until confirmed. Use cheap geometry."""
    best = {}
    for line in islice(lines, MAX_LINES):
        row = json.loads(line)
        seed = row["seed"]
        server.validate_seed(seed)
        for hit in row["matches"]:
            if "jigsaw" not in hit.get("unverified", []):
                continue
            if any(type(v) is not int or abs(v) > 30000000 for point in hit["members"] for v in point):
                raise ValueError("invalid coordinates")
            points = sorted(set(map(tuple, hit["members"])))
            if not minimum <= len(points) <= 4 or not 0 <= hit["radius"] <= radius:
                continue
            key = (-len(points), hit["radius"], seed)
            if seed not in best or key < best[seed][0]:
                best[seed] = key, hit
                if len(best) > top:
                    del best[max(best, key=lambda s: best[s][0])]
    for (_, _, seed), hit in sorted(best.values()):
        yield dict(seed=seed, matches=[hit]), sorted(set(map(tuple, hit["members"])))


def analyze(args, row, points, deadline):
    seed = row["seed"]
    options = argparse.Namespace(**vars(args))
    options.seed = seed
    options.world = args.worlds / str(seed)
    region = options.world / "world" / "region"
    trial_mode = args.kind == "trial"
    half = 128 if trial_mode else 48
    if args.generate:
        started = time.monotonic()
        options.timeout = min(args.timeout, deadline - started)
        check_time(deadline)
        windows = [(x-half, z-half, 2*half) for x, z in points]
        server.run(options, windows, started)
    elif server.setting(options.world / "server.properties", "level-seed") != str(seed):
        raise ValueError(f"missing or mismatched server.properties for seed {seed}")

    @lru_cache(maxsize=8)
    def read(cx, cz):
        check_time(deadline)
        return tally.read_chunk(region, cx, cz)

    members = []
    counts = Counter()
    for x, z in points:
        check_time(deadline)
        try:
            if trial_mode:
                member = trial(read, x, z, args.include_chamber_8, args.include_encounter_4)
            else:
                member = monument(read, x, z)
        except (KeyError, IndexError, TypeError, ValueError) as exc:
            member = dict(x=x, z=z, complete=False, error=str(exc))
        members.append(member)
        counts.update(member.get("counts", {}))
    check_time(deadline)
    complete = all(m["complete"] for m in members)
    report = dict(complete=complete, members=members, total=dict(counts))
    if args.generate:
        report["version"] = confirm.jar_version(args.jar)
    if trial_mode:
        report.update(include_chamber_8=args.include_chamber_8,
                      include_encounter_4=args.include_encounter_4)
        if not complete:
            report["total"]["effective_trial_spawner"] = None
        for hit in row["matches"]:
            flags = hit.get("unverified", [])
            if "jigsaw" in flags and complete:
                hit["structure"] = "trial_chambers"
                flags.remove("jigsaw")
        row["stagec"] = report
        # Do not present the preliminary score as the new trial ranking.
        keys = ("ideal_score", "score", "tags", "buckets", "categories")
        row["pre_rank"] = {key: row.pop(key) for key in keys if key in row}
    else:
        row["monument_interior"] = report
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("kind", choices=("trial", "monument"))
    parser.add_argument("--matches", type=Path, required=True, help="ranked JSONL")
    parser.add_argument("--worlds", type=Path, required=True, help="Stage C seed directories")
    parser.add_argument("--min-ideal-score", type=float, default=0)
    parser.add_argument("--top", type=int, default=10, help="hard seed limit, 1..100")
    parser.add_argument("--trial-only", action="store_true",
                        help="rank raw search matches by cluster size then radius, best cluster per seed")
    parser.add_argument("--min-chambers", type=int, default=2)
    parser.add_argument("--max-radius", type=float, default=60000000)
    parser.add_argument("--include-chamber-8", action="store_true")
    parser.add_argument("--include-encounter-4", action="store_true")
    parser.add_argument("--stop-at-effective", type=int, help="stop at first verified trial total >= N")
    parser.add_argument("--generate", action="store_true", help="generate missing worlds using Java")
    parser.add_argument("--jar", type=Path)
    parser.add_argument("--java", default="java")
    parser.add_argument("--accept-eula", action="store_true")
    parser.add_argument("--xmx", default="4G")
    parser.add_argument("--timeout", type=float, default=300, help="seconds per seed")
    parser.add_argument("--budget", type=float, default=1800, help="total seconds excluding server shutdown")
    args = parser.parse_args()
    if not (1 <= args.top <= 100 and 0 <= args.min_ideal_score <= 100
            and 0 < args.timeout <= 3600 and 0 < args.budget <= 86400
            and 2 <= args.min_chambers <= 4 and 0 < args.max_radius <= 60000000):
        parser.error("invalid limits")
    if args.trial_only and (args.kind != "trial" or args.min_ideal_score):
        parser.error("--trial-only uses geometry instead of --min-ideal-score")
    if not args.trial_only and (args.min_chambers != 2 or args.max_radius != 60000000):
        parser.error("geometry options require --trial-only")
    if args.kind != "trial" and (args.include_chamber_8 or args.include_encounter_4):
        parser.error("room switches require trial")
    if args.stop_at_effective is not None and (args.kind != "trial" or args.stop_at_effective < 1):
        parser.error("--stop-at-effective requires trial and a positive target")
    if args.generate:
        if not args.jar or not args.jar.is_file():
            parser.error("--generate requires --jar")
        server.validate_options(args)
    deadline = time.monotonic() + args.budget

    def lines(stream):
        for number in range(MAX_LINES):
            check_time(deadline)
            line = stream.readline(8 * 1024 * 1024 + 1)
            if not line:
                return
            if len(line) > 8 * 1024 * 1024:
                raise ValueError("ranked row exceeds 8 MiB")
            if number == MAX_LINES-1:
                print("input scan limit reached (100000 lines)", file=sys.stderr)
            yield line

    with args.matches.open("rb") as stream:
        if args.trial_only:
            selected = shortlist(lines(stream), args.top, args.min_chambers, args.max_radius)
        else:
            selected = select(lines(stream), args.min_ideal_score, args.top, args.kind)
        best = TrialBest(args.stop_at_effective)
        reason = "batch_end"
        try:
            for row, points in selected:
                check_time(deadline)
                end = min(deadline, time.monotonic() + args.timeout)
                result = analyze(args, row, points, end)
                print(json.dumps(result), flush=True)
                if args.kind == "trial" and best.observe(result):
                    reason = "target"
                    break
        except KeyboardInterrupt:
            reason = "interrupted"
        except Exception:
            reason = "aborted"
            raise
        finally:
            if args.kind == "trial":
                print(json.dumps(dict(stop=reason, best_seed=best.seed,
                                      effective_trial_spawner=best.count)), file=sys.stderr)


if __name__ == "__main__":
    try:
        main()
    except (server.DeadlineExpired, TimeoutError) as exc:
        sys.exit(f"interior timeout: {exc}")
    except (OSError, ValueError, LookupError, TypeError, RecursionError) as exc:
        sys.exit(f"interior analysis: {exc}")

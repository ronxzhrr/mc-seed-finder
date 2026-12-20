"""Versioned dashboard profile. A weight never changes search eligibility."""
import json
import math
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The macOS app sets SEED_FINDER_HOME because its bundle is read-only.
DATA = Path(os.environ.get("SEED_FINDER_HOME") or ROOT/"out")
# Core god-seed targets (Tier 1 -> Tier 2 -> Tier 3) first, then secondary filters.
NAMES = dict(low="低 Y 女巫小屋", trial="試煉密室", fortress="地獄堡壘",
             witch="女巫小屋群聚", monument="深海神殿群聚",
             hut="單間女巫小屋", slime="史萊姆區塊", geode="紫水晶洞",
             disc="生態域圓盤", biomes="生態域組合")
TYPES = dict(hut="structure", low="low_y_hut", witch="structure_cluster",
             monument="monument_cluster", trial="structure_cluster", fortress="fortress_crossroads",
             slime="slime_cluster", geode="geode_cluster", disc="biome_disc", biomes="biomes_present")
ROLES = dict(off="關閉", required="必要", preferred="偏好", record="只記錄")
# Explicit keys keep panel-only parameters out of the Rust condition tables.
FILTERS = dict(hut={}, low=dict(max_avg_y=-40, radius=50000),
               witch=dict(count=4, radius=128, min_volume=0, exact_volume=True),
               monument=dict(count=4, tier=2, radius=160, interior=False),
               trial=dict(count=2, radius=256, interior=False, min_effective=0,
                          include_chamber_8=False, include_encounter_4=False),
               fortress=dict(min_crossroads=3, min_chain=1, min_fortresses=1, biome_name="", biome_clear_radius=0),
               slime=dict(radius=512, min_chunks=10), geode=dict(radius=512, min_geodes=3),
               disc=dict(dimension="overworld", biomes="plains", radius=512, y=64, scale=4,
                         min_radius=32, cap=512, coverage_radius=0, min_coverage=0.0),
               biomes=dict(radius=512, y=64, scale=4, biomes="plains,forest", exclude=""))
# Metric endpoints in native units. Descending intervals reward smaller values.
BENCH = dict(hut=("命中", 0, 1), low=("平均 Y", -40, -58), witch=("生成體積", 0, 1764),
             monument=("群聚半徑", 160, 64), trial=("有效塔數", 0, 80),
             fortress=("十字路口", 0, 10), slime=("有效區塊", 0, 30),
             geode=("晶洞數", 0, 20), disc=("純淨半徑", 0, 128), biomes=("種類", 0, 2))
WEIGHTS = dict(low=30, trial=30, fortress=20, witch=10, monument=10)
SCOPE_MODES = dict(rarity="依稀有度自動", uniform="統一範圍", custom="各自自訂")
SCOPE_TIERS = dict(compact="緊湊基地", standard="標準神種", expedition="遠征神種", extreme="極限長距")
RARITY_RANGES = dict(
    hut=dict(compact=512, standard=1024, expedition=2048, extreme=4096),
    slime=dict(compact=512, standard=1024, expedition=2048, extreme=4096),
    geode=dict(compact=512, standard=1024, expedition=2048, extreme=4096),
    disc=dict(compact=512, standard=1024, expedition=2048, extreme=4096),
    biomes=dict(compact=512, standard=1024, expedition=2048, extreme=4096),
    # Nether block coordinates (1:8 Overworld): 12.5k Nether = 100k Overworld.
    fortress=dict(compact=4096, standard=12500, expedition=25000, extreme=50000),
    low=dict(compact=100000, standard=300000, expedition=500000, extreme=1000000),
)
CLUSTER_RANGES = {
    2: dict(compact=1024, standard=2048, expedition=4096, extreme=8192),
    3: dict(compact=2048, standard=8192, expedition=16384, extreme=32768),
    4: dict(compact=16384, standard=100000, expedition=200000, extreme=500000),
}
# L1 pool-join radius in 512-block regions per scope tier (40 = ±20,480 blocks).
JOIN_REGIONS = dict(compact=8, standard=40, expedition=80, extreme=160)
PIPELINES = dict(auto="自動 (L0→L4)", direct="直接掃描")
# Condition types that honour a per-condition area; the others use a center.
AREA_KEYS = ("hut", "low", "witch", "monument", "trial", "fortress")
RECIPES = {
    "綜合神種（T1 必備）": dict(
        scope_mode="rarity", scope_tier="standard",
        rules=dict(
            trial=dict(role="required", weight=30.0, count=4, radius=160),
            low=dict(role="required", weight=30.0, max_avg_y=-40),
            fortress=dict(role="preferred", weight=20.0, min_crossroads=4, min_chain=4),
            witch=dict(role="preferred", weight=10.0, count=4, exact_volume=True, ideal=1764.0),
            monument=dict(role="preferred", weight=10.0, count=4, tier=2),
        ),
    ),
    "全都要神種（全必要）": dict(
        scope_mode="rarity", scope_tier="standard",
        rules=dict(
            trial=dict(role="required", weight=30.0, count=4, radius=160),
            low=dict(role="required", weight=30.0, max_avg_y=-40),
            fortress=dict(role="required", weight=20.0, min_crossroads=4, min_chain=4),
            witch=dict(role="required", weight=10.0, count=4, exact_volume=True, ideal=1764.0),
            monument=dict(role="required", weight=10.0, count=4, tier=2),
        ),
    ),
    "開局緊湊 Hub": dict(
        scope_mode="rarity", scope_tier="compact",
        rules=dict(
            witch=dict(role="required", weight=25.0, count=2, exact_volume=True, ideal=882.0),
            monument=dict(role="preferred", weight=20.0, count=2, tier=2),
            fortress=dict(role="preferred", weight=25.0, min_crossroads=4, min_chain=4),
            slime=dict(role="preferred", weight=15.0),
            geode=dict(role="preferred", weight=15.0),
        ),
    ),
    "極限女巫": dict(
        scope_mode="rarity", scope_tier="expedition",
        rules=dict(
            witch=dict(role="required", weight=60.0, count=4, exact_volume=True, ideal=1764.0),
            low=dict(role="required", weight=40.0, max_avg_y=-40),
        ),
    ),
    "四連神殿": dict(
        scope_mode="rarity", scope_tier="standard",
        rules=dict(monument=dict(role="required", weight=100.0, count=4, tier=2)),
    ),
    "試煉密室": dict(
        scope_mode="rarity", scope_tier="standard",
        rules=dict(trial=dict(role="required", weight=100.0, count=4, radius=160)),
    ),
    "地獄堡壘": dict(
        scope_mode="rarity", scope_tier="standard",
        rules=dict(fortress=dict(role="required", weight=100.0, min_crossroads=5, min_chain=4)),
    ),
}
PRESETS = {name: {k: r["weight"] for k, r in spec["rules"].items()} for name, spec in RECIPES.items()}
GRADES = [(99.9, "SSS+"), (99, "SSS"), (97, "SS"), (95, "S"), (90, "A"),
          (80, "B"), (70, "C"), (0, "D")]


def is_nether_rule(k, r):
    return k == "fortress" or (k == "disc" and r.get("dimension") == "nether")


def clamp_range(k, r, value):
    v = max(1, int(value))
    if k in ("slime", "geode", "disc"):
        v = min(v, 100000)
    elif k == "biomes":
        scale = max(4, int(r.get("scale", 4)))
        v = min(v, 2047 * scale)
    elif k == "trial":
        v = max(v, 544)
    elif k in ("witch", "monument"):
        v = max(v, 512)
    return v


def recommended_range(k, r, tier="standard"):
    if k in ("witch", "monument", "trial"):
        count = max(2, min(4, int(r.get("count", 4))))
        raw = CLUSTER_RANGES[count][tier]
    else:
        raw = RARITY_RANGES[k][tier]
    return clamp_range(k, r, raw)


def apply_scope(c, only=None):
    mode = c.get("scope_mode", "custom")
    if mode == "custom":
        return c
    tier = c.get("scope_tier", "standard")
    sx, sz = int(c.get("scope_x", 0)), int(c.get("scope_z", 0))
    uniform_r = int(c.get("scope_radius", 2048))
    for k, r in c["rules"].items():
        if only is not None and k != only:
            continue
        if r.get("custom_scope"):
            continue
        nether = is_nether_rule(k, r)
        r["origin_x"] = sx // 8 if nether else sx
        r["origin_z"] = sz // 8 if nether else sz
        if mode == "rarity":
            dist = recommended_range(k, r, tier)
        else:
            raw = max(1, uniform_r // 8) if nether else uniform_r
            dist = clamp_range(k, r, raw)
        if k in ("slime", "geode", "disc", "biomes"):
            r["radius"] = dist
        else:
            r["extent"] = dist
            r["extent_z"] = 0
            if k == "low":
                r["radius"] = dist
    return c


def apply_recipe(c, name):
    recipe = RECIPES[name]
    c["scope_mode"] = recipe["scope_mode"]
    c["scope_tier"] = recipe["scope_tier"]
    spec_rules = recipe["rules"]
    for k, r in c["rules"].items():
        r["custom_scope"] = False
        if k in spec_rules:
            r.update(spec_rules[k])
        else:
            r["role"] = "off"
            r["weight"] = 0.0
    return apply_scope(c)


def scaled_witch_ideal(ideal_text, count, exact_volume):
    """Rescale an oversized witch ideal (e.g. legacy 1764) when enabling exact volume."""
    if not exact_volume or count >= 4:
        return None
    try:
        current = float(ideal_text)
    except (TypeError, ValueError):
        return None
    limit = 441.0 * count
    return limit if current > limit else None


def format_range(value):
    n = int(value)
    if n >= 1_000_000 and n % 100_000 == 0:
        return f"±{n/1_000_000:g}M"
    if n >= 10_000 and n % 500 == 0:
        return f"±{n/1000:g}k"
    return f"±{n:,}"


def rule_scope_label(c, k):
    r = c["rules"][k]
    dist = r["radius"] if k in ("slime", "geode", "disc", "biomes") else r["extent"]
    mode = c.get("scope_mode", "custom")
    tag = "自訂" if mode == "custom" or r.get("custom_scope") else ("自動" if mode == "rarity" else "統一")
    suffix = "(獄)" if is_nether_rule(k, r) else ""
    return f"{tag} {format_range(dist)}{suffix}"


def benchmark_advice(stats):
    if not stats:
        return ""
    notes = []
    zero = [NAMES[k] for k, m in stats.items() if m.get("pass_rate", 0) == 0]
    if zero:
        notes.append("通過率 0%（" + "、".join(zero) + "）：建議放大範圍或放寬門檻")
    total_ms = sum(m.get("mean_ms", 0) for m in stats.values())
    if len(stats) > 1 and total_ms > 0:
        heavy = [(k, m["mean_ms"] / total_ms) for k, m in stats.items()
                 if m.get("mean_ms", 0) / total_ms >= 0.70]
        for k, share in heavy:
            notes.append(f"{NAMES[k]} 佔耗時 {share:.0%}：建議縮小範圍或置於便宜必要條件後")
    return " · ".join(notes)


def defaults():
    rules = {}
    for k, fields in FILTERS.items():
        _, lo, hi = BENCH[k]
        rule = dict(role="required" if k == "hut" else "off", weight=float(WEIGHTS.get(k, 10)),
                    floor=0.0, zero=float(lo), ideal=float(hi), distance=0,
                    origin_x=0, origin_z=0, custom_scope=False, **fields)
        if k not in ("slime", "geode", "disc", "biomes"):
            rule.update(extent=50000 if k == "low" else 1024, extent_z=0)
        if k in ("hut", "low", "witch", "monument", "trial"):
            rule["biome"] = True
        if k in ("witch", "trial"):
            rule.update(radius_zero=256.0, radius_ideal=64.0)
        rules[k] = rule
    profile = dict(schema=1, version="1.21.4", start=0, end=10000, source="", threads=1,
                   batch=128, benchmark=5, timeout=60, budget=3600, mode="continuous",
                   minimum=0.0, target=95.0, primary="trial", strategy="exact", top=10,
                   pipeline="auto", join_regions=0,
                   scope_mode="rarity", scope_tier="standard", scope_x=0, scope_z=0,
                   scope_radius=2048,
                   output=str(DATA/"control"), worlds=str(DATA/"worlds"),
                   generate=False, jar="", java="java", xmx="4G", detail_timeout=300,
                   rules=rules, grades={label:float(n) for n,label in GRADES if n})
    return apply_scope(profile)


def upgrade(c):
    """Preserve the previous pair/triple radius metric and extents on existing profiles."""
    legacy_scope = "scope_mode" not in c
    c.setdefault("scope_mode", "custom")
    c.setdefault("scope_tier", "standard")
    c.setdefault("scope_x", 0)
    c.setdefault("scope_z", 0)
    c.setdefault("scope_radius", 2048)
    # Older profiles and resumed runs keep the direct scan they started with.
    c.setdefault("pipeline", "direct")
    c.setdefault("join_regions", 0)
    rules = c["rules"]
    for rule in rules.values():
        rule.setdefault("custom_scope", legacy_scope)
    rules["monument"].setdefault("count",4)
    rules["witch"].setdefault("exact_volume",False)
    return c


def check(c):
    def types(obj, template):
        if not isinstance(obj, dict) or obj.keys() != template.keys():
            raise ValueError("設定欄位與版本不符")
        for name, default in template.items():
            value = obj[name]
            if isinstance(default, dict):
                types(value, default)
            elif type(default) is float:
                if type(value) not in (int, float) or not math.isfinite(value):
                    raise ValueError(name)
            elif type(value) is not type(default):
                raise ValueError(name)
    types(c, defaults())
    levels = [c["grades"][label] for _,label in GRADES[:-1]]
    if levels[0] > 100 or levels[-1] <= 0 or any(a <= b for a,b in zip(levels,levels[1:])):
        raise ValueError("評級門檻必須從 SSS+ 到 C 依序遞減，介於 0 到 100")
    if c["schema"] != 1 or c["mode"] not in ("continuous", "target") or c["strategy"] not in ("exact", "fast"):
        raise ValueError("設定版本或模式錯誤")
    if c["pipeline"] not in PIPELINES or not 0 <= c["join_regions"] <= 100000:
        raise ValueError("搜尋管線或合併半徑錯誤")
    if c["scope_mode"] not in SCOPE_MODES or c["scope_tier"] not in SCOPE_TIERS:
        raise ValueError("全域範圍模式或尺度錯誤")
    if not 1 <= c["scope_radius"] <= 30000000 or not (-30000000 <= c["scope_x"] <= 30000000 and -30000000 <= c["scope_z"] <= 30000000):
        raise ValueError("全域中心或統一半徑超出範圍")
    if not c["source"] and not -(2**63) <= c["start"] < c["end"] <= 2**63:
        raise ValueError("種子區間錯誤")
    for name, low, high in [("batch", 1, 65536), ("threads", 0, 256), ("benchmark", 1, 1000),
                            ("timeout", 1, 3600), ("budget", 1, 31536000), ("detail_timeout", 1, 3600),
                            ("top", 1, 65536), ("minimum", 0, 100), ("target", 0, 100)]:
        if not low <= c[name] <= high:
            raise ValueError(f"{name} 必須在 {low} 到 {high} 之間")
    if c["mode"] == "target" and c["target"] < c["minimum"]:
        raise ValueError("停止分數不可低於記錄分數")
    if c["primary"] not in NAMES or not c["output"]:
        raise ValueError("請指定主要結構及輸出位置")
    for k, r in c["rules"].items():
        if r["role"] not in ROLES or not 0 <= r["weight"] <= 100000 or not 0 <= r["floor"] <= 100:
            raise ValueError(NAMES[k] + " 權重或門檻錯誤")
        if r["role"] == "off":
            continue
        if (r["zero"] == r["ideal"] or r["distance"] < 0 or r.get("extent", 0) < 0
                or r.get("extent_z", 0) < 0 or r.get("radius_zero", 1) <= r.get("radius_ideal", 0)):
            raise ValueError(NAMES[k] + " 基準或範圍錯誤")
        if k == "trial" and (r["min_effective"] < 0 or (r["min_effective"] and not r["interior"])):
            raise ValueError("最低有效塔數需要啟用內部驗證")
        if k == "fortress" and (r["min_chain"] < 0 or r["min_fortresses"] < 1 or (r["biome_clear_radius"] and not r["biome_name"])):
            raise ValueError("堡壘數量或地形設定錯誤")
        if k == "disc" and r["min_coverage"] and not r["coverage_radius"]:
            raise ValueError("請設定覆蓋半徑")
        if k == "witch":
            capacity = 441*r["count"]
            if not 0 <= r["min_volume"] <= capacity:
                raise ValueError(f"女巫小屋體積必須介於 0 與 {capacity}")
            if radial(k,r) and r["min_volume"]:
                raise ValueError("請開啟精確體積或清除最低體積")
            if r["count"] < 4 and r["exact_volume"] and r["radius"] > 256:
                raise ValueError("精確體積模式的半徑上限為 256")
        if k == "monument" and r["count"] < 4 and r["radius"] > 160:
            raise ValueError("神殿群聚半徑上限為 160")
    if not any(r["role"] in ("required", "preferred") for r in c["rules"].values()):
        raise ValueError("至少啟用一項必要或偏好條件")
    if not any(r["role"] == "required" for r in c["rules"].values()) and not weights(c):
        raise ValueError("只有偏好時需要正權重")


def weights(c):
    return {k:r["weight"] for k,r in c["rules"].items()
            if r["role"] in ("required", "preferred") and r["weight"]}


def grade(score, thresholds=None):
    return next(label for minimum, label in GRADES if score >= (thresholds or {}).get(label, minimum))


def score(c, values, upper=False):
    w = weights(c)
    points = 0
    for k, r in c["rules"].items():
        if r["role"] not in ("required", "preferred"):
            continue
        if k not in values and upper:
            points += 100*w.get(k, 0)
            continue
        q = values.get(k)
        if q is None or q < r["floor"]:
            if r["role"] == "required":
                return None
            continue
        points += q*w.get(k, 0)
    return min(100., points/sum(w.values())) if w else 100.


def radial(k, r):
    return (k == "witch" and r["count"] < 4 and not r["exact_volume"]) or (k == "trial" and not r["interior"])


def metric(k, r, hit):
    if radial(k, r) and "effective" not in hit:
        return hit["radius"]
    field = dict(low="avg_y", witch="volume", trial="effective", monument="radius",
                 geode="geodes", fortress="crossroads", slime="chunks", disc="radius", biomes="found")
    return 1 if k == "hut" else hit[field[k]]


def quality(k, r, hit):
    v = metric(k, r, hit)
    prefix = "radius_" if radial(k, r) and "effective" not in hit else ""
    lo, hi = r[prefix+"zero"], r[prefix+"ideal"]
    t = min(1., max(0., (v-lo)/(hi-lo)))
    if k == "low":
        t **= 1.5
    if r["distance"]:
        x, z = hit.get("center", (hit.get("x", 0), hit.get("z", 0)))
        d = math.hypot(x-r["origin_x"], z-r["origin_z"])
        t *= 0.25 + 0.75/(1+(d/r["distance"])**1.5)
    return 100*t


def area(r):
    x, z = r["origin_x"], r["origin_z"]
    dx = r.get("extent", 1024)
    dz = r.get("extent_z") or dx
    return [x-dx, z-dz], [x+dx, z+dz]


def fast(c):
    """The L0→L4 pool pipeline needs both quad pools on one 512-block lattice."""
    r = c["rules"]
    return (c["pipeline"] == "auto" and not c["source"] and
            all(r[k]["role"] == "required" and r[k]["count"] == 4 for k in ("witch", "monument")))


def join_radius(c):
    """Regions for pool join. Join windows sit around region (0, 0), so keep them
    inside both rule areas, origin offset included (a quad spans 2 regions)."""
    regions = c["join_regions"] or JOIN_REGIONS[c["scope_tier"]]
    def room(r):
        ex = r.get("extent", 1024)
        ez = r.get("extent_z") or ex
        return min(ex-abs(r["origin_x"]), ez-abs(r["origin_z"])) // 512 - 2
    return max(0, min(regions, *(room(c["rules"][k]) for k in ("witch", "monument"))))


def window(w):
    """Block bounds of the 2x2 region window at region (x, z)."""
    x, z = w
    return [x*512, z*512], [(x+2)*512-1, (z+2)*512-1]


def toml(c, keys, areas=None, seeds="batch.jsonl"):
    """One search spec. Several keys short-circuit in order inside one engine process."""
    areas = areas or {}
    def table(fields):
        return "".join(f"{name} = {json.dumps(value)}\n" for name, value in fields.items())
    # A superset screen: biome checks run only when every listed rule asks for them.
    biome = all(c["rules"][k].get("biome", True) for k in keys)
    lo, hi = areas.get(keys[0]) or area(c["rules"][keys[0]])
    text = (table(dict(version=c["version"], biome_check=biome)) +
            "[seeds]\n" + table(dict(file=seeds, threads=c["threads"])) +
            "[area]\n" + table(dict(min=lo, max=hi)))
    for k in keys:
        text += "[[condition]]\n" + table(condition(c, k))
        if k in AREA_KEYS and (len(keys) > 1 or k in areas):
            lo, hi = areas.get(k) or area(c["rules"][k])
            text += f"area = {{ min = {json.dumps(lo)}, max = {json.dumps(hi)} }}\n"
    return text


def spec(c, k):
    return toml(c, [k])


def condition(c, k):
    r = c["rules"][k]
    x, z = r["origin_x"], r["origin_z"]
    cond = dict(type=TYPES[k], id=k)
    for key in FILTERS[k]:
        if key in ("exact_volume","interior","min_chain","min_fortresses","min_effective","include_chamber_8","include_encounter_4","biome_name"):
            continue
        if key == "min_volume" and radial(k,r):
            continue
        if key == "biome_clear_radius" and not r["biome_name"]:
            continue
        if key in ("coverage_radius","min_coverage") and not r["coverage_radius"]:
            continue
        v = r[key]
        if key in ("biomes", "exclude") and not (k == "biomes" and key == "biomes" and v == "all"):
            v = [b.strip() for b in v.split(",") if b.strip()]
        cond[key] = v
    if k in ("slime","geode","disc","biomes"):
        cond["center"] = [x, z]
    if k in ("hut","witch","trial"):
        cond["structure"] = "trial_chambers" if k == "trial" else "swamp_hut"
    if k in ("monument","witch") and r["count"] < 4 and not radial(k,r):
        cond.update(type="nearby_cluster",structure="monument" if k=="monument" else "swamp_hut")
    if k == "fortress" and r["biome_name"]:
        cond["biome"] = r["biome_name"]
    return cond

#!/usr/bin/env python3
"""Whole-content economy check. Reads every shipped RON file, no cargo needed.
Run from the repo root:  python3 docs/build/economy_check.py [--order] [--owners] [--tier] [--quiet]

It plays a bot through the world the content describes:
  the world holds  biome surfaces and plants, trees of those biomes, ores, structure palettes, whatever those blocks
                   turn into (forms) or put down by rule, and anything the bot places;
  the bot gets     what a world block drops when its Hard <= the bite of the best material held (hand = 30),
                   what creatures drop, what any rule `Drop`s, bucket fills, what the crates of reachable structures hold
                   (content/loot), and every recipe whose inputs, station
                   and material it holds.
Hard failures (exit 1): a broken reference in a recipe, the base ladder out of order, a base station nobody can build,
a canonical item missing, a recipe loop, or anything listed under UNREACHABLE.
Reports (exit 0): DEAD-END items (obtainable, but nothing uses them), drops no recipe uses, and notes (--owners),\ngrouped by the file that owns them.
"""
import glob, os, re, sys
from collections import defaultdict

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "ws-content", "content")
HAND_BITE = 30
LADDER = ["knapped_chert", "russet", "bellmetal", "harrow", "keening"]
BASE_STATIONS = ["Bench", "Hearth", "Kiln", "Forge", "Loom", "Resonator"]
CANON_ITEMS = "stick cord fiber knapped_chert char russet wen bellmetal harrow keening resin feather hide wool_tuft bone fang salt_pinch lumen_dust gloam_dust egg raw_meat cooked_meat raw_fish cooked_fish bread hullgrain knobroot duskberry gourd honeycomb stew hullgrain_seed knobroot_seed gourd_seed pick axe spade sickle hoe blade spear maul bow arrow sling shield helm vest leggings boots bucket water_bucket striker essence focus_stone history_book".split()
# Handed over by engine code, not by content (say why).
ENGINE_GIVES = {"essence": "befriending or defeating a creature (ws-create)", "egg": "fenhens lay at dawn (ws-sim)"}
ENGINE_GIVES.update({k: "a torn page: put in a pack, a crate or the ground by ws-law/src/story_pages.rs" for k in "page_direction page_gravity page_heat page_light page_scale page_sound page_space page_time page_water".split()})
# Items the engine acts on by key or role with no rule of their own (economy.md "Engine roles").
ENGINE_USES = set("pack chart map_shard grapnel ray_kite hand_lantern ore_compass bellows_pump saddle waystone_key bellows history_book".split())
USEFUL_ROLES = {"Tool", "Weapon", "Armor", "Food", "Seed", "Bucket", "Book", "Focus", "Essence", "Ammo", "Bow", "Shield"}


def records(path):
    """Top-level `( ... )` records of one RON list, comments stripped, as text."""
    text = open(path, encoding="utf-8").read()
    out, depth, start, i, n = [], 0, None, 0, len(text)
    while i < n:
        c = text[i]
        if c == '"':
            i += 1
            while i < n and text[i] != '"': i += 2 if text[i] == "\\" else 1
        elif c == "/" and text[i + 1:i + 2] == "/":
            j = text.find("\n", i); j = n if j < 0 else j
            text = text[:i] + " " * (j - i) + text[j:]; i = j; continue
        elif c in "([{":
            if depth == 1 and c == "(" and start is None: start = i
            depth += 1
        elif c in ")]}":
            depth -= 1
            if depth == 1 and start is not None and c == ")": out.append(text[start:i + 1]); start = None
        i += 1
    return out


def folder(name):
    for f in sorted(glob.glob(os.path.join(ROOT, name, "*.ron"))):
        for r in records(f): yield name + "/" + os.path.basename(f), r


def first(rx, s, default=None):
    m = re.search(rx, s, re.S)
    return m.group(1) if m else default

def top(rec):
    """The record with nested rule lists blanked, so `key:` and friends are the record's own."""
    return re.sub(r"rules: \[.*?\]\s*(?=,\s*\w+:|\)\s*$)", "rules: []", rec, flags=re.S)

def props(rec):
    return {k: int(v) for k, v in re.findall(r"(\w+): (\d+)", first(r"props: \{(.*?)\}", rec, ""))}

def tags(rec):
    return re.findall(r'"(\w+)"', first(r"tags: \[(.*?)\]", rec, ""))

def rule_text(rec):
    i = rec.find("rules: [")
    return rec[i:] if i >= 0 else ""

def rule_makes(rec):
    """(dropped things, blocks put down, species spawned) by the rules of a record."""
    rt = rule_text(rec)
    return (set(re.findall(r'Drop\(item: "(\w+)"', rt)),
            set(re.findall(r'(?:SetBlock|Spread)\([^)]*?to: Id\("(\w+)"\)', rt)) | set(re.findall(r'Transform\([^)]*into: "(\w+)"', rt)),
            set(re.findall(r'Species\("(\w+)"\)', rt)))

def drop_list(rec):
    body = first(r"drops: \[(.*?)\]\s*(?:,|\))", rec, "")
    return [(k, key, int(c)) for k, key, c in re.findall(r'item: \(kind: (\w+), key: "(\w+)"\)[^)]*?chance_pct: (\d+)', body)]


# ---------------------------------------------------------------- load
BLOCKS, ITEMS, CREATURES, RECIPES, OWNER = {}, {}, {}, [], {}
errs, notes = [], []
for f, r in folder("blocks"):
    k = first(r'key: "(\w+)"', r); p = props(r); d, b, s = rule_makes(r)
    BLOCKS[k] = dict(file=f, props=p, tags=tags(r), tool=first(r"\btool: (\w+)", top(r), "None"), station=first(r"\bstation: (\w+)", top(r)), role=first(r"\brole: (\w+)", top(r), "None"),
                     forms=re.findall(r'\(\w+, "(\w+)"\)', first(r"forms: \[(.*?)\]", r, "")), drops=drop_list(top(r)), no_drop="no_drop: true" in r,
                     rule_drops=d, rule_blocks=b, rule_spawns=s)
    OWNER["b:" + k] = f
for f, r in folder("items"):
    k = first(r'key: "(\w+)"', r); t = top(r); d, b, s = rule_makes(r)
    ITEMS[k] = dict(file=f, props=props(r), tags=tags(r), role=first(r"\brole: (\w+)", t, "Material"), tool=first(r"\btool: (\w+)", t, "None"), workable="workable: true" in t, places=first(r'places: "(\w+)"', t),
                    rules="rules: [" in r and "(on:" in rule_text(r), rule_drops=d, rule_blocks=b, rule_spawns=s, name=first(r'name: "([^"]*)"', r, k))
    OWNER[k] = f
for f, r in folder("creatures"):
    k = first(r'key: "(\w+)"', r); d, b, s = rule_makes(r)
    CREATURES[k] = dict(file=f, tags=tags(r), drops=drop_list(top(r)), rule_drops=d, rule_blocks=b, rule_spawns=s,
                        hp=int(first(r"\bhp: (\d+)", top(r), "0")), weight=int(first(r"habitat: \([^)]*?weight: (\d+)", r, "0")), biomes=re.findall(r'"(\w+)"', first(r"habitat: \([^)]*?biomes: \[(.*?)\]", r, "")))
BOSSES = {first(r'key: "(\w+)"', r) for f, r in folder("bosses")}
for f, r in folder("recipes"):
    ins = [(("b:" if k == "Block" else "") + key, int(n)) for k, key, n in re.findall(r'Exact\(\(kind: (\w+), key: "(\w+)"\)\), (\d+)\)', r)]
    ins += [("#" + t, int(n)) for t, n in re.findall(r'Tag\("(\w+)"\), (\d+)\)', r)]
    o = re.search(r'output: \(\(kind: (\w+), key: "(\w+)"\), (\d+)\)', r)
    RECIPES.append(dict(file=f, key=first(r'key: "(\w+)"', r), inputs=ins, out=("b:" if o.group(1) == "Block" else "") + o.group(2), n=int(o.group(3)),
                        station=first(r"station: (\w+)", r, "Hand"), mu=int(first(r"material_units: (\d+)", r, "0"))))
BIOMES = {first(r'key: "(\w+)"', r): r for _, r in folder("biomes")}
TREES = {first(r'key: "(\w+)"', r): r for _, r in folder("trees")}
ORES = [(first(r'block: "(\w+)"', r), int(first(r"y_max: (\d+)", r, "255")), re.findall(r'"(\w+)"', first(r"biomes: \[(.*?)\]", r, ""))) for _, r in folder("ores")]
STRUCTS = {first(r'key: "(\w+)"', r): (f, re.findall(r'"(\w+)"', first(r"palette: \[(.*?)\]", r, ""))) for f, r in folder("structures")}
STRUCT_TAGS = {first(r'key: "(\w+)"', r): set(tags(r)) for f, r in folder("structures")}
SPAWNED = {first(r'structure: "(\w+)"', r) for _, r in folder("structure_spawns")}
# Loot (content/loot): a crate rolls the table named like its structure, else the one named like a tag of the structure
# (last tag first); `<structure>_relic` is handed over whole by the structure's chief crate. Spell picks are pages, not things.
STRUCT_TAG_LIST = {first(r'key: "(\w+)"', r): tags(r) for f, r in folder("structures")}
LOOT = {first(r'key: "(\w+)"', r): [(kind, key) for kind, key in re.findall(r'thing: \(kind: (\w+), key: "(\w+)"\)', r) if kind in ("Item", "Block")] for _, r in folder("loot")}
CRATES = {k for k, b in BLOCKS.items() if b.get("role") == "Crate"}
def loot_of(sk):
    """Everything the crates of structure `sk` can hold."""
    table = sk if sk in LOOT else next((t for t in reversed(STRUCT_TAG_LIST.get(sk, [])) if t in LOOT), None)
    return (LOOT.get(table, []) if table else []) + LOOT.get(sk + "_relic", [])
LAW_TEXT = "".join(r for _, r in folder("laws"))

def exists(k): return (k[2:] in BLOCKS) if k.startswith("b:") else k in ITEMS

# ---------------------------------------------------------------- references
for k in CANON_ITEMS:
    if k not in ITEMS: errs.append(f"missing canonical item {k}")
seen = set()
for r in RECIPES:
    w = f"{r['file']} recipe {r['key']}"
    if r["key"] in seen: errs.append(f"{w}: duplicate recipe key")
    seen.add(r["key"])
    for k, _ in r["inputs"] + [(r["out"], 0)]:
        if not k.startswith("#") and not exists(k): errs.append(f"{w}: unknown {'block' if k.startswith('b:') else 'item'} {k.split(':')[-1]}")
    if len(r["inputs"]) > 4: errs.append(f"{w}: more than 4 inputs")
for k, i in ITEMS.items():
    if i["places"] and i["places"] not in BLOCKS: errs.append(f"{i['file']} item {k}: places unknown block {i['places']}")
for k, b in BLOCKS.items():
    for kind, key, _ in b["drops"]:
        if not exists(("b:" if kind == "Block" else "") + key): errs.append(f"{b['file']} block {k}: drops unknown {kind.lower()} {key}")
for k, c in CREATURES.items():
    for kind, key, _ in c["drops"]:
        if not exists(("b:" if kind == "Block" else "") + key): errs.append(f"{c['file']} creature {k}: drops unknown {kind.lower()} {key}")

TAGGED = defaultdict(list)
for k, i in ITEMS.items():
    for t in i["tags"]: TAGGED[t].append(k)
for k, b in BLOCKS.items():
    for t in b["tags"]: TAGGED[t].append("b:" + k)
MATS = {k: i["props"].get("Hard", 0) for k, i in ITEMS.items() if i["workable"]}

# ---------------------------------------------------------------- tiers (progression.md 15)
# Each tier adds stations, a bite ceiling, more of the map and more dangerous creatures. The last tier is everything.
CAVES = {k for k, r in BIOMES.items() if "cave: true" in r}
WEIRD = {k: int(first(r"\bweird: (\d+)", r, "0")) for k, r in BIOMES.items()}
UNDERGROUND = {first(r'structure: "(\w+)"', r) for _, r in folder("structure_spawns") if "underground: true" in r}
FOES = {"predator", "dark", "deep", "giant", "undead", "spirit"}
NEAR = {k for k in BIOMES if k not in CAVES and WEIRD[k] < 30}           # ordinary country within an hour's walk
SURFACE = {k for k in BIOMES if k not in CAVES} | {"lumen_grotto"}      # every strange place, and the first caves
def lives(c, biomes): return not c["biomes"] or bool(set(c["biomes"]) & biomes)
# name, stations, bite ceiling, biomes, deepest ore (lowest y_max worth reaching), creatures, structures
TIERS = [
    dict(name="10 min", stations={"Hand", "Bench", "Hearth"}, bite=50, biomes={"home_valley"}, ore_y=90, creature=lambda k, c: not (set(c["tags"]) & FOES) and c["hp"] <= 60 and lives(c, {"home_valley"}), structure=lambda k, f: f.endswith("valley.ron")),
    dict(name="1 h", stations={"Hand", "Bench", "Hearth", "Kiln", "Loom"}, bite=58, biomes=NEAR, ore_y=91, creature=lambda k, c: not (set(c["tags"]) & {"deep", "giant"}) and c["hp"] <= 90 and lives(c, NEAR), structure=lambda k, f: k not in UNDERGROUND and not (STRUCT_TAGS[k] & {"dungeon", "underground", "vault"})),
    dict(name="5 h", stations={"Hand", "Bench", "Hearth", "Kiln", "Loom", "Forge"}, bite=88, biomes=SURFACE, ore_y=30, creature=lambda k, c: not c["file"].endswith("giants.ron") and c["hp"] <= 300 and lives(c, SURFACE), structure=lambda k, f: "vault" not in STRUCT_TAGS[k]),
    dict(name="20 h", stations=None, bite=100, biomes=set(BIOMES), ore_y=0, creature=lambda k, c: True, structure=lambda k, f: True),
]
CUT_TAGS = {"plant", "leaf", "vine", "fungus"}  # a Cut-class tool (sickle) takes these blocks whole

def play(tier, log=None):
    """Everything the bot can hold inside one tier. Returns (have, world, alive, stations, bite, src)."""
    world, why_world, have, src, stations, bite = set(), {}, set(), {}, {"Hand"}, HAND_BITE
    def put(b, why):
        if b and b != "air" and b in BLOCKS and b not in world: world.add(b); why_world[b] = why; return True
        return False
    def got(k, why):
        if k in have or not exists(k): return False
        have.add(k); src[k] = why
        if log is not None: log.append(f"  {k:<26} {why}")
        return True
    for bk, r in BIOMES.items():
        if bk not in tier["biomes"]: continue
        for f in ("surface", "under", "shore", "stone"): put(first(rf'\b{f}: "(\w+)"', r), f"biome {bk}")
        for p in re.findall(r'\("(\w+)", \d+\)', first(r"plants: \[(.*?)\]", r, "")): put(p, f"plant of biome {bk}")
        for t in re.findall(r'\("(\w+)", \d+\)', first(r"trees: \[(.*?)\]", r, "")):
            for f in ("trunk", "leaf", "fruit", "sapling"): put(first(rf'\b{f}: "(\w+)"', TREES.get(t, "")), f"tree {t}")
    for b, y_max, ore_biomes in ORES:
        if y_max >= tier["ore_y"] and (not ore_biomes or set(ore_biomes) & tier["biomes"]): put(b, "ore")
    for sk, (f, pal) in STRUCTS.items():
        if (sk in SPAWNED or f.endswith("valley.ron")) and tier["structure"](sk, f):
            for b in pal: put(b, f"structure {sk}")
            # Crates are luck, so they do not count toward what a tier can make; they do count for "can it be had at all".
            if tier["stations"] is None and CRATES & set(pal):
                for kind, key in loot_of(sk): got(("b:" if kind == "Block" else "") + key, f"crate of structure {sk}")
    put("water", "sea level")
    # a boss with weight 0 stands in its own arena (content/bosses), placed once per world
    alive = {k for k, c in CREATURES.items() if (c["weight"] > 0 or k in BOSSES) and tier["creature"](k, c)}
    def host_rules(d, why):
        ch = False
        for i in d["rule_drops"]: ch |= got(i if i in ITEMS else "b:" + i, f"rule on {why}")
        for b in d["rule_blocks"]: ch |= put(b, f"rule on {why}")
        for s in d["rule_spawns"]:
            if s in CREATURES and s not in alive and tier["creature"](s, CREATURES[s]): alive.add(s); ch = True
        return ch
    for k, why in ENGINE_GIVES.items(): got(k, "engine: " + why)
    changed = True
    while changed:
        changed = False
        cutter = any(k in ITEMS and ITEMS[k]["tool"] == "Cut" for k in have)
        for b in sorted(world):
            d = BLOCKS[b]
            for f in d["forms"]: changed |= put(f, f"form of {b}")
            changed |= host_rules(d, f"block {b}")
            hard = d["props"].get("Hard", 0)
            if d["props"].get("Fluid", 0) or hard >= 100 or hard > bite: continue
            if cutter and set(d["tags"]) & CUT_TAGS and not d["no_drop"]: changed |= got("b:" + b, f"cut whole with a sickle: {why_world[b]}")
            if d["drops"]:
                for kind, key, _ in d["drops"]: changed |= got(("b:" if kind == "Block" else "") + key, f"drop of block {b} (hard {hard} <= bite {bite})")
            elif not d["no_drop"]: changed |= got("b:" + b, f"dug: {why_world[b]}, hard {hard} <= bite {bite}")
        for c in sorted(alive):
            d = CREATURES[c]
            for kind, key, _ in d["drops"]: changed |= got(("b:" if kind == "Block" else "") + key, f"drop of {c}")
            changed |= host_rules(d, f"creature {c}")
        for k in sorted(have):
            if k.startswith("b:"): changed |= put(k[2:], "placed by the player")
            else:
                i = ITEMS[k]; changed |= host_rules(i, f"item {k}")
                if i["places"]: changed |= put(i["places"], f"placed with {k}")
        for k, i in ITEMS.items():  # bucket fills
            if i["role"] == "Bucket" and i["places"] in world and any(ITEMS[h]["role"] == "Bucket" and not ITEMS[h]["places"] for h in have if h in ITEMS): changed |= got(k, f"bucket used on {i['places']}")
        for r in RECIPES:
            if r["out"] in have or r["station"] not in stations: continue
            if not all((any(x in have for x in TAGGED.get(k[1:], [])) if k.startswith("#") else k in have) for k, _ in r["inputs"]): continue
            if r["mu"] and not any(m in have for m in MATS): continue
            changed |= got(r["out"], f"{r['station']}: {r['key']}")
        for k in list(have):
            st = BLOCKS[k[2:]]["station"] if k.startswith("b:") else None
            if st not in (None, "Hand") and st not in stations and (tier["stations"] is None or st in tier["stations"]): stations.add(st); changed = True
        if any(k in ITEMS and ITEMS[k]["tool"] == "Mine" for k in have):
            nb = max([bite] + [h for m, h in MATS.items() if m in have and h <= tier["bite"]])
            if nb != bite:
                bite = nb; changed = True
                if log is not None: log.append(f"-- best bite is now {bite}")
    return have, world, alive, stations, bite, src

order = []
RUNS = [play(t, order if t is TIERS[-1] else None) for t in TIERS]
have, world, alive, stations, bite, src = RUNS[-1]
for sk, (f, pal) in STRUCTS.items():
    if not (sk in SPAWNED or f.endswith("valley.ron")): notes.append((f, f"structure {sk} has no structure_spawn"))

# ---------------------------------------------------------------- verdicts
unreachable = defaultdict(list)
for k, i in ITEMS.items():
    if k not in have: unreachable[i["file"]].append(f"item {k}")
for r in RECIPES:
    if r["out"] not in have and exists(r["out"]):
        miss = [k for k, _ in r["inputs"] if not (any(x in have for x in TAGGED.get(k[1:], [])) if k.startswith("#") else k in have)]
        unreachable[r["file"]].append(f"recipe {r['key']} (missing {', '.join(miss) or 'station ' + r['station']})")
for k, b in BLOCKS.items():
    made = any(r["out"] == "b:" + k for r in RECIPES)
    if made and "b:" + k not in have: unreachable[b["file"]].append(f"block {k}")
for s in BASE_STATIONS:
    if s not in stations: errs.append(f"station never built: {s}")
# each rung must cut the ore of the next: the ore's Hard <= the Hard of the material below it
for below, ore in zip(LADDER, ["russet_ore", "wen_ore", "harrow_ore", "keening_shard"]):
    if ore in BLOCKS and BLOCKS[ore]["props"].get("Hard", 0) > MATS.get(below, 0): errs.append(f"ladder: a {below} pick (bite {MATS.get(below, 0)}) cannot cut {ore} (hard {BLOCKS[ore]['props'].get('Hard', 0)})")
if BLOCKS.get("chert", {}).get("props", {}).get("Hard", 0) > HAND_BITE: errs.append("ladder: chert cannot be taken by hand")
for a, b in zip(LADDER, LADDER[1:]):
    if a in MATS and b in MATS and MATS[a] >= MATS[b]: errs.append(f"bite does not rise from {a} to {b}")

# uses: what an item is for
used_in = defaultdict(set)
for r in RECIPES:
    for k, _ in r["inputs"]:
        for x in (TAGGED.get(k[1:], []) if k.startswith("#") else [k]): used_in[x].add(r["key"])
ALL_RULES = "".join(rule_text(r) for name in ("blocks", "items", "creatures", "spells", "laws") for _, r in folder(name))
def use_of(k):
    i = ITEMS[k]; p = i["props"]
    if used_in[k]: return "recipe"
    if i["rules"]: return "rules"
    if i["role"] in USEFUL_ROLES: return "role"
    if i["workable"]: return "material"
    if i["places"]: return "places"
    if k in ENGINE_USES: return "engine"
    if p.get("Fuel", 0) >= 10: return "fuel"
    if re.search(rf'id: "{k}"', ALL_RULES): return "named by a rule"
    return None
dropped_by = defaultdict(list)
for c, d in CREATURES.items():
    for kind, key, _ in d["drops"]:
        if kind == "Item": dropped_by[key].append(c)
    for key in d["rule_drops"]: dropped_by[key].append(c)
for b, d in BLOCKS.items():
    for kind, key, _ in d["drops"]:
        if kind == "Item": dropped_by[key].append("block " + b)
dead = defaultdict(list)
for k, i in ITEMS.items():
    if use_of(k) is None:
        dead[i["file"]].append(f"{k}" + (f" (drop of {', '.join(sorted(set(dropped_by[k]))[:3])})" if dropped_by[k] else " (crafted or found, then nothing)"))
for c, d in CREATURES.items():
    if c not in alive: notes.append((d["file"], f"creature {c} has habitat weight 0 and no rule spawns it"))

# no recipe may need its own output, directly or through other recipes
edges, state, loops = defaultdict(set), {}, []
for r in RECIPES:
    for k, _ in r["inputs"]:
        for x in (TAGGED.get(k[1:], []) if k.startswith("#") else [k]): edges[x].add(r["out"])
def dfs(n):
    stack = [(n, iter(sorted(edges.get(n, ()))))]; path = [n]; state[n] = 1
    while stack:
        node, it = stack[-1]
        for m in it:
            if state.get(m) == 1: loops.append(" -> ".join(path[path.index(m):] + [m]))
            elif state.get(m) is None: state[m] = 1; path.append(m); stack.append((m, iter(sorted(edges.get(m, ()))))); break
        else: state[node] = 2; path.pop(); stack.pop()
for n in sorted(edges):
    if state.get(n) is None: dfs(n)
# Converting back and forth is fine. A loop is a fault when a member cannot be had from outside it,
# or when single-input recipes round the loop give back more than they take (free goods).
def best_ratio(x, y):
    rs = [r["n"] / r["inputs"][0][1] for r in RECIPES if r["out"] == y and len(r["inputs"]) == 1 and not r["mu"] and (r["inputs"][0][0] == x or (r["inputs"][0][0].startswith("#") and x in TAGGED.get(r["inputs"][0][0][1:], [])))]
    return max(rs) if rs else None
for l in sorted(set(loops)):
    members = l.split(" -> ")
    if any(m not in have for m in members): errs.append("recipe loop with no way in: " + l); continue
    gain = 1.0
    for x, y in zip(members, members[1:]):
        q = best_ratio(x, y)
        if q is None: gain = 0; break
        gain *= q
    if gain > 1.0001: errs.append(f"recipe loop multiplies goods x{gain:.2f}: {l}")
# drops whose only use is what they already do in the hand: nothing can be made of them
no_recipe = defaultdict(list)
for k, i in ITEMS.items():
    if dropped_by[k] and not used_in[k] and use_of(k) is not None and i["role"] not in ("Seed", "Food"): no_recipe[i["file"]].append(f"{k} ({use_of(k)}; drop of {', '.join(sorted(set(dropped_by[k]))[:3])})")

# ---------------------------------------------------------------- progression by tier
def kind_of(k):
    if k.startswith("b:"): return "station" if BLOCKS[k[2:]]["station"] not in (None, "Hand") else "building"
    r = ITEMS[k]["role"]
    return {"Tool": "tools", "Weapon": "weapons", "Bow": "weapons", "Ammo": "weapons", "Shield": "weapons", "Armor": "worn", "Food": "food"}.get(r, "other")
KINDS = ["tools", "weapons", "worn", "food", "building", "station", "other"]
def made(run):
    """Distinct useful things some recipe gives in this tier (inputs, station and material all in reach)."""
    h, st = run[0], run[3]
    ok = lambda r: r["station"] in st and all((any(x in h for x in TAGGED.get(k[1:], [])) if k.startswith("#") else k in h) for k, _ in r["inputs"]) and (not r["mu"] or any(m in h for m in MATS))
    return {r["out"] for r in RECIPES if ok(r) and (r["out"].startswith("b:") or use_of(r["out"]))}
MADE = [made(r) for r in RUNS]
pacing = []
total = len(MADE[-1]) or 1
for n, t in enumerate(TIERS):
    new = MADE[n] - (MADE[n - 1] if n else set())
    share = 100 * len(new) // total
    lo, hi = [(10, 35), (25, 45), (15, 35), (5, 20)][n]
    if not lo <= share <= hi: pacing.append(f"{t['name']}: {share}% of everything arrives here (wanted {lo}-{hi}%)")
    for kd in ("tools", "weapons", "worn", "food", "building"):
        if not any(kind_of(k) == kd for k in new): pacing.append(f"{t['name']}: nothing new to make in '{kd}'")
for n in range(1, len(RUNS)):
    lost = MADE[n - 1] - MADE[n]
    if lost: pacing.append(f"{TIERS[n]['name']}: loses {sorted(lost)[:5]}")

# ---------------------------------------------------------------- report
if "--order" in sys.argv: print("\n".join(order))
n_unreach = sum(len(v) for v in unreachable.values()); n_dead = sum(len(v) for v in dead.values())
print(f"{len(ITEMS)} items, {len(RECIPES)} recipes, {len(BLOCKS)} blocks ({len(world)} in the world), {len(CREATURES)} creatures ({len(alive)} appear), "
      f"{len(stations) - 1} stations, final bite {bite}: {len(errs)} errors, {n_unreach} unreachable, {n_dead} dead-end items, {sum(len(v) for v in no_recipe.values())} drops no recipe uses")
if "--quiet" not in sys.argv:
    for e in errs: print("ERR", e)
    for title, table in (("UNREACHABLE (nothing in the content hands it over)", unreachable), ("DEAD-END (obtainable, used by nothing)", dead), ("DROPS NO RECIPE USES (still do something by themselves)", no_recipe)):
        if table: print("\n" + title)
        for f in sorted(table):
            print(f"  {f}: {len(table[f])}")
            for x in sorted(table[f]): print(f"    {x}")
    print("\nPROGRESSION (distinct useful things a recipe gives; cumulative, new in brackets)")
    print("  tier     total       " + "".join(f"{k:>14}" for k in KINDS) + "   stations, bite")
    for n, t in enumerate(TIERS):
        prev = MADE[n - 1] if n else set()
        cells = "".join(f"{sum(1 for k in MADE[n] if kind_of(k) == kd):>7} (+{sum(1 for k in MADE[n] - prev if kind_of(k) == kd):<3})" for kd in KINDS)
        print(f"  {t['name']:<7}{len(MADE[n]):>5} (+{len(MADE[n] - prev):<4}){cells}   {len(RUNS[n][3]) - 1}, {RUNS[n][4]}")
    for x in pacing: print("  PACING", x)
    if "--tier" in sys.argv:
        for n, t in enumerate(TIERS):
            print(f"\n  new at {t['name']}: " + " ".join(sorted(MADE[n] - (MADE[n - 1] if n else set()))))
    if "--owners" in sys.argv and notes:
        print("\nNOTES")
        for f, n in sorted(notes): print(f"  {f}: {n}")
sys.exit(1 if errs or n_unreach or pacing else 0)

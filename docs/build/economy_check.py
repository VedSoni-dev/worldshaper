#!/usr/bin/env python3
"""Proof that the survival ladder is completable. Reads the shipped RON, no cargo needed.
Run from the repo root:  python3 docs/build/economy_check.py [--order]
It plays a bot that may only take a block whose hardness <= the bite of its best pick, hunt what the
creature table drops, and craft a recipe when it holds every input and stands at a station it built.
Fails (exit 1) on: missing canonical item, unknown item, non-canonical block, unreachable item or
recipe output, a station nobody can build, a recipe loop, or a tier that is out of order."""
import os, re, sys, glob

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "ws-content", "content")
def lines(folder):
    for f in sorted(glob.glob(os.path.join(ROOT, folder, "*.ron"))):
        for l in open(f):
            if l.startswith("(key:"): yield l

ITEMS = {}
for l in lines("items"):
    props = dict((k, int(v)) for k, v in re.findall(r"(\w+): (\d+)", re.search(r"props: \{(.*?)\}", l).group(1)))
    ITEMS[re.match(r'\(key: "(\w+)"', l).group(1)] = dict(props=props, tags=re.findall(r'"(\w+)"', re.search(r"tags: \[(.*?)\]", l).group(1)), workable="workable: true" in l, places=(re.search(r'places: "(\w+)"', l) or [None, None])[1])
RECIPES = []
for l in lines("recipes"):
    ins = [(("b:" if k == "Block" else "") + key, int(n)) for k, key, n in re.findall(r'Exact\(\(kind: (\w+), key: "(\w+)"\)\), (\d+)\)', l)]
    ins += [("#" + t, int(n)) for t, n in re.findall(r'Tag\("(\w+)"\), (\d+)\)', l)]
    o = re.search(r'output: \(\(kind: (\w+), key: "(\w+)"\), (\d+)\)', l)
    RECIPES.append(dict(key=re.match(r'\(key: "(\w+)"', l).group(1), inputs=ins, out=("b:" if o.group(1) == "Block" else "") + o.group(2), n=int(o.group(3)),
                        station=(re.search(r"station: (\w+)", l) or [0, "Hand"])[1], mu=int((re.search(r"material_units: (\d+)", l) or [0, 0])[1])))

CANON_ITEMS = "stick cord fiber knapped_chert char russet wen bellmetal harrow keening resin feather hide wool_tuft bone fang salt_pinch lumen_dust gloam_dust egg raw_meat cooked_meat raw_fish cooked_fish bread hullgrain knobroot duskberry gourd honeycomb stew hullgrain_seed knobroot_seed gourd_seed pick axe spade sickle hoe blade spear maul bow arrow sling shield helm vest leggings boots bucket water_bucket striker essence focus_stone history_book".split()
CANON_BLOCKS = set("meadow_turf loam peat clay sand gravel stone deepstone rootstone chalk snow ice water emberflow quicksilt mud silt paleleaf_log paleleaf_leaves paleleaf_sapling pine_log pine_leaves pine_sapling willow_log willow_leaves willow_sapling elder_log elder_leaves elder_sapling plank brick stonework thatch clearpane saltglass char_seam russet_ore wen_ore salt_crystal lumen harrow_ore keening_shard chert tall_grass reed fern moss mushroom glowcap bramble daisy bluebell poppy lily kelp hullgrain_crop knobroot_crop duskberry_bush gourd_crop torch lantern bench hearth kiln forge loom resonator crate bedroll door ladder fence stairs slab bell shrine altar cairn waystone boundary_stone standing_stone scarecrow hive glasstone ash rubble tilled_soil path wool cobweb".split())
# Hardness a pick must match to get a drop (progression.md 5). Hand bite = 30.
HARD = dict(stone=40, deepstone=52, chert=30, clay=12, sand=10, gravel=12, chalk=30, char_seam=40, russet_ore=48, wen_ore=55, salt_crystal=35, lumen=45, harrow_ore=68, keening_shard=85, paleleaf_log=25, pine_log=25, willow_log=25, elder_log=25)
SOFT = "rubble tall_grass reed fern moss mushroom glowcap daisy bluebell poppy lily kelp cobweb paleleaf_leaves pine_leaves willow_leaves elder_leaves".split()
BLOCK_TAGS = {"trunk": ["paleleaf_log", "pine_log", "willow_log", "elder_log"], "leaf": ["paleleaf_leaves", "pine_leaves", "willow_leaves", "elder_leaves"], "plant": ["tall_grass", "reed", "fern", "moss"]}
# What the world hands over without a recipe: creature drops, harvests, bucket fills.
WILD = {"raw_meat": "woolback, fenhen, tusker", "hide": "woolback, branchdeer, wolf", "wool_tuft": "woolback", "feather": "fenhen", "egg": "fenhen at dawn near reeds", "raw_fish": "driftfish", "honeycomb": "hive",
        "fang": "wolf", "bone": "kills", "gloam_dust": "gloamer", "lumen_dust": "lanternmoth", "essence": "befriended or defeated creature", "knobroot": "wild or farmed", "hullgrain": "wild or farmed",
        "duskberry": "duskberry bush", "gourd": "gourd vine", "water_bucket": "bucket used on water", "quicksilt_bucket": "bucket used on quicksilt", "emberflow_bucket": "bucket used on emberflow"}
# Bonus drops no ladder step may depend on (each has Value and is a workable material or reagent).
BONUS = "antler tusk claw shell jaw_plate husk_core harrow_nugget map_shard chart".split()
LADDER = ["knapped_chert", "russet", "bellmetal", "harrow", "keening"]

errs, order, have, stations, bite = [], [], set(), {"Hand"}, 30
for k in CANON_ITEMS:
    if k not in ITEMS: errs.append(f"missing canonical item {k}")
for r in RECIPES:
    for k, _ in r["inputs"] + [(r["out"], 0)]:
        if k.startswith("b:") and k[2:] not in CANON_BLOCKS: errs.append(f"{r['key']}: non-canonical block {k[2:]}")
        if not k.startswith(("b:", "#")) and k not in ITEMS: errs.append(f"{r['key']}: unknown item {k}")
    if len(r["inputs"]) > 4: errs.append(f"{r['key']}: more than 4 inputs")
for k, i in ITEMS.items():
    if i["places"] and i["places"] not in CANON_BLOCKS: errs.append(f"{k}: places non-canonical block {i['places']}")
mats = {k: i["props"].get("Hard", 0) for k, i in ITEMS.items() if i["workable"]}
tagged = {}
for k, i in ITEMS.items():
    for t in i["tags"]: tagged.setdefault(t, []).append(k)
for t, bs in BLOCK_TAGS.items(): tagged.setdefault(t, []).extend("b:" + b for b in bs)

def got(k, why):
    have.add(k); order.append(f"  {k:<22} {why}")
changed = True
while changed:
    changed = False
    for b in SOFT:
        if "b:" + b not in have: got("b:" + b, "gathered by hand"); changed = True
    for b, h in HARD.items():
        if h <= bite and "b:" + b not in have: got("b:" + b, f"dug: hardness {h} <= bite {bite}"); changed = True
    for k, src in WILD.items():
        if k not in have and (not k.endswith("_bucket") or "bucket" in have): got(k, src); changed = True
    for r in RECIPES:
        if r["out"] in have or r["station"] not in stations: continue
        if not all((any(x in have for x in tagged.get(k[1:], [])) if k.startswith("#") else k in have) for k, _ in r["inputs"]): continue
        if r["mu"] and not any(m in have for m in mats): continue
        got(r["out"], f"{r['station']}: {r['key']}"); changed = True
        s = r["out"][2:].capitalize()
        if r["out"].startswith("b:") and s in ("Bench", "Hearth", "Kiln", "Forge", "Loom", "Resonator"): stations.add(s)
    if "pick" in have:
        nb = max([bite] + [h for m, h in mats.items() if m in have and m in LADDER])
        if nb != bite: bite = nb; order.append(f"-- best pick bite is now {bite}"); changed = True

for k in ITEMS:
    if k not in have and k not in BONUS: errs.append(f"unreachable item {k}")
for r in RECIPES:
    if r["out"] not in have and not any(k in BONUS for k, _ in r["inputs"]): errs.append(f"unreachable recipe {r['key']}")
for s in ("Bench", "Hearth", "Kiln", "Forge", "Loom", "Resonator"):
    if s not in stations: errs.append(f"station never built: {s}")
pos = [next((n for n, l in enumerate(order) if l.split()[0] == m), -1) for m in LADDER]
if -1 in pos or pos != sorted(pos): errs.append(f"ladder out of order: {pos}")
for a, b in zip(LADDER, LADDER[1:]):
    if mats[a] >= mats[b]: errs.append(f"bite does not rise from {a} to {b}")
# no recipe may need its own output, directly or through other recipes
edges, state = {}, {}
for r in RECIPES:
    for k, _ in r["inputs"]:
        for x in (tagged.get(k[1:], []) if k.startswith("#") else [k]): edges.setdefault(x, set()).add(r["out"])
def dfs(n, path):
    if state.get(n) == 2: return
    if state.get(n) == 1: errs.append("recipe loop: " + " -> ".join(path[path.index(n):] + [n])); return
    state[n] = 1
    for m in sorted(edges.get(n, ())): dfs(m, path + [n])
    state[n] = 2
for n in sorted(edges): dfs(n, [])
# does the block file agree with what the bot assumed? (only once it exists)
btext = "".join(open(f).read() for f in sorted(glob.glob(os.path.join(ROOT, "blocks", "*.ron"))))
if btext:
    for b in sorted({k[2:] for r in RECIPES for k, _ in r["inputs"] + [(r["out"], 0)] if k.startswith("b:")} | {i["places"] for i in ITEMS.values() if i["places"]}):
        if f'key: "{b}"' not in btext: errs.append(f"block file has no {b}")

if "--order" in sys.argv: print("\n".join(order))
print(f"{len(ITEMS)} items, {len(RECIPES)} recipes, {len(stations) - 1} stations built, final bite {bite}, {len(errs)} errors")
for e in errs: print("ERR", e)
sys.exit(1 if errs else 0)

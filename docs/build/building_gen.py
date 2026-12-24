#!/usr/bin/env python3
"""Writes blocks/building.ron and recipes/building.ron. Run: python3 gen_building.py <repo root>"""
import sys, re
ROOT = sys.argv[1]
OUT_B = ROOT + "/crates/ws-content/content/blocks/building.ron"
OUT_R = ROOT + "/crates/ws-content/content/recipes/building.ron"

blocks, recipes, sections = [], [], []
keys, rkeys = set(), set()
FREE_SAT = {"light", "crystal", "magic"}

def sat(c):
    r, g, b = (c >> 16) & 255, (c >> 8) & 255, c & 255
    mx, mn = max(r, g, b), min(r, g, b)
    return 0 if mx == 0 else (mx - mn) / mx

def look(base, accent, pattern, contrast, top=0):
    return dict(base=base, accent=accent, pattern=pattern, contrast=contrast, top=top)

def sec(title):
    blocks.append(("#", title)); recipes.append(("#", title))

def B(key, name, lore, tags, props, lk, shape=None, tool=None, role=None, forms=None, drops=None, rules=None, sound=None):
    assert key not in keys, key
    assert re.fullmatch(r"[a-z0-9_]+", key) and len(key) <= 48, key
    assert 20 <= len(lore) <= 240, (key, len(lore))
    assert 0 < len(name) <= 48 and '"' not in lore and '"' not in name, key
    assert 1 <= len(tags) <= 8, key
    assert props.get("Hard", 0) > 0, key
    assert all(0 < v <= 100 for v in props.values()), key
    if shape: assert props.get("Opaque", 0) < 90, key
    if props.get("Flammable"): assert props.get("Fuel"), key
    if "built" in tags: assert not props.get("Heat"), key
    if props.get("Fertile", 0) >= 20: assert props.get("Alive"), key + ": turf would take it"
    if not FREE_SAT & set(tags):
        for c in (lk["base"], lk["accent"], lk["top"]): assert sat(c) <= 0.55, (key, hex(c), round(sat(c), 2))
    if not sound:
        sound = "step_wood" if "wood" in tags else "step_grass" if ("cloth" in tags or "plant" in tags) else "step_stone"
    keys.add(key)
    blocks.append(dict(key=key, name=name, lore=lore, tags=tags, props=props, look=lk, shape=shape, tool=tool, role=role, forms=forms, drops=drops, rules=rules, sound=sound))

def thing(s):
    k, key = s.split(":")
    return {"b": 'Exact((kind: Block, key: "%s"))', "i": 'Exact((kind: Item, key: "%s"))', "t": 'Tag("%s")'}[k] % key

def R(out, n, inputs, station="Bench", ticks=20, fuel=0, key=None):
    """inputs: 'b:plank*6 i:cord*2 t:dye*1'. Output is always a block."""
    key = key or out
    assert key not in rkeys, key
    assert out in keys, out
    rkeys.add(key)
    ins = []
    for part in inputs.split():
        th, c = part.split("*"); ins.append("(%s, %s)" % (thing(th), c))
    s = '(key: "%s", inputs: [%s], ' % (key, ", ".join(ins))
    if station != "Hand": s += "station: %s, ticks: %d, " % (station, ticks)
    if fuel: s += "fuel: %d, " % fuel
    s += 'output: ((kind: Block, key: "%s"), %d), known: true),' % (out, n)
    recipes.append(s)

PROP_ORDER = "Solid Hard Mass Fluid Loose Opaque Glow Slick Bouncy Sticky Climbable Brittle Buoyant Porous Heat Cold Flammable Fuel Meltable Freezable Wet Conductive Charged Explosive Corrosive Toxic Alive Growth Spread Fertile Edible Healing Sunfed Thirsty Decay Strength Armor Sharp Stealth Magic Sacred Dread Value Charm Loud Levity".split()

def ron_block(b):
    for p in b["props"]: assert p in PROP_ORDER, (b["key"], p)
    props = ", ".join("%s: %d" % (p, b["props"][p]) for p in PROP_ORDER if p in b["props"])
    l = b["look"]
    lk = "(base: 0x%06X, accent: 0x%06X, " % (l["base"], l["accent"]) + ("top: 0x%06X, " % l["top"] if l["top"] else "") + "pattern: %s, contrast: %d)" % (l["pattern"], l["contrast"])
    s = '(key: "%s", name: "%s", lore: "%s",\n tags: [%s],\n props: {%s},\n ' % (b["key"], b["name"], b["lore"], ", ".join('"%s"' % t for t in b["tags"]), props)
    if b["shape"]: s += "shape: %s, " % b["shape"]
    if b["role"]: s += "role: %s, " % b["role"]
    if b["tool"]: s += "tool: %s, " % b["tool"]
    s += 'sound: "%s", look: %s' % (b["sound"], lk)
    if b["forms"]: s += ",\n forms: [%s]" % ", ".join('(%s, "%s")' % f for f in b["forms"])
    if b["drops"]: s += ",\n drops: [%s]" % ", ".join('(item: (kind: %s, key: "%s"), min: %d, max: %d, chance_pct: %d)' % d for d in b["drops"])
    if b["rules"]: s += ",\n rules: [\n%s\n ]" % "\n".join("  " + r + "," for r in b["rules"])
    return s + "),"

# ════════════════════════════ WOOD ════════════════════════════
sec("wood: one full set per tree. Paleleaf is light and floats, pine is resinous and burns eagerly, willow is pliant, damp and quiet, elder is heavy and slow to catch")
WOODS = {
 "paleleaf": dict(n="Paleleaf", base=0xDCD0B4, acc=0xBDAF91, dark=0xA69D8B, hard=20, mass=20, flam=25, fuel=40, buoy=70, por=25, loud=24, extra={}),
 "pine":     dict(n="Pine", base=0xB3916A, acc=0x8E7050, dark=0x5F4B3F, hard=22, mass=26, flam=34, fuel=55, buoy=55, por=12, loud=26, extra={}),
 "willow":   dict(n="Willow", base=0xA9A27F, acc=0x8A8465, dark=0x625946, hard=18, mass=22, flam=14, fuel=35, buoy=75, por=35, loud=10, extra={"Bouncy": 15}),
 "elder":    dict(n="Elder", base=0x7A5650, acc=0x5C3F3B, dark=0x47302E, hard=30, mass=42, flam=10, fuel=75, buoy=35, por=8, loud=18, extra={"Armor": 12, "Value": 12}),
}
WOOD_LORE = {
 "paleleaf": dict(
  plank="Cream boards that float like corks and show every muddy boot. Wrenfold sweeps a great deal.",
  beam="A squared paleleaf trunk. Light enough for one person to raise and two to argue over.",
  slab="Half a pale board. Scrubbed white for tables, left grey for everything else.",
  stairs="Pale steps. The third one creaks; it is always the third one.",
  fence="White rails that look freshly painted for about a week.",
  door="A light door that swings at a breath. Wind lets itself in and out all day.",
  panel="Bark planed so thin the lamp shows through. A wall for people who trust each other.",
  shingles="Pale wooden scales for a roof. They silver in a year and stay that way for forty."),
 "pine": dict(
  plank="Honey-brown boards with knots like watching eyes. They weep resin on warm days and catch a spark gladly.",
  beam="A pine trunk squared with an axe. Sticky for the first year and straight for all of them.",
  slab="Half a pine board. Smells of the pinehold whenever the sun finds it.",
  stairs="Pine steps. Your boots stick very slightly on the way up, which some call safe.",
  fence="Rough pine rails. Woolbacks scratch on them and go away smelling better.",
  door="A plank door that swells in rain and shrinks in frost, so it fits properly twice a year.",
  panel="Tongue and groove pine. Keeps the wind out and the smell of resin in.",
  shingles="Split pine shakes, tarred with their own resin. Rain runs off them. So, given a chance, does fire."),
 "willow": dict(
  plank="Grey-green boards that never lie quite flat. Damp does not trouble them and neither do footsteps.",
  beam="A willow trunk, squared in theory. It bends under a roof instead of cracking, which sounds worse than it is.",
  slab="Half a willow board, springy underfoot. Fen folk floor their boats with it.",
  stairs="Willow steps that give a little and say nothing. Favoured by anyone coming home late.",
  fence="Woven willow hurdles. Cut one green, push it in wet ground, and it may decide to be a tree again.",
  door="A door of woven withies on a bent frame. It keeps out hens and nothing else.",
  panel="A wicker screen. It hides the washing and lets the gossip through.",
  shingles="Bundled willow laths. A soft grey roof that drips for an hour after the rain has stopped."),
 "elder": dict(
  plank="Wine-dark boards, heavy as a promise. Slow to catch, slow to burn out, and never cheap.",
  beam="Elder heartwood, squared. The sort of beam a house gets built around and named after.",
  slab="Half an elder board. It takes a polish like still water and a scratch like an insult.",
  stairs="Dark, solid steps. Nobody has ever heard an elder stair creak and it would be unsettling if they did.",
  fence="An elder rail fence. Far more fence than a woolback deserves.",
  door="A door that closes like the end of a conversation. Knock hard; it is thick.",
  panel="Coffered elder panelling. Rooms lined with it feel like they are waiting for a verdict.",
  shingles="Dark elder shingles. A roof that will outlive the walls, the builder and the reason."),
}
for w, d in WOODS.items():
    L, n = WOOD_LORE[w], d["n"]
    cube = {"Solid": 100, "Hard": d["hard"], "Mass": d["mass"], "Opaque": 100, "Flammable": d["flam"], "Fuel": d["fuel"], "Buoyant": d["buoy"], "Porous": d["por"], "Loud": d["loud"], **d["extra"]}
    part = lambda **o: {k: v for k, v in {**cube, **o}.items() if v and k != "Opaque"}
    wl = lambda pattern, contrast, **o: look(d["base"], d["acc"], pattern, contrast, **o)
    B(f"{w}_plank", f"{n} planks", L["plank"], ["wood", "built"], cube, wl("Planks", 36), tool="Chop")
    B(f"{w}_beam", f"{n} beam", L["beam"], ["wood", "built"], {**cube, "Hard": min(30, d["hard"] + 4), "Mass": d["mass"] + 12, "Flammable": max(6, d["flam"] - 8), "Fuel": min(100, d["fuel"] + 20), "Porous": max(5, d["por"] - 5), "Armor": d["extra"].get("Armor", 0) + 10},
      look(d["acc"], d["dark"], "Grain", 40, top=d["base"]), tool="Chop")
    B(f"{w}_slab", f"{n} slab", L["slab"], ["wood", "built"], part(Mass=d["mass"] // 2 + 2, Fuel=d["fuel"] * 2 // 3), wl("Planks", 36), shape="Slab", tool="Chop")
    B(f"{w}_stairs", f"{n} stairs", L["stairs"], ["wood", "built"], part(Mass=d["mass"] - 5, Fuel=d["fuel"] - 5), wl("Planks", 36), shape="Stairs", tool="Chop")
    B(f"{w}_fence", f"{n} fence", L["fence"], ["wood", "built"], part(Hard=d["hard"] - 4, Mass=d["mass"] // 2, Flammable=d["flam"] + 3, Fuel=d["fuel"] * 2 // 3, Porous=0, Loud=0), look(d["acc"], d["dark"], "Weave" if w == "willow" else "Planks", 40), shape="Fence", tool="Chop")
    B(f"{w}_door", f"{n} door", L["door"], ["wood", "built"], part(Mass=d["mass"] - 5, Fuel=d["fuel"] - 5, Porous=0, Loud=d["loud"] + 6, **({"Solid": 60} if w == "willow" else {})), look(d["acc"], d["dark"], "Weave" if w == "willow" else "Planks", 46), shape="Door", role="Door", tool="Chop")
    pp = {"paleleaf": ("Grain", 22, {"Opaque": 20, "Brittle": 20}), "pine": ("Planks", 44, {"Opaque": 80}), "willow": ("Weave", 50, {"Opaque": 50, "Stealth": 20}), "elder": ("Tiles", 40, {"Opaque": 80, "Charm": 10})}[w]
    B(f"{w}_panel", f"{n} panel", L["panel"], ["wood", "built"], part(Hard=d["hard"] - 6, Mass=d["mass"] // 3, Flammable=d["flam"] + 8, Fuel=d["fuel"] // 2, Porous=0, Buoyant=0, **pp[2]), wl(pp[0], pp[1]), shape="Pane", tool="Chop")
    B(f"{w}_shingles", f"{n} shingles", L["shingles"], ["wood", "built", "roof"], part(Mass=d["mass"] - 8, Fuel=d["fuel"] - 10, Porous=0, Loud=max(8, d["loud"] - 10), **({"Flammable": d["flam"] + 6} if w == "pine" else {})), look(d["acc"], d["dark"], "Scales", 44), shape="Stairs", tool="Chop")
    R(f"{w}_plank", 4, f"b:{w}_log*1", station="Hand")
    R(f"{w}_beam", 2, f"b:{w}_log*1")
    R(f"{w}_slab", 6, f"b:{w}_plank*3")
    R(f"{w}_stairs", 4, f"b:{w}_plank*6")
    R(f"{w}_fence", 3, f"b:{w}_plank*2 i:stick*4")
    R(f"{w}_door", 2, f"b:{w}_plank*6")
    R(f"{w}_panel", 6, f"b:{w}_plank*2")
    R(f"{w}_shingles", 4, f"b:{w}_plank*3" + (" i:resin*1" if w == "pine" else ""))

# ════════════════════════════ STONE ════════════════════════════
sec("stone: valley stone, deepstone, chalk. Masonry left alone falls to rubble (Rotted); cobble goes mossy first. Moss creeps along damp walls, a few blocks per patch")
def moss_rule(me, plain):
    return ('(on: RandomTick, when: [(c: Near(what: (kinds: 1, need: [(Wet, Ge, 50)]), r: 2, cmp: Ge, n: 1)), (c: Near(what: (kinds: 1, id: "%s"), r: 3, cmp: Lt, n: 6))], '
            'do: [SetBlock(at: RandomNear(r: 1, sel: (kinds: 1, id: "%s")), to: Id("%s")), Fx(fx: "leaves", sound: "step_grass")], chance: 400, cooldown: 200, budget: (cap: 4, regen: 2))' % (me, plain, me))
ST = dict(base=0x8E8A93, acc=0x76727E)
B("cobble", "Cobble", "Round stones bedded in clay. Quicker than cutting them square, and it shows.", ["stone", "built"],
  {"Solid": 100, "Hard": 38, "Mass": 60, "Opaque": 100, "Armor": 25, "Porous": 30, "Loud": 20}, look(0x928E96, 0x6F6B76, "Speckle", 58), tool="Mine", forms=[("Rotted", "mossy_cobble")])
B("mossy_cobble", "Mossy cobble", "Cobble the moss has moved into. Keep it near water and it will invite the neighbours.", ["stone", "built", "moss"],
  {"Solid": 100, "Hard": 36, "Mass": 60, "Opaque": 100, "Armor": 22, "Porous": 40, "Loud": 10}, look(0x8A8C84, 0x71875C, "Moss", 56), tool="Mine", forms=[("Rotted", "rubble")],
  rules=[moss_rule("mossy_cobble", "cobble")])
B("mossy_stonework", "Mossy stonework", "Cut stone gone green at the joints. It makes a new wall look like it has a history.", ["stone", "built", "moss"],
  {"Solid": 100, "Hard": 42, "Mass": 60, "Opaque": 100, "Armor": 36, "Porous": 30, "Loud": 10}, look(0x95939A, 0x71875C, "Bricks", 46), tool="Mine", forms=[("Rotted", "rubble")],
  rules=[moss_rule("mossy_stonework", "stonework")])
B("cracked_stonework", "Cracked stonework", "Stonework that was heated and then regretted it. Fine for a ruin, poor for a vault.", ["stone", "built"],
  {"Solid": 100, "Hard": 34, "Mass": 58, "Opaque": 100, "Brittle": 12, "Armor": 12, "Porous": 30, "Loud": 24}, look(0x97939C, 0x66626E, "Cracks", 60), tool="Mine", forms=[("Rotted", "rubble")])
B("dressed_stone", "Dressed stone", "Sawn flat and rubbed smooth. The joints are so fine that rain cannot find a way in.", ["stone", "built"],
  {"Solid": 100, "Hard": 46, "Mass": 62, "Opaque": 100, "Armor": 45, "Porous": 5, "Loud": 16}, look(0xA29EA8, 0x8E8A95, "Flat", 14), tool="Mine")
B("carved_stone", "Carved stone", "A frieze of knots and running hares. The mason was paid by the day and it shows in the detail.", ["stone", "built"],
  {"Solid": 100, "Hard": 44, "Mass": 60, "Opaque": 100, "Armor": 40, "Porous": 5, "Value": 12, "Charm": 14, "Loud": 16}, look(0x9E9AA4, 0x77737F, "Runes", 44), tool="Mine")
B("stone_tiles", "Stone tiles", "Square flags laid tight. Hard boots ring on them, so nobody sneaks across a tiled hall.", ["stone", "built"],
  {"Solid": 100, "Hard": 44, "Mass": 60, "Opaque": 100, "Armor": 38, "Porous": 5, "Loud": 36}, look(0x9B97A1, 0x807C88, "Tiles", 38), tool="Mine")
B("stone_pillar", "Stone column", "A slim grey column. It holds up porches, roofs and the general idea that this is a serious building.", ["stone", "built"],
  {"Solid": 100, "Hard": 44, "Mass": 40, "Armor": 38, "Loud": 16}, look(0xA29EA8, 0x827E8A, "Strata", 30), shape="Post", tool="Mine")
B("stone_slab", "Stone slab", "Half a course of stonework. Doorsteps, sills, and the lid on anything you want to stay shut.", ["stone", "built"],
  {"Solid": 100, "Hard": 44, "Mass": 32, "Armor": 36, "Porous": 20, "Loud": 16}, look(0x9B97A1, 0x7C7885, "Bricks", 32), shape="Slab", tool="Mine")
B("stone_stairs", "Stone stairs", "Steps that will still be here when the hollows worn in them are ankle deep.", ["stone", "built"],
  {"Solid": 100, "Hard": 44, "Mass": 48, "Armor": 36, "Porous": 20, "Loud": 16}, look(0x9B97A1, 0x7C7885, "Bricks", 32), shape="Stairs", tool="Mine")
B("stone_wall", "Dry stone wall", "No mortar, just stones that have agreed to lean on each other. Tuskers respect it; fences they treat as advice.", ["stone", "built"],
  {"Solid": 100, "Hard": 38, "Mass": 40, "Armor": 30, "Loud": 20}, look(0x928E96, 0x6F6B76, "Speckle", 58), shape="Fence", tool="Mine")
R("cobble", 4, "b:stone*2 b:gravel*2", station="Hand")
R("cobble", 2, "b:rubble*2 b:clay*1", station="Hand", key="cobble_from_rubble")
R("mossy_cobble", 1, "b:cobble*1 b:moss*1", station="Hand")
R("mossy_stonework", 1, "b:stonework*1 b:moss*1", station="Hand")
R("cracked_stonework", 1, "b:stonework*1", station="Kiln", ticks=80, fuel=1)
R("dressed_stone", 4, "b:stonework*4", ticks=40)
R("carved_stone", 2, "b:dressed_stone*2", ticks=60)
R("stone_tiles", 4, "b:stonework*4")
R("stone_pillar", 3, "b:dressed_stone*2")
R("stone_slab", 6, "b:stonework*3")
R("stone_stairs", 4, "b:stonework*6")
R("stone_wall", 4, "b:cobble*3")

B("dressed_deepstone", "Dressed deepstone", "Blue-black slate from the dark, squared and oiled. A wall of it looks like dusk standing up.", ["stone", "built", "deep"],
  {"Solid": 100, "Hard": 56, "Mass": 76, "Opaque": 100, "Armor": 55, "Porous": 5, "Loud": 20}, look(0x5C5D6F, 0x4A4B5E, "Bricks", 26), tool="Mine")
B("carved_deepstone", "Carved deepstone", "Somebody cut eyes into it for decoration. After dark you will wish they had chosen leaves.", ["stone", "built", "deep"],
  {"Solid": 100, "Hard": 54, "Mass": 74, "Opaque": 100, "Armor": 50, "Porous": 5, "Dread": 6, "Value": 16, "Loud": 20}, look(0x575869, 0x3C3D50, "Runes", 46), tool="Mine")
B("deepstone_tiles", "Deepstone tiles", "Dark slate flags. They hide dirt, show dust and keep a cellar cold enough for cheese.", ["stone", "built", "deep"],
  {"Solid": 100, "Hard": 54, "Mass": 74, "Opaque": 100, "Armor": 48, "Porous": 5, "Loud": 36}, look(0x5A5B6C, 0x454659, "Tiles", 36), tool="Mine")
B("deepstone_pillar", "Deepstone column", "A dark column for under a heavy roof. It does not look as if it is trying.", ["stone", "built", "deep"],
  {"Solid": 100, "Hard": 54, "Mass": 50, "Armor": 48, "Loud": 20}, look(0x5C5D6F, 0x44455A, "Strata", 30), shape="Post", tool="Mine")
B("deepstone_slab", "Deepstone slab", "A dark threshold. Guests wipe their boots without being asked.", ["stone", "built", "deep"],
  {"Solid": 100, "Hard": 54, "Mass": 40, "Armor": 46, "Loud": 20}, look(0x5C5D6F, 0x4A4B5E, "Bricks", 26), shape="Slab", tool="Mine")
B("deepstone_stairs", "Deepstone stairs", "Slate steps, the kind that lead down to where the good things or the bad things are kept.", ["stone", "built", "deep"],
  {"Solid": 100, "Hard": 54, "Mass": 58, "Armor": 46, "Loud": 20}, look(0x5C5D6F, 0x4A4B5E, "Bricks", 26), shape="Stairs", tool="Mine")
R("dressed_deepstone", 4, "b:deepstone*4", ticks=40)
R("carved_deepstone", 2, "b:dressed_deepstone*2", ticks=60)
R("deepstone_tiles", 4, "b:dressed_deepstone*4")
R("deepstone_pillar", 3, "b:dressed_deepstone*2")
R("deepstone_slab", 6, "b:dressed_deepstone*3")
R("deepstone_stairs", 4, "b:dressed_deepstone*6")

B("dressed_chalk", "Whitestone", "Chalk cut into blocks and left in the sun to harden. Brightens a street and comes off on your sleeve.", ["stone", "built"],
  {"Solid": 100, "Hard": 30, "Mass": 42, "Opaque": 100, "Brittle": 5, "Armor": 10, "Porous": 20, "Loud": 12}, look(0xE8E2D2, 0xD3CBB8, "Bricks", 22), tool="Mine", forms=[("Rotted", "rubble")])
B("carved_chalk", "Carved whitestone", "Soft enough to carve with a spoon, so it is covered in vines, wrens and one apprentice's initials.", ["stone", "built"],
  {"Solid": 100, "Hard": 28, "Mass": 40, "Opaque": 100, "Brittle": 8, "Armor": 8, "Porous": 20, "Value": 10, "Charm": 16, "Loud": 12}, look(0xEAE4D5, 0xC4BBA6, "Runes", 34), tool="Mine", forms=[("Rotted", "rubble")])
B("chalk_tiles", "Whitestone tiles", "A pale floor that shows exactly who came in, from where, and whether they wiped their feet.", ["stone", "built"],
  {"Solid": 100, "Hard": 30, "Mass": 42, "Opaque": 100, "Brittle": 5, "Armor": 10, "Porous": 10, "Loud": 28}, look(0xE8E2D2, 0xCFC7B4, "Tiles", 30), tool="Mine")
B("chalk_pillar", "Whitestone column", "A white column. Put four in a row and people start calling the place a hall.", ["stone", "built"],
  {"Solid": 100, "Hard": 30, "Mass": 28, "Brittle": 5, "Armor": 8, "Loud": 12}, look(0xEDE7D8, 0xD3CBB8, "Strata", 24), shape="Post", tool="Mine")
B("glasstone_tiles", "Glasstone tiles", "Black glass polished until the ceiling appears in the floor. Slippery in socks; ask anyone.", ["stone", "glass", "built", "deep"],
  {"Solid": 100, "Hard": 70, "Mass": 78, "Opaque": 100, "Slick": 35, "Armor": 50, "Value": 34, "Charm": 10, "Loud": 30}, look(0x3B3540, 0x5E5068, "Tiles", 30), tool="Mine", forms=[("Melted", "emberflow")])
R("dressed_chalk", 4, "b:chalk*4")
R("carved_chalk", 2, "b:dressed_chalk*2", ticks=40)
R("chalk_tiles", 4, "b:dressed_chalk*4")
R("chalk_pillar", 3, "b:dressed_chalk*2")
R("glasstone_tiles", 2, "b:glasstone*2", ticks=60)

# ════════════════════════════ BRICK, CLAY, PLASTER ════════════════════════════
sec("brick, clay and plaster. Mud brick needs no kiln but soaks back into clay beside water; plaster comes in the six dye colours")
B("mud_brick", "Mud brick", "Clay and straw, dried in the sun. A house by lunchtime, provided the river keeps its distance.", ["soil", "built"],
  {"Solid": 100, "Hard": 16, "Mass": 40, "Opaque": 100, "Porous": 50, "Loud": 8}, look(0xB9A283, 0x9F8A6D, "Bricks", 24), tool="Dig", forms=[("Soaked", "clay"), ("Rotted", "clay")])
B("pale_brick", "Pale brick", "Clay fired with chalk in it. The colour of oat porridge, and about as controversial.", ["stone", "built"],
  {"Solid": 100, "Hard": 43, "Mass": 52, "Opaque": 100, "Armor": 28, "Porous": 20, "Loud": 16}, look(0xD8CBB4, 0xBBAD95, "Bricks", 34), tool="Mine", forms=[("Rotted", "rubble")])
B("dark_brick", "Clinker brick", "Left in the kiln too long with too much char. Purple-black, twisted, and harder than the good ones.", ["stone", "built"],
  {"Solid": 100, "Hard": 50, "Mass": 60, "Opaque": 100, "Armor": 40, "Porous": 8, "Loud": 18}, look(0x5F4C50, 0x47383C, "Bricks", 40), tool="Mine", forms=[("Rotted", "rubble")])
B("brick_tiles", "Brick paving", "Bricks laid on edge in a herringbone. The pattern is easy once somebody else has started it.", ["stone", "built"],
  {"Solid": 100, "Hard": 45, "Mass": 55, "Opaque": 100, "Armor": 30, "Porous": 10, "Loud": 28}, look(0xB1725C, 0x94594A, "Tiles", 40), tool="Mine")
B("brick_slab", "Brick slab", "One course of brick. Window sills, garden edges, somewhere to put the jug down.", ["stone", "built"],
  {"Solid": 100, "Hard": 45, "Mass": 30, "Armor": 26, "Porous": 20, "Loud": 16}, look(0xB1725C, 0x94594A, "Bricks", 40), shape="Slab", tool="Mine")
B("brick_stairs", "Brick stairs", "Red steps up to a front door. Scrubbing them is how a street keeps score.", ["stone", "built"],
  {"Solid": 100, "Hard": 45, "Mass": 44, "Armor": 26, "Porous": 20, "Loud": 16}, look(0xB1725C, 0x94594A, "Bricks", 40), shape="Stairs", tool="Mine")
B("clay_rooftile", "Clay roof tiles", "Curved red tiles, each one shaped over the tiler's thigh. Sparks land on them and give up.", ["stone", "built", "roof"],
  {"Solid": 100, "Hard": 32, "Mass": 40, "Brittle": 10, "Armor": 14, "Loud": 30}, look(0xB87B62, 0x96604E, "Scales", 46), shape="Stairs", tool="Mine")
B("clay_ridge", "Clay ridge tiles", "The row of tiles along the top that stops the rest sliding apart. Fenhens queue on it.", ["stone", "built", "roof"],
  {"Solid": 100, "Hard": 32, "Mass": 26, "Brittle": 10, "Armor": 12, "Loud": 30}, look(0xB87B62, 0x96604E, "Scales", 46), shape="Slab", tool="Mine")
R("mud_brick", 4, "b:clay*2 i:fiber*2", station="Hand")
R("pale_brick", 3, "b:clay*2 b:chalk*1", station="Kiln", ticks=160, fuel=1)
R("dark_brick", 2, "b:clay*2 i:char*1", station="Kiln", ticks=240, fuel=1)
R("brick_tiles", 4, "b:brick*4")
R("brick_slab", 6, "b:brick*3")
R("brick_stairs", 4, "b:brick*6")
R("clay_rooftile", 4, "b:clay*3", station="Kiln", ticks=160, fuel=1)
R("clay_ridge", 4, "b:clay*2", station="Kiln", ticks=160, fuel=1)

GLAZE = [("blue", "Fen-blue glazed tile", 0x7F9DB5, 0x62809A, "dye_blue", "Glazed the blue of fen water under a clear sky. Wet feet slide on it, so it is mostly used on walls."),
         ("green", "Moss-green glazed tile", 0x86A27A, 0x69865E, "dye_green", "A deep green glaze that pools darker in the corners. Kitchens tiled in it look cool in high summer."),
         ("white", "Milk-white glazed tile", 0xEDEAE0, 0xCDD3D2, "dye_white", "White glaze, crazed with fine grey lines. Dairies use it because it shows everything.")]
for c, name, base, acc, dye, lore in GLAZE:
    B(f"glazed_tile_{c}", name, lore, ["stone", "built"], {"Solid": 100, "Hard": 40, "Mass": 50, "Opaque": 100, "Slick": 20, "Brittle": 10, "Armor": 20, "Value": 12, "Charm": 12, "Loud": 30}, look(base, acc, "Tiles", 36), tool="Mine")
    R(f"glazed_tile_{c}", 4, f"b:brick*4 b:sand*1 i:{dye}*1", station="Kiln", ticks=160, fuel=1)

PLASTER = [("white", "Lime plaster", 0xEEE9DC, 0xDDD6C6, None, "Chalk, sand and a fistful of hair, trowelled flat. The cleanest a wall will ever be is the day it goes on."),
           ("ochre", "Ochre plaster", 0xDDBE84, 0xC7A76E, "dye_yellow", "Daisy gold stirred into lime. The whole street looks like late afternoon, even at breakfast."),
           ("rose", "Rose plaster", 0xD9A99A, 0xC49283, "dye_red", "Poppy red let down with lime until it blushes. Popular with bakers, for no reason anyone can give."),
           ("sage", "Sage plaster", 0xB4C2A2, 0x9EAD8C, "dye_green", "A soft grey-green wash. It makes a room quieter, or seems to."),
           ("sky", "Sky plaster", 0xAFC3D3, 0x98AEC0, "dye_blue", "Bluebell blue in lime. Fen folk paint the door frames with it and say it keeps the flies confused."),
           ("soot", "Soot plaster", 0x55515A, 0x47434C, "dye_black", "Lime darkened with char. Smiths and chimney corners wear it, since they would end up this colour anyway.")]
for c, name, base, acc, dye, lore in PLASTER:
    B(f"plaster_{c}", name, lore, ["stone", "built", "plaster"], {"Solid": 100, "Hard": 20, "Mass": 35, "Opaque": 100, "Brittle": 5, "Porous": 30, "Loud": 10}, look(base, acc, "Flat", 14), tool="Mine", forms=[("Rotted", "rubble")])
    if dye: R(f"plaster_{c}", 4, f"b:plaster_white*4 i:{dye}*1")
    else: R("plaster_white", 4, "b:chalk*2 b:sand*1 i:fiber*1")
B("daub", "Wattle and daub", "Woven sticks plastered with clay, straw and whatever the woolbacks left. Warm, cheap and best not sniffed.", ["soil", "built"],
  {"Solid": 100, "Hard": 14, "Mass": 30, "Opaque": 100, "Flammable": 6, "Fuel": 20, "Porous": 40, "Loud": 6}, look(0xCDBE9E, 0xB5A483, "Weave", 22), tool="Dig", forms=[("Rotted", "loam")])
B("half_timber", "Half-timbered wall", "A frame of dark beams with pale plaster between. Every house built this way leans, each in its own direction.", ["wood", "built", "plaster"],
  {"Solid": 100, "Hard": 22, "Mass": 32, "Opaque": 100, "Flammable": 10, "Fuel": 30, "Porous": 25, "Loud": 14}, look(0xEAE4D4, 0x5F4B3F, "Tiles", 78), tool="Chop")
R("daub", 4, "b:clay*1 b:thatch*1 i:stick*2", station="Hand")
R("half_timber", 3, "b:plaster_white*2 b:plank*1")

# ════════════════════════════ THATCH AND ROOFS ════════════════════════════
sec("thatch and soft roofs")
TH = {"Solid": 100, "Hard": 8, "Flammable": 60, "Fuel": 14, "Bouncy": 30, "Porous": 40, "Buoyant": 50}
B("thatch_stairs", "Thatch slope", "Thatch laid at a pitch so the rain leaves. Soft to land on, should the thatcher need to find out.", ["plant", "built", "roof"],
  {**TH, "Mass": 8}, look(0xCEB670, 0xB09A59, "Weave", 40), shape="Stairs", tool="Cut")
B("thatch_slab", "Thatch eave", "The overhang that keeps the walls dry and gives wrens somewhere to raise a family.", ["plant", "built", "roof"],
  {**TH, "Mass": 6}, look(0xCEB670, 0xB09A59, "Weave", 40), shape="Slab", tool="Cut")
B("reed_thatch", "Reed thatch", "Fen reed, bundled tight. Greyer than straw, twice as long lived, and far less interested in sparks.", ["plant", "built", "roof"],
  {"Solid": 100, "Hard": 10, "Mass": 14, "Opaque": 100, "Flammable": 30, "Fuel": 14, "Bouncy": 20, "Porous": 20, "Buoyant": 60}, look(0xB3AC86, 0x97906C, "Weave", 42), tool="Cut")
B("sod_roof", "Sod roof", "Turf laid over bark. It will not burn, it keeps the house warm, and in spring the roof needs mowing.", ["soil", "built", "roof"],
  {"Solid": 100, "Hard": 10, "Mass": 45, "Opaque": 100, "Porous": 30, "Alive": 10, "Fertile": 25}, look(0x7D6752, 0x6B8853, "Moss", 40, top=0x7F9B62), tool="Dig", sound="step_grass",
  drops=[("Block", "loam", 1, 1, 100)])
R("thatch_stairs", 4, "b:thatch*6", station="Hand")
R("thatch_slab", 6, "b:thatch*3", station="Hand")
R("reed_thatch", 2, "b:reed*4", station="Hand")
R("sod_roof", 2, "b:loam*1 b:thatch*1 b:tall_grass*1", station="Hand")

# ════════════════════════════ GLASS ════════════════════════════
sec("glass. Stained panes lift a room (Charm); smoked glass shows a view but keeps light out, for a glowcap cellar; saltglass panes carry charge")
B("glass_block", "Clearglass", "A whole block of window. Expensive to make and very easy to walk into.", ["glass", "built"],
  {"Solid": 100, "Hard": 16, "Mass": 30, "Brittle": 45, "Loud": 40}, look(0xCFE3E2, 0xEAF4F2, "Flat", 16), tool="Mine")
B("bullseye_pane", "Bullseye pane", "Thick green glass with a whorl in the middle. Everything outside looks slightly drunk.", ["glass", "built"],
  {"Solid": 100, "Hard": 16, "Mass": 22, "Opaque": 10, "Brittle": 40, "Charm": 10, "Loud": 40}, look(0xB7CDB4, 0x93B195, "Rings", 40), shape="Pane", tool="Mine")
B("leaded_pane", "Leaded pane", "Small diamonds of glass in a wen lattice. A thrown stone only breaks one, which takes the fun out of it.", ["glass", "built", "metal"],
  {"Solid": 100, "Hard": 22, "Mass": 24, "Brittle": 25, "Conductive": 20, "Value": 10, "Loud": 36}, look(0xCFE3E2, 0x8A8892, "Scales", 50), shape="Pane", tool="Mine")
B("smoked_glass", "Smoked glass", "Glass with char cooked into it. You can see the cellar through it but the sun cannot.", ["glass", "built"],
  {"Solid": 100, "Hard": 16, "Mass": 30, "Opaque": 50, "Brittle": 45, "Stealth": 15, "Loud": 40}, look(0x6C6870, 0x57535C, "Flat", 16), tool="Mine")
B("lumen_glass", "Lumen glass", "Lumen dust stirred into the melt. It glows like milk in moonlight and needs no trimming.", ["glass", "light", "built"],
  {"Solid": 100, "Hard": 18, "Mass": 30, "Glow": 40, "Brittle": 40, "Value": 20, "Charm": 16, "Loud": 40}, look(0xD5F2E4, 0xF2FFE9, "Frost", 26), tool="Mine")
B("saltglass_pane", "Saltglass pane", "A thin rose sheet that hums before storms. It carries a charge from one end of the house to the other.", ["glass", "built"],
  {"Solid": 100, "Hard": 20, "Mass": 20, "Brittle": 60, "Conductive": 90, "Value": 12, "Loud": 40}, look(0xE9DCD8, 0xF7EEE9, "Frost", 28), shape="Pane", tool="Mine")
R("glass_block", 2, "b:sand*3", station="Kiln", ticks=200, fuel=1)
R("bullseye_pane", 3, "b:sand*2 b:fern*1", station="Kiln", ticks=160, fuel=1)
R("leaded_pane", 4, "b:clearpane*4 i:wen*1")
R("smoked_glass", 2, "b:glass_block*2 i:char*1", station="Kiln", ticks=160, fuel=1)
R("lumen_glass", 2, "b:glass_block*2 i:lumen_dust*1", station="Kiln", ticks=160, fuel=1)
R("saltglass_pane", 8, "b:saltglass*3")
STAIN = [("red", "Poppy pane", 0xC98A7C, 0xB06F62, "dye_red", "Red glass. At sunset the whole room looks like the inside of a ripe duskberry."),
         ("blue", "Bluebell pane", 0x8FA6C9, 0x7189B0, "dye_blue", "Blue glass. Noon comes through it as early evening, which suits some people."),
         ("gold", "Daisy pane", 0xE2C987, 0xC9AE68, "dye_yellow", "Yellow glass. Even a wet morning arrives through it looking pleased with itself."),
         ("green", "Fern pane", 0x9DBB8E, 0x7FA070, "dye_green", "Green glass. Sitting behind it is like being a fish in a clean pond."),
         ("white", "Milk pane", 0xEFEDE6, 0xDAD7CD, "dye_white", "Clouded white glass. Lets the day in and keeps the neighbours out."),
         ("black", "Ink pane", 0x5A5661, 0x47434E, "dye_black", "Glass the colour of strong tea. Used in borders, and by people who sleep late.")]
for c, name, base, acc, dye, lore in STAIN:
    B(f"stained_pane_{c}", name, lore, ["glass", "built"], {"Solid": 100, "Hard": 14, "Mass": 20, "Opaque": 20 if c == "black" else 8, "Brittle": 55, "Value": 8, "Charm": 18, "Loud": 40}, look(base, acc, "Flat", 20), shape="Pane", tool="Mine")
    R(f"stained_pane_{c}", 4, f"b:clearpane*4 i:{dye}*1", station="Kiln", ticks=120, fuel=1)

# ════════════════════════════ METAL ════════════════════════════
sec("metal. Russet plate greens to verdigris in about a week unless sealed with resin; all of it conducts, so mind the saltglass")
RP = {"Solid": 100, "Hard": 50, "Mass": 65, "Opaque": 100, "Conductive": 80, "Armor": 45, "Value": 20, "Loud": 36}
B("russet_plate", "Russet plate", "Hammered red sheet, riveted at the corners. Bright as a new coin for about a week.", ["metal", "built"],
  {**RP, "Decay": 12}, look(0xB07E64, 0x8E5E48, "Tiles", 34), tool="Mine", forms=[("Rotted", "verdigris_plate")])
B("verdigris_plate", "Verdigris plate", "Russet that has been out in the weather and come back green. Most people prefer it and pretend they planned it.", ["metal", "built"],
  {**RP, "Charm": 10}, look(0x86B5A2, 0x5E9C86, "Tiles", 38), tool="Mine")
B("sealed_russet_plate", "Sealed russet plate", "Russet plate rubbed with warm resin. It stays red out of sheer stickiness.", ["metal", "built"],
  {**RP, "Charm": 8}, look(0xB98466, 0x8E5E48, "Tiles", 30), tool="Mine")
B("russet_grille", "Russet grille", "A lattice of red bars. Lets the air through, keeps the fenhens out, and passes a charge along without complaint.", ["metal", "built"],
  {"Solid": 100, "Hard": 46, "Mass": 30, "Conductive": 80, "Armor": 30, "Value": 10, "Loud": 36}, look(0xB07E64, 0x8E5E48, "Weave", 50), shape="Pane", tool="Mine")
B("chain", "Chain", "Russet links, each closed by hand. Hang a lamp on it, or run it from the saltglass on the roof to something you want woken up.", ["metal", "built"],
  {"Solid": 10, "Hard": 40, "Mass": 20, "Conductive": 85, "Value": 6, "Loud": 30}, look(0x9C7A68, 0x6E5548, "Rings", 50), shape="Hanging", tool="Mine")
B("wen_tile", "Pressed wen", "Pale wen beaten into patterned squares for ceilings. Soft enough to dent with a thumb; keep it well away from emberflow.", ["metal", "built"],
  {"Solid": 100, "Hard": 34, "Mass": 45, "Opaque": 100, "Meltable": 20, "Conductive": 40, "Armor": 14, "Value": 26, "Charm": 12, "Loud": 30}, look(0xCDD0C6, 0xAEB2AA, "Tiles", 34), tool="Mine")
B("gilt_trim", "Bellmetal banding", "Stone with a band of bellmetal let into it. Makes any doorway look like it leads somewhere that charges admission.", ["stone", "metal", "built"],
  {"Solid": 100, "Hard": 46, "Mass": 64, "Opaque": 100, "Conductive": 40, "Armor": 42, "Value": 36, "Charm": 20, "Loud": 18}, look(0x9B97A1, 0xC9AB66, "Strata", 54), tool="Mine")
B("harrow_plate", "Harrow cladding", "Deepstone faced with plum-black harrow. Blasts, burrowjaws and bad ideas all stop at it.", ["metal", "built", "deep"],
  {"Solid": 100, "Hard": 80, "Mass": 95, "Opaque": 100, "Conductive": 60, "Armor": 85, "Value": 50, "Loud": 30}, look(0x4E4C58, 0x6E4D62, "Tiles", 36), tool="Mine")
B("harrow_bars", "Harrow bars", "Bars no tusker has bent yet. Whatever is on the other side can still look at you.", ["metal", "built", "deep"],
  {"Solid": 100, "Hard": 72, "Mass": 50, "Conductive": 60, "Armor": 60, "Value": 30, "Loud": 36}, look(0x4E4C58, 0x33313C, "Strata", 50), shape="Pane", tool="Mine")
R("russet_plate", 4, "i:russet*3", ticks=40)
R("verdigris_plate", 4, "b:russet_plate*4 i:salt_pinch*2", ticks=100)
R("sealed_russet_plate", 4, "b:russet_plate*4 i:resin*1")
R("russet_grille", 6, "i:russet*2", ticks=40)
R("chain", 4, "i:russet*1", ticks=40)
R("wen_tile", 4, "i:wen*2", ticks=40)
R("gilt_trim", 4, "b:stonework*4 i:bellmetal*1", ticks=40)
R("harrow_plate", 2, "i:harrow*1 b:deepstone*2", station="Forge", ticks=300, fuel=2)
R("harrow_bars", 4, "i:harrow*1", station="Forge", ticks=300, fuel=2)

# ════════════════════════════ CLOTH, RUGS, BANNERS ════════════════════════════
sec("cloth, rugs and banners. All of it burns; rugs silence a floor; curtains can be walked through")
DYES = [("red", "dye_red", 0xB8705F, 0x96564A), ("blue", "dye_blue", 0x7389B2, 0x586D94), ("gold", "dye_yellow", 0xD8B86C, 0xB59653),
        ("green", "dye_green", 0x86A071, 0x698356), ("white", "dye_white", 0xF1EDE2, 0xD6D0C0), ("black", "dye_black", 0x44404A, 0x322F38)]
WOOL_LORE = {"red": ("Poppy wool", "Wool dyed poppy red. The woolback it came from would be mortified."),
             "blue": ("Bluebell wool", "Blue wool. A whole bank of flowers went into this bale, and it still smells faintly of spring."),
             "gold": ("Daisy wool", "Yellow wool, soft as a chick. Rooms stacked with it look warmer than they are."),
             "green": ("Fern wool", "Green wool. Lay it on the ground and from the hill it passes for a very tidy meadow."),
             "white": ("Bleached wool", "Wool chalked whiter than any woolback has ever managed to keep itself."),
             "black": ("Char wool", "Black wool. Shows every hair and crumb, but never a stain.")}
for c, dye, base, acc in DYES:
    name, lore = WOOL_LORE[c]
    B(f"wool_{c}", name, lore, ["cloth", "built"], {"Solid": 100, "Hard": 6, "Mass": 8, "Opaque": 100, "Flammable": 35, "Fuel": 20, "Bouncy": 25, "Porous": 40, "Buoyant": 40}, look(base, acc, "Fur", 30), tool="Cut")
    R(f"wool_{c}", 4, f"b:wool*4 i:{dye}*1", station="Hand")
B("curtain", "Curtain", "Cloth on a pole. You can walk straight through it, and so can the draught.", ["cloth", "built"],
  {"Solid": 20, "Hard": 4, "Mass": 4, "Opaque": 80, "Flammable": 55, "Fuel": 8, "Stealth": 40}, look(0xDDD5C2, 0xB3A98F, "Strata", 36), shape="Pane", tool="Cut")
B("tapestry", "Tapestry", "A winter of somebody's evenings: the valley, the bell tower and a woolback with five legs nobody had the heart to unpick.", ["cloth", "built"],
  {"Solid": 100, "Hard": 6, "Mass": 6, "Opaque": 80, "Flammable": 50, "Fuel": 10, "Value": 34, "Charm": 36}, look(0xA8705F, 0x586D94, "Weave", 60), shape="Pane", tool="Cut")
R("curtain", 2, "i:cloth*2 i:stick*1", station="Loom", ticks=60)
R("tapestry", 1, "i:dyed_cloth*3 i:cord*1 i:stick*1", station="Loom", ticks=120)

RUG = {"Solid": 100, "Hard": 4, "Mass": 3, "Flammable": 40, "Fuel": 6}
B("reed_mat", "Reed mat", "Plaited reed for an earth floor. Shake it out of the door once a week and it will forgive most things.", ["plant", "built", "rug"],
  {**RUG, "Flammable": 30, "Buoyant": 60}, look(0xBDB489, 0x9D946C, "Weave", 46), shape="Carpet", tool="Cut")
B("wool_rug", "Wool rug", "Thick undyed wool. Bare feet find it without being told where it is.", ["cloth", "built", "rug"],
  {**RUG, "Charm": 8}, look(0xE5DECB, 0xCFC7B1, "Weave", 30), shape="Carpet", tool="Cut")
B("hide_rug", "Hide rug", "A tusker hide, flat at last. Grazers will not cross it, which keeps the woolbacks out of the kitchen.", ["cloth", "built", "rug"],
  {**RUG, "Flammable": 25, "Dread": 16, "Charm": 6}, look(0x8A6E58, 0x6A5242, "Fur", 44), shape="Carpet", tool="Cut")
R("reed_mat", 2, "b:reed*3", station="Hand")
R("wool_rug", 3, "b:wool*2", station="Loom", ticks=60)
R("hide_rug", 1, "i:hide*2", station="Hand")
RUG_LORE = {"red": ("Poppy rug", "A red rug with a border of little bells. It makes a plain room look like it is expecting company."),
            "blue": ("Bluebell rug", "A blue rug, woven in waves. Children play boats on it and nobody stops them."),
            "gold": ("Daisy rug", "A yellow rug the size of a patch of sun, for rooms that do not get one."),
            "green": ("Fern rug", "A green rug with a fern pattern. The cat is under the impression that it is outside.")}
for c, dye, base, acc in DYES[:4]:
    name, lore = RUG_LORE[c]
    B(f"rug_{c}", name, lore, ["cloth", "built", "rug"], {**RUG, "Value": 10, "Charm": 16}, look(base, acc, "Tiles" if c in ("red", "green") else "Ripples", 44), shape="Carpet", tool="Cut")
    R(f"rug_{c}", 3, f"b:wool_rug*3 i:{dye}*1", station="Loom", ticks=60)

BAN = {"Solid": 10, "Hard": 4, "Mass": 2, "Flammable": 55, "Fuel": 6}
BANNER = {"red": ("Market banner", {"Charm": 26}, "Red for market day. When it goes up, prices do too."),
          "blue": ("Shrine banner", {"Sacred": 12, "Charm": 14}, "Blue for the shrine. What it is a banner to depends on the same people as the shrine."),
          "gold": ("Harvest banner", {"Value": 16, "Charm": 24}, "Gold for a good harvest. It has been hung in poor years too, as a hint."),
          "green": ("Wayfarer's banner", {"Charm": 20}, "Green means travellers may sleep here. It does not promise that the bed is good."),
          "white": ("Truce banner", {"Sacred": 16, "Charm": 8}, "White, for a quarrel that is over or a grief that is not. Nobody asks which."),
          "black": ("Warning banner", {"Dread": 22}, "Black means keep out: sickness, thin ice or a bogmaw. Animals seem to read it better than people do.")}
for c, dye, base, acc in DYES:
    name, extra, lore = BANNER[c]
    B(f"banner_{c}", name, lore, ["cloth", "built", "banner"], {**BAN, **extra}, look(base, acc, "Strata", 40), shape="Hanging", tool="Cut")
    R(f"banner_{c}", 2, f"i:cloth*2 i:stick*1 i:{dye}*1", station="Loom", ticks=60)
B("bunting", "Bunting", "Scraps of every colour on a cord. Put it up for one feast and it stays up until the next, slightly faded.", ["cloth", "built", "banner"],
  {**BAN, "Charm": 32}, look(0xD8B86C, 0xB8705F, "Dots", 70), shape="Hanging", tool="Cut")
R("bunting", 4, "i:dyed_cloth*1 i:cord*2", station="Hand")

# ════════════════════════════ LAMPS ════════════════════════════
sec("lamps. No Heat on any of them. Moods: candle 9, sconce 12, chandelier 15, glowcap 6, moth lamp 8 (draws the curious), gloam lamp 3 (frightens), storm lamp only when charged")
LAMP = ["light", "built"]
B("candle", "Candle", "Hum-bee wax around a twist of cord. Enough light to read by and to be talked into things by.", LAMP,
  {"Hard": 1, "Glow": 60, "Meltable": 30, "Buoyant": 50, "Charm": 12}, look(0xEADFB8, 0xFFD08A, "Flat", 40), shape="Torch", role="Lamp", sound="step_wood")
B("sconce", "Lumen sconce", "A pinch of lumen in a russet cup on the wall. No smoke, no drips, no excuse for the state of the hallway.", LAMP + ["metal"],
  {"Hard": 12, "Mass": 6, "Glow": 80, "Conductive": 30, "Value": 12}, look(0x9C6E58, 0xDFFFF0, "Flat", 60), shape="Torch", role="Lamp", tool="Mine")
B("chandelier", "Chandelier", "A wheel of bellmetal and a dozen candles. It lights the whole hall and makes everyone under it stand up straighter.", LAMP + ["metal"],
  {"Solid": 20, "Hard": 30, "Mass": 40, "Glow": 100, "Conductive": 50, "Value": 44, "Charm": 26}, look(0xC9AB66, 0xFFE2A8, "Rings", 56), shape="Hanging", role="Lamp", tool="Mine")
B("glowcap_jar", "Glowcap jar", "Two glowcaps under glass. A small blue light that needs nothing and asks only that you do not shake it.", LAMP + ["fungus"],
  {"Hard": 6, "Mass": 6, "Glow": 40, "Brittle": 40, "Buoyant": 60, "Charm": 22}, look(0xCFE3E2, 0x7FD0FF, "Dots", 60), shape="Torch", role="Lamp")
B("paper_lantern", "Cloth lantern", "Lumen dust in a globe of thin cloth on a withy frame. It sways and glows and is one spark away from being neither.", LAMP + ["cloth"],
  {"Solid": 10, "Hard": 3, "Mass": 2, "Glow": 67, "Flammable": 60, "Fuel": 5, "Charm": 26}, look(0xF2DDB6, 0xFFE9BD, "Strata", 30), shape="Hanging", role="Lamp", tool="Cut")
B("moth_lamp", "Moth lamp", "Lumen sweetened with honeycomb. Lanternmoths come from across the valley for it, and so does anything else that is nosy.", LAMP,
  {"Solid": 10, "Hard": 10, "Mass": 8, "Glow": 54, "Brittle": 30, "Value": 20, "Charm": 60}, look(0xE8D9A6, 0xF6FFC9, "Dots", 50), shape="Hanging", role="Lamp")
B("gloam_lamp", "Gloam lamp", "Gloam dust behind glass. It gives a violet light that makes the rest of the room darker. Grazers will not come near it.", LAMP + ["magic"],
  {"Solid": 10, "Hard": 14, "Mass": 10, "Glow": 20, "Brittle": 30, "Stealth": 30, "Magic": 20, "Dread": 40, "Value": 24}, look(0x2A2233, 0x8A5FD0, "Swirl", 60), shape="Hanging", role="Lamp")
B("keening_lamp", "Keening lamp", "A sliver of keening in bellmetal. It sings one note under its light, and sway comes back quicker to anyone resting near it.", LAMP + ["magic", "metal"],
  {"Solid": 20, "Hard": 40, "Mass": 30, "Glow": 67, "Conductive": 40, "Magic": 45, "Value": 72, "Charm": 20, "Loud": 20}, look(0x3A3850, 0xA99CFF, "Facets", 60), shape="Hanging", role="Lamp", tool="Mine", sound="hum")
B("lamp_post", "Lamp post", "A lantern on a pole, so that the road home can be seen from the far end of it.", LAMP + ["metal"],
  {"Solid": 100, "Hard": 40, "Mass": 50, "Glow": 100, "Conductive": 40, "Armor": 20, "Value": 34, "Charm": 12}, look(0x4E4C58, 0xF2FFE9, "Strata", 50), shape="Post", role="Lamp", tool="Mine")
B("brazier", "Brazier", "A stone bowl of glowing char. Wolves sit just outside its light and wait to see whether you have more char.", LAMP + ["stone"],
  {"Solid": 100, "Hard": 30, "Mass": 50, "Glow": 87, "Dread": 20, "Charm": 10, "Loud": 10}, look(0x837F88, 0xF09A4E, "Speckle", 60), shape="Lump", role="Lamp", tool="Mine", sound="fire")
B("gourd_lantern", "Gourd lantern", "A bellgourd with a face cut in it and a candle inside. Fenhens hate it. It grins for a couple of weeks and then sags.", LAMP + ["plant", "scarecrow"],
  {"Solid": 100, "Hard": 6, "Mass": 10, "Glow": 70, "Flammable": 10, "Fuel": 10, "Decay": 5, "Dread": 16, "Charm": 10}, look(0xD9A066, 0xFFD08A, "Dots", 50), shape="Lump", role="Lamp", tool="Cut")
STORM = {"Solid": 100, "Hard": 30, "Mass": 30, "Brittle": 30, "Conductive": 70, "Value": 30, "Loud": 30}
B("storm_lamp", "Storm lamp", "Saltglass in a russet cage, dark until a charge reaches it. Chain one to the saltglass on your roof and wait for weather.", ["glass", "metal", "built"],
  STORM, look(0xD9CECB, 0x9C6E58, "Frost", 40), shape="Lump", role="Lamp", tool="Mine",
  rules=['(on: FlagSet(Charged), do: [SetBlock(at: Here, to: Id("storm_lamp_lit")), Fx(fx: "spark", sound: "hum")], budget: (cap: 8, regen: 8))'])
B("storm_lamp_lit", "Storm lamp, lit", "A storm lamp with a stroke of lightning caught in it. It stays white-bright for a few minutes after the charge has gone.", ["glass", "metal", "light", "built"],
  {**STORM, "Glow": 100, "Charm": 16}, look(0xF4ECEA, 0xFFFFFF, "Frost", 50), shape="Lump", role="Lamp", tool="Mine", drops=[("Block", "storm_lamp", 1, 1, 100)],
  rules=['(on: RandomTick, when: [(not: true, c: Flag(who: Me, flag: Charged))], do: [SetBlock(at: Here, to: Id("storm_lamp")), Fx(fx: "fizzle", sound: "click")], chance: 2500, budget: (cap: 8, regen: 8))'])
SHUT = {"Solid": 20, "Hard": 20, "Mass": 22, "Conductive": 30, "Value": 32}
B("shuttered_lantern", "Shuttered lantern", "A lantern with a little russet door. Open, it lights the room. Use it to close the shutter.", LAMP + ["metal"],
  {**SHUT, "Glow": 100, "Charm": 10}, look(0x6E5548, 0xF2FFE9, "Flat", 60), shape="Hanging", role="Lamp", tool="Mine",
  rules=['(on: Used, do: [SetBlock(at: Here, to: Id("shuttered_lantern_dark")), Fx(fx: "fizzle", sound: "close")], cooldown: 10, budget: (cap: 8, regen: 30))'])
B("shuttered_lantern_dark", "Shuttered lantern, closed", "The lumen is still burning in there. For sleeping, for hiding, and for bedrooms that face a gloamer's road.", ["metal", "built"],
  {**SHUT, "Stealth": 10}, look(0x6E5548, 0x4E4C58, "Flat", 40), shape="Hanging", role="Lamp", tool="Mine", drops=[("Block", "shuttered_lantern", 1, 1, 100)],
  rules=['(on: Used, do: [SetBlock(at: Here, to: Id("shuttered_lantern")), Fx(fx: "glow_motes", sound: "open")], cooldown: 10, budget: (cap: 8, regen: 30))'])
R("candle", 3, "i:honeycomb*1 i:cord*1", station="Hand")
R("sconce", 2, "i:russet*1 i:lumen_dust*1")
R("chandelier", 1, "i:bellmetal*2 b:candle*4 b:chain*1", ticks=40)
R("glowcap_jar", 1, "b:clearpane*2 b:glowcap*2", station="Hand")
R("paper_lantern", 2, "i:cloth*1 i:stick*2 i:lumen_dust*1", station="Hand")
R("moth_lamp", 1, "b:clearpane*2 i:lumen_dust*2 i:honeycomb*1")
R("gloam_lamp", 1, "b:clearpane*2 i:gloam_dust*2 i:russet*1")
R("keening_lamp", 1, "i:keening*1 b:clearpane*2 i:bellmetal*1", ticks=40)
R("lamp_post", 1, "b:lantern*1 i:bellmetal*1 b:stone*1")
R("brazier", 1, "b:stone*3 i:russet*1 i:char*2")
R("gourd_lantern", 1, "i:gourd*1 b:candle*1", station="Hand")
R("storm_lamp", 1, "b:saltglass*1 i:russet*2 b:clearpane*2")
R("shuttered_lantern", 1, "b:lantern*1 i:russet*1")

# ════════════════════════════ FURNITURE ════════════════════════════
sec("furniture. Shelves, pots, barrels and the strongbox hold things (Crate); beds set your waking place; the clock strikes the four turns of the day")
WF = ["wood", "built", "furniture"]
B("table", "Trestle table", "Boards on two trestles. Everything important in Wrenfold has been decided at one, usually over the last of the bread.", WF,
  {"Solid": 100, "Hard": 20, "Mass": 20, "Flammable": 22, "Fuel": 40, "Buoyant": 55, "Loud": 20}, look(0xA88E69, 0x7D6648, "Planks", 40, top=0xC3A880), shape="Slab", tool="Chop")
B("chair", "Chair", "Four legs, a back and a slight wobble. The wobble is traditional.", WF,
  {"Solid": 100, "Hard": 18, "Mass": 12, "Flammable": 26, "Fuel": 30, "Buoyant": 55, "Loud": 20}, look(0xB89B72, 0x8F7653, "Planks", 40), shape="Stairs", tool="Chop")
B("high_seat", "High seat", "Elder wood, bellmetal studs and a red cushion. It has firm opinions about who ought to be sitting in it.", WF,
  {"Solid": 100, "Hard": 30, "Mass": 40, "Flammable": 10, "Fuel": 50, "Value": 46, "Charm": 26}, look(0x7A5650, 0xC9AB66, "Tiles", 50, top=0xB8705F), shape="Stairs", tool="Chop")
B("cushion", "Cushion", "A sack of wool with ambitions. Break a fall on it, or a long evening.", ["cloth", "built", "furniture"],
  {"Solid": 100, "Hard": 4, "Mass": 4, "Flammable": 40, "Fuel": 10, "Bouncy": 60, "Buoyant": 40, "Charm": 10}, look(0xB8705F, 0xD8B86C, "Weave", 40), shape="Lump", tool="Cut")
B("shelf", "Shelf", "A board on two pegs. Things put on it are never lost, only higher up than you remember.", WF,
  {"Solid": 100, "Hard": 18, "Mass": 10, "Flammable": 25, "Fuel": 25, "Loud": 16}, look(0xB89B72, 0x8F7653, "Planks", 40), shape="Slab", role="Crate", tool="Chop")
B("bookshelf", "Bookshelf", "Mostly almanacs, recipes and one history that changes when nobody is reading it. Room behind the books for other things.", WF,
  {"Solid": 100, "Hard": 20, "Mass": 30, "Opaque": 100, "Flammable": 35, "Fuel": 55, "Value": 20, "Charm": 16, "Loud": 16}, look(0x8F7653, 0xC9B79A, "Strata", 60, top=0xB89B72), role="Crate", tool="Chop")
B("bed", "Bed", "A frame, a wool mattress and a blanket. After a month of bedrolls it feels like a law being repealed.", ["wood", "cloth", "built", "furniture"],
  {"Solid": 100, "Hard": 14, "Mass": 25, "Flammable": 35, "Fuel": 30, "Bouncy": 40, "Healing": 10, "Charm": 16}, look(0xB89B72, 0xE6DCC8, "Weave", 40, top=0xD9A99A), shape="Slab", role="Bed", tool="Chop")
B("hammock", "Hammock", "Cloth slung between two anythings. Getting in is a skill and getting out is a decision.", ["cloth", "built", "furniture"],
  {"Solid": 100, "Hard": 5, "Mass": 4, "Flammable": 50, "Fuel": 8, "Bouncy": 50, "Charm": 10}, look(0xDDD5C2, 0x86A071, "Strata", 44), shape="Slab", role="Bed", tool="Cut")
B("clay_pot", "Clay pot", "A fat pot with a lid. Holds grain, coins or salt, and keeps the longears out of all three.", ["stone", "built", "furniture"],
  {"Solid": 100, "Hard": 14, "Mass": 20, "Value": 6, "Loud": 20}, look(0xB1725C, 0x94594A, "Strata", 36), shape="Lump", role="Crate", tool="Mine")
B("urn", "Painted urn", "Tall, glazed and painted with running branchdeer. Entirely for show; one clumsy elbow and it is a mosaic.", ["stone", "built", "furniture"],
  {"Solid": 100, "Hard": 12, "Mass": 16, "Brittle": 50, "Value": 30, "Charm": 24, "Loud": 30}, look(0xD8CBB4, 0x62809A, "Rings", 54), shape="Lump", tool="Mine")
B("barrel", "Barrel", "Staves, hoops and a bung. It holds a good deal, and if the river takes it, it floats.", WF,
  {"Solid": 100, "Hard": 22, "Mass": 30, "Opaque": 100, "Flammable": 20, "Fuel": 45, "Buoyant": 80, "Loud": 24}, look(0xA88E69, 0x6E5548, "Strata", 50, top=0xB89B72), role="Crate", tool="Chop")
B("strongbox", "Strongbox", "Harrow plate, three hasps and a lid that takes two hands. What goes in it stays in it through fire, blast and burrowjaw.", ["metal", "built", "furniture", "deep"],
  {"Solid": 100, "Hard": 70, "Mass": 90, "Opaque": 100, "Conductive": 50, "Armor": 80, "Value": 50, "Loud": 30}, look(0x4E4C58, 0xC9AB66, "Tiles", 44), role="Crate", tool="Mine")
B("mirror", "Wen mirror", "Glass backed with polished wen. It shows you exactly as you are, and people hang it up all the same.", ["glass", "metal", "built", "furniture"],
  {"Solid": 100, "Hard": 14, "Mass": 20, "Opaque": 80, "Brittle": 60, "Conductive": 30, "Value": 30, "Charm": 30, "Loud": 40}, look(0xD5DCDD, 0xF3F7F6, "Flat", 20), shape="Pane", tool="Mine")
B("clock", "Long clock", "A falling weight, a great many wheels and a bell. It strikes at dawn, noon, dusk and midnight, so the cellar knows too.", ["wood", "metal", "built", "furniture"],
  {"Solid": 100, "Hard": 22, "Mass": 40, "Flammable": 15, "Fuel": 40, "Conductive": 20, "Value": 48, "Charm": 20, "Loud": 40}, look(0x7A5650, 0xC9AB66, "Rings", 50), shape="Post", tool="Chop",
  rules=['(on: DayPhase(%s), do: [Fx(fx: "ripple", sound: "bell")])' % p for p in ("Dawn", "Noon", "Dusk", "Midnight")])
B("sundial", "Sundial", "A stone, a bellmetal fin and a shadow. Correct every clear day and entirely unbothered about the others.", ["stone", "metal", "built", "garden"],
  {"Solid": 100, "Hard": 40, "Mass": 50, "Conductive": 20, "Value": 20, "Charm": 14}, look(0xA29EA8, 0xC9AB66, "Rings", 44), shape="Lump", tool="Mine",
  rules=['(on: DayPhase(Noon), when: [(c: Light(cmp: Ge, v: 12))], do: [Fx(fx: "glow_motes", sound: "click")])'])
R("table", 2, "b:plank*3 i:stick*4")
R("chair", 2, "b:plank*2 i:stick*4")
R("high_seat", 1, "b:elder_plank*4 i:bellmetal*1 i:dyed_cloth*1", ticks=40)
R("cushion", 2, "i:cloth*2 i:wool_tuft*4", station="Loom", ticks=60)
R("shelf", 4, "b:plank*2 i:stick*2")
R("bookshelf", 1, "b:plank*6 i:hide*1 i:dye_black*1", ticks=40)
R("bed", 1, "b:plank*4 b:wool*2 i:cloth*1", ticks=40)
R("hammock", 1, "i:cloth*3 i:cord*2", station="Loom", ticks=60)
R("clay_pot", 2, "b:clay*3", station="Kiln", ticks=160, fuel=1)
R("urn", 1, "b:clay*2 b:sand*1 i:dye_blue*1", station="Kiln", ticks=200, fuel=1)
R("barrel", 1, "b:plank*6 i:russet*1")
R("strongbox", 1, "b:harrow_plate*4 i:bellmetal*1", ticks=40)
R("mirror", 2, "b:clearpane*2 i:wen*1")
R("clock", 1, "b:elder_plank*4 i:bellmetal*3 i:cord*1 b:clearpane*1", ticks=40)
R("sundial", 1, "b:dressed_stone*1 i:bellmetal*1")

# ════════════════════════════ MARKET ════════════════════════════
sec("market")
B("market_counter", "Market counter", "Planks under a stone top, with room below for stock. The stone is there so the coins ring true.", ["wood", "stone", "built", "market"],
  {"Solid": 100, "Hard": 24, "Mass": 40, "Opaque": 100, "Flammable": 15, "Fuel": 40, "Loud": 20}, look(0xA88E69, 0x7D6648, "Planks", 40, top=0xA29EA8), role="Crate", tool="Chop")
AWN = {"Solid": 100, "Hard": 5, "Mass": 4, "Flammable": 50, "Fuel": 8, "Bouncy": 70}
B("awning", "Awning", "Waxed cloth stretched on a frame. It keeps the sun off the cheese and throws back anyone who falls on it.", ["cloth", "built", "market"],
  AWN, look(0xE0D8C4, 0xC4BBA4, "Weave", 30), shape="Slab", tool="Cut")
B("striped_awning", "Striped awning", "Red and cream stripes. A stall with one of these may charge a little more, and does.", ["cloth", "built", "market"],
  {**AWN, "Charm": 20}, look(0xE0D8C4, 0xB8705F, "Strata", 80), shape="Slab", tool="Cut")
B("basket", "Basket", "Split willow, woven while damp. Holds as much as you can carry and creaks when you try.", ["plant", "built", "market"],
  {"Solid": 100, "Hard": 6, "Mass": 6, "Flammable": 45, "Fuel": 12, "Buoyant": 70}, look(0xB9A57A, 0x8F7D58, "Weave", 54), shape="Lump", role="Crate", tool="Cut")
B("grain_sack", "Grain sack", "A sack of hullgrain, stitched shut. Take away what it is stacked on and it will come down and find you.", ["cloth", "built", "market"],
  {"Solid": 100, "Hard": 6, "Mass": 40, "Loose": 50, "Flammable": 30, "Fuel": 25, "Bouncy": 20, "Edible": 20}, look(0xCBBE9E, 0xA99B7A, "Weave", 40), shape="Lump", tool="Cut")
B("scales", "Merchant's scales", "Two bellmetal pans on a beam. They are honest, which is why the seller keeps a thumb close by.", ["metal", "built", "market"],
  {"Solid": 100, "Hard": 30, "Mass": 25, "Conductive": 60, "Value": 40, "Charm": 16, "Loud": 30}, look(0xC9AB66, 0x9C8250, "Rings", 46), shape="Post", tool="Mine")
R("market_counter", 2, "b:plank*4 b:stonework*1")
R("awning", 4, "i:cloth*2 i:stick*2 i:resin*1", station="Loom", ticks=60)
R("striped_awning", 4, "b:awning*4 i:dye_red*1", station="Loom", ticks=60)
R("basket", 2, "b:willow_plank*1 i:cord*1", station="Hand")
R("basket", 1, "b:reed*4", station="Hand", key="basket_from_reed")
R("grain_sack", 1, "i:cloth*1 i:hullgrain*6", station="Hand")
R("scales", 1, "i:bellmetal*2 i:cord*1 i:stick*1")

# ════════════════════════════ GARDEN ════════════════════════════
sec("garden. The well waters soil within four paces, planters and the compost heap speed what grows beside them, hay and the bird table draw animals in")
B("hedge", "Clipped hedge", "Leaves that have been told where to stop. It needs no trunk nearby, only somebody with shears and opinions.", ["plant", "built", "garden"],
  {"Solid": 100, "Hard": 8, "Mass": 10, "Opaque": 60, "Flammable": 30, "Fuel": 10, "Alive": 20, "Sharp": 4, "Stealth": 20, "Loud": 20}, look(0x6F8F62, 0x55744C, "Leaves", 44), tool="Cut")
B("trellis", "Trellis", "A lattice of laths for things that climb. This includes bellgourds, roses and children.", ["wood", "built", "garden"],
  {"Solid": 100, "Hard": 10, "Mass": 6, "Opaque": 10, "Climbable": 50, "Flammable": 35, "Fuel": 15}, look(0xB89B72, 0x8F7653, "Weave", 60), shape="Pane", tool="Chop")
B("garden_gate", "Garden gate", "A lattice gate on a loop of cord. It stops woolbacks, slows longears and squeaks to tell you who is coming.", ["wood", "built", "garden"],
  {"Solid": 100, "Hard": 16, "Mass": 10, "Flammable": 28, "Fuel": 25, "Loud": 40}, look(0xB89B72, 0x8F7653, "Weave", 54), shape="Door", role="Door", tool="Chop")
B("planter", "Planter", "A box of sifted loam and old compost. Whatever is planted beside it grows as if it had somewhere to be.", ["soil", "wood", "built", "garden"],
  {"Solid": 100, "Hard": 14, "Mass": 35, "Opaque": 100, "Porous": 30, "Flammable": 10, "Fuel": 20, "Alive": 4, "Fertile": 60}, look(0xA88E69, 0x7D6648, "Planks", 40, top=0x6A5442), tool="Dig", sound="step_soil")
B("flower_box", "Flower box", "A sill's worth of daisies, poppies and bluebells. Hum-bees treat the whole street as one long table.", ["wood", "flower", "built", "garden"],
  {"Solid": 100, "Hard": 10, "Mass": 12, "Flammable": 25, "Fuel": 15, "Alive": 10, "Charm": 30}, look(0xA88E69, 0x86A071, "Dots", 60, top=0xC98A7C), shape="Slab", tool="Chop")
B("compost_heap", "Compost heap", "Peelings, leaves and patience, penned in by four boards. It steams on cold mornings and everything near it thrives.", ["soil", "built", "garden"],
  {"Solid": 100, "Hard": 8, "Mass": 30, "Opaque": 100, "Porous": 30, "Alive": 6, "Fertile": 80, "Stealth": 10}, look(0x5A4A3C, 0x7D6648, "Speckle", 50, top=0x4E4037), tool="Dig", sound="step_soil")
B("hay_bale", "Hay bale", "Summer, tied up with cord. Grazers follow it anywhere and it is soft enough to jump onto from the loft.", ["plant", "built", "garden"],
  {"Solid": 100, "Hard": 6, "Mass": 14, "Opaque": 100, "Flammable": 65, "Fuel": 20, "Bouncy": 60, "Buoyant": 50, "Edible": 30, "Charm": 20}, look(0xD6C078, 0xB8A25E, "Strata", 44), tool="Cut")
B("well", "Well", "A ring of stonework over cold water. Soil within four paces never dries, and the bucket you sank to make it is still down there.", ["stone", "built", "garden"],
  {"Solid": 100, "Hard": 44, "Mass": 70, "Opaque": 100, "Wet": 100, "Armor": 40, "Charm": 16, "Loud": 16}, look(0x9B97A1, 0x7C7885, "Bricks", 36, top=0x4F8F9B), tool="Mine")
B("birdbath", "Birdbath", "A stone dish on a stem. Wrens wash in it, lanternmoths drink at it, and the cat watches both.", ["stone", "built", "garden"],
  {"Solid": 100, "Hard": 40, "Mass": 40, "Charm": 44, "Loud": 10}, look(0xA29EA8, 0x80B7BE, "Ripples", 40), shape="Post", tool="Mine")
B("bird_table", "Bird table", "A tray of hullgrain on a post. Half the valley's small and curious things will come and look at it, then at you.", ["wood", "built", "garden"],
  {"Solid": 100, "Hard": 12, "Mass": 10, "Flammable": 25, "Fuel": 20, "Edible": 10, "Charm": 56}, look(0xB89B72, 0xD6C078, "Dots", 50), shape="Post", tool="Chop")
B("stepping_stones", "Stepping stones", "Flat stones set in the grass. They keep your feet dry and make no sound, which is why the path to the pantry has them.", ["stone", "built", "garden"],
  {"Solid": 100, "Hard": 30, "Mass": 20, "Armor": 10}, look(0x9B97A1, 0x7C7885, "Speckle", 50), shape="Carpet", tool="Mine")
B("statue", "Garden figure", "A stone somebody, worn smooth. Each household says it is a different ancestor and leaves it a daisy just in case.", ["stone", "built", "garden"],
  {"Solid": 100, "Hard": 44, "Mass": 60, "Armor": 30, "Sacred": 14, "Value": 24, "Charm": 26}, look(0xA39E98, 0x7A746E, "Moss", 36), shape="Post", tool="Mine")
B("wind_chime", "Wind chime", "Bone and bellmetal on cords. It mutters when weather is coming and shrieks when something brushes past it in the dark.", ["metal", "built", "garden"],
  {"Solid": 10, "Hard": 6, "Mass": 4, "Conductive": 30, "Charm": 16, "Loud": 60}, look(0xD9D2BD, 0xC9AB66, "Strata", 50), shape="Hanging", tool="Cut", sound="shiver",
  rules=['(on: Weather(Rain), do: [Fx(fx: "ripple", sound: "shiver")])', '(on: Weather(Storm), do: [Fx(fx: "ripple", sound: "shiver")])',
         '(on: Touched(by: (kinds: 14)), do: [Fx(fx: "ripple", sound: "shiver"), Emit(signal: "chime", r: 10)], cooldown: 100, budget: (cap: 8, regen: 8))'])
B("weathervane", "Weathervane", "A bellmetal wren on a spike. It turns to face the weather and squeals when the weather turns, so oil it or learn to like it.", ["metal", "built", "garden"],
  {"Solid": 100, "Hard": 36, "Mass": 20, "Conductive": 70, "Value": 26, "Charm": 12, "Loud": 30}, look(0x6E6A73, 0xC9AB66, "Strata", 56), shape="Post", tool="Mine",
  rules=['(on: Weather(%s), do: [Fx(fx: "dust", sound: "squeak")])' % k for k in ("Rain", "Storm", "Clear", "Snow")])
R("hedge", 2, "t:leaf*4 i:stick*2", station="Hand")
R("hedge", 2, "b:fern*3 i:stick*2", station="Hand", key="hedge_from_fern")
R("trellis", 4, "i:stick*6 i:cord*1", station="Hand")
R("garden_gate", 2, "b:plank*2 i:stick*4 i:cord*1")
R("planter", 2, "b:plank*4 b:loam*2 i:compost*1")
R("flower_box", 2, "b:plank*2 b:loam*1 b:daisy*1 b:poppy*1 b:bluebell*1")
R("compost_heap", 1, "i:compost*4 b:plank*4")
R("hay_bale", 1, "b:tall_grass*6 i:cord*1", station="Hand")
R("hay_bale", 2, "b:thatch*2 i:cord*1", station="Hand", key="hay_bale_from_thatch")
R("well", 1, "b:stonework*6 i:water_bucket*1 i:cord*2", ticks=40)
R("birdbath", 1, "b:dressed_stone*2")
R("bird_table", 1, "b:plank*1 i:stick*2 i:hullgrain*2")
R("stepping_stones", 6, "b:stone*2")
R("statue", 1, "b:dressed_stone*3", ticks=100)
R("wind_chime", 1, "i:bone*2 i:bellmetal*1 i:cord*2")
R("weathervane", 1, "i:bellmetal*2 i:russet*1")

# ════════════════════════════ SIGNS ════════════════════════════
sec("signs")
SG = {"Hard": 10, "Mass": 6, "Flammable": 30, "Fuel": 20}
B("wall_sign", "Board sign", "A planed board for writing on. Most say what is sold here. One in Wrenfold says only NO, and nobody remembers the question.", ["wood", "built", "sign"],
  {**SG, "Solid": 100, "Opaque": 80}, look(0xC3A880, 0x5F4B3F, "Planks", 44), shape="Pane", role="Sign", tool="Chop")
B("signpost", "Signpost", "A post with a pointing board. It is right about the direction and hopeful about the distance.", ["wood", "built", "sign"],
  {**SG, "Solid": 100}, look(0xB89B72, 0x6E5538, "Planks", 44), shape="Post", role="Sign", tool="Chop")
B("hanging_sign", "Hanging sign", "A painted board on two links of chain. It swings in the wind and has brained at least one tall customer.", ["wood", "built", "sign"],
  {**SG, "Solid": 10, "Charm": 12, "Loud": 20}, look(0xC3A880, 0xB8705F, "Rings", 50), shape="Hanging", role="Sign", tool="Chop")
B("notice_board", "Notice board", "Cloth stretched over planks, stuck full of thorns and news. Lost hens, found boots, and who is not speaking to whom.", ["wood", "cloth", "built", "sign"],
  {"Solid": 100, "Hard": 18, "Mass": 20, "Opaque": 100, "Flammable": 35, "Fuel": 40, "Charm": 14, "Loud": 16}, look(0xB89B72, 0xE6DCC8, "Dots", 60), role="Sign", tool="Chop")
B("trail_marker", "Trail marker", "Three stones, a daub of colour and a crumb of lumen on top. It shows faintly all night, which is when you want it.", ["stone", "light", "built", "sign"],
  {"Solid": 100, "Hard": 30, "Mass": 40, "Glow": 14, "Armor": 10, "Charm": 8}, look(0x8E8A93, 0xDFFFF0, "Speckle", 54), shape="Lump", role="Sign", tool="Mine")
R("wall_sign", 3, "b:plank*2 i:stick*1")
R("signpost", 2, "b:plank*1 i:stick*2")
R("hanging_sign", 2, "b:plank*1 b:chain*1")
R("notice_board", 1, "b:plank*4 i:cloth*1")
R("trail_marker", 2, "b:stone*2 i:lumen_dust*1 t:dye*1", station="Hand")

# ════════════════════════════ write ════════════════════════════
n_blocks = sum(1 for b in blocks if isinstance(b, dict)); n_rec = sum(1 for r in recipes if isinstance(r, str))
with open(OUT_B, "w") as f:
    f.write("// Building and decoration blocks. Notes, sums and tuning: docs/build/building.md\n")
    f.write("// Every block here is made in recipes/building.ron. No Heat anywhere (a lamp must not eat the house); shaped blocks carry no Opaque >= 90.\n[\n")
    for b in blocks:
        if isinstance(b, tuple): f.write("\n// ───────────────────────── %s ─────────────────────────\n" % b[1])
        else: f.write(ron_block(b) + "\n")
    f.write("]\n")
with open(OUT_R, "w") as f:
    f.write("// Recipes for blocks/building.ron. Defaults: station Hand, ticks 0, fuel 0. Notes: docs/build/building.md\n[\n")
    for r in recipes:
        if isinstance(r, tuple): f.write("// ---- %s\n" % r[1].split(".")[0].split(":")[0])
        else: f.write(r + "\n")
    f.write("]\n")
made = {re.search(r'output: \(\(kind: Block, key: "([a-z0-9_]+)"', r).group(1) for r in recipes if isinstance(r, str)}
reach = {"storm_lamp_lit", "shuttered_lantern_dark"}  # reached by rule from a made block
missing = keys - made - reach
assert not missing, missing
print(n_blocks, "blocks,", n_rec, "recipes")

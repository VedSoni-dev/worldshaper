#!/usr/bin/env python3
"""Checks content/spells/*.ron against what ws_create::magic::compile derives (magic_glyphs.rs: form_info, verb_info, cost, radius, color).
Run from the repo root: python3 docs/build/grimoire_check.py. Exit code 1 and one line per problem if anything drifted.
It mirrors the Rust tables by hand: if form_info, verb_info or color() change, change them here too."""
import glob, re, sys
PROPS = "Solid Hard Mass Fluid Loose Opaque Glow Slick Bouncy Sticky Climbable Brittle Buoyant Porous Heat Cold Flammable Fuel Meltable Freezable Wet Conductive Charged Explosive Corrosive Toxic Alive Growth Spread Fertile Edible Healing Hunger Sunfed Thirsty Decay Breeds Aging Speed Jump Flying Swimming Burrow Strength Armor Sharp Size Aggressive Fearful Social Curious Tameable Smart Senses Nocturnal Stealth Magic Sacred Dread Value Charm Loud Levity".split()
M = (1 << 64) - 1
def mix(z):
    z = (z + 0x9E3779B97F4A7C15) & M; z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M; z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M
    return z ^ (z >> 31)
NAMED = {}
for names, c in [("Heat Flammable Fuel Explosive", 0xE8703A), ("Cold Freezable", 0x9FD4E8), ("Wet Fluid Thirsty", 0x4F93C9), ("Glow Sunfed", 0xF3D98B), ("Growth Fertile Spread Alive", 0x7FB069), ("Healing Edible", 0xF2A7B5),
                 ("Decay Toxic Corrosive Aging", 0x8A7F4B), ("Charged Conductive", 0xC9B8F5), ("Hard Solid Armor Mass", 0x9A9488), ("Levity Flying Jump Buoyant", 0xCFE8F2), ("Fearful Dread Nocturnal Stealth", 0x5B4B7A),
                 ("Aggressive Strength Sharp", 0xC2452D), ("Hunger", 0xD9A066), ("Charm Tameable Social Sacred", 0xF0B45C), ("Magic", 0x6FC7B5), ("Loud", 0xE3C16F), ("Sticky Slick", 0xB88A5A), ("Speed Swimming", 0x7FD1C7)]:
    for n in names.split(): NAMED[n] = c
def color(p): return NAMED.get(p) or (0x808080 | (mix(0xC010 ^ mix(PROPS.index(p))) & 0x7F7F7F))
# cost, rank, range, radius
FORM = {"Touch": (1, 0, 4, 0), "Self_": (1, 0, 0, 0), "Bolt": (2, 1, 24, 0), "Burst": (4, 1, 0, 3), "Wall": (3, 2, 8, 4), "Aura": (6, 2, 8, 5), "Rain": (8, 3, 16, 8), "Kind": (12, 4, 16, 16)}
VERB = {"Raise": (2, 0), "Lower": (2, 0), "Give": (3, 0), "Steal": (3, 0), "Swap": (4, 0), "Fix": (3, 0), "Call": (3, 0), "Send": (3, 0), "Turn": (6, 2), "Reveal": (1, 0), "Bind": (5, 2), "Unbind": (3, 0)}
MODS = ("long", "wide", "deep", "quiet", "slow")
ROW = re.compile(r'\(key: "(\w+)", name: "([^"]*)", lore: "([^"]*)", tags: \[([^\]]*)\], form: (\w+), verb: (\w+), subject: (\w+), power: (\d+), sway: (\d+), range: (\d+), radius: (\d+), cooldown: (\d+), color: 0x([0-9A-Fa-f]{6})')
keys, glyphs, names, errs, ranks, n = {}, {}, {}, [], {}, 0
for path in sorted(glob.glob("crates/ws-content/content/spells/*.ron")):
    for i, line in enumerate(open(path), 1):
        if not line.lstrip().startswith("(key:"): continue
        m = ROW.search(line); where = f"{path.split('/')[-1]}:{i}"
        if not m: errs.append(f"{where}: not in the one-line shape this check reads"); continue
        key, name, lore, tags, form, verb, subj, power, sway, rng, rad, cd, col = m.groups(); tags = re.findall(r'"([^"]+)"', tags); power = int(power); n += 1
        if form not in FORM or verb not in VERB or subj not in PROPS or power not in (25, 50, 75, 100): errs.append(f"{where} {key}: unknown glyph or power"); continue
        mods = tuple(sorted(t for t in tags if t in MODS))
        num = (FORM[form][0] + VERB[verb][0] * (power // 25)) * (2 if "long" in mods else 1) * (2 if "wide" in mods else 1) * (3 if "deep" in mods else 1)
        cost = min(-(-num // (2 if "deep" in mods else 1)), 250)
        rank = max(FORM[form][1], VERB[verb][1], min(-(-max(power - 50, 0) // 10), 5), {0: 0, 1: 2}.get(len(mods), 4))
        want = (cost, FORM[form][2], min(FORM[form][3] * (2 if "wide" in mods else 1), 8), 10, color(subj))
        got = (int(sway), int(rng), int(rad), int(cd), int(col, 16))
        if got != want: errs.append(f"{where} {key}: has sway {got[0]}, range {got[1]}, radius {got[2]}, cooldown {got[3]}, color 0x{got[4]:06X}; compile gives sway {want[0]}, range {want[1]}, radius {want[2]}, cooldown {want[3]}, color 0x{want[4]:06X}")
        if cost > 80: errs.append(f"{where} {key}: costs {cost}; nobody ever has more than 70 sway plus 10 paid in health")
        g = (form, verb, subj, power, mods)
        for table, k, what in ((keys, key, "key"), (names, name, "name"), (glyphs, g, "sentence")):
            if k in table: errs.append(f"{where} {key}: same {what} as {table[k]}")
            table[k] = key
        if len(name) > 32 or not lore or len(lore) > 240: errs.append(f"{where} {key}: name over 32 or lore empty or over 240")
        if "start" in tags and not path.endswith("base.ron"): errs.append(f"{where} {key}: only base.ron hands out starter spells")
        ranks[rank] = ranks.get(rank, 0) + 1
print(f"{n} spells, {len(set(g[2] for g in glyphs))} subjects, {len(set(color(g[2]) for g in glyphs))} colours; by rank {sorted(ranks.items())}")
KINDS = {"Echo", "Stray", "Graft", "Stick", "Habit", "Tear"}; words = {}; v = 0
for path in sorted(glob.glob("crates/ws-content/content/miscasts/*.ron")):
    for m in re.finditer(r'\(lo: (\d+), hi: (\d+), kind: (\w+)(?:, word: "([^"]*)")?', open(path).read()):
        lo, hi, kind, word = int(m.group(1)), int(m.group(2)), m.group(3), m.group(4) or ""
        if lo == 0:
            v += 1
            if hi != 0 or kind not in KINDS: errs.append(f"miscast variant {word!r}: lo 0 needs hi 0 and a lasting kind")
        if word:
            if len(word) > 16: errs.append(f"miscast word {word!r} is over 16 characters")
            if word in words: errs.append(f"miscast word {word!r} is used twice")
            words[word] = kind
print(f"{v} miscast variants, {len(words)} law words")
if errs: print("\n".join(errs)); sys.exit(1)
print("ok")

"""The small language the law files are written in. Used by laws_gen.py (base.ron) and laws2_gen.py (deeds.ron, words.ron)."""
import re
import sys

BL, CR, VI, PL, IT, SP, LIV = 1, 2, 4, 8, 16, 32, 14


def S(kinds=0, id=None, tag=None, need=()):
    p = []
    if kinds: p.append(f"kinds: {kinds}")
    if id: p.append(f'id: "{id}"')
    if tag: p.append(f'tag: "{tag}"')
    if need: p.append("need: [" + ", ".join(f"({a}, {b}, {c})" for a, b, c in need) + "]")
    return "(" + ", ".join(p) + ")"


# ---- selectors
P, V = S(PL), S(VI)
ANYONE = S(LIV)
PERSON = S(VI | PL)
ANYC = S(CR)
B, BB, BI, BANY = S(CR, id="bind"), S(BL, id="bind"), S(IT, id="bind"), S(id="bind")
# A bound tree: ws-law binds the felled trunk and resolves its leaves and sapling.
TRUNKB, LEAFB, SAPB = S(BL, id="bind"), S(BL, id="bind.leaf"), S(BL, id="bind.sapling")
# The player as the subject of a belief ("is_wise:you").
YOU = S(id="you")
PRED = S(CR, need=[("Aggressive", "Ge", 40)])
PREY = S(CR, need=[("Fearful", "Ge", 40)])
MEEK = S(CR, need=[("Fearful", "Ge", 30)])
FIERCE = S(CR, need=[("Aggressive", "Ge", 50)])
TAME = S(CR, need=[("Tameable", "Ge", 50)])
NIGHT = S(CR, need=[("Nocturnal", "Ge", 50)])
EDIBLE = S(CR, need=[("Edible", "Ge", 30)])
FISH, BIRD, HUNTER, DEEP = S(CR, tag="fish"), S(CR, tag="bird"), S(CR, tag="predator"), S(CR, tag="deep")
WEAPON, AXE, FOOD, ANYITEM = S(IT, tag="weapon"), S(IT, id="axe"), S(IT, tag="food"), S(IT)
TRUNK, LEAF, SAP, CROP, FLOWER = S(BL, tag="trunk"), S(BL, tag="leaf"), S(BL, tag="sapling"), S(BL, tag="crop"), S(BL, tag="flower")
STONE, SOIL, ORE, WOOD = S(BL, tag="stone"), S(BL, tag="soil"), S(BL, tag="ore"), S(BL, tag="wood")
TURF = S(BL, tag="grass", need=[("Solid", "Ge", 50)])
BUILT = S(BL, tag="built")
WALL = S(BL, tag="built", need=[("Solid", "Ge", 50), ("Opaque", "Ge", 50)])
ANYBLOCK = S(BL)
AIR = S(BL, id="air")
DRY = S(BL, need=[("Flammable", "Ge", 40)])
FERTILE = S(BL, need=[("Fertile", "Ge", 20)])
# Soft wild ground cover: where a villager may set something down (never a crop, a sapling, reed or kelp).
COVER = S(BL, tag="natural", need=[("Alive", "Ge", 20), ("Hard", "Le", 1), ("Growth", "Lt", 1)])


NATURAL, PLANT, MACHINE, LAMP, METAL, CLOTH, GLASS = S(BL, tag="natural"), S(BL, tag="plant"), S(BL, tag="machine"), S(BL, tag="light"), S(BL, tag="metal"), S(BL, tag="cloth"), S(BL, tag="glass")
GIANT, UNDEAD, DARKC, MOUNT, PET, LIVESTOCK, GRAZER, INSECT, SPIRIT, SCAVENGER = (S(CR, tag=t) for t in ["giant", "undead", "dark", "mount", "pet", "livestock", "grazer", "insect", "spirit", "scavenger"])
CURIOUS = S(CR, need=[("Curious", "Ge", 50)])
def subj(k): return S(id=k)


def blk(k): return S(BL, id=k)
def cre(k): return S(CR, id=k)


GRASS, MOSS, GLOWCAP, PATH, PLANK = blk("tall_grass"), blk("moss"), blk("glowcap"), blk("path"), blk("plank")

# ---- conditions (a plain string is wrapped; no() negates)
def no(x): return ("not", x)
def near(what, r, cmp, n): return f"Near(what: {what}, r: {r}, cmp: {cmp}, n: {n})"
def holding(who, what): return f"Holding(who: {who}, what: {what})"
def phase(p): return f"Phase({p})"
def light(cmp, v): return f"Light(cmp: {cmp}, v: {v})"
def height(cmp, y): return f"Height(cmp: {cmp}, y: {y})"
def adjacent(what, dirs): return f"Adjacent(what: {what}, dirs: {dirs})"
def isa(who, sel): return f"Is(who: {who}, sel: {sel})"
def health(who, cmp, pct): return f"Health(who: {who}, cmp: {cmp}, pct: {pct})"
def counter(i, cmp, v): return f'Counter(key: (scope: World, id: "{i}"), cmp: {cmp}, v: {v})'
def weather(k): return f"Weather({k})"
UP, DOWN, SIDES = 4, 8, 51
OWNED = isa("Owner", P)
FAR_FROM_YOU = no(near(P, 8, "Ge", 1))
NEAR_YOU = near(P, 8, "Ge", 1)

# ---- triggers
def sees(what): return f"Sees(what: {what})"
def every(t): return f"Every(ticks: {t})"
def touched(by): return f"Touched(by: {by})"
def hit(by): return f"Hit(by: {by})"
def broken(by): return f"Broken(by: {by})"
def died(by): return f"Died(by: {by})"
def ate(what): return f"Ate(what: {what})"
def signal(s): return f'Signal("{s}")'
def dayphase(p): return f"DayPhase({p})"

# ---- effects
def goal(g, toward="Other", dur=200, who="Me"): return f"Goal(who: {who}, goal: {g}, toward: {toward}, dur: {dur})"
def fx(f, sound): return f'Fx(fx: "{f}", sound: "{sound}")'
def emit(s, r=16): return f'Emit(signal: "{s}", r: {r})'
def setblock(at, to): return f"SetBlock(at: {at}, to: {to})"
def to(k): return f'Id("{k}")'
def rnear(r, sel): return f"RandomNear(r: {r}, sel: {sel})"
def ring(r, sel, mx): return f"Ring(r: {r}, sel: {sel}, max: {mx})"
def brk(at="Here", drop=True): return f"Break(at: {at}, drop: {'true' if drop else 'false'})"
def drop(item, n=1): return f'Drop(item: "{item}", count: {n})'
def feel(at, mood, d): return f"Feel(at: {at}, mood: {mood}, delta: {d})"
def modprop(who, prop, op, v, dur): return f"ModProp(who: {who}, prop: {prop}, op: {op}, v: {v}, dur: {dur})"
def push(who, d, force): return f"Push(who: {who}, dir: {d}, force: {force})"
def spawn(species, n=1, r=4, inherit=False):
    what = "Same" if species == "same" else f'Species("{species}")'
    return f"Spawn(what: {what}, count: {n}, r: {r}, inherit: {'true' if inherit else 'false'})"
def setflag(at, flag): return f"SetFlag(at: {at}, flag: {flag}, on: true)"
def setlevel(at, d): return f"SetLevel(at: {at}, delta: {d})"
def spread(into, dirs=SIDES): return f"Spread(to: Me, into: {into}, dirs: {dirs}, count: 1)"
def count(i, d=1): return f'Count(key: (scope: World, id: "{i}"), delta: {d})'
def say(line): return f'Say(line: "{line}")'
def record(k): return f'Record(kind: "{k}")'
def remember(fact): return f'Remember(who: Me, fact: "{fact}", about: Other)'
def heal(who, n): return f"Heal(who: {who}, amount: {n})"
def damage(who, n, k): return f"Damage(who: {who}, amount: {n}, kind: {k})"
def weather_fx(k, dur): return f"Weather(kind: {k}, dur: {dur})"


def R(host, on, do, when=(), chance=None, cd=None, cap=None, regen=None):
    assert 1 <= len(do) <= 4, (on, do)
    assert len(when) <= 4, (on, when)
    p = [f"on: {on}"]
    if when:
        p.append("when: [" + ", ".join(f"(not: true, c: {w[1]})" if isinstance(w, tuple) else f"(c: {w})" for w in when) + "]")
    p.append("do: [" + ", ".join(do) + "]")
    if chance is not None: p.append(f"chance: {chance}")
    if cd is not None: p.append(f"cooldown: {cd}")
    if cap is not None: p.append(f"budget: (cap: {cap}, regen: {regen})")
    return f"(host: {host}, rule: ({', '.join(p)}))"


def M(sel, prop, op, v): return f"(sel: {sel}, prop: {prop}, op: {op}, v: {v})"
def D(dial, v): return f"(dial: {dial}, v: {v})"
def F(src, sel=None, pct=100):
    p = [f"src: {src}"]
    if sel and sel != "()": p.append(f"sel: {sel}")
    if pct != 100: p.append(f"pts_pct: {pct}")
    return "(" + ", ".join(p) + ")"
def deed(verb, sel=None, pct=100): return F(f"Deed({verb})", sel, pct)
def neglect(k, sel=None, pct=100): return F(f'Neglect("{k}")', sel, pct)
def belief(k, sel=None, pct=100): return F(f'Belief("{k}")', sel, pct)
def active(k, pct=100): return F(f'LawActive("{k}")', None, pct)
def G(verb, sel, n):
    return f"(verb: {verb}, sel: {sel}, min: {n})" if sel and sel != "()" else f"(verb: {verb}, min: {n})"


LAWS, SECTION, TOO_LONG = [], [""], []


def section(title): SECTION[0] = title


def sentence_case(x):
    """{s} / {ss} at the start of a sentence become {S} / {Ss} (ws-law lower-cases names inside sentences)."""
    return re.sub(r"(^|[.!?]['\u2019]?\s+)\{(ss?)\}", lambda m: m.group(1) + ("{Ss}" if m.group(2) == "ss" else "{S}"), x)


def holes(x): return len(re.findall(r"\{(?:s|ss|S|Ss)\}", x))


def law(key, name, text, group, tier, wild, aspect, icon, tags, feeds, omen, murmur, gates=(), mods=(), dials=(), rules=(), omen_rules=(), next=None, replaces=()):
    text, omen, murmur = sentence_case(text), sentence_case(omen), sentence_case(murmur)
    # Lengths are collected, not asserted, so one run lists everything that needs trimming.
    if len(name) + 11 * holes(name) + 5 * name.count("{V}") > 48: TOO_LONG.append((key, "name", len(name) + 11 * holes(name) + 5 * name.count("{V}") - 48))
    if len(text) + 11 * holes(text) + 5 * text.count("{V}") > 240: TOO_LONG.append((key, "text", len(text) + 11 * holes(text) + 5 * text.count("{V}") - 240))
    if len(omen) > 150: TOO_LONG.append((key, "omen", len(omen) - 150))
    if len(murmur) > 170: TOO_LONG.append((key, "murmur", len(murmur) - 170))
    for t in (name, text, omen, murmur): assert '"' not in t and "\\" not in t, key
    assert len(rules) <= 8 and len(mods) <= 8 and len(dials) <= 4 and omen_rules and feeds, key
    assert rules or mods or dials, key
    LAWS.append(dict(key=key, name=name, text=text, group=group, tier=tier, wild=wild, aspect=aspect, icon=icon, tags=tags, feeds=feeds, gates=gates,
                     omen=omen, murmur=murmur, mods=mods, dials=dials, rules=rules, omen_rules=omen_rules, next=next, replaces=replaces, section=SECTION[0]))


# Shared rule pieces --------------------------------------------------------------------------------------------------
def herd_flees(dur=400, speed=15): return R(B, signal("herd_alarm"), [goal("Flee", dur=dur), modprop("Me", "Speed", "Add", speed, dur)])
def lamp_rule(cap_total): return R(V, dayphase("Dusk"), [setblock(rnear(3, COVER), to("lantern")), count("c_village_lamps"), fx("spark", "place_stone")],
                                   when=[light("Le", 7), counter("c_village_lamps", "Lt", cap_total), near(blk("lantern"), 6, "Lt", 1), near(COVER, 3, "Ge", 1)], chance=2500, cap=4, regen=1)
def shrine_rule(): return R(V, dayphase("Noon"), [setblock(rnear(3, COVER), to("shrine")), count("c_shrines"), fx("stars", "bell"), record("shrine_raised")],
                            when=[counter("c_shrines", "Lt", 3), near(blk("shrine"), 8, "Lt", 1), near(COVER, 3, "Ge", 1)], chance=1500, cap=2, regen=1)
def wear_path(by, chance, regen): return R(TURF, touched(by), [setblock("Here", to("path")), fx("dust", "step_soil")], chance=chance, cap=16, regen=regen)
def trample(): return R(GRASS, touched(P), [brk("Here", True)], chance=600, cap=8, regen=8)
def path_speed(v): return R(PATH, touched(ANYONE), [modprop("Other", "Speed", "Add", v, 40)], cd=20)
def trunk_shoves(force): return R(TRUNKB, hit(P), [emit("tree_alarm", 8), push("Other", "Away", force), fx("leaves", "shiver")], when=[holding("Other", AXE)], cd=40, cap=16, regen=12)
def leaves_fall(chance): return R(LEAFB, signal("tree_alarm"), [brk()], chance=chance, cd=20, cap=16, regen=12)
def roof_falls(kind, chance): return R(blk(kind), broken(P), [setblock("Above", to("rubble")), fx("crumble", "break_stone")], when=[height("Lt", 80), adjacent(blk(kind), UP)], chance=chance, cap=20, regen=12)
def block_seeds(limit, chance, regen): return R(BB, "RandomTick", [spread(FERTILE), fx("glow_motes", "shiver")], when=[near(BB, 4, "Lt", limit)], chance=chance, cd=20, cap=6, regen=regen)
def beast_seeds(limit, chance): return R(B, dayphase("Dawn"), [spawn("same", 1, 4, True), fx("glow_motes", "squeak")], when=[near(B, 8, "Lt", limit)], chance=chance, cd=200, cap=16, regen=1)



def fmt_list(name, items, indent):
    if not items: return ""
    pad = " " * indent
    if sum(len(i) for i in items) + len(name) < 150 and all(len(i) < 120 for i in items):
        return f"{pad}{name}: [{', '.join(items)}],\n"
    return f"{pad}{name}: [\n" + "".join(f"{pad}  {i},\n" for i in items) + f"{pad}],\n"


def emit_law(l):
    o = "(\n"
    o += f'  law: (key: "{l["key"]}", name: "{l["name"]}", icon: "{l["icon"]}", tags: [{", ".join(chr(34) + t + chr(34) for t in l["tags"])}], strength: 60,\n'
    o += f'    text: "{l["text"]}",\n'
    if l["replaces"]: o += "    replaces: [" + ", ".join(f'"{r}"' for r in l["replaces"]) + "],\n"
    o += fmt_list("mods", l["mods"], 4) + fmt_list("dials", l["dials"], 4) + fmt_list("rules", l["rules"], 4)
    o += "  ),\n"
    o += f'  tier: {l["tier"]}, wild: {l["wild"]}, group: {l["group"]}, aspect: "{l["aspect"]}",\n'
    o += fmt_list("feeds", l["feeds"], 2) + fmt_list("gates", list(l["gates"]), 2)
    o += f'  omen: "{l["omen"]}",\n' + fmt_list("omen_rules", l["omen_rules"], 2)
    o += f'  murmur: "{l["murmur"]}",\n'
    if l["next"]: o += f'  next: "{l["next"]}",\n'
    return o + "),\n"



def check_links(laws, known=()):
    """Every `next` exists and lists its parent in `replaces`. `known` = keys defined in other files."""
    by = {l["key"]: l for l in laws}
    for l in laws:
        if l["next"]:
            assert l["next"] in by or l["next"] in known, (l["key"], l["next"])
            if l["next"] in by: assert l["key"] in by[l["next"]]["replaces"], (l["key"], "successor must replace it")
        for r in l["replaces"]: assert r in by or r in known, (l["key"], r)


def write(path, header, laws):
    assert not TOO_LONG, "too long by N characters: " + ", ".join(f"{k} {w} +{n}" for k, w, n in TOO_LONG)
    keys = [l["key"] for l in laws]
    assert len(keys) == len(set(keys)), "duplicate key"
    out, sec = header, None
    for l in laws:
        if l["section"] != sec:
            sec = l["section"]
            out += f"\n// {'=' * 110}\n// {sec}\n// {'=' * 110}\n"
        out += emit_law(l)
    out += "]\n"
    open(path, "w").write(out)
    from collections import Counter
    print(path.split("/")[-1], len(laws), "laws,", len(out), "bytes", dict(Counter(l["tier"] for l in laws)), dict(Counter(l["group"] for l in laws)))

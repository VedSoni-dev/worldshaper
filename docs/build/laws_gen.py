#!/usr/bin/env python3
"""Generates crates/ws-content/content/laws/base.ron. Usage: gen_laws.py <out.ron>"""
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


LAWS, SECTION = [], [""]


def section(title): SECTION[0] = title


def sentence_case(x):
    """{s} / {ss} at the start of a sentence become {S} / {Ss} (ws-law lower-cases names inside sentences)."""
    return re.sub(r"(^|[.!?]['\u2019]?\s+)\{(ss?)\}", lambda m: m.group(1) + ("{Ss}" if m.group(2) == "ss" else "{S}"), x)


def holes(x): return len(re.findall(r"\{(?:s|ss|S|Ss)\}", x))


def law(key, name, text, group, tier, wild, aspect, icon, tags, feeds, omen, murmur, gates=(), mods=(), dials=(), rules=(), omen_rules=(), next=None, replaces=()):
    text, omen, murmur = sentence_case(text), sentence_case(omen), sentence_case(murmur)
    n = holes(name)
    assert len(name) + 11 * n <= 48, (key, "name too long", len(name))
    n = holes(text)
    assert len(text) + 11 * n <= 240, (key, "text too long", len(text) + 11 * n)
    assert len(omen) <= 150 and len(murmur) <= 170, (key, len(omen), len(murmur))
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


# =====================================================================================================================
section("FAUNA: what you do to animals, and what they do about it")

law("night_hunters", "The {ss} Wait for Dark",
    "You hunted {ss} by daylight, so they gave daylight up. By day they keep well away from you. After dark, with a friend or two beside them, they do not.",
    "Fauna", "Minor", 1, "activity", "moon", ["hunter"],
    feeds=[deed("Kill", PRED, 150)], gates=[G("Kill", BANY, 2)],
    mods=[M(B, "Nocturnal", "Add", 50), M(B, "Stealth", "Add", 20)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=200)], when=[light("Gt", 7)], cd=100),
        R(B, sees(P), [goal("Attack", dur=300), fx("anger", "growl")], when=[light("Le", 7), near(B, 8, "Ge", 2)], cd=200),
    ],
    omen="The {ss} you spared stand at the treeline at dusk and watch you walk home.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=200), fx("glow_motes", "growl")], when=[phase("Dusk")], cd=600)],
    murmur="Haven't seen a {s} by daylight all week. That is not the same as them being gone.",
    next="hunted_go_nocturnal")

law("hunted_go_nocturnal", "The {ss} Work Nights Now",
    "The {ss} sleep through the day and hunt you after dark. They are bolder than they were and harder to spot, and a lone one will follow you home before the pack arrives.",
    "Fauna", "Minor", 1, "activity", "moon", ["hunter"],
    feeds=[deed("Kill", PRED, 40), active("night_hunters")], gates=[G("Kill", BANY, 4)],
    mods=[M(B, "Nocturnal", "Add", 60), M(B, "Aggressive", "Add", 25), M(B, "Stealth", "Add", 25), M(B, "Senses", "Add", 10)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=200)], when=[phase("Day"), light("Ge", 10)], cd=100),
        R(B, sees(P), [goal("Follow", dur=600)], when=[phase("Night"), no(near(B, 8, "Ge", 2))], chance=6000, cd=1200),
        R(B, sees(P), [goal("Attack", dur=400), fx("anger", "growl")], when=[light("Le", 7), near(B, 8, "Ge", 2)], cd=200),
        R(B, dayphase("Dusk"), [fx("glow_motes", "howl")], chance=3000),
    ],
    omen="At dusk the surviving {ss} line the treeline and watch you until the light goes.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=200)], when=[phase("Dusk")], cd=600), R(B, dayphase("Dusk"), [fx("glow_motes", "howl")], chance=2000)],
    murmur="Hear that? {ss}. They never used to sing before midnight. I'd bar the door.",
    next="pack_remembers", replaces=["night_hunters"])

law("pack_remembers", "The {ss} Keep a List",
    "{ss} remember who thinned the pack. Kill one and the rest come to the spot, one howl at night brings them all to you, and by day a single {s} tails you, taking notes.",
    "Fauna", "Major", 2, "activity", "paw", ["hunter"],
    feeds=[active("hunted_go_nocturnal"), deed("Kill", PRED, 60)], gates=[G("Kill", BANY, 6)],
    mods=[M(B, "Nocturnal", "Add", 60), M(B, "Aggressive", "Add", 25), M(B, "Stealth", "Add", 25), M(B, "Smart", "Add", 40), M(B, "Social", "Add", 20), M(B, "Senses", "Add", 15)],
    rules=[
        R(B, sees(P), [emit("pack_call"), fx("anger", "howl")], when=[phase("Night")], chance=4000, cd=2400, cap=6, regen=3),
        R(B, signal("pack_call"), [goal("Seek", dur=400), modprop("Me", "Speed", "Add", 15, 400)]),
        R(B, died(P), [emit("pack_call"), feel(ring(8, V, 8), "Fear", 20), record("pack_grudge")], cap=6, regen=3),
        R(B, sees(P), [goal("Follow", dur=1200)], when=[phase("Day")], chance=1500, cd=6000),
        R(B, sees(P), [goal("Attack", dur=400), fx("anger", "growl")], when=[light("Le", 7), near(B, 8, "Ge", 2)], cd=200),
    ],
    omen="One {s} has followed you since morning, always the same distance behind.",
    omen_rules=[R(B, sees(P), [goal("Follow", dur=1200)], when=[phase("Day")], chance=1500, cd=6000)],
    murmur="That {s} on the ridge has been watching you all day. They say it is counting.",
    replaces=["hunted_go_nocturnal", "night_hunters"])

law("prey_remembers", "{ss} Remember Your Face",
    "Every {s} for a mile knows what you did. They spot you from farther off and run sooner, and when one dies the rest are gone before it hits the ground.",
    "Fauna", "Minor", 1, "temperament", "paw", ["hunter"],
    feeds=[deed("Kill", PREY, 50)], gates=[G("Kill", BANY, 3)],
    mods=[M(B, "Fearful", "Add", 25), M(B, "Senses", "Add", 15)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=300)], cd=100),
        R(B, died(P), [emit("herd_alarm"), fx("dust", "squeak")], cap=8, regen=6),
        herd_flees(400, 15),
    ],
    omen="After a kill, the other {ss} freeze and stare at you before they bolt.",
    omen_rules=[R(B, died(P), [emit("herd_stare")], cap=4, regen=4), R(B, signal("herd_stare"), [goal("Guard", dur=60)])],
    murmur="The {ss} bolt when you so much as cough. What did you do to them?",
    next="prey_grows_wary")

law("prey_grows_wary", "{ss} Watch Your Hands",
    "{ss} have learned what a weapon looks like. Walk up empty-handed and they only edge away. Draw steel and one of them screams, and the whole herd leaves at once.",
    "Fauna", "Minor", 1, "temperament", "paw", ["hunter"],
    feeds=[deed("Kill", PREY, 40), active("prey_remembers")], gates=[G("Kill", BANY, 5)],
    mods=[M(B, "Fearful", "Add", 40), M(B, "Social", "Add", 30), M(B, "Senses", "Add", 20)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=600), emit("herd_alarm"), fx("dust", "squeak")], when=[holding("Other", WEAPON)], cd=300, cap=8, regen=6),
        R(B, sees(P), [goal("Flee", dur=80)], when=[no(holding("Other", WEAPON))], cd=200),
        R(B, died(P), [emit("herd_alarm"), fx("dust", "squeak")], cap=8, regen=6),
        herd_flees(500, 20),
    ],
    omen="The herd lifts its heads all together the moment you draw a weapon.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=80)], when=[holding("Other", WEAPON)], cd=200)],
    murmur="Put the blade away before you cross my pasture. The {ss} can smell the idea of it.",
    next="herd_posts_sentries", replaces=["prey_remembers"])

law("herd_posts_sentries", "The {ss} Post a Lookout",
    "The {ss} keep watch in shifts. One always has its head up, it sees you long before you see it, and its alarm empties the meadow. Hunting them now takes crawling or patience.",
    "Fauna", "Major", 2, "temperament", "eye", ["hunter"],
    feeds=[active("prey_grows_wary"), deed("Kill", PREY, 60)], gates=[G("Kill", BANY, 8)],
    mods=[M(B, "Fearful", "Add", 40), M(B, "Social", "Add", 40), M(B, "Senses", "Add", 40), M(B, "Smart", "Add", 25), M(B, "Speed", "Add", 10)],
    rules=[
        R(B, sees(P), [emit("herd_alarm"), goal("Flee", dur=600), fx("dust", "squeak")], cd=300, cap=10, regen=8),
        R(B, sees(HUNTER), [emit("herd_alarm"), goal("Flee", dur=400)], cd=300, cap=6, regen=4),
        R(B, died(P), [emit("herd_alarm"), record("herd_grief")], cap=6, regen=4),
        herd_flees(600, 25),
    ],
    omen="One {s} in every herd has stopped grazing. It just stands and looks at you.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=200)], chance=2500, cd=600)],
    murmur="There's a {s} on the rise that hasn't eaten since Tuesday. It's on duty, I reckon.",
    replaces=["prey_grows_wary", "prey_remembers"])

law("waters_empty", "The {ss} Went Deep",
    "You fished the shallows bare. What {ss} remain live far down and scatter from your shadow, and a fish supper costs real money now.",
    "Fauna", "Minor", 1, "habitat", "drop", ["hunter", "explorer"],
    feeds=[deed("Kill", FISH)], gates=[G("Kill", BANY, 6)],
    mods=[M(B, "Fearful", "Add", 30), M(B, "Stealth", "Add", 30), M(B, "Senses", "Add", 20), M(S(IT, id="raw_fish"), "Value", "Add", 25), M(S(IT, id="cooked_fish"), "Value", "Add", 25)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=400), fx("splash", "splash")], cd=100),
        R(B, "Born", ["Consume"], when=[height("Ge", 93)]),
    ],
    omen="The wading birds have left the shallows. There is nothing there for them.",
    omen_rules=[R(B, sees(P), [goal("Flee", dur=200), fx("splash", "splash")], chance=4000, cd=200)],
    murmur="My line's been slack since you took up fishing. Leave some for the herons, eh?")

law("butchers_shadow", "{ss} Know What the Knife Is For",
    "The {ss} have seen what happens in the pen. They will not come to your hand, they bolt when you walk in armed, and the smell of it upsets the village too.",
    "Fauna", "Minor", 2, "trust", "paw", ["hunter"],
    feeds=[deed("Kill", TAME)], gates=[G("Kill", BANY, 4)],
    mods=[M(B, "Tameable", "Sub", 40), M(B, "Fearful", "Add", 30), M(B, "Senses", "Add", 15)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=500)], cd=200),
        R(B, sees(P), [emit("herd_alarm"), fx("dust", "squeak")], when=[holding("Other", WEAPON)], cd=400, cap=8, regen=6),
        R(B, signal("herd_alarm"), [goal("Flee", dur=400)]),
        R(B, died(P), [feel(ring(8, V, 8), "Disgust", 15), record("butchery")]),
    ],
    omen="The {ss} press against the far fence when you come through the gate.",
    omen_rules=[R(B, sees(P), [goal("Flee", dur=100)], chance=5000, cd=400)],
    murmur="My {ss} won't settle since you started the slaughtering. Wash your hands before you visit.")

law("gentle_hand", "{ss} Follow the Hand That Feeds",
    "The {ss} have decided you are safe. They tame in half the time, trail after you unasked, and now and then one leaves a few berries where you are standing.",
    "Fauna", "Minor", 1, "trust", "heart", ["tamer"],
    feeds=[deed("Feed", ANYC, 200), deed("Tame", ANYC)], gates=[G("Feed", BANY, 5)],
    mods=[M(B, "Tameable", "Add", 40), M(B, "Fearful", "Sub", 25), M(B, "Curious", "Add", 25)],
    rules=[
        R(B, sees(P), [goal("Follow", dur=600), fx("hearts", "squeak")], when=[no(holding("Other", WEAPON))], chance=1500, cd=2400),
        R(B, dayphase("Dawn"), [drop("duskberry"), fx("hearts", "chirp")], when=[NEAR_YOU], chance=3000, cap=3, regen=1),
    ],
    omen="A {s} followed you most of the way home and pretended it hadn't.",
    omen_rules=[R(B, sees(P), [goal("Follow", dur=200)], chance=800, cd=2400)],
    murmur="That {s} thinks it's yours. Don't tell it otherwise, it'll only sulk.",
    next="you_have_a_following")

law("you_have_a_following", "You Have a Following of {ss}",
    "Every {s} that sees you falls in behind. They tame at a touch, keep pace with you, and go for anything that bares its teeth your way. Sneaking anywhere is over.",
    "Fauna", "Major", 2, "trust", "heart", ["tamer"],
    feeds=[active("gentle_hand"), deed("Feed", ANYC), deed("Tame", ANYC, 60)], gates=[G("Feed", BANY, 10)],
    mods=[M(B, "Tameable", "Add", 60), M(B, "Fearful", "Sub", 40), M(B, "Curious", "Add", 30), M(B, "Social", "Add", 30), M(B, "Speed", "Add", 10), M(B, "Loud", "Add", 20)],
    rules=[
        R(B, sees(P), [goal("Follow", dur=900)], cd=600),
        R(B, sees(FIERCE), [goal("Attack", dur=300), fx("anger", "squeak")], when=[NEAR_YOU], cd=300),
        R(B, dayphase("Dawn"), [drop("duskberry"), fx("hearts", "chirp")], when=[NEAR_YOU], chance=3000, cap=3, regen=1),
    ],
    omen="You turned round and there were six {ss} behind you, all looking innocent.",
    omen_rules=[R(B, sees(P), [goal("Follow", dur=300)], chance=3000, cd=1200)],
    murmur="Here comes the parade. Mind your {ss} don't eat my thatch this time.",
    replaces=["gentle_hand"])

law("names_bind", "A Name Is a Leash",
    "Beasts you have tamed and named live longer and think harder. At dusk they walk home to you from wherever they are, and they go for anything that threatens you.",
    "Fauna", "Minor", 2, "names", "paw", ["tamer"],
    feeds=[deed("Tame", ANYC)], gates=[G("Tame", ANYC, 1)],
    mods=[M(TAME, "Aging", "Sub", 30), M(TAME, "Smart", "Add", 20)],
    rules=[
        R(ANYC, dayphase("Dusk"), [goal("Seek", "Owner", 1200), fx("hearts", "chirp")], when=[OWNED]),
        R(ANYC, sees(FIERCE), [goal("Attack", dur=300)], when=[OWNED], cd=300),
        R(ANYC, "Hurt", [emit("pet_cry")], when=[OWNED], cd=200, cap=6, regen=4),
        R(ANYC, signal("pet_cry"), [goal("Seek", dur=300)], when=[OWNED]),
        R(V, sees(TAME), [say("what_is_its_name"), feel("Here", "Joy", 3)], chance=300, cd=6000),
    ],
    omen="A tamed animal turned its head when you said its name. From across the field.",
    omen_rules=[R(ANYC, dayphase("Dusk"), [goal("Guard", "Owner", 100), fx("hearts", "chirp")], when=[OWNED])],
    murmur="You named it? Well, that's that then. Named things don't wander.")

law("pets_give_up", "Your Pets Gave Up Waiting",
    "You tamed them and then stopped coming round. Your animals wander off at dusk, help themselves to any food left lying, and need winning over all over again.",
    "Fauna", "Minor", 1, "names", "hourglass", ["tamer", "idler"],
    feeds=[neglect("tamed")],
    mods=[M(TAME, "Tameable", "Sub", 25), M(TAME, "Curious", "Add", 15)],
    rules=[
        R(ANYC, dayphase("Dusk"), [goal("Wander", "Me", 2400), modprop("Me", "Fearful", "Add", 20, 2400)], when=[OWNED, FAR_FROM_YOU], chance=5000),
        R(ANYC, sees(FOOD), [goal("Take", dur=200)], when=[OWNED], cd=600),
        R(ANYC, sees(P), [goal("Flee", dur=60), fx("tears", "squeak")], when=[OWNED], chance=2500, cd=1200),
    ],
    omen="Your animals no longer look up when you come home.",
    omen_rules=[R(ANYC, sees(P), [fx("tears", "squeak")], when=[OWNED], chance=2000, cd=1200)],
    murmur="Your beasts were at my bins again. Feed them or free them.")

law("unwatched_multiply", "Nobody Minds the {ss}",
    "You left the {ss} alone and they made the most of it. There are more every week, they have stopped being afraid of anything, and at night they eat what you planted.",
    "Fauna", "Minor", 1, "population", "hourglass", ["idler", "farmer"],
    feeds=[neglect("wild", EDIBLE)],
    mods=[M(B, "Breeds", "Add", 25), M(B, "Fearful", "Sub", 30), M(B, "Hunger", "Add", 15)],
    rules=[
        R(B, "RandomTick", [brk(rnear(4, CROP), False), fx("leaves", "eat")], when=[phase("Night"), near(CROP, 6, "Ge", 1), FAR_FROM_YOU], chance=1500, cap=6, regen=1),
        R(B, sees(P), [goal("Guard", dur=60)], chance=2000, cd=600),
    ],
    omen="{s} tracks in your field, and a row nibbled down to the stalk.",
    omen_rules=[R(B, "RandomTick", [fx("leaves", "eat")], when=[phase("Night"), near(CROP, 6, "Ge", 1)], chance=1000)],
    murmur="The {ss} are getting cheeky. One looked me in the eye and carried on chewing.")

law("carrion_calls", "Leftovers Draw a Crowd",
    "The valley has learned that where you go, meat follows. Every kill calls in whatever hunts nearby, and there are more hunters about than there used to be.",
    "Fauna", "Minor", 2, "diet", "paw", ["hunter"],
    feeds=[deed("Kill", ANYC, 50)], gates=[G("Kill", ANYC, 6)],
    mods=[M(HUNTER, "Senses", "Add", 15)], dials=[D("PredatorRate", 125)],
    rules=[
        R(EDIBLE, died(P), [emit("carcass"), drop("bone")], cap=8, regen=4),
        R(HUNTER, signal("carcass"), [goal("Seek", dur=600), fx("anger", "growl")]),
    ],
    omen="Something came and cleaned up your last kill before you were out of sight.",
    omen_rules=[R(EDIBLE, died(P), [fx("dust", "growl")])],
    murmur="Butcher your kills somewhere else. Last time the wolves came for seconds.")

# =====================================================================================================================
section("FLORA: trees, crops and everything green")

law("flinching_wood", "The Flinching Wood",
    "The {ss} near you have started to flinch. Their trunks are a little tougher, leaves come down as you walk beneath them, and their saplings hop out of the ground rather than be stepped on.",
    "Flora", "Minor", 1, "temperament", "leaf", ["lumberjack"],
    feeds=[deed("Fell", TRUNK)], gates=[G("Fell", BANY, 6)],
    mods=[M(TRUNKB, "Hard", "Add", 12)],
    rules=[
        R(P, every(100), [emit("wood_flinch", 8), fx("leaves", "shiver")], when=[near(TRUNKB, 6, "Ge", 1)], cap=12, regen=8),
        R(LEAFB, signal("wood_flinch"), [brk()], chance=300, cd=20, cap=12, regen=8),
        R(SAPB, touched(P), [brk(), fx("dust", "squeak")], cap=6, regen=3),
    ],
    omen="The nearest {ss} go a shade paler when you walk up, and a rustle runs through the copse.",
    omen_rules=[R(P, every(100), [fx("leaves", "shiver")], when=[near(TRUNKB, 6, "Ge", 1)])],
    murmur="The copse has gone quiet since you came. Trees don't usually hold their breath.",
    next="trees_fear_axe")

law("trees_fear_axe", "The {ss} Fear the Axe",
    "The {ss} have grown tougher. Swing an axe at one and it shoves you back while the whole tree throws down its leaves. Even walking past with an axe in hand sets them shivering.",
    "Flora", "Minor", 1, "temperament", "leaf", ["lumberjack"],
    feeds=[deed("Fell", TRUNK, 40), active("flinching_wood")], gates=[G("Fell", BANY, 20)],
    mods=[M(TRUNKB, "Hard", "Add", 20), M(LEAFB, "Loud", "Add", 20)],
    rules=[
        trunk_shoves(25), leaves_fall(1200),
        R(P, every(60), [fx("leaves", "shiver")], when=[holding("Me", AXE), near(TRUNKB, 6, "Ge", 1)]),
        R(P, every(200), [emit("tree_alarm", 6)], when=[holding("Me", AXE), near(TRUNKB, 6, "Ge", 1)], chance=3000, cap=6, regen=4),
        R(SAPB, touched(P), [brk(), fx("dust", "squeak")], when=[holding("Other", AXE)], cap=6, regen=3),
    ],
    omen="The {ss} shiver when you hold an axe. Put it away and they stop.",
    omen_rules=[R(P, every(60), [fx("leaves", "shiver")], when=[holding("Me", AXE), near(TRUNKB, 6, "Ge", 1)])],
    murmur="The {ss} flinch at you. I watched one do it. Carry your axe head-down past my orchard.",
    next="forest_walks", replaces=["flinching_wood"])

law("forest_walks", "The {ss} Walk at Night",
    "The young {ss} shuffle a step at a time after dark and hop aside when you tread on them, so by dawn none is where you left it. Trunks still shove back. Fence your orchard or go looking for it.",
    "Flora", "Major", 3, "temperament", "leaf", ["lumberjack"],
    feeds=[active("trees_fear_axe"), deed("Fell", TRUNK, 60)], gates=[G("Fell", BANY, 30)],
    mods=[M(TRUNKB, "Hard", "Add", 20), M(LEAFB, "Loud", "Add", 20), M(SAPB, "Growth", "Add", 15)],
    rules=[
        R(SAPB, "RandomTick", [setblock("Here", "Air"), spread(SOIL), fx("dust", "shiver")], when=[phase("Night"), FAR_FROM_YOU, adjacent(AIR, SIDES)], chance=2500, cd=20, cap=12, regen=6),
        R(SAPB, touched(P), [setblock("Here", "Air"), spread(SOIL), fx("dust", "squeak")], when=[adjacent(AIR, SIDES)], cd=20, cap=6, regen=6),
        trunk_shoves(30), leaves_fall(1200),
    ],
    omen="At dawn a {s} sapling stands one block from where you planted it.",
    omen_rules=[R(SAPB, "RandomTick", [fx("dust", "shiver")], when=[phase("Night")], chance=2000)],
    murmur="I planted that row straight. Look at it now. Something moves them and I'd rather not know what.",
    replaces=["trees_fear_axe", "flinching_wood"])

law("tended_woods", "The Woods Like You Back",
    "You plant more than you cut, and the trees have noticed. Saplings race upward, old trees drop resin at your feet, and bluebells come up in every patch of shade you made.",
    "Flora", "Minor", 1, "growth", "leaf", ["lumberjack", "farmer"],
    feeds=[deed("Plant", SAP, 250)], gates=[G("Plant", SAP, 6)],
    mods=[M(SAP, "Growth", "Add", 30), M(LEAF, "Charm", "Add", 15)],
    rules=[
        R(LEAF, "RandomTick", [drop("resin"), fx("petals", "chirp")], when=[NEAR_YOU], chance=400, cap=4, regen=1),
        R(LEAF, "RandomTick", [setblock(rnear(4, GRASS), to("bluebell"))], when=[near(FLOWER, 4, "Lt", 3)], chance=300, cap=6, regen=2),
        R(LEAF, "RandomTick", [fx("petals", "chirp")], chance=300),
    ],
    omen="Blossom out of season on the trees nearest your door.",
    omen_rules=[R(LEAF, "RandomTick", [fx("petals", "chirp")], when=[NEAR_YOU], chance=1500)],
    murmur="Your saplings are up to my shoulder already. Mine sulk for a year. What are you telling them?")

law("tired_soil", "The Soil Is Sick of Farming",
    "You took crop after crop and gave nothing back. Fields grow slower and thirstier, tilled ground slumps back to plain loam after a harvest, and bramble comes up where you just picked.",
    "Flora", "Minor", 1, "soil", "leaf", ["farmer"],
    feeds=[deed("Harvest", CROP)], gates=[G("Harvest", CROP, 12)],
    mods=[M(CROP, "Growth", "Sub", 8), M(blk("tilled_soil"), "Thirsty", "Add", 25), M(blk("tilled_soil"), "Fertile", "Sub", 20)],
    rules=[
        R(CROP, broken(P), [setblock("Below", to("loam")), fx("crumble", "dig_soil")], when=[adjacent(blk("tilled_soil"), DOWN)], chance=3000, cap=12, regen=6),
        R(CROP, broken(P), [setblock(rnear(2, CROP), to("bramble"))], chance=800, cap=4, regen=1),
    ],
    omen="The leaves on your oldest plot have gone pale.",
    omen_rules=[R(CROP, broken(P), [fx("crumble", "shiver")], chance=5000)],
    murmur="You'll farm that field to death. Give it a season off, or it'll take one.")

law("weeds_win", "The Weeds Won",
    "You planted a field and walked away. Unwatched crops go to grass and wildflowers, the furrows heal over, and bramble has been measuring the place for curtains.",
    "Flora", "Minor", 1, "soil", "hourglass", ["idler", "farmer"],
    feeds=[neglect("crops")],
    rules=[
        R(CROP, "RandomTick", [setblock("Here", to("tall_grass")), fx("leaves", "shiver")], when=[FAR_FROM_YOU], chance=500, cap=8, regen=3),
        R(blk("tilled_soil"), "RandomTick", [setblock("Here", to("meadow_turf"))], when=[FAR_FROM_YOU, no(adjacent(CROP, UP))], chance=600, cap=8, regen=3),
        R(GRASS, "RandomTick", [setblock("Here", to("poppy"))], when=[near(blk("tilled_soil"), 3, "Ge", 1), near(FLOWER, 4, "Lt", 3)], chance=400, cap=4, regen=1),
    ],
    omen="Grass is coming up between your rows.",
    omen_rules=[R(CROP, "RandomTick", [fx("leaves", "shiver")], when=[FAR_FROM_YOU], chance=1500)],
    murmur="Is that your field or a meadow? I only ask because the longears have moved in.")

law("bees_move_in", "The Bees Moved In",
    "You planted so much that the hum-bees came to stay. They work your rows from dawn, crops beside flowers come on faster, and a hive near blooms drips honeycomb.",
    "Flora", "Minor", 1, "pollination", "leaf", ["farmer"],
    feeds=[deed("Plant", ANYBLOCK), deed("Place", FLOWER, 500)], gates=[G("Plant", ANYBLOCK, 8)],
    mods=[M(CROP, "Growth", "Add", 6), M(FLOWER, "Charm", "Add", 15)],
    rules=[
        R(FLOWER, dayphase("Dawn"), [spawn("hum_bee", 1, 3), fx("petals", "hum")], when=[near(cre("hum_bee"), 8, "Lt", 2)], chance=300, cd=200, cap=16, regen=2),
        R(blk("hive"), "RandomTick", [drop("honeycomb"), fx("glow_motes", "hum")], when=[near(FLOWER, 6, "Ge", 3)], chance=1500, cap=3, regen=1),
        R(FLOWER, "RandomTick", [setlevel(rnear(3, CROP), 1), fx("petals", "hum")], when=[near(cre("hum_bee"), 6, "Ge", 1)], chance=1500, cap=8, regen=4),
    ],
    omen="A hum-bee has started following you along the rows.",
    omen_rules=[R(FLOWER, "RandomTick", [fx("petals", "hum")], when=[NEAR_YOU], chance=1500)],
    murmur="Your patch is loud with bees. Plant some my side of the fence, will you?")

law("scarecrows_work_nights", "Scarecrows Take the Job Seriously",
    "Your scarecrows have started meaning it. Grazers and birds will not come within a dozen paces, each dawn the rows nearest one have been tended, and nobody likes passing them after dark.",
    "Flora", "Minor", 2, "harvest", "person", ["farmer"],
    feeds=[deed("Harvest", CROP, 60), deed("Plant", CROP, 60), deed("Place", blk("scarecrow"), 2000)], gates=[G("Place", blk("scarecrow"), 1), G("Harvest", CROP, 6)],
    mods=[M(blk("scarecrow"), "Dread", "Add", 50)],
    rules=[
        R(blk("scarecrow"), dayphase("Dawn"), [setlevel(ring(4, CROP, 6), 1), fx("dust", "shiver")], cap=12, regen=1),
        R(blk("scarecrow"), "RandomTick", [emit("scare", 8), fx("anger", "shiver")], when=[phase("Night"), near(MEEK, 8, "Ge", 1)], chance=2500, cap=6, regen=3),
        R(MEEK, signal("scare"), [goal("Flee", dur=400)]),
        R(blk("scarecrow"), dayphase("Night"), [fx("glow_motes", "shiver")]),
    ],
    omen="The scarecrow was facing the barn yesterday. Today it faces the wood.",
    omen_rules=[R(blk("scarecrow"), dayphase("Dusk"), [fx("dust", "shiver")])],
    murmur="I'd swear your scarecrow hoed a row last night. I'm not going over to check.")

law("planks_remember", "Planks Remember Being Trees",
    "Cut wood has not finished growing. In the rain your plank roofs and decks put out moss and the odd fern, timber is slower to catch fire, and old boards creak as you cross them.",
    "Flora", "Minor", 2, "timber", "leaf", ["lumberjack", "builder"],
    feeds=[deed("Place", WOOD, 400), deed("Fell", TRUNK, 40)], gates=[G("Place", WOOD, 40)],
    mods=[M(PLANK, "Flammable", "Sub", 12), M(PLANK, "Alive", "Add", 10), M(PLANK, "Loud", "Add", 15), M(PLANK, "Hard", "Add", 6)],
    rules=[
        R(PLANK, "RandomTick", [setblock("Above", to("moss")), fx("leaves", "shiver")], when=[weather("Rain"), light("Ge", 10), near(MOSS, 3, "Lt", 4), adjacent(AIR, UP)], chance=300, cap=6, regen=2),
        R(PLANK, "RandomTick", [setblock("Above", to("fern"))], when=[weather("Rain"), light("Ge", 10), near(blk("fern"), 4, "Lt", 2), adjacent(AIR, UP)], chance=100, cap=3, regen=1),
        R(PLANK, touched(P), [fx("dust", "step_wood")], chance=800),
    ],
    omen="A plank in your wall has put out one small green leaf.",
    omen_rules=[R(PLANK, "RandomTick", [fx("leaves", "shiver")], when=[weather("Rain")], chance=500)],
    murmur="Your roof's sprouting. Either mend it or water it, but make your mind up.")

# =====================================================================================================================
section("EARTH: soil, stone, fire, roads and the places you leave")

law("stirred_earth", "The Ground Likes Being Dug",
    "Turned soil wakes up. Fowl come running to your spade, knobroots surface in the spoil, and any crop beside a fresh hole jumps a size.",
    "Earth", "Minor", 1, "habitat", "hand", ["miner", "farmer"],
    feeds=[deed("Dig", SOIL), deed("Dig", STONE)], gates=[G("Dig", ANYBLOCK, 30)],
    rules=[
        R(SOIL, broken(P), [emit("fresh_earth", 12), fx("dust", "chirp")], chance=1500, cap=8, regen=6),
        R(BIRD, signal("fresh_earth"), [goal("Seek", dur=300)]),
        R(SOIL, broken(P), [drop("knobroot")], chance=250, cap=3, regen=1),
        R(SOIL, broken(P), [setlevel(ring(3, CROP, 4), 1), fx("petals", "shiver")], when=[near(CROP, 3, "Ge", 1)], chance=2000, cap=8, regen=4),
    ],
    omen="The hole you dug breathes out warm motes, and a fenhen is eyeing it.",
    omen_rules=[R(SOIL, broken(P), [fx("glow_motes", "chirp")], chance=2500)],
    murmur="Every time you dig, the hens leave my yard and go to yours. What's down there?")

law("stone_resents", "The Stone Holds a Grudge",
    "You hollowed out too much of the hill. Down in the dark the rock above a fresh hole often lets go, grit hisses from every ceiling, and ore has learned to grip.",
    "Earth", "Minor", 2, "stability", "cube", ["miner"],
    feeds=[deed("Dig", STONE, 200)], gates=[G("Dig", STONE, 80)],
    mods=[M(ORE, "Hard", "Add", 12), M(STONE, "Loud", "Add", 15)],
    rules=[
        roof_falls("stone", 500), roof_falls("deepstone", 700),
        R(STONE, broken(P), [fx("dust", "step_stone")], when=[height("Lt", 80)], chance=3000),
    ],
    omen="Pebbles trickle from the ceiling of your newest tunnel.",
    omen_rules=[R(STONE, broken(P), [fx("dust", "step_stone")], when=[height("Lt", 80)], chance=2500)],
    murmur="You can hear the hill settling from the square now. My cups rattle.",
    next="deep_wakes")

law("deep_wakes", "Something Down There Woke Up",
    "Your tunnels have company. Glowcaps sprout in fresh-cut dark, the deep hums, ceilings still let go, and now and then a burrowjaw comes up to see who has been knocking.",
    "Earth", "Major", 3, "deep", "eye", ["miner"],
    feeds=[active("stone_resents"), deed("Dig", STONE)], gates=[G("Dig", STONE, 120)],
    mods=[M(ORE, "Hard", "Add", 12), M(STONE, "Loud", "Add", 15), M(DEEP, "Senses", "Add", 20), M(DEEP, "Aggressive", "Add", 10), M(GLOWCAP, "Glow", "Add", 15)],
    dials=[D("DarkRate", 120)],
    rules=[
        roof_falls("stone", 500), roof_falls("deepstone", 700),
        R(STONE, broken(P), [setblock("Here", to("glowcap")), fx("glow_motes", "hum")], when=[height("Lt", 64), light("Le", 5)], chance=600, cap=12, regen=6),
        R(STONE, broken(P), [spawn("burrowjaw", 1, 6), fx("crumble", "growl")], when=[height("Lt", 64), near(cre("burrowjaw"), 8, "Lt", 1)], chance=60, cd=2400, cap=16, regen=1),
        R(STONE, broken(P), [fx("glow_motes", "hum")], when=[height("Lt", 64)], chance=1500),
    ],
    omen="Warm air and a low hum in your oldest tunnel.",
    omen_rules=[R(STONE, broken(P), [fx("glow_motes", "hum")], when=[height("Lt", 64)], chance=2000)],
    murmur="There's knocking under the well at night. Three knocks, then a wait, like it wants an answer.",
    replaces=["stone_resents"])

law("ore_hides", "Ore Plays Hard to Get",
    "The veins know your pick. Strike one and its neighbours sometimes slink back into plain rock, but the stone pays you in glowing dust, and metal is worth more at any stall.",
    "Earth", "Minor", 1, "ore", "cube", ["miner"],
    feeds=[deed("Harvest", ORE, 200)], gates=[G("Harvest", ORE, 5)],
    mods=[M(ORE, "Hard", "Add", 8), M(S(IT, tag="metal"), "Value", "Add", 20), M(blk("lumen"), "Glow", "Sub", 20)],
    rules=[
        R(ORE, broken(P), [setblock(rnear(2, S(BL, tag="ore", need=[("Value", "Ge", 20)])), to("stone")), fx("crumble", "shiver")], chance=1500, cap=6, regen=3),
        R(ORE, broken(P), [drop("lumen_dust"), fx("stars", "pickup")], chance=800, cap=3, regen=1),
    ],
    omen="You broke one ore and the glint beside it dulled, like an eye closing.",
    omen_rules=[R(ORE, broken(P), [fx("stars", "shiver")], chance=3000)],
    murmur="Smith says the russet's running thin. Says the hill is hiding it from you in particular.")

law("holes_fill", "Holes Fill With Rain",
    "The ground remembers every pit you left open. Dig in the rain and the hole is a pond before you have put the spade down, water runs farther than it used to, and it rains more.",
    "Earth", "Minor", 2, "rain", "rain", ["miner"],
    feeds=[deed("Dig", SOIL, 200)], gates=[G("Dig", SOIL, 80)],
    dials=[D("WaterReach", 140), D("RainRate", 120)],
    rules=[
        R(SOIL, broken(P), [setblock("Here", to("water")), fx("splash", "splash")], when=[weather("Rain"), height("Ge", 88)], chance=2500, cap=6, regen=2),
        R(SOIL, broken(P), [setblock("Here", to("water")), fx("splash", "splash")], when=[weather("Storm"), height("Ge", 88)], chance=4000, cap=6, regen=2),
    ],
    omen="Yesterday's pit has a hand's depth of water in it and a fenhen swimming.",
    omen_rules=[R(SOIL, broken(P), [fx("splash", "splash")], when=[weather("Rain")], chance=4000)],
    murmur="Fill your holes in. The last one's a duck pond now and it's nearer my door than yours.")

law("desire_paths", "Grass Gives Way to You",
    "Where you walk, the grass gives up. Tall grass falls as you push through it, and a few crossings wear turf down to a trodden path, so the valley fills with the routes you actually take.",
    "Earth", "Minor", 1, "roads", "map", ["explorer"],
    feeds=[deed("Walk")], gates=[G("Walk", None, 6)],
    rules=[wear_path(P, 250, 8), trample()],
    omen="The grass is thinner along the line you keep walking.",
    omen_rules=[R(TURF, touched(P), [fx("dust", "step_grass")], chance=600)],
    murmur="You've worn a track from the knoll to the bridge. The woolbacks have started using it.",
    next="paths_form")

law("paths_form", "Paths Hurry You Along",
    "Your trails have set into proper paths, and paths want to be used. Anything on one moves faster, beasts and villagers drift over to walk them, and turf beside a busy stretch gives way too.",
    "Earth", "Minor", 1, "roads", "map", ["explorer"],
    feeds=[deed("Walk", None, 40), active("desire_paths")], gates=[G("Walk", None, 12)],
    mods=[M(PATH, "Charm", "Add", 20)],
    rules=[wear_path(ANYONE, 300, 10), path_speed(15), trample()],
    omen="Your feet are quicker on the trodden stretch. You are sure of it.",
    omen_rules=[R(PATH, touched(P), [fx("dust", "step_soil")], chance=800)],
    murmur="Everyone takes your path to the bridge now. Shorter, somehow, than the road we built.",
    next="roads_glow", replaces=["desire_paths"])

law("roads_glow", "The Roads Light Themselves",
    "The paths you wore are part of the valley now. They glow faintly after dark, glowcaps come up along the verges, and everything travels faster on them, night creatures included.",
    "Earth", "Major", 2, "roads", "map", ["explorer"],
    feeds=[active("paths_form"), deed("Walk", None, 60), deed("Discover")], gates=[G("Walk", None, 18)],
    mods=[M(PATH, "Glow", "Add", 20), M(PATH, "Charm", "Add", 25)],
    rules=[
        wear_path(ANYONE, 300, 10), path_speed(20), trample(),
        R(PATH, "RandomTick", [setblock(rnear(2, GRASS), to("glowcap")), fx("glow_motes", "hum")], when=[light("Le", 7), near(GLOWCAP, 5, "Lt", 1)], chance=500, cap=6, regen=2),
        R(PATH, dayphase("Night"), [fx("glow_motes", "hum")], chance=300),
    ],
    omen="After dark there is a faint line of light where your path runs.",
    omen_rules=[R(PATH, dayphase("Night"), [fx("glow_motes", "hum")], chance=500)],
    murmur="No need for a lantern on your road any more. Mind you, the gloamers have noticed that too.",
    replaces=["paths_form", "desire_paths"])

law("waystones_wake", "Waystones Wake for Walkers",
    "You have seen enough of the world that its old stones know you. Waystones shine like lamps, and laying a hand on one puts a spring in your legs for a good minute.",
    "Earth", "Minor", 1, "travel", "north", ["explorer"],
    feeds=[deed("Discover", None, 200), deed("Walk", None, 30)],
    mods=[M(blk("waystone"), "Glow", "Add", 50), M(blk("waystone"), "Charm", "Add", 20), M(blk("standing_stone"), "Glow", "Add", 20)],
    rules=[
        R(blk("waystone"), "Used", [modprop("Other", "Speed", "Add", 25, 1200), modprop("Other", "Jump", "Add", 20, 1200), heal("Other", 4), fx("stars", "bell")], cd=1200),
        R(blk("standing_stone"), touched(P), [fx("glow_motes", "hum")], chance=1000),
        R(blk("waystone"), dayphase("Night"), [fx("glow_motes", "hum")]),
    ],
    omen="The waystone was warm when you passed it, and hummed a note.",
    omen_rules=[R(blk("waystone"), "Used", [fx("stars", "hum")]), R(blk("waystone"), touched(P), [fx("glow_motes", "hum")], chance=1500)],
    murmur="The old stone on the hill lit up when you went by. It has never done that for me.")

law("edges_go_strange", "The Far Places Went Strange",
    "You have not been anywhere new in a long while, so the far country stopped behaving. Fog sits thicker, more creatures roam, and beasts born where you never look come out a size too big.",
    "Earth", "Minor", 2, "population", "fog", ["hermit", "idler"],
    feeds=[neglect("far")],
    dials=[D("FogDensity", 130), D("CreatureRate", 120)],
    rules=[R(ANYC, "Born", [modprop("Me", "Size", "Add", 15, 0), modprop("Me", "Strength", "Add", 10, 0)], when=[FAR_FROM_YOU], chance=2500)],
    omen="Fog on the horizon that was not there last week, and something large moving in it.",
    omen_rules=[R(ANYC, "Born", [fx("glow_motes", "growl")], when=[FAR_FROM_YOU], chance=2000)],
    murmur="A trader says the deer past the Gap are the size of oxen. You'd know, if you ever went.")

law("burnt_land_remembers", "Burnt Ground Remembers",
    "The valley has had enough of your fires. Flame crawls where it used to run, rain comes oftener, and ferns shoulder up through every patch of ash you left.",
    "Earth", "Minor", 1, "fire", "flame", ["arsonist"],
    feeds=[deed("Burn", None, 200)], gates=[G("Burn", None, 20)],
    mods=[M(blk("ash"), "Fertile", "Add", 20), M(blk("fern"), "Flammable", "Sub", 25)],
    dials=[D("FireSpeed", 60), D("RainRate", 120)],
    rules=[R(blk("ash"), "RandomTick", [setblock("Above", to("fern")), fx("leaves", "shiver")], when=[adjacent(AIR, UP)], chance=2000, cap=24, regen=12)],
    omen="Grey-green shoots in the ash, a day after the fire.",
    omen_rules=[R(blk("ash"), "RandomTick", [fx("leaves", "shiver")], chance=1500)],
    murmur="Funny thing, it rains every time you light something. Almost as if someone were watching.",
    next="fire_follows")

law("fire_follows", "Fire Follows You Home",
    "Flame has taken a liking to you. Fire runs faster, a torch near you may spit a spark at whatever burns best close by, and one set down beside dry wood may well light it.",
    "Earth", "Major", 3, "fire", "flame", ["arsonist"],
    feeds=[active("burnt_land_remembers"), deed("Burn", None, 120)], gates=[G("Burn", None, 40)],
    dials=[D("FireSpeed", 140)],
    rules=[
        R(S(BL, tag="light"), "Placed", [setflag(rnear(2, DRY), "Burning"), fx("spark", "fire")], when=[near(DRY, 2, "Ge", 1)], chance=400, cap=4, regen=1),
        R(P, every(60), [setflag(rnear(3, DRY), "Burning"), fx("spark", "fire")], when=[near(blk("torch"), 4, "Ge", 1), near(DRY, 3, "Ge", 1)], chance=300, cap=4, regen=2),
        R(P, every(40), [fx("flame", "fire")], when=[holding("Me", S(id="torch"))]),
    ],
    omen="Your torch flames lean toward you, whichever way the wind blows.",
    omen_rules=[R(P, every(40), [fx("flame", "fire")], when=[holding("Me", S(id="torch"))])],
    murmur="Keep your torches off my thatch. Fire does what you want these days and I don't trust what you want.",
    replaces=["burnt_land_remembers"])

law("home_reclaimed", "Empty Houses Go Back to the Woods",
    "Leave a bed unslept in and the valley moves in. Moss creeps over roof and floor, cobwebs take the dark corners, wood rots a little faster, and something small and furry has been at your bedroll.",
    "Earth", "Minor", 1, "decay", "home", ["explorer"],
    feeds=[neglect("home")],
    dials=[D("DecayRate", 130)],
    rules=[
        R(WALL, "RandomTick", [setblock("Above", to("moss")), fx("leaves", "shiver")], when=[no(near(PERSON, 8, "Ge", 1)), near(blk("bedroll"), 8, "Ge", 1), near(MOSS, 3, "Lt", 5), adjacent(AIR, UP)], chance=400, cap=8, regen=4),
        R(WALL, "RandomTick", [setblock(rnear(1, AIR), to("cobweb"))], when=[no(near(PERSON, 8, "Ge", 1)), near(blk("bedroll"), 8, "Ge", 1), light("Le", 5), near(blk("cobweb"), 4, "Lt", 2)], chance=200, cap=4, regen=1),
        R(blk("bedroll"), dayphase("Dusk"), [spawn("longear", 1, 4), fx("dust", "squeak")], when=[no(near(PERSON, 8, "Ge", 1)), near(cre("longear"), 8, "Lt", 2)], chance=1500, cd=200, cap=16, regen=1),
    ],
    omen="There is a vine on your doorframe that was not there when you left.",
    omen_rules=[R(blk("bedroll"), dayphase("Dusk"), [fx("leaves", "shiver")], when=[FAR_FROM_YOU])],
    murmur="Your roof's gone green. I'd have said something sooner but you're never in.")

# =====================================================================================================================
section("SKY: day, night, weather and the moon")

law("long_nights", "The Night Runs Long",
    "You kept the dark so busy that it stays for more. Nights last a quarter longer, the moon hangs fat and late, and things that hunt by moonlight have stopped being shy about it.",
    "Sky", "Major", 2, "daynight", "moon", ["hunter"],
    feeds=[deed("Kill", NIGHT), deed("Kill", S(CR, tag="dark")), deed("Light", None, 30)], gates=[G("Kill", NIGHT, 3)],
    mods=[M(NIGHT, "Fearful", "Sub", 25)],
    dials=[D("NightLength", 125), D("MoonSize", 125), D("DarkRate", 120)],
    rules=[R(V, sees(P), [say("night_owl"), feel("Here", "Curiosity", 5)], when=[phase("Night")], chance=2500, cd=6000)],
    omen="The moon was still up when the cock crowed. It took its time leaving.",
    omen_rules=[R(V, sees(P), [say("still_up")], when=[phase("Night")], chance=1500, cd=6000)],
    murmur="Dawn was late again. I blame whoever keeps the night entertained.")

law("sun_lingers", "The Days Stretched to Fit You In",
    "You sleep every night and work every day, so the sun stays longer to watch. Days run a quarter longer, everything green grows a little faster, and the things of the dark get fewer chances.",
    "Sky", "Major", 2, "daynight", "sun", ["farmer", "hermit"],
    feeds=[deed("Sleep", None, 250), deed("Plant", ANYBLOCK, 20), deed("Harvest", CROP, 10)],
    dials=[D("DayLength", 125), D("GrowthRate", 115), D("DarkRate", 85)],
    rules=[R(BIRD, dayphase("Dawn"), [fx("petals", "bird")])],
    omen="The sun sat on the ridge at dusk for a long moment, as if waiting to be dismissed.",
    omen_rules=[R(BIRD, dayphase("Dusk"), [fx("petals", "bird")], chance=5000)],
    murmur="Long days lately. Good for the hullgrain. My knees are less sure.")

law("dark_thickens", "The Dark Got Thicker",
    "You hid indoors every night, so the dark stopped expecting company. Torches reach less far, the stars have thinned, and what lives out there has grown big and bold enough to come and look.",
    "Sky", "Major", 2, "light", "moon", ["hermit"],
    feeds=[neglect("night")],
    mods=[M(NIGHT, "Size", "Add", 15), M(NIGHT, "Fearful", "Sub", 30), M(NIGHT, "Stealth", "Add", 15), M(blk("torch"), "Glow", "Sub", 20)],
    dials=[D("DarkRate", 150), D("StarDensity", 60), D("FogDensity", 125)],
    rules=[
        R(NIGHT, sees(P), [goal("Follow", dur=300)], when=[light("Le", 4)], chance=3000, cd=1200),
        R(blk("door"), dayphase("Night"), [fx("dust", "hit")], chance=800),
    ],
    omen="The edge of your torchlight looks closer than it did.",
    omen_rules=[R(blk("door"), dayphase("Night"), [fx("dust", "hit")], chance=500)],
    murmur="You never come out after dark. Wise, probably. It's got crowded out there.")

law("stars_come_out", "The Stars Came Out to Watch",
    "You walk so far that the sky pays attention. The stars have doubled, the moon sits a little larger, and the haze has thinned, so you can see a long way and steer by it.",
    "Sky", "Minor", 1, "light", "star", ["explorer"],
    feeds=[deed("Walk", None, 150), deed("Swim"), deed("Discover", None, 150)], gates=[G("Walk", None, 15)],
    dials=[D("StarDensity", 200), D("MoonSize", 110), D("FogDensity", 75)],
    rules=[R(P, dayphase("Moonrise"), [fx("stars", "hum")])],
    omen="A star you do not remember, low over the Gap, the way you were heading.",
    omen_rules=[R(P, dayphase("Moonrise"), [fx("stars", "hum")], chance=5000)],
    murmur="More stars than there used to be. My gran says they come out for travellers.")

law("sky_notices_towers", "The Sky Has Noticed Your Building",
    "Build enough and the weather takes it personally. Storms come oftener and go for whatever you raised above the hills: stone crackles, timber catches, and skyrays roost on what is left.",
    "Sky", "Minor", 2, "lightning", "bolt", ["builder"],
    feeds=[deed("Build", None, 200), deed("Place", BUILT, 300)], gates=[G("Place", BUILT, 60)],
    dials=[D("StormRate", 130)],
    rules=[
        R(BUILT, "RandomTick", [setflag("Here", "Charged"), fx("shock", "thunder")], when=[weather("Storm"), height("Ge", 140)], chance=1500, cap=12, regen=6),
        R(S(BL, tag="built", need=[("Flammable", "Ge", 20)]), "RandomTick", [setflag("Here", "Burning"), fx("flame", "thunder")], when=[weather("Storm"), height("Ge", 140)], chance=300, cap=4, regen=1),
        R(BUILT, dayphase("Dawn"), [spawn("skyray", 1, 6), fx("petals", "flap")], when=[height("Ge", 140), near(cre("skyray"), 8, "Lt", 1)], chance=40, cd=200, cap=16, regen=1),
    ],
    omen="Static crackles at the top of the tallest thing you built.",
    omen_rules=[R(BUILT, "RandomTick", [fx("spark", "wind")], when=[height("Ge", 140)], chance=800)],
    murmur="Your tower pulls the clouds over. I can see them bend toward it from my step.")

law("sky_keeps_smoke", "The Sky Kept the Smoke",
    "You burned so much that the sky has not cleared since. The light is brown, the stars are few, the air is warm, storms come oftener, and some dusks it simply rains ash.",
    "Sky", "Major", 2, "air", "cloud", ["arsonist"],
    feeds=[deed("Burn", None, 150), active("burnt_land_remembers", 60)], gates=[G("Burn", None, 60)],
    dials=[D("SkyTint", "0x9C7E63"), D("StarDensity", 50), D("Warmth", 115), D("StormRate", 135)],
    rules=[R(P, dayphase("Dusk"), [weather_fx("Ash", 2400), record("ashfall")], chance=2500, cd=6000, cap=64, regen=1)],
    omen="The sunset stayed brown long after the fire was out.",
    omen_rules=[R(P, dayphase("Dusk"), [fx("smoke", "wind")])],
    murmur="My washing comes in grey. That's your bonfires, that is, still up there.")

law("second_moon", "You Cast So Much the Sky Grew a Moon",
    "There are two moons now, and the second one is yours. Magic runs half again as strong and slips half again as often, nights are a touch longer, and night creatures carry a charge of it.",
    "Sky", "Epochal", 4, "moon", "moon", ["wizard"],
    feeds=[deed("Cast"), deed("Miscast", None, 150), active("spell_scars", 150)], gates=[G("Cast", None, 10)],
    mods=[M(NIGHT, "Magic", "Add", 30), M(NIGHT, "Glow", "Add", 15)],
    dials=[D("MoonCount", 200), D("MagicStrength", 150), D("MiscastRate", 150), D("NightLength", 110)],
    rules=[R(V, dayphase("Moonrise"), [feel("Here", "Awe", 10), say("two_moons")], chance=2500)],
    omen="A pale smudge beside the moon that keeps pace with it.",
    omen_rules=[R(V, dayphase("Moonrise"), [feel("Here", "Awe", 4)], chance=2000), R(P, dayphase("Moonrise"), [fx("stars", "hum")])],
    murmur="There's a mark by the moon. The Keeper says it's a blessing. The Keeper says that about most things.")

# =====================================================================================================================
section("FOLK: how the village treats you")

law("bolted_doors", "Doors Bolt When You Come",
    "The village has felt your fists. People hurry away when you appear, a door with someone behind it shoves you back, and everything costs you a quarter more.",
    "Folk", "Minor", 1, "trust", "lock", ["brute"],
    feeds=[deed("Hurt", V)], gates=[G("Hurt", V, 2)],
    dials=[D("TradePrice", 125)],
    rules=[
        R(V, sees(P), [goal("Flee", dur=200), feel("Here", "Fear", 10)], chance=6000, cd=400),
        R(blk("door"), "Used", [push("Other", "Away", 40), fx("dust", "deny")], when=[near(V, 6, "Ge", 1)], cd=20),
        R(V, "Hurt", [emit("alarm_bell")], cd=200, cap=6, regen=4),
        R(blk("bell"), signal("alarm_bell"), [fx("ripple", "bell")]),
    ],
    omen="Children are called indoors as you come up the street.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=60), feel("Here", "Fear", 4)], chance=3000, cd=600)],
    murmur="Hands where I can see them. We remember what you did to the miller.",
    next="doors_close")

law("doors_close", "Nobody Is Home to You",
    "The village has shut you out. Folk run on sight and shout a warning, a watch stands from dusk, doors throw you back, and what little they will sell you costs half again as much.",
    "Folk", "Major", 1, "trust", "lock", ["brute"],
    feeds=[deed("Hurt", V, 40), active("bolted_doors")], gates=[G("Hurt", V, 3)],
    dials=[D("TradePrice", 150), D("VillagerJoy", 85)],
    rules=[
        R(V, sees(P), [goal("Flee", dur=400), feel("Here", "Fear", 15), emit("lock_up"), remember("dangerous")], cd=400, cap=12, regen=8),
        R(V, signal("lock_up"), [goal("Return", "Me", 400)]),
        R(blk("bell"), signal("lock_up"), [fx("ripple", "bell")], cd=200),
        R(blk("door"), "Used", [push("Other", "Away", 50), fx("dust", "deny")], when=[near(V, 6, "Ge", 1)], cd=20),
        R(blk("door"), touched(P), [push("Other", "Away", 50), fx("dust", "deny")], when=[near(V, 6, "Ge", 1)], cd=20),
        R(V, dayphase("Dusk"), [goal("Guard", "Me", 2400), emit("post_watch")], chance=2000, cap=4, regen=2),
    ],
    omen="Shutters close along the street one after another as you walk it.",
    omen_rules=[R(V, sees(P), [goal("Flee", dur=80), feel("Here", "Fear", 5)], chance=4000, cd=600)],
    murmur="You're not welcome at this door. Nor that one. Try the wolves.",
    replaces=["bolted_doors"])

law("gift_circle", "The Gift Goes Around",
    "Give enough away and it comes back. Villagers walk up to press bread and honey on you, sell to you cheap, and now and then call a feast for no reason anyone can name.",
    "Folk", "Minor", 1, "trust", "heart", ["trader"],
    feeds=[deed("Give")], gates=[G("Give", None, 2)],
    dials=[D("TradePrice", 80), D("VillagerJoy", 115)],
    rules=[
        R(V, sees(P), [goal("Seek", dur=200), drop("bread"), fx("hearts", "voice_mid")], chance=400, cd=4800, cap=3, regen=1),
        R(V, sees(P), [goal("Seek", dur=200), drop("honeycomb"), fx("hearts", "voice_high")], chance=150, cd=6000, cap=2, regen=1),
        R(V, dayphase("Noon"), [emit("feast"), fx("confetti", "bell")], chance=300, cap=4, regen=1),
        R(V, signal("feast"), [goal("Gather", dur=600), feel("Here", "Joy", 10)]),
    ],
    omen="A small parcel on your doorstep, tied with cord. No name on it.",
    omen_rules=[R(V, sees(P), [feel("Here", "Joy", 4), fx("hearts", "voice_mid")], chance=800, cd=2400)],
    murmur="Take this. No, take it. You gave my boy a blade last week, did you think we'd forget?")

law("market_day", "Every Day Is Market Day",
    "You trade so often that the village built its day around it. Everyone is in the square by noon, prices are down, news moves quicker, and anyone with something to sell walks up and says so.",
    "Folk", "Minor", 1, "economy", "people", ["trader"],
    feeds=[deed("Trade", None, 200)], gates=[G("Trade", None, 3)],
    dials=[D("TradePrice", 85), D("VillagerJoy", 108), D("GossipSpeed", 120)],
    rules=[
        R(V, dayphase("Noon"), [goal("Gather", "Me", 800), fx("confetti", "bell")], chance=6000),
        R(V, sees(P), [goal("Seek", dur=200), say("care_to_trade")], chance=600, cd=3600),
    ],
    omen="Someone has chalked prices on a board in the square. Yours are underlined.",
    omen_rules=[R(V, sees(P), [say("got_something_for_you")], chance=500, cd=3600)],
    murmur="Noon, the square, bring what you've got. We've started calling it your hour.")

law("oathstones", "Count Your Change Twice",
    "Things went missing and the village noticed. They watch your hands, come running if you open a crate near them, mark their ground with boundary stones, and charge you a thief's premium.",
    "Folk", "Minor", 1, "economy", "key", ["liar", "brute"],
    feeds=[deed("Steal")], gates=[G("Steal", None, 1)],
    dials=[D("TradePrice", 120)],
    rules=[
        R(V, sees(P), [goal("Guard", dur=200), feel("Here", "Disgust", 4)], chance=5000, cd=600),
        R(blk("crate"), "Used", [emit("thief_alarm", 12), fx("anger", "bell")], when=[near(V, 8, "Ge", 1)], cd=200, cap=8, regen=4),
        R(V, signal("thief_alarm"), [goal("Seek", dur=200), feel("Here", "Anger", 6)]),
        R(V, dayphase("Noon"), [setblock(rnear(3, COVER), to("boundary_stone")), count("c_oathstones"), fx("dust", "place_stone"), record("oathstone")],
          when=[counter("c_oathstones", "Lt", 4), near(blk("boundary_stone"), 8, "Lt", 1), near(COVER, 3, "Ge", 1)], chance=800, cap=2, regen=1),
    ],
    omen="The trader weighs your coin, then weighs it again.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100)], chance=3000, cd=600)],
    murmur="Funny how things walk off when you visit. I've started counting the spoons.")

law("word_travels", "Word Travels Fast Here",
    "Say a thing to one villager and the whole place has it before your tea is cold. Rumour moves at twice the speed, and people you have never met walk up to tell you what you said.",
    "Folk", "Minor", 1, "speech", "speech", ["prophet", "liar"],
    feeds=[deed("Talk"), deed("Claim")], gates=[G("Talk", None, 3)],
    dials=[D("GossipSpeed", 200)],
    rules=[R(V, sees(P), [goal("Talk", dur=200), say("heard_what_you_said")], chance=800, cd=3600)],
    omen="A villager you never met greets you with something you said an hour ago.",
    omen_rules=[R(V, sees(P), [say("heard_what_you_said")], chance=300, cd=6000)],
    murmur="Is it true what you told the baker? Don't look surprised. Everybody knows.",
    next="rumour_mill")

law("rumour_mill", "The Rumour Mill Runs Itself",
    "The village no longer needs you to start a story. Gossip moves three times as fast, people gather to argue it out at dusk, tempers run shorter, and half of what comes back is not what you said.",
    "Folk", "Major", 2, "speech", "speech", ["liar"],
    feeds=[active("word_travels"), deed("Claim"), deed("Talk", None, 40)], gates=[G("Claim", None, 3)],
    dials=[D("GossipSpeed", 300), D("VillagerJoy", 92)],
    rules=[
        R(V, sees(V), [goal("Talk", dur=200)], chance=1500, cd=1200),
        R(V, dayphase("Dusk"), [goal("Gather", "Me", 800), feel("Here", "Anger", 4)], chance=6000),
        R(V, sees(P), [goal("Talk", dur=200), say("is_it_true")], chance=1200, cd=2400),
    ],
    omen="Two villagers are arguing in the square about something you said. Neither has it right.",
    omen_rules=[R(V, sees(V), [goal("Talk", dur=100)], chance=500, cd=2400)],
    murmur="I heard you said the river is a liar. Or was it the miller? Either way, I've opinions.",
    replaces=["word_travels"])

law("proof_demanded", "Nobody Takes Your Word",
    "You were caught saying one thing and then another. Rumours you start crawl at half speed, shopkeepers add a little for the trouble, and whoever you talk to folds their arms and asks for proof.",
    "Folk", "Minor", 1, "speech", "speech", ["liar"],
    feeds=[belief("lied", YOU), belief("stole", None, 60)],
    dials=[D("GossipSpeed", 55), D("TradePrice", 110)],
    rules=[R(V, sees(P), [say("prove_it"), feel("Here", "Disgust", 4), goal("Guard", dur=100)], chance=1500, cd=2400)],
    omen="'That is not what you told the miller,' says the baker, and waits.",
    omen_rules=[R(V, sees(P), [say("that_is_not_what_you_said")], chance=600, cd=4800)],
    murmur="You said the moon was a god on Monday and a lamp on Tuesday. Which is it? Bring proof.")

law("crowned", "They Crowned You, Sort Of",
    "Half joking at first, the village now treats you as its ruler. They bow, a crowd turns out when you arrive, tribute lands at your feet, and nobody haggles with the crown.",
    "Folk", "Major", 3, "social", "star", ["prophet"],
    feeds=[belief("is_wise", YOU), belief("is_god", YOU), belief("is_friend", YOU, 60), deed("Give", None, 30)], gates=[G("Give", None, 2)],
    dials=[D("TradePrice", 70), D("VillagerJoy", 108)],
    rules=[
        R(V, sees(P), [goal("Guard", dur=60), say("my_liege"), feel("Here", "Awe", 5)], chance=4000, cd=2400),
        R(V, sees(P), [goal("Seek", dur=200), drop("hullgrain", 2), fx("hearts", "voice_mid")], chance=250, cd=6000, cap=4, regen=1),
        R(V, sees(P), [goal("Seek", dur=200), drop("wool_tuft")], chance=120, cd=6000, cap=2, regen=1),
        R(V, sees(P), [emit("herald"), fx("confetti", "bell")], chance=300, cd=6000, cap=4, regen=2),
        R(V, signal("herald"), [goal("Gather", dur=300), feel("Here", "Joy", 5)]),
    ],
    omen="Someone called you 'my liege' today. They were only half joking.",
    omen_rules=[R(V, sees(P), [say("my_liege")], chance=500, cd=6000)],
    murmur="All hail, and so on. No, sit, sit. We saved you the good chair.")

law("village_carries_on", "The Village Gets On Without You",
    "You stopped visiting, so they stopped waiting. They hang their own lanterns at dusk, start their own projects, barely look up when you pass, and charge you the stranger's price.",
    "Folk", "Minor", 1, "social", "hourglass", ["hermit", "idler"],
    feeds=[neglect("folk")],
    dials=[D("TradePrice", 120), D("VillagerJoy", 105)],
    rules=[
        R(V, sees(P), [say("oh_its_you"), goal("Work", "Me", 200)], chance=2500, cd=3000),
        lamp_rule(16),
        R(V, dayphase("Noon"), [emit("village_project"), record("village_project")], chance=300, cap=2, regen=1),
    ],
    omen="Villagers have stopped looking up when you pass.",
    omen_rules=[R(V, sees(P), [goal("Work", "Me", 100)], chance=1500, cd=3000)],
    murmur="Oh. It's you. We sorted the well ourselves, in the end.",
    next="village_forgets_you")

law("village_forgets_you", "They Forgot Your Name",
    "You stayed away so long that you are a stranger again. They stare, ask who you are, charge the stranger's price and half again, and get on with a life that has no gap where you were.",
    "Folk", "Major", 2, "social", "hourglass", ["hermit"],
    feeds=[active("village_carries_on"), neglect("folk")],
    dials=[D("TradePrice", 150), D("VillagerJoy", 110), D("GossipSpeed", 80)],
    rules=[
        R(V, sees(P), [say("who_are_you"), goal("Guard", dur=200), feel("Here", "Fear", 5)], chance=4000, cd=2400),
        lamp_rule(24),
        R(V, dayphase("Noon"), [emit("village_project"), record("village_project")], chance=500, cap=2, regen=1),
    ],
    omen="'Do I know you?' asks someone who certainly used to.",
    omen_rules=[R(V, sees(P), [say("do_i_know_you")], chance=800, cd=4800)],
    murmur="Stranger, are you? We had one like you once. Went off digging. Never came back.",
    replaces=["village_carries_on"])

law("builders_fashion", "Builders Take Notes",
    "Set a block down within earshot and somebody walks over to study it. Some of what the village builds next will look familiar.",
    "Folk", "Minor", 1, "style", "hammer", ["builder"],
    feeds=[deed("Place", ANYBLOCK, 200)], gates=[G("Place", ANYBLOCK, 16)],
    dials=[D("BuildCopy", 130)],
    rules=[
        R(ANYBLOCK, "Placed", [emit("look_at_this", 12), fx("dust", "place_wood")], when=[near(V, 8, "Ge", 1)], chance=2500, cd=400, cap=6, regen=4),
        R(V, signal("look_at_this"), [goal("Seek", dur=200), feel("Here", "Curiosity", 5)]),
    ],
    omen="The nearest villager walked over, studied the block you set down, and put one just like it beside it.",
    omen_rules=[R(ANYBLOCK, "Placed", [emit("look_at_this", 12)], when=[near(V, 8, "Ge", 1)], chance=800, cd=600, cap=4, regen=2), R(V, signal("look_at_this"), [goal("Seek", dur=100)])],
    murmur="What's that you're building with? Hm. Might do my lean-to the same.",
    next="village_copies_you")

law("village_copies_you", "The Village Dresses Like Your House",
    "Whatever you build with, the village builds with. New walls go up in your favourite block and to your height, people come to stand and admire your work, and every block you set draws an audience.",
    "Folk", "Minor", 1, "style", "hammer", ["builder"],
    feeds=[deed("Place", ANYBLOCK, 40), active("builders_fashion")], gates=[G("Place", ANYBLOCK, 60)],
    mods=[M(BUILT, "Charm", "Add", 12)], dials=[D("BuildCopy", 170)],
    rules=[
        R(ANYBLOCK, "Placed", [emit("look_at_this", 12), fx("dust", "place_wood")], when=[near(V, 8, "Ge", 1)], chance=2500, cd=400, cap=6, regen=4),
        R(V, signal("look_at_this"), [goal("Seek", dur=200), feel("Here", "Curiosity", 5)]),
        R(V, dayphase("Noon"), [emit("build_like_player"), say("measuring_your_wall")], chance=1500, cap=4, regen=2),
    ],
    omen="A villager is measuring your wall with outstretched arms.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100), feel("Here", "Curiosity", 4)], chance=1000, cd=2400)],
    murmur="We did the granary like yours. Bit taller, mind. Don't take it personal.",
    replaces=["builders_fashion"])

# =====================================================================================================================
section("FAITH: what the village believes, made real")

law("shrine_to", "The {s} Gets a Shrine",
    "Enough of the village believes the {s} is holy. They bow when they see it, pray at first light, and have raised a shrine for it, with more to follow if the feeling lasts.",
    "Faith", "Minor", 1, "belief", "temple", ["prophet"],
    feeds=[belief("is_god"), belief("is_sacred", None, 80)],
    mods=[M(BANY, "Sacred", "Add", 40), M(BANY, "Charm", "Add", 15)],
    rules=[
        R(V, sees(BANY), [goal("Worship", dur=200), fx("glow_motes", "hum")], chance=3000, cd=2400),
        R(V, dayphase("Dawn"), [goal("Worship", "Target", 600), feel("Here", "Awe", 6)], chance=5000),
        shrine_rule(),
    ],
    omen="A villager bows, just slightly, in the direction of the {s}.",
    omen_rules=[R(V, sees(BANY), [goal("Guard", dur=60), fx("glow_motes", "hum")], chance=1500, cd=2400)],
    murmur="I'm not saying the {s} is a god. I'm saying I left it some bread, in case.",
    next="church_of")

law("church_of", "The Church of the {s}",
    "The {s} is holy and the whole village keeps the faith. There are offerings at the shrine each dusk, sermons in the square, quicker gossip, and real fury at anyone who harms it.",
    "Faith", "Major", 2, "belief", "temple", ["prophet"],
    feeds=[active("shrine_to"), belief("is_god", None, 80)],
    mods=[M(BANY, "Sacred", "Add", 70), M(BANY, "Charm", "Add", 25), M(BANY, "Glow", "Add", 10), M(blk("shrine"), "Glow", "Add", 30)],
    dials=[D("VillagerJoy", 110), D("GossipSpeed", 125)],
    rules=[
        R(V, sees(BANY), [goal("Worship", dur=300), fx("glow_motes", "hum")], chance=5000, cd=2400),
        R(V, dayphase("Dawn"), [goal("Worship", "Target", 600), feel("Here", "Awe", 8)]),
        R(V, dayphase("Dusk"), [drop("bread"), goal("Worship", "Target", 400), fx("glow_motes", "bell")], when=[near(blk("shrine"), 8, "Ge", 1)], chance=3000, cap=4, regen=1),
        R(B, "Hurt", [feel(ring(8, V, 8), "Anger", 25), emit("sacrilege"), record("sacrilege")], cd=100, cap=6, regen=4),
        R(BB, broken(P), [feel(ring(8, V, 8), "Anger", 25), emit("sacrilege"), record("sacrilege")], cap=6, regen=4),
        R(V, signal("sacrilege"), [goal("Gather", dur=300), feel("Here", "Anger", 10)]),
        shrine_rule(),
        R(V, sees(P), [say("blessings_of_the_faith")], chance=500, cd=4800),
    ],
    omen="Someone has started wearing the colours of the {s}, and two more have asked where they got them.",
    omen_rules=[R(V, dayphase("Dusk"), [goal("Worship", "Target", 300)], when=[near(blk("shrine"), 8, "Ge", 1)], chance=3000)],
    murmur="Evening prayers at the shrine. You'll come? The {s} notices who doesn't.",
    replaces=["shrine_to"])

law("taboo", "Nobody Touches the {s}",
    "The village has agreed the {s} is forbidden. They step around it, drive it off or pull it down where they find it, and want nothing to do with anyone carrying it.",
    "Faith", "Minor", 2, "belief", "warn", ["liar"],
    feeds=[belief("is_forbidden"), belief("is_cursed"), belief("is_enemy", None, 60)],
    mods=[M(BANY, "Dread", "Add", 50), M(BANY, "Charm", "Sub", 40), M(BI, "Value", "Sub", 30)],
    rules=[
        R(V, sees(B), [goal("Attack", dur=300), fx("anger", "voice_low")], when=[health("Me", "Ge", 60)], chance=5000, cd=400),
        R(V, sees(B), [goal("Flee", dur=300)], when=[health("Me", "Lt", 60)], cd=400),
        R(BB, "RandomTick", [brk("Here", False), fx("crumble", "deny")], when=[near(V, 8, "Ge", 1)], chance=2000, cap=10, regen=1),
        R(V, sees(P), [feel("Here", "Disgust", 12), goal("Flee", dur=100), say("put_that_away")], when=[holding("Other", BANY)], cd=400),
    ],
    omen="Villagers step off the path to walk around the {s}.",
    omen_rules=[R(V, sees(BANY), [goal("Flee", dur=40)], chance=3000, cd=1200)],
    murmur="Don't bring the {s} near my door. I'm not superstitious. I'm just not stupid.")

law("dinner_by_decree", "Enough People Called the {s} Dinner",
    "The village agreed the {s} is food, and the world went along with it. It fills the belly and mends a little, grazers have started on it, and hungry villagers help themselves.",
    "Faith", "Minor", 2, "diet", "speech", ["liar"],
    feeds=[belief("is_food")],
    mods=[M(BANY, "Edible", "Add", 60), M(BANY, "Healing", "Add", 10), M(BANY, "Toxic", "Sub", 30), M(BB, "Alive", "Add", 20)],
    rules=[
        R(V, sees(BI), [goal("Take", dur=200)], chance=3000, cd=1200),
        R(V, sees(B), [goal("Attack", dur=300), say("supper")], chance=800, cd=2400),
    ],
    omen="A villager licked the {s}, looked thoughtful, and went back for another go.",
    omen_rules=[R(V, sees(BANY), [goal("Seek", dur=100), fx("hearts", "eat")], chance=1000, cd=2400)],
    murmur="Have you tried the {s}? Everyone says it's lovely. I had mine with salt.")

law("feared_into_fangs", "{ss} Are as Bad as They Say",
    "The village told itself {ss} were dangerous until {ss} agreed. They are bigger, quicker to bite and harder to scare off, and the village keeps its distance.",
    "Faith", "Minor", 2, "temperament", "warn", ["liar"],
    feeds=[belief("is_dangerous"), belief("is_enemy", None, 60)],
    mods=[M(B, "Aggressive", "Add", 35), M(BANY, "Dread", "Add", 30), M(B, "Size", "Add", 8), M(B, "Fearful", "Sub", 20), M(B, "Strength", "Add", 15)],
    rules=[
        R(V, sees(B), [goal("Flee", dur=300), feel("Here", "Fear", 10)], cd=400),
        R(BB, touched(ANYONE), [damage("Other", 3, "Pierce"), fx("anger", "hit")], cd=20),
    ],
    omen="The {ss} have started holding a stare a moment too long.",
    omen_rules=[R(B, sees(V), [goal("Guard", dur=80)], chance=2000, cd=1200)],
    murmur="Keep back from the {ss}. Everyone knows what they're like. Well, they are now.")

law("truce_by_rumour", "Everyone Agrees {ss} Are Friends",
    "The village decided {ss} mean no harm, and the {ss} took the hint. They are slower to bite, easier to tame, and wander into the square to be fed scraps.",
    "Faith", "Minor", 2, "temperament", "heart", ["prophet", "tamer"],
    feeds=[belief("is_friend", ANYC), belief("is_safe", ANYC)],
    mods=[M(B, "Aggressive", "Sub", 40), M(B, "Tameable", "Add", 30), M(B, "Fearful", "Sub", 20), M(B, "Dread", "Sub", 30), M(B, "Curious", "Add", 20)],
    rules=[
        R(V, sees(B), [goal("Seek", dur=200), drop("bread"), fx("hearts", "voice_mid")], chance=600, cd=4800, cap=3, regen=1),
        R(B, sees(V), [goal("Follow", dur=300)], chance=1000, cd=2400),
        R(B, sees(FOOD), [goal("Take", dur=200)], cd=600),
    ],
    omen="A child is feeding a {s} through the fence and nobody is stopping her.",
    omen_rules=[R(B, sees(V), [goal("Guard", dur=100), fx("hearts", "squeak")], chance=1500, cd=2400)],
    murmur="The {ss}? Soft as butter. My neighbour's got one asleep on her step.")

law("coin_of_the_realm", "The {s} Is Money Now",
    "The village agreed the {s} is precious, which is all money ever was. It buys more at every stall, people pick it up wherever it lies, and shiny-minded beasts carry it off.",
    "Faith", "Minor", 2, "economy", "key", ["liar", "trader"],
    feeds=[belief("is_valuable")],
    mods=[M(BANY, "Value", "Add", 50), M(BANY, "Charm", "Add", 20)],
    rules=[
        R(V, sees(BI), [goal("Take", dur=200)], cd=600),
        R(S(CR, need=[("Curious", "Ge", 60)]), sees(BI), [goal("Take", dur=200)], cd=1200),
        R(V, sees(P), [goal("Seek", dur=200), say("i_will_buy_that"), feel("Here", "Joy", 3)], when=[holding("Other", BANY)], chance=3000, cd=2400),
    ],
    omen="The trader bit the {s}, nodded, and wrote something down.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100)], when=[holding("Other", BANY)], chance=3000, cd=1200)],
    murmur="I'll give you two loaves for that {s}. Three. Don't tell the others I said three.")

law("lucky_charm", "Everyone Knows the {s} Is Lucky",
    "Enough people swear by the {s} that it works. Carry it and you mend a little as you go and step lighter, villagers brighten at the sight, and the whole valley yields a touch more.",
    "Faith", "Minor", 1, "luck", "star", ["prophet"],
    feeds=[belief("is_lucky")],
    mods=[M(BANY, "Charm", "Add", 50), M(BANY, "Value", "Add", 20), M(BANY, "Dread", "Sub", 30)],
    dials=[D("DropRate", 110)],
    rules=[
        R(P, every(600), [heal("Me", 2), modprop("Me", "Jump", "Add", 10, 600), fx("stars", "chirp")], when=[holding("Me", BANY)]),
        R(V, sees(P), [feel("Here", "Joy", 6), fx("hearts", "voice_high")], when=[holding("Other", BANY)], cd=1200),
    ],
    omen="You found a coin in the grass the day you first carried the {s}.",
    omen_rules=[R(P, every(600), [fx("stars", "chirp")], when=[holding("Me", BANY)])],
    murmur="Rub the {s} before you go down the mine. I always do. Still here, aren't I?")

law("village_oracle", "The Village Asks the {s}",
    "The {s} has been declared wise, so people consult it. They sit before it at noon and leave sure of themselves, gossip runs faster for having an authority, and it looks cleverer by the day.",
    "Faith", "Minor", 3, "wisdom", "eye", ["prophet"],
    feeds=[belief("is_wise", S(BL | CR | IT))],
    mods=[M(B, "Smart", "Add", 40), M(BANY, "Sacred", "Add", 20), M(BANY, "Charm", "Add", 20)],
    dials=[D("GossipSpeed", 140)],
    rules=[
        R(V, dayphase("Noon"), [goal("Guard", "Me", 400), feel("Here", "Awe", 6), say("what_does_it_say")], when=[near(BANY, 8, "Ge", 1)], chance=6000),
        R(V, sees(BANY), [goal("Seek", dur=300), feel("Here", "Curiosity", 5)], chance=2000, cd=2400),
    ],
    omen="A villager asked the {s} a question, waited, and nodded as if answered.",
    omen_rules=[R(V, sees(BANY), [goal("Guard", dur=100)], chance=1500, cd=2400)],
    murmur="I asked the {s} whether to sell the goat. It gave me a look. So I'm keeping the goat.")

law("said_until_true", "Said Often Enough, It Came True",
    "The whole village has repeated it for days, so the world gave in. The {s} glows, hums with magic and has grown, people stop and stare at it, and when nobody is looking it moves.",
    "Faith", "Epochal", 4, "nature", "rune", ["prophet"],
    feeds=[active("church_of"), active("village_oracle"), active("lucky_charm"), belief("is_god", None, 50), belief("is_lucky", None, 50), belief("is_wise", S(BL | CR | IT), 50), belief("is_dangerous", None, 50), belief("is_food", None, 50)],
    mods=[M(BANY, "Magic", "Add", 50), M(BANY, "Glow", "Add", 35), M(BANY, "Charm", "Add", 25), M(BANY, "Sacred", "Add", 30), M(B, "Size", "Add", 15), M(B, "Alive", "Add", 20)],
    dials=[D("MagicStrength", 130), D("XpWonder", 150), D("GossipSpeed", 150)],
    rules=[
        R(V, sees(BANY), [goal("Guard", dur=200), feel("Here", "Awe", 12), fx("stars", "hum")], chance=5000, cd=1200),
        R(BB, "RandomTick", [setblock("Here", "Air"), spread(AIR), fx("glow_motes", "hum")], when=[FAR_FROM_YOU, adjacent(AIR, SIDES)], chance=1500, cd=20, cap=9, regen=3),
        R(B, "Born", [modprop("Me", "Glow", "Add", 20, 0), modprop("Me", "Magic", "Add", 20, 0)]),
        R(B, dayphase("Night"), [fx("glow_motes", "hum")]),
    ],
    omen="The {s} flickers at the edges, as though deciding what to be.",
    omen_rules=[R(V, sees(BANY), [feel("Here", "Awe", 5), fx("glow_motes", "hum")], chance=2000, cd=2400)],
    murmur="We've all said it so often it would be rude of the {s} not to be true by now.")

# =====================================================================================================================
section("CRAFT: things you make, hoard, fuse and cast")

law("things_want_owners", "Things Want an Owner",
    "Dropped things no longer lie still. Near a crate they scoot toward it of their own accord, and anything of value left on the ground is fair game for curious beasts.",
    "Craft", "Minor", 2, "items", "pack", ["builder"],
    feeds=[deed("Place", blk("crate"), 4000), deed("Craft", None, 40)], gates=[G("Place", blk("crate"), 2)],
    mods=[M(S(IT, need=[("Value", "Ge", 40)]), "Charm", "Add", 15)],
    rules=[
        R(blk("crate"), every(40), [emit("come_home", 6)], when=[near(ANYITEM, 6, "Ge", 1)], cap=30, regen=30),
        R(ANYITEM, signal("come_home"), [push("Me", "Toward", 30)]),
        R(S(CR, need=[("Curious", "Ge", 60)]), sees(S(IT, need=[("Value", "Ge", 20)])), [goal("Take", dur=200)], cd=1200),
    ],
    omen="A dropped coin rolled across the floor to your crate and leaned on it.",
    omen_rules=[R(blk("crate"), every(100), [fx("glow_motes", "pickup")], when=[near(ANYITEM, 6, "Ge", 1)])],
    murmur="Your crates have got a pull to them. I set my hat down by one and had to chase it.")

law("guild_of_copies", "Everyone Makes {ss} Now",
    "You made so many {ss} that the village took up the trade. At noon somebody is always turning out their own, rejects get left lying about, and yours fetch less than they did.",
    "Craft", "Minor", 1, "economy", "hammer", ["builder", "trader"],
    feeds=[deed("Craft", ANYITEM)], gates=[G("Craft", BANY, 8)],
    mods=[M(BI, "Value", "Sub", 20)],
    rules=[
        R(V, dayphase("Noon"), [goal("Work", "Me", 600), drop("bind"), fx("dust", "craft")], chance=1200, cap=4, regen=1),
        R(V, sees(P), [goal("Seek", dur=100), feel("Here", "Curiosity", 5)], when=[holding("Other", BI)], chance=3000, cd=2400),
    ],
    omen="A villager turned your {s} over and over, then went home looking busy.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=100)], when=[holding("Other", BI)], chance=2000, cd=2400)],
    murmur="I've made a {s} like yours. Well. Like yours if you squint. Want it?")

law("it_spreads", "{s} Got Out",
    "{s} no longer needs you to exist. It seeds itself thinly wherever it took, and the animals have begun to sniff at it.",
    "Craft", "Minor", 1, "habitat", "spark", ["wizard", "tinkerer"],
    feeds=[deed("Fuse"), deed("Describe"), neglect("creation")],
    mods=[M(BANY, "Charm", "Add", 20)],
    rules=[block_seeds(3, 500, 2), beast_seeds(3, 600)],
    omen="A second {s} turned up that you did not make.",
    omen_rules=[R(BB, "RandomTick", [fx("glow_motes", "shiver")], chance=1500), R(B, dayphase("Dawn"), [fx("glow_motes", "squeak")])],
    murmur="There's one of your {ss} in my turnips. I didn't put it there. Did you?",
    next="finds_a_niche")

law("finds_a_niche", "{s} Finds Its Place",
    "The valley has made room for {s}. It spreads on its own, grazers eat it, curious beasts gather round it, and nobody under ten remembers a time before it.",
    "Craft", "Minor", 1, "habitat", "spark", ["wizard", "tinkerer"],
    feeds=[active("it_spreads"), neglect("creation", None, 60)],
    mods=[M(BANY, "Charm", "Add", 30), M(BANY, "Edible", "Add", 20), M(BB, "Alive", "Add", 20), M(B, "Breeds", "Add", 15)],
    rules=[block_seeds(5, 900, 3), beast_seeds(4, 1000), R(V, sees(BANY), [feel("Here", "Curiosity", 4)], chance=1000, cd=4800)],
    omen="Wild animals have started sniffing at {s}.",
    omen_rules=[R(S(CR, need=[("Curious", "Ge", 40)]), sees(B), [goal("Seek", dur=100)], chance=2000, cd=1200), R(BB, "RandomTick", [fx("glow_motes", "shiver")], chance=1500)],
    murmur="The children call it {s} like it's always been here. Maybe it has. I lose track.",
    next="goes_feral", replaces=["it_spreads"])

law("goes_feral", "{s} Went Feral Without You",
    "You made {s} and then forgot about it. Left to itself it has grown bigger, meaner and faster, it bites what touches it, it will not be tamed, and no two are alike any more.",
    "Craft", "Major", 3, "habitat", "hourglass", ["wizard", "tinkerer", "idler"],
    feeds=[neglect("creation"), active("finds_a_niche", 60)],
    mods=[M(B, "Aggressive", "Add", 25), M(B, "Tameable", "Sub", 30), M(B, "Breeds", "Add", 15), M(BB, "Sharp", "Add", 20), M(BB, "Alive", "Add", 20), M(BANY, "Dread", "Add", 20), M(BANY, "Charm", "Add", 10), M(BANY, "Edible", "Add", 20)],
    rules=[
        R(B, "Born", [modprop("Me", "Size", "Add", 15, 0)], chance=3500),
        R(B, "Born", [modprop("Me", "Aggressive", "Add", 20, 0)], chance=3500),
        R(B, "Born", [modprop("Me", "Speed", "Add", 15, 0)], chance=3500),
        R(BB, touched(ANYONE), [damage("Other", 2, "Pierce"), fx("anger", "hit")], cd=20),
        block_seeds(6, 1200, 3), beast_seeds(5, 1200),
    ],
    omen="One {s} looks slightly wrong. Longer in the leg. It is watching you back.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=100)], chance=1500, cd=1200), R(BB, touched(P), [fx("anger", "hit")], chance=3000)],
    murmur="Your {ss} have gone wild up past the ridge. One chased the goat. They never used to chase.",
    replaces=["finds_a_niche", "it_spreads"])

law("fusion_bleeds", "Your Fusions Leak",
    "You have fused so many things that the seams show. The grass has gone a strange teal, the water is the wrong blue, glowcaps crowd round your altar, and magic runs a little hot.",
    "Craft", "Major", 3, "nature", "fuse", ["wizard", "tinkerer"],
    feeds=[deed("Fuse")],
    mods=[M(blk("altar"), "Glow", "Add", 30), M(blk("altar"), "Magic", "Add", 20)],
    dials=[D("GrassTint", "0x6FA89A"), D("WaterTint", "0x4F7FB8"), D("MagicStrength", 115), D("MiscastRate", 115)],
    rules=[
        R(blk("altar"), "RandomTick", [setblock(rnear(4, GRASS), to("glowcap")), fx("glow_motes", "hum")], when=[near(GLOWCAP, 4, "Lt", 6)], chance=2000, cap=6, regen=2),
        R(blk("altar"), "Used", [fx("ripple", "shiver")]),
    ],
    omen="The grass beside your altar has taken a colour grass does not come in.",
    omen_rules=[R(blk("altar"), "RandomTick", [fx("glow_motes", "hum")], chance=3000)],
    murmur="Your side of the valley's gone a funny colour. Whatever you're mixing, mix it downwind.")

law("spell_scars", "Magic Leaves a Stain",
    "Cast often enough and it shows. Spells hit harder and slip more often, and glowcaps come up where the stray magic lands, humming with power you can stand beside and drink back.",
    "Craft", "Minor", 2, "magic", "wand", ["wizard"],
    feeds=[deed("Cast"), deed("Miscast", None, 150)], gates=[G("Cast", None, 4)],
    mods=[M(GLOWCAP, "Magic", "Add", 30)],
    dials=[D("MagicStrength", 115), D("MiscastRate", 130)],
    rules=[
        R(S(SP), "Used", [setblock(rnear(4, GRASS), to("glowcap")), fx("glow_motes", "cast")], chance=1500, cap=10, regen=4),
        R(S(SP), "Used", [fx("glow_motes", "shiver")]),
    ],
    omen="The air shimmers over the spot where you cast most.",
    omen_rules=[R(S(SP), "Used", [fx("glow_motes", "shiver")], chance=5000)],
    murmur="There's a patch by your place where my hair stands up. You've worn the air thin.")

law("gravity_lets_go", "Gravity Got Tired",
    "You bent the rules so often that the big one has gone slack. Everything falls slower and jumps higher, loose things drift before they drop, new-born creatures are a little too light, and spells bite harder.",
    "Craft", "Epochal", 4, "gravity", "rune", ["wizard", "tinkerer"],
    feeds=[deed("Miscast", None, 200), deed("Cast", None, 60), deed("Describe", None, 60), deed("Fuse", None, 40), active("second_moon")], gates=[G("Cast", None, 8)],
    mods=[M(ANYC, "Levity", "Add", 8), M(ANYITEM, "Levity", "Add", 10), M(S(BL, need=[("Loose", "Ge", 40)]), "Levity", "Add", 10)],
    dials=[D("Gravity", 70), D("MagicStrength", 125)],
    rules=[
        R(ANYC, "Born", [modprop("Me", "Jump", "Add", 15, 0)], chance=5000),
        R(P, dayphase("Dawn"), [fx("glow_motes", "hum")]),
    ],
    omen="You jumped, and came down a moment later than you should have.",
    omen_rules=[R(P, every(200), [modprop("Me", "Levity", "Add", 6, 60), fx("glow_motes", "shiver")], chance=1500)],
    murmur="My hat came off and took its time landing. Whatever you've done, the washing line likes it.")

# =====================================================================================================================
section("SELF: what your own habits do to you")

law("dreams_leak", "Your Dreams Leave Things Behind",
    "You sleep so well and so often that your dreams have begun to leak. Some mornings there is something by the bed that was not there: glowing dust, a feather, a moth that should not exist.",
    "Self_", "Major", 3, "sleep", "moon", ["hermit"],
    feeds=[deed("Sleep", None, 250)],
    rules=[
        R(P, dayphase("Dawn"), [drop("lumen_dust"), fx("stars", "ripple")], when=[near(blk("bedroll"), 3, "Ge", 1)], chance=2500, cap=2, regen=1),
        R(P, dayphase("Dawn"), [drop("gloam_dust"), fx("stars", "ripple")], when=[near(blk("bedroll"), 3, "Ge", 1)], chance=1500, cap=2, regen=1),
        R(P, dayphase("Dawn"), [drop("feather", 2)], when=[near(blk("bedroll"), 3, "Ge", 1)], chance=2000, cap=2, regen=1),
        R(P, dayphase("Dawn"), [drop("essence"), record("dream_gift")], when=[near(blk("bedroll"), 3, "Ge", 1)], chance=400, cap=1, regen=1),
        R(P, dayphase("Dawn"), [spawn("lanternmoth", 1, 3), fx("glow_motes", "hum")], when=[near(blk("bedroll"), 3, "Ge", 1), near(cre("lanternmoth"), 8, "Lt", 2)], chance=1500, cd=200, cap=16, regen=1),
        R(V, dayphase("Dawn"), [say("dreamt_of_you")], chance=800),
    ],
    omen="You woke holding dew that was not there when you lay down.",
    omen_rules=[R(P, dayphase("Dawn"), [fx("stars", "ripple")], when=[near(blk("bedroll"), 3, "Ge", 1)], chance=5000)],
    murmur="I dreamt about you last night. So did the baker. Same dream. We compared.")

law("shades_of_you", "Where You Fell, Something Stays",
    "Every place you have died keeps a light on. Your cairns glow, poppies crowd round them, lantern moths circle there after dark, and the village treats the spots as holy.",
    "Self_", "Major", 3, "death", "star", ["explorer", "hunter"],
    feeds=[deed("Die", None, 150)],
    mods=[M(blk("cairn"), "Glow", "Add", 50), M(blk("cairn"), "Sacred", "Add", 30), M(blk("cairn"), "Charm", "Add", 20)],
    rules=[
        R(P, died(S()), [spawn("lanternmoth", 2, 2), fx("glow_motes", "hum"), record("shade")], when=[near(cre("lanternmoth"), 8, "Lt", 4)], cd=200, cap=32, regen=2),
        R(blk("cairn"), "RandomTick", [setblock(rnear(2, GRASS), to("poppy"))], when=[near(FLOWER, 3, "Lt", 4)], chance=2000, cap=4, regen=1),
        R(blk("cairn"), dayphase("Dusk"), [spawn("lanternmoth", 1, 3), fx("glow_motes", "hum")], when=[near(cre("lanternmoth"), 8, "Lt", 2)], chance=5000, cd=200, cap=16, regen=1),
    ],
    omen="Somebody left flowers on the spot where you last fell.",
    omen_rules=[R(blk("cairn"), dayphase("Dusk"), [fx("glow_motes", "hum")])],
    murmur="We put poppies where you went down. Seemed right. Try not to make us plant a meadow.")

law("unwatched_grows", "What You Don't Watch, Grows",
    "Stand still long enough and the valley stops waiting for you. Everything green grows half again as fast, meadows flower behind your back, the village starts things, and the wolves range wider.",
    "Self_", "Minor", 1, "stillness", "hourglass", ["idler"],
    feeds=[deed("Idle")], gates=[G("Idle", None, 4)],
    mods=[M(SAP, "Growth", "Add", 10)],
    dials=[D("GrowthRate", 150), D("PredatorRate", 115)],
    rules=[
        R(GRASS, "RandomTick", [setblock("Here", to("daisy"))], when=[FAR_FROM_YOU, near(FLOWER, 3, "Lt", 2)], chance=300, cap=6, regen=3),
        R(V, dayphase("Noon"), [emit("village_project"), record("village_project")], chance=300, cap=2, regen=1),
    ],
    omen="A ring of small flowers has opened round your feet, and a moth is asleep on your hand.",
    omen_rules=[R(P, every(200), [fx("petals", "chirp")], chance=3000)],
    murmur="Are you a statue? No? Then you won't mind the moss. It's taken to you.",
    next="still_as_a_stone")

law("still_as_a_stone", "The Valley Thinks You're Scenery",
    "You stand still so much that the valley has filed you under landscape. Birds land beside you, nothing wild runs from you, green things grow half again as fast, and moss comes up wherever you linger.",
    "Self_", "Minor", 1, "stillness", "hourglass", ["idler"],
    feeds=[deed("Idle", None, 40), active("unwatched_grows")], gates=[G("Idle", None, 8)],
    mods=[M(PREY, "Fearful", "Sub", 25), M(BIRD, "Curious", "Add", 30), M(SAP, "Growth", "Add", 10)],
    dials=[D("GrowthRate", 150)],
    rules=[
        R(BIRD, sees(P), [goal("Seek", dur=200), fx("petals", "bird")], chance=2000, cd=1200),
        R(P, every(400), [setblock(rnear(2, GRASS), to("moss"))], when=[near(MOSS, 3, "Lt", 3)], chance=3000, cap=4, regen=2),
        R(GRASS, "RandomTick", [setblock("Here", to("daisy"))], when=[FAR_FROM_YOU, near(FLOWER, 3, "Lt", 2)], chance=300, cap=6, regen=3),
    ],
    omen="A fenhen settled beside your boot and tucked its head under its wing.",
    omen_rules=[R(BIRD, sees(P), [goal("Seek", dur=100)], chance=800, cd=2400)],
    murmur="A wren's been sitting on your hat for an hour. I didn't like to say.",
    replaces=["unwatched_grows"])

law("water_knows_you", "The Water Knows You",
    "You are in the water so often, swimming and cutting reeds, that it has stopped treating you as a visitor. You swim faster, water closes small cuts, fish school up behind you, and every pond is a clearer green.",
    "Self_", "Minor", 1, "water", "drop", ["explorer"],
    feeds=[deed("Swim"), deed("Harvest", blk("reed"), 300), deed("Harvest", blk("kelp"), 300), deed("Harvest", blk("lily"), 300)],
    mods=[M(FISH, "Curious", "Add", 30), M(FISH, "Fearful", "Sub", 25)],
    dials=[D("WaterTint", "0x5FB3A6")],
    rules=[
        R(blk("water"), touched(P), [modprop("Other", "Swimming", "Add", 30, 100), heal("Other", 1)], cd=100),
        R(FISH, sees(P), [goal("Follow", dur=300), fx("splash", "splash")], chance=3000, cd=600),
    ],
    omen="The fish scattered in a ring, then came back and followed you.",
    omen_rules=[R(FISH, sees(P), [goal("Follow", dur=100)], chance=1000, cd=1200)],
    murmur="You swim like something that lives in there. The fisher says the driftfish ask after you.")

law("you_are_what_you_eat", "Your Stomach Stopped Complaining",
    "You have eaten so much of whatever was to hand that your gut gave up arguing. Hunger comes on slower, raw food sits better, any meal mends you a little, and grazers treat you as one of their own.",
    "Self_", "Minor", 1, "appetite", "heart", ["hermit"],
    feeds=[deed("Eat", None, 1000)], gates=[G("Eat", None, 2)],
    mods=[M(S(IT, tag="raw"), "Edible", "Add", 10), M(S(IT, tag="raw"), "Toxic", "Sub", 20), M(S(CR, tag="grazer"), "Curious", "Add", 15)],
    dials=[D("HungerRate", 80)],
    rules=[R(P, ate(S()), [heal("Me", 2), fx("heal", "eat")], cd=200)],
    omen="You ate something raw and nothing happened. You waited. Still nothing.",
    omen_rules=[R(P, ate(S()), [fx("heal", "eat")], chance=3000)],
    murmur="I watched you eat a raw knobroot, skin and all. The woolbacks looked impressed.")

# =====================================================================================================================
HEADER = """\
// The laws of the base world: the 40 of docs/design/divergence.md section 9, the 10 opening ladder laws of
// docs/design/first-ten-minutes.md section 6, and 30 more. Notes, tuning and the stability argument: docs/build/laws.md.
// Checked by crates/ws-content/tests/laws_base.rs (real validator, budgets, limiters, coverage).
//
// How to read one:
//   "bind" in a selector, Drop or Spawn is replaced by whatever fed the law (a species, a block, an item, a belief's subject);
//   {s} / {ss} in texts are its name / plural. A law without "bind" is about the whole world.
//   feeds: pts_pct is percent of the deed's base points (divergence.md section 3). gates: recent deeds needed before it can ripen.
//   A law's `next` is what it grows into at full strength; the successor repeats what it keeps and lists the old key in `replaces`.
//   A bound law and its successors share one aspect, so the later stage also wins when it ripens on its own.
//   "bind.leaf" / "bind.sapling" are the leaves and sapling of a bound tree trunk (selectors only). {S} / {Ss} start a sentence.
//   Numbers are written for strength 60. kinds: 1 block, 2 creature, 4 villager, 8 player, 16 item, 32 spell, 14 living.
//   dirs: +X 1, -X 2, +Y 4, -Y 8, +Z 16, -Z 32 (51 = the four sides).
// Rules for adding one: every rule that makes, moves or removes something needs a limiter besides its budget (a player-paced trigger,
// a `Near .. Lt n` density test, a `c_` counter cap, or it must use up the cell it sits on). Omen rules may only use free effects and Emit.
[
"""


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


def main():
    keys = [l["key"] for l in LAWS]
    assert len(keys) == len(set(keys)), "duplicate key"
    by = {l["key"]: l for l in LAWS}
    for l in LAWS:
        if l["next"]:
            assert l["next"] in by, (l["key"], l["next"])
            assert l["key"] in by[l["next"]]["replaces"], (l["key"], "successor must replace it")
        for r in l["replaces"]: assert r in by, (l["key"], r)
    out, sec = HEADER, None
    for l in LAWS:
        if l["section"] != sec:
            sec = l["section"]
            out += f"\n// {'=' * 110}\n// {sec}\n// {'=' * 110}\n"
        out += emit_law(l)
    out += "]\n"
    open(sys.argv[1], "w").write(out)
    print(len(LAWS), "laws,", len(out), "bytes")
    from collections import Counter
    print(Counter(l["group"] for l in LAWS), Counter(l["tier"] for l in LAWS), Counter(l["wild"] for l in LAWS))
    print(Counter(t for l in LAWS for t in l["tags"]))


main()

"""Small helper the bestiary files were first written with. The .ron files are the truth now; rerunning overwrites them."""
import os
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'crates', 'ws-content', 'content')
PL, LIV, ANY = '(kinds: 8)', '(kinds: 14)', '()'
def q(v): return f'"{v}"'
def mod(who, p, op, v, dur): return f'ModProp(who: {who}, prop: {p}, op: {op}, v: {v}, dur: {dur})'
def me(p, op, v, dur): return mod('Me', p, op, v, dur)
def ot(p, op, v, dur): return mod('Other', p, op, v, dur)
def own(p, op, v, dur): return mod('Owner', p, op, v, dur)
def goal(g, dur, to='Other', who='Me'): return f'Goal(who: {who}, goal: {g}, toward: {to}, dur: {dur})'
def fx(f, s): return f'Fx(fx: "{f}", sound: "{s}")'
def drop(i, n=1): return f'Drop(item: "{i}", count: {n})'
def emit(s, r=10): return f'Emit(signal: "{s}", r: {r})'
def push(who, d, f): return f'Push(who: {who}, dir: {d}, force: {f})'
def hurt(who, n, k): return f'Damage(who: {who}, amount: {n}, kind: {k})'
def heal(who, n): return f'Heal(who: {who}, amount: {n})'
def flag(at, f, on='true'): return f'SetFlag(at: {at}, flag: {f}, on: {on})'
def ring(r, sel, m): return f'Ring(r: {r}, sel: {sel}, max: {m})'
def feel(r, mood, d): return f'Feel(at: Ring(r: {r}, sel: (kinds: 4), max: 8), mood: {mood}, delta: {d})'
def setb(at, to): return f'SetBlock(at: {at}, to: {to if to in ("Air", "Me") or to.startswith("Form") else "Id(" + q(to) + ")"})'
def cr(tag=None, id=None, need=None): return sel(2, tag, id, need)
def it(tag=None, id=None, need=None): return sel(16, tag, id, need)
def bl(tag=None, id=None, need=None): return sel(1, tag, id, need)
def sel(k, tag=None, id=None, need=None):
    s = f'(kinds: {k}'
    if id: s += f', id: "{id}"'
    if tag: s += f', tag: "{tag}"'
    if need: s += ', need: [' + ', '.join(f'({p}, {c}, {v})' for p, c, v in need) + ']'
    return s + ')'
def near(what, r, n=1, cmp='Ge'): return f'Near(what: {what}, r: {r}, cmp: {cmp}, n: {n})'
def hold(what, who='Other'): return f'Holding(who: {who}, what: {what})'
def aim(what): return f'Is(who: Target, sel: {what})'
def hp(cmp, pct, who='Me'): return f'Health(who: {who}, cmp: {cmp}, pct: {pct})'
def prop(who, p, cmp, v): return f'Prop(who: {who}, prop: {p}, cmp: {cmp}, v: {v})'
def light(cmp, v): return f'Light(cmp: {cmp}, v: {v})'
def sees(s): return f'Sees(what: {s})'
def every(t): return f'Every(ticks: {t})'
def touched(): return 'Used'  # the player's right click; ws-sim never raises Touched on a creature
def ate(s=PL): return f'Ate(what: {s})'
def sig(s): return f'Signal("{s}")'
def R(why, on, do, when=(), ch=0, cd=0, b=None):
    """`when`: conditions; one that starts with ! is inverted. `b` = (cap, regen)."""
    s = f'(on: {on}, '
    if isinstance(when, str): when = [when]
    if when: s += 'when: [' + ', '.join(f'(not: true, c: {w[1:]})' if w[0] == '!' else f'(c: {w})' for w in when) + '], '
    if isinstance(do, str): do = [do]
    if on.split('(')[0] in ('Every', 'DayPhase', 'Weather', 'RandomTick'):
        do = [d.replace('toward: Other', 'toward: Me').replace('goal: Follow', 'goal: Gather') if d.startswith('Goal(who: Me') else d for d in do]
        assert not any('Other' in d or 'Target' in d for d in list(do) + list(when)), (why, 'nobody is Other here')
    assert len(do) <= 4 and len(when) <= 4, why
    s += 'do: [' + ', '.join(do) + ']'
    if ch: s += f', chance: {ch}'
    if cd: s += f', cooldown: {cd}'
    if b: s += f', budget: (cap: {b[0]}, regen: {b[1]})'
    return ([why] if why else [], s + ')')
CS, MS = [], []
def C(key, name, plural, lore, note, tags, props, hp, dmg, look, body, drops, home, voice, rules, moves, habit):
    """look = base accent pattern contrast top; home = biomes weight gmin gmax ymin ymax lmin lmax [water|caves]; drops = 'item min-max pct, ...'"""
    p = ', '.join(props.split(', ')); l = look.split(); h = home.split()
    t = '(\n    ' + f'key: "{key}", name: "{name}", plural: "{plural}",\n    lore: "{lore}",\n    tags: [' + ', '.join(q(x) for x in tags.split()) + f'],\n    props: {{{p}}},\n    hp: {hp}, damage: {dmg},\n'
    t += f'    look: (base: 0x{l[0]}, accent: 0x{l[1]}, pattern: {l[2]}, contrast: {l[3]}' + (f', top: 0x{l[4]}' if len(l) > 4 else '') + f'),\n    body: ({body}),\n    drops: ['
    d = [x.split() for x in drops.split(', ')] if drops else []
    BL = blocks()
    t += ', '.join(f'(item: (kind: {"Block" if a in BL else "Item"}, key: "{a}"), min: {n.split("-")[0]}, max: {n.split("-")[1]}, chance_pct: {c})' for a, n, c in d) + '],\n'
    t += '    habitat: (biomes: [' + ('' if h[0] == '*' else ', '.join(q(x) for x in h[0].split(','))) + f'], weight: {h[1]}, group_min: {h[2]}, group_max: {h[3]}, y_min: {h[4]}, y_max: {h[5]}, light_min: {h[6]}, light_max: {h[7]}' + {'water': ', in_water: true', 'caves': ', in_caves: true'}.get(h[8] if len(h) > 8 else '', '') + f'),\n    voice: "{voice}",\n    rules: [\n'
    for why, r in rules:
        for w in why: t += f'        // {w}\n'
        t += f'        {r},\n'
    CS.append('// ' + note.replace('\n', '\n// ') + '\n' + t + '    ],\n),\n'); MS.append(f'Species(species: "{key}", moves: [' + ', '.join(q(m) for m in moves.split()) + f'], habit: {habit}),\n')
_B = None
def blocks():
    global _B
    if _B is None:
        import glob, re
        _B = set(); I = set()
        for d, s in (('blocks', _B), ('items', I)):
            for f in glob.glob(f'{ROOT}/{d}/*.ron'): s.update(re.findall(r'\(\s*key: "(\w+)"', open(f).read()))
        _B -= I
    return _B
def write(path, head, items, extra=''): open(f'{ROOT}/{path}', 'w').write(head + '[\n' + extra + ''.join(items) + ']\n')

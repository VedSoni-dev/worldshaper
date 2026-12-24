#!/usr/bin/env python3
"""Steps the contraptions of docs/build/machines.md, tick by tick, against the shipped block definitions.

    python3 docs/build/machines_check.py          (run from the repo root; exits 1 if a machine misbehaves)

This is NOT the engine. It is a small model of the parts of ws-sim the machines rest on, written from the source as
it stood on 2026-12-23 (second reading, after the engine gained the 6-tick first check and the re-hop): rules/engine.rs (event queue, deferred edits, on_change, Every, the rule bucket and the
48-unit section lane), rules/eval.rs (conditions, effects, costs) and natives.rs step_charge (hop, support check,
source feed). It parses crates/ws-content/content/blocks/*.ron itself, so the rules it runs are the shipped ones.
Left out: fatigue and runaway, the global bucket, fluids, fire, light, entities (scenarios say who is near).
Tick order per tick N: rule phase (last tick's events, Every, apply edits), then the charge natives.
If step_charge or on_change changes, change `step_charge` / `sync` here and run it again."""
import re, glob, sys
from collections import deque

# ---------------------------------------------------------------- RON subset parser
TOK = re.compile(r'\s*(?:(//[^\n]*)|("(?:[^"\\]|\\.)*")|(0x[0-9A-Fa-f]+|-?\d+)|([A-Za-z_][A-Za-z0-9_]*)|(.))')
def lex(s):
    out = []; i = 0
    while i < len(s):
        m = TOK.match(s, i)
        if not m: break
        i = m.end()
        if m.group(1): continue
        if m.group(2): out.append(('s', m.group(2)[1:-1]))
        elif m.group(3): out.append(('n', int(m.group(3), 0)))
        elif m.group(4): out.append(('i', m.group(4)))
        elif m.group(5) and m.group(5).strip(): out.append(('p', m.group(5)))
    return out
class P:
    def __init__(s, toks): s.t = toks; s.i = 0
    def peek(s): return s.t[s.i] if s.i < len(s.t) else ('e', None)
    def eat(s, v=None):
        t = s.t[s.i]; s.i += 1
        if v is not None and t[1] != v: raise SyntaxError(f'want {v} got {t} at {s.i}')
        return t
    def args(s, close):
        d, l = {}, []
        while s.peek()[1] != close:
            if s.peek()[0] == 'i' and s.t[s.i + 1] == ('p', ':'):
                k = s.eat()[1]; s.eat(':'); d[k] = s.value()
            else: l.append(s.value())
            if s.peek()[1] == ',': s.eat()
        s.eat(close)
        return d if d or not l else l
    def value(s):
        k, v = s.eat()
        if k in 'sn': return v
        if k == 'i':
            if v == 'true': return True
            if v == 'false': return False
            if s.peek() == ('p', '('): s.eat(); return (v, s.args(')'))
            return v
        if v == '(': return s.args(')')
        if v == '[':
            l = []
            while s.peek()[1] != ']':
                l.append(s.value())
                if s.peek()[1] == ',': s.eat()
            s.eat(']'); return l
        if v == '{':
            d = {}
            while s.peek()[1] != '}':
                kk = s.eat()[1]; s.eat(':'); d[kk] = s.value()
                if s.peek()[1] == ',': s.eat()
            s.eat('}'); return d
        raise SyntaxError(f'unexpected {v}')
def load_blocks(root):
    defs = {}
    for f in sorted(glob.glob(root + '/crates/ws-content/content/blocks/*.ron')):
        for d in P(lex(open(f).read())).value():
            d.setdefault('props', {}); d.setdefault('tags', []); d.setdefault('rules', []); d.setdefault('forms', [])
            d['forms'] = {a: b for a, b in d['forms']}
            defs[d['key']] = d
    return defs

# ---------------------------------------------------------------- engine model
DIRS = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]   # bit k = 1 << k
CMP = {'Lt': lambda a, b: a < b, 'Le': lambda a, b: a <= b, 'Eq': lambda a, b: a == b, 'Ge': lambda a, b: a >= b, 'Gt': lambda a, b: a > b}
def add(p, d): return (p[0] + d[0], p[1] + d[1], p[2] + d[2])
def trig_name(on): return on if isinstance(on, str) else on[0]
def cost(e):
    n, a = e
    ring = lambda w: (w[1].get('max', 1) if isinstance(w, tuple) and w[0] == 'Ring' else 1)
    if n in ('SetBlock', 'SetLevel'): return ring(a['at'])
    if n == 'SetFlag': return ring(a['at']) * (2 if a['flag'] == 'Burning' else 1)
    if n == 'Spread': return 2 * a['count']
    if n == 'Break': return 2 * ring(a['at'])
    if n == 'Spawn': return 8 * a['count']
    if n == 'Emit': return 1
    if n == 'Weather': return 50
    if n == 'Drop': return a['count']
    return 0

class Cell:
    __slots__ = ('b', 'lvl', 'fl')
    def __init__(s, b, lvl=0, fl=frozenset()): s.b, s.lvl, s.fl = b, lvl, frozenset(fl)
    def key(s): return (s.b, s.lvl, s.fl)
AIR = Cell('air')

class Sim:
    def __init__(s, defs, lane=True):
        s.defs = defs; s.w = {}; s.now = 0
        s.incoming = []; s.events = deque(); s.edits = []; s.inv = 0; s.changes = []
        s.hop = {}; s.chk = {}; s.src = {}          # wheels: pos -> due tick (a cell is queued at most once)
        s.every = {}                                 # pos -> phase offset (stands in for cell_key % t)
        s.cool = {}; s.buckets = {}; s.lane = 48.0; s.lane_on = lane
        s.spent = {}; s.denied = 0; s.log = []; s.weather = 'Clear'; s.phase_day = True; s.light = 15
        s.near = lambda pos, sel, r: 0               # entity counts are supplied by the scenario
        s.trace = False
    # -- world
    def cell(s, p): return s.w.get(p, AIR)
    def d(s, p): return s.defs.get(s.cell(p).b, {'props': {}, 'tags': [], 'rules': [], 'forms': {}})
    def prop(s, b, k): return s.defs.get(b, {}).get('props', {}).get(k, 0)
    def has_rule(s, b, t): return any(trig_name(r['on']) == t for r in s.defs.get(b, {}).get('rules', []))
    def put(s, p, b, lvl=0, fl=(), phase=0):
        old = s.cell(p); new = Cell(b, lvl, fl)
        if b == 'air': s.w.pop(p, None)
        else: s.w[p] = new
        s.every[p] = phase
        s.changes.append((p, old, new))
    def write(s, p, new):
        old = s.cell(p)
        if old.key() == new.key(): return False
        if new.b == 'air': s.w.pop(p, None)
        else: s.w[p] = new
        s.changes.append((p, old, new)); return True
    def stores_level(s, c): return not s.prop(c.b, 'Fluid') and not s.prop(c.b, 'Growth') and 'Burning' not in c.fl
    def push_wheel(s, wh, p, delay):
        if p not in wh: wh[p] = s.now + delay
    def due(s, wh):
        ps = sorted(p for p, t in wh.items() if t == s.now)
        for p in ps: del wh[p]
        return ps
    # -- engine.rs on_change
    def sync(s):
        ch, s.changes = s.changes, []
        for p, old, new in ch:
            changed = old.b != new.b
            if changed:
                for dd in DIRS:
                    q = add(p, dd)
                    if s.cell(q).b != 'air' and s.has_rule(s.cell(q).b, 'NeighborChanged'): s.incoming.append(('NeighborChanged', q, p))
            if new.b == 'air': continue
            if changed:
                if s.has_rule(new.b, 'Placed'): s.incoming.append(('Placed', p, None))
                if s.prop(new.b, 'Charged'): s.push_wheel(s.src, p, 10)
            of = frozenset() if changed else old.fl
            gained, lost = new.fl - of, of - new.fl
            if 'Charged' in gained: s.push_wheel(s.hop, p, 1); s.push_wheel(s.chk, p, 6)
            for f in sorted(gained):
                if s.has_rule(new.b, 'FlagSet') or s.has_rule(new.b, 'FlagCleared'): s.incoming.append(('FlagSet', p, None, f))
            for f in sorted(lost):
                if s.has_rule(new.b, 'FlagSet') or s.has_rule(new.b, 'FlagCleared'): s.incoming.append(('FlagCleared', p, None, f))
    # -- natives.rs step_charge
    def charged(s, n, rng):
        fl = n.fl | {'Charged'}
        return Cell(n.b, min(rng, s.prop(n.b, 'Conductive') // 5, 15) if s.stores_level(n) else n.lvl, fl)
    def lvl(s, c): return c.lvl if s.stores_level(c) else 0
    def step_charge(s):
        for p in s.due(s.hop):
            c = s.cell(p)
            if 'Charged' not in c.fl: continue
            rng = s.lvl(c)
            if rng <= 1: continue
            for dd in DIRS:
                q = add(p, dd); n = s.cell(q)
                if n.b == 'air' or 'Charged' in n.fl or not s.prop(n.b, 'Conductive'): continue
                s.write(q, s.charged(n, rng - 1))
        for p in s.due(s.chk):
            c = s.cell(p)
            if 'Charged' not in c.fl: continue
            mine = s.lvl(c)
            fed = bool(s.prop(c.b, 'Charged'))
            for dd in DIRS:
                n = s.cell(add(p, dd))
                if n.b != 'air' and (s.prop(n.b, 'Charged') or ('Charged' in n.fl and s.lvl(n) > mine)): fed = True
            if fed:
                s.push_wheel(s.chk, p, 6)
                # a live cell also charges conductors laid beside it later
                if mine > 1 and any(s.cell(add(p, dd)).b != 'air' and 'Charged' not in s.cell(add(p, dd)).fl and s.prop(s.cell(add(p, dd)).b, 'Conductive') for dd in DIRS): s.push_wheel(s.hop, p, 1)
            else: s.write(p, Cell(c.b, 0 if s.stores_level(c) else c.lvl, c.fl - {'Charged'}))
        for p in s.due(s.src):
            c = s.cell(p)
            if c.b == 'air' or not s.prop(c.b, 'Charged'): continue
            for dd in DIRS:
                q = add(p, dd); n = s.cell(q)
                if n.b == 'air' or 'Charged' in n.fl or s.prop(n.b, 'Conductive') < 5: continue
                s.write(q, s.charged(n, 15))
            s.push_wheel(s.src, p, 10)
        s.sync()
    # -- eval.rs
    def sel(s, sel, p):
        c = s.cell(p)
        if c.b == 'air': return False
        d = s.d(p)
        if sel.get('id') and sel['id'] != c.b: return False
        if sel.get('tag') and sel['tag'] not in d['tags']: return False
        return all(CMP[cm](d['props'].get(pr, 0), v) for pr, cm, v in sel.get('need', []))
    def cond(s, c, pos, other):
        n, a = c if isinstance(c, tuple) else (c, {})
        me = s.cell(pos)
        if n == 'Adjacent': return any((a['dirs'] == 0 or a['dirs'] & (1 << k)) and s.sel(a['what'], add(pos, dd)) for k, dd in enumerate(DIRS))
        if n == 'Flag': return a['flag'] in me.fl
        if n == 'Level': return CMP[a['cmp']](me.lvl, a['v'])
        if n == 'Is': return other is not None and s.sel(a['sel'], other)
        if n == 'Near': return CMP[a['cmp']](s.near(pos, a['what'], a['r']), a['n'])
        if n == 'Weather': return s.weather == a[0]
        if n == 'Phase': return (a[0] == 'Day') == s.phase_day
        if n == 'Light': return CMP[a['cmp']](s.light, a['v'])
        if n == 'Height': return CMP[a['cmp']](pos[1], a['y'])
        raise NotImplementedError(n)
    def charge(s, uid, rule, n):
        b = rule.get('budget', {}); cap, regen = b.get('cap', 8), b.get('regen', 4)
        acc, t = s.buckets.get(uid, (float(cap), s.now))
        acc = min(cap, acc + (s.now - t) * regen / 1200.0)
        s.buckets[uid] = (acc, s.now)
        need = min(n, cap)
        if acc < need or (s.lane_on and s.lane < min(n, 48)): s.denied += 1; return False
        s.buckets[uid] = (acc - need, s.now)
        if s.lane_on: s.lane -= min(n, 48)
        s.spent[uid] = s.spent.get(uid, 0) + n
        return True
    def where(s, at, pos, other):
        if at == 'Here': return [pos]
        if at == 'Above': return [add(pos, (0, 1, 0))]
        if at == 'Below': return [add(pos, (0, -1, 0))]
        if at == 'Other': return [other] if other else []
        if isinstance(at, tuple) and at[0] == 'Offset': return [add(pos, tuple(at[1]))]
        if isinstance(at, tuple) and at[0] in ('RandomNear', 'Ring'):
            r, mx = at[1]['r'], at[1].get('max', 1); out = []
            for dy in range(-r, r + 1):
                for dz in range(-r, r + 1):
                    for dx in range(-r, r + 1):
                        q = add(pos, (dx, dy, dz))
                        if q != pos and s.sel(at[1]['sel'], q) and len(out) < mx: out.append(q)
            return out
        raise NotImplementedError(at)
    def apply_op(s, cur, op):
        k = op[0]
        if k == 'block': return cur if op[1] == cur.b else Cell(op[1])
        if k == 'level': return Cell(cur.b, max(0, min(15, cur.lvl + op[1])), cur.fl)
        if k == 'flag':
            f, on = op[1], op[2]
            if f == 'Charged' and on:
                if cur.b == 'air' or 'Charged' in cur.fl: return cur
                return Cell(cur.b, min(s.prop(cur.b, 'Conductive') // 5, 15) if s.stores_level(cur) else cur.lvl, cur.fl | {'Charged'})
            if f == 'Charged' and not on:
                return Cell(cur.b, 0 if s.stores_level(cur) else cur.lvl, cur.fl - {'Charged'}) if 'Charged' in cur.fl else cur
            return cur if cur.b == 'air' else Cell(cur.b, cur.lvl, (cur.fl | {f}) if on else (cur.fl - {f}))
    def effect(s, e, pos, other, uid, rule):
        n, a = e
        if n == 'Fx':
            s.log.append((s.now, pos, 'fx', a['sound'])); return True
        if n == 'Emit':
            if not s.charge(uid, rule, 1): return False
            s.incoming.append(('Signal', None, pos, a['signal'], a['r'])); return True
        if n in ('SetBlock', 'SetFlag', 'SetLevel'):
            for q in s.where(a['at'], pos, other):
                cur = s.cell(q)
                if n == 'SetBlock':
                    to = a['to']
                    nb = 'air' if to == 'Air' else (s.d(q)['forms'].get(to[1][0], cur.b) if to[0] == 'Form' else to[1][0])
                    if nb == cur.b: continue
                    op = ('block', nb)
                elif n == 'SetFlag':
                    op = ('flag', a['flag'], a['on'])
                    if cur.b == 'air' or s.apply_op(cur, op).key() == cur.key(): continue
                else:
                    op = ('level', a['delta'])
                    if cur.b == 'air' or s.apply_op(cur, op).key() == cur.key(): continue
                if not s.charge(uid, rule, cost((n, a)) if not isinstance(a['at'], tuple) else 1): return False
                s.edits.append((q, len(s.edits), s.inv, op))
            return True
        if n == 'Break':
            for q in s.where(a['at'], pos, other):
                if not s.charge(uid, rule, 2): return False
                s.log.append((s.now, q, 'break', s.cell(q).b)); s.edits.append((q, len(s.edits), s.inv, ('block', 'air')))
            return True
        if n == 'Spread':
            left = a['count']; nb = a['to'][1][0]
            for k, dd in enumerate(DIRS):
                if a['dirs'] and not a['dirs'] & (1 << k): continue
                q = add(pos, dd)
                if s.cell(q).b != 'air' or not s.sel(a['into'], add(q, (0, -1, 0))): continue
                if not s.charge(uid, rule, 2): return False
                s.log.append((s.now, q, 'sow', nb)); s.edits.append((q, len(s.edits), s.inv, ('block', nb))); left -= 1
                if left == 0: break
            return True
        s.log.append((s.now, pos, n.lower(), a))   # Push, Spawn, Weather: recorded, cost charged
        c = cost(e)
        return s.charge(uid, rule, c) if c else True
    def fire(s, trig, pos, other=None, flag=None, sig=None):
        c = s.cell(pos)
        if c.b == 'air': return
        s.inv += 1
        for j, r in enumerate(s.defs[c.b]['rules']):
            on = r['on']
            if trig_name(on) != trig: continue
            if trig in ('FlagSet', 'FlagCleared') and on[1][0] != flag: continue
            if trig == 'Signal' and on[1][0] != sig: continue
            if trig == 'Every' and (s.now + s.every.get(pos, 0)) % on[1]['ticks'] != 0: continue
            uid = (c.b, j)
            if r.get('cooldown') and s.cool.get(uid, 0) > s.now: continue
            if r.get('chance', 10000) < 10000 and s.roll(pos, j) >= r['chance']: continue
            if any(s.cond(cd['c'], pos, other) == bool(cd.get('not')) for cd in r.get('when', [])): continue
            if r.get('cooldown'): s.cool[uid] = s.now + r['cooldown']
            if s.trace: print(f'   t{s.now} {c.b}@{pos} rule{j} on {trig}')
            denied = False
            for e in r['do']:
                if denied and cost(e) > 0: continue
                if not s.effect(e, pos, other, uid, r): denied = True
    def apply_edits(s):
        ed, s.edits = sorted(s.edits, key=lambda e: (e[0], e[1])), []
        i = 0
        while i < len(ed):
            p, first_inv = ed[i][0], ed[i][2]; cur = s.cell(p)
            while i < len(ed) and ed[i][0] == p:
                if ed[i][2] == first_inv: cur = s.apply_op(cur, ed[i][3])
                i += 1
            s.write(p, cur)
        s.sync()
    def roll(s, pos, j): return (hash((s.now, pos, j, 77)) * 2654435761 >> 7) % 10000
    def use(s, p): s.incoming.append(('Used', p, None))
    def poke(s, p): s.edits.append((p, 0, -1, ('flag', 'Charged', True)))   # like a spark prod: lands with this tick's edits
    def tick(s):
        s.now += 1
        s.lane = min(48.0, s.lane + 48 / 1200.0)
        s.sync()
        s.events.extend(s.incoming); s.incoming = []
        while s.events:
            ev = s.events.popleft()
            if ev[0] == 'Signal':
                _, _, src, sig, r = ev
                for p in sorted(s.w):
                    if p != src and max(abs(p[k] - src[k]) for k in range(3)) <= r and s.has_rule(s.cell(p).b, 'Signal'): s.fire('Signal', p, src, sig=sig)
            elif ev[0] in ('FlagSet', 'FlagCleared'): s.fire(ev[0], ev[1], flag=ev[3])
            else: s.fire(ev[0], ev[1], ev[2])
        for p in sorted(s.w):
            if s.has_rule(s.cell(p).b, 'Every'): s.fire('Every', p)
        s.apply_edits()
        s.step_charge()
    def run(s, n, watch=None):
        for _ in range(n):
            s.tick()
            if watch: watch(s)
    def on(s, p): return 'Charged' in s.cell(p).fl


# ---------------------------------------------------------------- scenarios
import os
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
D = load_blocks(ROOT)
FAIL = []
def check(ok, what):
    if not ok: FAIL.append(what); print('   !! FAILED:', what)
def line(s, a, b, blk='spark_wire'):
    for x in range(min(a[0], b[0]), max(a[0], b[0]) + 1):
        for y in range(min(a[1], b[1]), max(a[1], b[1]) + 1):
            for z in range(min(a[2], b[2]), max(a[2], b[2]) + 1): s.put((x, y, z), blk)
def changes(s, n, state):
    """Run n ticks and return [(tick, state)] each time state(s) changes."""
    ev = []
    def w(s):
        st = state(s)
        if not ev or ev[-1][1] != st: ev.append((s.now, st))
    s.run(n, w); return ev

def wire_and_pipes():
    print('1. A pulse on a wire. Beat post at x=0 on stone, sparkwire x=1..16, tone pipes on stone beside cells 0, 1, 5, 13, 14, 15.')
    s = Sim(D); s.put((0, 0, 0), 'stone'); s.put((0, 1, 0), 'beat_post'); line(s, (1, 1, 0), (16, 1, 0))
    for x in (0, 1, 5, 13, 14, 15): s.put((x, 1, 1), 'tone_pipe'); s.put((x, 0, 1), 'stone')
    s.run(100); N = s.now
    check(s.on((0, 1, 0)) and s.cell((0, 1, 0)).lvl == 15, 'post pulses at tick 100 with range 15')
    for k in range(1, 22):
        s.tick()
        if k in (1, 2, 9, 10, 11, 14, 15, 21): print('   N+%2d  %s' % (k, ''.join('#' if s.on((x, 1, 0)) else '.' for x in range(17))))
        if k == 14: check([s.cell((x, 1, 0)).lvl for x in (13, 14)] == [2, 1] and not s.on((15, 1, 0)), 'wire cell 14 is the last one charged')
    notes = [(t - N, p[0]) for t, p, k, v in s.log if k == 'fx' and v == 'voice_low']
    print('   pipes heard (tick after N, wire cell):', notes, ' cost:', sum(s.spent.values()), 'unit')
    check(notes == [(2, 0), (3, 1), (7, 5), (15, 13)], 'a pipe beside wire cell k sounds at N+k+2, k = 0..13')
    check(sum(s.spent.values()) == 1, 'one pulse costs one unit')

def clock():
    print('2. Clock. Beat post on stone with a stop lever (a bar grate on a twitch spring beside the post), then divided by two.')
    s = Sim(D); s.put((0, 0, 0), 'stone'); s.put((0, 1, 0), 'beat_post'); s.put((0, 0, 1), 'twitch_spring', phase=9); s.put((0, 1, 1), 'bar_grate')
    s.put((3, 0, 1), 'hand_lever'); line(s, (1, 0, 1), (2, 0, 1)); line(s, (1, 1, 0), (2, 1, 0))
    s.put((3, 1, 0), 'flip_spring'); s.put((3, 2, 0), 'glim_lamp'); s.put((3, 3, 0), 'spark_gap'); s.put((4, 3, 0), 'spark_wire')
    pulses = []
    def w(s):
        if s.on((0, 1, 0)) and not getattr(s, '_c', False): pulses.append(s.now)
        s._c = s.on((0, 1, 0))
    s.run(450, w); a = list(pulses); s.use((3, 0, 1))
    ev = []
    def w2(s):
        w(s); st = (s.cell((3, 2, 0)).b == 'glim_lamp_lit', s.cell((3, 3, 0)).b == 'spark_gap_closed', s.on((4, 3, 0)))
        if not ev or ev[-1][1] != st: ev.append((s.now, st))
    spent0 = sum(s.spent.values()); s.run(1200, w2); b = pulses[len(a):]; per_min = sum(s.spent.values()) - spent0
    s.use((3, 0, 1)); s.run(450, w); c = pulses[len(a) + len(b):]
    print('   lever up: pulses', a, '| lever down at 451: pulses', b[:5], '... | lever up at 1651: pulses', c)
    out = [t for t, st in ev if st[2]]; rises = [t for i, (t, st) in enumerate(ev) if st[2] and (i == 0 or not ev[i - 1][1][2])]
    print('   divided output goes live at', rises[:4], '-> period', rises[1] - rises[0], 'ticks;  cost in one minute:', per_min, 'units')
    check(a == [] and c == [] and b[:3] == [500, 600, 700], 'post runs only while the grate beside it is drawn')
    check(rises[1] - rises[0] == 200, 'flip spring halves the clock')
    check(per_min <= 40, 'clock plus divider stays under 48 units a minute')
    # the loop nobody should build
    s = Sim(D); s.put((0, 0, 0), 'sulk_spring', phase=11); s.put((0, 1, 0), 'spark_gap'); s.put((1, 1, 0), 'spark_wire'); s.put((1, 0, 0), 'spark_wire')
    tog = [t for t, _ in changes(s, 1200, lambda s: s.cell((0, 1, 0)).b)]
    win = [sum(1 for t in tog if a <= t < a + 200) for a in range(0, 1200, 200)]
    print('   bare sulk loop: period', tog[3] - tog[1], 'ticks, toggles per 10 s:', win, ' refused:', s.denied, ' lane left: %.1f of 48' % s.lane)
    check(tog[3] - tog[1] <= 12 and win[-1] < win[0] / 3 and s.lane < 2, 'the bare loop drains the section lane and is throttled')

def memory():
    print('3. Memory cell. Twitch spring (0,0,0), spark gap on it (0,1,0), latch pin on that (0,2,0). Set wire at y=0, reset wire at y=2, output wire at y=1.')
    s = Sim(D); s.put((0, 0, 0), 'twitch_spring'); s.put((0, 1, 0), 'spark_gap'); s.put((0, 2, 0), 'latch_pin')
    for x in (1, 2): s.put((x, 0, 0), 'spark_wire'); s.put((x, 2, 0), 'spark_wire')
    for x in (-1, -2, -3): s.put((x, 1, 0), 'spark_wire')
    st = lambda s: (s.on((1, 0, 0)), s.on((0, 0, 0)), s.cell((0, 1, 0)).b == 'spark_gap_closed', s.on((-1, 1, 0)), s.on((-3, 1, 0)), s.on((0, 2, 0)))
    s.run(5); s.poke((2, 0, 0)); T = s.now + 1
    for t, x in changes(s, 40, st): print('   S+%2d  set wire %d  twitch %d  gap closed %d  out %d%d  pin %d' % ((t - T,) + tuple(int(v) for v in x)))
    s.run(1200); check(st(s)[2] and st(s)[4] and sum(s.spent.values()) == 1, 'cell holds a 1 for a minute at no further cost')
    print('   one minute later: gap closed %d, out %d, total cost %d' % (st(s)[2], st(s)[4], sum(s.spent.values())))
    s.poke((2, 2, 0)); T = s.now + 1
    for t, x in changes(s, 40, st): print('   R+%2d  set wire %d  twitch %d  gap closed %d  out %d%d  pin %d' % ((t - T,) + tuple(int(v) for v in x)))
    s.run(1200); check(not st(s)[2] and not st(s)[1] and not st(s)[4] and sum(s.spent.values()) == 2, 'cell holds a 0 after reset, total cost 2')
    s.poke((2, 0, 0)); s.run(40); check(st(s)[2], 'cell can be set again')
    # relay: the same spring with a part between does not latch
    s = Sim(D); s.put((0, 1, 0), 'hand_lever'); line(s, (1, 1, 0), (2, 1, 0)); s.put((3, 1, 0), 'twitch_spring', phase=5); s.put((3, 2, 0), 'glim_lamp'); s.put((3, 3, 0), 'spark_gap'); line(s, (4, 3, 0), (5, 3, 0))
    s.run(20); s.use((0, 1, 0)); s.run(60); on = s.on((5, 3, 0)); s.use((0, 1, 0)); s.run(60)
    print('   relay (twitch, lamp, gap): output follows the lever: on %d, then off %d' % (on, s.on((5, 3, 0))))
    check(on and not s.on((5, 3, 0)) and s.cell((3, 3, 0)).b == 'spark_gap', 'a part between spring and gap makes a relay, not a latch')
    # NOT
    s = Sim(D); s.put((0, 1, 0), 'hand_lever'); line(s, (1, 1, 0), (3, 1, 0)); s.put((4, 1, 0), 'sulk_spring', phase=37); s.put((4, 2, 0), 'spark_gap'); line(s, (5, 2, 0), (6, 2, 0))
    s.run(60); a = s.on((6, 2, 0)); s.use((0, 1, 0)); s.run(80); b = s.on((6, 2, 0)); s.use((0, 1, 0)); s.run(80); c = s.on((6, 2, 0))
    print('   inverter (sulk, gap): lever up -> out %d, down -> out %d, up -> out %d' % (a, b, c)); check((a, b, c) == (True, False, True), 'sulk spring with a gap is NOT')

def farm():
    print('4. Automatic farm. 5x5 tilled plot, drills at (1,1) (3,1) (1,3) (3,3), reaper at (2,2), beat post on glass at (2,0), wire overhead.')
    s = Sim(D); crops = [(0, 1), (2, 1), (1, 0), (1, 2), (4, 1), (3, 0), (3, 2), (0, 3), (2, 3), (1, 4), (4, 3), (3, 4)]
    for x in range(5):
        for z in range(5): s.put((x, 0, z), 'tilled_soil')
    s.put((2, 0, 0), 'clearpane'); s.put((2, 1, 0), 'beat_post')
    for x, z in [(1, 1), (3, 1), (1, 3), (3, 3)]: s.put((x, 1, z), 'seed_drill')
    s.put((2, 1, 2), 'reaper_arm')
    for c in [(2, 2, 0), (2, 2, 1), (2, 2, 2), (2, 2, 3), (1, 2, 1), (3, 2, 1), (1, 2, 3), (3, 2, 3)]: s.put(c, 'spark_wire')
    count = lambda b: sum(1 for x, z in crops if s.cell((x, 1, z)).b == b)
    hist = []
    while count('hullgrain_crop') < 12 and len(hist) < 60: s.run(600); hist.append(count('hullgrain_crop'))
    print('   bare plot: cells sown after each 30 s pulse:', hist, ' cost:', dict(s.spent))
    check(hist[-1] == 12 and len(hist) <= 30, 'the drills fill all twelve cells')
    for x, z in crops: s.put((x, 1, z), 'hullgrain_ripe')
    s.spent.clear(); h = []
    for _ in range(8): s.run(600); h.append((count('hullgrain_ripe'), count('hullgrain_crop')))
    total = sum(s.spent.values())
    print('   all twelve ripe: (ripe left, resown) after each pulse:', h)
    print('   that harvest and resow: %d units in 4 minutes (%.1f a minute), refused %d' % (total, total / 4, s.denied))
    check(h[2][0] == 0 and h[-1][1] == 12 and s.denied == 0 and total / 4 < 48, 'harvest in three pulses, resown, inside the lane')

def gate():
    print('5. Wolf-proof gate. Bars open only for folk AND NOT wolf; each source keeps its own wire.')
    def build(ward_phase=7):
        s = Sim(D); s.who = {'wolf': False, 'folk': False}
        s.near = lambda pos, sel, r: int(s.who['wolf']) if sel.get('kinds') == 2 else int(s.who['folk'])
        s.put((0, 2, 0), 'folk_knocker'); line(s, (1, 2, 0), (2, 2, 0)); s.put((3, 2, 0), 'sulk_spring', phase=1); s.put((3, 3, 0), 'spark_gap')
        line(s, (4, 3, 0), (4, 3, 1)); line(s, (4, 2, 1), (4, 2, 2))
        s.put((2, 2, 4), 'fang_ward', phase=ward_phase); line(s, (3, 2, 4), (5, 2, 4)); s.put((5, 2, 3), 'spark_wire')
        s.put((5, 2, 2), 'sulk_spring', phase=2); s.put((5, 3, 2), 'spark_gap'); line(s, (6, 3, 2), (8, 3, 2))
        for x in (7, 8): s.put((x, 4, 2), 'twitch_spring', phase=4 + x); s.put((x, 5, 2), 'bar_grate'); s.put((x, 6, 2), 'bar_grate')
        return s
    bars = lambda s: [s.cell((x, y, 2)).b == 'bar_grate_drawn' for x in (7, 8) for y in (5, 6)]
    s = build(); s.run(100); ok = True
    for f, wv in [(1, 0), (1, 1), (0, 1), (0, 0), (1, 0), (0, 0), (0, 1), (1, 1), (1, 0), (0, 0)]:
        s.who['folk'], s.who['wolf'] = bool(f), bool(wv); mark = s.now
        ev = changes(s, 200, lambda s: tuple(bars(s)))
        b = bars(s); good = all(b) == (bool(f) and not wv) and any(b) == all(b); ok &= good
        print('   folk %d wolf %d -> bars %s, settled %2d ticks after the change' % (f, wv, 'OPEN' if all(b) else 'shut', (ev[-1][0] - mark) if len(ev) > 1 else 0))
    print('   ten changes cost', sum(s.spent.values()), 'units, refused', s.denied)
    check(ok and s.denied == 0, 'gate truth table holds through every order of arrivals')
    worst = 0
    for ph in range(20):
        s = build(ph); s.who['folk'] = True; s.run(200); s.who['wolf'] = True; n = 0
        while any(bars(s)) and n < 300: s.tick(); n += 1
        worst = max(worst, n)
    print('   an open gate is fully shut at most', worst, 'ticks after a wolf comes within 8 m of the ward')
    check(worst <= 45, 'gate shuts within 45 ticks')

def music():
    print('6. Music machine. Beat post on stone, a 13-cell comb, a spark riser to a second comb; eight notes and two drum beats.')
    s = Sim(D); s.put((0, 0, 0), 'stone'); s.put((0, 1, 0), 'beat_post'); line(s, (1, 1, 0), (13, 1, 0))
    seat = {'low': 'stone', 'mid': 'plank', 'high': 'clearpane', 'bell': 'spark_gap', 'thump': 'wool'}
    def pipe(p, n): s.put(p, 'tone_pipe'); s.put((p[0], p[1] - 1, p[2]), seat[n])
    for k, n in [(0, 'low'), (4, 'mid'), (8, 'high'), (12, 'mid')]: pipe((k, 1, -1), n)
    for k in (0, 8): pipe((k, 1, 1), 'thump')
    s.put((13, 1, 1), 'pulse_riser'); line(s, (13, 2, 1), (13, 2, 14))
    for k, n in [(1, 'low'), (5, 'high'), (9, 'high'), (13, 'bell')]: pipe((14, 2, 1 + k), n)
    s.run(100); N = s.now; s.run(60)
    heard = [(t - N, v) for t, p, k, v in s.log if k == 'fx' and v != 'click' and t >= N]
    print('   heard (ticks after the post nods):', heard); print('   cost per play:', dict(s.spent))
    check([t for t, v in heard if v != 'thunk'] == [2, 6, 10, 14, 18, 22, 26, 30] and sum(s.spent.values()) == 2, 'eight notes four ticks apart for two units')

def battery():
    print('7. Lightning battery. Spire on a hill, wire down to a funnel, four crocks under it, a bus wire beside them, lamp at the far end.')
    s = Sim(D); s.put((2, 110, 0), 'storm_spire'); line(s, (2, 105, 0), (2, 109, 0)); s.put((2, 104, 0), 'storm_funnel')
    for x in range(1, 5): s.put((x, 103, 0), 'strike_crock')
    line(s, (1, 103, 1), (8, 103, 1)); s.put((9, 103, 1), 'twitch_spring', phase=3); s.put((9, 104, 1), 'glim_lamp')
    kinds = lambda: [s.cell((x, 103, 0)).b.replace('strike_crock', 'crock') for x in range(1, 5)]
    s.poke((2, 110, 0)); s.run(120); check(kinds().count('crock_full') == 0, 'a spark in clear weather fills nothing')
    s.weather = 'Storm'; t0 = s.now; fills = []
    while kinds().count('crock_full') < 4 and s.now - t0 < 40000:      # the spire's own rule: one try in ten every 100 ticks
        n = kinds().count('crock_full'); s.tick()
        if kinds().count('crock_full') > n: fills.append(s.now - t0)
    print('   storm: crocks filled at ticks', fills, ' cost:', dict(s.spent))
    check(len(fills) == 4 and s.spent[('storm_funnel', 0)] == 4 and s.spent[('storm_spire', 0)] == 4, 'four strikes fill four crocks, two units a strike')
    s.weather = 'Clear'; s.spent.clear(); s.use((1, 103, 0)); T = s.now + 1
    ev = changes(s, 13500, lambda s: (tuple(k.split(':')[0] for k in kinds()), s.on((8, 103, 1)), s.cell((9, 104, 1)).b == 'glim_lamp_lit'))
    for t, (k, out, lamp) in ev: print('   T+%5d  %-44s bus %d  lamp %d' % (t - T, ' '.join(k), out, lamp))
    lit = [t - T for t, x in ev if x[2]]; dark = [t - T for t, x in ev if not x[2] and t - T > 100]
    total = sum(s.spent.values())
    print('   lamp lit from T+%d to T+%d without a flicker; discharge cost %d units = %.1f a minute' % (lit[0], dark[0], total, total / (dark[0] / 1200)))
    check(len(dark) == 1 and dark[0] > 12000 and all(x[1] for t, x in ev if 30 < t - T < dark[0] - 10), 'four crocks light the lamp for over ten minutes with no gap at the handovers')

def small_parts():
    print('8. Delay parts.')
    for ph in (0, 50, 99):
        s = Sim(D); s.put((0, 1, 0), 'hand_lever'); line(s, (1, 1, 0), (2, 1, 0)); s.put((3, 1, 0), 'dawdle_spring', phase=ph); s.put((3, 2, 0), 'glim_lamp')
        s.run(30); s.use((0, 1, 0)); s.run(60); lit = s.cell((3, 2, 0)).b == 'glim_lamp_lit'; s.use((0, 1, 0)); off = s.now + 1
        ev = changes(s, 320, lambda s: s.cell((3, 2, 0)).b); hold = ev[-1][0] - off
        print('   dawdle spring at phase %2d holds its lamp %3d ticks after the lever goes up' % (ph, hold)); check(lit and 100 <= hold <= 210, 'dawdle holds 5 to 10 s')
    s = Sim(D); s.put((0, 1, 0), 'hand_lever'); line(s, (1, 1, 0), (2, 1, 0)); s.put((3, 1, 0), 'echo_coil'); line(s, (3, 3, 0), (5, 3, 0))
    s.run(10); s.use((0, 1, 0)); s.run(50); s.use((0, 1, 0)); off = s.now + 1
    ev = changes(s, 60, lambda s: s.on((3, 3, 0))); fired = [t - off for t, x in ev if x]
    s.poke((2, 1, 0)); p = s.now + 1; ev = changes(s, 60, lambda s: s.on((3, 3, 0))); fired2 = [t - p for t, x in ev if x]
    print('   echo coil: fires', fired, 'ticks after a level drops; a pulse comes out', fired2, 'ticks after it went in; cost', s.spent.get(('echo_coil', 0)), 'for the two')
    check(len(fired) == 1 and fired2 == [8], 'echo coil fires once per falling edge')

def knock_door():
    print('9. Knock-knock door. Stone A sets a memory cell; the cell draws a valve grate; stone B only gets through its riser while that grate is drawn; stone D forgets everything.')
    def build():
        s = Sim(D)
        s.put((0, 0, 0), 'knock_stone'); s.put((1, 0, 0), 'spark_wire')                                  # A
        s.put((2, 0, 0), 'twitch_spring'); s.put((2, 1, 0), 'spark_gap'); s.put((2, 2, 0), 'latch_pin')     # cell 1
        line(s, (3, 1, 0), (4, 1, 0)); s.put((5, 1, 0), 'twitch_spring', phase=13); s.put((5, 2, 0), 'bar_grate')  # valve
        s.put((5, 2, 1), 'pulse_riser'); s.put((6, 2, 1), 'spark_wire'); s.put((7, 2, 1), 'knock_stone')   # B
        line(s, (5, 3, 1), (5, 3, 3)); s.put((5, 3, 4), 'twitch_spring'); s.put((5, 4, 4), 'spark_gap'); s.put((5, 5, 4), 'latch_pin')   # cell 2 = the door
        line(s, (6, 4, 4), (7, 4, 4)); s.put((8, 4, 4), 'twitch_spring', phase=29); s.put((8, 5, 4), 'bar_grate'); s.put((8, 6, 4), 'bar_grate')
        for c in [(1, 2, 0), (1, 2, 1), (1, 2, 2), (1, 2, 3), (1, 2, 4), (1, 3, 4), (1, 4, 4), (1, 5, 4), (2, 5, 4), (3, 5, 4), (4, 5, 4)]: s.put(c, 'spark_wire')
        s.put((0, 2, 2), 'knock_stone')                                                                    # D
        return s
    A, B, Dd = (0, 0, 0), (7, 2, 1), (0, 2, 2)
    door = lambda s: s.cell((8, 5, 4)).b == 'bar_grate_drawn' and s.cell((8, 6, 4)).b == 'bar_grate_drawn'
    def play(seq):
        s = build(); s.run(250)
        for k in seq: s.use({'A': A, 'B': B, 'D': Dd}[k]); s.run(60)
        return door(s), sum(s.spent.values()), s.denied
    for seq, want in [('AB', True), ('B', False), ('BA', False), ('BAB', True), ('ADB', False), ('ABD', False), ('ABDB', False), ('ABDAB', True), ('AAB', True), ('DDB', False)]:
        got, spent, denied = play(seq)
        print('   knocks %-6s -> door %s  (%d units)' % (seq, 'OPEN' if got else 'shut', spent)); check(got == want and denied == 0, 'knock-knock door, knocks ' + seq)

def new_parts():
    print('10. Round-two parts.')
    s = Sim(D); line(s, (0, 1, 0), (1, 1, 0)); s.put((2, 1, 0), 'toss_coil'); line(s, (2, 2, 0), (3, 2, 0)); n = 0
    for _ in range(200):
        s.poke((0, 1, 0)); seen = False
        for _ in range(30): s.tick(); seen |= s.on((3, 2, 0))
        n += seen
    print('   toss coil: %d of 200 sparks passed' % n); check(70 <= n <= 130, 'toss coil passes about half')
    # truth seat: folk knocker -> wire -> toss coil -> wire on its head -> dawdle spring under a kick plate, bell on the wire
    s = Sim(D); folk = [False]; s.near = lambda pos, sel, r: int(folk[0]) if sel.get('kinds') == 12 else 0
    s.put((3, 0, 1), 'folk_knocker'); s.put((2, 0, 1), 'spark_wire'); s.put((2, 0, 0), 'toss_coil'); s.put((2, 1, 0), 'spark_wire')
    s.put((3, 1, 0), 'dawdle_spring', phase=17); s.put((3, 2, 0), 'kick_plate'); s.put((2, 2, 0), 'clapper_bell')
    s.run(50); liar = 0; holds = []
    for visit in range(40):
        folk[0] = True; t0 = s.now; s.run(60); cocked = s.cell((3, 2, 0)).b == 'kick_plate_cocked'; liar += cocked
        folk[0] = False
        if cocked: ev = changes(s, 400, lambda s: s.cell((3, 2, 0)).b); holds.append(ev[-1][0] - t0)
        else: s.run(400)
        check(s.cell((3, 2, 0)).b == 'kick_plate', 'truth seat uncocks after each verdict')
    bells = sum(1 for t, p, k, v in s.log if k == 'fx' and v == 'bell')
    print('   truth seat: 40 sitters, %d called liars (bell rang %d times); the plate stays cocked %d to %d ticks; %.1f units a sitter' % (liar, bells, min(holds), max(holds), sum(s.spent.values()) / 40))
    check(10 <= liar <= 30 and bells == liar, 'truth seat condemns about half and rings for each')
    # pantry alarm: tray (food beside soil) -> wire -> sulk + gap -> wire -> bell
    s = Sim(D); here = [True]; s.near = lambda pos, sel, r: int(here[0]) if sel.get('kinds') == 16 else 0
    s.put((1, 1, 1), 'tally_tray'); s.put((1, 1, 0), 'loam'); line(s, (2, 1, 1), (3, 1, 1)); s.put((4, 1, 1), 'sulk_spring'); s.put((4, 2, 1), 'spark_gap'); line(s, (5, 2, 1), (6, 2, 1)); s.put((7, 2, 1), 'clapper_bell')
    s.run(400); armed = s.cell((1, 1, 1)).b == 'tally_tray_laden' and s.cell((4, 2, 1)).b == 'spark_gap'
    s.log.clear(); here[0] = False; t0 = s.now; s.run(300); bells = [t - t0 for t, p, k, v in s.log if k == 'fx' and v == 'bell']
    print('   pantry alarm: armed %d; bell rings %s ticks after the food goes' % (armed, bells)); check(armed and len(bells) == 1, 'pantry alarm rings once')
    # wolf doorbell: ward -> wire -> bell, and a two-pipe chime
    s = Sim(D); wolf = [False]; s.near = lambda pos, sel, r: int(wolf[0]) if sel.get('kinds') == 2 else 0
    s.put((0, 1, 0), 'fang_ward'); line(s, (1, 1, 0), (5, 1, 0)); s.put((1, 2, 0), 'clapper_bell')
    for x, seat in ((2, 'clearpane'), (5, 'stone')): s.put((x, 1, 1), 'tone_pipe'); s.put((x, 0, 1), seat)
    s.run(100); wolf[0] = True; t0 = s.now; s.run(200); wolf[0] = False; s.run(100)
    heard = [(t - t0, v) for t, p, k, v in s.log if k == 'fx' and v in ('bell', 'voice_high', 'voice_low')]
    print('   wolf doorbell: heard', heard, ' cost', sum(s.spent.values())); check([v for _, v in heard] == ['bell', 'voice_high', 'voice_low'], 'wolf doorbell rings once per wolf: bell, ding, dong')

if __name__ == '__main__':
    print(len(D), 'blocks parsed,', sum(1 for k in D if 'machine' in D[k]['tags']), 'of them machines\n')
    for f in (wire_and_pipes, clock, memory, farm, gate, music, battery, small_parts, knock_door, new_parts): f(); print()
    print('ALL MACHINES WORK' if not FAIL else '%d FAILED: %s' % (len(FAIL), FAIL))
    sys.exit(1 if FAIL else 0)

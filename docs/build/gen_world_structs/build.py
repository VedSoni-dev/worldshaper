#!/usr/bin/env python3
"""Wild structures: build.py <repo> check [n] | density | write | text <key> [layers] | xsec <key> <x> | zsec <key> <z> | sheet <part or keys> [""|cut|yN|zN] [px] [cols]
Recipes live in part_a..part_e.py (one function per structure, with its spawn rule in the decorator). Pictures go to $WS_STRUCT_OUT or /tmp/ws_structs."""
import sys, os, importlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib, loot
from lore import LORE
repo = sys.argv[1]; cmd = sys.argv[2] if len(sys.argv) > 2 else 'check'
lib.load_blocks(repo + '/crates/ws-content/content/blocks/base.ron')
PARTS = {}
for name in ('part_a', 'part_b', 'part_c', 'part_d', 'part_e', 'part_f', 'part_g', 'part_h'):
    try: m = importlib.import_module(name)
    except ModuleNotFoundError as e:
        if e.name != name: raise
        continue
    PARTS[name] = [(fn(), sp, sp.get('file') or getattr(m, 'FILE', 'world')) for fn, sp in m.WORLD]
    for s_, _, _ in PARTS[name]:
        if s_.key in ('kings_barrow', 'twins_barrow', 'honey_barrow', 'turf_dugout', 'floating_shrine'):      # no bare earth on the steps of a mound
            for y in range(s_.sink + 1, s_.sy):
                for z in range(s_.sz):
                    for x in range(s_.sx):
                        if s_.g[y][z][x] == 'loam' and (y + 1 == s_.sy or s_.g[y + 1][z][x] is None): s_.g[y][z][x] = 'meadow_turf'
ALL = [x for p in PARTS.values() for x in p]
for s_, _, _ in ALL:
    s_.lore = LORE.get(s_.key, s_.story)
    assert len(s_.lore) <= 240, (s_.key, len(s_.lore))
CONTENT = repo + '/crates/ws-content/content'
def table_of(s_):
    for k in [s_.key] + list(reversed(s_.tags)):
        if k in loot.T: return k
    return None
# Biomes added by the content swarm inherit the finds of the base biome they resemble.
KIN = {'paleleaf_wood': ['blossom_terraces', 'amber_grove', 'whorl_wood', 'fig_jungle', 'inverted_forest'], 'pinehold': ['mistwood', 'heather_moor'], 'fen': ['black_mire', 'lantern_marsh'],
       'dry_steppe': ['flatcrown_veldt', 'chalk_downs', 'ember_steppe', 'bone_orchard'], 'saltflat': ['glass_dunes', 'stranded_reef'], 'highcrag': ['sky_meadow', 'singing_mesa'],
       'snowfell': ['rime_spires', 'lichen_barrens'], 'shore': ['palm_strand']}
def widen(bs):
    out = [b for b in bs if b != 'home_valley']
    for b in list(out):
        for k in KIN.get(b, []):
            if k not in out: out.append(k)
    return out
out = os.environ.get('WS_STRUCT_OUT', '/tmp/ws_structs')

if cmd == 'density':
    import collections
    d = collections.defaultdict(float); n = collections.defaultdict(int)
    for s_, sp, f in ALL:
        bs = widen(sp['biomes']) or ['(any)']
        for b in bs: d[(b, bool(sp.get('underground')))] += 1e6 * sp['chance'] / 100.0 / sp['spacing'] ** 2; n[(b, bool(sp.get('underground')))] += 1
    for k in sorted(d): print("%-18s %s  rules %2d  per km2 %5.1f" % (k[0], 'under' if k[1] else 'surf ', n[k], d[k]))
if cmd == 'check':
    keys = set()
    for s, sp, f in ALL:
        assert s.key not in keys, s.key; keys.add(s.key)
        n = sum(1 for lay in s.g for r in lay for b in r if b not in (None, 'air'))
        pr = lib.check(s)
        print("%-26s %2dx%2dx%2d sink %2d blocks %5d %s" % (s.key, s.sx, s.sy, s.sz, s.sink, n, "" if not pr else "  !! %d" % len(pr)))
        for p in pr[:int(sys.argv[3]) if len(sys.argv) > 3 else 6]: print("      " + p)
        pk = lib.pockets(s)
        closed = [(n, c) for n, c, e in pk if not e]
        if closed: print("      sealed pockets:", closed[:8])
    print(len(ALL), "structures")
    L, bad = loot.ron(CONTENT)
    for b in bad: print("loot:", b)
    for s_, _, _ in ALL:
        crates = sum(1 for lay in s_.g for r in lay for b in r if b and lib.BLOCKS.get(b, {}).get('role') == 'Crate')
        tb = table_of(s_)
        if crates and tb in (None, 'find'): print("loot: %s has %d crates and only the table %s" % (s_.key, crates, tb))
        if 'leaf' in s_.tags and sum(1 for lay in s_.g for r in lay for b in r if b == 'strongbox') != 1: print("story: %s needs exactly one strongbox" % s_.key)
        if 'dungeon' in s_.tags and (s_.key + '_relic' not in loot.T or not crates): print("loot: dungeon %s has no relic or no crate" % s_.key)
elif cmd == 'sheet':
    part = sys.argv[3]; items = PARTS[part] if part in PARTS else [x for x in ALL if x[0].key in part.split(',')]
    cutmode = sys.argv[4] if len(sys.argv) > 4 else ''
    u = int(sys.argv[5]) if len(sys.argv) > 5 else 4
    os.makedirs(out, exist_ok=True); pics = []
    for s, sp, f in items:
        if cutmode == 'cut': pics.append(lib.iso(s, u, cut=s.sz // 2))
        elif cutmode.startswith('y'): pics.append(lib.iso(s, u, ycut=int(cutmode[1:])))
        elif cutmode.startswith('z'): pics.append(lib.iso(s, u, cut=int(cutmode[1:])))
        else: pics.append(lib.iso(s, u))
    cols = int(sys.argv[6]) if len(sys.argv) > 6 else 4
    lib.sheet(out + '/%s%s.png' % (part.split(',')[0], cutmode), pics, cols)
    print(out + '/%s%s.png' % (part.split(',')[0], cutmode), [s.key for s, _, _ in items])
elif cmd == 'text':
    s = [x[0] for x in ALL if x[0].key == sys.argv[3]][0]
    print(lib.text(s, [int(a) for a in sys.argv[4].split(',')] if len(sys.argv) > 4 else None))
elif cmd == 'write':
    base = repo + '/crates/ws-content/content/'
    heads = {'world': "// Finds of the wild: ruins, towers, camps, bridges, huts, houses of other villages, mills, wrecks, shrines, bones.\n",
             'dungeons': "// Places with a way down: tombs, vaults, halls, the buried clock, the library. Traps use the native behaviour of the blocks (docs/build/structures-world.md).\n"}
    note = "// Generated by docs/build/gen_world_structs/build.py (python3 docs/build/gen_world_structs/build.py . write): edit the recipes and rerun.\n// Layers bottom up; each layer is rows north to south, each row west to east. Unrotated, doors face south.\n[\n"
    for f in ('world', 'dungeons'):
        open(base + 'structures/%s.ron' % f, 'w').write(heads[f] + note + "\n".join(s.ron() for s, sp, ff in ALL if ff == f) + "\n]\n")
    LL, bad = loot.ron(CONTENT)
    assert not bad, bad
    open(base + 'loot/world.ron', 'w').write("// What crates hold the first time they are opened. A crate rolls the table named like its structure, else the one named like a tag of\n// the structure (last tag first). `<structure>_relic` is given whole, once, to the structure's chief crate. A Spell pick is a page: it is learned, not kept.\n// Generated by docs/build/gen_world_structs/loot.py.\n[\n" + "\n".join(LL) + "\n]\n")
    L = ["// Where the finds of structures/world.ron and structures/dungeons.ron appear. One candidate per spacing x spacing square, kept with chance_pct.",
         "// y_min / y_max = ground height (0 = any), or the floor depth range when underground. Sea level is 96.", "["]
    for s, sp, f in ALL:
        if sp.get('skip'): continue
        if not sp.get('unique'): sp['biomes'] = widen(sp['biomes'])
        e = '(structure: "%s"' % s.key
        if sp['biomes']: e += ', biomes: [%s]' % ", ".join('"%s"' % b for b in sp['biomes'])
        e += ', spacing: %d, chance_pct: %d' % (sp['spacing'], sp['chance'])
        if sp.get('y_min'): e += ', y_min: %d' % sp['y_min']
        if sp.get('y_max'): e += ', y_max: %d' % sp['y_max']
        if sp.get('underground'): e += ', underground: true'
        L.append(e + '),')
    open(base + 'structure_spawns/world.ron', 'w').write("\n".join(L) + "\n]\n")
    print("wrote", len(ALL))
if cmd == 'xsec':   # vertical slice at x: rows top down, columns north to south
    s = [x[0] for x in ALL if x[0].key == sys.argv[3]][0]; X = int(sys.argv[4]); inv = {v: k for k, v in lib.LEG.items()}
    for y in range(s.sy - 1, -1, -1): print("%2d %s" % (y, "".join('.' if s.g[y][z][X] is None else inv.get(s.g[y][z][X], '?') for z in range(s.sz))))
if cmd == 'zsec':   # vertical slice at z: rows top down, columns west to east
    s = [x[0] for x in ALL if x[0].key == sys.argv[3]][0]; Z = int(sys.argv[4]); inv = {v: k for k, v in lib.LEG.items()}
    for y in range(s.sy - 1, -1, -1): print("%2d %s" % (y, "".join('.' if s.g[y][Z][x] is None else inv.get(s.g[y][Z][x], '?') for x in range(s.sx))))

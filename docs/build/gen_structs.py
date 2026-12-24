#!/usr/bin/env python3
"""Builds content/structures/valley.ron and the placement tables of valley.rs from parametric building recipes."""
import sys
def CH(i): return chr(ord('a')+i-1) if i <= 26 else chr(ord('A')+i-27) if i <= 52 else chr(ord('0')+i-53)
class S:
    def __init__(s, key, name, sx, sy, sz, sink=0, tags=("built",), inset=0):
        s.key, s.name, s.sx, s.sy, s.sz, s.sink, s.tags, s.inset = key, name, sx, sy, sz, sink, tags, inset
        s.g = [[['.'] * sx for _ in range(sz)] for _ in range(sy)]; s.pal = ['air']; s.marks = {}
    def c(s, b):
        if b not in s.pal[1:]: s.pal.append(b)
        return CH(s.pal[1:].index(b) + 1)
    def set(s, x, y, z, b):
        if 0 <= x < s.sx and 0 <= y < s.sy and 0 <= z < s.sz: s.g[y][z][x] = '.' if b is None else s.c(b)
    def box(s, x0, y0, z0, x1, y1, z1, b):
        for y in range(y0, y1+1):
            for z in range(z0, z1+1):
                for x in range(x0, x1+1): s.set(x, y, z, b)
    def ring(s, x0, y0, z0, x1, y1, z1, b):
        for y in range(y0, y1+1):
            for z in range(z0, z1+1):
                for x in range(x0, x1+1):
                    if x in (x0, x1) or z in (z0, z1): s.set(x, y, z, b)
    def ron(s):
        L = ",\n    ".join("[" + ", ".join('"' + "".join(r) + '"' for r in lay) + "]" for lay in s.g)
        tags = ", ".join('"%s"' % t for t in s.tags); pal = ", ".join('"%s"' % p for p in s.pal)
        return '(key: "%s", name: "%s", tags: [%s], size: (%d, %d, %d), sink: %d, palette: [%s], layers: [\n    %s\n]),' % (s.key, s.name, tags, s.sx, s.sy, s.sz, s.sink, pal, L)

THATCH = ('thatch_stairs', 'thatch', 'thatch_slab')
REED = ('thatch_stairs', 'reed_thatch', 'thatch_slab')
PINE_SH = ('pine_shingles', 'pine_plank', 'pine_slab')
ELDER_SH = ('elder_shingles', 'elder_plank', 'elder_slab')
PALE_SH = ('paleleaf_shingles', 'paleleaf_plank', 'paleleaf_slab')
TILE = ('clay_rooftile', 'brick_tiles', 'clay_ridge')

def roof(s, X0, X1, Z0, Z1, y0, ridge, blocks, gable, clear=True):
    """Pitched roof over the wall rectangle with one block of overhang. ridge 'x' runs west-east (gables on the x ends),
    'z' runs north-south. Courses are stair blocks; the stamper turns each to rise towards the ridge."""
    stair, full, cap = blocks
    lo, hi = (Z0 - 1, Z1 + 1) if ridge == 'x' else (X0 - 1, X1 + 1)
    j = 0
    while lo + j <= hi - j:
        y, a, b = y0 + j, lo + j, hi - j
        if ridge == 'x':
            for z in range(a + 1, b):
                if j > 0:
                    if clear:
                        for x in range(X0 + 1, X1): s.set(x, y, z, 'air')
                    s.set(X0, y, z, gable); s.set(X1, y, z, gable)
            for x in range(X0 - 1, X1 + 2):
                for z in ((a,) if a == b else (a, b)): s.set(x, y, z, cap if a == b else stair)
        else:
            for x in range(a + 1, b):
                if j > 0:
                    if clear:
                        for z in range(Z0 + 1, Z1): s.set(x, y, z, 'air')
                    s.set(x, y, Z0, gable); s.set(x, y, Z1, gable)
            for z in range(Z0 - 1, Z1 + 2):
                for x in ((a,) if a == b else (a, b)): s.set(x, y, z, cap if a == b else stair)
        j += 1
    return y0 + j - 1

def house(key, name, W, D, wall_h=3, ridge='x', roofing=THATCH, base='cobble', wall='plaster_white', post='pine_beam', floor='pine_plank', pane='leaded_pane',
          door='pine_door', beds=1, bed='bed', cellar=False, chimney=None, porch=False, leanto=None, boxes=False, sign=False, furn=0, extra=None, tags=("built", "home"), wide_door=False):
    sink = 4 if cellar else 0
    m = 3 if (porch or leanto) else 1
    span = (D if ridge == 'x' else W) + 2
    s = S(key, name, W + 2 * m, sink + wall_h + (span + 1) // 2 + 2, D + 2 * m, sink, tags, inset=m); f = sink
    X0, X1, Z0, Z1 = m, m + W - 1, m, m + D - 1; mx, mz = X0 + W // 2, Z0 + D // 2
    s.box(X0, f, Z0, X1, f, Z1, floor); s.ring(X0, f, Z0, X1, f, Z1, base)
    for y in range(f + 1, f + wall_h + 1):
        s.box(X0 + 1, y, Z0 + 1, X1 - 1, y, Z1 - 1, 'air'); s.ring(X0, y, Z0, X1, y, Z1, base if y == f + 1 else wall)
        for (x, z) in ((X0, Z0), (X1, Z0), (X0, Z1), (X1, Z1)): s.set(x, y, z, post)
    top = roof(s, X0, X1, Z0, Z1, f + wall_h, ridge, roofing, wall)
    # windows: sides, back, and either side of the door
    side_z = (mz,) if chimney is None else (mz - 2, mz + 2)
    for z in side_z:
        if Z0 < z < Z1: s.set(X0, f + 2, z, pane); s.set(X1, f + 2, z, pane)
    for x in ((mx,) if W < 9 else (X0 + 2, X1 - 2)): s.set(x, f + 2, Z0, pane)
    fw = (mx - 2, mx + 2)
    for x in fw:
        s.set(x, f + 2, Z1, pane)
        if boxes: s.set(x, f + 1, Z1 + 1, 'flower_box')
    if ridge == 'z' and span >= 9: s.set(mx, f + wall_h + 2, Z1, pane); s.set(mx, f + wall_h + 2, Z0, pane)
    for x in ((mx, mx + 1) if wide_door else (mx,)): s.set(x, f + 1, Z1, door); s.set(x, f + 2, Z1, door)
    # hearth and chimney
    if chimney:
        cx = X0 if chimney == 'w' else X1
        for y in range(f + 1, top + 2): s.set(cx, y, mz, 'brick')
        s.set(cx + (1 if chimney == 'w' else -1), f + 1, mz, 'hearth')
    elif beds: s.set(mx, f + 1, Z0 + 1, 'hearth')
    if beds >= 1: s.set(X0 + 1, f + 1, Z0 + 1, bed); s.marks['bed'] = (X0 + 1, f + 1, Z0 + 1)
    if beds >= 2: s.set(X1 - 1, f + 1, Z0 + 1, bed); s.marks['bed2'] = (X1 - 1, f + 1, Z0 + 1)
    if beds:
        s.set(X0 + 1, f + 1, Z1 - 1, 'crate'); s.set(X1 - 1, f + 1, Z1 - 2, ('bench', 'table', 'loom', 'bench')[furn % 4])
        s.set(X1 - 1, f + 1, Z1 - 1, ('barrel', 'chair', 'clay_pot', 'shelf')[furn % 4])
        s.set(mx, f, mz, ('pine_plank', 'pine_plank', 'pine_plank', 'pine_plank')[furn % 4]); s.set(mx, f + 1, mz + 1, ('wool_rug', 'rug_red', 'hide_rug', 'rug_blue', 'reed_mat', 'rug_green')[furn % 6])
        # the chair set for nobody (story, docs/build/story.md): by the west wall with a place laid in front of it, in every home
        s.set(X0 + 1, f + 1, Z1 - 2, 'chair'); s.set(X0 + 2, f + 1, Z1 - 2, 'table'); s.marks['chair'] = (X0 + 1, f + 1, Z1 - 2)
    s.set(mx, f + wall_h, mz, 'lantern')
    s.marks['door'] = (mx, f + 1, Z1 + 1); s.marks['in'] = (mx, f + 1, mz)
    if porch:
        for x in (mx - 1, mx + 1 + (1 if wide_door else 0)):
            s.set(x, f + 1, Z1 + 2, 'pine_fence'); s.set(x, f + 2, Z1 + 2, 'pine_fence')
        for x in range(mx - 1, mx + 2 + (1 if wide_door else 0)):
            for z in (Z1 + 1, Z1 + 2):
                if s.g[f + 3][z][x] == '.': s.set(x, f + 3, z, roofing[2])
    if sign: s.set(mx + 1, f + 2, Z1 + 1, 'hanging_sign')
    if leanto:
        side, stuff = leanto
        xs = (X0 - 3, X0 - 2) if side == 'w' else (X1 + 2, X1 + 3); outer = xs[0] if side == 'w' else xs[1]
        for z in (mz - 1, Z1):
            s.set(outer, f + 1, z, 'pine_fence'); s.set(outer, f + 2, z, 'pine_fence')
        for z in range(mz - 1, Z1 + 1):
            for x in (xs[0], xs[1], X0 - 1 if side == 'w' else X1 + 1):
                if s.g[f + 3][z][x] == '.': s.set(x, f + 3, z, 'pine_slab')
        inner = xs[1] if side == 'w' else xs[0]
        for i, z in enumerate(range(mz, Z1)):
            s.set(inner, f + 1, z, stuff[i % len(stuff)])
            if i % 2 == 0 and stuff[0].endswith('_log'): s.set(inner, f + 2, z, stuff[0])
    if cellar:
        s.box(X0, 0, Z0, X1, 0, Z1, 'cobble')
        for y in (1, 2): s.ring(X0, y, Z0, X1, y, Z1, 'cobble'); s.box(X0 + 1, y, Z0 + 1, X1 - 1, y, Z1 - 1, 'air')
        for y in range(1, f + 1): s.set(X1 - 1, y, Z1 - 1, 'ladder')
        s.set(X0 + 1, 1, Z0 + 1, 'barrel'); s.set(X0 + 2, 1, Z0 + 1, 'crate'); s.set(X0 + 1, 2, Z0 + 1, 'crate'); s.set(X1 - 1, 2, Z0 + 1, 'torch')
        s.marks['cellar'] = (mx, 1, mz)
    if extra: extra(s, f, X0, X1, Z0, Z1, mx, mz)
    return s

def bakery_x(s, f, X0, X1, Z0, Z1, mx, mz):
    s.set(X1 - 1, f + 1, Z0 + 1, 'kiln'); s.set(X1 - 2, f + 1, Z0 + 1, 'bench'); s.set(X0 + 1, f + 1, Z0 + 2, 'grain_sack'); s.set(X0 + 1, f + 1, Z0 + 1, 'barrel')
    s.set(X0 + 1, f + 1, Z1 - 1, 'market_counter'); s.set(X0 + 2, f + 1, Z1 - 1, 'market_counter'); s.set(X0 + 1, f + 2, Z1 - 1, 'basket')
    for y in range(f + 2, f + 10): s.set(X1 - 1, y, Z0, 'dark_brick')
    s.set(mx - 1, f + 2, Z1 + 1, 'hanging_sign'); s.marks['work'] = (X1 - 2, f + 1, Z0 + 2)
def barn_x(s, f, X0, X1, Z0, Z1, mx, mz):
    for (x, z) in ((X0 + 1, Z0 + 1), (X0 + 2, Z0 + 1), (X0 + 1, Z0 + 2), (X1 - 1, Z0 + 1)): s.set(x, f + 1, z, 'hay_bale')
    s.set(X0 + 1, f + 2, Z0 + 1, 'hay_bale'); s.set(X1 - 1, f + 1, Z0 + 2, 'barrel'); s.set(X1 - 1, f + 1, Z1 - 1, 'bench'); s.set(X1 - 1, f + 1, Z1 - 2, 'grain_sack'); s.marks['work'] = (mx, f + 1, mz)
    s.set(mx, f + 5, Z1, 'air'); s.set(mx, f + 5, Z1 + 1, 'pine_beam')

def forge():
    W, D = 9, 7; s = S('wren_forge', 'Forge', W + 2, 10, D + 2, 0, ("built", "work"), inset=1); mx = 5
    s.box(1, 0, 1, W, 0, D, 'stone_tiles'); s.ring(1, 0, 1, W, 0, D, 'cobble')
    for y in (1, 2, 3):
        s.box(1, y, 1, W, y, D, 'air'); s.box(1, y, 1, W, y, 1, 'dark_brick')
        for (x, z) in ((1, 1), (W, 1), (1, D), (W, D), (1, 4), (W, 4)): s.set(x, y, z, 'dark_brick')
    for z in (2, 3, 5, 6): s.set(1, 1, z, 'cobble'); s.set(W, 1, z, 'cobble')
    top = roof(s, 1, W, 1, D, 3, 'x', TILE, 'dark_brick')
    for x in range(2, W):
        for y in range(4, top + 1):
            for z in range(2, D):
                if s.g[y][z][x] == '.': s.set(x, y, z, 'air')
    s.set(5, 1, 2, 'forge'); s.set(3, 1, 2, 'kiln'); s.set(7, 1, 2, 'bench'); s.set(8, 1, 5, 'barrel'); s.set(8, 1, 6, 'crate'); s.set(6, 1, 4, 'storm_lamp')
    for y in range(1, top + 3):
        for x in (5, 6): s.set(x, y, 1, 'brick')
    for (x, y, z) in ((2, 1, 5), (2, 1, 6), (3, 1, 6), (2, 2, 6)): s.set(x, y, z, 'pine_log')
    s.set(4, 3, 4, 'lantern'); s.set(3, 2, D + 1, 'hanging_sign')
    s.marks.update(door=(mx, 1, D + 1), work=(5, 1, 3), pile=(3, 1, 5), **{'in': (5, 1, 4)})
    return s

def bell_tower():
    s = S('wren_bell_tower', 'Bell tower', 5, 17, 5, 0, ("built", "bell"))
    s.box(0, 0, 0, 4, 0, 4, 'cobble')
    for y in range(1, 11):
        s.ring(0, y, 0, 4, y, 4, 'mossy_cobble' if y <= 2 else 'dressed_stone' if y <= 8 else 'half_timber'); s.box(1, y, 1, 3, y, 3, 'air')
        if y > 8:
            for (x, z) in ((0, 0), (4, 0), (0, 4), (4, 4)): s.set(x, y, z, 'pine_beam')
    for y in (1, 2): s.set(2, y, 4, 'air'); s.set(2, y, 0, 'air')
    for y in (5, 8): s.set(0, y, 2, 'leaded_pane'); s.set(4, y, 2, 'leaded_pane')
    s.box(0, 11, 0, 4, 11, 4, 'pine_plank')
    for y in range(1, 12): s.set(1, y, 1, 'ladder')
    # the open belfry: four posts, nothing between them but the bell
    for y in (12, 13, 14):
        s.box(0, y, 0, 4, y, 4, 'air')
        for (x, z) in ((0, 0), (4, 0), (0, 4), (4, 4)): s.set(x, y, z, 'pine_fence')
    s.set(2, 14, 2, 'gilt_trim'); s.set(2, 13, 2, 'bell')
    s.box(0, 15, 0, 4, 15, 4, 'thatch'); s.box(1, 16, 1, 3, 16, 3, 'thatch_slab'); s.set(2, 16, 2, 'thatch')
    s.marks.update(bell=(2, 13, 2), ringer=(2, 12, 3), door=(2, 1, 5), top=(2, 16, 2))
    return s

def shrine():
    s = S('wren_shrine', 'Shrine', 9, 8, 10, 0, ("built", "shrine"))
    s.box(0, 0, 0, 8, 0, 9, 'stone_tiles')
    for y in (1, 2, 3): s.ring(0, y, 0, 8, y, 8, 'dressed_stone' if y != 3 else 'carved_stone'); s.box(1, y, 1, 7, y, 7, 'air')
    for (x, z) in ((0, 0), (8, 0), (0, 8), (8, 8)):
        for y in (1, 2, 3): s.set(x, y, z, 'elder_beam')
    for x in (1, 7):
        for y in (1, 2, 3): s.set(x, y, 9, 'stone_pillar')
    for y in (1, 2): s.set(4, y, 8, 'elder_door')
    for (x, c) in ((2, 'stained_pane_blue'), (6, 'stained_pane_gold')): s.set(x, 2, 8, c); s.set(x, 2, 0, c)
    for (z, c) in ((3, 'stained_pane_red'), (5, 'stained_pane_green')): s.set(0, 2, z, c); s.set(8, 2, z, c)
    s.box(0, 4, 0, 8, 4, 9, 'dressed_stone'); s.ring(0, 4, 0, 8, 4, 9, 'stone_slab')
    s.ring(1, 5, 1, 7, 5, 7, 'stone_stairs'); s.box(2, 5, 2, 6, 5, 6, 'dressed_stone'); s.ring(2, 6, 2, 6, 6, 6, 'stone_stairs'); s.box(3, 6, 3, 5, 6, 5, 'carved_stone'); s.set(4, 7, 4, 'stone_slab')
    s.set(4, 1, 2, 'carved_stone'); s.set(4, 2, 2, 'shrine'); s.set(1, 1, 1, 'brazier'); s.set(7, 1, 1, 'brazier'); s.set(3, 1, 9, 'notice_board')
    for y in range(1, 5): s.set(7, y, 7, 'ladder')
    s.marks.update(door=(4, 1, 9), shrine=(4, 2, 2), kneel=(4, 1, 4), roof=(6, 5, 7))
    return s

def stall(key='wren_stall', name='Market stall', canopy=('striped_awning', 'wool_red'), goods=('basket', 'scales', 'grain_sack'), hidden=True):
    s = S(key, name, 5, 5, 4, 1, ("built", "work"))
    if hidden: s.set(2, 0, 1, 'crate')
    for y in (2, 3):
        for (x, z) in ((0, 0), (4, 0), (0, 3), (4, 3)): s.set(x, y, z, 'pine_fence')
    for x in (1, 2, 3): s.set(x, 2, 2, 'market_counter'); s.set(x, 3, 2, goods[x - 1])
    s.box(0, 4, 0, 4, 4, 3, canopy[0]); s.box(1, 4, 1, 3, 4, 2, canopy[1]); s.set(1, 2, 0, 'barrel')
    s.marks.update(work=(2, 2, 1), customer=(2, 2, 3), weight=(2, 0, 1))
    return s

def well():
    s = S('wren_well', 'Well', 5, 8, 5, 3, ("built",))
    s.box(1, 0, 1, 3, 0, 3, 'cobble')
    for y in (1, 2, 3): s.ring(1, y, 1, 3, y, 3, 'cobble'); s.set(2, y, 2, 'water')
    s.ring(1, 4, 1, 3, 4, 3, 'mossy_cobble'); s.set(2, 4, 2, 'well')
    for (x, z) in ((1, 1), (3, 3)):
        s.set(x, 5, z, 'pine_fence'); s.set(x, 6, z, 'pine_fence')
    s.box(1, 7, 1, 3, 7, 3, 'pine_slab'); s.ring(0, 7, 0, 4, 7, 4, None)
    return s

def prop(key, name, cells, tags=("built", "prop")):
    sx = max(c[0] for c in cells) + 1; sy = max(c[1] for c in cells) + 1; sz = max(c[2] for c in cells) + 1
    s = S(key, name, sx, sy, sz, 0, tags)
    for (x, y, z, b) in cells: s.set(x, y, z, b)
    return s
def garden(key, name, plants, gate_x=3):
    s = S(key, name, 7, 2, 6, 1, ("built", "prop"))
    s.box(1, 0, 1, 5, 0, 4, 'tilled_soil'); s.ring(0, 1, 0, 6, 1, 5, 'pine_fence'); s.set(gate_x, 1, 5, 'garden_gate'); s.set(3, 0, 1, 'path'); s.set(3, 0, 2, 'path'); s.set(3, 0, 3, 'path'); s.set(3, 0, 4, 'path')
    k = 0
    for z in range(1, 5):
        for x in (1, 2, 4, 5): s.set(x, 1, z, plants[k % len(plants)]); k += 1
    return s

def hut():
    """Nothing about this house is square to anything else. It leans east floor by floor, its hat of a roof bends the
    other way, the chimney wanders, one door opens on thin air, and things that should fall do not."""
    s = S('magician_hut', "Magician's hut", 13, 19, 12, 0, ("built", "home", "magic")); O = 2
    lean = [0, 0, 0, 1, 1, 2, 2]
    s.box(O, 0, O, O + 6, 0, O + 6, 'mossy_cobble'); s.box(O + 1, 0, O + 1, O + 5, 0, O + 5, 'elder_plank')
    for y in range(1, 7):
        o = O + lean[y]; walls = 'mossy_cobble' if y == 1 else 'plaster_soot' if y in (2, 3) else 'half_timber'
        s.ring(o, y, O, o + 6, y, O + 6, walls); s.box(o + 1, y, O + 1, o + 5, y, O + 5, 'air')
        for (x, z) in ((0, 0), (6, 0), (0, 6), (6, 6)): s.set(o + x, y, O + z, 'elder_beam')
    for x in range(O + 1, O + 6): s.set(x, 4, O + 1, 'elder_plank'); s.set(x, 4, O + 2, 'elder_plank')   # half a loft
    for y in (1, 2): s.set(O + 3, y, O + 6, 'elder_door')
    for y in (5, 6): s.set(O + 2 + 6, y, O + 3, 'paleleaf_door')                                           # the door to nowhere
    s.set(O + 9, 4, O + 3, 'elder_slab'); s.set(O + 9, 4, O + 2, 'elder_slab')                             # and its doorstep
    for (x, y, z, c) in ((O, 2, O + 3, 'stained_pane_red'), (O + 6, 2, O + 2, 'stained_pane_green'), (O + 2, 3, O, 'stained_pane_gold'), (O + 1 + 4, 5, O + 6, 'stained_pane_blue'), (O + 2 + 2, 6, O, 'bullseye_pane'), (O + 5, 2, O + 6, 'bullseye_pane')):
        s.set(x, y, z, c)
    # the hat: rings that shrink and slide back west, then a tip that droops
    rings = [(9, 2, -1), (7, 2, 0), (5, 2, 1), (3, 1, 2), (1, 0, 3), (1, -1, 3)]
    for j, (n, ox, _) in enumerate(rings):
        y = 7 + j; x0 = O + ox + (7 - n) // 2; z0 = O + (7 - n) // 2
        s.ring(x0, y, z0, x0 + n - 1, y, z0 + n - 1, 'elder_shingles' if n > 1 else 'wool_blue')
        if n > 2: s.box(x0 + 1, y, z0 + 1, x0 + n - 2, y, z0 + n - 2, 'air' if j < 2 else 'wool_blue')
    s.set(O, 13, O + 3, 'wool_blue'); s.set(O - 1, 13, O + 3, 'wool_gold'); s.set(O - 1, 12, O + 3, 'wind_chime')
    # the chimney: starts outside the north wall, changes its mind twice
    for (y, x) in ((1, 7), (2, 7), (3, 7), (4, 8), (5, 8), (6, 8), (7, 8), (8, 9), (9, 9), (10, 9), (11, 9)): s.set(O + x - 1, y, O - 1 if y < 8 else O, 'brick')
    s.set(O + 8, 12, O, 'brazier')
    # a bay hung off the west wall on one beam, a lamp, a ladder that stops short
    s.box(O - 2, 4, O + 2, O - 1, 5, O + 4, 'elder_panel'); s.box(O - 2, 3, O + 2, O - 1, 3, O + 4, 'elder_slab'); s.set(O - 2, 5, O + 3, 'stained_pane_white'); s.set(O - 1, 2, O + 3, 'elder_beam'); s.set(O - 2, 6, O + 3, 'elder_slab')
    for y in (1, 2, 3): s.set(O + 7, y, O + 5, 'ladder')
    s.set(O + 4, 3, O + 7, 'keening_lamp'); s.set(O + 2, 3, O + 7, 'banner_blue')
    # the rock, and two smaller ones that keep it company
    s.box(O + 2, 15, O + 2, O + 3, 16, O + 3, 'stone'); s.set(O + 6, 14, O + 5, 'cobble'); s.set(O - 1, 17, O + 5, 'mossy_cobble'); s.set(O + 5, 18, O + 1, 'stone')
    # inside
    s.set(O + 1, 1, O + 1, 'bed'); s.set(O + 5, 1, O + 5, 'altar'); s.set(O + 1, 1, O + 5, 'loom'); s.set(O + 3, 1, O + 1, 'bookshelf'); s.set(O + 3, 2, O + 1, 'bookshelf'); s.set(O + 5, 1, O + 2, 'cushion')
    s.set(O + 2, 1, O + 1, 'glowcap_jar'); s.set(O + 4, 3, O + 3, 'gloam_lamp'); s.set(O + 1, 1, O + 3, 'clock'); s.set(O + 3, 1, O + 3, 'rug_blue'); s.set(O + 5, 1, O + 1, 'urn')
    s.set(O + 2, 1, O + 7, 'gourd_lantern'); s.set(O + 5, 1, O + 8, 'mirror'); s.set(O + 1, 1, O + 8, 'signpost')
    s.marks.update(door=(O + 3, 1, O + 7), bed=(O + 1, 1, O + 1), work=(O + 4, 1, O + 4), rock=(O + 3, 15, O + 3), **{'in': (O + 3, 1, O + 3)})
    return s

# ---- finds in the wild ----
def cairn():
    s = S('stranger_cairn', "Stranger's cairn", 3, 4, 3, 1, ("find",))
    s.box(0, 0, 0, 2, 0, 2, 'rubble'); s.set(1, 0, 1, 'crate'); s.box(0, 1, 0, 2, 1, 2, 'rubble')
    for (x, z) in ((1, 0), (0, 1), (1, 1), (2, 1), (1, 2)): s.set(x, 2, z, 'rubble')
    s.set(1, 3, 1, 'rubble'); s.marks['loot'] = (1, 0, 1)
    return s
def waystone():
    s = S('waystone_mound', 'Waystone', 5, 4, 5, 0, ("find", "waystone"))
    s.box(0, 0, 0, 4, 0, 4, 'stonework'); s.box(1, 1, 1, 3, 1, 3, 'stonework'); s.set(2, 2, 2, 'waystone')
    for (x, z) in ((0, 0), (4, 0), (0, 4), (4, 4)): s.set(x, 1, z, 'standing_stone'); s.set(x, 2, z, 'torch')
    return s
def hull():
    s = S('sunken_hull', 'Sunken hull', 5, 4, 11, 0, ("find", "water"))
    for z in range(11):
        w = 0 if 2 <= z <= 8 else 1
        s.box(w, 0, z, 4 - w, 0, z, 'plank')
        for y in (1, 2):
            s.set(w, y, z, 'plank'); s.set(4 - w, y, z, 'plank')
    for y in (1, 2): s.box(1, y, 0, 3, y, 0, 'plank'); s.box(1, y, 10, 3, y, 10, 'plank')
    for (x, y, z) in ((0, 2, 4), (0, 1, 5), (0, 2, 5), (4, 2, 7), (2, 0, 3)): s.set(x, y, z, None)
    for y in (1, 2, 3): s.set(2, y, 5, 'pine_log')
    s.set(2, 1, 8, 'crate'); s.set(3, 1, 8, 'crate'); s.set(1, 1, 2, 'kelp'); s.set(3, 1, 4, 'kelp'); s.marks['loot'] = (2, 1, 8)
    return s
def kiln_works():
    s = S('old_kiln_works', 'Old kiln-works', 9, 6, 9, 0, ("find", "ruin"))
    s.box(0, 0, 0, 8, 5, 8, 'brick'); s.box(1, 1, 1, 7, 4, 7, 'air'); s.box(1, 0, 1, 7, 0, 7, 'stonework')
    for (x, z) in ((2, 1), (6, 1)): s.set(x, 1, z, 'kiln'); s.set(x, 2, z, 'brick'); s.set(x, 3, z, 'brick'); s.set(x, 4, z, 'brick')
    s.set(4, 1, 1, 'crate'); s.set(1, 1, 7, 'bench'); s.set(7, 1, 7, 'crate'); s.set(7, 2, 7, 'crate'); s.set(4, 4, 4, 'cobweb'); s.set(1, 4, 1, 'cobweb')
    for (x, z) in ((3, 5), (5, 3), (2, 6), (6, 6)): s.set(x, 1, z, 'rubble')
    for (x, y, z) in ((0, 2, 4), (0, 1, 4), (8, 1, 5), (8, 2, 5), (4, 1, 8), (4, 2, 8), (3, 5, 3), (5, 5, 6)): s.set(x, y, z, 'air')
    s.marks['loot'] = (4, 1, 1)
    return s
def hermit():
    s = S('hermit_tower', 'Hermit tower', 5, 14, 5, 0, ("find", "home", "magic"))
    s.box(0, 0, 0, 4, 0, 4, 'stonework')
    for y in range(1, 11): s.ring(0, y, 0, 4, y, 4, 'stonework'); s.box(1, y, 1, 3, y, 3, 'air')
    for y in (1, 2): s.set(2, y, 4, 'door')
    for y in (3, 8): s.set(0, y, 2, 'clearpane'); s.set(4, y, 2, 'clearpane'); s.set(2, y, 0, 'clearpane')
    s.box(1, 5, 1, 3, 5, 3, 'plank')
    for y in range(1, 11): s.set(3, y, 3, 'ladder')
    s.box(0, 10, 0, 4, 10, 4, 'plank'); s.set(3, 10, 3, 'ladder')
    s.ring(0, 11, 0, 4, 11, 4, 'fence'); s.set(1, 6, 1, 'bedroll'); s.set(1, 1, 1, 'loom'); s.set(3, 1, 1, 'crate'); s.set(1, 6, 3, 'crate'); s.set(2, 11, 2, 'lantern')
    for (x, z) in ((0, 0), (4, 0), (0, 4), (4, 4)): s.set(x, 11, z, 'stonework'); s.set(x, 12, z, 'stonework')
    s.box(0, 13, 0, 4, 13, 4, 'slab'); s.marks.update(door=(2, 1, 5), bed=(1, 6, 1), loot=(3, 1, 1))
    return s
def circle():
    s = S('standing_circle', 'Standing circle', 13, 4, 13, 0, ("find", "sacred"))
    for (x, z) in ((6, 0), (10, 2), (12, 6), (10, 10), (6, 12), (2, 10), (0, 6), (2, 2)):
        for y in (0, 1, 2): s.set(x, y, z, 'standing_stone')
    s.set(6, 3, 0, 'standing_stone'); s.set(6, 0, 6, 'altar')
    return s
def ruin():
    s = house('ruined_cottage', 'Ruined cottage', 7, 7, wall='cracked_stonework', base='mossy_cobble', beds=0, tags=("find", "ruin"))
    for y in range(s.sy):
        for z in range(s.sz):
            for x in range(s.sx):
                c = s.g[y][z][x]
                if c == '.': continue
                b = s.pal[1:][(ord(c) - ord('a'))] if c.islower() else None
                h = (x * 7 + z * 13 + y * 5) % 11
                if b in ('thatch_stairs', 'thatch_slab', 'thatch'): s.set(x, y, z, b if h < 2 else None)
                elif b in ('lantern', 'leaded_pane', 'pine_door'): s.set(x, y, z, 'air')
                elif b in ('cracked_stonework', 'pine_beam') and y >= 2 and h < (y - 1) * 3: s.set(x, y, z, 'air')
    for (x, z) in ((3, 3), (5, 4), (2, 6), (6, 2)): s.set(x, 1, z, 'rubble')
    s.set(2, 1, 2, 'crate'); s.set(4, 1, 5, 'cobweb'); s.marks['loot'] = (2, 1, 2)
    return s

LOGS = ('pine_log', 'pine_log', 'paleleaf_log')
defs = [
    house('wren_longhouse', 'Venn house', 9, 7, chimney='w', porch=True, boxes=True, beds=2, furn=0),
    house('wren_house_tull', 'Tull farmhouse', 9, 7, ridge='z', wall='half_timber', roofing=PINE_SH, beds=2, furn=1, boxes=True, leanto=('e', ('hay_bale', 'barrel', 'hay_bale', 'grain_sack'))),
    house('wren_house_karsh', "Smith's house", 7, 7, wall='cobble', base='mossy_cobble', roofing=TILE, chimney='e', furn=2, post='dressed_stone'),
    house('wren_house_quill', "Trader's house", 7, 7, wall_h=4, ridge='z', wall='plaster_ochre', roofing=ELDER_SH, post='elder_beam', door='elder_door', sign=True, boxes=True, furn=3),
    house('wren_house_orrel', "Keeper's cottage", 7, 7, wall='plaster_sky', roofing=REED, pane='bullseye_pane', porch=True, furn=4, door='paleleaf_door'),
    house('wren_house_hesk', "Hunter's cabin", 7, 7, ridge='z', wall='pine_log', base='pine_log', post='pine_log', roofing=('pine_stairs', 'sod_roof', 'pine_slab'), bed='bedroll', furn=2, leanto=('w', LOGS)),
    house('wren_house_ilka', "Healer's cottage", 7, 7, wall='plaster_sage', chimney='e', boxes=True, porch=True, furn=5, post='willow_beam', door='willow_door'),
    house('wren_longhouse_cellar', 'Dell house', 9, 7, wall='plaster_rose', base='pale_brick', roofing=TILE, beds=2, cellar=True, chimney='w', furn=1, boxes=True),
    house('wren_house_fennick', "Woodcutter's cabin", 7, 7, ridge='z', wall='pine_plank', roofing=PINE_SH, furn=0, leanto=('e', LOGS)),
    house('wren_bakery', 'Bakery', 9, 7, wall='pale_brick', base='dark_brick', roofing=TILE, beds=0, cellar=True, extra=bakery_x, porch=True, tags=("built", "work")),
    house('wren_barn', 'Barn', 9, 7, wall_h=4, ridge='z', wall='pine_plank', base='pine_plank', beds=0, extra=barn_x, wide_door=True, tags=("built", "work")),
    forge(), bell_tower(), shrine(), stall(), well(), hut(),
    stall('wren_stall_blue', 'Cloth stall', ('awning', 'wool_blue'), ('wool_gold', 'wool_red', 'basket'), False),
    stall('wren_stall_green', 'Greens stall', ('striped_awning', 'wool_green'), ('basket', 'clay_pot', 'basket'), False),
    garden('wren_garden_herbs', 'Herb garden', ('brookmint', 'mendwort', 'honeywort', 'kettleleaf_bush', 'lurefennel', 'starwort')),
    garden('wren_garden_kitchen', 'Kitchen garden', ('knobroot_crop', 'sweetvetch_crop', 'gourd_crop', 'rimekale_crop', 'knobroot_ripe', 'poppy')),
    prop('wren_laundry', 'Washing line', [(0, 0, 0, 'pine_fence'), (0, 1, 0, 'pine_fence'), (0, 2, 0, 'pine_fence'), (5, 0, 0, 'pine_fence'), (5, 1, 0, 'pine_fence'), (5, 2, 0, 'pine_fence')] + [(x, 2, 0, 'pine_fence') for x in range(1, 5)] + [(1, 1, 0, 'banner_white'), (2, 1, 0, 'banner_blue'), (3, 1, 0, 'banner_white'), (4, 1, 0, 'banner_red')]),
    prop('wren_woodpile', 'Woodpile', [(x, 0, z, 'pine_log') for x in range(3) for z in range(2)] + [(0, 1, 0, 'pine_log'), (1, 1, 0, 'pine_log'), (1, 1, 1, 'paleleaf_log')]),
    prop('wren_cart', 'Hand cart', [(0, 0, 0, 'pine_log'), (0, 0, 2, 'pine_log'), (0, 1, 0, 'pine_slab'), (0, 1, 1, 'pine_slab'), (0, 1, 2, 'pine_slab'), (1, 1, 0, 'pine_slab'), (1, 1, 1, 'pine_slab'), (1, 1, 2, 'pine_slab'), (2, 1, 0, 'pine_fence'), (2, 1, 2, 'pine_fence'), (0, 2, 1, 'grain_sack'), (1, 2, 1, 'basket'), (1, 0, 1, 'pine_fence')]),
    prop('wren_bench', 'Bench under the oak', [(0, 0, 0, 'chair'), (1, 0, 0, 'chair'), (3, 0, 0, 'planter'), (3, 1, 0, 'honeywort')]),
    prop('wren_lamp', 'Lamp post', [(0, 0, 0, 'pine_fence'), (0, 1, 0, 'pine_fence'), (0, 2, 0, 'lamp_post')]),
    prop('wren_haystack', 'Hay', [(0, 0, 0, 'hay_bale'), (1, 0, 0, 'hay_bale'), (0, 0, 1, 'hay_bale'), (0, 1, 0, 'hay_bale'), (2, 0, 1, 'barrel')]),
    cairn(), waystone(), hull(), kiln_works(), hermit(), circle(), ruin(),
]
D = {d.key: d for d in defs}

# ---- placements in the valley: (place key, name, structure, rot, wall min x, floor y, wall min z) ----
# rot: 0 door south, 1 door west, 2 door north, 3 door east. y is at sea level 96. Names "" are props, not landmarks.
P = [
    ('home_venn', 'Venn house', 'wren_longhouse', 3, -22, 100, -100), ('home_tull', 'Tull house', 'wren_house_tull', 3, -22, 100, -86),
    ('home_karsh', 'Karsh house', 'wren_house_karsh', 3, -22, 100, -72), ('home_quill', 'Quill house', 'wren_house_quill', 3, -36, 100, -90),
    ('forge', 'Forge', 'wren_forge', 2, -24, 100, -60),
    ('home_orrel', 'Orrel house', 'wren_house_orrel', 1, 16, 100, -100), ('home_hesk', "Hesk Marrow's house", 'wren_house_hesk', 1, 16, 100, -88),
    ('home_ilka', "Ilka Marrow's house", 'wren_house_ilka', 1, 16, 100, -76), ('home_dell', 'Dell house', 'wren_longhouse_cellar', 3, -36, 100, -72),
    ('bakery', 'Bakery', 'wren_bakery', 2, 16, 100, -60),
    ('home_fennick', 'Fennick house', 'wren_house_fennick', 0, -16, 100, -110), ('shrine', 'Shrine', 'wren_shrine', 0, -4, 100, -110),
    ('bell', 'Bell tower', 'wren_bell_tower', 0, -2, 100, -92), ('well', 'Well', 'wren_well', 0, -2, 100, -80),
    ('stall', "Wessa's stall", 'wren_stall', 1, 6, 100, -74), ('barn', 'Barn', 'wren_barn', 3, -47, 100, -32),
    ('hut', "Magician's hut", 'magician_hut', 0, -68, 125, -122),
    ('p_stall_blue', '', 'wren_stall_blue', 1, 6, 100, -68), ('p_stall_green', '', 'wren_stall_green', 3, -11, 100, -92),
    ('p_garden_ilka', '', 'wren_garden_herbs', 1, 25, 100, -76), ('p_garden_tull', '', 'wren_garden_kitchen', 3, -31, 100, -100),
    ('p_laundry', '', 'wren_laundry', 0, -29, 101, -79), ('p_woodpile', '', 'wren_woodpile', 0, -8, 101, -108), ('p_cart', '', 'wren_cart', 1, 9, 101, -64),
    ('p_bench', '', 'wren_bench', 0, -10, 101, -67), ('p_lamp1', '', 'wren_lamp', 0, -12, 101, -99), ('p_lamp2', '', 'wren_lamp', 0, 12, 101, -99), ('p_lamp3', '', 'wren_lamp', 0, -12, 101, -63), ('p_lamp4', '', 'wren_lamp', 0, 12, 101, -63),
    ('p_hay', '', 'wren_haystack', 0, -39, 101, -35),
]
def rot_size(d, r): return (d.sx, d.sz) if r % 2 == 0 else (d.sz, d.sx)
def rot_pt(d, r, lx, lz):
    return [(lx, lz), (d.sz - 1 - lz, lx), (d.sx - 1 - lx, d.sz - 1 - lz), (lz, d.sx - 1 - lx)][r]
stamps, places, pads = [], [], []
for (pk, pname, sk, r, wx, fy, wz) in P:
    d = D[sk]; ox, oz, oy = wx - d.inset, wz - d.inset, fy - d.sink; sx, sz = rot_size(d, r)
    stamps.append((sk, ox, oy, oz, r, pk))
    cx, cz = rot_pt(d, r, d.sx // 2, d.sz // 2)
    if pk.startswith('p_'): continue
    places.append((pk, pname, ox + cx, fy + 1, oz + cz, max(sx, sz) // 2))
    for (m, (lx, ly, lz)) in d.marks.items():
        px, pz = rot_pt(d, r, lx, lz); places.append(('%s_%s' % (pk, m), '', ox + px, oy + ly, oz + pz, 0))

if __name__ == '__main__':
    out, rs = sys.argv[1], sys.argv[2]
    with open(out, 'w') as f:
        f.write("// Wrenfold buildings and the finds of the wild. Generated by docs/build/gen_structs.py: edit that and rerun, or edit here by hand.\n// Layers bottom up; each layer is rows north to south, each row west to east. Unrotated, doors face south.\n[\n")
        for d in defs: f.write(d.ron() + "\n")
        f.write("]\n")
    with open(rs, 'w') as f:
        f.write("// Generated by docs/build/gen_structs.py together with content/structures/valley.ron. Heights are for sea level 96.\n")
        f.write("/// (structure, corner x, layer-0 y (0 = stand on the ground), corner z, rotation)\n")
        f.write("pub(crate) const STAMPS: &[(&str, i32, i32, i32, u8)] = &[\n")
        for (sk, ox, oy, oz, r, pk) in stamps: f.write('    ("%s", %d, %d, %d, %d), // %s\n' % (sk, ox, oy, oz, r, pk))
        f.write("];\n/// (key, name or \"\" for a spot inside a building, x, y, z, radius)\n")
        f.write("pub(crate) const PLACES: &[(&str, &str, i32, i32, i32, u16)] = &[\n")
        for p in places:
            f.write('    ("%s", "%s", %d, %d, %d, %d),\n' % p)
        f.write("];\n")
    for d in defs: print(d.key, (d.sx, d.sy, d.sz), len(d.pal))

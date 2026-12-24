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

def house(key, name, W, D, wall='plank', base='stonework', post='pine_log', roof='thatch', floor='plank', beds=1, cellar=False, extra=None, tags=("built", "home"), wide_door=False):
    sink = 4 if cellar else 0
    nroof = (D + 3) // 2
    s = S(key, name, W + 2, sink + 3 + nroof, D + 2, sink, tags, inset=1); f = sink; mx = 1 + W // 2; mz = 1 + D // 2
    s.box(1, f, 1, W, f, D, floor); s.ring(1, f, 1, W, f, D, base)
    for y in range(f+1, f+4):
        s.box(2, y, 2, W-1, y, D-1, 'air'); s.ring(1, y, 1, W, y, D, base if y == f+1 else wall)
        for (x, z) in ((1, 1), (W, 1), (1, D), (W, D)): s.set(x, y, z, post)
    for z in (mz,): s.set(1, f+2, z, 'clearpane'); s.set(W, f+2, z, 'clearpane')
    for x in ((mx,) if W < 9 else (3, W-2)): s.set(x, f+2, 1, 'clearpane')
    if W >= 9: s.set(mx-2, f+2, D, 'clearpane'); s.set(mx+2, f+2, D, 'clearpane')
    for x in ((mx, mx+1) if wide_door else (mx,)): s.set(x, f+1, D, 'door'); s.set(x, f+2, D, 'door')
    for j in range(nroof):
        y = f + 3 + j; z0, z1 = j, D + 1 - j
        for z in range(z0+1, z1):
            if y > f+3:
                for x in range(2, W): s.set(x, y, z, 'air')
                s.set(1, y, z, wall); s.set(W, y, z, wall)
        for x in range(0, W+2): s.set(x, y, z0, roof); s.set(x, y, z1, roof)
    if beds >= 1: s.set(2, f+1, 2, 'bedroll'); s.marks['bed'] = (2, f+1, 2)
    if beds >= 2: s.set(W-1, f+1, 2, 'bedroll'); s.marks['bed2'] = (W-1, f+1, 2)
    if beds >= 1:
        s.set(mx, f+1, 2, 'hearth'); s.set(2, f+1, D-1, 'crate'); s.set(W-1, f+1, D-2, 'bench')
    s.set(mx, f+3, mz, 'lantern')
    s.marks['door'] = (mx, f+1, D+1); s.marks['in'] = (mx, f+1, mz)
    if cellar:
        s.box(1, 0, 1, W, 0, D, 'stonework')
        for y in (1, 2): s.ring(1, y, 1, W, y, D, 'stonework'); s.box(2, y, 2, W-1, y, D-1, 'air')
        for y in range(1, f+1): s.set(W-1, y, D-1, 'ladder')
        s.set(2, 1, 2, 'crate'); s.set(3, 1, 2, 'crate'); s.set(2, 2, 2, 'crate'); s.set(W-1, 2, 2, 'torch')
        s.marks['cellar'] = (mx, 1, mz)
    if extra: extra(s, f, W, D, mx, mz)
    return s

def bakery_x(s, f, W, D, mx, mz):
    s.set(W-1, f+1, 2, 'kiln'); s.set(W-2, f+1, 2, 'bench'); s.set(2, f+1, 3, 'crate'); s.set(2, f+2, D-1, 'crate')
    s.set(W-1, f+4, 2, 'brick'); s.set(W-1, f+5, 2, 'brick'); s.set(W-1, f+6, 2, 'brick'); s.set(W-1, f+7, 2, 'brick')
    s.marks['work'] = (W-2, f+1, 3)
def barn_x(s, f, W, D, mx, mz):
    for (x, z) in ((2, 2), (3, 2), (2, 3), (W-1, 2), (W-1, 3)): s.set(x, f+1, z, 'crate')
    s.set(2, f+2, 2, 'crate'); s.set(W-1, f+1, D-1, 'bench'); s.marks['work'] = (mx, f+1, mz)

def forge():
    W, D = 9, 7; s = S('wren_forge', 'Forge', W+2, 8, D+2, 0, ("built", "work"), inset=1); mx = 5
    s.box(1, 0, 1, W, 0, D, 'stonework')
    for y in (1, 2, 3):
        s.box(1, y, 1, W, y, D, 'air'); s.box(1, y, 1, W, y, 1, 'brick')
        for (x, z) in ((1, 1), (W, 1), (1, D), (W, D), (1, 4), (W, 4)): s.set(x, y, z, 'brick')
    for z in (2, 3, 5, 6): s.set(1, 1, z, 'stonework'); s.set(W, 1, z, 'stonework')
    nroof = (D + 3) // 2
    for j in range(nroof):
        y = 3 + j; z0, z1 = j, D + 1 - j
        for z in range(z0+1, z1):
            if y > 3:
                for x in range(1, W+1): s.set(x, y, z, 'air')
        for x in range(0, W+2): s.set(x, y, z0, 'thatch'); s.set(x, y, z1, 'thatch')
    s.set(5, 1, 2, 'forge'); s.set(3, 1, 2, 'kiln'); s.set(7, 1, 2, 'bench'); s.set(8, 1, 5, 'crate'); s.set(8, 1, 6, 'crate')
    for y in range(1, 8): s.set(5, y, 1, 'brick')
    for (x, y, z) in ((2, 1, 5), (2, 1, 6), (3, 1, 6), (2, 2, 6)): s.set(x, y, z, 'pine_log')
    s.set(4, 3, 4, 'lantern')
    s.marks.update(door=(mx, 1, D+1), work=(5, 1, 3), pile=(3, 1, 5), **{'in': (5, 1, 4)})
    return s

def bell_tower():
    s = S('wren_bell_tower', 'Bell tower', 5, 17, 5, 0, ("built", "bell"))
    s.box(0, 0, 0, 4, 0, 4, 'stonework')
    for y in range(1, 11): s.ring(0, y, 0, 4, y, 4, 'stonework'); s.box(1, y, 1, 3, y, 3, 'air')
    for y in (1, 2): s.set(2, y, 4, 'air'); s.set(2, y, 0, 'air')
    for y in (5, 8): s.set(0, y, 2, 'clearpane'); s.set(4, y, 2, 'clearpane')
    s.box(0, 11, 0, 4, 11, 4, 'plank')
    for y in range(1, 12): s.set(1, y, 1, 'ladder')
    for y in (12, 13, 14):
        s.box(0, y, 0, 4, y, 4, 'air')
        for (x, z) in ((0, 0), (4, 0), (0, 4), (4, 4)): s.set(x, y, z, 'pine_log')
    s.ring(0, 12, 0, 4, 12, 4, 'fence')
    for (x, z) in ((0, 0), (4, 0), (0, 4), (4, 4)): s.set(x, 12, z, 'pine_log')
    s.set(2, 14, 2, 'bell'); s.box(0, 15, 0, 4, 15, 4, 'thatch'); s.box(1, 16, 1, 3, 16, 3, 'thatch')
    s.marks.update(bell=(2, 14, 2), ringer=(2, 12, 2), door=(2, 1, 5), top=(2, 16, 2))
    return s

def shrine():
    s = S('wren_shrine', 'Shrine', 9, 7, 9, 0, ("built", "shrine"))
    s.box(0, 0, 0, 8, 0, 8, 'stonework')
    for y in (1, 2, 3): s.ring(0, y, 0, 8, y, 8, 'stonework'); s.box(1, y, 1, 7, y, 7, 'air')
    for (x, z) in ((0, 0), (8, 0), (0, 8), (8, 8)):
        for y in (1, 2, 3): s.set(x, y, z, 'elder_log')
    for y in (1, 2): s.set(4, y, 8, 'door')
    for x in (2, 6): s.set(x, 2, 8, 'clearpane'); s.set(x, 2, 0, 'clearpane')
    for z in (3, 5): s.set(0, 2, z, 'clearpane'); s.set(8, 2, z, 'clearpane')
    s.box(0, 4, 0, 8, 4, 8, 'stonework'); s.box(2, 5, 2, 6, 5, 6, 'stonework'); s.box(3, 6, 3, 5, 6, 5, 'slab')
    s.set(4, 1, 2, 'stonework'); s.set(4, 2, 2, 'shrine'); s.set(1, 1, 1, 'torch'); s.set(7, 1, 1, 'torch')
    for y in range(1, 5): s.set(7, y, 7, 'ladder')
    s.marks.update(door=(4, 1, 9), shrine=(4, 2, 2), kneel=(4, 1, 4), roof=(6, 5, 7))
    return s

def stall():
    s = S('wren_stall', 'Market stall', 5, 5, 4, 1, ("built", "work"))
    s.set(2, 0, 1, 'crate')
    for y in (2, 3):
        for (x, z) in ((0, 0), (4, 0), (0, 3), (4, 3)): s.set(x, y, z, 'fence')
    s.set(1, 2, 2, 'crate'); s.set(2, 2, 2, 'bench'); s.set(3, 2, 2, 'crate'); s.box(0, 4, 0, 4, 4, 3, 'wool')
    s.marks.update(work=(2, 2, 1), customer=(2, 2, 3), weight=(2, 0, 1))
    return s

def well():
    s = S('wren_well', 'Well', 3, 5, 3, 3, ("built",))
    s.box(0, 0, 0, 2, 0, 2, 'stonework')
    for y in (1, 2, 3): s.ring(0, y, 0, 2, y, 2, 'stonework'); s.set(1, y, 1, 'water')
    s.ring(0, 4, 0, 2, 4, 2, 'stonework')
    return s

def hut():
    s = S('magician_hut', "Magician's hut", 9, 13, 9, 0, ("built", "home", "magic"))
    off = [0, 0, 0, 1, 1]
    s.box(1, 0, 1, 7, 0, 7, 'stonework'); s.box(2, 0, 2, 6, 0, 6, 'plank')
    for y in range(1, 5):
        o = off[y]; s.ring(1+o, y, 1, 7+o, y, 7, 'stonework' if y == 1 else 'plank'); s.box(2+o, y, 2, 6+o, y, 6, 'air')
        for (x, z) in ((1, 1), (7, 1), (1, 7), (7, 7)): s.set(x+o, y, z, 'elder_log')
    for y in (1, 2): s.set(4, y, 7, 'door')
    s.set(1, 2, 4, 'clearpane'); s.set(7, 2, 4, 'clearpane'); s.set(5, 3, 1, 'clearpane')
    for j in range(4):
        y = 5 + j; a = 1 + j
        s.box(a, y, j, 8 - j, y, 8 - j, 'wool')
        if j < 3: s.box(a+1, y, j+1, 7 - j, y, 7 - j, 'air')
    for y in range(1, 10): s.set(7, y, 2, 'brick')
    s.box(4, 11, 4, 5, 12, 5, 'stone')
    s.set(2, 1, 2, 'bedroll'); s.set(6, 1, 6, 'altar'); s.set(2, 1, 6, 'loom'); s.set(4, 1, 2, 'bench'); s.set(6, 1, 3, 'crate'); s.set(3, 1, 2, 'glowcap'); s.set(4, 4, 4, 'lantern')
    s.marks.update(door=(4, 1, 8), bed=(2, 1, 2), work=(5, 1, 5), rock=(4, 12, 4), **{'in': (4, 1, 4)})
    return s

def fingerpost():
    s = S('fingerpost', 'Fingerpost', 3, 3, 3, 0, ("built", "sign"))
    s.set(1, 0, 1, 'fence'); s.set(1, 1, 1, 'fence'); s.set(1, 2, 1, 'plank'); s.set(1, 2, 0, 'slab'); s.set(2, 2, 1, 'slab'); s.set(0, 2, 1, 'slab')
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
    s = house('ruined_cottage', 'Ruined cottage', 7, 7, wall='stonework', beds=0, tags=("find", "ruin"))
    for y in range(s.sy):
        for z in range(s.sz):
            for x in range(s.sx):
                c = s.g[y][z][x]
                if c == '.': continue
                b = s.pal[1:][(ord(c) - ord('a'))] if c.islower() else None
                h = (x * 7 + z * 13 + y * 5) % 11
                if b == 'thatch': s.set(x, y, z, 'thatch' if h < 2 else None)
                elif b in ('lantern', 'clearpane', 'door'): s.set(x, y, z, 'air')
                elif b in ('stonework', 'pine_log') and y >= 2 and h < (y - 1) * 3: s.set(x, y, z, 'air')
    for (x, z) in ((3, 3), (5, 4), (2, 6), (6, 2)): s.set(x, 1, z, 'rubble')
    s.set(2, 1, 2, 'crate'); s.set(4, 1, 5, 'cobweb'); s.marks['loot'] = (2, 1, 2)
    return s

defs = [
    house('wren_cottage', 'Cottage', 7, 7),
    house('wren_cottage_stone', 'Stone cottage', 7, 7, wall='stonework', post='paleleaf_log'),
    house('wren_longhouse', 'Longhouse', 9, 7, beds=2),
    house('wren_longhouse_cellar', 'Longhouse with cellar', 9, 7, beds=2, cellar=True, post='paleleaf_log'),
    house('wren_bakery', 'Bakery', 9, 7, wall='brick', beds=0, cellar=True, extra=bakery_x, tags=("built", "work")),
    house('wren_barn', 'Barn', 9, 7, base='plank', beds=0, extra=barn_x, wide_door=True, tags=("built", "work")),
    forge(), bell_tower(), shrine(), stall(), well(), hut(), fingerpost(),
    cairn(), waystone(), hull(), kiln_works(), hermit(), circle(), ruin(),
]
D = {d.key: d for d in defs}

# ---- placements in the valley: (place key, name, structure, rot, wall min x, floor y, wall min z) ----
# rot: 0 door south, 1 door west, 2 door north, 3 door east. y is at sea level 96.
P = [
    ('home_venn', 'Venn house', 'wren_longhouse', 3, -22, 100, -100), ('home_tull', 'Tull house', 'wren_longhouse', 3, -22, 100, -86),
    ('home_karsh', 'Karsh house', 'wren_cottage_stone', 3, -22, 100, -72), ('home_quill', 'Quill house', 'wren_cottage', 3, -36, 100, -90),
    ('forge', 'Forge', 'wren_forge', 2, -24, 100, -60),
    ('home_orrel', 'Orrel house', 'wren_cottage', 1, 16, 100, -100), ('home_hesk', "Hesk Marrow's house", 'wren_cottage_stone', 1, 16, 100, -88),
    ('home_ilka', "Ilka Marrow's house", 'wren_cottage', 1, 16, 100, -76), ('home_dell', 'Dell house', 'wren_longhouse_cellar', 3, -36, 100, -72),
    ('bakery', 'Bakery', 'wren_bakery', 2, 16, 100, -60),
    ('home_fennick', 'Fennick house', 'wren_cottage', 0, -16, 100, -110), ('shrine', 'Shrine', 'wren_shrine', 0, -4, 100, -110),
    ('bell', 'Bell tower', 'wren_bell_tower', 0, -2, 100, -92), ('well', 'Well', 'wren_well', 0, -1, 100, -79),
    ('stall', "Wessa's stall", 'wren_stall', 1, 6, 100, -74), ('barn', 'Barn', 'wren_barn', 3, -47, 100, -32),
    ('hut', "Magician's hut", 'magician_hut', 0, -67, 125, -121), ('fingerpost', 'Fingerpost', 'fingerpost', 0, -4, 0, -3),
]
def rot_size(d, r): return (d.sx, d.sz) if r % 2 == 0 else (d.sz, d.sx)
def rot_pt(d, r, lx, lz):
    return [(lx, lz), (d.sz - 1 - lz, lx), (d.sx - 1 - lx, d.sz - 1 - lz), (lz, d.sx - 1 - lx)][r]
stamps, places, pads = [], [], []
for (pk, pname, sk, r, wx, fy, wz) in P:
    d = D[sk]; ox, oz, oy = wx - d.inset, wz - d.inset, fy - d.sink; sx, sz = rot_size(d, r)
    stamps.append((sk, ox, oy, oz, r, pk))
    if sk not in ('fingerpost', 'magician_hut', 'wren_stall', 'wren_well'): pads.append((wx - 1, wz - 1, wx + sx - 2 * d.inset, wz + sz - 2 * d.inset, fy))
    cx, cz = rot_pt(d, r, d.sx // 2, d.sz // 2)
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
        for (sk, ox, oy, oz, r, pk) in stamps: f.write('    ("%s", %d, %d, %d, %d), // %s\n' % (sk, ox, max(oy, 0) if pk != 'fingerpost' else 0, oz, r, pk))
        f.write("];\n/// (key, name or \"\" for a spot inside a building, x, y, z, radius)\n")
        f.write("pub(crate) const PLACES: &[(&str, &str, i32, i32, i32, u16)] = &[\n")
        for p in places:
            if p[0].startswith('fingerpost'): continue
            f.write('    ("%s", "%s", %d, %d, %d, %d),\n' % p)
        f.write("];\n")
    for d in defs: print(d.key, (d.sx, d.sy, d.sz), len(d.pal))

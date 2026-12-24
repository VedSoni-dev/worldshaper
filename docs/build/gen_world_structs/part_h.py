"""Boss arenas: one per giant (creatures/giants.ron) and one per story boss. Each is ground that matters in the fight: the thing the
giant fears or needs is built into the place. Every arena levels its own floor and exists once per world."""
import math
from lib import S

WORLD = []
def one(dist, biomes=(), file='world', **kw):
    def deco(fn):
        WORLD.append((fn, dict(biomes=list(biomes), spacing=0, chance=dist, unique=True, file=file, y_min=kw.get('y_min', 0), y_max=kw.get('y_max', 0), underground=kw.get('underground', False)))); return fn
    return deco
A = ("find", "arena")

def floor(s, c, r, block, rim=None, cut=8, y=0):
    """A round floor on layer y that cuts the hill above it away."""
    s.disc(c, y, c, r, block)
    for yy in range(y + 1, min(s.sy, y + 1 + cut)): s.disc(c, yy, c, r, 'air')
    if rim: s.circ(c, y, c, r, rim)
def ring(c, r, n, a0=0.0): return [(round(c + r * math.cos(a0 + i * 2 * math.pi / n)), round(c + r * math.sin(a0 + i * 2 * math.pi / n))) for i in range(n)]

@one(10, ["dry_steppe", "paleleaf_wood", "chalk_downs"])
def arena_barrowlord():
    s = S("arena_barrowlord", "The Lord's Household", 43, 10, 43, 0, A,
          "Six barrows in a ring and a seventh in the middle. A circle of wardsalt was laid round the middle one, long ago, and rain has opened it in three places. Wardsalt still crops out of the four boulders. The braziers are for seeing what you are doing until sunrise.")
    c = 21; floor(s, c, 20.4, 'barrow_earth', cut=7)
    s.swap('barrow_earth', 'meadow_turf', 0.55)
    for (x, z) in ring(c, 15, 6, 0.4): s.dome(x, 1, z, 3.4, 'meadow_turf', squash=0.8, fill='barrow_earth', t=1.2); s.set(x, 4, z, 'standing_stone')
    s.dome(c, 1, c, 4.4, 'meadow_turf', squash=0.8, fill='barrow_earth', t=1.2); s.box(c, 1, c + 3, c, 2, c + 5, 'air'); s.set(c - 1, 1, c + 5, 'standing_stone'); s.set(c + 1, 1, c + 5, 'standing_stone'); s.set(c - 1, 2, c + 5, 'standing_stone'); s.set(c + 1, 2, c + 5, 'standing_stone')
    for i, (x, z) in enumerate(ring(c, 8, 44)):
        if i % 15 not in (0, 1) and s.get(x, 1, z) == 'air': s.set(x, 1, z, 'wardsalt_line'); s.set(x, 0, z, 'hardpan')
    for (x, z) in ring(c, 11, 4, 0.8): s.set(x, 1, z, 'wardsalt'); s.set(x + 1, 1, z, 'stone'); s.set(x, 2, z, 'stone'); s.set(x, 1, z + 1, 'wardsalt')
    for (x, z) in ring(c, 18, 6, 0.92): s.set(x, 1, z, 'brazier')
    return s

@one(12, ["fen", "black_mire", "lantern_marsh"])
def arena_mistmother():
    s = S("arena_mistmother", "The White Pool", 43, 9, 43, 2, A,
          "A round mere with seven islets and plank walks between them. Every islet has a lamp on a spring and every lamp has a lever, on a different islet, because the people who built this did not want it to be easy. She cannot abide being seen. Light them all.")
    c = 21; g = 2
    s.disc(c, 0, c, 20.4, 'mud'); s.disc(c, 1, c, 20.4, 'water', 2); s.circ(c, 1, c, 20.4, 'mud', 2, t=1.6)
    for y in range(3, 9): s.disc(c, y, c, 20.4, 'air')
    isl = [(c, c)] + ring(c, 12.5, 6, 0.3)
    for (x, z) in isl: s.disc(x, 1, z, 2.6, 'mud', 2); s.disc(x, 2, z, 2.6, 'peat')
    for i, (x, z) in enumerate(isl):                                                 # lamp here, its lever on the next islet round
        lx, lz = isl[(i + 1) % 7]
        s.set(x, 2, z, 'twitch_spring'); s.set(x, 3, z, 'glim_lamp'); s.set(x + 1, 2, z, 'russet_plate')
        s.set(lx - 1, 3, lz + 1, 'hand_lever'); s.set(lx - 1, 2, lz + 1, 'russet_plate')
    for i in range(1, 7):                                                            # walks: centre to each, and round the ring; the wire runs under the boards
        for (ax, az), (bx, bz) in ((isl[0], isl[i]), (isl[i], isl[i % 6 + 1])):
            n = int(max(abs(bx - ax), abs(bz - az)))
            for t in range(n + 1):
                x, z = round(ax + (bx - ax) * t / n), round(az + (bz - az) * t / n)
                if s.get(x, 2, z) == 'water': s.set(x, 2, z, 'russet_plate' if (ax, az) != isl[0] else 'willow_plank'); s.set(x, 3, z, 'air')
    for (x, z) in ring(c, 17, 9, 0.1):
        if s.get(x, 2, z) == 'water': s.set(x, 3, z, 'ringlily')
    for (x, z) in ring(c, 19.4, 12): s.set(x, 3, z, 'breadrush') if s.get(x, 2, z) == 'mud' else None
    s.ok_loose.update((x, y, z) for x in range(43) for z in range(43) for y in (1, 2)); s.ok.update((x, 3, z) for x in range(43) for z in range(43))
    return s

@one(11, ["dry_steppe", "paleleaf_wood", "chalk_downs", "flatcrown_veldt"])
def arena_strawking():
    s = S("arena_strawking", "The Promised Field", 45, 6, 45, 0, A,
          "A great square field, still tilled, with scarecrows standing in ranks. He will not pass one of his own on guard. Some have fallen and lie where they fell, with a post beside each; some ranks have gaps you could drive a cart through, and so could he. The straw stacks burn very well.")
    s.box(1, 0, 1, 43, 0, 43, 'tilled_soil'); s.walls(0, 0, 0, 44, 0, 44, 'cobble'); s.box(1, 1, 1, 43, 5, 43, 'air')
    for z in range(2, 43):
        for x in range(2, 43):
            if (x * 7 + z * 13) % 5 < 2 and x % 6 != 4 and z % 6 != 4: s.set(x, 1, z, 'hullgrain_ripe')
    for i, z in enumerate(range(4, 43, 6)):
        for j, x in enumerate(range(4, 43, 6)):
            s.set(x, 0, z, 'hardpan')
            if (i * 3 + j * 5) % 7 in (0, 3): s.set(x, 1, z, 'pine_fence'); s.set(x + 1, 1, z, 'hay_bale'); s.set(x + 1, 0, z, 'hardpan')      # fallen: the post stands, the straw lies
            elif (i + j * 2) % 9 == 4: s.set(x, 1, z, 'air')
            else: s.set(x, 1, z, 'scarecrow')
    s.box(19, 0, 19, 25, 0, 25, 'hardpan'); s.box(19, 1, 19, 25, 1, 25, 'air'); s.set(22, 1, 22, 'gourd_lantern'); s.set(22, 0, 22, 'cobble')
    for (x, z) in ((2, 2), (42, 2), (2, 42), (42, 42)): s.box(x - 1, 1, z - 1, x, 2, z, 'hay_bale'); s.box(x - 1, 0, z - 1, x, 0, z, 'hardpan')
    return s

@one(14, ["paleleaf_wood", "pinehold", "mistwood", "heather_moor"])
def arena_moonmoth():
    s = S("arena_moonmoth", "The Lamp Round", 35, 16, 35, 0, A,
          "A paved hilltop with eight shuttered lamps on a ring of plinths and one desk of eight levers in the middle. Whatever comes down from the moon lands by the brightest light. You decide which that is. There is a ninth lamp on the pole, with no lever, and it is not yours to decide.")
    c = 17; floor(s, c, 16.4, 'stone_tiles', rim='dressed_stone', cut=9)
    lamps = ring(c, 13, 8, 0.39)
    for i, (x, z) in enumerate(lamps):
        s.set(x, 0, z, 'russet_plate'); s.set(x, 1, z, 'carved_stone'); s.set(x, 2, z, 'twitch_spring'); s.set(x, 3, z, 'glim_lamp')
        s.set(x, 1, z, 'russet_plate')                                                # plinth of plate: carries the spark up
        lx, lz = ring(c, 3, 8, 0.39)[i]
        n = int(max(abs(x - lx), abs(z - lz)))
        for t in range(n + 1):
            px, pz = round(lx + (x - lx) * t / n), round(lz + (z - lz) * t / n); s.set(px, 0, pz, 'russet_plate')
        s.set(lx, 1, lz, 'hand_lever')
    s.set(c, 0, c, 'dressed_stone'); s.box(c, 1, c, c, 11, c, 'stone_pillar'); s.box(c, 12, c, c + 1, 12, c, 'carved_stone'); s.set(c + 1, 11, c, 'moth_lamp')
    for (x, z) in ring(c, 9, 4, 0.0): s.set(x, 1, z, 'bench')
    return s

@one(13, ["dry_steppe", "flatcrown_veldt", "ember_steppe"])
def arena_thunderhoof():
    s = S("arena_thunderhoof", "The Trampled Ground", 45, 8, 45, 1, A,
          "A pan of baked earth a bowshot across. Six stone stumps as thick as a house, each one already cracked on the side he comes from. Four wallows of mud and sinking sand, which he goes round at a run. Stand in front of a stump. Do not stand there long.")
    c = 22; g = 1
    s.disc(c, 0, c, 21.4, 'hardpan'); s.disc(c, 1, c, 21.4, 'hardpan')
    for y in range(2, 8): s.disc(c, y, c, 21.4, 'air')
    for (x, z) in ring(c, 13, 6, 0.2):
        s.box(x - 1, 2, z - 1, x + 1, 5, z + 1, 'dressed_stone'); s.swap('dressed_stone', 'cracked_stonework', 0.4, (x - 1, 2, z - 1, x + 1, 5, z + 1)); s.set(x, 6, z, 'rubble'); s.set(x + 2, 2, z, 'rubble')
    for i, (x, z) in enumerate(ring(c, 7, 4, 0.9)):
        s.disc(x, 1, z, 2.8, 'sinksand' if i % 2 else 'mud'); s.disc(x, 0, z, 2.8, 'mud')
    for (x, z) in ring(c, 20, 20):
        if (x + z) % 3: s.set(x, 2, z, 'stone_wall')
    s.set(c, 2, c, 'trail_marker'); s.set(c + 1, 2, c + 2, 'bone') if False else None
    return s

@one(16, ["saltflat", "dry_steppe", "glass_dunes", "singing_mesa"])
def arena_noontyrant():
    s = S("arena_noontyrant", "The Shade Walk", 45, 9, 45, 0, A,
          "A white square under the open sky, with what is left of a roofed walk round it: nine bays still covered, the rest fallen in. The dial in the middle has no shadow on it at any hour. Under a roof it cannot find you. Count the bays before you start, and count them again when it starts breaking them.")
    c = 22
    s.box(1, 0, 1, 43, 0, 43, 'chalk_tiles'); s.walls(0, 0, 0, 44, 0, 44, 'dressed_chalk'); s.box(1, 1, 1, 43, 8, 43, 'air')
    bays = []
    for k in range(6): bays += [(4 + k * 7, 3), (4 + k * 7, 39), (3, 4 + k * 7), (39, 4 + k * 7)]
    for i, (x, z) in enumerate(bays):
        whole = (i * 7) % 24 < 9
        for (dx, dz) in ((0, 0), (3, 0), (0, 3), (3, 3)): s.box(x + dx, 1, z + dz, x + dx, 4 if whole or (dx + dz + i) % 3 else 2, z + dz, 'chalk_pillar')
        if whole: s.box(x, 5, z, x + 3, 5, z + 3, 'stone_slab'); s.ok.update((a, 5, b) for a in range(x, x + 4) for b in range(z, z + 4))
        else: s.set(x + 1, 1, z + 2, 'rubble'); s.set(x + 2, 1, z + 1, 'stone_slab')
    s.disc(c, 0, c, 5.4, 'dressed_chalk'); s.set(c, 1, c, 'sundial'); s.set(c, 0, c, 'carved_chalk')
    for (x, z) in ring(c, 10, 4, 0.78): s.set(x, 1, z, 'urn'); s.set(x, 0, z, 'carved_chalk')
    return s

@one(18, ["highcrag", "dry_steppe", "saltflat", "sky_meadow"])
def arena_unmoored():
    s = S("arena_unmoored", "The Loose Hill", 43, 26, 43, 0, A,
          "A hill that came apart upward: boulders hanging at every height, turf side up, with the scar underneath. Four pylons of mutestone stand round it. Nothing that is magic all through can pass between two of them and stay in the air. The pylons are a long way apart and it knows where they are.")
    c = 21; floor(s, c, 20.4, 'gravel', cut=4); s.swap('gravel', 'stone', 0.4); s.disc(c, 0, c, 9, 'stone')
    r = s.rng
    for i in range(16):
        a = i * 2.4; d = 3 + (i * 5) % 14; y = 6 + (i * 7) % 15; rad = 1.4 + (i % 3) * 0.7
        x, z = round(c + d * math.cos(a)), round(c + d * math.sin(a))
        for yy in range(y, y + 3):
            rr = rad * (0.6 if yy == y else 1.0)
            for zz in range(z - 3, z + 4):
                for xx in range(x - 3, x + 4):
                    if (xx - x) ** 2 + (zz - z) ** 2 <= rr * rr: s.set(xx, yy, zz, 'meadow_turf' if yy == y + 2 else 'stone'); s.ok.add((xx, yy, zz))
        if i % 4 == 0: s.set(x, y + 3, z, 'tall_grass')
    for (x, z) in ring(c, 17, 4, 0.78): s.box(x, 0, z, x, 7, z, 'mutestone'); s.set(x, 8, z, 'carved_stone'); s.set(x + 1, 0, z, 'mutestone'); s.set(x, 0, z + 1, 'mutestone')
    for (x, z) in ring(c, 12, 3, 0.2): s.set(x, 1, z, 'loft_block'); s.set(x, 2, z, 'chain') if False else None; s.set(x, 2, z, 'stone'); s.ok.add((x, 2, z)); s.ok_loose.add((x, 1, z))
    return s

@one(20)
def arena_pilgrim():
    s = S("arena_pilgrim", "The Long Stations", 15, 8, 47, 0, A,
          "A paved way with seven pairs of pillars and a bench at each pair. It was built at the pace of the thing that walks it. Nobody has ever stopped it; several people have walked it to the end, a station at a time, and they say the last bench has the best view of any in the world.")
    s.box(4, 0, 0, 10, 0, 46, 'stone_tiles'); s.box(5, 0, 0, 9, 0, 46, 'dressed_stone'); s.box(3, 1, 0, 11, 7, 46, 'air')
    for i, z in enumerate(range(3, 46, 7)):
        for x in (3, 11): s.box(x, 0, z, x, 4 + (i % 2), z, 'stone_pillar'); s.set(x, 5 + (i % 2), z, 'carved_stone')
        if z + 2 < 47: s.set(2, 1, z + 2, 'bench'); s.set(12, 1, z + 2, 'candle'); s.set(12, 0, z + 2, 'carved_stone'); s.set(2, 0, z + 2, 'carved_stone')
        s.set(7, 0, z, 'carved_stone')
    s.set(7, 1, 45, 'shrine'); s.set(7, 0, 45, 'carved_stone'); s.set(6, 1, 46, 'trail_marker'); s.set(8, 1, 46, 'trail_marker')
    return s

@one(15, ["pinehold", "paleleaf_wood", "mistwood"])
def arena_pinefather():
    s = S("arena_pinefather", "The Felling", 45, 14, 45, 0, A,
          "A clearing cut in the oldest part of the hold, every stump as wide as a table, and round the edge the pines that were left, close as a fence. Among trees he is a forest. Out here he is a log with opinions. The loggers left their fires laid and did not come back for their axes.")
    c = 22; floor(s, c, 21.4, 'loam', cut=12); s.swap('loam', 'meadow_turf', 0.5)
    for i, (x, z) in enumerate(ring(c, 19.6, 22)):
        h = 8 + i % 4
        s.box(x, 1, z, x, h, z, 'pine_log'); s.disc(x, h - 2, z, 1.6, 'pine_leaves'); s.disc(x, h - 1, z, 1.2, 'pine_leaves'); s.set(x, h, z, 'pine_leaves'); s.set(x, h - 2, z, 'pine_log'); s.set(x, h - 1, z, 'pine_log')
        s.ok.update((a, b, d) for a in range(x - 2, x + 3) for b in range(h - 2, h + 1) for d in range(z - 2, z + 3))
    for i in range(26):
        a = i * 2.4; d = 3 + (i * 7) % 14
        x, z = round(c + d * math.cos(a)), round(c + d * math.sin(a)); s.set(x, 1, z, 'pine_log')
        if i % 5 == 0: s.set(x + 1, 1, z, 'pine_log'); s.set(x, 1, z + 1, 'pine_log'); s.set(x + 1, 1, z + 1, 'pine_log')
    for (x, z) in ring(c, 10, 4, 0.5): s.set(x, 0, z, 'cobble'); s.set(x, 1, z, 'brazier')
    for k in range(4): s.box(c - 2 + k, 1, c - 1, c - 2 + k, 1 + (k % 2), c + 1, 'pine_log')
    s.set(c + 3, 1, c, 'bench'); s.set(c + 3, 1, c + 1, 'barrel')
    return s

@one(22, ["highcrag", "sky_meadow", "singing_mesa"])
def arena_hollowhorn():
    s = S("arena_hollowhorn", "The Ringing Cut", 21, 16, 47, 0, A,
          "A cut through the rock, nine paces wide, with five bells hung across it on beams and ledges of loose stone held up by props. He charges what he hears. Ring a bell and be somewhere else. Knock out a prop when he is under it. He is blind, not stupid: each bell works once.")
    s.box(0, 0, 0, 20, 13, 46, 'stone'); s.box(6, 1, 0, 14, 15, 46, 'air'); s.box(6, 0, 0, 14, 0, 46, 'gravel'); s.box(0, 14, 0, 20, 15, 46, None); s.box(6, 14, 0, 14, 15, 46, 'air')
    for z in range(47):
        for x in (5, 15):
            if (x + z * 3) % 5 == 0: s.box(x, 9, z, x, 13, z, 'air')
    for i, z in enumerate(range(5, 46, 9)):
        s.box(5, 9, z, 15, 9, z, 'pine_beam'); s.set(10, 8, z, 'bell')
        zl = z + 4
        if zl < 45:                                                                 # a ledge of rubble on a prop, alternate sides
            x0 = 6 if i % 2 == 0 else 12
            s.box(x0, 6, zl, x0 + 2, 6, zl + 1, 'pine_plank'); s.box(x0, 7, zl, x0 + 2, 8, zl + 1, 'rubble'); px = x0 + 2 if i % 2 == 0 else x0
            s.box(px, 1, zl, px, 5, zl, 'pine_beam'); s.ok.update((a, 6, b) for a in range(x0, x0 + 3) for b in (zl, zl + 1))
    for z in (0, 46): s.set(7, 1, z, 'trail_marker'); s.set(13, 1, z, 'trail_marker')
    for y in range(1, 9): s.set(6, y, 23, 'ladder')
    s.box(6, 8, 22, 6, 8, 24, 'pine_plank'); s.ok.update([(6, 8, 22), (6, 8, 24)])
    return s

@one(24, ["snowfell", "highcrag", "rime_spires", "lichen_barrens"])
def arena_snowsleeper():
    s = S("arena_snowsleeper", "The Quiet Bowl", 43, 10, 43, 3, A,
          "A bowl of snow with one great drift in the middle that breathes. A path of wool has been laid in to it in a spiral, by people who came for the down. Everywhere else is scree that clatters and ice that cracks. The wind chimes on the rim were hung by somebody who did not like the people who came for the down.")
    c = 21; g = 3
    for k in range(4):
        r = 20.4 - k * 2.5
        s.disc(c, g - k, c, r, 'snow' if k < 3 else 'firn')
        for y in range(g - k + 1, 10): s.disc(c, y, c, r, 'air')
    s.dome(c, 1, c, 5.2, 'snow', squash=0.7, fill='snow')
    for i in range(150):                                                             # the wool spiral
        a = i * 0.16; r = 19 - i * 0.085
        x, z = round(c + r * math.cos(a)), round(c + r * math.sin(a))
        t = s.top(x, z, 0, 3)
        if t >= 0 and r > 6: s.set(x, t, z, 'wool_white')
    for i in range(46):
        a = i * 1.37; r = 7 + (i * 5) % 12
        x, z = round(c + r * math.cos(a)), round(c + r * math.sin(a)); t = s.top(x, z, 0, 3)
        if t >= 0 and s.get(x, t, z) != 'wool_white': s.set(x, t, z, 'clatter_scree' if i % 3 else 'candle_ice')
    for (x, z) in ring(c, 19.5, 8, 0.2): s.box(x, g + 1, z, x, g + 3, z, 'pine_fence'); s.set(x, g + 4, z, 'pine_slab'); s.set(x + (1 if x < c else -1), g + 4, z, 'pine_slab'); s.set(x + (1 if x < c else -1), g + 3, z, 'wind_chime'); s.ok.add((x + (1 if x < c else -1), g + 4, z))
    return s

def shell(s, sx, sy, sz):
    """Rock cells of a hollow with air beside or below them."""
    out = []
    for y in range(1, sy):
        for z in range(1, sz - 1):
            for x in range(1, sx - 1):
                if s.get(x, y, z) in ('deepstone', 'gloomeye', 'stone') and 'air' in (s.get(x + 1, y, z), s.get(x - 1, y, z), s.get(x, y, z + 1), s.get(x, y, z - 1), s.get(x, y - 1, z)): out.append((y, x, z))
    return out

@one(26, underground=True, y_min=8, y_max=22)
def arena_shardmother():
    s = S("arena_shardmother", "The Bell Chamber", 35, 16, 35, 0, A + ("underground",),
          "A geode you could lose a mill in. Her shards grow from the floor in a ring and the five bells on the pillars were tuned to them by someone who wanted the lot. Ring one and the nearest shards answer. Ring all five in the order of their size and she does. That is not the same as winning.")
    c = 17
    for y in range(16):
        for z in range(35):
            for x in range(35):
                d = ((x - c) / 16.4) ** 2 + ((z - c) / 16.4) ** 2 + ((y - 4) / 11.0) ** 2
                if d <= 1.0: s.set(x, y, z, 'air' if (d <= 0.8 and y >= 1) else ('deepstone' if (x * 3 + y * 5 + z * 7) % 6 else 'gloomeye'))
    # light in the rock, so the size of the place can be seen: lumen, thick in the crown of the geode and thin lower down
    for (y, x, z) in shell(s, 35, 16, 35):
        k = (x * 73 + y * 151 + z * 199) % 97
        if k < (6 if y >= 9 else 3 if y >= 3 else 0): s.set(x, y, z, 'lumen')
    for (x, z) in ring(c, 8, 7, 0.3): s.set(x, 1, z, 'keening_shard'); s.set(x, 2, z, 'stingspar') if (x + z) % 2 else s.set(x, 2, z, 'keening_shard')
    for i, (x, z) in enumerate(ring(c, 12, 5, 0.9)):
        h = 3 + i
        s.box(x, 1, z, x, h, z, 'deepstone_pillar'); s.set(x, h + 1, z, 'carved_deepstone'); s.set(x + (1 if x < c else -1), h + 1, z, 'carved_deepstone'); s.set(x + (1 if x < c else -1), h, z, 'bell'); s.ok.add((x + (1 if x < c else -1), h + 1, z))
    for (x, z) in ring(c, 5, 5, 0.1): s.set(x, 1, z, 'wellspar')
    s.set(c, 1, c, 'mother_geode') if False else s.set(c, 1, c, 'rain_geode')
    s.box(c - 1, 1, 30, c + 1, 3, 34, 'air'); s.box(c - 2, 0, 30, c + 2, 0, 34, 'deepstone'); s.box(c - 2, 1, 31, c - 2, 4, 34, 'deepstone'); s.box(c + 2, 1, 31, c + 2, 4, 34, 'deepstone'); s.box(c - 2, 4, 31, c + 2, 4, 34, 'deepstone')
    return s

@one(27, underground=True, y_min=10, y_max=26)
def arena_slagmother():
    s = S("arena_slagmother", "The Quenching Floor", 39, 14, 39, 0, A + ("underground",),
          "An old foundry floor. Emberflow in a ring channel, an island in the middle, four stone walks across. High on the wall, four cisterns, each stopped with one block of wen ore above a spout. In the ember she is quick. Wet, she is a statue. Somebody did the plumbing; you only have to open it at the right moment.")
    c = 19
    s.box(0, 0, 0, 38, 13, 38, 'dark_brick'); s.box(1, 1, 1, 37, 12, 37, 'air'); s.box(1, 0, 1, 37, 0, 37, 'glasstone_tiles')
    s.circ(c, 0, c, 13.4, 'emberflow', t=3.4); s.ok_loose.update((x, 0, z) for x in range(39) for z in range(39))
    for d in range(-14, 15):
        for w in (-1, 0, 1): s.set(c + d, 0, c + w, 'glasstone_tiles') if abs(d) > 9 else None; s.set(c + w, 0, c + d, 'glasstone_tiles') if abs(d) > 9 else None
    for (x, z, dx, dz) in ((c, 1, 0, 1), (c, 37, 0, -1), (1, c, 1, 0), (37, c, -1, 0)):          # cisterns in the wall, the plug, the spout over the walk
        tx, tz = x - dx, z - dz
        s.box(tx - abs(dz), 7, tz - abs(dx), tx + abs(dz), 9, tz + abs(dx), 'water'); s.ok_loose.update((a, b, d) for a in range(tx - 1, tx + 2) for b in (7, 8, 9) for d in range(tz - 1, tz + 2))
        s.set(x, 7, z, 'wen_ore'); s.set(x, 8, z, 'dark_brick'); s.set(x + dx, 7, z + dz, 'well_spout') if False else None
        s.set(x, 6, z, 'pine_plank'); s.set(x + dx, 6, z + dz, 'pine_plank'); s.ok.add((x + dx, 6, z + dz))
        for y in range(1, 6): s.set(x + (1 if dz else 0), y, z + (1 if dx else 0), 'ladder')
    s.box(0, 6, 0, 38, 10, 38, 'dark_brick') if False else None
    s.set(c, 1, c, 'forge'); s.set(c + 1, 1, c, 'kilnrock'); s.set(c - 2, 1, c + 2, 'bucket') if False else s.set(c - 2, 1, c + 2, 'barrel')
    s.box(c - 1, 1, 37, c + 1, 3, 38, 'air'); s.set(c, 7, 37, 'wen_ore')
    return s

@one(28, underground=True, y_min=26, y_max=50)
def arena_capfather():
    s = S("arena_capfather", "The Dark Garden", 37, 15, 37, 0, A + ("underground",),
          "A grotto he has gardened for longer than the village has had a name. Bouncecaps to climb by, shelves of conk to stand on, and seams of salt in the wall that he grows nothing near. Four lamps on levers, all dark, because he saw to it. Every blow comes back as spores. Bring light, or salt, or better manners.")
    c = 18
    for y in range(15):
        for z in range(37):
            for x in range(37):
                d = ((x - c) / 17.4) ** 2 + ((z - c) / 17.4) ** 2 + ((y - 2) / 12.0) ** 2
                if d <= 1.0: s.set(x, y, z, 'air' if (d <= 0.82 and y >= 1) else 'stone')
    # The floor stays as dark as he likes it. High in the vault a few veins of lumen, like stars, show how large it is.
    for (y, x, z) in shell(s, 37, 15, 37):
        if y >= 7 and (x * 73 + y * 151 + z * 199) % 89 < 5: s.set(x, y, z, 'lumen')
    for z in range(37):
        for x in range(37):
            if s.get(x, 1, z) == 'air' and s.get(x, 0, z) == 'stone': s.set(x, 0, z, 'peat')
    for i, (x, z) in enumerate(ring(c, 10, 9, 0.2)):
        s.set(x, 1, z, 'bouncecap' if i % 3 else 'spiritcap')
        if i % 3 == 0: s.box(x + 1, 1, z, x + 1, 2 + i % 4, z, 'mossbeard_log'); s.set(x + 2, 2 + i % 4, z, 'shelfconk'); s.set(x + 1, 3 + i % 4, z + 1, 'shelfconk'); s.ok.update([(x + 2, 2 + i % 4, z), (x + 1, 3 + i % 4, z + 1)])
    for (x, z) in ring(c, 6, 14, 0.5): s.set(x, 1, z, ('puffcap', 'loafcap', 'shadecap', 'inkcap')[(x + z) % 4])
    for (x, z) in ring(c, 13.5, 4, 0.78):
        s.set(x, 0, z, 'russet_plate'); s.set(x, 1, z, 'twitch_spring'); s.set(x, 2, z, 'glim_lamp'); s.set(x + 1, 0, z, 'russet_plate'); s.set(x + 1, 1, z, 'hand_lever')
    for (x, z) in ring(c, 16.6, 6, 0.3):
        for y in (2, 3): s.set(x, y, z, 'salt_crystal')
    s.box(c - 1, 1, 33, c + 1, 3, 36, 'air'); s.box(c - 2, 0, 32, c + 2, 0, 36, 'stone'); s.box(c - 2, 4, 33, c + 2, 4, 36, 'stone'); s.box(c - 2, 1, 33, c - 2, 3, 36, 'stone'); s.box(c + 2, 1, 33, c + 2, 3, 36, 'stone')
    return s

# ------------------------------------------------------------------------------------------------ the six story bosses
@one(19)
def arena_echo():
    s = S("arena_echo", "The Whispering Round", 39, 10, 39, 0, A + ("story",),
          "A round court cut in four: two quarters floored in wool, two in scree. Tone pipes stand round the wall. What lives here is made of what it hears, and it is only as strong as the last loud thing. Walk on the wool. Make it step on the scree.")
    c = 19; floor(s, c, 18.4, 'dressed_stone', rim='carved_stone', cut=8)
    for z in range(39):
        for x in range(39):
            if s.get(x, 0, z) == 'dressed_stone' and math.hypot(x - c, z - c) < 17:
                q = (x > c) != (z > c)
                s.set(x, 0, z, 'wool_black' if q else 'clatter_scree'); s.ok_loose.add((x, 0, z))
    s.box(c - 1, 0, 0, c + 1, 0, 38, 'dressed_stone'); s.box(0, 0, c - 1, 38, 0, c + 1, 'dressed_stone'); s.disc(c, 0, c, 3.4, 'mutestone')
    for i, (x, z) in enumerate(ring(c, 17, 16, 0.2)): s.set(x, 1, z, 'tone_pipe' if i % 2 else 'stone_pillar'); s.set(x, 2, z, 'stone_pillar') if i % 2 == 0 else None
    for (x, z) in ring(c, 9, 4, 0.78): s.box(x, 1, z, x, 4, z, 'stone_pillar'); s.set(x, 5, z, 'carved_stone'); s.set(x + 1, 5, z, 'carved_stone'); s.set(x + 1, 4, z, 'clapper_bell'); s.ok.add((x + 1, 5, z))
    s.set(c, 1, c, 'listening_shell')
    return s

@one(21)
def arena_reflection():
    s = S("arena_reflection", "The Hall of Glass", 39, 9, 39, 0, A + ("story",),
          "A low maze of glass block and mirrors under the sky, with a lamp at every turning. It looks exactly like you, a moment late. Mirrors show which of you is which, and lamps are how it sees, and you can break either. Decide which you need more.")
    s.box(0, 0, 0, 38, 0, 38, 'glazed_tile_white'); s.box(0, 1, 0, 38, 8, 38, 'air'); s.walls(0, 0, 0, 38, 0, 38, 'dressed_chalk')
    for z in range(3, 36, 4):
        for x in range(3, 36, 4):
            k = (x * 5 + z * 3) % 7
            if (x, z) == (19, 19): continue
            if k < 3: s.box(x, 1, z, x + (2 if k == 0 else 0), 2, z + (2 if k == 1 else 0), 'glass_block')
            elif k == 3: s.set(x, 0, z, 'carved_chalk'); s.set(x, 1, z, 'mirror'); s.set(x, 2, z, 'mirror')
            elif k == 4: s.set(x, 1, z, 'lamp_post')
            elif k == 5: s.box(x, 1, z, x, 2, z, 'smoked_glass')
    s.disc(19, 0, 19, 3.4, 'glazed_tile_blue'); s.box(18, 1, 18, 20, 3, 20, 'air'); s.set(19, 1, 19, 'mirror'); s.set(19, 2, 19, 'mirror'); s.set(19, 0, 19, 'carved_chalk')
    return s

@one(23)
def arena_weight():
    s = S("arena_weight", "The Balance", 41, 22, 17, 0, A + ("story",),
          "A balance the size of a hall: one beam, two pans on chains, one high and one low, though both are empty. What you fight here weighs whatever you believe it weighs. The planks on the floor throw you up to the pans. The blocks under the roof will go up if let. Change the sum.")
    s.box(0, 0, 0, 40, 0, 16, 'stone_tiles'); s.box(0, 1, 0, 40, 21, 16, 'air')
    s.box(19, 1, 7, 21, 16, 9, 'dressed_stone'); s.box(4, 17, 8, 36, 17, 8, 'pine_beam'); s.box(18, 17, 7, 22, 18, 9, 'carved_stone')
    for (cx, y) in ((8, 6), (32, 11)):
        s.disc(cx, y, 8, 4.4, 'russet_plate'); s.circ(cx, y + 1, 8, 4.4, 'russet_grille')
        for (dx, dz) in ((-3, 0), (3, 0), (0, -3), (0, 3)):
            for yy in range(y + 1, 17): s.set(cx + dx, yy, 8 + dz, 'chain')
            s.set(cx + dx, 17, 8 + dz, 'pine_beam')
        s.ok.update((x, yy, z) for x in range(cx - 5, cx + 6) for z in range(3, 14) for yy in range(y, 18))
    for (x, z) in ((8, 14), (32, 14), (8, 2), (32, 2)): s.set(x, 0, z, 'twitch_spring'); s.set(x, 1, z, 'kick_plate_cocked'); s.set(x, 0, z, 'stone_tiles')
    for x in (14, 26): s.set(x, 16, 8, 'loft_block'); s.ok.add((x, 16, 8)); s.ok_loose.add((x, 16, 8))
    s.set(20, 1, 12, 'scales'); s.set(20, 0, 12, 'carved_stone')
    return s

@one(25)
def arena_hour():
    s = S("arena_hour", "The Dial", 43, 10, 43, 0, A + ("story",),
          "A clock face you can walk on, with twelve pillars for the hours and the two hands raised as stone walks. It fights you an hour at a time: where the long hand lies, it is quick; where the short one lies, you are. Day stones at four of the hours wake at dawn and tell you which is which.")
    c = 21; floor(s, c, 20.4, 'chalk_tiles', rim='dark_brick', cut=8)
    for i, (x, z) in enumerate(ring(c, 17.5, 12, -math.pi / 2)):
        h = 3 if i % 3 else 5
        s.box(x, 1, z, x, h, z, 'stone_pillar'); s.set(x, h + 1, z, 'day_stone' if i % 3 == 0 else 'carved_stone'); s.set(x, 0, z, 'dark_brick')
    for (ang, ln, blk) in ((-0.9, 15, 'dressed_stone'), (1.7, 9, 'dark_brick')):                 # the hands: walks one block high
        for t in range(0, ln * 2):
            d = t / 2.0
            x, z = round(c + d * math.cos(ang)), round(c + d * math.sin(ang))
            s.set(x, 1, z, blk); s.set(x + 1, 1, z, blk)
    s.disc(c, 1, c, 2.4, 'carved_stone'); s.set(c, 2, c, 'clock')
    for (x, z) in ring(c, 11, 60):
        if s.get(x, 0, z) == 'chalk_tiles' and (x + z) % 5 == 0: s.set(x, 0, z, 'deepstone_tiles')
    return s

@one(27)
def arena_tide():
    s = S("arena_tide", "The Lock", 37, 12, 29, 4, A + ("story",),
          "A stone basin with a floor of channels and four raised walks, a full cistern at one end and a drain at the other. The cistern has a plug. The drain has a grate on a lever. It is strong in the wet and slow in the dry and you are the other way about. Whoever holds the lever holds the hour.")
    g = 4
    s.box(0, 0, 0, 36, g, 28, 'dressed_stone'); s.box(2, 1, 2, 34, 11, 26, 'air'); s.box(0, g + 1, 0, 36, 11, 28, None); s.box(2, g + 1, 2, 34, 11, 26, 'air')
    for z in (6, 11, 17, 22): s.box(2, 1, z, 34, 2, z + 1, 'dressed_stone')                   # walks
    for x in (10, 18, 26): s.box(x, 1, 2, x, 1, 26, 'stone_slab');
    s.box(28, 5, 9, 36, 10, 19, 'dressed_stone'); s.box(30, 6, 10, 35, 10, 18, 'water'); s.ok_loose.update((x, y, z) for x in range(30, 36) for y in range(6, 11) for z in range(10, 19))
    s.box(29, 6, 10, 29, 10, 18, 'dressed_stone'); s.set(29, 6, 14, 'wen_ore'); s.box(28, 6, 10, 28, 10, 18, 'air'); s.box(28, 5, 9, 28, 5, 19, 'dressed_stone')
    s.box(28, 1, 12, 28, 4, 12, 'ladder') if False else None
    for y in range(1, 6): s.set(27, y, 19, 'ladder')
    s.box(28, 1, 9, 28, 4, 19, 'dressed_stone')
    s.set(2, 0, 14, 'twitch_spring'); s.set(2, 1, 14, 'bar_grate'); s.set(1, 1, 14, 'air'); s.set(1, 0, 14, 'air'); s.set(0, 1, 14, 'air')      # the drain
    for x in range(3, 8): s.set(x, 0, 14, 'russet_plate')
    s.set(7, 0, 15, 'russet_plate'); s.set(7, 1, 15, 'dressed_stone'); s.set(7, 2, 15, 'dressed_stone'); s.set(7, 3, 15, 'hand_lever'); s.set(7, 1, 14, 'russet_plate'); s.set(7, 2, 14, 'russet_plate')
    for i in range(4): s.set(18, 1 + i, 27 - 0, 'air');
    for i in range(g): s.set(17, 1 + i, 26 - i, 'stone_stairs') if False else None
    for y in range(1, g + 1): s.set(34, y, 3, 'ladder')
    return s

@one(31)
def arena_author():
    s = S("arena_author", "The Margin", 45, 12, 45, 0, A + ("story", "final"),
          "A blank page, forty paces square, with a red rule down one side and nothing written. Nine pillars stand in the margin. Three wells of ink stand open. Whatever you meet here is made of what you have done, and the ground takes notes: where you stand too long, the page remembers.")
    s.box(0, 0, 0, 44, 0, 44, 'chalk_tiles'); s.box(0, 1, 0, 44, 11, 44, 'air'); s.box(6, 0, 0, 6, 0, 44, 'wool_red')
    for i in range(9): s.box(3, 1, 3 + i * 4 + (i // 3) * 2, 3, 5, 3 + i * 4 + (i // 3) * 2, 'chalk_pillar'); s.set(3, 6, 3 + i * 4 + (i // 3) * 2, 'tally_tray'); s.set(3, 0, 3 + i * 4 + (i // 3) * 2, 'carved_chalk')
    for (x, z) in ((16, 10), (34, 22), (20, 36)): s.disc(x, 0, z, 2.6, 'dark_brick'); s.disc(x, 0, z, 1.6, 'pitchseep')
    for z in range(8, 40, 4):
        for x in range(10, 42):
            if (x * 3 + z) % 17 == 0: s.set(x, 0, z, 'dressed_chalk')
    s.set(25, 1, 22, 'chair'); s.set(25, 0, 22, 'carved_chalk')
    return s

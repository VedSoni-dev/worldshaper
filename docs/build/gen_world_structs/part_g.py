"""The story's places (docs/PEAK.md 1): nine Leaf sites that each break one rule of the world where you can see it, the final place,
and the small clue spots. Every one exists once per world (`unique`: distance from the origin in hundreds of blocks)."""
import math
from lib import S
from part_b import gable

WORLD = []
def one(dist, biomes=(), file='world', **kw):
    def deco(fn):
        WORLD.append((fn, dict(biomes=list(biomes), spacing=0, chance=dist, unique=True, file=file, y_min=kw.get('y_min', 0), y_max=kw.get('y_max', 0), underground=kw.get('underground', False)))); return fn
    return deco
LEAF = ("find", "story", "leaf")
CLUE = ("find", "story", "clue")

# ------------------------------------------------------------------------------------------------ the nine Leaves
@one(9)
def leaf_gravity():
    s = S("leaf_gravity", "The Unfallen Hall", 25, 22, 25, 0, LEAF,
          "A stone hall in the act of falling down, and not doing it. The roof hangs in pieces above the walls it left. A stair of loose stones climbs the air to the strongbox, which is resting on nothing with great confidence.")
    s.box(4, 0, 4, 20, 0, 20, 'stone_tiles'); s.walls(5, 1, 5, 19, 3, 19, 'dressed_stone'); s.box(11, 1, 19, 13, 3, 19, 'air')
    for (x, z) in ((8, 8), (16, 8), (8, 16), (16, 16)): s.box(x, 1, z, x, 4, z, 'stone_pillar')
    r = s.rng
    for z in range(3, 22):                                            # the upper walls, risen and drifting outward
        for x in range(3, 22):
            edge = x in (5, 19) or z in (5, 19)
            if edge and 5 <= x <= 19 and 5 <= z <= 19:
                for y in (4, 5, 6):
                    if r.random() < 0.62:
                        dx = (1 if x > 12 else -1) * (y - 3) // 2 if x in (5, 19) else 0; dz = (1 if z > 12 else -1) * (y - 3) // 2 if z in (5, 19) else 0
                        s.set(x + dx, y + 2 + (x * 3 + z) % 3, z + dz, 'dressed_stone' if r.random() < 0.8 else 'cracked_stonework'); s.ok.add((x + dx, y + 2 + (x * 3 + z) % 3, z + dz))
    for z in range(5, 20, 2):                                         # the roof, in flat pieces, higher in the middle
        for x in range(5, 20, 2):
            if r.random() < 0.7:
                y = 13 + (3 - int(math.hypot(x - 12, z - 12) / 3.2)) + r.randint(0, 1)
                for (a, b) in ((0, 0), (1, 0), (0, 1), (1, 1)):
                    if r.random() < 0.85: s.set(x + a, y, z + b, 'stone_slab'); s.ok.add((x + a, y, z + b))
    for i, (x, z) in enumerate(((12, 15), (10, 14), (9, 12), (10, 10), (12, 9), (14, 10), (15, 12), (14, 13))):   # the stair of nothing
        s.set(x, 2 + i, z, 'stone_slab' if i % 2 else 'cracked_stonework'); s.ok.add((x, 2 + i, z))
    s.box(11, 10, 11, 13, 10, 13, 'stone_tiles'); s.set(12, 11, 12, 'strongbox'); s.set(11, 11, 11, 'candle'); s.ok.update((x, 10, z) for x in (11, 12, 13) for z in (11, 12, 13))
    for (x, y, z) in ((7, 3, 12), (17, 5, 11), (12, 6, 7), (6, 7, 17), (18, 8, 6)): s.set(x, y, z, 'rubble'); s.ok.add((x, y, z)); s.ok_loose.add((x, y, z)); s.set(x, y - 1, z, 'cracked_stonework'); s.ok.add((x, y - 1, z))
    s.set(12, 1, 12, 'cushion'); s.set(7, 1, 17, 'urn'); s.set(17, 1, 7, 'clay_pot')
    return s

@one(11, ["dry_steppe", "chalk_downs", "saltflat", "flatcrown_veldt"])
def leaf_light():
    s = S("leaf_light", "The Court of Painted Shadows", 29, 12, 29, 0, LEAF,
          "A white court round a pillar of noonstone. Every column has its shadow laid in black tile, and every shadow points at the light. One shadow has no column at all. It leads to the box, and it is the only one that moves if you watch it, which you should not.")
    c = 14
    s.disc(c, 0, c, 13.4, 'chalk_tiles'); s.circ(c, 0, c, 13.4, 'dressed_chalk'); s.disc(c, 0, c, 2.6, 'deepstone_tiles')
    for y in range(1, 13): s.disc(c, y, c, 13.4, 'air') if y < 9 else None
    s.box(c, 1, c, c, 8, c, 'noonstone'); s.set(c, 9, c, 'lumen_glass'); s.set(c, 0, c, 'carved_chalk')
    for i in range(8):
        a = i * math.pi / 4 + 0.2
        px, pz = round(c + 9.5 * math.cos(a)), round(c + 9.5 * math.sin(a))
        s.box(px, 1, pz, px, 5, pz, 'chalk_pillar'); s.set(px, 6, pz, 'carved_chalk')
        for k in range(1, 6): s.set(round(px - k * math.cos(a)), 0, round(pz - k * math.sin(a)), 'plaster_soot')      # towards the light
    a = 2.75
    for k in range(3, 12): s.set(round(c + k * math.cos(a)), 0, round(c + k * math.sin(a)), 'plaster_soot')             # the shadow of nothing
    bx, bz = round(c + 12 * math.cos(a)), round(c + 12 * math.sin(a))
    s.set(bx, 1, bz, 'strongbox'); s.set(bx, 0, bz, 'plaster_soot')
    for (x, z) in ((c + 5, c + 5), (c - 6, c + 3)): s.set(x, 1, z, 'shuttered_lantern_dark') if False else s.set(x, 1, z, 'glim_lamp')
    s.set(c - 3, 1, c - 9, 'sundial'); s.set(c + 2, 1, c + 11, 'cushion')
    return s

@one(13, ["paleleaf_wood", "blossom_terraces", "chalk_downs", "heather_moor"])
def leaf_scale():
    s = S("leaf_scale", "The Big Table", 31, 24, 23, 0, LEAF,
          "A table and a chair for someone forty times your size, and under the table a cottage for someone exactly your size, with smoke stains on the underside of the tabletop. Up top: a cup, a candle, a plate, and on the plate, the box. There is a ladder up one leg, put there by the cottager.")
    for (x, z) in ((3, 3), (24, 3), (3, 16), (24, 16)): s.box(x, 0, z, x + 2, 13, z + 2, 'pine_beam')
    s.box(2, 14, 2, 27, 15, 19, 'pine_plank'); s.box(2, 12, 2, 27, 13, 2, 'pine_beam'); s.box(2, 12, 19, 27, 13, 19, 'pine_beam')
    for y in range(1, 16): s.set(6, y, 4, 'ladder')
    s.set(6, 14, 4, 'ladder'); s.set(6, 15, 4, 'ladder'); s.set(6, 16, 4, 'air')
    gable(s, 11, 0, 8, 7, 5, 'half_timber', 'thatch', 'paleleaf_beam', h=3, base='cobble', floor='paleleaf_plank')        # the cottage underneath
    s.set(14, 1, 12, 'paleleaf_door'); s.set(14, 2, 12, 'paleleaf_door'); s.set(12, 1, 9, 'bed'); s.set(16, 1, 9, 'hearth'); s.set(16, 1, 11, 'table'); s.set(15, 1, 11, 'chair'); s.set(12, 1, 11, 'clay_pot')
    s.set(16, 13, 9, 'plaster_soot'); s.set(15, 13, 9, 'plaster_soot'); s.set(16, 13, 10, 'plaster_soot')
    s.disc(13, 16, 10, 4.3, 'chalk_tiles'); s.circ(13, 17, 10, 4.3, 'dressed_chalk'); s.set(13, 17, 10, 'strongbox'); s.set(11, 17, 9, 'hay_bale')       # the plate, a crumb
    s.disc(21, 16, 6, 2.4, 'dressed_chalk', 21); s.disc(21, 17, 6, 1.4, 'air', 21); s.set(21, 17, 6, 'water'); s.ok_loose.add((21, 17, 6)); s.set(24, 19, 6, 'dressed_chalk'); s.set(24, 18, 6, 'dressed_chalk'); s.set(23, 20, 6, 'dressed_chalk'); s.set(23, 17, 6, 'dressed_chalk')   # the cup
    s.ok.update([(24, 19, 6), (24, 18, 6), (23, 20, 6)])
    s.box(6, 16, 14, 7, 21, 15, 'wool_white'); s.set(6, 22, 14, 'lumen_glass'); s.set(7, 22, 15, 'lumen_glass'); s.set(6, 23, 15, 'lumen_glass')               # the candle
    # the chair, east of the table
    for (x, z) in ((28, 7), (30, 7), (28, 13), (30, 13)): s.box(x, 0, z, x, 8, z, 'pine_beam')
    s.box(28, 9, 7, 30, 9, 13, 'pine_plank'); s.box(30, 10, 7, 30, 22, 7, 'pine_beam'); s.box(30, 10, 13, 30, 22, 13, 'pine_beam')
    for y in (13, 17, 21): s.box(30, y, 8, 30, y + 1, 12, 'pine_plank')
    s.set(29, 10, 10, 'cushion')
    return s

@one(15)
def leaf_time():
    s = S("leaf_time", "The Hour That Stayed", 27, 20, 27, 0, LEAF,
          "Twelve clocks in a ring, all correct, all stopped. Inside the ring a tower is a third of the way through falling over and a bucket is half way through being spilled. The tree in the middle is in spring on one side and deep winter on the other. The box is where the tower will land.")
    c = 13
    s.disc(c, 0, c, 12.4, 'stone_tiles')
    for z in range(27):
        for x in range(27):
            if s.get(x, 0, z) and x < c: s.set(x, 0, z, 'snow' if (x * 5 + z * 3) % 4 else 'firn')
            elif s.get(x, 0, z) and (x * 7 + z) % 5: s.set(x, 0, z, 'meadow_turf')
    for i in range(12):
        a = i * math.pi / 6
        x, z = round(c + 11 * math.cos(a)), round(c + 11 * math.sin(a)); s.set(x, 0, z, 'carved_stone'); s.set(x, 1, z, 'clock')
    s.box(c, 1, c, c, 6, c, 'paleleaf_log')                                         # the tree of two seasons
    for y in (5, 6, 7, 8):
        r = 3.4 if y in (6, 7) else 2.3
        for z in range(27):
            for x in range(c, 27):
                if (x - c) ** 2 + (z - c) ** 2 <= r * r and (x, z) != (c, c): s.set(x, y, z, 'paleleaf_leaves')
    for (dx, dy, dz) in ((-1, 5, 0), (-2, 6, 0), (-1, 6, -1), (-2, 7, 1), (-1, 4, 1), (-3, 7, 0)): s.set(c + dx, dy, c + dz, 'paleleaf_log')
    for (x, z, b) in ((c + 3, c + 2, 'daisy'), (c + 2, c - 3, 'poppy'), (c + 5, c, 'bluebell'), (c + 4, c - 2, 'tall_grass'), (c - 3, c + 2, 'frostlace'), (c - 4, c - 1, 'hoar_bloom'), (c - 2, c - 4, 'frostlace')): s.set(x, 1, z, b)
    for i in range(12):                                                             # the tower, leaning further with every course
        x0 = 4 + (i * i) // 14; y = 1 + i - (i * i) // 40
        s.box(x0, y, 19, x0 + 2, y, 21, 'dressed_stone' if i % 3 else 'cracked_stonework'); s.ok.update((x, y, z) for x in range(x0, x0 + 3) for z in (19, 20, 21))
        if 0 < i < 11: s.set(x0 + 1, y, 20, 'air')
    s.set(16, 1, 20, 'strongbox'); s.set(15, 12, 20, 'weathervane') if False else None
    s.set(20, 1, 7, 'barrel'); s.ok.add((20, 1, 7))                                 # the bucket and its water, held in the air
    for i, (dx, dy) in enumerate(((1, 2), (2, 2), (3, 1), (4, 0))): s.set(20 + dx, 1 + dy, 7, 'old_ice'); s.ok.add((20 + dx, 1 + dy, 7))
    s.set(c, 1, c + 5, 'sundial'); s.set(c - 6, 1, c + 6, 'bench')
    return s

@one(17, ["highcrag", "pinehold", "heather_moor", "sky_meadow"])
def leaf_water():
    s = S("leaf_water", "The River that Climbs", 15, 17, 35, 0, LEAF,
          "Seven stone basins up a hillside, each brim-full, each spilling into the one above. At the bottom, where a river would start, is a dry bowl with moss in it and a bucket. Fish live in the top pool. They got there the usual way: they swam upstream.")
    for i in range(7):
        z0 = 30 - i * 4; y = 1 + i * 2
        s.box(2, 0, z0 - 4, 12, y, z0 + 3, 'cobble'); s.box(3, y, z0 - 3, 11, y, z0 + 2, 'dressed_stone'); s.box(4, y, z0 - 2, 10, y, z0 + 1, 'water')
        s.ok_loose.update((x, y, z) for x in range(4, 11) for z in range(z0 - 2, z0 + 2))
        s.box(3, y + 1, z0 - 4, 11, y + 6, z0 + 3, 'air') if i < 6 else None
    for i in range(7):                                                              # re-lay each basin after the cuts
        z0 = 30 - i * 4; y = 1 + i * 2
        s.box(3, y, z0 - 3, 11, y, z0 + 2, 'dressed_stone'); s.box(4, y, z0 - 2, 10, y, z0 + 1, 'water'); s.set(7, y, z0 + 2, 'mossy_stonework'); s.set(1, y, z0, 'cobble'); s.set(13, y, z0, 'cobble')
        for k in range(i): s.set(1, 1 + k * 2 + 1, 30 - k * 4 - 2, 'cobble') if False else None
    for i in range(7): s.box(12, 0, 30 - i * 4 - 4, 13, 1 + i * 2, 30 - i * 4 + 3, 'cobble'); s.set(13, 2 + i * 2, 30 - i * 4, 'stone_stairs'); s.set(13, 1 + i * 2, 30 - i * 4 + 2, 'stone_stairs')    # steps beside
    s.box(3, 0, 31, 11, 0, 34, 'cobble'); s.box(4, 0, 32, 10, 0, 33, 'mossy_cobble'); s.set(7, 1, 33, 'barrel'); s.set(5, 1, 32, 'springmoss'); s.set(9, 1, 33, 'springmoss')                         # the dry source
    yt = 13
    s.set(7, yt, 6, 'dressed_stone'); s.set(7, yt + 1, 6, 'strongbox'); s.set(5, yt + 1, 5, 'ringlily'); s.set(9, yt + 1, 7, 'ringlily'); s.set(4, yt, 4, 'dressed_stone'); s.set(4, yt + 1, 4, 'fish_trap')
    return s

@one(19)
def leaf_sound():
    s = S("leaf_sound", "The Deaf Choir", 29, 10, 29, 4, LEAF,
          "A round theatre of stone seats, every one of them facing away from the stage. The stage is floored in wool and ringed with mutestone. Bells hang over it with no clappers. Round the rim, a hundred listening shells, pointed inward. Whatever was sung here, somebody made very sure it stayed.")
    c = 14; g = 4
    for y in range(0, 10): s.disc(c, y, c, 13.4, 'air') if y > g else None
    for k in range(5):                                                              # terraces stepping down to the stage
        r = 13.4 - k * 2.2; y = g - k
        s.disc(c, y, c, r, 'dressed_stone');
        for yy in range(y + 1, g + 1): s.disc(c, yy, c, r, 'air')
    for k in range(4):
        r = 12.3 - k * 2.2; y = g - k
        n = int(r * 2.2)
        for i in range(n):
            a = i * 2 * math.pi / n
            x, z = round(c + r * math.cos(a)), round(c + r * math.sin(a))
            if abs(x - c) < 2 and z > c: continue                                    # the aisle
            if s.get(x, y, z) == 'dressed_stone' and s.get(x, y + 1, z) == 'air': s.set(x, y + 1, z, 'chair')
    s.disc(c, 0, c, 4.6, 'mutestone'); s.disc(c, 0, c, 3.5, 'wool_black'); s.set(c, 0, c, 'wool_red')
    for (x, z) in ((c - 3, c), (c + 3, c)): s.box(x, 1, z, x, 5, z, 'stone_pillar')
    s.box(c - 3, 6, c, c + 3, 6, c, 'carved_stone'); s.set(c - 1, 5, c, 'bell'); s.set(c + 1, 5, c, 'bell'); s.set(c, 5, c, 'clapper_bell')
    s.set(c, 1, c, 'strongbox'); s.set(c - 2, 1, c + 2, 'tone_pipe'); s.set(c - 1, 1, c + 3, 'tone_pipe'); s.set(c + 1, 1, c + 3, 'tone_pipe'); s.set(c + 2, 1, c + 2, 'tone_pipe'); s.set(c, 1, c - 3, 'drover_horn')
    for i in range(40):
        a = i * 2 * math.pi / 40
        x, z = round(c + 13 * math.cos(a)), round(c + 13 * math.sin(a))
        if i % 2 == 0 and s.get(x, g, z) == 'dressed_stone': s.set(x, g + 1, z, 'listening_shell')
    return s

@one(21, ["paleleaf_wood", "blossom_terraces", "amber_grove", "mistwood"])
def leaf_space():
    s = S("leaf_space", "The House Inside Out", 19, 9, 19, 0, LEAF,
          "A cottage built the wrong way through. The bed, the table, the bookshelf and the rugs are outside, tidy, in the weather. Indoors there is a meadow with a pond and a tree and no roof. The door opens inward onto the outdoors. The chimney smokes into the house.")
    s.walls(5, 1, 5, 13, 4, 13, 'half_timber'); s.walls(5, 1, 5, 13, 1, 13, 'cobble')
    for (x, z) in ((5, 5), (13, 5), (5, 13), (13, 13)): s.box(x, 1, z, x, 4, z, 'paleleaf_beam')
    s.box(6, 0, 6, 12, 0, 12, 'meadow_turf'); s.set(9, 1, 13, 'paleleaf_door'); s.set(9, 2, 13, 'paleleaf_door')
    for (x, z) in ((5, 9), (13, 9), (9, 5)): s.set(x, 2, z, 'bullseye_pane')
    s.box(9, 1, 9, 9, 4, 9, 'paleleaf_log'); s.disc(9, 4, 9, 2.4, 'paleleaf_leaves'); s.disc(9, 5, 9, 1.5, 'paleleaf_leaves'); s.set(9, 4, 9, 'paleleaf_log')
    s.set(7, 0, 11, 'water'); s.set(7, 0, 10, 'water'); s.ok_loose.update([(7, 0, 11), (7, 0, 10)]); s.set(7, 1, 10, 'ringlily') if False else None
    for (x, z, b) in ((11, 7, 'daisy'), (7, 7, 'tall_grass'), (11, 11, 'bluebell'), (6, 8, 'poppy'), (12, 9, 'tall_grass')): s.set(x, 1, z, b)
    # the furniture, outdoors against the walls; the roof, laid on the ground round the house as a skirt
    for x in range(3, 16):
        for z in range(3, 16):
            if (x in (3, 4, 14, 15) or z in (3, 4, 14, 15)) and s.get(x, 0, z) is None: s.set(x, 0, z, 'brick_tiles' if (x + z) % 2 else 'clay_ridge')
    s.set(4, 1, 7, 'bed'); s.set(4, 1, 8, 'rug_red'); s.set(4, 1, 11, 'bookshelf'); s.set(4, 2, 11, 'bookshelf'); s.set(14, 1, 7, 'table'); s.set(15, 1, 7, 'chair'); s.set(14, 2, 7, 'candle'); s.set(14, 1, 11, 'strongbox'); s.set(14, 1, 10, 'rug_blue')
    s.set(8, 1, 4, 'hearth'); s.box(8, 2, 4, 8, 5, 4, 'dark_brick'); s.set(8, 2, 4, 'air'); s.set(8, 2, 4, 'dark_brick'); s.set(10, 1, 14, 'wool_rug'); s.set(8, 1, 14, 'lamp_post'); s.set(11, 1, 4, 'barrel')
    s.set(8, 4, 5, 'dark_brick'); s.set(8, 5, 5, 'dark_brick'); s.set(8, 5, 6, 'dark_brick'); s.ok.update([(8, 5, 6)])            # the flue bends indoors
    return s

@one(23, ["snowfell", "rime_spires", "highcrag", "pinehold", "lichen_barrens"])
def leaf_heat():
    s = S("leaf_heat", "The Cold Hearth", 21, 10, 21, 0, LEAF,
          "A fire of ice. It burns blue in a hearth of older ice, and everything within eight paces of it is frozen in a perfect circle, benches and all. Outside the circle the ground is scorched to glass. Six lit braziers stand in the snow and melt nothing. The box is in the fire.")
    c = 10
    s.disc(c, 0, c, 10.2, 'glasstone'); s.swap('glasstone', 'ash', 0.35); s.disc(c, 0, c, 8.2, 'snow'); s.disc(c, 0, c, 5.0, 'firn'); s.disc(c, 0, c, 2.4, 'old_ice')
    for y in range(1, 9): s.disc(c, y, c, 10.2, 'air') if y < 6 else None
    s.circ(c, 1, c, 2.4, 'old_ice'); s.set(c, 1, c, 'strongbox')
    for (dx, dz, h) in ((0, 0, 4), (1, 0, 3), (-1, 0, 2), (0, 1, 3), (0, -1, 2), (1, 1, 1)):
        for y in range(2, 2 + h): s.set(c + dx, y, c + dz, 'aurora_ice')
    for i in range(6):
        a = i * math.pi / 3 + 0.3
        s.set(round(c + 6.6 * math.cos(a)), 1, round(c + 6.6 * math.sin(a)), 'brazier')
        x, z = round(c + 4.2 * math.cos(a + 0.5)), round(c + 4.2 * math.sin(a + 0.5)); s.set(x, 1, z, 'candle_ice');
    for (x, z, b) in ((c + 3, c - 1, 'hoar_bloom'), (c - 3, c + 2, 'frostlace'), (c - 1, c - 4, 'hoar_bloom'), (c + 2, c + 4, 'frostlace'), (c - 5, c - 5, 'frostlace')): s.set(x, 1, z, b)
    s.set(c - 4, 1, c - 2, 'old_ice'); s.set(c - 4, 1, c - 1, 'old_ice'); s.set(c + 4, 1, c + 1, 'old_ice'); s.set(c + 9, 1, c, 'kilnrock') ; s.set(c - 8, 1, c + 5, 'kilnrock')
    return s

@one(25)
def leaf_direction():
    s = S("leaf_direction", "The Stair that Only Goes Up", 23, 20, 23, 0, LEAF,
          "Four flights of stairs round a courtyard, each one climbing, each one ending where the next begins, the fourth ending where the first began. Walk it and you never come down. The towers at the corners have no windows, and you are asked not to wonder what happens inside them.")
    s.box(2, 0, 2, 20, 0, 20, 'stone_tiles'); s.box(6, 0, 6, 16, 0, 16, 'meadow_turf')
    for (x, z) in ((2, 2), (18, 2), (18, 18), (2, 18)): s.box(x, 0, z, x + 2, 16, z + 2, 'dressed_stone'); s.box(x, 17, z, x + 2, 17, z + 2, 'stone_slab'); s.ok.update((a, 17, b) for a in range(x, x + 3) for b in range(z, z + 3))
    flights = (((5, 2), (1, 0)), ((18, 5), (0, 1)), ((17, 18), (-1, 0)), ((2, 17), (0, -1)))
    for f, ((x0, z0), (dx, dz)) in enumerate(flights):
        for i in range(13):
            y = 3 + i // 2 + (2 if False else 0)
            for wdt in range(3):
                x = x0 + dx * i + (wdt if dz else 0) * (1 if dz else 0); z = z0 + dz * i + (wdt if dx else 0)
                s.box(x, 1, z, x, y - 1, z, 'dressed_stone'); s.set(x, y, z, 'stone_slab' if i % 2 == 0 else 'dressed_stone')
    for (x, z) in ((2, 2), (18, 2), (18, 18), (2, 18)):                                 # inside each tower: the way back down, which is nobody's business
        s.box(x + 1, 1, z + 1, x + 1, 15, z + 1, 'air')
        for y in range(3, 10): s.set(x + 1, y, z + 1, 'ladder')
    s.set(5, 9, 3, 'air'); s.set(5, 10, 3, 'air'); s.set(4, 9, 3, 'air'); s.set(4, 10, 3, 'air'); s.set(4, 4, 3, 'air'); s.set(4, 5, 3, 'air')
    s.set(11, 1, 11, 'statue'); s.set(11, 0, 11, 'carved_stone'); s.set(9, 1, 12, 'bench'); s.set(13, 1, 9, 'strongbox'); s.set(8, 1, 8, 'daisy'); s.set(14, 1, 14, 'bluebell')
    return s

@one(30)
def the_struck_page():
    s = S("the_struck_page", "The Struck Page", 47, 26, 37, 0, ("find", "story", "final"),
          "A book the size of a barn, open on a stone desk. The writing is in tile. One line, across both pages, is struck through in red. Nine trays wait along the foot of it for nine pages somebody tore out. The pen is still standing in the ink. Somebody normal-sized left a chair facing it, and sat.")
    s.box(1, 0, 6, 45, 2, 34, 'dressed_stone'); s.box(0, 0, 5, 46, 0, 35, 'stone_tiles'); s.walls(1, 2, 6, 45, 2, 34, 'carved_stone')
    for x in range(3, 44):                                                        # two pages, lifting towards the outer edges
        d = abs(x - 23); y = 3 + (d * d) // 110
        for z in range(8, 31):
            s.box(x, 3, z, x, y - 1, z, 'dressed_chalk'); s.set(x, y, z, 'chalk_tiles' if d > 0 else 'dark_brick')
            if d > 2 and d < 19 and z % 3 == 1 and 10 <= z <= 28 and (x * 7 + z * 3) % 9 != 0: s.set(x, y, z, 'deepstone_tiles')       # lines of writing
            if z == 19 and d > 1 and d < 20: s.set(x, y, z, 'wool_red')                                                                  # struck
    for i in range(9): s.set(7 + i * 4, 3, 32, 'carved_stone'); s.set(7 + i * 4, 4, 32, 'tally_tray')
    s.set(23, 3, 33, 'altar')
    # the inkwell and the pen
    s.disc(40, 3, 3, 2.6, 'dark_brick', 6); s.disc(40, 4, 3, 1.6, 'pitchseep', 6); s.disc(40, 0, 3, 2.6, 'dark_brick', 2)
    for i in range(18):
        x = 40 - i // 3; y = 7 + i; z = 3 + i // 6
        s.set(x, y, z, 'chalk_pillar' if i < 6 else 'wool_white'); s.ok.add((x, y, z))
        if i >= 7:
            for k in range(1, min(4, (i - 5) // 2 + 1)):
                s.set(x - k, y, z, 'wool_white'); s.set(x + k, y - 1, z, 'wool_white'); s.ok.update([(x - k, y, z), (x + k, y - 1, z)])
    s.set(23, 1, 36, 'chair'); s.set(23, 0, 36, 'stone_tiles'); s.set(22, 1, 36, 'candle'); s.set(22, 0, 36, 'stone_tiles'); s.set(24, 0, 36, 'stone_tiles'); s.set(24, 1, 36, 'strongbox')
    for (x, z) in ((2, 4), (44, 33)): s.box(x, 1, z, x, 4, z, 'stone_pillar') if False else None
    return s

# ------------------------------------------------------------------------------------------------ clue spots
def clue(key, name, sx, sy, sz, lore, dist, sink=0):
    def deco(fn):
        def make():
            s = S(key, name, sx, sy, sz, sink, CLUE, lore); fn(s); return s
        WORLD.append((make, dict(biomes=[], spacing=0, chance=dist, unique=True, file='world', y_min=0, y_max=0, underground=False)))
        return fn
    return deco

@clue("clue_empty_chair", "A table laid for two", 5, 3, 5, "A table in a meadow, laid for two. One chair. The other place has a plate, a cup, a candle burned exactly as far as the first, and nothing to sit on.", 5)
def _(s): s.set(2, 1, 2, 'table'); s.set(2, 2, 2, 'candle'); s.set(2, 1, 3, 'chair'); s.set(1, 1, 2, 'clay_pot'); s.set(2, 0, 1, 'path'); s.set(3, 1, 1, 'daisy')
@clue("clue_door_on_wall", "The door that opens on a wall", 7, 5, 3, "A stretch of wall with a good door in it. Open it: more wall, older, with a red line drawn across at about the height of a signature.", 6)
def _(s): s.box(0, 0, 1, 6, 3, 1, 'dressed_stone'); s.set(3, 1, 2, 'paleleaf_door'); s.set(3, 2, 2, 'paleleaf_door'); s.box(2, 1, 2, 2, 3, 2, 'dressed_stone'); s.box(4, 1, 2, 4, 3, 2, 'dressed_stone'); s.set(3, 3, 2, 'carved_stone'); s.set(3, 2, 1, 'wool_red'); s.box(0, 4, 1, 6, 4, 1, 'stone_slab')
@clue("clue_struck_name", "Seven plinths", 15, 4, 3, "Seven plinths in a row, six with a figure on. The fourth is bare and somebody has laid red cloth over the place where the name was.", 7)
def _(s):
    for i in range(7): s.set(1 + i * 2, 0, 1, 'carved_stone'); s.set(1 + i * 2, 1, 1, 'carved_stone'); s.set(1 + i * 2, 2, 1, 'statue' if i != 3 else 'wool_red')
@clue("clue_nine_stones", "The ninth stone", 13, 5, 13, "Nine standing stones. Eight are stone. The ninth is plaster painted to look like the others, and not very well, as if the painter was crying.", 8)
def _(s):
    for i in range(9):
        a = i * 2 * math.pi / 9; x, z = round(6 + 5 * math.cos(a)), round(6 + 5 * math.sin(a)); s.box(x, 0, z, x, 3, z, 'standing_stone' if i != 4 else 'plaster_rose')
    s.set(6, 1, 6, 'cushion')
@clue("clue_stair_to_nothing", "Seven steps", 3, 9, 9, "Seven stone steps up to nothing, with a chair on the top one facing out. The view is fine but it is not a view of anything.", 9)
def _(s):
    for i in range(7): s.box(1, 0, 8 - i, 1, i, 8 - i, 'dressed_stone'); s.set(1, i + 1, 8 - i, 'stone_stairs') if i < 6 else None
    s.box(1, 0, 1, 1, 6, 1, 'dressed_stone'); s.set(1, 7, 1, 'chair'); s.set(1, 7, 2, 'air')
@clue("clue_red_thread", "The red line", 21, 4, 3, "Fence posts across open ground with red wool strung between them, ruler straight, for twenty paces. Then one post with a frayed end and no next post.", 10)
def _(s):
    for x in range(0, 19, 3): s.box(x, 1, 1, x, 2, 1, 'pine_fence')
    for x in range(0, 18): s.set(x, 3, 1, 'wool_red'); s.ok.add((x, 3, 1))
    s.set(20, 1, 1, 'signpost')
@clue("clue_buried_bell", "The bell in the ground", 5, 3, 5, "A bell set mouth-up in the earth and filled with rainwater, under a stone lid that has been moved aside. Bells are buried this way where a name is not to be rung.", 11, sink=1)
def _(s): s.box(1, 0, 1, 3, 0, 3, 'cobble'); s.set(2, 0, 2, 'bell'); s.ok.add((2, 0, 2)); s.box(1, 1, 1, 3, 1, 3, 'air'); s.set(1, 1, 2, 'cobble'); s.set(3, 1, 2, 'cobble'); s.set(2, 1, 1, 'cobble'); s.set(2, 1, 3, 'cobble'); s.set(4, 2, 3, 'stone_slab'); s.set(4, 1, 3, 'cobble')
@clue("clue_listening_shell", "The bench and the shell", 5, 3, 5, "A bench facing a shell on a plinth. People came here to tell it things. The grass in front of the bench is worn through, and so is one spot behind the shell.", 12)
def _(s): s.set(2, 0, 1, 'carved_stone'); s.set(2, 1, 1, 'carved_stone'); s.set(2, 2, 1, 'listening_shell'); s.set(2, 1, 3, 'bench'); s.set(2, 0, 2, 'path'); s.set(2, 0, 0, 'path')
@clue("clue_unfinished_hall", "The hall that was marked out", 15, 3, 11, "The plan of a hall, marked on the ground in chalk, with one corner built to knee height and the mason's tools laid down in a row. The plan has a room in it with no door.", 13)
def _(s):
    s.walls(0, 0, 0, 14, 0, 10, 'chalk_tiles'); s.box(5, 0, 3, 9, 0, 3, 'chalk_tiles'); s.box(5, 0, 7, 9, 0, 7, 'chalk_tiles'); s.box(5, 0, 3, 5, 0, 7, 'chalk_tiles'); s.box(9, 0, 3, 9, 0, 7, 'chalk_tiles')
    s.box(0, 1, 0, 3, 1, 0, 'dressed_stone'); s.box(0, 1, 0, 0, 1, 3, 'dressed_stone'); s.set(0, 2, 0, 'dressed_stone'); s.set(12, 1, 9, 'bench'); s.set(11, 1, 9, 'clay_pot'); s.set(2, 1, 2, 'dressed_stone')
@clue("clue_two_wells", "Two wells", 9, 5, 5, "Two wells a pace apart. One is in use. The other has been bricked over, and the bricks are newer than the village that drinks from the first.", 14)
def _(s):
    for x in (2, 6): s.set(x, 0, 2, 'cobble'); s.set(x, 1, 2, 'well'); s.set(x - 1, 1, 2, 'pine_fence'); s.set(x + 1, 1, 2, 'pine_fence'); s.set(x - 1, 2, 2, 'pine_fence'); s.set(x + 1, 2, 2, 'pine_fence'); s.box(x - 1, 3, 2, x + 1, 3, 2, 'pine_slab')
    s.set(6, 1, 2, 'brick'); s.set(6, 2, 2, 'brick_slab')
@clue("clue_milestone_zero", "The first milestone", 9, 4, 9, "A milestone with nothing carved on it but a nought, where four worn tracks meet and stop. Every road was measured from here once. None of them reach it now.", 15)
def _(s):
    s.set(4, 0, 4, 'carved_stone'); s.set(4, 1, 4, 'carved_stone'); s.set(4, 2, 4, 'trail_marker')
    for d in range(1, 5): s.set(4 + d, 0, 4, 'path'); s.set(4 - d, 0, 4, 'path'); s.set(4, 0, 4 + d, 'path'); s.set(4, 0, 4 - d, 'path')
@clue("clue_kept_garden", "The kept bed", 5, 3, 5, "One garden bed, weeded and watered, a day's walk from anybody. A single moonmarrow in it, ripe. The watering gourd by the edge is still wet.", 6)
def _(s): s.box(1, 0, 1, 3, 0, 3, 'tilled_soil'); s.set(2, 0, 2, 'well'); s.set(1, 1, 1, 'moonmarrow_ripe'); s.set(3, 1, 3, 'moonmarrow_crop'); s.set(4, 1, 2, 'clay_pot'); s.set(0, 0, 2, 'path')
@clue("clue_inkwell", "The inkwell", 5, 8, 5, "A stone cup of pitch as deep as your arm, and a white quill standing in it that is taller than you are. The ink has not skinned over.", 16)
def _(s):
    s.box(1, 0, 1, 3, 1, 3, 'dark_brick'); s.set(2, 1, 2, 'pitchseep')
    for i in range(5): s.set(2 + (i // 3), 2 + i, 2, 'wool_white'); s.ok.add((2 + (i // 3), 2 + i, 2))
    s.set(4, 7, 2, 'wool_white'); s.set(2, 6, 2, 'wool_white'); s.ok.update([(4, 7, 2), (2, 6, 2)])
@clue("clue_torn_shelf", "The shelf with a gap", 5, 5, 3, "A bookshelf under its own little roof, in the open. Every book is there but one, and the gap has been dusted.", 7)
def _(s): s.box(1, 1, 1, 3, 2, 1, 'bookshelf'); s.set(2, 2, 1, 'shelf'); s.box(0, 3, 0, 4, 3, 2, 'pine_slab'); s.set(0, 1, 1, 'pine_fence'); s.set(4, 1, 1, 'pine_fence'); s.set(0, 2, 1, 'pine_fence'); s.set(4, 2, 1, 'pine_fence'); s.ok.update((x, 3, z) for x in range(5) for z in range(3))
@clue("clue_mirror_pair", "Two mirrors", 7, 4, 3, "Two mirrors facing each other across a candle. Count the candles in the glass: there is one more reflection on the left than on the right.", 8)
def _(s): s.set(1, 0, 1, 'carved_stone'); s.set(5, 0, 1, 'carved_stone'); s.set(1, 1, 1, 'mirror'); s.set(1, 2, 1, 'mirror'); s.set(5, 1, 1, 'mirror'); s.set(5, 2, 1, 'mirror'); s.set(3, 0, 1, 'stone_tiles'); s.set(3, 1, 1, 'candle')
@clue("clue_small_cairn", "The small cairn", 3, 3, 3, "A cairn no higher than your knee, with a basket on it and fresh daisies. Children are not buried apart in this valley. This one was.", 9)
def _(s): s.set(1, 0, 1, 'cobble'); s.set(1, 1, 1, 'cairn'); s.set(2, 1, 1, 'basket'); s.set(0, 1, 1, 'daisy'); s.set(1, 1, 0, 'daisy'); s.set(1, 1, 2, 'bluebell')
@clue("clue_tuned_pipes", "Five pipes and a space", 9, 3, 3, "Six stone sockets in a row. Five hold tone pipes. Blow them in order and you have most of a tune the whole valley hums, with a hole in it where the sixth note goes.", 10)
def _(s):
    for i in range(6): s.set(1 + i, 0, 1, 'carved_stone'); s.set(1 + i, 1, 1, 'tone_pipe') if i != 3 else None
@clue("clue_star_table", "The star table", 7, 3, 7, "A round stone table with the sky let into it in points of lumen. It is tonight's sky, exactly, except for one light near the edge that has no star to go with it.", 11)
def _(s):
    s.disc(3, 1, 3, 2.6, 'deepstone_tiles'); s.set(3, 0, 3, 'carved_stone')
    for (x, z) in ((2, 2), (4, 3), (3, 5), (1, 4), (5, 1)): s.set(x, 1, z, 'lumen_glass')
    s.ok.update((x, 1, z) for x in range(7) for z in range(7)); s.set(3, 1, 6, 'air'); s.set(6, 1, 3, 'cushion') if False else None
@clue("clue_lone_gate", "The gate with no fence", 7, 4, 3, "A garden gate between two lamp posts, latched, with no fence either side and worn ground through it. People go through. Nobody goes round.", 12)
def _(s): s.set(3, 1, 1, 'garden_gate'); s.set(3, 2, 1, 'garden_gate'); s.set(2, 1, 1, 'lamp_post'); s.set(4, 1, 1, 'lamp_post'); s.set(3, 0, 0, 'path'); s.set(3, 0, 2, 'path'); s.set(3, 0, 1, 'path')
@clue("clue_honest_scales", "The scales", 5, 4, 3, "Market scales on a counter. One pan holds a sack of grain. The other is empty and exactly level with it.", 13)
def _(s): s.box(1, 1, 1, 3, 1, 1, 'market_counter'); s.set(2, 2, 1, 'scales'); s.set(1, 2, 1, 'grain_sack'); s.box(1, 0, 1, 3, 0, 1, 'cobble')
@clue("clue_letter_box", "The dead-letter board", 5, 4, 3, "A notice board with one notice, face to the wood, and under it a strongbox of letters nobody would deliver. All to the same person. The name on each has been cut out with a knife.", 14)
def _(s): s.set(2, 1, 1, 'notice_board'); s.set(2, 2, 1, 'notice_board'); s.set(3, 1, 1, 'strongbox'); s.set(1, 1, 1, 'pine_fence'); s.set(1, 2, 1, 'lamp_post') if False else s.set(1, 2, 1, 'pine_fence')
@clue("clue_nine_seats", "Nine seats", 11, 3, 11, "Nine seats round a cold fire. Eight face the fire. The ninth has been turned round, and its cushion is on the ground a little way off, as if thrown.", 15)
def _(s):
    s.set(5, 0, 5, 'cobble'); s.set(5, 1, 5, 'brazier')
    for i in range(9):
        a = i * 2 * math.pi / 9; x, z = round(5 + 4 * math.cos(a)), round(5 + 4 * math.sin(a)); s.set(x, 1, z, 'chair' if i != 2 else 'bench')
    s.set(10, 1, 9, 'cushion')
@clue("clue_second_bed", "The camp for two", 7, 3, 5, "A camp. Two bedrolls. One slept in a thousand times. The other laid out fresh each night beside it, and never once creased.", 16)
def _(s): s.set(1, 1, 1, 'bedroll'); s.set(3, 1, 1, 'bedroll'); s.set(3, 1, 2, 'cobweb'); s.set(2, 0, 3, 'cobble'); s.set(2, 1, 3, 'hearth'); s.set(5, 1, 2, 'clay_pot'); s.set(5, 1, 3, 'pine_log')
@clue("clue_carved_three", "Three carvings", 9, 4, 3, "Three carved stones. The first shows a hand writing. The second shows a hand being held back. On the third the hand has been chiselled away, carefully, by somebody good at it.", 5)
def _(s):
    for i, x in enumerate((1, 4, 7)): s.box(x, 0, 1, x, 2, 1, 'carved_stone' if i < 2 else 'cracked_stonework'); s.set(x, 3, 1, 'stone_slab')
    s.set(7, 1, 2, 'rubble'); s.set(4, 1, 2, 'candle')
@clue("clue_shadowless", "The sundial that gave up", 5, 3, 5, "A sundial under an oak that throws no shade at noon. The dial has no gnomon. Somebody took it away rather than have it be wrong once a day.", 6)
def _(s): s.set(2, 0, 2, 'carved_stone'); s.set(2, 1, 2, 'sundial'); s.set(0, 1, 2, 'paleleaf_sapling'); s.set(4, 1, 4, 'bench'); s.set(2, 0, 3, 'path')

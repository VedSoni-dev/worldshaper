"""Surface finds, part B: hermits, houses of other villages, mills, ships."""
from lib import S
from part_a import tower

WORLD = []
def reg(biomes, spacing, chance, y_min=0, y_max=0):
    def deco(fn):
        WORLD.append((fn, dict(biomes=biomes, spacing=spacing, chance=chance, y_min=y_min, y_max=y_max))); return fn
    return deco

def gable(s, x0, y0, z0, w, d, wall, roof, post=None, h=3, base=None, floor='plank', ridge='x', over=1, pitch=1, cap=None):
    """A house body: floor on layer y0, walls h high, a stepped gable roof. ridge 'x' = roof slopes north and south.
    Needs one free cell outside the eaves. Returns the layer of the ridge."""
    P = (lambda a, b: (a, b)) if ridge == 'x' else (lambda a, b: (b, a))
    if ridge != 'x': x0, z0, w, d = z0, x0, d, w
    def put(a, y, b, blk): x, z = P(a, b); s.set(x, y, z, blk)
    for a in range(x0, x0 + w):
        for b in range(z0, z0 + d):
            edge = a in (x0, x0 + w - 1) or b in (z0, z0 + d - 1); corner = a in (x0, x0 + w - 1) and b in (z0, z0 + d - 1)
            put(a, y0, b, (base or wall) if edge else floor)
            for y in range(y0 + 1, y0 + h + 1): put(a, y, b, (post if corner and post else (base if base and y == y0 + 1 else wall)) if edge else 'air')
    j = 0; y = y0 + h
    while True:
        b0, b1 = z0 - 1 + j, z0 + d - j
        if b0 > b1: break
        for step in range(pitch):
            yy = y + step
            for a in range(x0 - over, x0 + w + over): put(a, yy, b0, cap if cap and b0 == b1 else roof); put(a, yy, b1, cap if cap and b0 == b1 else roof)
            if yy > y0 + h:
                for b in range(b0 + 1, b1):
                    for a in range(x0, x0 + w): put(a, yy, b, wall if a in (x0, x0 + w - 1) else 'air')
        y += pitch; j += 1
    return y - 1

@reg(["paleleaf_wood", "home_valley", "pinehold"], 640, 65)
def turf_dugout():
    s = S("turf_dugout", "Hermit's dugout", 15, 7, 14, 1, ("find", "home"),
          "A room dug into a mound and roofed with living turf. The garden is weeded, the gourds are ripe, the bees are fat, and the door has been ajar for a season.")
    s.dome(5, 1, 5, 4.6, 'meadow_turf', squash=0.75, fill='loam'); s.disc(5, 1, 5, 4.6, 'loam'); s.disc(5, 0, 5, 4.6, 'loam')
    s.box(3, 1, 3, 7, 1, 7, 'plank'); s.box(3, 2, 3, 7, 3, 7, 'air'); s.box(4, 4, 4, 6, 4, 6, 'pine_log'); s.box(2, 2, 4, 2, 3, 6, 'pine_log'); s.box(8, 2, 4, 8, 3, 6, 'pine_log'); s.box(4, 2, 2, 6, 3, 2, 'pine_log')
    s.box(4, 1, 8, 6, 3, 9, 'stonework'); s.box(5, 2, 8, 5, 3, 9, 'air'); s.set(5, 2, 8, 'door'); s.set(5, 3, 8, 'door'); s.set(5, 1, 9, 'stonework'); s.set(5, 1, 10, 'path'); s.set(5, 1, 11, 'path')
    s.set(3, 2, 3, 'bedroll'); s.set(7, 2, 3, 'hearth'); s.set(7, 4, 3, 'stonework'); s.set(7, 5, 3, 'stonework'); s.set(7, 3, 3, 'air')
    s.set(3, 2, 7, 'crate'); s.set(7, 2, 7, 'bench'); s.set(5, 3, 5, 'lantern'); s.set(5, 5, 5, 'daisy'); s.set(4, 5, 6, 'tall_grass'); s.set(6, 5, 4, 'bluebell')
    # the garden
    s.plan(1, ["fffff", "f444f", "f444.", "f444f", "fffff"], 10, 6, leg={'f': 'loam'}); s.plan(2, ["fffff", "f656f", "f565.", "f655f", "fffff"], 10, 6)
    s.set(14, 2, 8, None); s.set(12, 3, 6, 'slab'); s.ok.add((12, 3, 6)); s.set(12, 2, 6, 'fence')
    s.set(11, 1, 2, 'stonework'); s.set(11, 2, 2, 'fence'); s.set(11, 3, 2, 'slab'); s.set(12, 3, 2, 'slab'); s.set(12, 2, 2, 'hive'); s.ok.update([(12, 3, 2), (12, 2, 2)]); s.set(13, 2, 2, 'fence'); s.set(13, 1, 2, 'stonework'); s.set(13, 3, 2, 'slab')
    s.set(9, 2, 10, 'bench'); s.set(9, 1, 10, 'loam'); s.set(2, 2, 10, 'duskberry_bush_ripe'); s.set(2, 1, 10, 'loam'); s.set(1, 2, 9, 'poppy'); s.set(1, 1, 9, 'loam')
    return s

@reg(["fen", "shore"], 620, 65)
def stilt_hut():
    s = S("stilt_hut", "Stilt hut", 11, 12, 11, 1, ("find", "home"),
          "A fisher's hut on four willow legs over its own pool. There is a second, smaller ladder leaned against the first. Someone small used to visit.")
    for z in range(11):
        for x in range(11):
            d = ((x - 5) / 5.2)**2 + ((z - 5) / 4.6)**2
            if d < 1: s.set(x, 1, z, 'water' if d < 0.7 else 'mud'); s.set(x, 0, z, 'mud'); s.ok_loose.add((x, 1, z))
    for (x, z) in ((2, 2), (8, 2), (2, 7), (8, 7)): s.box(x, 0, z, x, 5, z, 'willow_log')
    s.box(1, 5, 1, 9, 5, 9, 'plank'); s.box(2, 5, 9, 4, 5, 9, None); s.box(9, 5, 8, 9, 5, 9, None)
    top = gable(s, 2, 5, 2, 7, 6, 'plank', 'thatch', 'willow_log', h=3, ridge='x', over=0)
    s.set(5, 6, 7, 'door'); s.set(5, 7, 7, 'door'); s.set(2, 7, 4, 'clearpane'); s.set(8, 7, 4, 'clearpane')
    s.set(3, 6, 3, 'bedroll'); s.set(7, 6, 3, 'hearth'); s.set(7, 6, 6, 'crate'); s.set(3, 6, 6, 'bench'); s.set(5, 10, 4, 'lantern')
    for y in range(1, 6): s.set(6, y, 9, 'ladder')
    s.box(6, 0, 10, 6, 5, 10, 'willow_log'); s.set(6, 5, 9, 'ladder'); s.set(7, 5, 9, 'plank'); s.set(5, 5, 9, 'plank')
    s.set(7, 1, 10, 'mud'); s.set(7, 2, 10, 'ladder'); s.set(7, 3, 10, 'ladder'); s.set(8, 2, 10, 'willow_log'); s.set(8, 3, 10, 'willow_log'); s.set(8, 1, 10, 'willow_log'); s.set(7, 0, 10, 'mud'); s.set(8, 0, 10, 'mud')   # the small ladder
    s.set(1, 6, 8, 'fence'); s.set(1, 7, 8, 'fence'); s.set(1, 6, 9, 'crate'); s.set(8, 6, 8, 'fence'); s.set(8, 6, 9, 'fence')
    s.set(4, 2, 4, 'lily'); s.set(6, 2, 6, 'lily'); s.set(5, 2, 3, 'lily'); s.set(0, 2, 5, 'reed'); s.set(10, 2, 5, 'reed'); s.set(5, 2, 1, 'reed'); s.set(1, 2, 3, 'reed'); s.set(5, 1, 5, 'kelp'); s.ok.add((5, 1, 5))
    return s

@reg(["highcrag", "snowfell"], 800, 70, y_min=110)
def anchorite_cell():
    s = S("anchorite_cell", "Anchorite's cell", 13, 7, 13, 0, ("find", "home", "sacred"),
          "A stone beehive with one slit facing sunrise. Inside, a shrine and a bedroll. Outside, days counted in pebbles: thirty-nine tidy rows of ten, and one row of four.")
    s.dome(3, 1, 3, 3.4, 'stonework', squash=1.25); s.disc(3, 0, 3, 3.4, 'stonework'); s.disc(3, 1, 3, 2.2, 'air', 2); s.disc(3, 3, 3, 1.3, 'air')
    s.set(3, 1, 6, 'air'); s.set(3, 2, 6, 'air'); s.set(6, 2, 3, 'air'); s.set(3, 1, 1, 'shrine'); s.set(1, 1, 3, 'bedroll'); s.set(3, 4, 3, 'lantern')
    for r in range(8):                       # the tally: rows of pebbles, the last one short
        for c in range(10 if r < 7 else 4):
            if r < 7 and (r * 10 + c) % 23 == 7: continue      # a few rolled away
            s.set(2 + c, 1, 8 + r // 2 * 1 + (r % 2) * 0, 'chert') if False else None
    for r in range(5):
        for c in range(10 if r < 4 else 4): s.set(2 + c, 1, 8 + r, 'chert')
    s.set(5, 1, 9, None); s.set(9, 1, 10, None)
    s.set(8, 1, 3, 'standing_stone'); s.set(8, 2, 3, 'standing_stone'); s.set(8, 0, 3, 'standing_stone'); s.set(9, 1, 5, 'slab')
    return s

@reg(["paleleaf_wood", "home_valley"], 800, 70)
def beekeeper_cottage():
    s = S("beekeeper_cottage", "Beekeeper's cottage", 19, 9, 15, 0, ("find", "home"),
          "Nine hives in three racks and a flower garden that has run wild in their favour. The door is barred with crates from inside. The bees have a way in; you do not have a polite one.")
    gable(s, 1, 0, 2, 8, 7, 'plank', 'thatch', 'paleleaf_log', h=3, base='stonework')
    s.set(4, 1, 8, 'door'); s.set(4, 2, 8, 'door'); s.set(4, 1, 7, 'crate'); s.set(4, 2, 7, 'crate'); s.set(3, 1, 7, 'crate')
    s.set(1, 2, 5, 'clearpane'); s.set(8, 2, 5, 'air'); s.set(4, 2, 2, 'clearpane')                          # the east window is out: the bees' door
    s.set(2, 1, 3, 'bedroll'); s.set(7, 1, 3, 'hearth'); s.set(7, 1, 7, 'bench'); s.set(2, 1, 6, 'crate'); s.set(5, 6, 5, 'lantern')
    s.set(6, 3, 3, 'hive'); s.set(6, 4, 3, 'plank'); s.set(3, 4, 4, 'hive'); s.set(3, 5, 4, 'plank'); s.ok.update([(6, 4, 3), (3, 5, 4)])                 # they moved in
    for i, z in enumerate((2, 6, 10)):                                                                        # racks: posts, a slab roof, hives under it
        s.set(11, 1, z, 'fence'); s.set(11, 2, z, 'fence'); s.set(15, 1, z, 'fence'); s.set(15, 2, z, 'fence'); s.box(11, 3, z, 15, 3, z, 'slab')
        for x in (12, 13, 14): s.set(x, 2, z, 'hive')
        s.ok.update((x, 3, z) for x in range(11, 16))
    s.set(13, 2, 10, None); s.set(13, 1, 11, 'hive'); s.ok.add((13, 1, 11))                                  # one fell
    fl = "1231.23.1.2312.3.2.1.3.21.3"
    k = 0
    for z in range(1, 14):
        for x in range(10, 18):
            if s.get(x, 1, z) is None and (x * 5 + z * 3) % 4 != 0 and not (z in (2, 6, 10)):
                c = fl[k % len(fl)]; k += 1
                if c != '.': s.set(x, 1, z, {'1': 'daisy', '2': 'bluebell', '3': 'poppy'}[c])
    for x in range(9, 19): s.set(x, 1, 14, 'fence') if x not in (13, 14) else None
    for z in range(0, 15): s.set(18, 1, z, 'fence')
    s.set(18, 1, 7, None); s.set(18, 1, 8, None); s.set(2, 1, 11, 'bench'); s.set(3, 1, 12, 'bluebell'); s.set(6, 1, 11, 'poppy')
    return s

@reg(["dry_steppe", "saltflat"], 820, 70)
def steppe_roundhouse():
    s = S("steppe_roundhouse", "Steppe roundhouse", 17, 8, 15, 0, ("find", "home", "house"),
          "Brick, round, flat-roofed, with the family's life lived on top: bedrolls, a loom and a ladder pulled up after them. The ladder is still up.")
    tower(s, 6, 6, 5.3, 0, 4, 'brick', 'clay'); s.disc(6, 4, 6, 5.3, 'brick'); s.circ(6, 5, 6, 5.3, 'brick'); s.swap('brick', None, 0.25, (0, 5, 0, 12, 5, 12))
    s.set(6, 1, 11, 'door'); s.set(6, 2, 11, 'door'); s.set(1, 2, 6, 'air'); s.set(6, 2, 1, 'air'); s.set(11, 2, 6, 'air')
    s.set(6, 1, 6, 'hearth'); s.set(6, 4, 6, 'air'); s.set(3, 1, 4, 'crate'); s.set(3, 2, 4, 'crate'); s.set(4, 1, 3, 'crate'); s.set(9, 1, 4, 'bench'); s.set(9, 1, 8, 'kiln'); s.set(3, 1, 8, 'wool'); s.set(4, 3, 6, 'lantern')
    s.set(9, 4, 9, 'air'); s.set(9, 5, 9, 'ladder'); s.set(9, 6, 9, 'ladder'); s.set(10, 5, 9, 'brick'); s.set(10, 6, 9, 'brick')                        # hatch, ladder drawn up onto the roof
    s.set(4, 5, 4, 'bedroll'); s.set(5, 5, 3, 'bedroll'); s.set(7, 5, 3, 'bedroll'); s.set(3, 5, 7, 'loom'); s.set(3, 5, 8, 'wool'); s.set(8, 5, 6, 'gourd_ripe')
    s.set(4, 5, 9, 'fence'); s.set(4, 6, 9, 'fence'); s.set(8, 5, 4, 'fence'); s.set(8, 6, 4, 'fence'); s.plan(7, ["...ll", "..ll.", ".ll..", "ll...", "l...."], 4, 4); s.set(4, 7, 9, 'wool'); s.set(8, 7, 4, 'wool')   # an awning
    s.ok.update((x, 7, z) for x in range(4, 9) for z in range(4, 9))
    # yard wall and a bread oven
    for x in range(11, 17): s.set(x, 1, 2, 'brick'); s.set(x, 1, 12, 'brick')
    for z in range(2, 13): s.set(16, 1, z, 'brick')
    s.set(16, 1, 7, None); s.set(16, 2, 2, 'brick'); s.set(16, 2, 12, 'brick'); s.set(14, 1, 3, 'kiln'); s.set(14, 2, 3, 'brick'); s.set(13, 1, 3, 'brick'); s.set(15, 1, 3, 'brick')
    s.plan(0, ["444", "444", "444"], 13, 8); s.plan(1, ["7.7", "777", ".7."], 13, 8); s.set(12, 1, 6, 'gourd_ripe')
    return s

@reg(["pinehold", "snowfell"], 760, 70)
def pine_log_hall():
    s = S("pine_log_hall", "Log hall", 15, 10, 13, 0, ("find", "home", "house"),
          "Whole pine trunks notched at the corners, a roof steep enough to shed a winter, a stone chimney. Two winters of firewood stacked by the door and a third begun.")
    s.box(2, 0, 2, 11, 0, 9, 'stonework')
    top = gable(s, 2, 0, 2, 10, 8, 'pine_log', 'plank', 'pine_log', h=3, ridge='x', over=1, pitch=1)
    for y in (1, 3):                                         # notched corners stick out
        for (x, z) in ((1, 2), (12, 2), (1, 9), (12, 9), (2, 1), (11, 1), (2, 10), (11, 10)): s.set(x, y, z, 'pine_log') if s.get(x, y, z) is None else None
    s.set(6, 1, 9, 'door'); s.set(6, 2, 9, 'door'); s.set(4, 2, 9, 'clearpane'); s.set(9, 2, 9, 'clearpane'); s.set(2, 2, 5, 'clearpane')
    s.box(10, 0, 5, 12, 8, 6, 'stonework'); s.set(10, 1, 5, 'hearth'); s.set(10, 1, 6, 'hearth'); s.set(10, 2, 5, 'air'); s.set(10, 2, 6, 'air'); s.box(11, 9, 5, 12, 9, 6, 'stonework'); s.set(11, 8, 5, 'air'); s.set(10, 8, 5, None); s.set(10, 8, 6, None)
    s.set(3, 1, 3, 'bedroll'); s.set(3, 1, 5, 'bedroll'); s.set(3, 1, 7, 'bedroll'); s.set(6, 1, 3, 'bench'); s.set(7, 1, 3, 'crate'); s.set(8, 1, 3, 'crate'); s.set(8, 2, 3, 'crate')
    s.set(6, 1, 6, 'slab'); s.set(7, 1, 6, 'slab'); s.set(6, 6, 6, 'lantern'); s.box(3, 4, 4, 5, 4, 7, 'plank'); s.set(3, 5, 5, 'wool'); s.set(4, 5, 4, 'crate'); s.set(5, 1, 4, 'ladder'); s.set(5, 2, 4, 'ladder'); s.set(5, 3, 4, 'ladder'); s.set(5, 4, 4, 'ladder'); s.set(4, 1, 4, 'pine_log'); s.set(4, 2, 4, 'pine_log'); s.set(4, 3, 4, 'pine_log')
    for x in (8, 9, 10): s.box(x, 1, 11, x, 2, 12, 'pine_log')                  # winters one and two
    s.box(8, 3, 11, 10, 3, 11, 'pine_log'); s.set(4, 1, 11, 'pine_log'); s.set(4, 1, 12, 'pine_log'); s.set(3, 1, 12, 'pine_log')    # the third
    s.set(13, 1, 11, 'pine_log'); s.set(13, 2, 11, 'bench') ; s.set(14, 1, 10, 'chert'); s.set(0, 1, 6, 'pine_sapling'); s.set(0, 1, 11, 'fern')
    return s

@reg(["fen"], 780, 70)
def reed_house():
    s = S("reed_house", "Reed house", 13, 9, 15, 1, ("find", "home", "house"),
          "A fen house: a peat platform, and thatch that comes right down to it like a hat pulled over the ears. Eel traps by the door. A boat-shaped gap in the reeds where the boat was.")
    s.box(1, 0, 2, 11, 1, 12, 'peat'); s.box(2, 1, 3, 10, 1, 11, 'plank')
    for j in range(6):                                          # A-frame: thatch from the platform to the ridge
        y = 2 + j
        s.box(1 + j, y, 3, 1 + j, y, 11, 'thatch'); s.box(11 - j, y, 3, 11 - j, y, 11, 'thatch')
        if 2 + j < 10 - j: s.box(2 + j, y, 4, 10 - j, y, 10, 'air'); s.box(2 + j, y, 3, 10 - j, y, 3, 'plank'); s.box(2 + j, y, 11, 10 - j, y, 11, 'plank')
    s.set(6, 7, 3, 'thatch'); s.set(6, 7, 11, 'thatch'); s.box(6, 7, 4, 6, 7, 10, 'thatch')
    for (x, z) in ((6, 3), (6, 11)): s.box(x, 2, z, x, 6, z, 'willow_log')
    s.set(5, 2, 11, 'door'); s.set(5, 3, 11, 'door'); s.set(6, 5, 11, 'clearpane') if False else None; s.set(7, 4, 3, 'clearpane'); s.set(7, 4, 11, 'clearpane')
    s.set(6, 2, 6, 'hearth'); s.set(6, 2, 7, 'stonework'); s.set(3, 2, 4, 'bedroll'); s.set(3, 2, 6, 'bedroll'); s.set(9, 2, 4, 'crate'); s.set(9, 2, 5, 'loom'); s.set(9, 2, 9, 'bench'); s.set(3, 2, 9, 'thatch'); s.set(3, 2, 10, 'thatch'); s.set(6, 6, 8, 'lantern')
    s.set(8, 2, 12, 'fence'); s.set(9, 2, 12, 'crate'); s.set(3, 2, 12, 'fence'); s.set(2, 2, 12, 'fence')                              # eel traps
    for z in (13, 14):
        for x in range(13):
            if not (5 <= x <= 7): s.set(x, 1, z, 'mud'); s.set(x, 2, z, 'reed') if (x + z) % 3 else None
            else: s.set(x, 1, z, 'water'); s.ok_loose.add((x, 1, z)); s.set(x, 0, z, 'mud')
    for x in range(13): s.set(x, 0, 13, 'mud'); s.set(x, 0, 14, 'mud')
    s.set(4, 1, 13, 'willow_log'); s.set(4, 2, 13, 'willow_log'); s.set(0, 2, 5, 'reed'); s.set(12, 2, 8, 'reed'); s.set(0, 1, 5, 'peat'); s.set(12, 1, 8, 'peat')
    return s

@reg(["snowfell"], 760, 70)
def snow_house():
    s = S("snow_house", "Winter house", 13, 7, 16, 2, ("find", "home", "house"),
          "Half sunk in the ground and domed over with snow blocks, with a crawl tunnel that dips to keep the cold out. Wool on every wall. The lamp was left burning, which is to say: they meant to be back by dark.")
    s.disc(6, 0, 6, 5.2, 'stonework', 2); s.disc(6, 1, 6, 4.2, 'air', 2); s.disc(6, 0, 6, 4.2, 'plank')
    s.dome(6, 3, 6, 5.2, 'snow', squash=0.72); s.disc(6, 3, 6, 4.1, 'air'); s.disc(6, 4, 6, 3.4, 'air'); s.disc(6, 5, 6, 2.0, 'air')
    s.circ(6, 1, 6, 4.2, 'wool', 2); s.set(6, 1, 10, 'air'); s.set(6, 2, 10, 'air')
    s.box(5, 0, 10, 7, 2, 15, 'stonework'); s.box(6, 0, 10, 6, 1, 14, 'air'); s.set(6, 2, 14, 'air'); s.set(6, 2, 15, 'air'); s.set(6, 1, 15, 'stairs'); s.set(6, 0, 10, 'stairs'); s.set(6, 1, 10, 'air'); s.set(6, 0, 15, 'stonework')
    s.box(5, 3, 10, 7, 3, 13, 'snow'); s.set(6, 1, 10, 'air'); s.set(6, 0, 10, 'plank'); s.set(6, 0, 11, 'stonework'); s.set(6, 1, 11, 'air')
    s.set(6, 1, 6, 'hearth'); s.set(6, 6, 6, 'air'); s.set(3, 1, 5, 'bedroll'); s.set(3, 1, 7, 'bedroll'); s.set(9, 1, 5, 'bedroll'); s.set(6, 1, 3, 'crate'); s.set(7, 1, 3, 'crate'); s.set(9, 1, 8, 'bench'); s.set(4, 1, 9, 'wool')
    s.set(8, 4, 6, 'lantern'); s.ok.add((8, 4, 6)); s.set(8, 5, 6, 'pine_log'); s.box(4, 5, 6, 8, 5, 6, 'pine_log'); s.set(6, 5, 6, 'air')
    s.set(10, 3, 12, 'snow'); s.set(10, 4, 12, 'fence'); s.set(2, 3, 12, 'snow'); s.set(2, 4, 12, 'fence'); s.set(9, 3, 14, 'pine_log'); s.set(9, 3, 15, 'pine_log'); s.set(9, 4, 14, 'pine_log')
    return s

@reg(["saltflat", "dry_steppe"], 900, 75)
def salt_glasshouse():
    s = S("salt_glasshouse", "Glass-windowed house", 17, 8, 13, 0, ("find", "home", "house"),
          "White chalk walls, rose saltglass windows, and a walled garden where someone fought the salt for every knobroot. The garden lost slowly. The scarecrow is facing the house.")
    s.box(1, 0, 1, 8, 4, 9, 'chalk'); s.box(2, 1, 2, 7, 4, 8, 'air'); s.box(2, 0, 2, 7, 0, 8, 'clay'); s.box(0, 5, 0, 9, 5, 10, 'slab'); s.box(1, 5, 1, 8, 5, 9, 'chalk'); s.box(2, 5, 2, 7, 5, 8, 'slab')
    s.ok.update((x, 5, z) for x in range(0, 10) for z in range(0, 11))
    for (x, z) in ((1, 3), (1, 6), (4, 1), (8, 3), (3, 9)): s.set(x, 2, z, 'saltglass'); s.set(x, 3, z, 'saltglass')
    s.set(6, 1, 9, 'door'); s.set(6, 2, 9, 'door'); s.set(8, 1, 6, 'door'); s.set(8, 2, 6, 'door')
    s.set(2, 1, 2, 'bedroll'); s.set(2, 1, 4, 'bedroll'); s.set(7, 1, 2, 'hearth'); s.set(5, 1, 2, 'bench'); s.set(2, 1, 8, 'crate'); s.set(2, 2, 8, 'crate'); s.set(2, 1, 7, 'salt_crystal'); s.set(4, 4, 5, 'lantern'); s.set(7, 1, 8, 'kiln')
    for x in range(9, 17): s.set(x, 1, 1, 'chalk'); s.set(x, 1, 11, 'chalk'); s.set(x, 2, 1, 'chalk') if x % 3 else None
    for z in range(1, 12): s.set(16, 1, z, 'chalk'); s.set(16, 2, z, 'chalk') if z % 3 else None
    for z in range(9, 12): s.set(9, 1, z, 'chalk')
    s.set(12, 1, 11, None); s.set(13, 1, 11, None)
    s.plan(0, ["44444.", "44444.", "......", "44444.", "44444.", "44444."], 10, 3); s.plan(1, ["5.,.5.", ".z...,", "......", "5..z..", ".,.5.z", "..?..."], 10, 3)
    s.set(12, 0, 5, 'water'); s.ok_loose.add((12, 0, 5)); s.set(11, 0, 5, 'clay'); s.set(13, 0, 5, 'clay'); s.set(10, 0, 5, 'clay'); s.set(14, 0, 5, 'clay')    # the one wet furrow
    s.set(15, 1, 2, 'crate'); s.set(15, 1, 10, 'bench')
    return s

@reg(["highcrag"], 820, 70, y_min=106)
def terrace_house():
    s = S("terrace_house", "Crag house", 13, 10, 12, 0, ("find", "home", "house"),
          "Animals below, people above, and a stone slab roof with boulders on it against the wind. The lower door is chewed at woolback height.")
    s.box(1, 0, 1, 10, 7, 8, 'stonework'); s.box(2, 1, 2, 9, 3, 7, 'air'); s.box(2, 5, 2, 9, 7, 7, 'air'); s.box(2, 4, 2, 9, 4, 7, 'plank'); s.box(2, 0, 2, 9, 0, 7, 'loam')
    s.box(0, 8, 0, 11, 8, 9, 'slab'); s.box(1, 8, 1, 10, 8, 8, 'stonework'); s.ok.update((x, 8, z) for x in range(12) for z in range(10))
    for (x, z) in ((2, 2), (9, 6), (5, 8), (10, 1), (0, 5)): s.set(x, 9, z, 'rubble')
    s.set(4, 1, 8, 'fence'); s.set(5, 1, 8, 'air'); s.set(5, 2, 8, 'air'); s.set(4, 2, 8, 'air')                                 # byre door: half a gate
    s.set(3, 1, 3, 'thatch'); s.set(3, 1, 2, 'thatch'); s.set(2, 1, 2, 'thatch'); s.set(8, 1, 3, 'slab'); s.set(9, 1, 6, 'wool'); s.set(6, 3, 4, 'lantern')
    for i in range(5): s.set(11, 1 + i, 7 - i, 'stairs'); s.set(11, 0 + i, 7 - i, 'stonework') if i else None; s.set(12, 1 + i, 7 - i, 'stonework') if i > 1 else None
    for i in range(1, 5):
        for y in range(1, i): s.set(11, y, 7 - i, 'stonework')
    s.set(11, 4, 2, 'stonework'); s.set(11, 4, 1, 'stonework'); s.box(11, 0, 1, 11, 3, 2, 'stonework'); s.set(11, 5, 2, 'air'); s.set(10, 5, 2, 'door'); s.set(10, 6, 2, 'door'); s.set(11, 4, 3, 'stonework')
    s.set(2, 5, 2, 'bedroll'); s.set(2, 5, 4, 'bedroll'); s.set(5, 5, 2, 'hearth'); s.set(5, 8, 2, 'air'); s.set(9, 5, 7, 'loom'); s.set(8, 5, 7, 'wool'); s.set(2, 5, 7, 'crate'); s.set(3, 5, 7, 'crate'); s.set(6, 5, 7, 'bench'); s.set(6, 7, 5, 'lantern')
    s.set(1, 6, 4, 'clearpane'); s.set(5, 6, 8, 'clearpane'); s.set(8, 6, 8, 'clearpane'); s.set(1, 2, 5, 'air')
    s.set(2, 1, 10, 'fence'); s.set(3, 1, 10, 'fence'); s.set(4, 1, 10, 'fence'); s.set(1, 1, 9, 'fence'); s.set(1, 1, 10, 'fence'); s.set(7, 1, 10, 'slab'); s.set(7, 0, 10, 'stonework')
    return s

@reg(["paleleaf_wood", "dry_steppe", "pinehold"], 1500, 75)
def abandoned_hamlet():
    s = S("abandoned_hamlet", "Hamlet of three doors", 33, 9, 31, 0, ("find", "ruin", "village"),
          "Three houses round a well. One burned; the other two were emptied in good order afterwards, even the hinges. Whatever they did not want to carry is under the hearthstone of the burned one.")
    # north house: whole, plank and thatch, door south
    gable(s, 3, 0, 2, 9, 7, 'plank', 'thatch', 'paleleaf_log', h=3, base='stonework')
    s.set(7, 1, 8, 'air'); s.set(7, 2, 8, 'air'); s.set(3, 2, 5, 'clearpane'); s.set(5, 1, 3, 'hearth'); s.set(10, 1, 7, 'bench'); s.set(7, 3, 5, 'cobweb'); s.set(4, 1, 7, 'cobweb')
    # east house: whole, brick gable facing west
    gable(s, 22, 0, 9, 8, 9, 'brick', 'slab', None, h=3, ridge='z')
    s.set(22, 1, 13, 'air'); s.set(22, 2, 13, 'air'); s.set(26, 2, 9, 'clearpane'); s.set(28, 1, 10, 'hearth'); s.set(28, 1, 16, 'crate'); s.set(25, 3, 13, 'cobweb'); s.set(29, 2, 13, 'clearpane')
    # south-west house: burned to the sills
    s.box(4, 0, 20, 13, 0, 27, 'stonework'); s.box(5, 0, 21, 12, 0, 26, 'ash'); s.walls(4, 1, 20, 13, 1, 27, 'stonework'); s.swap('stonework', None, 0.3, (4, 1, 20, 13, 1, 27))
    for (x, z, h) in ((4, 20, 3), (13, 20, 2), (4, 27, 1), (13, 27, 3), (9, 20, 2)): s.box(x, 1, z, x, h, z, 'char_seam')
    s.box(11, 0, 22, 12, 4, 23, 'stonework'); s.set(11, 1, 22, 'hearth'); s.set(11, 1, 23, 'air'); s.set(11, 2, 23, 'air'); s.set(11, 2, 22, 'air')
    s.set(11, 0, 23, 'slab'); s.ok.add((11, 0, 23))                                                                         # the loose hearthstone
    for (x, z) in ((6, 22), (8, 25), (9, 23), (6, 26)): s.set(x, 1, z, 'ash');
    s.set(7, 1, 23, 'char_seam'); s.set(10, 1, 25, 'char_seam')
    # well, green, paths
    s.circ(17, 1, 14, 1.6, 'stonework'); s.set(17, 0, 14, 'water'); s.ok_loose.add((17, 0, 14)); s.circ(17, 0, 14, 1.6, 'stonework'); s.set(16, 2, 14, 'fence'); s.set(18, 2, 14, 'fence'); s.box(16, 3, 14, 18, 3, 14, 'slab'); s.ok.add((17, 3, 14))
    for (x, z) in [(7, z) for z in range(9, 14)] + [(x, 14) for x in range(7, 16)] + [(x, 13) for x in range(19, 22)] + [(12, z) for z in range(15, 20)] + [(17, z) for z in range(16, 31)]: s.set(x, 0, z, 'path')
    s.swap('path', None, 0.25)
    # fields gone to bramble; one scarecrow still at its post
    s.plan(0, ["4444444", "4444444", "4444444", "4444444", "4444444"], 21, 22); s.plan(1, ["%.7..%.", ".%..7.%", "7..?.%.", ".%.7...", "%..%.7."], 21, 22)
    s.box(20, 1, 21, 28, 1, 21, 'fence'); s.box(20, 1, 27, 28, 1, 27, 'fence'); s.swap('fence', None, 0.35, (20, 1, 21, 28, 1, 27))
    s.set(15, 1, 4, 'boundary_stone'); s.set(30, 1, 22, 'boundary_stone'); s.set(2, 1, 16, 'boundary_stone'); s.set(19, 1, 16, 'bench'); s.set(15, 1, 11, 'paleleaf_sapling')
    return s

def buried_hoard(s, x, y, z):
    s.set(x, y, z, 'lumen'); s.set(x, y - 1, z, 'stonework')

@reg(["dry_steppe", "home_valley"], 1000, 75)
def post_windmill():
    s = S("post_windmill", "Post mill", 17, 19, 17, 0, ("find", "mill", "work"),
          "A wooden mill balanced on one great post so the whole house can be turned to the wind. It was last turned to face a wind that has not blown since. Grain grows wild where the sacks split.")
    cx, cz = 8, 8
    s.box(cx, 0, cz, cx, 7, cz, 'pine_log')                                   # the post, with four raking struts on a cross of sills
    for d in range(1, 4): s.set(cx + d, 0, cz, 'pine_log'); s.set(cx - d, 0, cz, 'pine_log'); s.set(cx, 0, cz + d, 'pine_log'); s.set(cx, 0, cz - d, 'pine_log')
    for d in range(1, 4): s.set(cx + d, 4 - d, cz, 'pine_log'); s.set(cx - d, 4 - d, cz, 'pine_log'); s.set(cx, 4 - d, cz + d, 'pine_log'); s.set(cx, 4 - d, cz - d, 'pine_log')
    s.box(cx - 2, 5, cz - 3, cx + 2, 5, cz + 3, 'plank')                      # the buck
    for y in range(6, 11): s.walls(cx - 2, y, cz - 3, cx + 2, y, cz + 3, 'plank'); s.box(cx - 1, y, cz - 2, cx + 1, y, cz + 2, 'air')
    s.box(cx - 1, 8, cz - 2, cx + 1, 8, cz + 2, 'plank'); s.set(cx + 1, 8, cz + 2, 'ladder'); s.set(cx + 1, 6, cz + 2, 'ladder'); s.set(cx + 1, 7, cz + 2, 'ladder')
    s.box(cx - 3, 11, cz - 3, cx + 3, 11, cz + 3, 'thatch'); s.box(cx - 2, 12, cz - 3, cx + 2, 12, cz + 3, 'thatch'); s.box(cx - 1, 13, cz - 3, cx + 1, 13, cz + 3, 'thatch'); s.box(cx - 1, 11, cz - 2, cx + 1, 12, cz + 2, 'air'); s.box(cx - 1, 11, cz - 3, cx + 1, 12, cz - 3, 'plank'); s.box(cx - 1, 11, cz + 3, cx + 1, 12, cz + 3, 'plank')
    s.set(cx, 6, cz + 3, 'door'); s.set(cx, 7, cz + 3, 'door'); s.set(cx - 2, 9, cz, 'clearpane'); s.set(cx + 2, 9, cz, 'clearpane')
    for i in range(5): s.set(cx, 1 + i, 16 - i, 'stairs'); s.ok.add((cx, 1 + i, 16 - i))             # the tail ladder down to the ground
    s.set(cx, 6, cz, 'stonework'); s.set(cx, 9, cz, 'stonework'); s.set(cx, 10, cz - 1, 'pine_log'); s.set(cx, 10, cz - 2, 'pine_log')     # stones and windshaft
    s.set(cx - 1, 6, cz - 2, 'wool'); s.set(cx - 1, 7, cz - 2, 'wool'); s.set(cx + 1, 6, cz - 2, 'wool'); s.set(cx - 1, 9, cz + 2, 'crate'); s.set(cx - 1, 9, cz - 2, 'wool'); s.set(cx, 10, cz + 1, 'lantern'); s.ok.add((cx, 10, cz + 1)); s.set(cx, 11, cz + 1, 'pine_log')
    # sails on the north face: four arms, lattice and what is left of the cloth
    z = cz - 4; s.set(cx, 10, z, 'pine_log')
    for d in range(1, 8):
        for (dx, dy) in ((d, 0), (-d, 0), (0, d), (0, -d)):
            s.set(cx + dx, 10 + dy, z, 'fence'); s.ok.add((cx + dx, 10 + dy, z))
            if d >= 2:
                ex, ey = (cx + dx + (0 if dx else 1), 10 + dy + (1 if dx > 0 else -1 if dx < 0 else 0)) if dx else (cx + (1 if dy < 0 else -1), 10 + dy)
                if 0 <= ey < 19 and s.rng.random() < (0.85 if dy <= 0 else 0.45): s.set(ex, ey, z, 'wool'); s.ok.add((ex, ey, z))
    for (x, zz) in ((3, 12), (4, 13), (2, 10), (12, 12), (13, 10), (5, 11), (11, 13), (14, 13), (1, 13)): s.set(x, 1, zz, 'hullgrain_ripe')
    s.set(12, 1, 11, 'wool'); s.set(4, 1, 12, 'wool'); s.set(13, 1, 12, 'crate')
    return s

@reg(["paleleaf_wood", "dry_steppe", "shore"], 1100, 70)
def tower_mill_ruin():
    s = S("tower_mill_ruin", "Mill the bees kept", 19, 15, 15, 0, ("find", "mill", "ruin"),
          "A stone tower mill. The cap blew off and one sail lies in the grass beside it, still laced. Bees took the gear loft and have been milling flowers ever since. The millstones are russet-shod and nobody has dared fetch them.")
    cx, cz = 6, 7
    for y in range(0, 12):
        r = 4.7 - y * 0.14
        s.disc(cx, y, cz, r, 'stonework');
        if y: s.disc(cx, y, cz, r - 1.05, 'air')
    s.disc(cx, 0, cz, 3.6, 'stonework'); s.disc(cx, 4, cz, 3.2, 'plank'); s.disc(cx, 8, cz, 2.8, 'plank')
    for z in range(15):
        for x in range(19):
            for y in range(9, 12):
                if s.g[y][z][x] == 'stonework' and (x * 7 + z * 5 + y * 3) % 5 < (y - 8): s.g[y][z][x] = None
    s.set(cx, 1, cz + 4, 'door'); s.set(cx, 2, cz + 4, 'door'); s.set(cx - 4, 2, cz, 'clearpane'); s.set(cx + 3, 6, cz, 'clearpane'); s.set(cx, 6, cz - 3, 'clearpane'); s.set(cx, 10, cz + 2, 'air')
    for y in range(1, 9): s.set(cx - 2, y, cz - 2, 'ladder')
    s.set(cx - 2, 4, cz - 2, 'ladder'); s.set(cx - 2, 8, cz - 2, 'ladder')
    s.set(cx, 1, cz, 'russet_ore'); s.set(cx, 2, cz, 'stonework'); s.set(cx + 1, 1, cz, 'stonework'); s.box(cx, 3, cz, cx, 8, cz, 'pine_log'); s.set(cx, 5, cz, 'russet_ore')        # stones, shaft, great spur wheel
    s.set(cx + 2, 1, cz - 1, 'wool'); s.set(cx + 2, 1, cz + 1, 'crate'); s.set(cx - 2, 1, cz + 2, 'bench'); s.set(cx + 1, 3, cz + 1, 'lantern')
    s.set(cx + 1, 7, cz + 1, 'hive'); s.set(cx - 1, 7, cz + 1, 'hive'); s.set(cx + 1, 7, cz - 1, 'hive'); s.set(cx + 1, 11, cz, 'hive'); s.set(cx + 1, 12, cz, 'pine_log'); s.box(cx - 1, 12, cz, cx + 2, 12, cz, 'pine_log'); s.set(cx - 1, 11, cz, 'hive'); s.ok.update([(cx + 1, 11, cz), (cx - 1, 11, cz)])
    s.set(cx - 1, 9, cz - 1, 'cobweb'); s.set(cx + 1, 5, cz - 1, 'cobweb')
    # the fallen sail: a lattice lying on the grass to the east, and the cap beyond it
    for i in range(9):
        s.set(11 + (i // 2), 1, 3 + i, 'fence')
        if i % 2 == 0 and i: s.set(12 + (i // 2), 1, 3 + i, 'wool'); s.set(10 + (i // 2), 1, 3 + i, 'slab')
    s.plan(1, [".tt.", "tttt", "tPt.", ".tt."], 14, 1, leg={'t': 'thatch', 'P': 'pine_log'}); s.plan(2, ["....", ".tt.", ".t..", "...."], 14, 1)
    for (x, z, f) in ((12, 13, 'poppy'), (14, 12, 'daisy'), (16, 9, 'bluebell'), (11, 2, 'daisy'), (17, 6, 'poppy'), (2, 13, 'bluebell'), (13, 8, 'tall_grass'), (15, 10, 'tall_grass')): s.set(x, 1, z, f)
    return s

def hull(s, x0, y0, z0, L, beam, depth, wood='plank', keel='pine_log', deck=True, broken=()):
    """A ship along z, bow to the north. Returns the deck layer."""
    for i in range(L):
        t = i / (L - 1.0)
        half = beam / 2.0 * min(1.0, 0.25 + 2.6 * t, 0.55 + 1.8 * (1 - t))      # pointed bow, fuller stern
        if i in broken: continue
        for y in range(depth):
            hw = max(0.6, half * (0.45 + 0.55 * (y + 1) / depth))
            cx = x0 + beam / 2.0
            for x in range(int(x0 - 1), int(x0 + beam + 2)):
                d = abs(x + 0.5 - cx)
                if d <= hw:
                    edge = d > hw - 1.0 or y == 0
                    s.set(x, y0 + y, z0 + i, (keel if y == 0 and d < 0.6 else wood) if edge else 'air')
        if deck:
            for x in range(int(x0 - 1), int(x0 + beam + 2)):
                if abs(x + 0.5 - (x0 + beam / 2.0)) <= half - 1.0 and s.get(x, y0 + depth - 1, z0 + i) == 'air': s.set(x, y0 + depth - 1, z0 + i, wood)
    return y0 + depth - 1

@reg(["shore"], 900, 75)
def beached_cog():
    s = S("beached_cog", "Beached trader", 13, 10, 25, 0, ("find", "wreck"),
          "Driven ashore whole and broken later, by people. The stern cabin was unbolted and carried off; the cargo of brick was not worth the walk. The ship's bell was, and they dropped it twenty paces up the beach.")
    d = hull(s, 2, 0, 2, 20, 7, 5, broken=(11, 12))
    for z in range(13, 23):                                   # the stern half slumps a layer
        for y in range(0, 6):
            for x in range(13):
                s.g[y][z][x] = s.g[y + 1][z][x] if y < 5 else None
    s.box(5, 4, 8, 5, 9, 8, 'pine_log'); s.set(4, 8, 8, 'slab'); s.set(6, 8, 8, 'slab'); s.set(5, 4, 8, 'pine_log')                # the mast still stands, with one yard
    s.box(3, 8, 8, 7, 8, 8, 'pine_log'); s.set(3, 7, 8, 'wool'); s.set(4, 7, 8, 'wool'); s.set(4, 6, 8, 'wool'); s.ok.update([(3, 7, 8), (4, 7, 8), (4, 6, 8)])
    s.set(4, 1, 5, 'brick'); s.set(5, 1, 5, 'brick'); s.set(6, 1, 5, 'brick'); s.set(5, 2, 5, 'brick'); s.set(4, 1, 6, 'brick'); s.set(6, 1, 7, 'crate'); s.set(5, 1, 9, 'brick'); s.set(4, 1, 9, 'brick')
    s.set(5, 3, 4, 'air'); s.set(5, 3, 5, 'air'); s.set(5, 2, 4, 'ladder'); s.set(5, 1, 4, 'ladder') if s.get(5, 1, 3) else None                     # hatch
    for (x, z) in ((3, 13), (8, 12), (5, 13), (10, 11), (1, 12)): s.set(x, 1, z, 'brick')
    s.set(9, 1, 13, 'plank'); s.set(2, 1, 14, 'slab')
    s.set(11, 1, 1, 'bell'); s.ok.add((11, 1, 1)); s.set(11, 2, 1, 'slab'); s.ok.add((11, 2, 1)); s.set(10, 1, 1, 'sand'); s.set(12, 1, 1, 'sand'); s.set(11, 1, 0, 'sand'); s.set(10, 2, 1, 'fence') if False else None
    s.set(11, 2, 1, 'plank'); s.set(10, 2, 1, 'plank'); s.set(10, 1, 1, 'plank')                                                                 # dropped with the beam it hung from
    s.set(1, 1, 20, 'kelp') if False else None
    s.set(0, 1, 18, 'chert'); s.set(11, 1, 20, 'rubble'); s.set(12, 1, 8, 'chert')
    return s

@reg(["open_sea"], 1000, 75)
def deep_wreck():
    s = S("deep_wreck", "The Deep Ledger", 15, 14, 31, 0, ("find", "wreck", "water"),
          "A big merchantman sitting upright on the sea bed as if moored there. The hold is full of harrow ore: far too much of it, stacked to the deck beams, which is the whole story.")
    d = hull(s, 3, 1, 2, 27, 9, 6)
    for z in range(31):                                        # water instead of air inside
        for y in range(14):
            for x in range(15):
                if s.g[y][z][x] == 'air': s.g[y][z][x] = None
    s.box(6, 0, 4, 8, 0, 26, 'sand')
    for z in range(8, 22):                                     # the cargo
        for x in range(5, 10):
            h = 2 + ((x * 3 + z * 5) % 3)
            if s.get(x, 2, z) is None and s.get(x, 1, z) is not None: s.box(x, 2, z, x, min(5, 1 + h), z, 'harrow_ore' if (x + z) % 4 else 'russet_ore')
    s.box(7, 6, 6, 7, 6, 7, None); s.box(6, 6, 14, 8, 6, 16, None)                                         # hatches
    s.box(7, 7, 10, 7, 13, 10, 'pine_log'); s.box(4, 12, 10, 10, 12, 10, 'pine_log'); s.box(7, 7, 20, 7, 10, 20, 'pine_log')         # main mast with its yard; the mizzen snapped
    s.box(5, 7, 23, 9, 9, 27, 'plank'); s.box(6, 7, 24, 8, 8, 26, None); s.set(7, 7, 23, None); s.set(7, 8, 23, None); s.set(5, 8, 25, 'clearpane'); s.set(9, 8, 25, 'clearpane')   # stern cabin
    s.set(7, 7, 26, 'bench'); s.set(8, 7, 26, 'crate'); s.set(6, 8, 26, 'lantern'); s.ok.add((6, 8, 26)); s.set(6, 9, 26, 'plank')
    s.set(7, 8, 3, 'bell'); s.set(7, 9, 3, 'plank'); s.set(7, 7, 2, 'pine_log'); s.set(7, 8, 2, 'pine_log'); s.set(7, 9, 2, 'pine_log'); s.ok.add((7, 8, 3))
    for (x, z, h) in ((2, 6, 3), (12, 12, 4), (3, 20, 2), (11, 24, 3), (7, 29, 2), (1, 14, 2), (13, 5, 2)): s.box(x, 0, z, x, h, z, 'kelp')
    for (x, z) in ((6, 12), (8, 18), (9, 9)): s.set(x, 7, z, 'kelp')
    s.ok.update((x, y, z) for x in range(15) for y in range(14) for z in range(31))
    return s

@reg(["highcrag", "pinehold"], 1600, 80, y_min=112)
def inland_ark():
    s = S("inland_ark", "The Ark of Somebody Sure", 15, 13, 29, 0, ("find", "wreck", "home"),
          "A ship built on a mountain, shored up with stones, provisioned, and lived in for years by someone waiting for the water. A garden has taken the deck. They were wrong, or early.")
    d = hull(s, 3, 2, 2, 25, 9, 5)
    for (x, z) in ((3, 8), (11, 8), (3, 14), (11, 14), (3, 20), (11, 20), (5, 4), (9, 4)):                 # shoring
        s.box(x, 0, z, x, 1, z, 'stonework'); s.set(x - 1 if x < 7 else x + 1, 0, z, 'stonework'); s.set(x, 2, z, 'pine_log')
    for z in range(5, 25, 3): s.set(7, 1, z, 'pine_log'); s.set(7, 0, z, 'stonework')
    s.box(7, 7, 12, 7, 12, 12, 'pine_log'); s.box(5, 11, 12, 9, 11, 12, 'slab'); s.ok.update((x, 11, 12) for x in range(5, 10))
    # deck garden
    for z in range(6, 22):
        for x in range(5, 10):
            if s.get(x, 6, z) == 'plank' and (x, z) != (7, 12) and (x + z) % 5 != 0: s.set(x, 6, z, 'loam')
    for (x, z, b) in ((5, 8, 'gourd_ripe'), (8, 9, 'knobroot_ripe'), (6, 10, 'duskberry_bush_ripe'), (9, 14, 'hullgrain_ripe'), (5, 15, 'hullgrain_ripe'), (8, 16, 'elder_sapling'), (6, 18, 'knobroot_ripe'), (9, 19, 'poppy'), (5, 20, 'tall_grass'), (6, 13, 'daisy')):
        if s.get(x, 6, z) == 'loam': s.set(x, 7, z, b)
    s.box(5, 7, 22, 9, 9, 25, 'plank'); s.box(6, 7, 23, 8, 8, 24, 'air'); s.set(7, 7, 22, 'door'); s.set(7, 8, 22, 'door'); s.set(6, 7, 24, 'bedroll'); s.set(8, 7, 24, 'hearth'); s.set(8, 9, 24, 'air'); s.set(7, 8, 24, 'lantern'); s.set(5, 8, 23, 'clearpane')
    # the hold: years of provisions, mostly eaten
    s.box(6, 3, 7, 6, 5, 7, 'pine_log'); s.set(7, 6, 7, 'air'); s.set(7, 5, 7, 'ladder'); s.set(7, 4, 7, 'ladder'); s.set(7, 3, 7, 'ladder'); s.set(7, 5, 6, 'plank') if s.get(7, 5, 6) == 'air' else None
    for (x, z, b) in ((6, 10, 'crate'), (8, 10, 'crate'), (6, 11, 'crate'), (8, 14, 'wool'), (6, 15, 'crate'), (7, 18, 'bench'), (8, 19, 'loom'), (6, 20, 'crate'), (6, 12, 'cobweb'), (8, 16, 'cobweb')):
        if s.get(x, 3, z) == 'air': s.set(x, 3, z, b)
    s.set(7, 5, 14, 'lantern') if s.get(7, 6, 14) in ('plank', 'loam') and s.get(7, 5, 14) == 'air' else None
    for i in range(6): s.set(12 + (1 if i < 3 else 2), 1 + i, 16, 'ladder') if False else None
    s.box(13, 0, 16, 13, 5, 16, 'pine_log'); [s.set(13, y, 17, 'ladder') for y in range(1, 7)]; s.box(13, 0, 18, 13, 6, 18, 'pine_log') if False else None
    s.box(12, 6, 17, 13, 6, 17, 'plank'); s.set(13, 6, 17, 'ladder'); s.set(12, 7, 17, 'air')
    return s

"""Surface finds, part A: towers, ruins, camps, bridges."""
from lib import S

WORLD = []   # (structure, spawn dict)
def reg(biomes, spacing, chance, y_min=0, y_max=0):
    def deco(fn):
        WORLD.append((fn, dict(biomes=biomes, spacing=spacing, chance=chance, y_min=y_min, y_max=y_max))); return fn
    return deco

def tower(s, cx, cz, r, y0, y1, wall, floor=None):
    s.disc(cx, y0, cz, r, wall, y1); s.disc(cx, y0+1, cz, r-1, 'air', y1)
    if floor: s.disc(cx, y0, cz, r-1, floor)

@reg(["highcrag", "pinehold", "dry_steppe", "paleleaf_wood"], 760, 70)
def toppled_watchtower():
    s = S("toppled_watchtower", "Toppled watchtower", 31, 9, 11, 0, ("find", "ruin"),
          "The top half fell east in one piece and lies where it landed; the bell rode it down and still hangs in what was the belfry.")
    tower(s, 5, 5, 4.3, 0, 7, 'stonework', 'plank')
    for y in range(3, 8):                       # the break runs down towards the east
        for z in range(11):
            for x in range(11):
                if s.g[y][z][x] and x - 5 > 6.5 - (y - 2) * 2.2 + (z % 3) * 0.6: s.g[y][z][x] = 'air' if (x-5)**2 + (z-5)**2 < 10 else None
    s.plan(1, ["D"], 5, 9, 2); s.set(5, 3, 9, 'clearpane')
    for y in range(1, 6): s.set(2, y, 5, 'ladder')
    s.set(4, 1, 2, 'bedroll'); s.set(7, 1, 3, 'crate'); s.set(3, 1, 7, 'rubble'); s.set(6, 1, 6, 'rubble')
    # the fallen drum: a tube on its side, half sunk, in three broken lengths
    for x in range(12, 28):
        if x in (16, 17, 22): continue
        for z in range(1, 10):
            for y in range(0, 6):
                d = (z - 5)**2 + (y - 1.5)**2
                if 6.5 < d <= 13.5: s.set(x, y, z, 'stonework')
                elif d <= 6.5 and y >= 1: s.set(x, y, z, 'air')
    for (x, z) in ((16, 3), (16, 6), (17, 5), (17, 7), (22, 4), (22, 6), (11, 4), (10, 7), (28, 3)): s.set(x, 1, z, 'rubble')
    for (x, z) in ((16, 5), (22, 5), (11, 6), (29, 6), (28, 7)): s.set(x, 0, z, 'rubble')
    # belfry end: the bell under its own lintel
    s.box(28, 0, 4, 29, 0, 6, 'stonework'); s.set(28, 3, 5, 'stonework'); s.set(28, 2, 5, 'bell'); s.set(28, 1, 5, 'air')
    s.set(28, 1, 4, 'stonework'); s.set(28, 2, 4, 'stonework'); s.set(28, 1, 6, 'stonework'); s.set(28, 2, 6, 'stonework'); s.set(28, 3, 4, 'slab'); s.set(28, 3, 6, 'slab')
    s.set(13, 1, 5, 'cobweb'); s.set(20, 1, 4, 'fern'); s.set(24, 1, 6, 'mushroom')
    return s

@reg(["highcrag", "snowfell", "dry_steppe"], 1100, 75, y_min=112)
def signal_beacon():
    s = S("signal_beacon", "Signal beacon", 9, 19, 9, 0, ("find", "tower"),
          "Still stocked with char for a warning nobody came to light. The log pile at the foot was split and never carried up.")
    for y in range(0, 14):
        r = 3.6 if y < 4 else 3.1 if y < 10 else 2.6
        s.disc(4, y, 4, r, 'stonework');
        if y: s.disc(4, y, 4, r - 1, 'air')
    s.disc(4, 7, 4, 2.2, 'plank'); s.disc(4, 13, 4, 3.6, 'stonework'); s.disc(4, 13, 4, 1.2, 'air')
    for y in range(1, 14): s.set(4, y, 2, 'ladder')
    s.set(4, 7, 2, 'ladder'); s.set(4, 13, 3, 'air'); s.set(4, 13, 2, 'ladder'); s.set(4, 13, 4, 'stonework'); s.set(4, 13, 5, 'stonework'); s.set(3, 13, 4, 'stonework'); s.set(5, 13, 4, 'stonework')
    s.plan(1, ["D"], 4, 7, 2); s.set(1, 5, 4, 'clearpane'); s.set(7, 10, 4, 'clearpane'); s.set(4, 10, 6, 'clearpane')
    s.set(6, 1, 4, 'bedroll'); s.set(2, 1, 5, 'crate'); s.set(5, 8, 5, 'bench'); s.set(3, 8, 5, 'crate'); s.set(4, 6, 4, 'lantern')
    # fire basket on the roof: a hearth on a plinth walled with char, four posts and a little cap
    s.circ(4, 14, 4, 3.6, 'stonework'); s.set(4, 14, 0, None); s.set(0, 14, 4, None); s.set(8, 14, 4, None); s.set(4, 14, 8, None)
    s.set(4, 14, 4, 'stonework'); s.set(4, 15, 4, 'hearth'); s.set(5, 14, 5, 'char_seam'); s.set(3, 14, 5, 'char_seam'); s.set(5, 14, 3, 'char_seam'); s.set(5, 15, 5, 'char_seam')
    for (x, z) in ((2, 2), (6, 2), (2, 6), (6, 6)): s.box(x, 14, z, x, 16, z, 'fence')
    s.box(2, 17, 2, 6, 17, 6, 'slab'); s.box(3, 18, 3, 5, 18, 5, 'slab'); s.set(4, 16, 4, 'air'); s.set(4, 17, 4, 'air')
    s.set(7, 1, 7, 'pine_log'); s.set(8, 1, 7, 'pine_log'); s.set(7, 1, 8, 'pine_log'); s.set(7, 2, 7, 'pine_log')
    return s

@reg(["dry_steppe", "highcrag", "pinehold"], 1300, 70)
def border_gatehouse():
    s = S("border_gatehouse", "Gate without a wall", 25, 13, 13, 0, ("find", "ruin"),
          "Two stout towers and a gate, guarding a wall that was never built: the footings run a few paces each way and stop. The armoury still has its forge.")
    for cx in (7, 17):
        s.box(cx-3, 0, 3, cx+3, 9, 9, 'stonework'); s.box(cx-2, 1, 4, cx+2, 9, 8, 'air')
        s.box(cx-2, 5, 4, cx+2, 5, 8, 'plank'); s.box(cx-3, 10, 3, cx+3, 10, 9, 'stonework')
        for x in range(cx-3, cx+4):
            for z in range(3, 10):
                if (x in (cx-3, cx+3) or z in (3, 9)) and (x + z) % 2 == 0: s.set(x, 11, z, 'stonework')
        s.box(cx-2, 10, 4, cx+2, 10, 8, 'slab')
    s.box(10, 0, 4, 14, 0, 8, 'path'); s.box(10, 6, 4, 14, 8, 8, 'stonework'); s.box(10, 6, 5, 14, 7, 7, 'air')   # gate passage with a room over it
    s.box(10, 5, 4, 14, 5, 8, 'stonework'); s.box(11, 5, 6, 13, 5, 6, 'air')                                    # murder slot
    s.box(10, 9, 4, 14, 9, 8, 'stonework')
    for x in range(10, 15): s.set(x, 4, 4, 'fence'); s.set(x, 3, 4, 'fence')                                    # the gate, stuck half way
    s.set(10, 2, 4, 'fence'); s.set(14, 2, 4, 'fence'); s.set(10, 1, 4, 'fence')
    for x in (10, 14): s.box(x, 6, 5, x, 7, 7, 'air')                                                            # doors from the towers into the gate room
    # west tower: guard room; east tower: armoury
    s.plan(1, ["D"], 9, 6, 2, leg={'D': 'air'}); s.plan(1, ["D"], 15, 6, 2, leg={'D': 'door'})
    s.set(5, 1, 4, 'bedroll'); s.set(5, 1, 8, 'bedroll'); s.set(8, 1, 4, 'hearth'); s.set(5, 1, 6, 'crate'); s.set(7, 4, 6, 'lantern')
    s.set(19, 1, 4, 'forge'); s.set(18, 1, 4, 'bench'); s.set(19, 1, 8, 'crate'); s.set(19, 2, 8, 'crate'); s.set(17, 1, 8, 'russet_ore'); s.set(17, 4, 6, 'lantern')
    for cx, lx in ((7, 5), (17, 19)):
        for y in range(1, 11): s.set(lx, y, 5 if cx == 7 else 6, 'ladder')
        s.set(lx, 5, 5 if cx == 7 else 6, 'ladder'); s.set(lx, 10, 5 if cx == 7 else 6, 'ladder')
    s.set(5, 3, 3, 'clearpane'); s.set(19, 3, 3, 'clearpane'); s.set(7, 7, 9, 'clearpane'); s.set(17, 7, 9, 'clearpane'); s.set(12, 7, 8, 'clearpane'); s.set(12, 7, 4, 'clearpane')
    # the wall that never was: footings that step down and stop
    for i, x in enumerate(range(3, -1, -1)): s.box(x, 0, 5, x, max(0, 3 - i), 7, 'stonework')
    for i, x in enumerate(range(21, 25)): s.box(x, 0, 5, x, max(0, 2 - i), 7, 'stonework')
    s.set(0, 1, 9, 'stonework'); s.set(1, 1, 10, 'stonework'); s.set(1, 1, 9, 'stonework'); s.set(0, 2, 9, 'stonework')    # a pile of cut stone waiting
    s.set(23, 1, 10, 'stonework'); s.set(24, 1, 10, 'stonework'); s.set(22, 1, 11, 'bench')
    s.box(10, 0, 0, 14, 0, 3, 'path'); s.box(10, 0, 9, 14, 0, 12, 'path'); s.swap('path', None, 0.3, (10, 0, 0, 14, 0, 2)); s.swap('path', None, 0.3, (10, 0, 10, 14, 0, 12))
    return s

@reg(["fen"], 900, 80)
def leaning_tower():
    s = S("leaning_tower", "The Tilt", 15, 17, 11, 1, ("find", "tower", "home"),
          "A weaver's tower built on fen mud. Each generation added a prop on the low side, longer than the last. The loom is on the top floor, wedged level.")
    s.box(1, 0, 1, 12, 0, 9, 'mud'); s.box(0, 1, 0, 13, 1, 10, None)
    for y in range(1, 15):
        off = (y - 1) // 4                         # one block east every four layers
        x0 = 3 + off
        s.box(x0, y, 2, x0 + 6, y, 8, 'stonework' if y < 6 else 'plank')
        if y > 1: s.box(x0 + 1, y, 3, x0 + 5, y, 7, 'air')
        if y in (5, 9, 13): s.box(x0 + 1, y, 3, x0 + 5, y, 7, 'plank')
        for (x, z) in ((x0, 2), (x0 + 6, 2), (x0, 8), (x0 + 6, 8)): s.set(x, y, z, 'willow_log')
    s.box(1, 1, 1, 9, 1, 9, 'stonework'); s.box(4, 1, 3, 8, 1, 7, 'plank')
    for y in range(2, 14): s.set(4 + (y - 1) // 4, y, 3, 'ladder')
    for y in (5, 9, 13): s.set(4 + (y - 1) // 4, y, 3, 'ladder')
    s.plan(2, ["D"], 6, 8, 3); s.set(3, 3, 5, 'clearpane'); s.set(10, 7, 5, 'clearpane'); s.set(7, 7, 2, 'clearpane'); s.set(11, 11, 5, 'clearpane'); s.set(8, 11, 8, 'clearpane'); s.set(5, 11, 5, 'clearpane')
    s.set(8, 2, 4, 'hearth'); s.set(8, 2, 7, 'crate'); s.set(5, 2, 7, 'bench')
    s.set(8, 6, 7, 'bedroll'); s.set(8, 6, 4, 'bedroll'); s.set(6, 6, 7, 'crate'); s.set(7, 8, 5, 'lantern')
    s.set(8, 10, 5, 'loom'); s.set(7, 10, 5, 'slab'); s.set(9, 10, 7, 'wool'); s.set(10, 10, 7, 'wool'); s.set(10, 11, 7, 'wool'); s.set(10, 10, 4, 'wool'); s.set(8, 12, 5, 'lantern')
    for j in range(4):                              # roof
        y = 15 + j // 2; s.box(5 + j, 15, 1 + j, 14 - j, 15, 9 - j, 'thatch') if j < 2 else None
    s.box(7, 16, 3, 12, 16, 7, 'thatch'); s.box(6, 14, 3, 10, 14, 7, 'air'); s.walls(6, 14, 2, 12, 14, 8, 'plank'); s.box(7, 14, 3, 11, 14, 7, 'air')
    # props on the low (east) side: short, longer, longest
    s.line((11, 1, 4), (10, 4, 4), 'pine_log'); s.line((12, 1, 6), (11, 7, 6), 'pine_log'); s.line((14, 1, 5), (12, 11, 5), 'pine_log')
    s.set(11, 1, 4, 'stonework'); s.set(12, 1, 6, 'stonework'); s.set(14, 1, 5, 'stonework'); s.set(13, 1, 5, 'mud'); s.set(14, 0, 5, 'stonework')
    s.set(2, 1, 9, 'reed'); s.set(1, 1, 10, 'reed'); s.set(12, 1, 9, 'reed'); s.set(0, 1, 3, 'reed')
    return s

@reg(["paleleaf_wood", "pinehold", "home_valley"], 420, 55)
def hunter_camp():
    s = S("hunter_camp", "Hunter's lean-to", 9, 5, 8, 0, ("find", "camp"),
          "One bedroll, one fire, hides on the rack. The second log seat was rolled up to the fire recently and has never been sat on.")
    s.plan(1, ["P...P", ".....", "....."], 1, 1, 3)
    s.plan(3, ["sssss", ".....", "....."], 1, 1); s.plan(2, [".....", "sssss", "....."], 1, 1); s.plan(1, [".....", ".....", "sssss"], 1, 1, leg={'s': 'thatch'})
    s.set(1, 3, 1, 'pine_log'); s.set(5, 3, 1, 'pine_log'); s.box(2, 3, 1, 4, 3, 1, 'thatch'); s.box(1, 2, 2, 5, 2, 2, 'thatch')
    s.box(2, 1, 1, 4, 1, 2, 'air'); s.box(2, 2, 1, 4, 2, 1, 'air'); s.set(2, 1, 1, 'bedroll'); s.set(4, 1, 1, 'crate')
    s.box(1, 1, 3, 5, 1, 3, 'thatch'); s.set(3, 1, 3, None); s.set(2, 1, 3, None)
    s.set(3, 0, 5, 'stonework'); s.set(3, 1, 5, 'hearth'); s.set(1, 1, 6, 'pine_log'); s.set(5, 1, 6, 'pine_log'); s.set(4, 1, 7, 'chert')
    s.box(7, 1, 2, 7, 2, 2, 'fence'); s.box(7, 1, 5, 7, 2, 5, 'fence'); s.box(7, 3, 2, 7, 3, 5, 'slab'); s.set(7, 2, 3, 'wool'); s.set(7, 2, 4, 'cobweb'); s.ok.add((7, 2, 3))
    s.set(8, 1, 0, 'pine_log'); s.set(8, 2, 0, 'pine_log'); s.set(7, 1, 0, 'pine_log'); s.set(6, 1, 0, 'bench')
    return s

@reg(["dry_steppe", "saltflat"], 1000, 75)
def caravan_last_stop():
    s = S("caravan_last_stop", "The caravan that stopped", 23, 6, 19, 0, ("find", "camp"),
          "Three wagons drawn up around a fire, bedrolls laid out, supper fire laid and never lit. One wagon lost a wheel on the way in; its salt is still aboard.")
    def wagon(x, z, along_x=True, cargo=(), tilt=False, cover=True):
        L, Wd = (7, 3) if along_x else (3, 7)
        s.box(x, 2, z, x+L-1, 2, z+Wd-1, 'plank')
        ends = [(x+1, z), (x+L-2, z), (x+1, z+Wd-1), (x+L-2, z+Wd-1)] if along_x else [(x, z+1), (x, z+Wd-2), (x+L-1, z+1), (x+L-1, z+Wd-2)]
        for i, (a, b) in enumerate(ends):
            if tilt and i in (1, 3): continue
            s.set(a, 1, b, 'pine_log')
        if tilt:
            for (a, b) in ends[1::2]: s.set(a, 1, b, 'rubble')
        for (a, b, blk) in cargo: s.set(x+a, 3, z+b, blk)
        if cover:
            for i in range(L if along_x else Wd):
                if i % 3 == 0:
                    if along_x: s.set(x+i, 3, z, 'fence'); s.set(x+i, 3, z+2, 'fence'); s.box(x+i, 4, z, x+i, 4, z+2, 'wool')
                    else: s.set(x, 3, z+i, 'fence'); s.set(x+2, 3, z+i, 'fence'); s.box(x, 4, z+i, x+2, 4, z+i, 'wool')
            if along_x: s.box(x+1, 4, z, x+L-2, 4, z+2, 'wool'); s.box(x+1, 5, z+1, x+L-2, 5, z+1, 'wool'); s.swap('wool', None, 0.25, (x, 4, z, x+L-1, 5, z+2))
            else: s.box(x, 4, z+1, x+2, 4, z+Wd-2, 'wool'); s.box(x+1, 5, z+1, x+1, 5, z+Wd-2, 'wool'); s.swap('wool', None, 0.25, (x, 4, z, x+2, 5, z+Wd-1))
    wagon(2, 1, True, [(1, 1, 'crate'), (2, 1, 'crate'), (4, 1, 'loom'), (5, 1, 'wool')])
    wagon(15, 5, False, [(1, 1, 'salt_crystal'), (1, 2, 'salt_crystal'), (1, 4, 'salt_crystal'), (1, 5, 'crate')], cover=False)
    wagon(3, 14, True, [(1, 1, 'wool'), (2, 1, 'wool'), (3, 1, 'kiln'), (5, 1, 'crate')], tilt=True)
    s.set(8, 2, 16, 'salt_crystal'); s.set(9, 1, 17, 'salt_crystal'); s.set(10, 1, 15, 'crate')          # spilled off the low end
    s.set(9, 2, 14, None); s.set(9, 2, 15, None); s.set(9, 2, 16, None); s.set(8, 1, 14, 'plank'); s.set(8, 1, 15, 'plank'); s.set(11, 1, 18, 'pine_log')   # the lost wheel
    s.set(10, 0, 9, 'stonework'); s.set(10, 1, 9, 'hearth'); s.set(11, 1, 9, 'char_seam')
    for (x, z) in ((8, 7), (12, 7), (7, 10), (13, 11), (10, 12)): s.set(x, 1, z, 'bedroll')
    s.set(9, 1, 11, 'pine_log'); s.set(12, 1, 9, 'pine_log'); s.set(8, 1, 9, 'chert')
    s.box(20, 1, 12, 20, 1, 16, 'fence'); s.box(18, 1, 16, 20, 1, 16, 'fence'); s.set(19, 1, 14, 'tall_grass'); s.set(21, 1, 14, 'wool')    # picket line, one bale of fodder
    for (x, z) in ((0, 9), (1, 9), (2, 9), (3, 9), (4, 9), (5, 9), (20, 9), (21, 9), (22, 9)): s.set(x, 0, z, 'path')
    return s

@reg(["snowfell"], 700, 70)
def ice_fisher_camp():
    s = S("ice_fisher_camp", "Ice fisher's camp", 15, 6, 13, 2, ("find", "camp"),
          "A pond, a hole kept open in the ice, a sled and a snow wall against the wind. The line is still down the hole.")
    for z in range(13):
        for x in range(15):
            d = ((x - 8) / 5.6)**2 + ((z - 7) / 4.4)**2
            if d < 1.0:
                s.set(x, 2, z, 'ice'); s.set(x, 1, z, 'water' if d < 0.72 else 'gravel'); s.set(x, 0, z, 'gravel')
            elif d < 1.35 and s.rng.random() < 0.8: s.set(x, 2, z, 'snow')
    s.set(8, 2, 7, 'water'); s.ok_loose.add((8, 2, 7)); s.set(9, 3, 7, 'fence'); s.set(9, 4, 7, 'fence'); s.set(8, 4, 7, 'slab'); s.ok.add((8, 4, 7))
    for y in (1, 2):
        for z in range(13):
            for x in range(15):
                if s.g[y][z][x] == 'water': s.ok_loose.add((x, y, z))
    s.set(8, 1, 7, 'kelp')
    for (x, z, h) in ((1, 1, 2), (2, 0, 2), (3, 0, 3), (4, 0, 3), (5, 0, 2), (0, 2, 2), (0, 3, 1), (6, 0, 1)): s.box(x, 2, z, x, 2 + h, z, 'snow')
    s.set(2, 2, 2, 'snow'); s.set(2, 3, 2, 'bedroll'); s.set(3, 2, 2, 'snow'); s.set(3, 3, 2, 'hearth'); s.set(1, 2, 2, 'snow'); s.set(1, 3, 2, 'crate'); s.set(4, 3, 1, 'lantern'); s.set(4, 4, 1, 'snow'); s.set(4, 4, 0, 'snow')
    s.set(4, 3, 1, 'air'); s.set(4, 3, 1, 'lantern')
    s.plan(3, ["sps", "sps"], 11, 3, leg={'s': 'slab', 'p': 'plank'}); s.set(12, 4, 4, 'crate'); s.set(12, 4, 3, 'wool')       # the sled
    s.set(6, 3, 6, 'pine_log'); s.set(10, 3, 9, 'chert')
    return s

@reg(["pinehold"], 800, 75)
def charcoal_clearing():
    s = S("charcoal_clearing", "Charcoal burners' clearing", 19, 6, 17, 0, ("find", "camp"),
          "Three earth clamps: one opened and emptied, one opened and full, one never lit. They meant to come back for the second.")
    def clamp(cx, cz, state):
        s.dome(cx, 1, cz, 2.6, 'loam', squash=0.9, fill='pine_log' if state == 2 else 'char_seam')
        s.set(cx, 1, cz, 'pine_log' if state == 2 else 'char_seam')
        if state == 0:      # emptied: a ring of earth and ash
            s.disc(cx, 1, cz, 1.6, 'air', 3); s.disc(cx, 0, cz, 1.5, 'ash'); s.box(cx-1, 1, cz+2, cx+1, 3, cz+3, None); s.set(cx, 1, cz, 'ash'); s.ok_loose.add((cx, 1, cz))
        if state == 1:      # opened on the south side, black inside
            s.box(cx-1, 1, cz+2, cx+1, 2, cz+3, None); s.set(cx, 3, cz+2, None)
    clamp(4, 4, 0); clamp(11, 3, 1); clamp(15, 9, 2)
    for i in range(5): s.box(1 + i, 1, 11, 1 + i, 1 if i in (0, 4) else 2, 13, 'pine_log')             # cordwood stack
    s.set(3, 3, 12, 'pine_log'); s.set(7, 1, 12, 'pine_log'); s.set(7, 1, 9, 'pine_log'); s.set(8, 1, 14, 'bench')
    s.plan(1, ["PppP", "p__p", "p__D", "PppP"], 10, 12, 2); s.plan(3, ["ssss", "ssss", "ssss", "ssss"], 10, 12, leg={'s': 'thatch'}); s.plan(4, ["....", ".tt.", ".tt.", "...."], 10, 12)
    s.box(10, 0, 12, 13, 0, 15, 'loam'); s.set(11, 1, 13, 'bedroll'); s.set(11, 1, 14, 'crate'); s.set(12, 1, 13, 'kiln'); s.set(12, 3, 14, 'air')
    for (x, z) in ((8, 6), (9, 7), (7, 7), (12, 8), (5, 8)): s.set(x, 0, z, 'ash')
    s.set(16, 1, 14, 'pine_log'); s.set(17, 1, 3, 'pine_log'); s.set(0, 1, 8, 'pine_log'); s.set(8, 1, 0, 'pine_log')                             # stumps
    return s

@reg(["highcrag", "dry_steppe", "pinehold"], 900, 70)
def prospector_dig():
    s = S("prospector_dig", "Prospector's dig", 15, 20, 13, 14, ("find", "camp", "mine"),
          "Four test pits that found nothing and a fifth that went down fourteen blocks and found plenty. The windlass rope is still paid out and the bucket is at the bottom, half full.")
    g = 14
    for (x, z, d) in ((2, 2, 2), (11, 1, 3), (12, 9, 2), (2, 10, 1)):
        s.box(x, g - d + 1, z, x + 1, g, z + 1, 'air'); s.set(x - 1, g + 1, z, 'rubble'); s.set(x + 2, g + 1, z + 1, 'gravel')
    s.box(5, 0, 4, 9, g, 8, 'stone'); s.box(6, 1, 5, 8, g, 7, 'air'); s.box(6, g, 5, 8, g, 7, 'air')
    for y in range(0, g): s.set(5, y, 5, 'stone')
    for y in range(3, g, 4): s.box(6, y, 7, 8, y, 7, 'pine_log') if y != 3 else None
    s.box(5, g, 4, 9, g, 4, 'pine_log'); s.box(5, g, 8, 9, g, 8, 'pine_log'); s.set(5, g+1, 4, 'fence'); s.set(9, g+1, 4, 'fence'); s.set(5, g+1, 8, 'fence'); s.set(9, g+1, 8, 'fence')
    s.box(5, g+2, 4, 5, g+2, 8, 'slab'); s.box(9, g+2, 4, 9, g+2, 8, 'slab'); s.box(5, g+3, 6, 9, g+3, 6, 'pine_log'); s.set(5, g+2, 6, 'fence'); s.set(9, g+2, 6, 'fence')   # windlass
    for y in range(g - 2, g + 3): s.set(7, y, 6, 'fence')
    s.ok.update((7, y, 6) for y in range(g - 2, g + 3))
    # the bottom: a drift east along the vein
    s.box(5, 0, 4, 14, 4, 8, 'stone'); s.box(6, 1, 5, 12, 2, 7, 'air'); s.box(6, 3, 5, 8, 4, 7, 'air'); s.box(6, 0, 5, 12, 0, 7, 'gravel')
    for y in range(1, g + 1): s.set(6, y, 5, 'ladder')
    s.plan(1, ["UUX", "__X", "VUU"], 12, 5); s.plan(2, ["UXX", "__U", "UUV"], 12, 5); s.set(11, 3, 6, 'harrow_ore'); s.set(12, 3, 6, 'russet_ore'); s.set(10, 3, 6, 'pine_log'); s.set(10, 1, 5, 'pine_log'); s.set(10, 2, 5, 'pine_log'); s.set(10, 1, 7, 'pine_log'); s.set(10, 2, 7, 'pine_log'); s.box(10, 3, 5, 10, 3, 7, 'pine_log')
    s.set(7, 1, 6, 'crate'); s.set(9, 1, 7, 'lantern'); s.ok.add((9, 1, 7)); s.set(9, 2, 7, 'pine_log'); s.set(9, 1, 7, 'torch'); s.set(9, 2, 7, 'air'); s.set(8, 1, 5, 'rubble')
    # camp
    s.plan(g+1, ["l_l", "l_l", "..."], 10, 4, leg={'l': 'wool'}); s.plan(g+2, [".l.", ".l."], 10, 4, leg={'l': 'wool'}); s.set(11, g+1, 4, 'bedroll'); s.set(11, g+1, 5, 'air')
    s.set(2, g+1, 6, 'bench'); s.set(2, g+1, 7, 'crate'); s.set(3, g, 7, 'stonework'); s.set(3, g+1, 7, 'hearth'); s.set(11, g+1, 8, 'rubble'); s.set(12, g+1, 7, 'rubble'); s.set(12, g+2, 7, 'rubble'); s.set(11, g+1, 7, 'rubble'); s.set(10, g+1, 8, 'gravel')
    s.set(4, g+1, 2, 'russet_ore'); s.set(1, g+1, 6, 'chert')
    return s

@reg(["saltflat", "shore", "dry_steppe"], 760, 80)
def salt_pans():
    s = S("salt_pans", "Salt pans", 21, 6, 17, 1, ("find", "work"),
          "Six evaporating pans. Two still hold brine, three have crusted over, and one somebody turned into a window: the first sheet of saltglass, propped up to cool.")
    for i, (x, z) in enumerate(((1, 1), (7, 1), (13, 1), (1, 8), (7, 8), (13, 8))):
        s.box(x, 1, z, x + 5, 1, z + 5, 'brick'); s.box(x, 0, z, x + 5, 0, z + 5, 'clay'); s.box(x + 1, 1, z + 1, x + 4, 1, z + 4, 'air')
        if i in (0, 4):
            s.box(x + 1, 0, z + 1, x + 4, 0, z + 4, 'water'); s.box(x, 0, z, x + 5, 0, z + 5, 'clay') if False else None
            s.walls(x, 0, z, x + 5, 0, z + 5, 'clay')
            for a in range(x + 1, x + 5):
                for b in range(z + 1, z + 5): s.ok_loose.add((a, 0, b))
        elif i in (1, 2, 3):
            s.box(x + 1, 0, z + 1, x + 4, 0, z + 4, 'salt_crystal'); s.swap('salt_crystal', 'clay', 0.3, (x + 1, 0, z + 1, x + 4, 0, z + 4))
            if i == 2: s.set(x + 2, 1, z + 2, 'salt_crystal'); s.set(x + 3, 1, z + 3, 'salt_crystal'); s.set(x + 3, 1, z + 2, 'salt_crystal'); s.set(x + 3, 2, z + 2, 'salt_crystal')
        else:
            s.box(x + 1, 0, z + 1, x + 4, 0, z + 4, 'sand'); s.set(x + 2, 1, z + 4, 'saltglass'); s.set(x + 2, 2, z + 4, 'saltglass'); s.set(x + 3, 1, z + 4, 'saltglass'); s.set(x + 3, 2, z + 4, 'saltglass'); s.set(x + 4, 1, z + 4, 'fence')
    s.box(6, 1, 7, 12, 1, 7, 'brick'); s.set(9, 1, 7, 'air')                              # feeder channel wall, breached
    s.plan(2, ["BBBB", "B__B", "B__D", "BBBB"], 16, 12, 3, leg={'D': 'air'}); s.plan(1, ["BBBB", "BppB", "BppB", "BBBB"], 16, 12); s.plan(4, ["ssss", "ssss", "ssss", "ssss"], 16, 12)
    s.set(19, 2, 14, 'air'); s.set(19, 3, 14, 'air'); s.set(19, 4, 14, 'slab'); s.set(17, 2, 13, 'kiln'); s.set(18, 2, 13, 'bench'); s.set(17, 2, 14, 'crate'); s.set(17, 3, 14, 'crate'); s.set(16, 3, 13, 'saltglass')
    s.set(20, 2, 15, 'salt_crystal'); s.set(20, 2, 16, 'salt_crystal'); s.set(19, 2, 16, 'salt_crystal'); s.set(20, 3, 16, 'salt_crystal'); s.set(15, 2, 16, 'fence'); s.set(15, 3, 16, 'slab'); s.ok.add((15, 3, 16))
    s.box(16, 1, 16, 20, 1, 16, 'brick'); s.box(19, 1, 15, 20, 1, 15, 'brick'); s.set(15, 1, 16, 'brick')
    return s

@reg(["dry_steppe", "highcrag", "home_valley"], 640, 65)
def shepherd_fold():
    s = S("shepherd_fold", "Shepherd's fold", 15, 6, 13, 0, ("find", "camp"),
          "A drystone ring for the flock and a stone beehive for the shepherd. The gate is open. The wool was baled and left, which shepherds do not do.")
    s.circ(6, 1, 6, 5.6, 'stonework', 2); s.circ(6, 3, 6, 5.6, 'stonework'); s.swap('stonework', None, 0.45, (0, 3, 0, 12, 3, 12)); s.swap('stonework', 'rubble', 0.08, (0, 1, 0, 12, 1, 12))
    s.box(5, 1, 11, 7, 3, 12, None); s.set(5, 1, 11, 'fence'); s.set(4, 1, 11, 'fence'); s.ok.add((4, 1, 11))
    s.set(3, 1, 3, 'wool'); s.set(4, 1, 3, 'wool'); s.set(3, 2, 3, 'wool'); s.set(3, 1, 4, 'wool'); s.set(8, 1, 4, 'tall_grass'); s.set(6, 1, 7, 'tall_grass'); s.set(4, 1, 8, 'daisy')
    s.set(9, 0, 6, 'stonework'); s.set(9, 1, 6, 'slab')                                        # water trough, dry
    s.dome(11, 1, 3, 2.6, 'stonework', squash=1.1); s.disc(11, 1, 3, 1.5, 'air', 2); s.box(11, 1, 5, 11, 2, 6, 'air'); s.set(11, 3, 5, 'stonework')
    s.set(10, 1, 2, 'bedroll'); s.set(12, 1, 2, 'hearth'); s.set(11, 4, 3, 'air'); s.set(11, 3, 3, 'air')
    s.set(13, 1, 7, 'crate'); s.set(14, 1, 6, 'fence'); s.set(14, 2, 6, 'lantern'); s.ok.add((14, 2, 6)); s.set(14, 3, 6, 'slab'); s.ok.add((14, 3, 6)); s.set(14, 2, 6, 'fence'); s.set(13, 3, 6, 'slab'); s.set(13, 2, 6, 'lantern'); s.ok.add((13, 3, 6))
    return s

@reg(["dry_steppe", "saltflat"], 1000, 75)
def dry_bridge():
    s = S("dry_bridge", "Bridge over nothing", 11, 10, 27, 4, ("find", "bridge"),
          "A handsome three-arch bridge over a gully of dry gravel. The river left; the toll-keeper stayed a while, then scratched out the prices. Something glints under the middle arch.")
    g = 4
    for z in range(4, 23):                        # the gully: 4 deep in the middle, shelving at the banks
        d = min(z - 3, 23 - z, 4)
        for x in range(11):
            s.box(x, g - d + 1, z, x, g, z, 'air'); s.set(x, g - d, z, 'gravel' if d == 4 else 'sand')
            if d == 4 and (x * 7 + z * 3) % 11 == 0: s.set(x, g - d, z, 'silt')
    for z in range(1, 26):                        # deck with a slight hump
        h = g + 1 + (1 if 8 <= z <= 18 else 0) + (1 if 11 <= z <= 15 else 0) - 1
        s.box(3, h, z, 7, h, z, 'stonework'); s.set(3, h + 1, z, 'stonework'); s.set(7, h + 1, z, 'stonework')
        if z % 4 == 1: s.set(3, h + 2, z, 'slab'); s.set(7, h + 2, z, 'slab')
        for x in range(4, 7): s.box(x, h + 1, z, x, h + 3, z, 'air')
    for pz in (7, 13, 19):                        # piers
        s.box(3, 0, pz - 1 if pz == 13 else pz, 7, g, pz + 1 if pz == 13 else pz, 'stonework')
    for z in range(4, 23):                        # arch soffits
        if s.get(5, 3, z) == 'air':
            near = min(abs(z - p) for p in (3, 7, 12, 14, 19, 23))
            if near == 1: s.box(3, g, z, 7, g, z, 'stonework'); s.box(3, g - 1, z, 7, g - 1, z, 'stonework')
            elif near == 2: s.box(3, g, z, 7, g, z, 'stonework')
    s.box(3, 1, 12, 7, 3, 14, 'stonework'); s.box(4, 1, 13, 6, 2, 13, 'air'); s.set(5, 1, 13, 'wen_ore'); s.set(4, 1, 13, 'lantern'); s.ok.add((4, 1, 13)); s.set(4, 1, 13, 'crate')   # the nook in the middle pier
    s.set(3, 1, 13, 'air'); s.set(3, 2, 13, 'air'); s.set(6, 2, 13, 'cobweb'); s.set(4, 2, 13, 'air')
    s.swap('stonework', 'air', 0.5, (3, 6, 8, 3, 7, 12)); s.set(2, 0, 10, 'rubble'); s.set(1, 0, 11, 'stonework'); s.set(2, 0, 12, 'rubble'); s.ok_loose.update([(2, 0, 10), (2, 0, 12)])
    # toll hut at the south end
    s.plan(g + 1, ["ppp", "p_p", "p_p"], 8, 23, g + 2); s.plan(g + 3, ["sss", "sss", "sss"], 8, 23); s.set(8, g + 1, 24, 'air'); s.set(8, g + 2, 24, 'air'); s.box(8, g, 23, 10, g, 25, 'plank')
    s.set(9, g + 1, 23, 'bench'); s.set(9, g + 2, 25, 'clearpane'); s.set(7, g + 1, 24, 'fence'); s.set(6, g + 1, 24, 'fence'); s.set(9, g + 1, 25, 'plank')
    s.set(2, g + 1, 2, 'boundary_stone'); s.set(8, g + 1, 2, 'boundary_stone'); s.set(1, 1, 16, 'chert'); s.set(9, 1, 9, 'chert'); s.set(8, 1, 15, 'tall_grass')
    return s

@reg(["fen"], 700, 75)
def fen_boardwalk():
    s = S("fen_boardwalk", "Reed-cutters' walk", 25, 6, 17, 1, ("find", "bridge"),
          "A plank walk on willow posts, dog-legging across the wet to a cutting stage. The last three planks were never laid; a neat stack of them waits at the end.")
    for z in range(17):
        for x in range(25):
            v = ((x * 13 + z * 7) % 17 + (x * 5 + z * 11) % 13) / 28.0
            d = min(abs(z - 3) if x < 9 else 99, abs(x - 9) if 3 <= z <= 11 else 99, abs(z - 11) if 9 <= x < 19 else 99, abs(x - 18) if 6 <= z <= 11 else 99)
            if d <= 2 + v * 2 or ((x - 19) / 5.0)**2 + ((z - 5) / 4.5)**2 < 1:
                s.set(x, 1, z, 'water' if v < 0.55 else 'mud'); s.set(x, 0, z, 'mud'); s.ok_loose.add((x, 1, z))
    def post(x, z): s.set(x, 1, z, 'willow_log'); s.set(x, 0, z, 'willow_log')
    walk = [(x, 3) for x in range(0, 10)] + [(9, z) for z in range(4, 12)] + [(x, 11) for x in range(10, 19)] + [(18, z) for z in range(10, 7, -1)]
    for i, (x, z) in enumerate(walk):
        s.set(x, 2, z, 'slab'); s.ok.add((x, 2, z))
        if i % 3 == 0: post(x, z); s.set(x, 2, z, 'plank')
    s.box(17, 2, 3, 22, 2, 7, 'plank')
    for (x, z) in ((17, 3), (22, 3), (17, 7), (22, 7), (20, 5)): post(x, z)
    s.box(21, 2, 3, 22, 2, 4, None); s.set(21, 2, 5, None)                                            # the unfinished corner
    s.set(18, 3, 6, 'plank'); s.set(18, 4, 6, 'slab'); s.set(19, 3, 6, 'plank')                       # the stack
    s.set(17, 3, 3, 'fence'); s.set(17, 4, 3, 'fence'); s.set(20, 3, 3, 'fence'); s.set(20, 4, 3, 'fence'); s.box(17, 5, 3, 20, 5, 3, 'slab')        # drying rack
    s.ok.update([(18, 5, 3), (19, 5, 3)]); s.set(18, 4, 3, 'thatch'); s.set(19, 4, 3, 'thatch'); s.ok.update([(18, 4, 3), (19, 4, 3)])
    s.set(22, 3, 7, 'fence'); s.set(22, 4, 7, 'fence'); s.set(22, 5, 7, 'slab'); s.set(21, 5, 7, 'slab'); s.set(21, 4, 7, 'lantern'); s.ok.add((21, 5, 7))
    s.set(17, 3, 5, 'thatch'); s.set(17, 3, 4, 'thatch'); s.set(17, 4, 4, 'thatch'); s.set(22, 3, 6, 'crate')
    for (x, z) in ((2, 1), (5, 5), (11, 9), (7, 12), (14, 13), (20, 9), (23, 6), (15, 4), (12, 2), (3, 6)):
        if s.get(x, 1, z) == 'mud': s.set(x, 2, z, 'reed')
    for (x, z) in ((20, 2), (23, 5), (16, 6), (10, 13), (7, 2)):
        if s.get(x, 1, z) == 'water': s.set(x, 2, z, 'lily')
    return s

@reg(["shore", "open_sea"], 900, 70)
def drowned_causeway():
    s = S("drowned_causeway", "Causeway to the tide", 7, 12, 41, 0, ("find", "bridge", "water"),
          "Stone piers marching out to sea, each one lower than the last, as if the builders kept deciding the water would stop rising. The last pier has a waystone on it.")
    for i, z in enumerate(range(2, 40, 6)):
        h = 10 - i - (1 if i > 3 else 0)
        s.box(2, 0, z, 4, h, z + 2, 'stonework'); s.box(1, 0, z, 5, 1, z + 2, 'stonework'); s.set(1, 2, z + 1, 'stonework'); s.set(5, 2, z + 1, 'stonework')
        if i < 6 and i not in (2, 4):
            h2 = 10 - (i + 1) - (1 if i + 1 > 3 else 0)
            for k, zz in enumerate(range(z + 3, z + 6)): s.box(2, h if k < 2 else h2, zz, 4, h if k < 2 else h2, zz, 'slab' if k == 1 else 'stonework')
        if i in (2, 4): s.set(3, 0, z + 4, 'stonework'); s.set(2, 0, z + 5, 'rubble'); s.set(4, 1, z + 4, 'stonework'); s.set(3, 0, z + 3, 'slab')
        s.set(2, 2, z - 1 if z > 2 else z, 'kelp') if i % 2 else None
    s.ok.update((x, y, z) for x in range(7) for y in range(12) for z in range(41))
    s.set(3, 4, 39, 'waystone'); s.set(2, 4, 38, 'stonework'); s.set(4, 4, 40, 'stonework'); s.set(3, 11, 3, 'boundary_stone'); s.set(2, 11, 2, 'slab'); s.set(4, 11, 2, 'slab')
    for (x, z) in ((0, 5), (6, 11), (0, 22), (6, 30), (1, 36)): s.set(x, 0, z, 'kelp'); s.set(x, 1, z, 'kelp')
    return s

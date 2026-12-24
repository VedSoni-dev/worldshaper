"""Surface finds, part C: shrines in the sky, bones, monuments, gardens."""
import math
from lib import S
from part_a import tower
from part_b import gable

WORLD = []
def reg(biomes, spacing, chance, y_min=0, y_max=0):
    def deco(fn):
        WORLD.append((fn, dict(biomes=biomes, spacing=spacing, chance=chance, y_min=y_min, y_max=y_max))); return fn
    return deco

RING = [(1, 0), (2, 0), (3, 0), (4, 0), (4, 1), (4, 2), (4, 3), (4, 4), (3, 4), (2, 4), (1, 4), (0, 4), (0, 3), (0, 2), (0, 1), (0, 0)]

@reg(["highcrag", "snowfell", "dry_steppe"], 1500, 80, y_min=104)
def sky_stair():
    s = S("sky_stair", "Stair to the weather", 9, 33, 9, 0, ("find", "sacred", "tower"),
          "A stair with no building, winding three times round a stone core to a platform where a bell hangs between glass pillars. In a storm the glass drinks the lightning and the russet floor bites; the shrine at the centre stands on plain stone, and that is the lesson.")
    s.box(3, 0, 3, 5, 25, 5, 'stonework'); s.box(2, 0, 2, 6, 0, 6, 'stonework')
    for i in range(48):
        dx, dz = RING[i % 16]; y = 1 + i // 2
        s.set(2 + dx, y, 2 + dz, 'slab' if i % 2 == 0 else 'stonework'); s.ok.add((2 + dx, y, 2 + dz))
        if i % 8 == 3: s.set(2 + dx, y - 1, 2 + dz, 'stonework')          # a corbel under every eighth step
    s.set(4, 4, 5, 'clearpane') if False else None
    top = 25
    s.disc(4, top, 4, 4.4, 'stonework'); s.set(2, top, 2, 'air'); s.set(3, top, 2, 'air'); s.set(2, top, 3, 'air'); s.set(2, top - 1, 2, 'stonework')
    s.circ(4, top, 4, 3.4, 'russet_ore', t=1.2); s.set(2, top, 2, 'air'); s.set(3, top, 2, 'air'); s.set(2, top, 3, 'air')
    s.set(4, top + 1, 4, 'shrine')
    for (x, z) in ((1, 6), (7, 6)): s.box(x, top + 1, z, x, top + 5, z, 'saltglass')
    s.box(1, top + 6, 6, 7, top + 6, 6, 'stonework'); s.set(4, top + 5, 6, 'bell'); s.set(1, top + 7, 6, 'saltglass'); s.set(7, top + 7, 6, 'saltglass'); s.set(4, top + 7, 6, 'slab')
    s.set(6, top + 1, 1, 'fence'); s.set(7, top + 1, 2, 'fence'); s.set(1, top + 1, 2, 'fence'); s.set(0, top + 1, 4, 'fence'); s.set(8, top + 1, 4, 'fence'); s.set(4, top + 1, 0, 'fence')
    s.set(4, 1, 7, 'chert'); s.set(7, 1, 7, 'cairn')
    return s

@reg(["highcrag", "snowfell", "paleleaf_wood", "dry_steppe"], 1800, 80)
def floating_shrine():
    s = S("floating_shrine", "The rock that left", 17, 31, 17, 0, ("find", "sacred", "magic"),
          "A piece of hillside hanging in the air over the hole it came out of, roots and all. Five standing stones on the ground are still arguing with it. There is a waystone up there, and no stair: whoever set it did not need one.")
    cx = cz = 8
    for a in range(5):                                             # the ring below, and the scar
        x = round(cx + 6.4 * math.cos(a * 1.257 + 0.3)); z = round(cz + 6.4 * math.sin(a * 1.257 + 0.3))
        s.box(x, 0, z, x, 2 + (a % 2), z, 'standing_stone')
    s.disc(cx, 0, cz, 3.2, 'gravel'); s.disc(cx, 0, cz, 1.8, 'stone'); s.set(cx + 1, 0, cz, 'lumen'); s.set(cx - 2, 1, cz + 1, 'rubble'); s.set(cx + 2, 1, cz - 2, 'stone')
    y0 = 19
    for y in range(y0, y0 + 7):                                    # the island: a ragged cone, turf on top
        r = 0.8 + (y - y0) * 0.85 + ((y * 7) % 3) * 0.25
        for z in range(17):
            for x in range(17):
                d = math.hypot(x - cx + 0.3 * math.sin(y), z - cz) + ((x * 5 + z * 3 + y) % 4) * 0.3
                if d <= r: s.set(x, y, z, 'stone' if y < y0 + 5 else 'loam' if y < y0 + 6 else 'meadow_turf')
    s.set(cx, y0 + 2, cz, 'lumen'); s.set(cx, y0 - 1, cz, 'stone')
    for (x, z, n) in ((7, 9, 5), (10, 8, 3), (6, 6, 4), (9, 11, 6), (11, 6, 2), (5, 9, 3)):                # roots hanging underneath
        t = min(y for y in range(y0, y0 + 7) if s.get(x, y, z))
        for k in range(1, n + 1): s.set(x, t - k, z, 'willow_log'); s.ok.add((x, t - k, z))
    g = y0 + 7
    s.set(cx, g, cz, 'waystone'); s.set(cx - 2, g, cz - 1, 'standing_stone'); s.set(cx - 2, g + 1, cz - 1, 'standing_stone'); s.set(cx + 2, g, cz + 2, 'standing_stone')
    s.box(cx + 2, g, cz - 2, cx + 2, g + 3, cz - 2, 'willow_log'); s.disc(cx + 2, g + 3, cz - 2, 2.2, 'willow_leaves'); s.disc(cx + 2, g + 4, cz - 2, 1.3, 'willow_leaves'); s.set(cx + 2, g + 3, cz - 2, 'willow_log')
    for (dx, dz) in ((0, 0), (4, -2), (2, 0), (1, -4)): s.set(cx + dx, g + 2, cz + dz, 'willow_leaves') if s.get(cx + dx, g + 3, cz + dz) == 'willow_leaves' else None
    for (x, z, b) in ((6, 10, 'bluebell'), (10, 10, 'elder_sapling'), (7, 6, 'daisy'), (5, 8, 'tall_grass'), (9, 6, 'bluebell'), (11, 9, 'fern'), (8, 11, 'tall_grass')):
        if s.get(x, g - 1, z) == 'meadow_turf' and s.get(x, g, z) is None: s.set(x, g, z, b)
    return s

@reg(["saltflat", "dry_steppe"], 1500, 80)
def storm_lectern():
    s = S("storm_lectern", "The Lightning Desk", 11, 20, 11, 0, ("find", "magic"),
          "A needle of saltglass on a stone dais, with russet lines let into the floor running to a resonator. Somebody was teaching lightning to write. The scorch marks say it was a quick learner. Visit in fair weather.")
    s.box(0, 0, 0, 10, 0, 10, 'stonework'); s.box(1, 1, 1, 9, 1, 9, 'stonework'); s.box(2, 2, 2, 8, 2, 8, 'stonework')
    for i in (0, 10): s.set(i, 0, 0, None); s.set(i, 0, 10, None)
    s.box(5, 3, 5, 5, 18, 5, 'saltglass'); s.set(5, 19, 5, 'saltglass'); s.set(4, 3, 5, 'saltglass'); s.set(6, 3, 5, 'saltglass'); s.set(5, 3, 4, 'saltglass'); s.set(5, 3, 6, 'saltglass'); s.set(5, 4, 4, 'saltglass'); s.set(5, 4, 6, 'saltglass')
    for d in range(1, 4): s.set(5 + d, 2, 5, 'russet_ore'); s.set(5 - d, 2, 5, 'russet_ore'); s.set(5, 2, 5 + d, 'russet_ore')
    s.set(5, 2, 5, 'russet_ore'); s.set(8, 2, 4, 'russet_ore'); s.set(8, 2, 3, 'russet_ore'); s.set(2, 2, 6, 'russet_ore'); s.set(2, 2, 7, 'russet_ore')
    s.set(8, 3, 3, 'resonator'); s.set(2, 3, 7, 'bench'); s.set(2, 3, 3, 'crate'); s.set(5, 3, 8, 'glasstone'); s.set(5, 2, 9, 'glasstone') if False else None
    for (x, z) in ((3, 3), (7, 7), (4, 7), (7, 2), (3, 6)): s.set(x, 2, z, 'glasstone')                              # where it struck
    s.set(1, 1, 5, 'ash'); s.set(9, 2, 6, 'ash') if False else None; s.set(6, 1, 9, 'ash')
    for (x, z) in ((2, 2), (8, 8)): s.set(x, 3, z, 'fence'); s.set(x, 4, z, 'fence'); s.set(x, 5, z, 'lantern'); s.ok.add((x, 5, z)); s.set(x, 5, z, 'torch')
    return s

def rib(s, x, y, z, wide, high, blk='chalk', side=0, broken=0):
    """One pair of ribs in the x-y plane at z, springing from a spine at (x, y)."""
    for sg in (-1, 1):
        if side and sg != side: continue
        n = 24
        for i in range(n + 1):
            a = math.pi / 2 * i / n
            px = x + sg * round(wide * math.sin(a) ** 0.8); py = round(y - high * (1 - math.cos(a)))
            if broken and i > n * (1 - broken): break
            if py >= 0: s.set(px, py, z, blk)

@reg(["dry_steppe", "saltflat", "highcrag"], 1500, 80)
def giant_ribs():
    s = S("giant_ribs", "The Long Sleeper", 17, 12, 43, 1, ("find", "bones"),
          "Something enormous lay down here and stayed. The ribs make a nave. A keening shard is wedged between the fourth and fifth, and the ribs either side are cracked outward, which tells you how it died. Somebody has been camping in the skull.")
    cx = 8
    for z in range(10, 41):                                        # spine, sagging to the tail
        y = 8 if z < 24 else 8 - (z - 24) // 3
        s.set(cx, max(1, y), z, 'chalk')
        if z % 2 == 0 and y > 1: s.set(cx, y + 1, z, 'chalk')
        if z < 36 and (z - 11) % 3 == 0:
            k = (z - 11) // 3; w = 6 if 1 <= k <= 5 else 5 if k < 7 else 3; h = max(2, y - 1)
            rib(s, cx, y, z, w, h, broken=0.55 if k == 3 else 0.35 if k == 4 else 0, side=0)
            if k == 6: rib(s, cx, y, z, w, h, side=-1);
    for z in (20, 23):                                             # the two cracked ribs lean outward
        for y in range(1, 4): s.set(cx + 7, y, z, 'chalk') if y < 3 else None
    s.set(cx + 5, 1, 21, 'chalk'); s.set(cx + 6, 1, 22, 'chalk'); s.set(cx + 4, 1, 22, 'rubble'); s.ok_loose.add((cx + 4, 1, 22))
    s.set(cx + 3, 4, 21, 'keening_shard'); s.set(cx + 3, 3, 21, 'chalk'); s.set(cx + 3, 2, 21, 'chalk'); s.set(cx + 3, 1, 21, 'chalk'); s.set(cx + 2, 5, 21, 'chalk'); s.set(cx + 1, 6, 21, 'chalk'); s.set(cx, 7, 21, 'chalk')
    # skull: a long hollow box with sockets, jaw half sunk
    for z in range(0, 10):
        hw = 2.2 + 2.2 * min(1, z / 4.0); hh = 2.5 + 2.5 * min(1, z / 5.0)
        for y in range(1, 9):
            for x in range(17):
                dx = abs(x - cx) / hw; dy = abs(y - 3.5) / hh
                d = dx ** 2.6 + dy ** 2.6
                if d <= 1.0: s.set(x, y, z, 'chalk' if d > 0.42 or z == 0 else 'air')
    for (x, y, z) in ((5, 5, 5), (5, 5, 6), (5, 6, 5), (11, 5, 5), (11, 5, 6), (11, 6, 5), (4, 5, 5), (12, 5, 5), (4, 5, 6), (12, 5, 6)): s.set(x, y, z, 'air')        # eye sockets
    s.set(7, 2, 0, 'air'); s.set(9, 2, 0, 'air'); s.set(8, 3, 0, 'air')                                                                                             # nostrils
    for x in range(5, 12): s.set(x, 1, 9, 'air'); s.set(x, 2, 9, 'air'); s.set(x, 3, 9, 'air') if 6 <= x <= 10 else None                                           # open at the neck
    for x in (5, 7, 9, 11): s.set(x, 1, 1 if x in (7, 9) else 2, 'chalk')                                                                                          # teeth
    s.set(6, 1, 6, 'bedroll'); s.set(10, 1, 7, 'hearth'); s.set(10, 1, 5, 'crate'); s.set(8, 1, 4, 'torch'); s.set(7, 1, 8, 'pine_log')
    s.set(2, 1, 30, 'chalk'); s.set(3, 1, 33, 'chalk'); s.set(13, 1, 37, 'chalk'); s.set(12, 1, 28, 'chert'); s.set(4, 1, 16, 'tall_grass')
    return s

@reg(["open_sea", "shore"], 1300, 70)
def sea_giant_bones():
    s = S("sea_giant_bones", "The Swimmer", 21, 9, 37, 0, ("find", "bones", "water"),
          "A paddle-limbed giant on the sea bed, neck stretched out as if still reaching for the surface. Lumen has grown in one eye socket. Fish use the ribs as a street.")
    cx = 10; s.clip = True
    for z in range(0, 34):
        y = 3 if z > 9 else 1 + (z // 4)
        s.set(cx, y, z, 'chalk'); s.set(cx, y - 1, z, 'chalk') if z % 3 == 0 else None
        if 13 <= z <= 25 and z % 3 == 1: rib(s, cx, y, z, 4, 3)
    s.box(cx - 1, 0, 0, cx + 1, 2, 3, 'chalk'); s.set(cx, 1, 1, None); s.set(cx, 1, 2, None); s.set(cx - 1, 1, 2, 'lumen'); s.set(cx + 1, 1, 2, None); s.set(cx, 2, 0, None)
    for (z0, sg, n) in ((14, -1, 7), (14, 1, 7), (24, -1, 5), (24, 1, 5)):                                   # paddles: an arm, then a fan of finger bones
        for i in range(1, n + 1): s.set(cx + sg * (4 + i), 0, z0 + i // 2, 'chalk')
        ex = cx + sg * (4 + n); ez = z0 + n // 2
        for k in (-2, 0, 2): s.set(ex + sg, 0, ez + k, 'chalk'); s.set(ex + sg * 2, 0, ez + k + (1 if k else 0), 'chalk') if 0 <= ex + sg * 2 < 21 else None
    for z in range(34, 37): s.set(cx, 0 if z > 34 else 1, z, 'chalk')
    for (x, z, h) in ((7, 17, 4), (13, 20, 3), (4, 12, 2), (16, 27, 3), (9, 30, 2), (12, 8, 2), (2, 22, 3), (18, 16, 2)): s.box(x, 0, z, x, h, z, 'kelp')
    s.set(8, 0, 19, 'sand'); s.set(8, 1, 19, 'crate'); s.set(12, 0, 22, 'wen_ore')
    s.ok.update((x, y, z) for x in range(21) for y in range(9) for z in range(37))
    return s

@reg(["snowfell", "highcrag", "fen"], 1400, 80)
def giant_hand():
    s = S("giant_hand", "The Lamplighter", 15, 18, 11, 0, ("find", "bones", "magic"),
          "A hand of bone as tall as a mill, reaching straight up out of the ground, with a lantern hooked on one curled finger. The lantern is lit. People have left a fusing altar and a few offerings at the wrist, to be on the safe side.")
    for x in (6, 8): s.box(x, 0, 5, x, 5, 5, 'chalk')                                   # the two bones of the forearm
    s.box(5, 0, 4, 9, 0, 6, 'chalk'); s.set(7, 0, 5, 'rubble'); s.set(5, 0, 4, None); s.set(9, 0, 6, None)
    s.box(5, 5, 5, 9, 6, 5, 'chalk'); s.set(6, 6, 4, 'chalk'); s.set(8, 5, 4, 'chalk'); s.set(5, 5, 5, None); s.set(9, 5, 5, None)          # wrist
    for x in range(4, 11):                                                              # palm: four long bones with daylight between
        for y in range(7, 11):
            if x % 2 == 0 or y in (7, 10): s.set(x, y, 5, 'chalk')
    for (x, k) in ((4, 3), (6, 4), (8, 5), (10, 3)):                                     # fingers: up, then curling forward, tips down
        s.set(x, 11, 4, 'chalk')                                                        # knuckle
        for i in range(k): s.set(x, 11 + i, 5, 'chalk')
        t = 11 + k
        for (dy, dz) in ((-1, 1), (0, 1), (0, 2), (0, 3), (-1, 3)): s.set(x, t + dy, 5 + dz, 'chalk')
        if x == 10: s.set(x, t - 1, 8, None)                                            # the little finger is a joint short
    s.set(8, 14, 8, 'lantern')
    for (x, y, z) in ((11, 8, 5), (12, 8, 5), (12, 9, 5), (13, 9, 5), (13, 10, 5), (13, 10, 6), (13, 11, 6)): s.set(x, y, z, 'chalk')      # thumb
    s.set(7, 0, 8, 'stonework'); s.set(7, 1, 8, 'altar'); s.set(6, 1, 9, 'chert'); s.set(8, 1, 9, 'chert'); s.set(9, 1, 8, 'gourd_ripe'); s.set(5, 1, 8, 'cairn'); s.set(7, 1, 10, 'bluebell'); s.set(4, 1, 6, 'chalk'); s.set(11, 1, 3, 'rubble')
    return s

@reg(["dry_steppe", "saltflat", "paleleaf_wood"], 1500, 80)
def fallen_colossus():
    s = S("fallen_colossus", "Somebody Important", 27, 14, 17, 0, ("find", "ruin", "home"),
          "Two stone legs on a plinth and, forty paces off, the head, lying on one ear. The name on the plinth has been chiselled out by somebody with strong feelings. A hermit lives in the head, with the mouth for a door. One eye is still lumen.")
    s.box(1, 0, 4, 9, 2, 12, 'stonework'); s.box(2, 3, 5, 8, 3, 11, 'stonework'); s.set(4, 1, 12, 'boundary_stone') if False else None
    for x in range(3, 8): s.set(x, 2, 12, 'rubble' if x % 2 else 'stonework')                                              # the name
    for lx in (2, 6):
        s.box(lx, 4, 6, lx + 2, 4, 10, 'stonework'); s.box(lx, 5, 7, lx + 2, 5, 9, 'stonework')                              # feet
        for y in range(6, 13): s.box(lx, y, 7, lx + 2, y, 9, 'stonework')
    for (x, y, z) in ((2, 12, 7), (3, 12, 9), (2, 11, 7), (8, 12, 9), (8, 12, 8), (7, 12, 9), (8, 11, 9), (6, 12, 7), (8, 10, 9), (4, 12, 7)): s.set(x, y, z, None)     # broken off at different heights
    s.box(6, 10, 7, 8, 12, 9, None); s.set(6, 10, 7, 'stonework'); s.set(7, 10, 8, 'stonework')
    s.set(10, 1, 8, 'rubble'); s.set(11, 1, 6, 'stonework'); s.set(12, 1, 9, 'rubble'); s.set(13, 1, 7, 'stonework'); s.set(13, 2, 7, 'rubble') if False else None; s.set(11, 1, 10, 'stonework'); s.set(11, 2, 10, 'stonework')
    # the head, on its side: face looks south, crown to the east
    hx, hz = 20, 8
    for y in range(0, 9):
        for z in range(17):
            for x in range(27):
                d = ((x - hx) / 5.4) ** 2 + ((y - 3.5) / 4.8) ** 2 + ((z - hz) / 4.6) ** 2
                if d <= 1: s.set(x, y, z, 'stonework' if d > 0.5 else 'air')
    s.box(18, 0, 6, 22, 0, 10, 'stonework'); s.box(18, 1, 6, 22, 1, 10, 'air') if False else None
    for x in range(16, 25):                                        # helmet rim
        for y in range(0, 9):
            if s.get(x, y, hz - 4) == 'stonework' and x >= 23: s.set(x, y, hz - 4, 'brick')
    s.box(17, 1, 12, 18, 2, 12, 'air'); s.box(17, 1, 11, 18, 2, 11, 'air'); s.set(17, 3, 12, 'air') if False else None                               # the mouth: a door
    s.set(21, 2, 12, 'lumen'); s.set(21, 5, 12, 'air'); s.set(21, 5, 11, 'air'); s.set(21, 2, 11, 'air')                                             # eyes one above the other; the upper is gone
    s.set(19, 3, 12, 'stonework'); s.set(19, 4, 12, 'stonework'); s.set(19, 3, 13, 'stonework'); s.set(19, 4, 13, 'stonework')                       # nose
    s.set(20, 1, 6, 'bedroll'); s.set(22, 1, 8, 'hearth'); s.set(18, 1, 6, 'crate'); s.set(19, 1, 5, 'bench') if s.get(19, 1, 5) == 'air' else None; s.set(20, 4, 8, 'lantern') if False else None
    s.set(22, 1, 10, 'crate'); s.set(17, 1, 8, 'bench'); s.set(16, 1, 13, 'gourd_ripe'); s.set(15, 1, 12, 'knobroot_ripe'); s.set(16, 0, 13, 'tilled_soil'); s.set(15, 0, 12, 'tilled_soil'); s.set(15, 0, 13, 'tilled_soil'); s.set(15, 1, 13, 'knobroot_ripe')
    return s

@reg(["highcrag", "snowfell"], 1300, 80, y_min=114)
def star_observatory():
    s = S("star_observatory", "Observatory of the Seven", 15, 15, 15, 0, ("find", "tower", "magic"),
          "A domed tower with a slit for a sighting tube. The floor is a star map: seven lumen stones set in dark rock. The tube is trained on an eighth place in the pattern, where there is no stone and, the notes on the bench suggest, no star either. Not any more.")
    cx = cz = 7
    tower(s, cx, cz, 6.4, 0, 6, 'stonework', 'deepstone')
    s.dome(cx, 7, cz, 6.4, 'stonework', squash=0.95);
    for y in range(7, 14):
        for z in range(15):
            for x in range(15):
                if (x - cx) ** 2 + (z - cz) ** 2 + ((y - 7) / 0.95) ** 2 <= 5.4 ** 2: s.set(x, y, z, 'air')
    for z in range(0, cz + 1):                                     # the slit, from the zenith down the north side
        for y in range(8, 15):
            if s.get(cx, y, z) == 'stonework': s.set(cx, y, z, 'air')
    for (x, z) in ((4, 5), (6, 3), (9, 4), (10, 7), (8, 9), (5, 10), (3, 8)): s.set(x, 0, z, 'lumen')      # the seven
    s.set(7, 0, 6, 'chalk')                                                                                # the eighth place
    s.line((8, 1, 10), (7, 10, 3), 'pine_log'); s.set(7, 11, 2, 'clearpane'); s.set(8, 1, 11, 'stonework'); s.set(8, 2, 11, 'stonework'); s.set(8, 1, 10, 'stonework'); s.set(7, 1, 10, 'stonework'); s.set(9, 1, 10, 'stonework')
    s.set(cx, 1, 13, 'door'); s.set(cx, 2, 13, 'door'); s.set(1, 3, cz, 'clearpane'); s.set(13, 3, cz, 'clearpane')
    s.set(11, 1, 9, 'bench'); s.set(11, 1, 10, 'crate'); s.set(3, 1, 4, 'bedroll'); s.set(3, 1, 10, 'hearth'); s.set(11, 1, 4, 'crate'); s.set(11, 2, 4, 'crate'); s.set(10, 1, 3, 'resonator') if False else None
    s.set(4, 5, 4, 'lantern') if False else None; s.set(2, 1, 6, 'crate'); s.set(12, 1, 6, 'bench')
    for y in range(1, 7): s.set(12, y, 8, 'ladder')
    s.box(10, 6, 8, 11, 6, 10, 'plank'); s.box(11, 6, 5, 12, 6, 7, 'plank'); s.set(12, 6, 8, 'ladder'); s.set(11, 7, 10, 'lantern'); s.ok.add((11, 7, 10)); s.set(11, 7, 10, 'torch')
    return s

@reg(["dry_steppe", "saltflat", "home_valley"], 1200, 75)
def sundial_court():
    s = S("sundial_court", "Court of hours", 21, 9, 21, 0, ("find", "sacred"),
          "A paved round with a leaning gnomon and twelve hour-stones, each cut from a different rock, the costly ones toward evening. The stone for the last hour before dark is missing and the mortar there is fresh.")
    cx = cz = 10
    for z in range(21):
        for x in range(21):
            d = math.hypot(x - cx, z - cz)
            if d <= 9.6: s.set(x, 0, z, 'stonework' if (int(d) % 3 == 0 or (x + z) % 2 == 0) else 'path')
    s.circ(cx, 0, cz, 9.6, 'brick'); s.circ(cx, 0, cz, 6.3, 'chalk', t=0.8)
    for i in range(7): s.set(cx, 1 + i, cz + 2 - i, 'standing_stone'); s.set(cx, i, cz + 2 - i, 'standing_stone') if i else None        # gnomon leaning north
    s.set(cx, 1, cz + 3, 'standing_stone'); s.set(cx, 1, cz + 1, 'standing_stone'); s.set(cx, 2, cz, 'standing_stone'); s.set(cx, 1, cz, 'standing_stone'); s.set(cx, 1, cz - 1, 'standing_stone'); s.set(cx, 2, cz - 1, 'standing_stone'); s.set(cx, 3, cz - 1, 'standing_stone'); s.set(cx, 2, cz - 2, 'standing_stone'); s.set(cx, 3, cz - 2, 'standing_stone'); s.set(cx, 4, cz - 2, 'standing_stone')
    hours = ['clay', 'chalk', 'brick', 'char_seam', 'stone', 'salt_crystal', 'russet_ore', 'wen_ore', 'glasstone', 'saltglass', 'lumen', None]
    for i, b in enumerate(hours):                                  # morning in the west, round by north to evening in the east
        a = math.pi + i * math.pi / 11
        x = round(cx + 8 * math.cos(a)); z = round(cz - 8 * math.sin(a) * 0.999)
        s.set(x, 1, z, 'stonework');
        if b: s.set(x, 2, z, b)
        else: s.set(x, 1, z, 'clay'); s.set(x - 1, 1, z + 1, 'bench'); s.set(x - 1, 1, z + 2, 'chert')
    s.set(cx - 3, 1, cz + 8, 'boundary_stone'); s.set(cx + 3, 1, cz + 8, 'boundary_stone'); s.set(cx, 1, cz + 6, 'slab')
    s.swap('path', None, 0.12); s.swap('stonework', 'rubble', 0.02, (0, 0, 0, 20, 0, 20))
    return s

def maze(rng, n):
    """Perfect maze on an n x n cell grid: returns the set of open (x, z) on a (2n+1) grid."""
    open_ = set(); seen = {(0, 0)}; st = [(0, 0)]
    open_.add((1, 1))
    while st:
        x, z = st[-1]
        nb = [(x + dx, z + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if 0 <= x + dx < n and 0 <= z + dz < n and (x + dx, z + dz) not in seen]
        if not nb: st.pop(); continue
        a, b = rng.choice(nb); seen.add((a, b)); open_.add((2 * a + 1, 2 * b + 1)); open_.add((x + a + 1, z + b + 1)); st.append((a, b))
    return open_

def solve(open_, a, b):
    prev = {a: None}; q = [a]
    for p in q:
        if p == b: break
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (p[0] + dx, p[1] + dz)
            if n in open_ and n not in prev: prev[n] = p; q.append(n)
    out = []; p = b
    while p: out.append(p); p = prev[p]
    return out

@reg(["paleleaf_wood", "home_valley"], 1500, 80)
def hedge_maze():
    s = S("hedge_maze", "The Patient Hedge", 31, 9, 31, 0, ("find", "maze", "garden"),
          "A hedge maze planted for a wedding and never cut since. Feet have worn the true way to the middle, where an elder tree stands over a shrine with two saplings waiting to be given away. The dead ends have grown bramble. The hedge has had opinions about a few of its own walls.")
    n = 15; op = maze(s.rng, n)
    for a in range(13, 18):
        for b in range(13, 18): op.add((a, b))
    op.add((15, 30)); op.add((15, 12)); op.add((15, 18)) if False else None
    for z in range(31):
        for x in range(31):
            if (x, z) in op: continue
            post = x % 2 == 0 and z % 2 == 0
            s.set(x, 1, z, 'paleleaf_log' if post else 'paleleaf_leaves'); s.set(x, 2, z, 'paleleaf_leaves')
            if (x * 7 + z * 13) % 9 == 0: s.set(x, 3, z, 'paleleaf_leaves')                      # unclipped
    for (x, z) in ((6, 9), (21, 4), (9, 22), (24, 19), (3, 16)):                                  # where the hedge gave up
        if (x, z) not in op and 0 < x < 30 and 0 < z < 30: s.set(x, 1, z, None); s.set(x, 2, z, None); s.set(x, 3, z, None); s.set(x, 1, z, 'paleleaf_log') if x % 2 == 0 and z % 2 == 0 else None
    way = solve(op, (15, 30), (15, 18)) if (15, 18) in op else solve(op, (15, 30), (15, 17))
    for i, (x, z) in enumerate(way):
        if i % 7 != 5: s.set(x, 0, z, 'path')
    deg = lambda p: sum((p[0] + dx, p[1] + dz) in op for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    k = 0
    for p in sorted(op):
        if deg(p) == 1 and p not in way and not (13 <= p[0] <= 17 and 13 <= p[1] <= 17):
            k += 1
            s.set(p[0], 1, p[1], 'bramble' if k % 3 else 'fern')
            if k == 4: s.set(p[0], 1, p[1], 'bench')
            if k == 9: s.set(p[0], 1, p[1], 'cairn')
    s.box(15, 1, 15, 15, 5, 15, 'elder_log'); s.disc(15, 5, 15, 2.6, 'elder_leaves'); s.disc(15, 6, 15, 3.2, 'elder_leaves'); s.disc(15, 7, 15, 2.3, 'elder_leaves'); s.disc(15, 8, 15, 1.2, 'elder_leaves'); s.set(15, 5, 15, 'elder_log'); s.set(15, 6, 15, 'elder_log')
    s.set(15, 1, 14, 'shrine'); s.set(13, 1, 13, 'elder_sapling'); s.set(17, 1, 13, 'elder_sapling'); s.set(13, 1, 17, 'bench'); s.set(17, 1, 16, 'bluebell'); s.set(14, 1, 17, 'bluebell'); s.set(16, 1, 17, 'daisy')
    s.box(13, 0, 13, 17, 0, 17, 'meadow_turf'); s.set(15, 0, 16, 'path'); s.set(15, 0, 17, 'path')
    s.set(14, 1, 30, 'boundary_stone') if False else None
    return s

@reg(["highcrag", "dry_steppe", "snowfell"], 1700, 80)
def great_door():
    s = S("great_door", "The Great Door", 17, 21, 8, 0, ("find", "ruin"),
          "A door for something twenty blocks tall, in a frame with no wall either side, hinged in harrow ore and shut. Set into the foot of it is a door for people. It opens on a porter's cupboard: a stool, a lamp, a bed, and a view of the back of the Great Door.")
    s.box(0, 0, 0, 16, 0, 4, 'stonework')
    s.box(0, 1, 0, 2, 18, 3, 'stonework'); s.box(14, 1, 0, 16, 18, 3, 'stonework'); s.box(0, 17, 0, 16, 19, 3, 'stonework'); s.box(1, 20, 1, 15, 20, 2, 'stonework')
    for x in (0, 16): s.set(x, 20, 1, None)
    s.box(3, 1, 1, 13, 16, 2, 'plank')                                                     # the leaves
    for y in range(1, 17): s.set(8, y, 2, 'pine_log');
    for y in (3, 9, 15):                                                                   # hinges and straps
        for x in (3, 4, 5, 11, 12, 13): s.set(x, y, 2, 'harrow_ore')
    s.set(7, 8, 2, 'russet_ore'); s.set(9, 8, 2, 'russet_ore'); s.set(7, 7, 3, 'russet_ore'); s.set(9, 7, 3, 'russet_ore'); s.ok.update([(7, 7, 3), (9, 7, 3)])                     # ring handles
    s.set(11, 1, 2, 'door'); s.set(11, 2, 2, 'door'); s.set(11, 1, 1, 'air'); s.set(11, 2, 1, 'air')                                      # the wicket
    s.box(9, 0, 0, 13, 0, 0, 'stonework'); s.box(9, 1, -0, 13, 3, 0, 'stonework'); s.box(10, 1, 0, 12, 2, 0, 'air'); s.box(10, 1, 1, 12, 2, 1, 'air'); s.box(9, 3, 1, 13, 3, 1, 'plank')
    s.set(10, 1, 0, 'bedroll'); s.set(12, 1, 1, 'bench'); s.set(12, 2, 0, 'lantern'); s.set(9, 2, 0, 'clearpane') if False else None; s.set(11, 2, 0, 'clearpane') ; s.box(9, 1, 1, 9, 2, 1, 'plank'); s.box(13, 1, 1, 13, 2, 1, 'plank')
    for i in range(4): s.box(4 - 0, 0, 4 + i, 12, 0, 4 + i, 'stonework') if i < 2 else s.box(6, 0, 4 + i, 10, 0, 4 + i, 'path')
    s.set(2, 1, 5, 'rubble'); s.set(15, 1, 4, 'boundary_stone'); s.set(1, 1, 4, 'boundary_stone')
    return s

def little_tree(s, x, y, z, h=3, log='paleleaf_log', leaf='paleleaf_leaves', r=2.3):
    s.box(x, y, z, x, y + h, z, log); s.disc(x, y + h - 1, z, r - 0.6, leaf); s.disc(x, y + h, z, r, leaf); s.disc(x, y + h + 1, z, r - 0.9, leaf); s.set(x, y + h - 1, z, log); s.set(x, y + h, z, log)

@reg(["paleleaf_wood", "home_valley", "fen"], 1100, 75)
def walled_orchard():
    s = S("walled_orchard", "Walled orchard", 21, 9, 19, 0, ("find", "garden"),
          "Four old trees in a walled square, a bench facing the best of them, berry rows gone to thicket. A root has put its shoulder through the north wall. The wild hive in the south-east tree is why nobody has picked here in years.")
    s.walls(1, 0, 1, 19, 2, 17, 'stonework'); s.walls(1, 3, 1, 19, 3, 17, 'slab'); s.ok.update((x, 3, z) for x in range(21) for z in range(19))
    s.swap('slab', None, 0.3); s.box(9, 1, 17, 11, 2, 17, 'air'); s.box(9, 3, 17, 11, 3, 17, 'stonework'); s.set(10, 4, 17, 'slab'); s.set(8, 3, 17, 'stonework'); s.set(12, 3, 17, 'stonework')
    s.box(12, 1, 1, 15, 3, 1, None); s.set(12, 1, 1, 'rubble'); s.set(15, 1, 1, 'stonework'); s.set(13, 1, 0, 'rubble'); s.set(14, 1, 2, 'rubble'); s.set(13, 1, 1, 'paleleaf_log'); s.set(14, 1, 1, 'paleleaf_log')
    for (x, z) in ((5, 5), (15, 5), (5, 12), (15, 12)): little_tree(s, x, 1, z, 3 + (x + z) % 2)
    s.set(13, 1, 3, 'paleleaf_log'); s.set(14, 1, 4, 'paleleaf_log')                                    # the root
    s.set(16, 3, 13, 'hive'); s.ok.add((16, 3, 13)); s.set(4, 3, 6, 'hive') if False else None
    for z in (8, 9):
        for x in range(3, 18):
            if x in (9, 10, 11): continue
            s.set(x, 1, z, 'duskberry_bush_ripe' if (x * 3 + z) % 4 else 'bramble')
    for z in range(2, 17): s.set(10, 0, z, 'path')
    s.set(10, 0, 8, 'stonework'); s.set(10, 1, 8, 'slab'); s.set(10, 0, 9, 'water'); s.ok_loose.add((10, 0, 9)); s.set(9, 0, 9, 'stonework'); s.set(11, 0, 9, 'stonework'); s.set(10, 0, 10, 'stonework')     # a dipping basin
    s.set(8, 1, 5, 'bench'); s.set(3, 1, 15, 'crate'); s.set(3, 1, 14, 'crate'); s.set(17, 1, 15, 'elder_sapling'); s.set(17, 1, 3, 'poppy'); s.set(3, 1, 3, 'daisy'); s.set(7, 1, 13, 'bluebell'); s.set(12, 1, 14, 'tall_grass'); s.set(6, 1, 15, 'fern')
    s.set(11, 1, 5, 'ladder') if False else None
    s.set(6, 1, 12, 'fence'); s.set(6, 2, 12, 'fence'); s.ok.add((6, 2, 12))                              # a picking pole left against the tree
    return s

@reg(["shore"], 1100, 80)
def lighthouse():
    s = S("lighthouse", "The Unlit", 11, 25, 11, 0, ("find", "tower"),
          "A sea-light in red and white bands. The lamp is two blocks of lumen that need no tending, so the keeper's whole job was to draw the shutters at dusk. The shutters are drawn. The log on the bench ends mid-word.")
    cx = cz = 5
    for y in range(0, 18):
        r = 4.6 - y * 0.09
        s.disc(cx, y, cz, r, 'chalk' if (y // 3) % 2 == 0 else 'brick')
        if y: s.disc(cx, y, cz, r - 1.05, 'air')
        if y in (6, 12): s.disc(cx, y, cz, r - 1.05, 'plank')
    s.disc(cx, 0, cz, 4.6, 'stonework'); s.disc(cx, 18, cz, 4.4, 'stonework'); s.circ(cx, 19, cz, 4.4, 'fence')
    for z in range(11):                                            # lamp room: glazed all round, shutters drawn on all but two panes
        for x in range(11):
            d = (x - cx) ** 2 + (z - cz) ** 2
            if 4 < d <= 9: s.box(x, 19, z, x, 21, z, 'clearpane' if (x, z) in ((cx + 3, cz), (cx - 2, cz - 2)) else 'plank')
    s.set(cx, 19, cz + 3, 'door'); s.set(cx, 20, cz + 3, 'door')
    s.box(cx, 19, cz, cx, 20, cz, 'lumen')
    s.disc(cx, 22, cz, 3.7, 'slab'); s.disc(cx, 22, cz, 2.9, 'plank'); s.disc(cx, 23, cz, 2.2, 'slab'); s.set(cx, 24, cz, 'fence')
    s.ok.update((x, y, z) for x in range(11) for z in range(11) for y in (22, 23))
    for y in range(1, 19): s.set(cx, y, cz - 3 if y <= 6 else cz - 2, 'ladder')
    s.set(cx, 1, cz + 4, 'door'); s.set(cx, 2, cz + 4, 'door'); s.set(cx - 4, 3, cz, 'clearpane'); s.set(cx + 3, 9, cz, 'clearpane'); s.set(cx, 15, cz + 3, 'clearpane'); s.set(cx - 3, 14, cz, 'clearpane')
    s.set(cx - 2, 1, cz + 1, 'hearth'); s.set(cx + 2, 1, cz + 1, 'crate'); s.set(cx + 2, 1, cz - 1, 'crate'); s.set(cx + 2, 2, cz - 1, 'crate'); s.set(cx - 2, 7, cz + 1, 'bedroll'); s.set(cx + 2, 7, cz, 'bench'); s.set(cx + 1, 7, cz + 2, 'crate'); s.set(cx + 1, 11, cz + 1, 'lantern')
    s.set(cx - 1, 13, cz + 2, 'wool'); s.set(cx + 1, 13, cz + 2, 'crate'); s.set(cx + 2, 13, cz, 'bench'); s.set(cx + 1, 17, cz + 1, 'lantern'); s.set(cx + 1, 5, cz + 1, 'lantern')
    return s

@reg(["dry_steppe", "saltflat"], 1400, 80)
def clay_legion_pit():
    s = S("clay_legion_pit", "The Brick Legion", 23, 8, 15, 4, ("find", "ruin", "dig"),
          "A pit, half dug out, full of brick soldiers standing in ranks. The digger worked from the west and stopped at the fifth rank, where one figure is not brick at all. The tools are laid down very carefully, as you would if you were backing away.")
    g = 4
    s.box(1, 0, 1, 21, 0, 13, 'clay'); s.box(1, 1, 1, 21, g, 13, 'air'); s.walls(0, 0, 0, 22, g, 14, 'clay')
    for x in range(13, 22):                                        # the undug east end
        h = min(4, (x - 12))
        s.box(x, 1, 1, x, h, 13, 'clay')
    for r, x in enumerate(range(3, 21, 2)):
        for z in range(2, 13, 2):
            if (r * 5 + z) % 11 == 3: s.set(x, 1, z, 'rubble'); continue                                 # fallen
            s.set(x, 1, z, 'brick'); s.set(x, 2, z, 'brick');
            if s.get(x, 3, z) == 'air' and (r + z) % 3 == 0: s.set(x, 3, z, 'slab')                       # some have hats
    s.set(11, 1, 8, 'harrow_ore'); s.set(11, 2, 8, 'harrow_ore'); s.set(11, 3, 8, 'lumen')                   # the general
    s.set(13, 2, 8, 'clay'); s.set(13, 3, 8, 'air'); s.set(12, 1, 7, 'air')
    for i in range(4): s.set(1, 1 + i, 7 - i, 'stairs'); s.box(1, 1, 7 - i, 1, i, 7 - i, 'clay') if i else None; s.box(1, 1 + i + 1, 7 - i, 1, g, 7 - i, 'air')
    s.set(2, 1, 12, 'bench'); s.set(2, 1, 11, 'crate'); s.set(9, 1, 7, 'chert'); s.set(10, 1, 9, 'chert'); s.set(9, 1, 9, 'torch')
    s.box(0, g + 1, 0, 22, g + 3, 14, None)
    for (x, z, h) in ((3, 0, 2), (4, 0, 3), (5, 0, 2), (6, 0, 1), (4, 1, 1), (2, 0, 1)): s.box(x, g + 1, z, x, g + h, z, 'clay')         # spoil heap
    s.set(8, g + 1, 0, 'fence'); s.set(8, g + 2, 0, 'fence'); s.set(12, g + 1, 0, 'fence'); s.set(12, g + 2, 0, 'fence'); s.box(8, g + 3, 0, 12, g + 3, 0, 'wool'); s.ok.update((x, g + 3, 0) for x in range(8, 13)); s.set(10, g + 1, 0, 'bedroll')
    return s

@reg(["dry_steppe", "paleleaf_wood", "home_valley"], 1200, 70)
def scarecrow_parliament():
    s = S("scarecrow_parliament", "The Parliament", 13, 4, 13, 0, ("find", "field"),
          "Nine scarecrows in a ring around a patch of ripe grain, all facing inward, and one empty stool. No bird or beast will come near. Nobody remembers planting the grain, and nobody has been brave enough to reap it.")
    cx = cz = 6
    for i in range(9):
        a = i * 2 * math.pi / 9 + 0.35
        x = round(cx + 5 * math.cos(a)); z = round(cz + 5 * math.sin(a))
        s.set(x, 1, z, 'scarecrow'); s.set(x, 0, z, 'loam')
    s.disc(cx, 0, cz, 2.6, 'tilled_soil'); s.disc(cx, 1, cz, 2.6, 'hullgrain_ripe'); s.set(cx, 0, cz, 'stonework'); s.set(cx, 1, cz, 'boundary_stone')
    s.set(cx, 1, cz + 4, 'slab'); s.set(cx - 1, 1, cz + 2, None); s.set(cx + 2, 1, cz - 1, 'poppy')
    return s

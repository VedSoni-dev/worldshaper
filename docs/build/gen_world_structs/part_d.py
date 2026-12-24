"""Places with a way down, part D: entered from the surface (the layout carries its own shaft or stair)."""
import math
from lib import S, LEG
from part_a import tower

FILE = 'dungeons'
WORLD = []
def reg(biomes, spacing, chance, y_min=0, y_max=0, underground=False):
    def deco(fn):
        WORLD.append((fn, dict(biomes=biomes, spacing=spacing, chance=chance, y_min=y_min, y_max=y_max, underground=underground))); return fn
    return deco

def rooms(s, y, rows, h=3, wall='stonework', floor=None, ceil=None, leg=None, x0=0, z0=0):
    """A storey from one plan. '#' = wall from floor to ceiling, '_' = open floor, any other plan character = that block standing on open floor.
    Floor on layer y, h layers of room, ceiling on layer y + h + 1."""
    if isinstance(rows, str): rows = rows.split('\n')
    rows = [r for r in rows if r != '']
    for dz, row in enumerate(rows):
        for dx, ch in enumerate(row):
            if ch in ' .': continue
            x, z = x0 + dx, z0 + dz
            if ch == '#': s.box(x, y, z, x, y + h + 1, z, wall); continue
            s.set(x, y, z, floor or wall); s.set(x, y + h + 1, z, ceil or wall); s.box(x, y + 1, z, x, y + h, z, 'air')
            if ch != '_':
                b = (leg or {}).get(ch) or LEG.get(ch)
                if b is None: raise SystemExit("%s: unknown plan char %r" % (s.key, ch))
                if b in ('lantern', 'bell', 'hive'): s.set(x, y + h, z, b)
                else: s.set(x, y + 1, z, b)

def mound(s, cx, y, cz, r, squash=0.6, top='meadow_turf', fill='loam'):
    s.dome(cx, y, cz, r, top, squash=squash, fill=fill, t=1.2)

@reg(["dry_steppe", "paleleaf_wood", "highcrag", "home_valley"], 1500, 80)
def kings_barrow():
    s = S("kings_barrow", "Barrow of the Careful King", 21, 15, 25, 8, ("find", "tomb", "dungeon"),
          "A turf barrow over a king who planned ahead. An open stair goes down; old shoring holds back a chimney of gravel in the passage. The crown-stone glows in a niche behind the bier, framed in glasstone, and the glasstone is there for a reason: the niche is the stopper of a pocket of emberflow. What he was actually buried with is under the lid.")
    g = 8
    rooms(s, 0, """
.....................
......#########......
......#########......
......#########......
......#_______#......
......#_i___i_#......
......#__sss__#......
......#__sss__#......
......#_______#......
......#c_____l#......
......###_#####......
..#######_#######....
..#l_c__________#....
..#######_#######....
........#_#..........
........#_#..........
""")
    s.set(12, 1, 4, 'strongbox'); s.set(4, 3, 12, 'bell'); s.set(14, 1, 12, 'wool'); s.set(15, 1, 12, 'wool'); s.set(15, 2, 12, 'wool'); s.set(13, 1, 9, 'wool')
    s.box(9, 0, 6, 11, 0, 7, 'stonework'); s.box(9, 1, 6, 11, 1, 7, 'stonework'); s.box(9, 2, 6, 11, 2, 7, 'slab')                 # the bier
    s.set(10, 1, 6, 'harrow_ore'); s.set(10, 1, 7, 'harrow_ore'); s.set(9, 1, 6, 'wen_ore'); s.set(11, 1, 7, 'russet_ore')        # under the lid
    s.set(10, 2, 3, 'lumen'); s.set(10, 2, 2, 'emberflow'); s.set(10, 3, 2, 'emberflow')
    for (x, y) in ((9, 2), (11, 2), (10, 1), (10, 3), (9, 3), (11, 3)): s.set(x, y, 3, 'glasstone')
    s.set(10, 1, 4, 'glasstone'); s.set(9, 0, 4, 'ash'); s.set(11, 0, 4, 'glasstone')
    for y in (1, 2, 3): s.set(9, y, 14, 'plank')                                                                               # shoring, and what it holds
    s.box(8, 4, 13, 10, 8, 15, 'stonework'); s.box(9, 4, 14, 9, 7, 14, 'gravel'); s.set(9, 3, 13, 'pine_log'); s.set(9, 3, 15, 'pine_log')
    for i in range(8):                                                                                                         # the stair, open to the sky
        z = 16 + i; y = 1 + i
        s.box(8, 0, z, 10, y, z, 'stonework'); s.set(9, y, z, 'stairs'); s.box(9, y + 1, z, 9, max(y + 3, g), z, 'air')
        s.box(8, y + 1, z, 8, g, z, 'stonework'); s.box(10, y + 1, z, 10, g, z, 'stonework')
        if y + 3 < g: s.set(9, y + 4, z, 'stonework') if i < 2 else None
    s.box(8, 0, 16, 10, 0, 16, 'stonework'); s.set(9, 4, 16, 'stonework'); s.set(9, 5, 17, 'stonework'); s.box(9, 5, 16, 9, 8, 16, 'stonework'); s.box(9, 6, 17, 9, 8, 17, 'stonework')
    mound(s, 10, g + 1, 8, 8.4, 0.62)
    for z in range(16, 19):
        for y in range(g + 1, g + 6):
            for x in range(8, 11):
                if s.get(x, y, z) in ('meadow_turf', 'loam') and x == 9 and z > 16: s.set(x, y, z, None)
    for x in (8, 10): s.box(x, g + 1, 18, x, g + 3, 18, 'standing_stone')
    s.box(8, g + 4, 18, 10, g + 4, 18, 'standing_stone'); s.box(9, g + 1, 18, 9, g + 3, 18, 'air')
    s.box(9, 5, 18, 9, g + 3, 18, 'air'); s.set(9, 3, 18, 'stairs'); s.box(9, 4, 18, 9, g, 18, 'air')
    for (x, z, b) in ((6, 21, 'boundary_stone'), (12, 21, 'boundary_stone'), (10, 3, 'bluebell'), (13, 6, 'tall_grass'), (6, 9, 'daisy')):
        t = max([y for y in range(15) if s.get(x, y, z) in ('meadow_turf',)] or [g])
        s.set(x, t + 1, z, b)
    return s

@reg(["paleleaf_wood", "home_valley", "fen", "pinehold"], 900, 70)
def twins_barrow():
    s = S("twins_barrow", "The Two Beds", 11, 8, 13, 3, ("find", "tomb", "sacred"),
          "A small barrow with a short passage and two stone beds side by side, one lamp between them. Offerings of chert on each, the same number. Bluebells have been planted on top in two rows, and replanted, by someone who still comes.")
    g = 3
    rooms(s, 0, """
...........
..#######..
..#_____#..
..#s_L_s#..
..#s___s#..
..#_____#..
..###_###..
....#_#....
....#_#....
""", h=2)
    s.set(3, 2, 3, 'chert'); s.set(3, 2, 4, 'chert'); s.set(7, 2, 3, 'chert'); s.set(7, 2, 4, 'chert'); s.set(5, 1, 2, 'shrine'); s.set(5, 1, 5, 'clay_pot')
    for i, z in enumerate((9, 10, 11)):
        s.box(4, 0, z, 6, i, z, 'stonework'); s.set(5, 1 + i, z, 'stairs'); s.box(5, 2 + i, z, 5, g + 2, z, 'air'); s.box(4, 1 + i, z, 4, g, z, 'stonework'); s.box(6, 1 + i, z, 6, g, z, 'stonework')
    s.set(5, 1, 9, 'stairs'); s.set(5, 0, 9, 'stonework')
    mound(s, 5, g + 1, 4, 4.8, 0.6)
    s.box(5, g + 1, 8, 5, g + 2, 9, 'air'); s.set(4, g + 1, 9, 'standing_stone'); s.set(6, g + 1, 9, 'standing_stone'); s.set(4, g + 2, 9, 'standing_stone'); s.set(6, g + 2, 9, 'standing_stone'); s.box(4, g + 3, 9, 6, g + 3, 9, 'slab')
    s.ok.update((x, g + 3, 9) for x in (4, 5, 6)); s.box(5, 3, 8, 5, g + 2, 8, 'air'); s.set(5, 3, 7, 'stonework')
    for x in (4, 6):
        for z in (2, 3, 4, 5):
            t = max([y for y in range(8) if s.get(x, y, z) == 'meadow_turf'] or [-1])
            if t >= 0 and t + 1 < 8: s.set(x, t + 1, z, 'bluebell')
    return s

@reg(["paleleaf_wood", "home_valley"], 1200, 75)
def honey_barrow():
    s = S("honey_barrow", "The Hive Queen's barrow", 13, 10, 15, 4, ("find", "tomb", "dungeon"),
          "A round chamber under a flowered mound, the roof hung with hives the way other tombs are hung with lamps. She lies on wool with a lumen at her head. The bees come and go by a hole in the crown. Take what you like; do it gently.")
    g = 4; cx, cz = 6, 6
    s.disc(cx, 0, cz, 5.2, 'stonework', g); s.disc(cx, 1, cz, 4.2, 'air', g - 1); s.disc(cx, g, cz, 4.2, 'stonework')
    s.dome(cx, g + 1, cz, 5.2, 'meadow_turf', squash=0.7, fill='loam', t=1.2)
    s.disc(cx, g, cz, 2.6, 'air'); s.disc(cx, g + 1, cz, 2.6, 'air'); s.disc(cx, g + 2, cz, 1.6, 'air'); s.disc(cx, g + 2, cz, 2.6, 'pine_log'); s.disc(cx, g + 2, cz, 0.8, 'air'); s.disc(cx, g + 3, cz, 0.8, 'air'); s.set(cx, g + 4, cz, None)
    for (x, z) in ((5, 5), (7, 5), (5, 7), (7, 7), (6, 4), (4, 6), (8, 6)): s.set(x, g + 1, z, 'hive')
    s.set(4, g - 1, 4, 'hive'); s.set(8, g - 1, 8, 'hive'); s.set(8, g - 1, 4, 'hive')
    s.box(5, 1, 5, 7, 1, 7, 'wool'); s.set(6, 2, 5, 'lumen'); s.set(6, 2, 6, 'wool'); s.set(6, 2, 7, 'wool'); s.set(5, 2, 6, 'bluebell'); s.set(7, 2, 6, 'poppy')
    s.set(3, 1, 6, 'crate'); s.set(9, 1, 6, 'loom'); s.set(6, 1, 3, 'shrine'); s.set(3, 1, 4, 'wool'); s.set(9, 1, 8, 'wool')
    for i, z in enumerate((11, 12, 13)):                                 # stair in from the south, behind a stone door left ajar
        s.box(5, 0, z, 7, 1 + i, z, 'stonework'); s.set(6, 1 + i + 0, z, 'stairs'); s.box(6, 2 + i, z, 6, g + 2, z, 'air'); s.box(5, 2 + i, z, 5, g, z, 'stonework'); s.box(7, 2 + i, z, 7, g, z, 'stonework')
    s.set(6, 1, 10, 'air'); s.set(6, 2, 10, 'air'); s.set(6, 1, 11, 'air'); s.set(6, 0, 11, 'stonework'); s.set(6, 1, 11, 'stairs'); s.set(6, 2, 12, 'stairs'); s.set(6, 3, 13, 'stairs'); s.set(6, 1, 12, 'stonework'); s.set(6, 2, 13, 'stonework')
    s.box(6, 2, 11, 6, 3, 11, 'air'); s.box(6, 3, 12, 6, 5, 12, 'air'); s.box(6, 4, 13, 6, 6, 13, 'air'); s.set(6, 4, 11, 'stonework'); s.set(6, 4, 10, 'stonework'); s.set(6, 3, 10, 'stonework')
    s.set(5, g + 1, 13, 'standing_stone'); s.set(7, g + 1, 13, 'standing_stone'); s.set(5, g + 1, 12, None); s.set(7, g + 1, 12, None); s.box(6, g + 1, 11, 6, g + 2, 12, 'air')
    k = 0
    for z in range(15):
        for x in range(13):
            t = max([y for y in range(10) if s.get(x, y, z) == 'meadow_turf'] or [-1])
            if t >= 0 and t + 1 < 10 and s.get(x, t + 1, z) is None and (x * 3 + z * 5) % 4 == 0: k += 1; s.set(x, t + 1, z, ('daisy', 'poppy', 'bluebell')[k % 3])
    return s

@reg(["snowfell"], 1300, 80)
def frost_tomb():
    s = S("frost_tomb", "The Glass Sleeper", 13, 16, 32, 11, ("find", "tomb", "dungeon"),
          "A tomb cut in ice. The way down is a chute you do not so much walk as attend. The hall floor is polished ice with two pits let into it, each with a ladder, because the builders were strict but fair. At the end, on honest stone, a block of clear ice with a keening shard asleep inside it.")
    g = 11; f = 3
    rooms(s, f, """
.............
.###########.
.#_________#.
.#_________#.
.#_________#.
.#_________#.
.###_____###.
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...#_____#...
...###_###...
""", h=4, wall='ice', floor='ice', ceil='ice')
    s.box(2, f, 2, 10, f, 5, 'stonework'); s.box(4, f + 1, 2, 8, f + 1, 3, 'stonework')                          # the dais: honest stone
    s.set(6, f + 2, 2, 'keening_shard'); s.set(6, f + 3, 2, 'ice'); s.set(5, f + 2, 2, 'ice'); s.set(7, f + 2, 2, 'ice'); s.set(6, f + 2, 3, 'ice')
    s.set(8, f + 2, 3, 'strongbox')
    for x in (3, 9): s.box(x, f + 1, 4, x, f + 3, 4, 'standing_stone')
    s.set(1, f + 2, 3, 'lumen'); s.set(11, f + 2, 3, 'lumen'); s.set(6, f + 3, 1, 'lumen')
    for z in (9, 14): s.set(3, f + 3, z, 'lumen'); s.set(9, f + 3, z, 'lumen')                                   # lights behind the wall ice
    for (x0, z0, lx) in ((4, 9, 4), (7, 13, 8)):                                                               # the pits: three deep, with a way out
        s.box(x0 - 1, 0, z0 - 1, x0 + 2, f, z0 + 2, 'ice'); s.box(x0, 1, z0, x0 + 1, f, z0 + 1, 'air'); s.set(x0, 0, z0, 'snow'); s.set(x0 + 1, 0, z0 + 1, 'snow')
        for y in range(1, f + 1): s.set(lx, y, z0, 'ladder')
    s.set(6, f + 1, 16, 'chert'); s.set(4, f + 1, 15, 'chert')
    for z in range(18, 31):                                                                                    # the chute
        y = f + min(g - f, ((z - 17) * (g - f) + 11) // 12)
        s.box(5, y - 1, z, 7, min(15, y + 4), z, 'ice'); s.box(6, y + 1, z, 6, min(15, y + 3), z, 'air'); s.set(6, y, z, 'ice')
        if y + 3 > g: s.box(5, g + 1, z, 7, 15, z, None); s.box(6, y + 1, z, 6, g + 3, z, 'air')
    s.box(6, f + 1, 17, 6, f + 3, 17, 'air'); s.set(6, f + 4, 17, 'air') if False else None
    for x in (5, 7): s.box(x, g + 1, 30, x, g + 3, 30, 'ice')
    s.box(5, g + 4, 30, 7, g + 4, 30, 'snow'); s.set(6, g + 1, 30, 'air'); s.set(6, g + 2, 30, 'air'); s.set(6, g + 3, 30, 'air'); s.set(4, g + 1, 31, 'standing_stone'); s.set(8, g + 1, 31, 'snow'); s.set(8, g + 2, 31, 'snow')
    return s

@reg(["paleleaf_wood", "dry_steppe", "home_valley", "pinehold"], 2000, 85)
def buried_clock():
    s = S("buried_clock", "The Clock the Hill Ate", 13, 37, 15, 31, ("find", "dungeon", "tower"),
          "Only the bell cupola shows above the turf. Below it is a whole clock tower, buried to the neck. Someone dug a trench down the south face to read the time: it stopped at seven minutes to something. The works are russet, the bob is harrow, the numerals are lumen, and the winder's bed is at the bottom, beside a note of what he was owed.")
    g = 31
    s.box(2, 0, 2, 10, g, 10, 'stonework'); s.box(3, 1, 3, 9, g - 1, 9, 'air')
    for y in (11, 19, 26): s.box(3, y, 3, 9, y, 9, 'plank')
    s.box(3, g, 3, 9, g, 9, 'stonework')
    for y in range(1, g + 1): s.set(3, y, 3, 'ladder')                                # one ladder, top to bottom, on the west wall
    for y in (11, 19, 26, g): s.set(3, y, 3, 'ladder')
    # cupola
    for (x, z) in ((3, 3), (9, 3), (3, 9), (9, 9)): s.box(x, g + 1, z, x, g + 3, z, 'stonework')
    s.box(2, g + 4, 2, 10, g + 4, 10, 'slab'); s.box(4, g + 5, 4, 8, g + 5, 8, 'slab'); s.box(3, g + 4, 3, 9, g + 4, 9, 'stonework'); s.set(6, g + 3, 6, 'bell'); s.box(4, g + 4, 4, 8, g + 4, 8, 'plank'); s.set(6, g + 4, 6, 'pine_log')
    s.ok.update((x, y, z) for x in range(13) for z in range(15) for y in (g + 4, g + 5))
    s.set(3, g + 1, 3, 'ladder'); s.box(3, g + 1, 3, 3, g + 3, 3, 'stonework'); s.set(4, g, 3, 'air'); s.set(4, g, 4, 'air') if False else None
    for y in range(1, g + 1): s.set(4, y, 3, 'ladder'); s.set(3, y, 3, 'stonework')
    s.box(4, 11, 3, 4, 11, 3, 'ladder'); s.set(4, 19, 3, 'ladder'); s.set(4, 26, 3, 'ladder'); s.set(4, g, 3, 'ladder')
    # clock room (y 20..25): face on the south wall, seen from the trench outside
    fy, fx = 23, 6
    for i in range(12):
        a = i * math.pi / 6
        s.set(round(fx + 3.4 * math.sin(a)), round(fy + 3.4 * math.cos(a) * 0.9), 10, 'lumen')
    for (x, y) in ((fx, fy), (fx - 1, fy + 1), (fx - 2, fy + 2), (fx + 1, fy + 1)): s.set(x, y, 10, 'pine_log')            # hands: seven minutes to
    s.set(fx, fy, 10, 'russet_ore')
    for y in range(18, g + 1):                                                         # the trench, with the digger's ladder
        s.box(3, y, 11, 9, y, 12, 'air')
    s.box(2, 17, 11, 10, 17, 13, 'loam'); s.box(2, 18, 13, 10, g, 13, 'loam'); s.box(2, 18, 11, 2, g, 12, 'loam'); s.box(10, 18, 11, 10, g, 12, 'loam')
    for y in range(18, g + 1): s.set(9, y, 12, 'ladder')
    s.set(4, 18, 12, 'crate'); s.set(5, 18, 12, 'torch'); s.set(3, 18, 11, 'loam'); s.set(3, 19, 11, 'loam') if False else None
    s.box(2, g + 1, 13, 4, g + 1, 14, 'loam'); s.set(3, g + 2, 13, 'loam'); s.set(8, g + 1, 14, 'loam'); s.set(10, g + 1, 13, 'rubble')    # spoil
    # works (y 12..18): two vertical wheels on one arbor through to the face
    for z, r, b in ((8, 2.3, 'russet_ore'), (6, 1.5, 'brick')):
        for yy in range(12, 19):
            for x in range(3, 10):
                d = math.hypot(x - 6, yy - 15)
                if r - 1.0 < d <= r: s.set(x, yy, z, b)
        for d in (-1, 1): s.set(6 + d, 15, z, 'pine_log') if r > 2 else None
    s.box(6, 15, 5, 6, 15, 9, 'pine_log'); s.set(6, 15, 9, 'pine_log'); s.box(6, 16, 9, 6, 22, 9, 'pine_log'); s.set(6, 23, 9, 'russet_ore'); s.set(8, 12, 4, 'bench'); s.set(8, 12, 5, 'crate'); s.set(5, 18, 5, 'lantern')
    s.set(6, 19, 9, 'pine_log'); s.set(6, 19, 6, 'air'); s.set(6, 11, 6, 'air'); s.set(6, 11, 5, 'air')
    # pendulum (y 2..14) stopped off centre, and the weights
    for i in range(10): s.set(6 + (1 if i > 3 else 0) + (1 if i > 7 else 0), 14 - i, 6, 'fence'); s.ok.add((6 + (1 if i > 3 else 0) + (1 if i > 7 else 0), 14 - i, 6))
    s.box(7, 3, 5, 9, 4, 7, 'harrow_ore'); s.set(8, 5, 6, 'harrow_ore'); s.set(8, 2, 6, 'harrow_ore'); s.ok.update((x, y, z) for x in range(7, 10) for y in range(2, 6) for z in range(5, 8))
    for (x, z, n) in ((4, 8, 6), (5, 8, 3)):
        for k in range(n): s.set(x, 10 - k, z, 'fence'); s.ok.add((x, 10 - k, z))
        s.set(x, 10 - n, z, 'stonework'); s.ok.add((x, 10 - n, z))
    s.set(8, 1, 3, 'bedroll'); s.set(9, 1, 3, 'crate'); s.set(9, 1, 9, 'bench'); s.set(8, 1, 9, 'chert'); s.set(9, 2, 9, 'chert'); s.set(4, 1, 5, 'crate'); s.set(3, 1, 9, 'mushroom'); s.set(5, 10, 4, 'lantern'); s.set(9, 25, 4, 'lantern'); s.set(8, 20, 4, 'crate'); s.set(9, 20, 5, 'bench')
    return s

@reg(["shore", "fen", "paleleaf_wood"], 1100, 75)
def smuggler_cellar():
    s = S("smuggler_cellar", "The Chimney with a Cellar", 17, 17, 13, 11, ("find", "dungeon", "ruin"),
          "A hearth and half a chimney: all that is left of a cottage whose real business was underneath. Down the hole beside the hearthstone: bales, salt, a stack of saltglass, two beds. The tunnel to the shore fell in, and it fell in on somebody; dig there and the roof will have more to say.")
    g = 11
    rooms(s, 0, """
.................
.###############.
.#l_z__#______r#.
.#l____________#.
.#G_k__#______r#.
.#######b_b#####.
......#_____#....
......#c___n#....
......###_###....
........#H#......
........###......
""")
    s.set(1, 1, 2, 'wool'); s.set(2, 2, 2, 'wool'); s.set(2, 1, 4, 'saltglass'); s.set(2, 2, 4, 'saltglass'); s.set(4, 2, 2, 'salt_crystal'); s.set(5, 1, 2, 'salt_crystal'); s.set(3, 3, 3, 'lantern'); s.set(9, 3, 7, 'lantern')
    # the fall: rubble stacked up a chimney of its own, a cairn under it, and what he was carrying beyond
    s.box(11, 4, 1, 13, 7, 5, 'stonework'); s.box(12, 4, 2, 12, 6, 4, 'rubble'); s.box(12, 1, 2, 12, 3, 4, 'rubble'); s.set(11, 1, 3, 'rubble'); s.set(11, 2, 3, 'rubble'); s.set(10, 1, 3, 'rubble'); s.set(13, 1, 3, 'cairn'); s.set(13, 2, 3, 'air')
    s.set(14, 1, 2, 'wen_ore'); s.set(14, 1, 4, 'wen_ore'); s.set(14, 2, 4, 'wen_ore'); s.set(14, 1, 3, 'crate'); s.set(14, 3, 3, 'air')
    for y in range(1, g + 1): s.box(8, y, 8, 10, y, 10, 'stonework'); s.set(9, y, 9, 'ladder')                       # the shaft
    s.set(9, 1, 8, 'air'); s.set(9, 2, 8, 'air'); s.set(9, 3, 8, 'air'); s.set(9, 4, 9, 'ladder')
    # what shows above
    s.box(5, g, 5, 12, g, 11, 'stonework'); s.swap('stonework', None, 0.3, (5, g, 5, 12, g, 11)); s.set(9, g, 9, 'ladder'); s.set(8, g, 9, 'stonework'); s.set(10, g, 9, 'stonework'); s.set(9, g, 10, 'stonework'); s.set(9, g, 8, 'stonework')
    s.box(7, g, 6, 9, g, 7, 'stonework'); s.box(7, g + 1, 6, 9, g + 4, 6, 'brick'); s.set(8, g + 1, 6, 'hearth'); s.set(8, g + 2, 6, 'air'); s.set(7, g + 4, 6, None); s.set(9, g + 3, 6, None); s.set(9, g + 4, 6, None); s.set(8, g + 5, 6, 'brick'); s.set(8, g + 1, 7, 'slab')
    s.set(11, g + 1, 8, 'rubble'); s.set(6, g + 1, 10, 'brick'); s.set(12, g + 1, 6, 'pine_log'); s.set(12, g + 2, 6, 'pine_log'); s.set(5, g + 1, 5, 'pine_log'); s.set(10, g + 1, 10, 'crate')
    return s

@reg(["paleleaf_wood", "pinehold", "dry_steppe", "fen"], 1400, 80)
def whisper_well():
    s = S("whisper_well", "The Listening Well", 11, 33, 17, 27, ("find", "dungeon", "magic"),
          "A well that hums. The ladder goes all the way down to the water, which no well needs, and at water level a low passage leads to a round room where one keening shard stands on a plinth inside a ring of quicksilt. Someone lived down here a long while, listening: a bed, a lamp, and the note's pitch scratched on the wall over and over, never twice the same.")
    g = 27; cx, cz = 5, 12
    s.disc(cx, 0, cz, 2.6, 'stonework', g + 1); s.disc(cx, 1, cz, 1.5, 'air', g + 1); s.disc(cx, 1, cz, 1.5, 'water', 2)
    for y in range(1, 3):
        for z in range(17):
            for x in range(11):
                if s.g[y][z][x] == 'water': s.ok_loose.add((x, y, z))
    for y in range(3, g + 2): s.set(cx, y, cz + 1, 'ladder')
    s.set(cx - 2, g + 2, cz, 'fence'); s.set(cx + 2, g + 2, cz, 'fence'); s.set(cx - 2, g + 3, cz, 'fence'); s.set(cx + 2, g + 3, cz, 'fence'); s.box(cx - 2, g + 4, cz - 1, cx + 2, g + 4, cz + 1, 'slab'); s.box(cx - 1, g + 5, cz, cx + 1, g + 5, cz, 'slab')
    s.ok.update((x, y, z) for x in range(11) for z in range(17) for y in (g + 4, g + 5)); s.set(cx, g + 3, cz, 'fence'); s.set(cx, g + 2, cz, 'fence'); s.ok.update([(cx, g + 3, cz), (cx, g + 2, cz)])
    # passage north at the water line, one step up, and the round room
    s.box(cx - 1, 2, 7, cx + 1, 6, 10, 'stonework'); s.box(cx, 3, 7, cx, 4, 10, 'air'); s.set(cx, 3, 10, 'air'); s.set(cx, 4, 10, 'air'); s.set(cx, 3, 11, 'stonework'); s.set(cx, 4, 11, 'air'); s.set(cx, 5, 11, 'air')
    s.set(cx, 3, 11, 'slab'); s.ok_loose.update([(cx, 2, 11), (cx - 1, 2, 12), (cx + 1, 2, 12), (cx, 2, 12), (cx, 2, 13)])
    s.disc(cx, 2, 4, 4.4, 'deepstone', 8);
    for y in range(3, 8): s.disc(cx, y, 4, 3.4 if y < 6 else 2.4 if y < 7 else 1.2, 'air')
    s.circ(cx, 2, 4, 2.3, 'quicksilt', t=1.1); s.set(cx, 3, 4, 'stonework'); s.set(cx, 4, 4, 'keening_shard'); s.set(cx, 7, 4, 'lumen') ; s.set(cx, 8, 4, 'deepstone')
    for z in range(17):
        for x in range(11):
            if s.g[2][z][x] == 'quicksilt': s.ok_loose.add((x, 2, z))
    s.box(cx - 1, 1, 1, cx + 1, 1, 7, 'deepstone'); s.disc(cx, 1, 4, 3.4, 'deepstone')
    s.box(cx, 3, 8, cx, 4, 8, 'air')
    s.set(cx - 3, 3, 4, 'bedroll'); s.set(cx + 3, 3, 3, 'crate'); s.set(cx + 3, 3, 5, 'glowcap'); s.set(cx - 2, 3, 6, 'glowcap'); s.set(cx + 2, 3, 2, 'chert'); s.set(cx - 1, 3, 1, 'chert'); s.set(cx + 1, 3, 1, 'chert'); s.set(cx, 3, 7, 'air')
    s.set(cx + 3, g + 1, cz + 2, 'crate'); s.set(cx - 3, g + 1, cz + 3, 'bluebell')
    return s

@reg(["highcrag", "pinehold", "dry_steppe"], 1400, 80)
def oubliette():
    s = S("oubliette", "The Forgetting Hole", 17, 17, 15, 12, ("find", "dungeon", "ruin"),
          "The floor of a keep that is otherwise gone, with a grate in it. Under the grate, a bottle-shaped cell. The prisoner counted days on the wall for a while, then started digging instead. His tunnel finds a pocket of lumen and a patch of glowcaps he plainly tended, and then goes on up and out. He left the bed made.")
    g = 12; cx, cz = 5, 6
    s.box(1, g, 2, 9, g, 10, 'stonework'); s.swap('stonework', 'rubble', 0.06, (1, g, 2, 9, g, 10))
    for (x, z, h) in ((1, 2, 3), (2, 2, 2), (3, 2, 1), (1, 3, 2), (1, 4, 1), (9, 2, 2), (9, 3, 1), (8, 2, 1), (1, 10, 1), (9, 10, 2), (8, 10, 1)): s.box(x, g + 1, z, x, g + h, z, 'stonework')
    s.box(cx - 1, g - 3, cz - 1, cx + 1, g, cz + 1, 'stonework'); s.box(cx, g - 3, cz, cx, g - 1, cz, 'air'); s.set(cx, g, cz, 'fence')              # the neck and the grate
    for y in range(g - 3, g): s.set(cx, y, cz, 'ladder')
    for y in range(1, g - 3):                                                              # the bottle
        r = 3.6 if y < 6 else 3.6 - (y - 5) * 0.8
        s.disc(cx, y, cz, r + 1, 'stone'); s.disc(cx, y, cz, max(0.8, r), 'air')
    s.disc(cx, 0, cz, 4.6, 'stone'); s.disc(cx, g - 4, cz, 2.0, 'stone'); s.set(cx, g - 4, cz, 'air')
    s.set(cx, 1, cz, 'thatch'); s.set(cx + 1, 1, cz, 'thatch'); s.set(cx, 1, cz + 1, 'thatch'); s.set(cx, 2, cz, 'thatch')               # something soft to land on
    s.set(cx - 3, 1, cz, 'wool'); s.set(cx - 2, 1, cz - 2, 'cairn'); s.set(cx + 2, 1, cz + 2, 'chert'); s.set(cx + 1, 1, cz + 3, 'chert'); s.set(cx - 1, 1, cz + 3, 'chert'); s.set(cx, 1, cz - 3, 'chert')
    # his tunnel: east, then up
    for i, x in enumerate(range(cx + 4, 15)):
        y = 1 + i // 3
        s.box(x, y - 1, cz - 1, x, y + 3, cz + 1, 'stone'); s.box(x, y, cz, x, y + 1, cz, 'air')
    s.box(11, 1, 2, 15, 6, 8, 'stone'); s.box(12, 3, 3, 14, 5, 7, 'air'); s.box(12, 2, 3, 14, 2, 7, 'loam')                           # the pocket
    s.set(15, 4, 4, 'lumen'); s.set(15, 5, 5, 'lumen'); s.set(13, 6, 3, 'lumen'); s.set(12, 3, 3, 'glowcap'); s.set(13, 3, 4, 'glowcap'); s.set(14, 3, 3, 'glowcap'); s.set(12, 3, 5, 'glowcap'); s.set(14, 3, 7, 'bedroll'); s.set(12, 3, 7, 'crate'); s.set(13, 3, 6, 'air')
    s.box(10, 3, cz, 11, 4, cz, 'air'); s.set(10, 1, cz, 'stone'); s.set(9, 3, cz, 'air')
    for y in range(3, g + 1): s.box(13, y, 8, 15, y, 10, 'stone') if y > 5 else None; s.set(14, y, 9, 'air') if y > 5 else None
    s.set(14, 5, 8, 'air') if False else None; s.box(14, 3, 8, 14, 5, 8, 'air'); s.box(13, 2, 8, 15, 5, 10, 'stone'); s.box(14, 3, 8, 14, 5, 9, 'air');
    for y in range(3, g + 1): s.set(14, y, 9, 'ladder')
    s.set(14, g, 9, 'ladder'); s.set(13, g + 1, 9, 'rubble'); s.set(15, g + 1, 10, 'rubble'); s.set(14, g + 1, 10, 'stone')
    return s

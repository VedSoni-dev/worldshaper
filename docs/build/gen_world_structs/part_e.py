"""Places with a way down, part E: sealed in the rock (underground spawns). Each has a stub passage to its edge so a cave or a pick can find it."""
import math
from lib import S, LEG
from part_d import rooms
from part_c import maze, solve

FILE = 'dungeons'
WORLD = []
def reg(spacing, chance, y_min, y_max, biomes=()):
    def deco(fn):
        WORLD.append((fn, dict(biomes=list(biomes), spacing=spacing, chance=chance, y_min=y_min, y_max=y_max, underground=True))); return fn
    return deco
T = ("find", "dungeon", "underground")

@reg(1100, 80, 34, 76)
def counting_vault():
    s = S("counting_vault", "The Excellent Door", 19, 7, 13, 0, T + ("vault",),
          "A counting-house strongroom with a door of solid harrow ore in a wall of ordinary brick. The door has never been forced. The wall beside it has, twice, and the second party left a stool under the hole so the next could reach.")
    rooms(s, 0, """
...................
.###########.......
.#VV___#c_n#.......
.#U____#___########
.#U___*X___________
.#_____#_n_########
.#zz__U#c__#.......
.###_#######.......
...#_#.............
...#_#.............
...#r#.............
...#_#.............
...#_#.............
""", wall='brick', floor='stonework')
    s.set(7, 2, 4, 'harrow_ore'); s.set(7, 3, 4, 'stonework'); s.set(6, 1, 4, 'air'); s.set(5, 1, 3, 'lumen'); s.set(5, 0, 3, 'stonework')
    for (x, z) in ((2, 2), (3, 2), (2, 3)): s.set(x, 2, z, 'wen_ore' if z == 2 else 'russet_ore')
    s.set(2, 3, 2, 'wen_ore'); s.set(2, 2, 4, 'russet_ore'); s.set(6, 2, 6, 'russet_ore'); s.set(2, 2, 6, 'salt_crystal'); s.set(4, 1, 2, 'saltglass'); s.set(4, 3, 4, 'lantern'); s.set(9, 3, 4, 'lantern')
    s.set(4, 1, 7, 'air'); s.set(4, 2, 7, 'air'); s.set(4, 3, 7, 'brick'); s.set(3, 1, 6, 'rubble'); s.set(4, 1, 6, 'slab'); s.set(5, 1, 6, 'rubble') if False else None                     # the hole, and the stool
    s.box(3, 3, 8, 5, 4, 12, 'stone'); s.box(4, 3, 8, 4, 3, 12, 'stone'); s.swap('brick', 'stone', 1.0, (3, 0, 8, 5, 4, 12))                                                             # robbers dig in plain rock
    s.set(4, 2, 10, 'air'); s.set(4, 1, 10, 'rubble'); s.set(4, 1, 12, 'torch'); s.set(3, 2, 2, 'air') if False else None
    s.set(2, 1, 5, 'strongbox'); s.set(8, 2, 6, 'crate'); s.set(10, 1, 2, 'bench'); s.set(9, 1, 5, 'bench'); s.set(13, 1, 4, 'cobweb')
    return s

@reg(1200, 80, 40, 80)
def drowned_hall():
    s = S("drowned_hall", "The Hall under Water", 23, 10, 15, 0, T + ("hall",),
          "A pillared hall flooded to the knees of its columns. Stepping stones run up the middle to a dais where a bell hangs over nothing. Lilies have found their way down here, which should not be possible, and wen ore shows in the wall behind the bell, which is exactly where it likes to be.")
    s.box(0, 0, 0, 20, 9, 14, 'stonework'); s.box(1, 1, 1, 19, 8, 13, 'air'); s.box(1, 1, 1, 19, 2, 13, 'water')
    for x in (4, 8, 12, 16):
        for z in (3, 11): s.box(x, 1, z, x, 8, z, 'stonework'); s.set(x, 7, z, 'brick'); s.set(x, 3, z, 'brick')
    s.box(1, 1, 5, 3, 2, 9, 'stonework'); s.box(1, 3, 6, 1, 3, 8, 'stonework')                       # dais at the west end
    s.box(0, 1, 6, 0, 6, 8, 'stonework'); s.set(0, 4, 7, 'wen_ore'); s.set(0, 5, 7, 'wen_ore'); s.set(0, 4, 6, 'wen_ore'); s.set(0, 3, 8, 'wen_ore'); s.set(1, 3, 7, 'air'); s.box(1, 3, 6, 1, 3, 8, 'air')
    s.set(2, 6, 7, 'bell'); s.box(2, 7, 6, 2, 7, 8, 'stonework'); s.box(2, 3, 6, 2, 6, 6, 'stonework'); s.box(2, 3, 8, 2, 6, 8, 'stonework'); s.set(2, 6, 7, 'bell')
    for i, x in enumerate(range(5, 19, 2)): s.box(x, 1, 7 + (1 if i % 3 == 1 else 0), x, 2, 7 + (1 if i % 3 == 1 else 0), 'stonework')       # stepping stones
    s.set(3, 3, 9, 'strongbox'); s.set(11, 2, 8, 'water'); s.set(11, 1, 8, 'rubble')                                                                                 # one has gone
    s.box(19, 1, 6, 22, 2, 8, 'stonework'); s.box(20, 0, 5, 22, 6, 9, 'stonework'); s.box(19, 3, 6, 22, 5, 8, 'air'); s.box(20, 3, 7, 22, 4, 7, 'air'); s.box(20, 3, 6, 22, 5, 6, 'stonework'); s.box(20, 3, 8, 22, 5, 8, 'stonework'); s.box(20, 5, 7, 22, 5, 7, 'stonework')
    for (x, z) in ((6, 4), (9, 10), (14, 5), (15, 12), (3, 12), (10, 2), (17, 9)): s.set(x, 3, z, 'lily')
    for (x, z) in ((7, 12), (13, 2), (18, 3)): s.set(x, 1, z, 'kelp'); s.set(x, 2, z, 'kelp')
    for (x, y, z) in ((4, 5, 4), (12, 6, 10), (16, 5, 4), (8, 4, 12)): s.set(x, y, z, 'glowcap'); s.ok.add((x, y, z))
    s.set(8, 8, 7, 'lumen') if False else None; s.set(6, 9, 7, 'lumen'); s.set(14, 9, 7, 'lumen'); s.set(6, 8, 7, 'air'); s.set(10, 9, 3, 'lumen'); s.set(10, 9, 11, 'lumen')
    s.ok_loose.update((x, y, z) for x in range(23) for y in (1, 2) for z in range(15)); s.ok.update((x, 3, z) for x in range(23) for z in range(15))
    return s

@reg(1300, 85, 36, 72)
def sunken_library():
    s = S("sunken_library", "The Library with No Hearth", 25, 13, 18, 4, T + ("library",),
          "Two storeys of shelves round a resonator on a dais, and not one fireplace: the librarian read by lumen and slept in wool behind the last stack. The east wing has come down. In the alcove marked for restricted works the floor is a sheet of saltglass over a drop. It will carry anyone who walks. It was meant for people leaving in a hurry.")
    f = 4
    rooms(s, f, """
.........................
.#######################.
.#c_c_c_c_#___#_c_c_c__#.
.#c_c_c_c_#___#_c_c_c_r#.
.#c_c_c_c_#___#_c_c_crr#.
.#________##_##______rr#.
.#_____________________#.
.#n___c___________c__rr#.
.#____c_____R_____c___r#.
.#n___c___________c____#.
.#_____________________#.
.#________#####________#.
.#c_c_c_c_#...#_c_c_c__#.
.#c_c_c_c_#...#_c_c_c_b#.
.#c_c_c_c_#...#______l_#.
.##########...####_#####.
.................#_#.....
.................#_#.....
""", h=7, wall='brick', floor='plank', ceil='brick')
    for z in range(18):                                            # shelves three high: boxes of scrolls between boards
        for x in range(25):
            if s.g[f + 1][z][x] == 'crate' and not (15 <= z):
                s.set(x, f + 1, z, 'bookshelf'); s.set(x, f + 2, z, 'bookshelf'); s.set(x, f + 3, z, 'bookshelf')
                if (x * 3 + z) % 7 == 0: s.set(x, f + 3, z, 'cobweb');
    for x in range(2, 23):                                         # gallery along the north and south walls, with a rail
        for z in (2, 3, 13, 14):
            if s.g[f + 1][z][x] is not None and s.g[f][z][x] == 'plank' and not (10 <= x <= 14) and not (z > 11 and x > 14): s.set(x, f + 4, z, 'plank') if s.g[f + 4][z][x] == 'air' else None
    for x in range(2, 23):
        for z in (4, 12):
            if s.g[f + 3][z][x] in ('bookshelf', 'cobweb') : s.set(x, f + 4, z, 'plank')
            elif s.g[f + 4][z][x] == 'air' and s.g[f + 4][z - (1 if z == 4 else -1)][x] == 'plank': s.set(x, f + 5, z, 'fence') if False else None
    for (x, z) in ((2, 2), (4, 3), (6, 2), (8, 3), (16, 2), (18, 3), (2, 13), (6, 14), (8, 13)): s.set(x, f + 5, z, 'bookshelf')
    for y in range(f + 1, f + 5): s.set(9, y, 6, 'ladder')
    s.box(9, f + 1, 5, 9, f + 4, 5, 'brick'); s.set(9, f + 4, 6, 'ladder'); s.set(9, f + 4, 4, 'plank') ; s.set(8, f + 4, 5, 'plank') if False else None
    for y in range(f + 1, f + 5): s.set(9, y, 11, 'ladder')
    s.set(9, f + 4, 12, 'plank')
    s.set(12, f, 8, 'stonework'); s.set(11, f, 8, 'stonework'); s.set(13, f, 8, 'stonework'); s.set(12, f, 7, 'stonework'); s.set(12, f, 9, 'stonework')
    for (x, z) in ((10, 6), (14, 6), (10, 10), (14, 10)): s.set(x, f + 7, z, 'lantern')
    s.set(2, f + 2, 7, 'torch') if False else None; s.set(2, f + 3, 8, 'lantern') if False else None; s.set(3, f + 7, 8, 'lantern'); s.set(21, f + 7, 13, 'lantern')
    # the restricted alcove (north, x 11..13): saltglass over a four-deep drop, and what it guards
    s.box(10, 0, 1, 14, f, 5, 'brick'); s.box(11, 1, 2, 13, f, 3, 'air'); s.box(11, f, 2, 13, f, 3, 'saltglass'); s.set(12, f, 4, 'plank'); s.box(11, f, 4, 13, f, 4, 'plank')
    s.ok.update((x, f, z) for x in (11, 12, 13) for z in (2, 3))
    s.set(12, f + 1, 2, 'keening_shard'); s.set(11, 1, 2, 'cairn'); s.set(13, 1, 3, 'wool'); s.set(13, 1, 2, 'strongbox'); s.set(12, 1, 3, 'ladder'); s.set(12, 2, 3, 'ladder'); s.set(12, 3, 3, 'ladder'); s.box(12, 1, 4, 12, 3, 4, 'brick')
    s.set(12, f + 1, 5, 'door'); s.set(12, f + 2, 5, 'door'); s.box(11, f + 1, 5, 11, f + 2, 5, 'brick'); s.box(13, f + 1, 5, 13, f + 2, 5, 'brick'); s.box(11, f + 3, 5, 13, f + 7, 5, 'brick')
    # the fallen east wing
    for (x, z, h) in ((22, 3, 3), (22, 4, 4), (21, 4, 2), (22, 5, 5), (21, 5, 3), (22, 7, 3), (21, 7, 1), (22, 8, 2), (20, 4, 1)): s.box(x, f + 1, z, x, f + h, z, 'rubble')
    s.box(21, f + 8, 3, 23, f + 8, 6, 'rubble'); s.ok_loose.update((x, f + 8, z) for x in range(21, 24) for z in range(3, 7)); s.box(21, f + 8, 3, 23, f + 8, 6, 'gravel'); s.box(20, f + 8, 2, 23, f + 8, 7, 'brick'); s.box(21, f + 7, 4, 22, f + 7, 5, 'air')
    return s

@reg(1200, 80, 34, 72)
def robbed_tomb():
    s = S("robbed_tomb", "The Tomb They Missed", 23, 10, 15, 3, T + ("tomb",),
          "A sealed tomb with a robbers' tunnel driven into its side. They made camp, levered the lid off the sarcophagus, and found it empty; one of them tried the inner door and the gravel above it found him. They never looked under the floor, where one paving stone is wood.")
    f = 3
    rooms(s, f, """
.......................
.#########.............
.#_______#.............
.#_i___i_########......
.#__sss__#c__b__#......
.#__sss_____h__________
.#_______#n__b__#......
.#_______########......
.###_#####.............
...#_#.................
...#_#.................
...#r#.................
...###.................
""")
    s.box(17, f, 4, 22, f + 4, 6, 'loam'); s.box(17, f + 1, 5, 22, f + 2, 5, 'air'); s.set(18, f + 3, 5, 'pine_log'); s.set(21, f + 3, 5, 'pine_log'); s.set(18, f + 1, 4, 'pine_log') if False else None      # the robbers' drive: earth and a few props
    s.set(20, f + 1, 5, 'torch'); s.set(16, f + 1, 5, 'air'); s.set(16, f + 2, 5, 'air'); s.set(16, f + 3, 5, 'stonework'); s.set(15, f + 1, 3, 'rubble') if False else None
    s.set(9, f + 1, 5, 'air'); s.set(9, f + 2, 5, 'air'); s.set(9, f + 3, 5, 'stonework'); s.set(10, f + 1, 6, 'rubble'); s.set(8, f + 1, 6, 'rubble')                              # where they broke through
    s.box(4, f + 1, 4, 6, f + 1, 5, 'stonework'); s.box(4, f + 2, 4, 6, f + 2, 4, 'slab'); s.set(5, f + 2, 5, 'air'); s.set(7, f + 1, 6, 'slab'); s.set(7, f + 1, 5, 'slab'); s.set(5, f + 1, 5, 'air'); s.set(5, f + 1, 4, 'air')   # lid half off, nothing inside
    s.set(11, f + 3, 5, 'lantern') if False else None; s.set(14, f + 1, 4, 'crate'); s.set(14, f + 1, 6, 'chert')
    # the inner door and its gravel
    s.set(4, f + 1, 8, 'gravel'); s.set(4, f + 2, 8, 'gravel'); s.set(4, f + 3, 8, 'gravel'); s.box(3, f + 4, 7, 5, f + 6, 9, 'stonework'); s.set(4, f + 4, 8, 'gravel'); s.set(4, f + 5, 8, 'gravel')
    s.set(4, f + 1, 7, 'gravel'); s.set(3, f + 1, 7, 'gravel'); s.set(4, f + 1, 9, 'cairn'); s.set(4, f + 2, 9, 'air'); s.set(4, f + 1, 10, 'wool'); s.set(4, f + 1, 11, 'harrow_ore'); s.set(4, f + 2, 11, 'air')
    # under the floor
    s.box(2, 0, 2, 8, f - 1, 7, 'stonework'); s.box(3, 1, 3, 7, f - 1, 6, 'air'); s.set(7, f, 3, 'slab'); s.ok.add((7, f, 3)); s.set(7, 1, 3, 'ladder'); s.set(7, 2, 3, 'ladder')
    s.set(5, 1, 4, 'keening_shard'); s.set(4, 1, 4, 'harrow_ore'); s.set(6, 1, 4, 'harrow_ore'); s.set(5, 1, 5, 'wool'); s.set(4, 1, 5, 'wool'); s.set(6, 1, 5, 'wool'); s.set(3, 2, 6, 'lantern'); s.set(3, 1, 3, 'crate'); s.set(5, 2, 5, 'lumen')
    return s

@reg(1300, 80, 10, 30)
def ember_crypt():
    s = S("ember_crypt", "Crypt of the First Smiths", 15, 8, 22, 0, T + ("tomb",),
          "Deep, and warm. A channel of emberflow crosses the floor between glasstone kerbs, and the only way over is a saltglass plank the width of one foot. The smiths lie beyond with their anvils. The plank will bear a walker for ever and a jumper never, which is how smiths feel about hurry.")
    rooms(s, 0, """
...............
.#############.
.#X_________X#.
.#___________#.
.#__s_____s__#.
.#__s__*__s__#.
.#___________#.
.#___________#.
.#___________#.
.#ZZZZZZZZZZZ#.
.#MMMMMMMMMMM#.
.#MMMMMMMMMMM#.
.#MMMMMMMMMMM#.
.#ZZZZZZZZZZZ#.
.#___________#.
.#___________#.
.#_F_______n_#.
.#___________#.
.#####___#####.
.....#___#.....
.....#___#.....
.....#___#.....
""", h=4, wall='brick', floor='glasstone', ceil='brick')
    for z in (9, 13): s.box(2, 1, z, 12, 1, z, 'air'); s.box(2, 0, z, 12, 0, z, 'glasstone')
    for z in (10, 11, 12):
        s.box(2, 1, z, 12, 1, z, 'air'); s.box(2, 0, z, 12, 0, z, 'emberflow'); s.box(2, -0, z, 12, 0, z, 'emberflow')
    s.box(1, 0, 9, 13, 0, 13, 'glasstone'); s.box(2, 0, 10, 12, 0, 12, 'emberflow')
    s.ok_loose.update((x, 0, z) for x in range(2, 13) for z in (10, 11, 12))
    s.box(7, 1, 10, 7, 1, 12, 'saltglass'); s.ok.update((7, 1, z) for z in (10, 11, 12)); s.set(7, 1, 9, 'glasstone'); s.set(7, 1, 13, 'glasstone')                # the plank, a step up at each kerb
    for x in (4, 10):                                              # two biers with their anvils
        s.set(x, 1, 4, 'stonework'); s.set(x, 1, 5, 'stonework'); s.set(x, 2, 4, 'slab'); s.set(x, 2, 5, 'slab'); s.set(x + (1 if x == 4 else -1), 1, 6, 'harrow_ore')
    s.set(12, 1, 3, 'strongbox'); s.set(2, 2, 2, 'harrow_ore'); s.set(12, 2, 2, 'lumen'); s.set(7, 1, 5, 'lumen'); s.set(7, 0, 5, 'harrow_ore'); s.set(7, 1, 3, 'shrine'); s.set(7, 1, 2, 'forge'); s.set(6, 1, 2, 'char_seam'); s.set(8, 1, 2, 'char_seam')
    s.set(3, 1, 16, 'forge'); s.set(2, 1, 16, 'char_seam'); s.set(11, 1, 16, 'bench'); s.set(12, 1, 17, 'russet_ore'); s.set(12, 1, 15, 'crate'); s.set(7, 4, 15, 'lantern'); s.set(7, 4, 6, 'lantern')
    return s

@reg(1100, 80, 40, 78)
def cistern():
    s = S("cistern", "The Cistern and its Stopper", 15, 18, 13, 0, T + ("works",),
          "A brick tank four storeys deep, still full, with a gallery round the top and a keeper's room underneath. In the keeper's ceiling, dead centre, one block of wen ore: the drain plug, fitted by someone who knew what wen ore is worth and what stands above it. The bucket by the door is a hint or a joke.")
    cx, cz = 6, 6
    s.disc(cx, 0, cz, 6.2, 'brick', 16); s.disc(cx, 6, cz, 5.2, 'water', 12); s.disc(cx, 13, cz, 5.2, 'air', 15)
    for y in range(6, 13):
        for z in range(13):
            for x in range(15):
                if s.g[y][z][x] == 'water': s.ok_loose.add((x, y, z))
    s.disc(cx, 1, cz, 4.2, 'air', 3); s.disc(cx, 4, cz, 5.2, 'brick'); s.disc(cx, 5, cz, 5.2, 'stonework'); s.set(cx, 4, cz, 'wen_ore'); s.set(cx, 5, cz, 'wen_ore')      # keeper's room, and the plug
    for (x, z) in ((4, 4), (8, 4), (4, 8), (8, 8)): s.box(x, 1, z, x, 3, z, 'brick')
    s.set(3, 1, 6, 'bedroll'); s.set(9, 1, 5, 'bench'); s.set(9, 1, 7, 'crate'); s.set(6, 1, 3, 'hearth'); s.set(5, 3, 6, 'lantern'); s.set(7, 1, 9, 'crate')
    s.circ(cx, 13, cz, 5.2, 'plank', t=1.6); s.circ(cx, 14, cz, 3.7, 'fence', t=0.9) ; s.ok.update((x, 13, z) for x in range(15) for z in range(13))
    s.set(cx, 13, cz + 3, 'air') if False else None
    for y in range(8, 14): s.set(cx, y, cz - 5, 'ladder')                                    # down into the water, for the brave
    s.set(cx, 14, cz - 4, None) if False else None; s.set(cx, 14, cz - 3, 'air') if s.get(cx, 14, cz - 3) == 'fence' else None; s.set(cx, 13, cz - 5, 'ladder')
    # service shaft on the east side: gallery to keeper's room, and the stub passage out
    s.box(11, 0, 4, 14, 16, 8, 'brick'); s.box(12, 1, 5, 13, 15, 7, 'air'); s.box(12, 1, 6, 13, 3, 6, 'air')
    for y in range(1, 14): s.set(13, y, 5, 'ladder')
    s.box(10, 1, 6, 11, 2, 6, 'air'); s.set(11, 1, 6, 'door'); s.set(11, 2, 6, 'door'); s.box(10, 14, 6, 11, 15, 6, 'air'); s.set(11, 13, 6, 'plank'); s.set(12, 13, 6, 'plank'); s.set(13, 13, 6, 'plank'); s.set(12, 13, 7, 'plank'); s.set(13, 13, 7, 'plank'); s.set(12, 13, 5, 'plank')
    s.box(14, 14, 6, 14, 15, 6, 'air'); s.set(13, 14, 7, 'crate'); s.set(12, 1, 7, 'crate'); s.set(12, 15, 6, 'lantern'); s.set(12, 16, 6, 'brick')
    s.disc(cx, 16, cz, 6.2, 'brick'); s.set(cx, 16, cz, 'lumen')
    return s

@reg(1200, 80, 36, 76)
def feast_hall():
    s = S("feast_hall", "The Hall Laid for Thirty", 13, 8, 30, 0, T + ("hall",),
          "A long hall under the hill, the table laid for thirty and every seat pushed in but one. Mushrooms have come up through the cloth and are doing well on whatever the feast was. The lamps over the table are harrow and lumen and have not noticed anything is wrong.")
    rooms(s, 0, """
.............
.###########.
.#_h__S__h_#.
.#____p____#.
.#_________#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#__s_p_s__#.
.#_________#.
.#_________#.
.#_h_____h_#.
.####___####.
.#k_n___cc_#.
.#_________#.
.#c_______c#.
.####___####.
....#___#....
....#___#....
""", h=4, wall='stonework', floor='stonework', ceil='stonework')
    s.set(6, 2, 2, 'wool'); s.set(5, 1, 2, 'wool'); s.set(7, 1, 2, 'wool'); s.set(6, 4, 3, 'bell')                               # the high seat, and the bell for silence
    for z in range(5, 20):
        if z % 3 == 0: s.set(6, 4, z, 'lantern')
        b = ('chert', 'chert', 'mushroom', 'chert', 'gourd_ripe', 'mushroom', 'chert')[(z * 5) % 7]
        s.set(6, 2, z, b)
    s.set(6, 2, 3, 'chert'); s.set(8, 1, 12, 'air'); s.set(9, 1, 13, 'slab'); s.set(9, 1, 12, 'cobweb'); s.set(6, 2, 12, 'air')        # the one seat, and the cleared place
    for (x, z) in ((3, 9), (9, 16), (2, 20), (10, 5)): s.set(x, 1, z, 'mushroom')
    for (x, z) in ((1, 8), (11, 8), (1, 15), (11, 15)): s.box(x, 1, z, x, 4, z, 'stonework'); s.set(x + (1 if x == 1 else -1), 3, z, 'wool'); s.ok.add((x + (1 if x == 1 else -1), 3, z))   # banners
    s.set(2, 2, 24, 'air'); s.set(8, 2, 24, 'crate'); s.set(10, 1, 25, 'wool'); s.set(6, 4, 25, 'lantern'); s.set(2, 1, 26, 'crate'); s.set(3, 1, 26, 'salt_crystal')
    return s

@reg(1000, 80, 12, 40)
def last_gallery():
    s = S("last_gallery", "The Last Gallery", 9, 12, 36, 0, T + ("mine",),
          "A timbered mine drive. A lamp, a cart, and then the fall: rubble to the roof and more waiting above it. Behind it the crew made a camp, counted six days in pebbles, and started a raise toward the surface. The raise is twenty rungs tall. It needed to be about ninety. The vein they were chasing is right there, untouched; they had other things on their minds.")
    rows = [".........", ".#######."] + [".#XKX_V#.", ".#X___j#.", ".#_____#.", ".#_b_b_#.", ".#__h__#.", ".#_____#.", ".##___##."] + ["..#___#.."] * 26 + ["..#___#.."]
    rooms(s, 0, "\n".join(rows), h=3, wall='stone', floor='gravel', ceil='stone')
    s.set(2, 2, 2, 'harrow_ore'); s.set(3, 2, 2, 'harrow_ore'); s.set(4, 2, 2, 'keening_shard'); s.set(2, 2, 3, 'harrow_ore'); s.set(6, 2, 2, 'wen_ore'); s.set(2, 3, 2, 'harrow_ore'); s.set(6, 2, 3, 'char_seam')
    for (x, z) in ((2, 7), (3, 7), (4, 7), (5, 7), (6, 7), (6, 6)): s.set(x, 1, z, 'chert')                                       # six days
    s.box(5, 4, 4, 7, 11, 6, 'stone'); s.box(6, 4, 5, 6, 10, 5, 'air'); s.set(6, 1, 5, 'air')                                     # the raise
    for y in range(1, 9): s.set(6, y, 5, 'ladder')
    s.box(7, 1, 5, 7, 3, 5, 'stone'); s.set(5, 1, 6, 'crate')
    for z in range(9, 36, 4):                                                                                                    # timber sets
        for x in (3, 5): s.box(x, 1, z, x, 3, z, 'pine_log')
        s.box(3, 3, z, 5, 3, z, 'pine_log'); s.set(4, 3, z, 'pine_log')
    for z in range(16, 21):                                                                                                      # the fall
        h = 3 if 17 <= z <= 19 else 2
        for x in (3, 4, 5): s.box(x, 1, z, x, h if x != 4 or z != 16 else 1, z, 'rubble')
    s.box(2, 4, 16, 6, 8, 20, 'stone'); s.box(3, 4, 17, 5, 6, 19, 'rubble'); s.set(4, 7, 18, 'rubble'); s.set(3, 3, 17, 'rubble'); s.set(5, 3, 17, 'rubble'); s.set(4, 3, 17, 'rubble'); s.set(4, 3, 18, 'rubble'); s.set(4, 3, 19, 'rubble'); s.set(3, 3, 19, 'rubble'); s.set(5, 3, 19, 'rubble'); s.set(3, 3, 18, 'rubble'); s.set(5, 3, 18, 'rubble')
    s.set(3, 1, 17, 'pine_log'); s.set(5, 2, 20, 'pine_log') ; s.set(4, 1, 21, 'rubble')                                         # a broken set in it
    s.set(4, 1, 27, 'plank'); s.set(4, 2, 27, 'crate'); s.set(4, 1, 28, 'slab'); s.set(4, 1, 26, 'slab'); s.set(3, 2, 29, 'lantern'); s.ok.add((3, 2, 29)); s.set(3, 2, 29, 'torch'); s.set(5, 1, 32, 'crate'); s.set(3, 1, 23, 'russet_ore')
    return s

@reg(900, 80, 50, 84)
def mushroom_cellar():
    s = S("mushroom_cellar", "The Night Garden", 17, 9, 15, 0, T + ("garden", "home"),
          "Somebody's allotment, a long way down. Peat beds in terraces, dun mushrooms on the low ones and glowcaps on the high, a basin that fills by drip, and a lump of lumen hung from the roof on a chain to stand in for the sun. The hut is tidy. The hoe is leaning on the wrong side of the door, as if put down for a moment.")
    for y in range(0, 9):
        for z in range(15):
            for x in range(17):
                d = ((x - 8) / 7.6) ** 2 + ((z - 7) / 6.6) ** 2 + ((y - 2.5) / 5.2) ** 2 + (((x * 7 + z * 5 + y * 3) % 5) - 2) * 0.03
                if d <= 1.3: s.set(x, y, z, 'air' if (y >= 1 and d <= 0.78) else 'stone')
    for z in range(15):
        for x in range(17):
            if s.get(x, 1, z) == 'air' and s.get(x, 0, z) is None: s.set(x, 0, z, 'stone')
    beds = ((3, 3, 7, 4, 0, 'mushroom'), (3, 6, 6, 7, 0, 'mushroom'), (9, 2, 13, 3, 1, 'glowcap'), (10, 5, 13, 6, 1, 'glowcap'), (11, 9, 13, 10, 2, 'glowcap'))
    for (x0, z0, x1, z1, h, crop) in beds:
        for z in range(z0, z1 + 1):
            for x in range(x0, x1 + 1):
                if s.get(x, 1, z) in ('air', 'peat', 'stone'):
                    s.box(x, 1, z, x, 1 + h, z, 'peat')
                    if (x * 3 + z * 5) % 5 != 0: s.set(x, 2 + h, z, crop)
    s.set(8, 0, 8, 'water'); s.ok_loose.add((8, 0, 8)); s.set(8, 0, 9, 'stone'); s.set(7, 0, 8, 'stone'); s.set(9, 0, 8, 'stone'); s.set(8, 0, 7, 'stone')
    t = max(y for y in range(9) if s.get(8, y, 7) == 'stone')
    for y in range(t - 2, t): s.set(8, y, 7, 'fence'); s.ok.add((8, y, 7))
    s.set(8, t - 3, 7, 'lumen'); s.ok.add((8, t - 3, 7))
    s.plan(1, ["ppp", "p_p", "p_D"], 3, 9, 2, leg={'D': 'air'}); s.plan(3, ["sss", "sss", "sss"], 3, 9); s.set(4, 1, 10, 'bedroll'); s.set(5, 1, 12, 'fence'); s.set(6, 1, 10, 'crate'); s.set(6, 1, 9, 'bench')
    s.ok.update((x, 3, z) for x in range(3, 6) for z in range(9, 12))
    for (x, z) in ((2, 8), (14, 7), (9, 12), (12, 12), (6, 2)):
        if s.get(x, 1, z) == 'air' and s.get(x, 0, z): s.set(x, 1, z, 'fern')
    s.box(14, 0, 6, 16, 3, 8, 'stone'); s.box(14, 1, 7, 16, 2, 7, 'air')
    return s

@reg(1500, 85, 6, 20)
def singing_vault():
    s = S("singing_vault", "The Choir", 19, 11, 21, 0, T + ("vault", "magic"),
          "A round vault in the deep rock. Five keening shards stand on pillars round the wall, each tuned a little off the next, and the sum of them is a chord you feel in your teeth. In the middle, on an island in a ring of quicksilt, a resonator that has been listening to this for longer than there have been people to mind. One saltglass plank crosses the ring. Walk.")
    cx = cz = 9
    for y in range(0, 11):
        r = 8.4 if y < 5 else math.sqrt(max(0, 8.4 ** 2 - ((y - 4) * 1.35) ** 2))
        s.disc(cx, y, cz, r + 1, 'deepstone')
    for y in range(1, 10):
        r = 8.4 if y < 5 else math.sqrt(max(0, 8.4 ** 2 - ((y - 4) * 1.35) ** 2))
        if r > 1: s.disc(cx, y, cz, r - 0.2, 'air')
    s.circ(cx, 0, cz, 4.6, 'quicksilt', t=2.1); s.disc(cx, 0, cz, 2.4, 'glasstone')
    for z in range(21):
        for x in range(19):
            if s.g[0][z][x] == 'quicksilt': s.ok_loose.add((x, 0, z)); s.set(x, 1, z, 'air')
    s.set(cx, 1, cz, 'resonator'); s.set(cx + 1, 1, cz - 1, 'strongbox'); s.set(cx - 1, 1, cz - 1, 'glowcap'); s.set(cx + 1, 1, cz + 1, 'glowcap')
    for z in range(cz + 3, cz + 5): s.set(cx, 1, z, 'saltglass'); s.ok.add((cx, 1, z))
    s.set(cx, 1, cz + 5, 'deepstone'); s.set(cx, 1, cz + 2, 'glasstone')
    for i in range(5):
        a = math.pi * (0.5 + (i + 0.5) * 2 / 5.0 * 0.82 + 0.09 * 2)
        x = round(cx + 7 * math.cos(a)); z = round(cz - 7 * math.sin(a))
        s.box(x, 1, z, x, 2 + i % 2, z, 'deepstone'); s.set(x, 3 + i % 2, z, 'keening_shard')
    s.set(cx, 9, cz, 'lumen'); s.set(cx, 10, cz, 'deepstone')
    s.box(cx - 2, 0, 17, cx + 2, 4, 20, 'deepstone'); s.box(cx - 1, 1, 16, cx + 1, 3, 20, 'air'); s.box(cx - 1, 0, 17, cx + 1, 0, 20, 'deepstone')
    s.set(cx - 1, 1, 19, 'cairn'); s.set(cx + 1, 1, 18, 'chert'); s.set(cx - 5, 1, cz + 4, 'bedroll'); s.set(cx - 6, 1, cz + 3, 'crate')
    return s

@reg(1600, 85, 30, 70)
def stone_labyrinth():
    s = S("stone_labyrinth", "The Long Way Round", 33, 6, 35, 0, T + ("maze",),
          "A maze cut in the rock, dark, every passage the same. A trail of glowcaps runs in from the door, planted by an earlier visitor as a clew; it ends at a bedroll and a cairn in a dead end, eleven turns from the middle. At the middle is a waystone, so that whoever does get there never has to do this twice.")
    n = 16; op = maze(s.rng, n)
    for a in range(14, 19):
        for b in range(14, 19): op.add((a, b))
    op.add((15, 32)); op.add((15, 33)); op.add((15, 34))
    s.box(0, 0, 0, 32, 4, 32, 'stonework'); s.box(14, 0, 33, 16, 4, 34, 'stonework')
    for (x, z) in op: s.box(x, 1, z, x, 3, z, 'air')
    way = solve(op, (15, 34), (16, 16)); onway = set(way)
    deg = lambda p: sum((p[0] + dx, p[1] + dz) in op for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    dead = [p for p in sorted(op) if deg(p) == 1 and p not in onway and not (14 <= p[0] <= 18 and 14 <= p[1] <= 18) and p[1] < 33]
    # the false clew: to the dead end farthest (in steps) from the door
    def dist(a, b): return len(solve(op, a, b))
    far = max(dead, key=lambda p: (dist((15, 34), p) if abs(p[0] - 16) + abs(p[1] - 16) > 8 else 0))
    clew = solve(op, (15, 34), far)
    for i, p in enumerate(reversed(clew)):
        if i % 3 == 1 and p != far: s.set(p[0], 1, p[1], 'glowcap')
    s.set(far[0], 1, far[1], 'bedroll'); pv = clew[1]; s.set(pv[0], 1, pv[1], 'cairn')
    for k, p in enumerate(d for d in dead if d != far):
        s.set(p[0], 1, p[1], ('bramble', 'cobweb', 'bramble', 'mushroom', 'bramble', 'rubble', 'cobweb', 'crate', 'bramble', 'chert')[k % 10])
    s.set(16, 1, 16, 'waystone'); s.set(16, 0, 16, 'deepstone'); s.box(15, 0, 15, 17, 0, 17, 'deepstone'); s.set(14, 1, 14, 'lumen'); s.set(18, 1, 18, 'lumen'); s.set(14, 1, 18, 'bench'); s.set(18, 1, 14, 'strongbox')
    s.set(15, 1, 33, 'torch') if False else None
    return s

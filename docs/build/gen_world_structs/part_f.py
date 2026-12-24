"""Round two: finds built from the swarm's building blocks, plants, corals and machine parts."""
import math
from lib import S
from part_a import tower
from part_b import gable
from part_d import rooms

WORLD = []
def reg(biomes, spacing, chance, y_min=0, y_max=0, underground=False, file='world'):
    def deco(fn):
        fn.file = file
        WORLD.append((fn, dict(biomes=biomes, spacing=spacing, chance=chance, y_min=y_min, y_max=y_max, underground=underground, file=file))); return fn
    return deco

# Furniture and fittings used in the plans below.
N = {'T': 'table', 'C': 'chair', 'd': 'bed', 'O': 'barrel', 'o': 'clay_pot', 'k': 'basket', 'K': 'bookshelf', 'X': 'strongbox', 'u': 'urn', 'h': 'hearth', 'n': 'bench',
     'c': 'candle', 'g': 'grain_sack', 'r': 'reed_mat', 'R': 'rug_red', 'B': 'rug_blue', 'L': 'chandelier', 'q': 'cushion', 'w': 'wool_rug', 'm': 'market_counter', 'S': 'statue', 'v': 'hide_rug'}

@reg(["paleleaf_wood", "chalk_downs", "heather_moor", "mistwood", "blossom_terraces"], 1300, 80)
def roadside_inn():
    s = S("roadside_inn", "The Halfway House", 17, 12, 15, 0, ("find", "home", "inn"),
          "A timbered inn on a road that has grown over. Six places laid, the stew pot on its hook, the ledger open at a page of names with the last one unfinished. The beds upstairs are made.")
    gable(s, 2, 0, 2, 13, 9, 'half_timber', 'clay_rooftile', 'pine_beam', h=6, base='cobble', floor='pine_plank', cap='clay_ridge')
    s.box(3, 4, 3, 13, 4, 9, 'pine_plank'); s.box(11, 4, 8, 12, 4, 9, 'air')                         # upper floor, stair well
    for i in range(3): s.set(12, 1 + i, 9 - i, 'pine_stairs'); s.set(12, 1 + i - 1, 9 - i, 'pine_plank') if i else None
    s.set(12, 3, 6, 'pine_plank'); s.set(12, 4, 6, 'pine_plank'); s.set(12, 4, 7, 'pine_stairs'); s.set(12, 3, 7, 'pine_plank')
    s.set(7, 1, 10, 'pine_door'); s.set(7, 2, 10, 'pine_door')
    for (x, z) in ((4, 10), (10, 10), (2, 5), (14, 5), (5, 2), (10, 2)): s.set(x, 2, z, 'bullseye_pane')
    for (x, z) in ((4, 10), (10, 10), (2, 6), (14, 6)): s.set(x, 6, z, 'leaded_pane')
    s.plan(1, ["h_O_O__K", "________", "_CT_CT__", "_CT_CT__", "_CT_CT__", "________", "n_______"], 3, 3, leg=N)
    s.plan(2, [".....", ".....", "..c..", ".....", "..c.."], 3, 3, leg=N); s.set(5, 2, 6, 'candle'); s.set(8, 2, 5, 'candle')
    s.set(3, 2, 3, 'air'); s.set(3, 3, 3, 'cobble'); s.box(3, 4, 3, 3, 11, 3, 'cobble'); s.set(8, 3, 6, 'chandelier')
    s.plan(5, ["_d_d_d__K", "_________", "_________", "_d_d_d___", "_________", "_w_w_w_.."], 4, 3, leg=N); s.set(8, 6, 6, 'air')
    s.set(15, 1, 11, 'pine_fence'); s.set(15, 2, 11, 'pine_fence'); s.set(15, 3, 11, 'pine_beam'); s.set(14, 3, 11, 'pine_beam'); s.set(14, 2, 11, 'hanging_sign')      # the sign
    s.set(1, 1, 12, 'lamp_post'); s.set(10, 1, 12, 'notice_board'); s.set(4, 1, 12, 'bench'); s.set(5, 1, 12, 'barrel')
    for z in (11, 12, 13, 14): s.set(7, 0, z, 'cobble')
    s.box(0, 1, 1, 0, 1, 5, 'pine_fence'); s.box(0, 1, 1, 1, 1, 1, 'pine_fence'); s.set(1, 1, 4, 'hay_bale'); s.set(1, 1, 3, 'hay_bale'); s.set(1, 2, 3, 'hay_bale')  # where the horses stood
    return s

@reg(["dry_steppe", "flatcrown_veldt", "chalk_downs", "ember_steppe", "singing_mesa"], 1400, 80)
def market_cross():
    s = S("market_cross", "Market with no town", 21, 8, 21, 0, ("find", "market"),
          "A stepped stone cross and eight stalls set out for market day, awnings up, scales level, baskets full. No road comes here and no town was ever built round it. Somebody was very sure one would be.")
    c = 10
    s.disc(c, 0, c, 8.6, 'cobble'); s.swap('cobble', 'stone_tiles', 0.35); s.swap('cobble', None, 0.1)
    s.box(c - 2, 0, c - 2, c + 2, 0, c + 2, 'dressed_stone'); s.box(c - 1, 1, c - 1, c + 1, 1, c + 1, 'dressed_stone'); s.set(c, 2, c, 'carved_stone')
    s.box(c, 3, c, c, 5, c, 'stone_pillar'); s.set(c, 6, c, 'carved_stone'); s.set(c - 1, 6, c, 'stone_slab'); s.set(c + 1, 6, c, 'stone_slab'); s.set(c, 7, c, 'weathervane')
    s.ok.update([(c - 1, 6, c), (c + 1, 6, c)])
    stalls = ((3, 6, 'awning', ('basket', 'scales')), (3, 12, 'striped_awning', ('grain_sack', 'basket')), (15, 6, 'striped_awning', ('clay_pot', 'scales')), (15, 12, 'awning', ('basket', 'clay_pot')))
    for (x, z, aw, goods) in stalls:
        s.box(x, 1, z, x + 2, 1, z, 'market_counter'); s.set(x, 1, z + 2, 'pine_fence'); s.set(x + 2, 1, z + 2, 'pine_fence'); s.set(x, 2, z + 2, 'pine_fence'); s.set(x + 2, 2, z + 2, 'pine_fence')
        s.box(x, 3, z, x + 2, 3, z + 2, aw); s.ok.update((a, 3, b) for a in range(x, x + 3) for b in range(z, z + 3))
        s.set(x, 2, z, goods[0]); s.set(x + 2, 2, z, goods[1]); s.set(x + 1, 1, z + 1, 'barrel' if x < 10 else 'grain_sack')
    for (x, z, aw) in ((7, 2, 'awning'), (11, 2, 'striped_awning'), (7, 16, 'striped_awning'), (11, 16, 'awning')):
        s.box(x, 1, z, x + 2, 1, z, 'table'); s.set(x, 1, z + 1, 'pine_fence'); s.set(x + 2, 1, z + 1, 'pine_fence'); s.set(x, 2, z + 1, 'pine_fence'); s.set(x + 2, 2, z + 1, 'pine_fence')
        s.box(x, 3, z, x + 2, 3, z + 1, aw); s.ok.update((a, 3, b) for a in range(x, x + 3) for b in range(z, z + 2)); s.set(x + 1, 2, z, 'basket')
    for i in range(7): s.set(4 + i, 4, 9, 'bunting') if False else None
    s.set(c - 3, 1, c + 3, 'lamp_post'); s.set(c + 3, 1, c - 3, 'lamp_post'); s.set(c + 4, 1, c + 4, 'signpost'); s.set(c - 4, 1, c - 4, 'well')
    return s

@reg(["chalk_downs", "heather_moor", "dry_steppe", "paleleaf_wood"], 1300, 80)
def chalk_chapel():
    s = S("chalk_chapel", "The Chapel that Announces You", 13, 15, 21, 0, ("find", "sacred", "machine"),
          "A white chapel on the down. A board under the door mat is wired to the bell, so nobody has entered unannounced in two hundred years, and for most of that time there was nobody inside to be told.")
    gable(s, 2, 0, 5, 9, 14, 'dressed_chalk', 'pine_shingles', None, h=5, floor='chalk_tiles', ridge='z', over=0)
    for z in (8, 11, 14):
        for x in (2, 10): s.box(x, 2, z, x, 4, z, 'stained_pane_blue' if z != 11 else 'stained_pane_gold')
    s.box(5, 2, 5, 7, 5, 5, 'stained_pane_white'); s.set(6, 6, 5, 'stained_pane_gold'); s.set(6, 3, 5, 'stained_pane_red')
    s.set(6, 1, 18, 'pine_door'); s.set(6, 2, 18, 'pine_door'); s.set(6, 3, 18, 'carved_chalk')
    for z in (9, 11, 13, 15):
        for x in (3, 4, 5, 7, 8, 9): s.set(x, 1, z, 'pine_slab')                       # pews
    s.set(6, 1, 6, 'shrine'); s.set(5, 1, 6, 'candle'); s.set(7, 1, 6, 'candle'); s.set(4, 1, 6, 'carved_chalk'); s.set(8, 1, 6, 'carved_chalk'); s.set(4, 2, 6, 'candle'); s.set(8, 2, 6, 'candle')
    s.set(3, 1, 6, 'bookshelf'); s.set(9, 1, 6, 'strongbox')
    for (x, z) in ((2, 16), (10, 16)): s.set(x + (1 if x == 2 else -1), 3, z, 'tapestry') if False else None
    # the tower over the door, and the wiring: mat -> wire up the inside of the west pier -> clapper bell
    s.box(4, 0, 17, 8, 11, 20, 'dressed_chalk'); s.box(5, 1, 18, 7, 10, 19, 'air'); s.box(5, 6, 18, 7, 6, 19, 'pine_plank'); s.box(5, 1, 17, 7, 3, 17, 'air'); s.set(6, 4, 17, 'air')
    s.set(6, 1, 20, 'pine_door'); s.set(6, 2, 20, 'pine_door'); s.set(6, 1, 18, 'air'); s.set(6, 2, 18, 'air'); s.set(6, 3, 18, 'air')
    s.set(6, 1, 19, 'tread_plate'); s.set(5, 1, 19, 'spark_wire'); s.set(5, 2, 19, 'chain') if False else None
    s.box(5, 2, 19, 5, 9, 19, 'russet_plate'); s.set(5, 6, 19, 'russet_plate'); s.set(6, 10, 19, 'russet_plate'); s.set(5, 10, 19, 'russet_plate'); s.set(6, 9, 19, 'clapper_bell')
    s.box(5, 7, 18, 7, 9, 18, 'air'); s.set(4, 8, 18, 'air'); s.set(8, 8, 18, 'air'); s.set(6, 8, 20, 'air'); s.set(6, 8, 17, 'air')                          # louvres
    s.box(3, 12, 16, 9, 12, 20, None); s.box(4, 12, 17, 8, 12, 20, 'pine_slab'); s.box(5, 13, 18, 7, 13, 19, 'pine_slab'); s.set(6, 14, 18, 'weathervane')
    s.ok.update((x, y, z) for x in range(13) for z in range(21) for y in (12, 13))
    for z in range(0, 5): s.set(6, 0, z, None)
    s.set(1, 1, 3, 'statue'); s.set(11, 1, 2, 'statue'); s.set(2, 1, 1, 'urn'); s.set(10, 1, 4, 'chimebloom'); s.set(3, 1, 3, 'sorrowcup'); s.set(9, 1, 1, 'statue'); s.set(4, 1, 2, 'chimebloom')   # the graveyard behind
    return s

@reg(["blossom_terraces", "fig_jungle", "palm_strand", "amber_grove"], 1300, 80)
def tiled_bathhouse():
    s = S("tiled_bathhouse", "The Warm Room", 15, 8, 13, 1, ("find", "bath"),
          "A bathhouse in blue and white tile built over a balmwater spring. The pool is still warm and still mends. Towels on the bench, folded, for eleven. One urn has been knocked over and nobody set it right.")
    s.box(1, 1, 1, 13, 5, 10, 'plaster_white'); s.box(2, 2, 2, 12, 5, 9, 'air'); s.box(2, 1, 2, 12, 1, 9, 'glazed_tile_white')
    s.walls(1, 2, 1, 13, 2, 10, 'glazed_tile_blue'); s.box(1, 6, 1, 13, 6, 10, 'brick_tiles'); s.box(5, 6, 4, 9, 6, 7, 'lumen_glass'); s.walls(0, 6, 0, 14, 6, 11, 'clay_ridge')
    s.ok.update((x, 6, z) for x in range(15) for z in range(13))
    s.box(4, 0, 3, 10, 1, 8, 'glazed_tile_blue'); s.box(5, 1, 4, 9, 1, 7, 'balmwater'); s.box(5, 0, 4, 9, 0, 7, 'glazed_tile_green')
    s.ok_loose.update((x, 1, z) for x in range(5, 10) for z in range(4, 8))
    s.set(7, 2, 10, 'paleleaf_door'); s.set(7, 3, 10, 'paleleaf_door'); s.set(7, 1, 10, 'glazed_tile_white')
    for x in (3, 11): s.box(x, 3, 1, x, 4, 1, 'stained_pane_blue'); s.box(x, 3, 10, x, 4, 10, 'bullseye_pane')
    s.box(1, 3, 5, 1, 4, 6, 'stained_pane_green'); s.box(13, 3, 5, 13, 4, 6, 'stained_pane_green')
    s.box(2, 2, 2, 2, 2, 5, 'stone_slab'); s.set(2, 3, 2, 'wool_white'); s.set(2, 3, 3, 'wool_white'); s.set(2, 2, 9, 'urn'); s.set(12, 2, 2, 'urn'); s.set(12, 2, 9, 'clay_pot'); s.set(11, 2, 9, 'rubble')
    s.set(12, 2, 5, 'brazier'); s.set(3, 5, 8, 'paper_lantern'); s.set(11, 5, 3, 'paper_lantern'); s.set(12, 2, 7, 'basket')
    for x in (5, 9): s.box(x, 2, 11, x, 4, 11, 'chalk_pillar');
    s.box(4, 5, 11, 10, 5, 12, 'clay_ridge'); s.ok.update((x, 5, z) for x in range(4, 11) for z in (11, 12)); s.box(5, 1, 11, 9, 1, 12, 'glazed_tile_white')
    s.set(3, 2, 12, 'planter'); s.set(3, 3, 12, 'honeywort'); s.set(11, 2, 12, 'planter'); s.set(11, 3, 12, 'honeywort')
    return s

@reg(["amber_grove", "blossom_terraces", "whorl_wood", "paleleaf_wood"], 1300, 80)
def glass_garden():
    s = S("glass_garden", "The Glass Garden", 15, 9, 13, 0, ("find", "garden"),
          "A glasshouse built to grow what will not grow here. The gardener is gone and the plants have done what plants do when nobody says no: the moonmarrow has fruited, the vines have the roof, and a pane has been pushed out from the inside.")
    s.box(1, 0, 1, 13, 0, 11, 'stone_tiles'); s.walls(1, 1, 1, 13, 1, 11, 'pale_brick')
    for y in (2, 3, 4): s.walls(1, y, 1, 13, y, 11, 'glass_block')
    for (x, z) in ((1, 1), (13, 1), (1, 11), (13, 11), (7, 1), (7, 11), (1, 6), (13, 6)): s.box(x, 1, z, x, 4, z, 'paleleaf_beam')
    for j in range(4): s.walls(1 + j, 5 + j, 1 + j, 13 - j, 5 + j, 11 - j, 'glass_block' if j < 3 else 'paleleaf_beam');
    s.box(2, 1, 2, 12, 4, 10, 'air'); s.box(5, 8, 5, 9, 8, 7, 'glass_block')
    for j in range(3): s.box(2 + j, 5 + j, 2 + j, 12 - j, 5 + j, 10 - j, 'air')
    s.set(7, 1, 11, 'garden_gate'); s.set(7, 2, 11, 'garden_gate'); s.set(7, 3, 11, 'paleleaf_beam')
    s.set(13, 3, 4, None); s.set(14, 1, 4, 'tanglegrape_ripe') if False else None                              # the pushed-out pane
    beds = {(3, 3): 'moonmarrow_ripe', (4, 3): 'moonmarrow_crop', (5, 3): 'candlesquash_ripe', (9, 3): 'cinderpod_ripe', (10, 3): 'stormradish_ripe', (11, 3): 'cinderpod_crop',
            (3, 8): 'kettleleaf_bush_ripe', (4, 8): 'kettleleaf_bush', (5, 8): 'wardbulb_ripe', (9, 8): 'tanglegrape_ripe', (10, 8): 'tanglegrape_ripe', (11, 8): 'loftbean_ripe',
            (3, 9): 'mendwort', (5, 9): 'starwort', (9, 9): 'mothorchid', (11, 9): 'blinkbloom', (3, 2): 'rustpetal', (11, 2): 'larkspire'}
    for (x, z), b in beds.items(): s.set(x, 1, z, 'planter'); s.set(x, 2, z, b)
    s.set(7, 1, 6, 'birdbath'); s.set(7, 1, 3, 'sundial'); s.set(12, 1, 6, 'bench'); s.set(2, 1, 6, 'compost_heap'); s.set(2, 1, 5, 'clay_pot'); s.set(12, 1, 10, 'barrel'); s.set(2, 1, 10, 'bookshelf')
    for (x, z) in ((2, 2), (12, 2), (6, 2), (12, 9), (2, 8)): s.box(x, 2 if (x, z) != (6, 2) else 1, z, x, 4, z, 'wallrose') if (x, z) != (6, 2) else None
    for (x, z) in ((6, 6), (8, 6), (5, 5), (9, 7)): s.set(x, 7, z, 'glowdrop_vine'); s.set(x, 6, z, 'glowdrop_vine')
    s.set(14, 1, 4, 'wallrose'); s.set(14, 2, 4, 'wallrose'); s.set(14, 3, 4, 'wallrose')
    s.ok.update((x, y, z) for x in range(15) for z in range(13) for y in (6, 7) if s.get(x, y, z) == 'glowdrop_vine')
    return s

@reg(["mistwood", "black_mire", "lantern_marsh", "fen"], 1100, 75)
def herbalist_hut():
    s = S("herbalist_hut", "The Simpler's", 13, 8, 13, 0, ("find", "home", "garden"),
          "A mossy hut with a physic garden in eight labelled beds. The labels have worn off, which is awkward, because four of the beds mend and four do the other thing. The simpler knew which. The kettle is on the table.")
    gable(s, 2, 0, 2, 7, 6, 'mossy_cobble', 'sod_roof', 'willow_beam', h=3, floor='willow_plank')
    s.set(5, 1, 7, 'willow_door'); s.set(5, 2, 7, 'willow_door'); s.set(2, 2, 4, 'bullseye_pane'); s.set(8, 2, 4, 'bullseye_pane')
    s.plan(1, ["d_h_K", "_____", "T___O", "C_._o"], 3, 3, leg=N); s.set(3, 2, 5, 'candle'); s.set(5, 3, 5, 'glowcap_jar') if False else None
    s.set(7, 2, 3, 'glowcap_jar'); s.ok.add((7, 2, 3)); s.set(4, 3, 4, 'beardmoss') if False else None
    for i, (x, z, b) in enumerate(((10, 2, 'mendwort'), (10, 4, 'drowsebell'), (10, 6, 'starwort'), (10, 8, 'gloamthorn'), (4, 10, 'brookmint'), (6, 10, 'sorrowcup'), (8, 10, 'marshwick'), (2, 10, 'reekhorn'))):
        s.set(x, 0, z, 'compost_heap'); s.set(x, 1, z, b); s.set(x + 1, 0, z, 'compost_heap'); s.set(x + 1, 1, z, b); s.set(x, 1, z + 1, 'trail_marker') if i % 2 == 0 else None
    s.set(1, 1, 8, 'pine_fence'); s.set(1, 2, 8, 'pine_fence'); s.set(3, 1, 8, 'pine_fence'); s.set(3, 2, 8, 'pine_fence'); s.box(1, 3, 8, 3, 3, 8, 'willow_slab'); s.set(2, 2, 8, 'beardmoss'); s.ok.update([(1, 3, 8), (2, 3, 8), (3, 3, 8)])
    s.set(8, 1, 8, 'well'); s.set(0, 1, 4, 'lurefennel'); s.set(12, 1, 11, 'dewcup')
    return s

@reg(["whorl_wood", "mistwood", "inverted_forest", "amber_grove"], 1100, 75)
def mushroom_ring():
    s = S("mushroom_ring", "The Ring", 15, 6, 15, 0, ("find", "sacred", "magic"),
          "A ring of caps thirteen paces across round one standing stone, with spiritcaps on the inside where the praying was done. Somebody hung a moth lamp from a pole to see it by. The moths came, and so did the bouncecaps, and now the ring has a way in that it did not use to.")
    c = 7
    for i in range(22):
        a = i * 2 * math.pi / 22
        x, z = round(c + 6 * math.cos(a)), round(c + 6 * math.sin(a))
        s.set(x, 1, z, ('puffcap', 'loafcap', 'shadecap', 'inkcap', 'puffcap', 'bouncecap')[i % 6] if i not in (5, 6) else 'bouncecap')
    for i in range(7):
        a = i * 2 * math.pi / 7 + 0.4
        s.set(round(c + 2.6 * math.cos(a)), 1, round(c + 2.6 * math.sin(a)), 'spiritcap')
    s.box(c, 0, c, c, 3, c, 'standing_stone'); s.set(c, 4, c, 'lumenmoss')
    s.box(2, 1, 11, 4, 1, 11, 'mossbeard_log'); s.set(1, 1, 11, 'mossbeard_log'); s.set(3, 2, 11, 'shelfconk'); s.set(2, 2, 11, 'springmoss'); s.set(4, 1, 12, 'shelfconk'); s.ok.update([(3, 2, 11), (4, 1, 12)])
    s.box(11, 1, 3, 11, 4, 3, 'pine_fence'); s.set(10, 4, 3, 'pine_slab'); s.set(10, 3, 3, 'moth_lamp'); s.ok.add((10, 4, 3))
    s.set(c + 1, 1, c + 2, 'clay_pot'); s.set(c - 2, 1, c, 'candle'); s.set(c, 1, c - 2, 'candle'); s.set(12, 1, 10, 'clovermat'); s.set(3, 1, 4, 'clovermat'); s.set(5, 1, 2, 'whisperrye')
    return s

@reg(["lantern_marsh", "blossom_terraces", "fen", "black_mire"], 1200, 80)
def lotus_shrine():
    s = S("lotus_shrine", "Shrine of the One Lotus", 17, 7, 17, 2, ("find", "sacred", "water"[:0] or "pond"),
          "A round pool with a shrine on an islet and no bridge: you cross on the raftleaves, which were planted in a line for the purpose. One moonlotus in the whole pool, as is proper. The paper lanterns are replaced by somebody every year.")
    c = 8
    for z in range(17):
        for x in range(17):
            d = math.hypot(x - c, z - c)
            if d <= 7.3: s.set(x, 2, z, 'water'); s.set(x, 1, z, 'water' if d <= 6.2 else 'mud'); s.set(x, 0, z, 'mud'); s.ok_loose.update([(x, 2, z), (x, 1, z)])
            elif d <= 8.2: s.set(x, 2, z, 'mossy_cobble')
    s.disc(c, 0, c, 2.3, 'mossy_stonework', 2); s.set(c, 3, c, 'shrine'); s.set(c - 1, 3, c - 1, 'candle'); s.set(c + 1, 3, c + 1, 'candle'); s.set(c + 1, 3, c - 1, 'clay_pot'); s.set(c - 2, 3, c, 'spiritcap'); s.set(c, 3, c - 2, 'spiritcap')
    for z in range(c + 3, c + 8): s.set(c, 2, z, 'water'); s.set(c, 3, z, 'raftleaf'); s.ok.add((c, 3, z))
    s.set(c, 3, c + 5, None); s.set(c + 1, 3, c + 5, 'raftleaf'); s.ok.add((c + 1, 3, c + 5))
    s.set(c - 4, 3, c - 2, 'moonlotus')
    for (x, z) in ((c + 4, c - 3), (c - 3, c + 4), (c + 5, c + 2), (c - 5, c + 1), (c + 2, c - 5)): s.set(x, 3, z, 'ringlily')
    for (x, z) in ((c + 3, c + 3), (c - 4, c - 4), (c + 5, c - 1)): s.set(x, 1, z, 'lampkelp'); s.ok.add((x, 1, z))
    for (x, z) in ((c - 2, c + 8), (c + 2, c + 8), (c - 8, c), (c + 8, c)):
        if s.get(x, 2, z) == 'mossy_cobble': s.box(x, 3, z, x, 5, z, 'willow_fence'); s.set(x + (1 if x < c else -1), 5, z, 'willow_slab'); s.set(x + (1 if x < c else -1), 4, z, 'paper_lantern'); s.ok.add((x + (1 if x < c else -1), 5, z))
    for (x, z) in ((2, 3), (14, 12), (3, 13)):
        if s.get(x, 2, z) in ('mossy_cobble', None): s.set(x, 2, z, 'mud'); s.set(x, 3, z, 'breadrush')
    return s

@reg(["open_sea"], 1100, 75)
def coral_garden():
    s = S("coral_garden", "The Kept Reef", 19, 8, 19, 0, ("find", "water", "garden"),
          "A reef somebody planted: coral in rings by colour round a stone figure with its arms worn off, and oyster beds in rows like a kitchen garden. The lamps are angler lights. Whoever tended this did it holding their breath.")
    c = 9
    for i in range(40):
        a = i * 2 * math.pi / 40
        for r, b in ((8, 'furrow_coral'), (6, 'ember_coral')):
            if (i * 7 + r) % 5 == 0: continue
            x, z = round(c + r * math.cos(a)), round(c + r * math.sin(a))
            h = 1 + (i * 3 + r) % 3
            s.box(x, 0, z, x, h - 1, z, b)
            if (i + r) % 4 == 0: s.set(x, h, z, 'spire_coral' if r == 8 else 'sea_fan')
    for i in range(8):
        a = i * math.pi / 4 + 0.2
        x, z = round(c + 3.6 * math.cos(a)), round(c + 3.6 * math.sin(a)); s.set(x, 0, z, 'lantern_coral'); s.set(x, 1, z, 'wave_anemone')
    s.box(c, 0, c, c, 0, c, 'tabby'); s.set(c, 1, c, 'statue'); s.set(c, 2, c, 'statue')
    for x in range(c - 2, c + 3):
        for z in (c + 10 - 13, c - 1 + 2):
            pass
    for (x, z, b) in ((c - 1, c + 1, 'oyster_ripe'), (c + 1, c + 1, 'oyster_bed'), (c - 1, c + 2, 'oyster_bed'), (c + 1, c + 2, 'oyster_ripe'), (c, c + 2, 'oyster_ripe'), (c - 1, c - 1, 'bubblewort'), (c + 1, c - 2, 'bubblewort')):
        s.set(x, 0, z, 'coral_bone'); s.set(x, 1, z, b)
    for (x, z) in ((c - 4, c - 4), (c + 4, c + 4)): s.box(x, 0, z, x, 4, z, 'drowned_timber'); s.set(x + 1, 4, z, 'drowned_timber'); s.set(x + 1, 3, z, 'lure_lamp')
    s.set(c + 2, 0, c - 1, 'coral_bone'); s.set(c + 2, 1, c - 1, 'fish_trap'); s.set(c - 2, 0, c, 'coral_bone'); s.set(c - 2, 1, c, 'strongbox'); s.set(c + 5, 0, c - 5, 'sponge'); s.set(c - 6, 0, c + 5, 'sponge')
    s.ok.update((x, y, z) for x in range(19) for y in range(8) for z in range(19))
    return s

@reg(["shore", "palm_strand", "stranded_reef"], 1000, 75)
def oyster_shed():
    s = S("oyster_shed", "Oysterman's shed", 15, 7, 13, 1, ("find", "work", "shore"),
          "Tabby walls, a tide pool walled off for the beds, traps stacked by the door. The shells are in a heap as high as the eaves, which is a lifetime of oysters, and the pearl jar on the shelf has three in it, which is the going rate.")
    s.box(1, 1, 1, 7, 4, 6, 'tabby'); s.box(2, 2, 2, 6, 4, 5, 'air'); s.box(2, 1, 2, 6, 1, 5, 'drowned_timber'); s.box(0, 5, 0, 8, 5, 7, 'reed_thatch'); s.box(1, 6, 2, 7, 6, 5, 'reed_thatch')
    s.ok.update((x, y, z) for x in range(9) for z in range(8) for y in (5, 6))
    s.set(4, 2, 6, 'willow_door'); s.set(4, 3, 6, 'willow_door'); s.set(1, 3, 3, 'bullseye_pane'); s.set(7, 3, 4, 'bullseye_pane')
    s.set(2, 2, 2, 'hammock'); s.set(6, 2, 2, 'hearth'); s.set(6, 2, 5, 'barrel'); s.set(2, 2, 5, 'shelf'); s.set(2, 3, 5, 'clay_pot'); s.set(3, 4, 3, 'lure_lamp'); s.set(5, 2, 2, 'table')
    for z in range(13):
        for x in range(15):
            d = ((x - 11) / 3.6) ** 2 + ((z - 8) / 3.8) ** 2
            if d <= 1: s.set(x, 1, z, 'water'); s.set(x, 0, z, 'coral_bone' if (x + z) % 3 else 'sand'); s.ok_loose.add((x, 1, z))
            elif d <= 1.7 and s.get(x, 1, z) is None: s.set(x, 1, z, 'tabby')
    for (x, z, b) in ((10, 7, 'oyster_ripe'), (11, 7, 'oyster_bed'), (12, 7, 'oyster_bed'), (10, 9, 'oyster_bed'), (11, 9, 'oyster_ripe'), (12, 9, 'oyster_ripe'), (11, 10, 'oyster_bed')): s.set(x, 0, z, 'coral_bone'); s.set(x, 1, z, b); s.ok.add((x, 1, z))
    s.set(11, 0, 5, 'coral_bone'); s.set(11, 1, 5, 'fish_trap')
    for (x, z, h) in ((2, 8, 2), (3, 8, 3), (2, 9, 3), (3, 9, 2), (4, 9, 1), (2, 10, 1), (3, 10, 1), (4, 8, 1)): s.box(x, 2, z, x, 1 + h, z, 'coral_bone')    # the shell heap
    s.set(6, 2, 8, 'fish_trap'); s.set(6, 3, 8, 'fish_trap'); s.set(5, 2, 8, 'basket'); s.set(8, 2, 3, 'drowned_timber'); s.set(8, 3, 3, 'pine_fence'); s.set(8, 2, 12, 'great_rib'); s.set(8, 3, 12, 'great_rib')
    s.set(13, 2, 3, 'glasswort'); s.set(14, 2, 11, 'glasswort')
    return s

@reg(["open_sea"], 1400, 80, y_max=80)
def smoker_field():
    s = S("smoker_field", "The Diving Bell", 17, 9, 15, 0, ("find", "water", "wreck"),
          "A russet diving bell on its side among black chimneys, glass ports intact, the hatch open. It came for the vent scale and it found it. The air hose goes up a little way and stops.")
    for (x, z, h) in ((3, 3, 5), (5, 10, 4), (12, 4, 6), (14, 11, 3), (8, 12, 2), (2, 8, 3)):
        s.box(x, 0, z, x, h - 1, z, 'glasstone'); s.set(x, h, z, 'smoker_vent'); s.set(x + 1, 0, z, 'vent_scale'); s.set(x, 0, z + 1, 'vent_scale'); s.set(x - 1, 0, z, 'glasstone'); s.set(x, 1, z, 'vent_scale') if h > 3 else None
    cx, cz = 9, 7
    for y in range(0, 5):
        for z in range(15):
            for x in range(17):
                d = ((x - cx) / 3.3) ** 2 + ((y - 1.6) / 2.6) ** 2 + ((z - cz) / 2.6) ** 2
                if 0.45 < d <= 1.0: s.set(x, y, z, 'verdigris_plate' if (x + y + z) % 5 == 0 else 'russet_plate')
    s.set(cx, 2, cz + 2, 'glass_block'); s.set(cx - 2, 2, cz + 2, 'glass_block') if s.get(cx - 2, 2, cz + 2) else None; s.set(cx + 3, 1, cz, None); s.set(cx + 3, 2, cz, None)       # the hatch
    s.set(cx, 1, cz, 'strongbox'); s.set(cx - 1, 1, cz, 'lure_lamp') if False else None; s.set(cx + 1, 1, cz, 'barrel'); s.set(cx - 1, 3, cz, 'lure_lamp') if s.get(cx - 1, 4, cz) else None
    for i in range(4): s.set(cx - 3 - (i // 2), 4 + i, cz, 'chain')
    for (x, z) in ((6, 3), (11, 11), (15, 7), (1, 12)): s.set(x, 0, z, 'bubblewort')
    s.ok.update((x, y, z) for x in range(17) for y in range(9) for z in range(15))
    return s

@reg(["stranded_reef", "glass_dunes", "saltflat", "bone_orchard", "shore", "dry_steppe"], 1100, 80)
def whale_gate():
    s = S("whale_gate", "The Rib Road", 13, 9, 27, 0, ("find", "bones", "sacred"),
          "Great ribs raised in pairs to make an avenue across dry ground that was sea floor once: the coral either side is bone white and still in rows. At the far end, a tabby hut the size of a cupboard, for the one whose job was to sweep the road.")
    for i, z in enumerate(range(2, 22, 3)):
        h = 5 + (1 if i in (2, 3, 4) else 0) + (1 if i == 3 else 0)
        for x in (3, 9):
            if (i, x) == (5, 9): s.box(x, 1, z, x, 2, z, 'great_rib'); s.set(10, 1, z + 1, 'great_rib'); continue         # one has come down
            s.box(x, 0, z, x, h, z, 'great_rib')
            s.set(x + (1 if x == 3 else -1), h + 1, z, 'great_rib'); s.ok.add((x + (1 if x == 3 else -1), h + 1, z)); s.set(x, 0, z, 'tabby')
    for z in range(1, 23): s.set(6, 0, z, 'tabby') if z % 4 else s.set(6, 0, z, 'coral_bone')
    for (x, z, h) in ((1, 4, 2), (0, 9, 1), (1, 13, 3), (11, 6, 2), (12, 11, 1), (11, 16, 2), (0, 18, 1), (12, 20, 2)): s.box(x, 0, z, x, h, z, 'coral_bone')
    s.box(4, 0, 23, 8, 3, 26, 'tabby'); s.box(5, 1, 24, 7, 2, 25, 'air'); s.set(6, 1, 23, 'air'); s.set(6, 2, 23, 'air'); s.box(4, 4, 23, 8, 4, 26, 'stone_slab'); s.ok.update((x, 4, z) for x in range(4, 9) for z in range(23, 27))
    s.set(5, 1, 25, 'hammock'); s.set(7, 1, 25, 'clay_pot'); s.set(7, 1, 24, 'candle'); s.set(9, 1, 24, 'saltrose'); s.set(2, 1, 22, 'saltstar')
    return s

@reg(["highcrag", "sky_meadow", "singing_mesa", "heather_moor"], 1500, 80, y_min=104)
def launch_tower():
    s = S("launch_tower", "The Short Way Up", 9, 20, 11, 0, ("find", "tower", "machine"),
          "A tower with a door, a lever, and no stairs. The lever cocks the plank in the middle of the floor. The builder kept everything worth having on the top landing and went up to it the fast way every day, until the day the lever was left thrown.")
    tower(s, 4, 4, 4.3, 0, 16, 'dressed_stone', 'stone_tiles')
    s.set(4, 1, 8, 'pine_door'); s.set(4, 2, 8, 'pine_door'); s.set(0, 5, 4, 'leaded_pane'); s.set(8, 9, 4, 'leaded_pane'); s.set(4, 13, 0, 'leaded_pane')
    # lever -> wire -> spring under the kick plate, all let into the floor
    s.set(4, 0, 4, 'twitch_spring'); s.set(4, 1, 4, 'kick_plate'); s.set(5, 0, 4, 'spark_wire') if False else None
    s.set(6, 1, 4, 'spark_wire'); s.set(5, 1, 4, 'spark_wire'); s.set(7, 1, 4, 'hand_lever'); s.set(5, 0, 4, 'russet_plate'); s.set(4, -0, 5, 'stone_tiles')
    s.set(5, 1, 4, 'air'); s.set(5, 0, 4, 'spark_wire'); s.ok.add((5, 0, 4)); s.set(6, 0, 4, 'spark_wire'); s.ok.add((6, 0, 4)); s.set(6, 1, 4, 'air'); s.set(7, 0, 4, 'russet_plate')
    s.disc(4, 12, 4, 3.3, 'pine_plank'); s.disc(4, 12, 4, 1.6, 'air'); s.set(4, 12, 6, 'air') if False else None                   # the landing: a ring round the shaft
    s.circ(4, 13, 4, 1.6, 'pine_fence', t=0.9) if False else None
    for (x, z, b) in ((2, 2, 'strongbox'), (6, 2, 'bookshelf'), (2, 6, 'bed'), (6, 6, 'barrel'), (1, 4, 'table'), (7, 4, 'clay_pot')): s.set(x, 13, z, b)
    s.set(1, 14, 4, 'candle'); s.set(4, 15, 2, 'chandelier') if False else None; s.set(2, 16, 4, 'paper_lantern'); s.set(6, 16, 4, 'paper_lantern')
    s.set(4, 1, 2, 'hay_bale'); s.set(3, 1, 2, 'hay_bale'); s.set(2, 1, 5, 'barrel'); s.set(6, 1, 6, 'wool_rug')
    s.disc(4, 17, 4, 4.3, 'pine_slab'); s.disc(4, 18, 4, 2.6, 'pine_slab'); s.set(4, 19, 4, 'weathervane'); s.ok.update((x, y, z) for x in range(9) for z in range(11) for y in (17, 18))
    s.set(4, 0, 9, 'cobble'); s.set(4, 0, 10, 'cobble'); s.set(6, 1, 10, 'signpost')
    return s

@reg(["singing_mesa", "highcrag", "ember_steppe", "sky_meadow"], 1500, 80, y_min=100)
def storm_mill():
    s = S("storm_mill", "The Lightning Cellar", 13, 16, 11, 0, ("find", "work", "machine"),
          "A tinker's workshop under a storm spire. The spire takes the strike, the chain carries it down, the funnel pours it into crocks, and the crocks go on the shelf. There are forty on the shelf. She was saving them for something and did not write down what.")
    s.box(1, 0, 1, 9, 4, 9, 'dark_brick'); s.box(2, 1, 2, 8, 4, 8, 'air'); s.box(2, 0, 2, 8, 0, 8, 'brick_tiles'); s.box(1, 5, 1, 9, 5, 9, 'brick_tiles'); s.walls(0, 5, 0, 10, 5, 10, 'brick_slab')
    s.ok.update((x, 5, z) for x in range(11) for z in range(11))
    s.set(5, 1, 9, 'pine_door'); s.set(5, 2, 9, 'pine_door'); s.set(1, 2, 5, 'leaded_pane'); s.set(9, 2, 5, 'leaded_pane'); s.set(3, 2, 9, 'leaded_pane')
    s.set(5, 6, 5, 'dark_brick'); s.box(5, 7, 5, 5, 13, 5, 'storm_spire'); s.set(5, 14, 5, 'storm_spire')                              # the spire on the roof
    s.set(5, 5, 5, 'russet_plate'); s.box(5, 3, 5, 5, 4, 5, 'chain'); s.set(5, 2, 5, 'storm_funnel'); s.set(5, 1, 5, 'dark_brick')        # down through the ceiling to the funnel
    s.set(4, 1, 5, 'strike_crock'); s.set(6, 1, 5, 'strike_crock'); s.set(5, 1, 4, 'strike_crock_full')
    for z in (2, 3, 4, 6, 7): s.set(2, 1, z, 'shelf'); s.set(2, 2, z, 'strike_crock_full' if z % 2 == 0 else 'strike_crock'); s.set(2, 3, z, 'shelf'); s.ok.update([(2, 2, z), (2, 3, z)])
    s.set(8, 1, 2, 'bench'); s.set(7, 1, 2, 'table'); s.set(7, 2, 2, 'candle'); s.set(8, 1, 3, 'strongbox'); s.set(8, 1, 7, 'bed'); s.set(8, 1, 8, 'barrel'); s.set(6, 1, 8, 'twitch_spring'); s.set(6, 2, 8, 'glim_lamp')
    s.set(4, 1, 8, 'bookshelf'); s.set(4, 4, 3, 'chandelier') if False else None; s.set(7, 4, 6, 'paper_lantern')
    s.set(11, 1, 3, 'heat_vane') if False else None; s.set(11, 1, 6, 'pine_fence'); s.set(11, 2, 6, 'weathervane'); s.set(12, 1, 2, 'rain_cup'); s.set(11, 1, 9, 'barrel')
    s.set(5, 0, 10, 'brick_tiles')
    return s

@reg(["paleleaf_wood", "blossom_terraces", "mistwood", "amber_grove"], 1300, 80)
def water_mill():
    s = S("water_mill", "Mill on a made stream", 17, 11, 15, 2, ("find", "mill", "work"),
          "A mill with its own pond dug above it and its own race dug below, because there was no stream and the miller would not be told. The wheel sits in the race waiting for the sluice. The pond has since acquired frogs, lilies, and the respect of the neighbourhood.")
    g = 2
    for z in range(15):                                             # pond (north-east), held by a cobble dam
        for x in range(17):
            d = ((x - 12) / 4.2) ** 2 + ((z - 4) / 3.4) ** 2
            if d <= 1: s.set(x, g, z, 'water'); s.set(x, g - 1, z, 'water' if d < 0.6 else 'clay'); s.set(x, g - 2, z, 'clay'); s.ok_loose.update([(x, g, z), (x, g - 1, z)])
            elif d <= 1.6: s.set(x, g, z, 'mossy_cobble'); s.set(x, g - 1, z, 'mossy_cobble')
    for z in range(8, 15): s.box(11, 0, z, 13, 0, z, 'cobble'); s.box(11, 1, z, 11, g, z, 'cobble'); s.box(13, 1, z, 13, g, z, 'cobble'); s.box(12, 1, z, 12, g, z, 'air')    # the dry race
    s.set(12, g, 8, 'bar_grate'); s.set(12, g - 1, 8, 'cobble'); s.set(12, g, 7, 'mossy_cobble'); s.set(12, 1, 11, 'mill_wheel'); s.set(12, 2, 11, 'mill_wheel'); s.ok.update([(12, 1, 11), (12, 2, 11)])
    gable(s, 3, g, 8, 8, 6, 'half_timber', 'pine_shingles', 'pine_beam', h=4, base='cobble', floor='pine_plank')
    s.set(11, g + 1, 11, 'pine_beam'); s.set(10, g + 1, 11, 'pine_beam')                                           # axle through the wall
    s.set(6, g + 1, 13, 'pine_door'); s.set(6, g + 2, 13, 'pine_door'); s.set(3, g + 2, 10, 'bullseye_pane'); s.set(5, g + 2, 8, 'bullseye_pane')
    s.set(8, g + 1, 11, 'dressed_stone'); s.set(8, g + 2, 11, 'stone_slab'); s.set(9, g + 1, 11, 'pine_beam')         # the stones
    s.plan(g + 1, ["gg_.._", "g_____", "O___..", "k_T_.."], 4, 9, leg=N); s.set(4, g + 2, 9, 'grain_sack'); s.set(6, g + 2, 12, 'candle')
    s.set(1, g + 1, 13, 'seed_drill'); s.set(1, g + 1, 11, 'hay_bale'); s.set(2, g + 1, 14, 'signpost')
    for (x, z) in ((10, 3), (13, 5), (12, 2)): s.set(x, g + 1, z, 'ringlily') if s.get(x, g, z) == 'water' else None
    for (x, z) in ((8, 2), (15, 7)): s.set(x, g + 1, z, 'breadrush') if s.get(x, g, z) == 'mossy_cobble' else None
    return s

@reg(["heather_moor", "pinehold", "mistwood", "lichen_barrens"], 900, 75)
def careful_camp():
    s = S("careful_camp", "The Careful Camp", 15, 6, 15, 0, ("find", "camp", "machine"),
          "A trapper's camp ringed with trip cord, the cord wired to a bell, a fang ward on a post, bait stakes downwind. Nothing has ever come into this camp unheard. The hammock has claw marks along the underside, from below, which is the one direction the cord does not cover.")
    c = 7
    for z in range(15):
        for x in range(15):
            if max(abs(x - c), abs(z - c)) == 6 and not (x == c and z == 13): s.set(x, 1, z, 'trip_cord')
    s.set(c, 1, 13, 'spark_wire'); s.ok.add((c, 1, 13))
    for z in range(9, 13): s.set(c, 1, z, 'spark_wire'); s.ok.add((c, 1, z))
    s.box(c, 1, 8, c, 3, 8, 'pine_beam'); s.set(c + 1, 3, 8, 'pine_beam'); s.set(c + 1, 2, 8, 'clapper_bell'); s.set(c, 1, 8, 'russet_plate'); s.set(c, 2, 8, 'russet_plate'); s.set(c, 3, 8, 'russet_plate'); s.set(c + 1, 3, 8, 'russet_plate')
    s.set(c - 3, 1, c - 2, 'pine_fence'); s.set(c - 3, 2, c - 2, 'pine_fence'); s.set(c - 1, 1, c - 2, 'pine_fence'); s.set(c - 1, 2, c - 2, 'pine_fence'); s.set(c - 2, 2, c - 2, 'hammock'); s.ok.add((c - 2, 2, c - 2))
    s.box(c - 3, 3, c - 3, c - 1, 3, c - 2, 'wool_green'); s.ok.update((x, 3, z) for x in range(c - 3, c) for z in (c - 3, c - 2)); s.set(c - 3, 1, c - 3, 'pine_fence'); s.set(c - 3, 2, c - 3, 'pine_fence'); s.set(c - 1, 1, c - 3, 'pine_fence'); s.set(c - 1, 2, c - 3, 'pine_fence')
    s.set(c + 1, 0, c - 1, 'cobble'); s.set(c + 1, 1, c - 1, 'hearth'); s.set(c + 3, 1, c - 2, 'barrel'); s.set(c + 3, 1, c - 3, 'basket'); s.set(c + 2, 1, c + 1, 'hide_rug'); s.set(c - 2, 1, c + 2, 'bench')
    s.set(c + 4, 1, c + 3, 'fang_ward'); s.set(c - 4, 1, c + 4, 'trail_marker')
    for (x, z) in ((1, 0), (13, 0), (0, 12)): s.set(x, 1, z, 'bait_stake')
    return s

@reg(["rime_spires", "snowfell", "lichen_barrens", "pinehold", "heather_moor"], 1100, 80)
def ice_larder():
    s = S("ice_larder", "The Long Larder", 11, 9, 17, 5, ("find", "dungeon", "store"),
          "A cellar cut into old ice and stocked for a winter that was expected to be bad. It was. The stores were hardly touched. One block of sky-coloured ice lights the far end, where somebody laid out a table for one and a great many candles.")
    g = 5
    rooms(s, 0, """
...........
.#########.
.#O_____O#.
.#O_____O#.
.#___T___#.
.#__c_c__#.
.#O_____O#.
.#O_____k#.
.###___###.
...#___#...
...#___#...
""", h=3, wall='old_ice', floor='firn', ceil='old_ice', leg=N)
    s.set(5, 2, 1, 'aurora_ice'); s.set(5, 3, 1, 'aurora_ice'); s.set(5, 1, 3, 'chair'); s.set(5, 2, 4, 'candle'); s.set(4, 1, 4, 'table'); s.set(6, 1, 4, 'table'); s.set(4, 2, 4, 'candle'); s.set(6, 2, 4, 'candle')
    s.set(2, 2, 2, 'barrel'); s.set(8, 2, 2, 'barrel'); s.set(2, 2, 6, 'grain_sack'); s.set(8, 1, 3, 'strongbox'); s.set(2, 3, 4, 'hoar_bloom') if False else None; s.set(3, 1, 5, 'hoar_bloom'); s.set(7, 1, 2, 'candle_ice')
    for i, z in enumerate(range(11, 16)):                           # steps up to the snow
        y = 1 + i
        s.box(3, 0, z, 7, y - 1, z, 'old_ice'); s.box(4, y, z, 6, y, z, 'firn'); s.box(4, y + 1, z, 6, min(8, y + 3), z, 'air'); s.box(3, y, z, 3, g, z, 'old_ice'); s.box(7, y, z, 7, g, z, 'old_ice')
    s.box(4, 1, 9, 6, 3, 10, 'air'); s.set(5, 3, 8, 'air')
    for x in (3, 7): s.box(x, g + 1, 15, x, g + 2, 15, 'old_ice')
    s.box(3, g + 3, 15, 7, g + 3, 15, 'firn'); s.box(4, g + 1, 16, 6, g + 2, 16, None); s.set(8, g + 1, 16, 'trail_marker')
    return s

@reg(["sky_meadow", "highcrag", "singing_mesa"], 1500, 80, y_min=106)
def loft_quarry():
    s = S("loft_quarry", "The Upside-down Quarry", 15, 12, 13, 0, ("find", "work", "mine"),
          "A loftmetal works. The ore wants to go up, so the stockpile is kept under a roof and stacked against the ceiling, and the pickers' baskets hang the wrong way. One roof plank is missing and there is a gap in the stack the same shape, and nobody looked up in time to wave.")
    for x in (1, 13):
        for z in (1, 11): s.box(x, 0, z, x, 8, z, 'pine_beam')
    s.box(0, 9, 0, 14, 9, 12, 'pine_plank'); s.box(1, 9, 1, 13, 9, 11, 'pine_plank'); s.set(9, 9, 5, None)
    for (x, z, n) in ((4, 3, 2), (5, 3, 3), (6, 3, 2), (4, 4, 3), (5, 4, 3), (6, 4, 1), (9, 4, 2), (10, 5, 3), (10, 4, 2), (9, 6, 1), (4, 8, 2), (5, 8, 1)):
        for k in range(n): s.set(x, 8 - k, z, 'loft_block'); s.ok.add((x, 8 - k, z)); s.ok_loose.add((x, 8 - k, z))
    for (x, z) in ((7, 7), (8, 7), (7, 8), (11, 9), (3, 10)): s.set(x, 8, z, 'skypod'); s.ok.add((x, 8, z)); s.ok_loose.add((x, 8, z))
    s.box(3, 0, 6, 11, 0, 10, 'stone'); s.set(5, 0, 7, 'loft_ore'); s.set(6, 0, 8, 'loft_ore'); s.set(9, 0, 8, 'loft_ore'); s.set(8, 0, 7, 'air'); s.set(7, 0, 9, 'air'); s.set(8, -0, 9, 'loft_ore')
    s.set(8, 0, 7, 'stone'); s.set(7, 0, 9, 'gravel')
    for y in range(1, 9): s.set(2, y, 1, 'ladder')
    s.box(2, 5, 2, 3, 5, 5, 'pine_plank'); s.ok.update((x, 5, z) for x in (2, 3) for z in range(2, 6)); s.set(3, 6, 5, 'pine_fence'); s.set(2, 6, 4, 'barrel') ; s.set(3, 5, 2, 'pine_plank'); s.set(2, 5, 1, 'ladder')
    s.set(12, 1, 2, 'bench'); s.set(11, 1, 2, 'strongbox'); s.set(12, 1, 4, 'barrel'); s.set(12, 1, 9, 'hearth'); s.set(11, 1, 10, 'bed'); s.set(3, 1, 3, 'basket'); s.set(7, 8, 3, 'chain'); s.set(7, 7, 3, 'basket'); s.ok.add((7, 7, 3))
    s.set(0, 1, 6, 'signpost'); s.set(14, 1, 6, 'trail_marker')
    return s

@reg(["bone_orchard", "black_mire", "heather_moor", "mistwood"], 1200, 80)
def ward_circle():
    s = S("ward_circle", "The Salted Ring", 13, 6, 13, 0, ("find", "camp", "sacred"),
          "A camp inside an unbroken line of wardsalt, with an awning over the line so the rain cannot get at it. Whoever sat here was not afraid of the dark; they were afraid of something particular in it. The line is paced bare on the outside, all the way round.")
    c = 6
    for z in range(13):
        for x in range(13):
            d = math.hypot(x - c, z - c)
            if 4.4 < d <= 5.4: s.set(x, 1, z, 'wardsalt_line'); s.set(x, 4, z, 'wool_black'); s.ok.add((x, 4, z)); s.set(x, 0, z, 'hardpan')
            elif 5.4 < d <= 6.6: s.set(x, 0, z, 'barrow_earth')
    for (x, z) in ((c - 5, c), (c + 5, c), (c, c - 5), (c, c + 5), (c - 4, c - 4), (c + 4, c + 4), (c - 4, c + 4), (c + 4, c - 4)): s.set(x, 1, z, 'wardsalt_line')
    for (x, z) in ((c - 3, c - 3), (c + 3, c - 3), (c - 3, c + 3), (c + 3, c + 3)): s.box(x, 1, z, x, 3, z, 'pine_fence'); s.set(x, 4, z, 'wool_black')
    for i in range(16):
        a = i * math.pi / 8; x, z = round(c + 4 * math.cos(a)), round(c + 4 * math.sin(a)); s.set(x, 4, z, 'wool_black'); s.ok.add((x, 4, z))
    s.set(c, 0, c, 'cobble'); s.set(c, 1, c, 'brazier'); s.set(c - 1, 1, c + 1, 'bedroll'); s.set(c + 1, 1, c - 1, 'strongbox'); s.set(c + 2, 1, c + 1, 'clay_pot'); s.set(c - 2, 1, c - 1, 'candle'); s.set(c + 1, 1, c + 2, 'candle'); s.set(c - 1, 1, c - 2, 'wardbulb_ripe'); s.set(c - 1, 0, c - 2, 'tilled_soil')
    s.set(c + 2, 1, c - 2, 'shuttered_lantern_dark') if False else None
    return s

@reg(["flatcrown_veldt", "singing_mesa", "ember_steppe", "dry_steppe"], 1500, 85, file='dungeons')
def painted_tomb():
    s = S("painted_tomb", "Tomb of the Polite Door", 15, 12, 19, 6, ("find", "tomb", "dungeon", "machine"),
          "A mud-brick tomb, painted inside in four colours. The grate before the burial room stands open. A board in the floor in front of the strongbox shuts it for exactly as long as you stand there, so the dead may look at their visitor without being rushed. Step back and it opens. Nobody has ever believed this in time to stay calm.")
    g = 6
    rooms(s, 0, """
...............
.#############.
.#u_________u#.
.#___________#.
.#u_________u#.
.######_######.
.#o__#___#__o#.
.#___________#.
.#o__#___#__o#.
.######_######.
......#_#......
......#_#......
""", h=3, wall='mud_brick', floor='brick_tiles', ceil='mud_brick', leg=N)
    for x in range(2, 13):
        s.set(x, 2, 1, ('plaster_ochre', 'plaster_rose', 'plaster_sky', 'plaster_sage')[x % 4]); s.set(x, 3, 1, ('plaster_rose', 'plaster_sky', 'plaster_sage', 'plaster_ochre')[x % 4])
    for z in (2, 3, 4): s.set(1, 2, z, 'plaster_sky'); s.set(13, 2, z, 'plaster_ochre')
    s.set(7, 1, 2, 'strongbox'); s.set(6, 1, 2, 'gilt_trim'); s.set(8, 1, 2, 'gilt_trim'); s.set(7, 1, 3, 'tread_plate')
    # plate -> wire under the floor -> sulk spring under the grate in the doorway (z = 5)
    s.set(7, 0, 3, 'russet_plate'); s.set(7, 0, 4, 'spark_wire') ; s.set(7, 0, 5, 'sulk_spring'); s.set(7, 1, 5, 'bar_grate_drawn'); s.set(7, 2, 5, 'bar_grate_drawn'); s.set(7, 3, 5, 'bar_grate_drawn')
    s.set(7, 1, 4, 'spark_wire'); s.set(7, 0, 4, 'brick_tiles'); s.ok.update([(7, 1, 4), (7, 2, 5), (7, 3, 5), (7, 1, 5)])
    s.set(3, 3, 3, 'gloam_lamp'); s.set(11, 3, 3, 'gloam_lamp'); s.set(7, 3, 7, 'paper_lantern'); s.set(2, 1, 7, 'statue'); s.set(12, 1, 7, 'statue'); s.set(4, 1, 3, 'rug_gold'); s.set(10, 1, 3, 'rug_gold')
    for i in range(6):                                              # stair to the surface, south
        z = 12 + i; y = 1 + i
        s.box(6, 0, z, 8, y - 1, z, 'mud_brick'); s.set(7, y, z, 'brick_stairs'); s.box(7, y + 1, z, 7, max(y + 3, g + 1), z, 'air'); s.box(6, y, z, 6, g, z, 'mud_brick'); s.box(8, y, z, 8, g, z, 'mud_brick')
    s.box(7, 1, 10, 7, 3, 11, 'air'); s.set(7, 4, 12, 'mud_brick'); s.set(7, 5, 13, 'mud_brick') if False else None
    s.box(3, g + 1, 3, 11, g + 3, 9, 'mud_brick'); s.box(4, g + 4, 4, 10, g + 4, 8, 'mud_brick'); s.box(2, g + 1, 2, 12, g + 1, 10, 'mud_brick')             # the mastaba above
    for x in (5, 9): s.box(x, g + 1, 17, x, g + 3, 17, 'chalk_pillar')
    s.box(5, g + 4, 17, 9, g + 4, 17, 'carved_chalk'); s.set(7, g + 1, 18, 'trail_marker') if False else None
    return s

@reg(["paleleaf_wood", "pinehold", "chalk_downs", "heather_moor"], 1500, 85, y_min=30, y_max=72, underground=True, file='dungeons')
def lever_vault():
    s = S("lever_vault", "The Vault behind the Curtain", 18, 7, 11, 0, ("find", "dungeon", "underground", "vault", "machine"),
          "A strongroom with a grate of harrow bars and no keyhole. The bars are raised by a lever, and the lever is in an alcove behind a hanging, and the hanging is the one with the moth holes, because the owner trusted nobody and looked after nothing.")
    rooms(s, 0, """
.................
.###############.
.#X_u#_____#___#.
.#___#_____#___#.
.#o__#_T_C_#####.
.#####_____#.....
.....#_____#######
.....#____________
.....#_K_O_#######
.....#######.....
""", h=3, wall='dressed_deepstone', floor='deepstone_tiles', ceil='dressed_deepstone', leg=N)
    # gate in the west wall of the hall (x = 5, z = 3) on a twitch spring; lever in the east alcove behind a curtain at x = 11, z = 3
    s.set(5, 0, 3, 'twitch_spring'); s.set(5, 1, 3, 'bar_grate'); s.set(5, 2, 3, 'bar_grate'); s.set(5, 3, 3, 'bar_grate'); s.ok.update([(5, 2, 3), (5, 3, 3)])
    s.set(11, 1, 3, 'curtain'); s.set(11, 2, 3, 'curtain'); s.set(11, 3, 3, 'dressed_deepstone'); s.ok.update([(11, 1, 3), (11, 2, 3)])
    s.set(13, 1, 3, 'hand_lever'); s.set(12, 1, 2, 'cobweb'); s.set(14, 1, 2, 'candle')
    for x in range(6, 14): s.set(x, 0, 3, 'spark_wire'); s.ok.add((x, 0, 3))
    for x in range(6, 14): s.set(x, 0, 3, 'russet_plate')                          # the run is plate let into the floor: it conducts and can be walked on
    s.set(13, 0, 3, 'russet_plate'); s.set(2, 3, 3, 'keening_lamp'); s.set(8, 3, 4, 'chandelier'); s.set(9, 2, 4, 'air'); s.set(7, 2, 4, 'candle')
    for z in (2, 4): s.set(11, 2, z, 'tapestry') if False else None
    s.set(10, 2, 2, 'banner_red') if False else None; s.set(3, 1, 4, 'urn'); s.set(2, 2, 4, 'clay_pot') if False else None; s.set(4, 1, 2, 'gilt_trim')
    return s

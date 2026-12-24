"""deeds.ron, part 2: woods and fields, stone and roads, fire and sky."""
from laws_dsl import *
from laws2_deeds_a import bloom, set_down

BURNS = S(BL, need=[("Flammable", "Ge", 1)])

# =====================================================================================================================
section("GREEN: what felling, planting and farming grow into")

law("wood_closes_ranks", "The {ss} Close Ranks",
    "The {ss} that are left grow as one hedge. Bramble comes up between their trunks where you last cut, their saplings root at double speed, their bark turns an axe, and things that live in them come out to see you off.",
    "Flora", "Major", 2, "thicket", "leaf", ["lumberjack"],
    feeds=[active("trees_fear_axe", 250), deed("Fell", TRUNK, 60)], gates=[G("Fell", BANY, 10)],
    mods=[M(TRUNKB, "Hard", "Add", 15), M(TRUNKB, "Armor", "Add", 20), M(SAPB, "Growth", "Add", 25)],
    rules=[
        R(TRUNKB, hit(P), [setblock(rnear(2, GRASS), to("bramble")), fx("leaves", "shiver")], when=[holding("Other", AXE)], chance=2500, cd=100, cap=8, regen=4),
        R(TRUNKB, hit(P), [spawn("needlehog", 1, 3), fx("anger", "squeak")], when=[holding("Other", AXE), near(cre("needlehog"), 8, "Lt", 2)], chance=800, cd=200, cap=16, regen=1),
        R(P, every(100), [fx("leaves", "shiver")], when=[near(TRUNKB, 6, "Ge", 1)]),
    ],
    omen="A bramble has grown across the gap you cut yesterday, thorns outward.",
    omen_rules=[R(P, every(100), [fx("leaves", "shiver")], when=[near(TRUNKB, 6, "Ge", 1)])],
    murmur="You'll not get a cart into the {s} stand now. It's grown a wall. I think it's the same wall on purpose.")

law("forest_moves_out", "The {ss} Are Leaving",
    "The {ss} have had enough of the valley. Their saplings uproot themselves near you, the old ones shed and stand bare, the birds went with them, the sky is a harder white where the canopy was, and timber is worth more than bread.",
    "Sky", "Epochal", 2, "exodus", "leaf", ["lumberjack"],
    feeds=[active("wood_closes_ranks", 300), deed("Fell", TRUNK, 60)],
    mods=[M(LEAFB, "Decay", "Add", 40), M(TRUNKB, "Value", "Add", 30), M(WOOD, "Value", "Add", 20), M(S(IT, tag="wood"), "Value", "Add", 25), M(BIRD, "Fearful", "Add", 15)],
    dials=[D("SkyTint", "0xDCE3E6"), D("CreatureRate", 85), D("RainRate", 80)],
    rules=[
        R(SAPB, "RandomTick", [brk(), fx("dust", "squeak")], when=[NEAR_YOU], chance=2500, cap=8, regen=4),
        R(LEAFB, "RandomTick", [brk(), fx("leaves", "shiver")], when=[NEAR_YOU], chance=600, cap=12, regen=8),
        R(BIRD, sees(P), [goal("Flee", dur=400)], chance=5000, cd=300),
    ],
    omen="The {ss} on the ridge dropped every leaf in one afternoon, in summer.",
    omen_rules=[R(P, every(100), [fx("leaves", "shiver")], when=[near(TRUNKB, 6, "Ge", 1)])],
    murmur="You can see the next valley from the square now. Never could before. There used to be a wood in the way.")

law("orchard_kingdom", "Everything You Plant Bears Fruit",
    "You planted so many trees that the valley took it as a standing order. Saplings race, grown trees drop berries where you walk, honeywort comes up in their shade, and hum-bees hatch wherever there are flowers to be had.",
    "Flora", "Major", 1, "orchard", "leaf", ["lumberjack", "farmer"],
    feeds=[active("tended_woods", 250), deed("Plant", SAP, 100)], gates=[G("Plant", SAP, 6)],
    mods=[M(SAP, "Growth", "Add", 20), M(LEAF, "Charm", "Add", 15), M(LEAF, "Edible", "Add", 10)],
    dials=[D("GrowthRate", 140)],
    rules=[
        R(LEAF, "RandomTick", [drop("duskberry"), fx("petals", "chirp")], when=[NEAR_YOU], chance=800, cap=4, regen=1),
        R(LEAF, "RandomTick", [setblock(rnear(4, GRASS), to("honeywort"))], when=[near(FLOWER, 4, "Lt", 3)], chance=400, cap=6, regen=2),
        R(FLOWER, dayphase("Dawn"), [spawn("hum_bee", 1, 3), fx("petals", "hum")], when=[near(cre("hum_bee"), 8, "Lt", 3)], chance=300, cd=200, cap=16, regen=2),
    ],
    omen="A sapling you planted at breakfast was waist high by supper.",
    omen_rules=[R(LEAF, "RandomTick", [fx("petals", "chirp")], when=[NEAR_YOU], chance=2000)],
    murmur="Put a stick in the ground for me, would you? Anything you plant comes up. Mine just lie there.")

law("green_cathedral", "The Trees Know Their Gardener",
    "The woods you raised have become one living roof. Under any canopy your cuts close and your feet are quick, starwort lights the ground at night, rain comes oftener and storms hardly ever, and nobody in the village will cut a tree.",
    "Sky", "Epochal", 2, "canopy", "leaf", ["lumberjack", "farmer"],
    feeds=[active("orchard_kingdom", 300), deed("Plant", SAP, 100)],
    mods=[M(LEAF, "Healing", "Add", 8), M(LEAF, "Charm", "Add", 20), M(TRUNK, "Sacred", "Add", 20), M(PLANT, "Growth", "Add", 10), M(NATURAL, "Fertile", "Add", 15)],
    dials=[D("GrassTint", "0x6FAE5A"), D("RainRate", 130), D("GrowthRate", 180), D("StormRate", 60)],
    rules=[
        R(P, every(100), [heal("Me", 1), modprop("Me", "Speed", "Add", 10, 120), fx("heal", "chirp")], when=[near(LEAF, 4, "Ge", 1)]),
        R(LEAF, "RandomTick", [setblock(rnear(4, GRASS), to("starwort"))], when=[near(blk("starwort"), 4, "Lt", 2)], chance=400, cap=6, regen=2),
        R(TRUNK, broken(P), [feel(ring(8, V, 8), "Anger", 15), record("tree_cut")]),
    ],
    omen="It was raining everywhere but under your trees, and under your trees it was warm.",
    omen_rules=[R(P, every(100), [fx("heal", "chirp")], when=[near(LEAF, 4, "Ge", 1)])],
    murmur="Jun hung up his axe. Says he looked at one of your trees and it looked back.")

law("fields_strike", "The Fields Went on Strike",
    "Your soil has stopped negotiating. Everything grows a third slower and yields a fifth less, a harvest leaves bare loam behind it, bramble takes a share of every row, and the only thing that still grows gladly is whatever you did not plant.",
    "Earth", "Major", 1, "strike", "leaf", ["farmer"],
    feeds=[active("tired_soil", 250), deed("Harvest", CROP, 80)], gates=[G("Harvest", CROP, 6)],
    mods=[M(blk("tilled_soil"), "Fertile", "Sub", 15), M(CROP, "Thirsty", "Add", 20), M(blk("bramble"), "Hard", "Add", 6)],
    dials=[D("GrowthRate", 70), D("DropRate", 80), D("HungerRate", 115)],
    rules=[
        R(CROP, broken(P), [setblock("Below", to("loam")), fx("crumble", "dig_soil")], when=[adjacent(blk("tilled_soil"), DOWN)], chance=6000, cap=12, regen=6),
        R(CROP, "RandomTick", [setblock("Here", to("bramble")), fx("leaves", "shiver")], when=[near(blk("bramble"), 3, "Lt", 3)], chance=300, cap=4, regen=2),
    ],
    omen="A whole row came up sideways, as if lying down in protest.",
    omen_rules=[R(CROP, broken(P), [fx("crumble", "shiver")])],
    murmur="Your hullgrain's on strike. Mine's thinking about joining. Leave a field fallow before this spreads.")

law("hive_mind", "The Bees Run the Garden",
    "The hum-bees have taken over management. Every flower in the valley is worked from dawn, crops beside blooms ripen at a run, hives drip comb, and anything that tramples a flowerbed gets seen off by a cloud with opinions.",
    "Fauna", "Major", 1, "swarm", "leaf", ["farmer"],
    feeds=[active("bees_move_in", 250), deed("Plant", ANYBLOCK, 80)], gates=[G("Plant", ANYBLOCK, 5)],
    mods=[M(FLOWER, "Charm", "Add", 20), M(CROP, "Growth", "Add", 6), M(blk("hive"), "Value", "Add", 20), M(cre("hum_bee"), "Speed", "Add", 15)],
    dials=[D("GrowthRate", 125), D("DropRate", 115)],
    rules=[
        R(FLOWER, dayphase("Dawn"), [spawn("hum_bee", 1, 3), fx("petals", "hum")], when=[near(cre("hum_bee"), 8, "Lt", 4)], chance=500, cd=200, cap=16, regen=2),
        R(blk("hive"), "RandomTick", [drop("honeycomb"), fx("glow_motes", "hum")], when=[near(FLOWER, 6, "Ge", 2)], chance=2500, cap=4, regen=1),
        R(FLOWER, touched(ANYONE), [damage("Other", 1, "Pierce"), push("Other", "Away", 20), fx("anger", "hum")], when=[near(cre("hum_bee"), 6, "Ge", 1)], cd=100),
    ],
    omen="The bees held some kind of meeting over your flowerbed, and then went back to work faster.",
    omen_rules=[R(FLOWER, "RandomTick", [fx("petals", "hum")], when=[NEAR_YOU], chance=2500)],
    murmur="Walked through your daisies and got chased to the gate. By bees. In formation.")

law("houses_grow", "Your Walls Have Taken Root",
    "Cut timber has gone back to being a tree, in place. Wooden walls put out climbing roses, anything made of wood is tougher and barely burns, fire itself is slower, and a door left shut for a week needs persuading.",
    "Flora", "Major", 2, "livingwood", "home", ["builder", "lumberjack"],
    feeds=[active("planks_remember", 250), deed("Place", WOOD, 200)], gates=[G("Place", WOOD, 20)],
    mods=[M(WOOD, "Flammable", "Sub", 15), M(WOOD, "Hard", "Add", 10), M(WOOD, "Alive", "Add", 15)],
    dials=[D("FireSpeed", 80), D("GrowthRate", 115)],
    rules=[
        R(PLANK, "RandomTick", [setblock(rnear(1, AIR), to("wallrose")), fx("leaves", "shiver")], when=[light("Ge", 10), near(blk("wallrose"), 3, "Lt", 3)], chance=300, cap=6, regen=2),
        R(blk("door"), "Used", [push("Other", "Away", 20), fx("leaves", "step_wood")], chance=2000, cd=40),
    ],
    omen="A plank in your wall has a twig on it. The twig has a bud.",
    omen_rules=[R(PLANK, touched(P), [fx("leaves", "step_wood")], chance=800)],
    murmur="Prune your house. It's shading my beans.")

# =====================================================================================================================
section("STONE AND ROAD: what digging, mining and walking grow into")

law("ground_gives", "The Ground Hands Things Up",
    "Dig anywhere now and the soil joins in. Every few spadefuls turn up a root, a bone or a pinch of something that glows, bare loam greens over within the day, and the fowl of three farms follow you in a line.",
    "Flora", "Major", 1, "bounty", "hand", ["miner", "farmer"],
    feeds=[active("stirred_earth", 250), deed("Dig", SOIL, 100)], gates=[G("Dig", SOIL, 15)],
    mods=[M(SOIL, "Fertile", "Add", 20), M(blk("loam"), "Growth", "Add", 30)],
    dials=[D("GrowthRate", 115), D("DropRate", 115)],
    rules=[
        R(SOIL, broken(P), [drop("knobroot"), fx("dust", "pickup")], chance=800, cap=3, regen=1),
        R(SOIL, broken(P), [drop("bone")], chance=400, cap=3, regen=1),
        R(SOIL, broken(P), [drop("lumen_dust"), fx("stars", "pickup")], chance=200, cap=3, regen=1),
        R(SOIL, broken(P), [emit("fresh_earth", 12)], chance=3000, cap=8, regen=6),
        R(BIRD, signal("fresh_earth"), [goal("Seek", dur=400)]),
    ],
    omen="You turned over a spadeful and there was a knobroot in it, already washed.",
    omen_rules=[R(SOIL, broken(P), [fx("stars", "chirp")], chance=2500)],
    murmur="Dig my potato patch for me, would you? Things come up for you that never come up for me.")

law("hill_shrugs", "The Hill Shrugs",
    "The rock has moved from grudge to policy. Stone comes down beside you as well as above you, every strike rings through the hill loud enough to wake what sleeps there, hard blows shatter rock to nothing, and the village feels it.",
    "Earth", "Major", 2, "collapse", "cube", ["miner"],
    feeds=[active("stone_resents", 250), deed("Dig", STONE, 100)], gates=[G("Dig", STONE, 40)],
    mods=[M(STONE, "Loud", "Add", 20), M(STONE, "Brittle", "Add", 10), M(ORE, "Hard", "Add", 10)],
    dials=[D("DarkRate", 115)],
    rules=[
        R(blk("stone"), broken(P), [setblock("Above", to("rubble")), fx("crumble", "break_stone")], when=[height("Lt", 80), adjacent(blk("stone"), UP)], chance=1000, cap=20, regen=12),
        R(blk("stone"), broken(P), [setblock(rnear(2, blk("stone")), to("rubble")), fx("crumble", "break_stone")], when=[height("Lt", 80)], chance=800, cap=12, regen=8),
        R(STONE, broken(P), [emit("hill_rings")], when=[height("Lt", 80)], chance=2500, cap=8, regen=6),
        R(DEEP, signal("hill_rings"), [goal("Seek", dur=400)]),
    ],
    omen="You set your pick down and the hill went on ringing for a while by itself.",
    omen_rules=[R(STONE, broken(P), [fx("dust", "break_stone")], when=[height("Lt", 80)], chance=4000)],
    murmur="My plates have walked to the edge of the shelf again. Dig somewhere else. Dig under Brannoc.")

law("hollow_hills", "The Hills Are Hollow and Occupied",
    "You dug so much that the dark underneath filled with tenants. Glowcaps light every fresh cut, things with too many joints walk your galleries as if they paid rent, the ground booms like a drum, and there is ore in the rubble for the brave.",
    "Fauna", "Epochal", 2, "hollow", "cube", ["miner"],
    feeds=[active("hill_shrugs", 300), deed("Dig", STONE, 100)],
    mods=[M(STONE, "Loud", "Add", 25), M(STONE, "Magic", "Add", 10), M(DEEP, "Senses", "Add", 25), M(DEEP, "Speed", "Add", 10), M(DEEP, "Fearful", "Sub", 20), M(GLOWCAP, "Glow", "Add", 20), M(ORE, "Value", "Add", 20)],
    dials=[D("DarkRate", 170), D("CreatureRate", 120), D("DropRate", 120)],
    rules=[
        R(STONE, broken(P), [setblock("Here", to("glowcap")), fx("glow_motes", "hum")], when=[height("Lt", 80), light("Le", 6)], chance=1500, cap=12, regen=6),
        R(STONE, broken(P), [spawn("stonegrub", 1, 4), fx("crumble", "squeak")], when=[height("Lt", 80), near(cre("stonegrub"), 8, "Lt", 3)], chance=300, cd=600, cap=16, regen=1),
        R(blk("rubble"), broken(P), [drop("russet"), fx("stars", "pickup")], chance=1500, cap=3, regen=1),
        R(DEEP, sees(P), [goal("Follow", dur=400)], chance=3000, cd=600),
    ],
    omen="You broke through into a gallery you never dug, with glowcaps already growing in it.",
    omen_rules=[R(STONE, broken(P), [fx("glow_motes", "hum")], when=[height("Lt", 80)], chance=3000)],
    murmur="The well answers back now. Drop a stone and something drops one in return.")

law("ore_goes_to_ground", "The Veins Run From You",
    "Ore has learned to leave. Break into a seam and half of it sinks back into plain rock before your second swing, what stays is harder to prise loose, and the smith pays through the nose for anything you do bring up.",
    "Craft", "Major", 1, "veins", "cube", ["miner"],
    feeds=[active("ore_hides", 250), deed("Harvest", ORE, 150)], gates=[G("Harvest", ORE, 3)],
    mods=[M(ORE, "Hard", "Add", 15), M(ORE, "Value", "Add", 20), M(S(IT, tag="metal"), "Value", "Add", 30)],
    rules=[
        R(ORE, broken(P), [setblock(rnear(2, S(BL, tag="ore", need=[("Value", "Ge", 20)])), to("stone")), fx("crumble", "shiver")], chance=4000, cap=6, regen=3),
        R(ORE, broken(P), [drop("lumen_dust"), fx("stars", "pickup")], chance=1500, cap=3, regen=1),
        R(ORE, hit(P), [fx("stars", "shiver")], chance=2500),
    ],
    omen="You raised your pick and the seam in front of you went dull, like a fish going under.",
    omen_rules=[R(ORE, hit(P), [fx("stars", "shiver")], chance=1500)],
    murmur="Dov wants to know if you'd mine blindfold. He thinks the ore can see you coming.")

law("roads_have_opinions", "The Roads Go Where They Like",
    "Your paths have outgrown you. They glow like rivers of lamplight after dark, carry anything on them at a run, lay themselves down ahead of a traveller, and have started arriving at places you never walked to. The valley has a spring in it.",
    "Earth", "Epochal", 2, "roadmind", "map", ["explorer"],
    feeds=[active("roads_glow", 300), deed("Walk", None, 100)], gates=[G("Walk", None, 10)],
    mods=[M(PATH, "Glow", "Add", 40), M(PATH, "Charm", "Add", 30), M(NATURAL, "Bouncy", "Add", 8), M(NATURAL, "Charm", "Add", 8), M(ANYC, "Speed", "Add", 8)],
    dials=[D("FogDensity", 70), D("MoonSize", 130), D("XpWonder", 150), D("GrassTint", "0x9DB86A")],
    rules=[
        R(PATH, touched(ANYONE), [modprop("Other", "Speed", "Add", 30, 40)], cd=20),
        R(P, every(40), [setblock(rnear(2, TURF), to("path")), fx("dust", "step_soil")], when=[near(PATH, 2, "Ge", 1), near(PATH, 2, "Lt", 8)], chance=2500, cap=16, regen=10),
        R(PATH, "RandomTick", [spread(TURF), fx("dust", "step_soil")], when=[FAR_FROM_YOU, near(PATH, 3, "Lt", 6)], chance=500, cd=20, cap=6, regen=3),
    ],
    omen="There is a path to the lake this morning. You have never walked to the lake.",
    omen_rules=[R(PATH, touched(P), [fx("glow_motes", "step_soil")], chance=1500)],
    murmur="Your road turned up at my back gate on its own. I've put a mat down.")

law("waystones_sing", "Waystones Call Each Other",
    "The old stones have started talking about you. Each hums when you are near, a touch mends you and sends you off at a run that lasts minutes, standing stones glow like banked coals, and creatures give them a wide and respectful berth.",
    "Self_", "Major", 1, "waysong", "north", ["explorer"],
    feeds=[active("waystones_wake", 250), deed("Discover", None, 200)],
    mods=[M(blk("waystone"), "Glow", "Add", 30), M(blk("waystone"), "Dread", "Add", 30), M(blk("standing_stone"), "Glow", "Add", 30), M(blk("standing_stone"), "Magic", "Add", 20)],
    dials=[D("XpWonder", 130), D("MagicStrength", 115)],
    rules=[
        R(blk("waystone"), "Used", [modprop("Other", "Speed", "Add", 40, 2400), modprop("Other", "Jump", "Add", 30, 2400), heal("Other", 10), fx("stars", "bell")], cd=1200),
        R(P, every(100), [modprop("Me", "Speed", "Add", 10, 200), fx("glow_motes", "hum")], when=[near(blk("waystone"), 8, "Ge", 1)]),
        R(blk("standing_stone"), touched(P), [fx("glow_motes", "hum"), heal("Other", 1)], cd=200),
    ],
    omen="Two waystones a mile apart hummed the same note as you walked between them.",
    omen_rules=[R(P, every(100), [fx("glow_motes", "hum")], when=[near(blk("waystone"), 8, "Ge", 1)])],
    murmur="The stone on the hill was singing last night. Your name, I think, though it has no mouth to speak of.")

law("sky_map", "The Sky Drew You a Map",
    "The stars have arranged themselves to be useful. They are three times as many and burn through cloud, the moon rises half again as large, the air is clear to the far hills, and night creatures lose their nerve under so much light.",
    "Sky", "Major", 1, "constellations", "star", ["explorer"],
    feeds=[active("stars_come_out", 250), deed("Walk", None, 100), deed("Discover", None, 150)], gates=[G("Walk", None, 8)],
    mods=[M(NIGHT, "Fearful", "Add", 20), M(DARKC, "Fearful", "Add", 20)],
    dials=[D("StarDensity", 250), D("MoonSize", 150), D("FogDensity", 60), D("DarkRate", 70)],
    rules=[
        R(P, dayphase("Moonrise"), [fx("stars", "hum")]),
        R(P, every(200), [modprop("Me", "Speed", "Add", 10, 300), fx("stars", "chirp")], when=[phase("Night")], chance=5000),
    ],
    omen="Seven stars over the Gap have lined up into something very like an arrow.",
    omen_rules=[R(P, dayphase("Moonrise"), [fx("stars", "hum")], chance=5000)],
    murmur="You can read by the stars now. Tam does. He says they're showing off for somebody.")

law("sky_follows_you", "The Sky Travels With You",
    "You have walked so far under it that the sky comes along. A second small moon keeps pace with you, the night is a deep clear blue and a little shorter, and the ground you cross keeps a trace of starlight, of magic and of goodwill.",
    "Sky", "Epochal", 2, "companion", "star", ["explorer"],
    feeds=[active("sky_map", 300), deed("Walk", None, 100), deed("Discover", None, 150)], gates=[G("Walk", None, 8)],
    mods=[M(NATURAL, "Magic", "Add", 12), M(NATURAL, "Charm", "Add", 12), M(NATURAL, "Value", "Add", 8), M(ANYC, "Curious", "Add", 12)],
    dials=[D("MoonCount", 200), D("SkyTint", "0x4F6FB5"), D("NightLength", 85), D("XpWonder", 150)],
    rules=[
        R(P, dayphase("Moonrise"), [fx("stars", "hum"), modprop("Me", "Speed", "Add", 15, 2400)]),
        R(P, every(300), [setblock(rnear(3, GRASS), to("starwort")), fx("stars", "chirp")], when=[phase("Night"), near(blk("starwort"), 4, "Lt", 2)], chance=4000, cap=4, regen=2),
        R(CURIOUS, sees(P), [goal("Follow", dur=300)], chance=1500, cd=1200),
    ],
    omen="There is a small pale light beside the moon that was over the lake when you were, and over the hill when you were.",
    omen_rules=[R(P, dayphase("Moonrise"), [fx("stars", "hum")])],
    murmur="You've a moon of your own, did you know? Little one. Follows you about like a dog. We've named it. You won't like the name.")

law("river_carries_you", "The River Does You Favours",
    "The water has taken your side. You move through it like an otter and it mends you while you do, fish crowd in to be near you, it runs farther up every bank than it used to, and things you drop near it come floating back.",
    "Self_", "Major", 1, "current", "drop", ["explorer"],
    feeds=[active("water_knows_you", 250), deed("Harvest", blk("reed"), 300), deed("Swim")],
    mods=[M(FISH, "Curious", "Add", 40), M(FISH, "Fearful", "Sub", 40), M(blk("reed"), "Growth", "Add", 20)],
    dials=[D("WaterReach", 160), D("WaterTint", "0x4FC3B0"), D("RainRate", 115)],
    rules=[
        R(blk("water"), touched(P), [modprop("Other", "Swimming", "Add", 50, 200), heal("Other", 2), emit("come_to_me", 8)], cd=60, cap=12, regen=8),
        R(ANYITEM, signal("come_to_me"), [push("Me", "Toward", 40)]),
        R(FISH, sees(P), [goal("Follow", dur=600), fx("splash", "splash")], chance=5000, cd=300),
    ],
    omen="You dropped your knife in the shallows and the current handed it back.",
    omen_rules=[R(FISH, sees(P), [goal("Follow", dur=300)], chance=2500, cd=600)],
    murmur="The river went round you yesterday. I watched it. Went round, like you were a friend it didn't want to wet.")

# =====================================================================================================================
section("FIRE: what burning grows into")

law("ash_garden", "Ash Is the Best Soil There Is",
    "Everything you burned came back louder. Ashbloom carpets the scorched ground, cinderpods sprout where logs lay, what grows in ash grows at a run, and the villagers have started asking, carefully, whether you take requests.",
    "Flora", "Major", 1, "ash", "flame", ["arsonist"],
    feeds=[active("burnt_land_remembers", 250), deed("Burn", None, 100)], gates=[G("Burn", None, 10)],
    mods=[M(blk("ash"), "Fertile", "Add", 30), M(blk("ashbloom"), "Charm", "Add", 20), M(blk("cinderpod_crop"), "Growth", "Add", 10)],
    dials=[D("GrowthRate", 125)],
    rules=[
        R(blk("ash"), "RandomTick", [setblock("Above", to("ashbloom")), fx("petals", "shiver")], when=[adjacent(AIR, UP)], chance=2500, cap=24, regen=12),
        R(blk("ash"), "RandomTick", [setblock("Above", to("cinderpod_crop"))], when=[adjacent(AIR, UP)], chance=500, cap=6, regen=3),
        R(V, sees(P), [say("do_you_take_requests")], chance=600, cd=4800),
    ],
    omen="The first flower in the burn came up grey and opened orange.",
    omen_rules=[R(blk("ash"), "RandomTick", [fx("petals", "shiver")], chance=2500)],
    murmur="That field you torched is the best-looking ground in the valley now. Brannoc is furious. Could you do his?")

law("fire_season", "The Valley Has a Fire Season",
    "Fire is weather here now. Anything that burns catches easier and burns longer, flame runs at double speed, the air is hot and brown, rain has learned to stay away, beasts bolt at the first smoke, and villagers sleep with buckets.",
    "Earth", "Epochal", 2, "fireseason", "flame", ["arsonist"],
    feeds=[active("burnt_land_remembers", 200), active("ash_garden", 300), deed("Burn", None, 150)], gates=[G("Burn", None, 10)],
    mods=[M(BURNS, "Flammable", "Add", 15), M(BURNS, "Fuel", "Add", 10), M(MEEK, "Fearful", "Add", 10)],
    dials=[D("FireSpeed", 220), D("Warmth", 140), D("RainRate", 60), D("SkyTint", "0xC98F5A")],
    rules=[
        R(DRY, "FlagSet(Burning)", [emit("smoke", 12)], chance=2500, cap=12, regen=8),
        R(MEEK, signal("smoke"), [goal("Flee", dur=600)]),
        R(V, signal("smoke"), [goal("Seek", dur=300), say("fire_fire"), feel("Here", "Fear", 8)]),
    ],
    omen="A spark from your striker travelled the length of the meadow before it went out.",
    omen_rules=[R(P, every(200), [fx("smoke", "fire")], chance=2500)],
    murmur="Sela keeps a bucket by every bed and one by the cat. We know whose summer this is.")

law("everyone_keeps_a_bucket", "Everyone Keeps a Bucket by the Bed",
    "Your fires have reorganised the village. There is a water barrel at every corner and a well where there was none, timber is limed against sparks and slower to catch, somebody follows you with a pail, and fuel costs a tenth more.",
    "Folk", "Major", 1, "firewatch", "drop", ["arsonist"],
    feeds=[active("burnt_land_remembers", 150), active("ash_garden", 150), deed("Burn", None, 60)], gates=[G("Burn", None, 8)],
    mods=[M(BUILT, "Flammable", "Sub", 10), M(blk("barrel"), "Wet", "Add", 30), M(S(IT, tag="fuel"), "Value", "Add", 15)],
    dials=[D("VillagerJoy", 90), D("TradePrice", 110), D("FireSpeed", 85)],
    rules=[
        set_down("barrel", "c_fire_barrels", 12, "Noon", 3000),
        set_down("well", "c_fire_wells", 2, "Dawn", 2500, "place_stone"),
        R(V, sees(P), [goal("Follow", dur=400), say("just_in_case")], chance=3000, cd=1800),
    ],
    omen="Brannoc has painted a white line round his barn and stands on it whenever you pass.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=200)], chance=2500, cd=1800)],
    murmur="That's my bucket and I'll thank you not to look at it. It's for you. In the sense of being because of you.")

law("sun_went_red", "The Sun Went Red and Stayed",
    "You put so much smoke up that the sky kept it for good. The sun is a red coin, noon looks like dusk, ash falls most evenings and lies grey on every roof, the stars are gone, crops sulk in the dim, and nobody hangs washing out.",
    "Sky", "Epochal", 2, "redsun", "sun", ["arsonist"],
    feeds=[active("sky_keeps_smoke", 300), deed("Burn", None, 100)],
    dials=[D("SkyTint", "0xB5523A"), D("StarDensity", 25), D("GrowthRate", 80), D("GrassTint", "0x8A8F7A")],
    mods=[M(PLANT, "Charm", "Sub", 8)],
    rules=[
        R(P, dayphase("Dusk"), [weather_fx("Ash", 3600), record("ashfall")], chance=6000, cd=6000, cap=64, regen=1),
        R(WALL, "RandomTick", [setblock("Above", to("ash"))], when=[weather("Ash"), adjacent(AIR, UP), near(blk("ash"), 2, "Lt", 2)], chance=300, cap=8, regen=4),
        R(V, dayphase("Noon"), [say("is_it_evening_already")], chance=1500),
    ],
    omen="At noon the sun was the colour of a hearth going out, and you could look straight at it.",
    omen_rules=[R(P, dayphase("Noon"), [fx("smoke", "wind")])],
    murmur="The hens have gone to roost at midday three days running. They think it's night. So do I, mostly.")

law("things_fall_apart", "Built Things Give Up Around You",
    "You have wrecked enough of what people made that the rest has lost heart. Slam a door and a window cracks, built things come apart easier under any hand and weather half again as fast, and villagers hide the good crockery when you call.",
    "Earth", "Minor", 1, "vandal", "hammer", ["arsonist", "brute"],
    feeds=[deed("Break", BUILT, 300), deed("Burn", BUILT, 150)],
    mods=[M(BUILT, "Hard", "Sub", 6), M(GLASS, "Brittle", "Add", 20)],
    dials=[D("DecayRate", 150), D("VillagerJoy", 92)],
    rules=[
        R(blk("door"), "Used", [brk(rnear(3, GLASS), False), fx("crumble", "break_stone")], chance=1500, cd=100, cap=4, regen=2),
        R(V, sees(P), [say("mind_the_crockery"), feel("Here", "Fear", 3)], chance=800, cd=4800),
    ],
    omen="You shut a door, not hard, and a pane across the room cracked corner to corner.",
    omen_rules=[R(blk("door"), "Used", [fx("crumble", "shiver")], chance=2500)],
    murmur="I've put the good plates in the cellar. No offence. Well. Some offence.")

# =====================================================================================================================
section("SKY: lamps, sleep and the long afternoon")

law("lamps_draw_the_night", "Your Lights Draw a Crowd",
    "You lit so much of the dark that it came to look. Moths gather thick at every lamp, night creatures circle the edge of the glow without the nerve to cross it, and villagers have started leaving a candle out to be like you.",
    "Sky", "Minor", 1, "lamps", "sun", ["miner", "builder"],
    feeds=[deed("Place", LAMP, 1000)], gates=[G("Place", LAMP, 3)],
    mods=[M(LAMP, "Charm", "Add", 20), M(NIGHT, "Fearful", "Add", 15)],
    dials=[D("DarkRate", 85)],
    rules=[
        R(LAMP, dayphase("Night"), [spawn("lanternmoth", 1, 3), fx("glow_motes", "flap")], when=[near(cre("lanternmoth"), 8, "Lt", 2)], chance=150, cd=200, cap=16, regen=2),
        R(DARKC, sees(P), [goal("Flee", dur=200)], when=[light("Ge", 8)], cd=200),
        set_down("candle", "c_window_candles", 12, "Dusk", 2500, "place_wood"),
    ],
    omen="There is a ring of moths round your torch and a ring of eyes round the moths.",
    omen_rules=[R(LAMP, dayphase("Night"), [fx("glow_motes", "flap")], chance=300)],
    murmur="I put a candle in the window like yours. Three moths and a gloamer came. The gloamer just looked.")

law("valley_never_sleeps", "Nobody Remembers Real Dark",
    "Between your lamps and the village's, night never quite falls. The stars are washed out to a third, dark things come half as often and sulk at the edges, the village stays up talking till midnight, and moths have become a kind of weather.",
    "Sky", "Major", 2, "lamplight", "sun", ["miner", "builder"],
    feeds=[active("lamps_draw_the_night", 250), deed("Place", LAMP, 1000)], gates=[G("Place", LAMP, 3)],
    mods=[M(LAMP, "Value", "Add", 10), M(LAMP, "Charm", "Add", 15), M(INSECT, "Curious", "Add", 20)],
    dials=[D("StarDensity", 35), D("DarkRate", 50), D("GossipSpeed", 130), D("NightLength", 90)],
    rules=[
        R(LAMP, dayphase("Night"), [spawn("lanternmoth", 1, 3), fx("glow_motes", "flap")], when=[near(cre("lanternmoth"), 8, "Lt", 4)], chance=300, cd=200, cap=16, regen=2),
        R(V, dayphase("Night"), [goal("Talk", "Me", 1200), feel("Here", "Joy", 4)], chance=3000),
        set_down("paper_lantern", "c_street_lanterns", 12, "Dusk", 2500, "place_wood"),
    ],
    omen="At midnight you could count the stars on two hands, and read a book by the street.",
    omen_rules=[R(V, dayphase("Night"), [goal("Talk", "Me", 600)], chance=1000)],
    murmur="Pip asked me what the dark was. I said go and look, and he came back and said there wasn't any.")

law("endless_afternoon", "It Is Always About Four O'Clock",
    "The sun took such a liking to your hours that it stopped hurrying. Days run two thirds longer in honey-coloured light, everything green grows at a gallop, the things of the dark hardly get a turn, and villagers nap in doorways unashamed.",
    "Sky", "Epochal", 2, "afternoon", "sun", ["farmer", "hermit"],
    feeds=[active("sun_lingers", 300), deed("Sleep", None, 250)],
    mods=[M(PLANT, "Growth", "Add", 10), M(NIGHT, "Fearful", "Add", 20), M(PLANT, "Sunfed", "Sub", 5)],
    dials=[D("DayLength", 170), D("GrowthRate", 170), D("SkyTint", "0xF2C879"), D("DarkRate", 50)],
    rules=[
        R(V, dayphase("Noon"), [goal("Sleep", "Me", 600), feel("Here", "Joy", 4)], chance=3000),
        R(BIRD, dayphase("Dusk"), [fx("petals", "bird")]),
    ],
    omen="The shadows stopped getting longer at about four and stayed there till you were ready.",
    omen_rules=[R(V, dayphase("Noon"), [goal("Sleep", "Me", 300)], chance=1000)],
    murmur="I've stopped winding the clock. It's four. It was four at lunch and it'll be four at supper.")

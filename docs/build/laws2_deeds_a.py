"""deeds.ron, part 1: what staying put, standing still and looking away grow into; then hunters and herders."""
from laws_dsl import *


def set_down(block, ctr, total, at_phase="Noon", chance=2500, sound="place_wood"):
    """A villager sets `block` down on soft ground cover beside them, at most `total` times in the world."""
    return R(V, dayphase(at_phase), [setblock(rnear(3, COVER), to(block)), count(ctr), fx("dust", sound)],
             when=[counter(ctr, "Lt", total), near(blk(block), 6, "Lt", 1), near(COVER, 3, "Ge", 1)], chance=chance, cap=2, regen=1)


def bloom(flower, every_t=200, chance=4000, density=2, when=()):
    """Tall grass beside you turns into `flower`, thinly: visible within seconds wherever you stand."""
    return R(P, every(every_t), [setblock(rnear(3, GRASS), to(flower)), fx("petals", "chirp")], when=[near(blk(flower), 4, "Lt", density), *when], chance=chance, cap=4, regen=2)


# =====================================================================================================================
section("ABSENCE: what the far country, the village, the night and your own house do when you never go")

law("beyond_the_hills", "The Far Country Stopped Waiting",
    "Out past where you ever go, the land rearranged itself. Fog stands on the hills like a wall, beasts born out there come a size too big and wander in to look at you, and the horizon is a colour it never was.",
    "Sky", "Major", 2, "horizon", "fog", ["anyone"],
    feeds=[active("edges_go_strange", 250), neglect("far", None, 200)],
    mods=[M(GRAZER, "Size", "Add", 8), M(HUNTER, "Size", "Add", 8), M(NATURAL, "Loud", "Add", 12)],
    dials=[D("FogDensity", 170), D("CreatureRate", 150), D("SkyTint", "0xB7A9C9"), D("Warmth", 90)],
    rules=[
        R(ANYC, "Born", [modprop("Me", "Size", "Add", 20, 0), modprop("Me", "Curious", "Add", 20, 0)], when=[FAR_FROM_YOU], chance=4000),
        R(CURIOUS, sees(P), [goal("Seek", dur=200), fx("dust", "squeak")], chance=1500, cd=1200),
    ],
    omen="The fog on the far hills did not lift today, and something tall moved in it.",
    omen_rules=[R(P, dayphase("Dawn"), [fx("glow_motes", "wind")])],
    murmur="I walked to the ridge and the next valley was the wrong shape. I came home. You should try going out some time.")

law("the_map_gives_up", "The Map Gave Up",
    "You stayed put so long that everywhere else moved on. The grass is a different green and the water a different blue, the ground hums underfoot and is worth carrying home, storms run along it, and anything green grows as it pleases.",
    "Self_", "Epochal", 2, "map", "map", ["anyone"],
    feeds=[active("beyond_the_hills", 300), neglect("far", None, 300)],
    mods=[M(NATURAL, "Loud", "Add", 25), M(NATURAL, "Value", "Add", 25), M(NATURAL, "Conductive", "Add", 25), M(NATURAL, "Magic", "Add", 25), M(PLANT, "Growth", "Add", 10)],
    dials=[D("GrassTint", "0x6FA58F"), D("WaterTint", "0x3F8C9C"), D("CreatureRate", 180), D("GrowthRate", 150)],
    rules=[
        bloom("starwort", 300, 5000, 2),
        R(P, dayphase("Dawn"), [spawn("cloudhull", 1, 8), fx("glow_motes", "wind")], when=[near(cre("cloudhull"), 8, "Lt", 1)], chance=2500, cd=200, cap=16, regen=1),
        R(V, sees(P), [say("which_way_is_the_lake")], chance=600, cd=4800),
    ],
    omen="A trader's map of the valley has your house on it and nothing else it would swear to.",
    omen_rules=[R(P, every(300), [fx("glow_motes", "hum")], chance=3000)],
    murmur="Don't ask me the way to the lake. It was east last month. I'd take a packed lunch.")

law("weather_from_elsewhere", "Weather From Somewhere Else",
    "The far country sends its weather over. Rain comes half again as often and storms more than that, the air has a chill that belongs to other hills, and the clouds arrive already in a mood.",
    "Sky", "Major", 2, "weather", "storm", ["anyone"],
    feeds=[active("edges_go_strange", 150), active("beyond_the_hills", 200), neglect("far", None, 100)],
    dials=[D("RainRate", 160), D("StormRate", 170), D("Warmth", 85), D("FogDensity", 130)],
    rules=[
        R(P, "Weather(Storm)", [fx("shock", "thunder")]),
        R(V, "Weather(Rain)", [goal("Return", "Me", 400), say("that_is_not_our_rain")], chance=3000),
    ],
    omen="A cloud came over the ridge against the wind and rained on one field only.",
    omen_rules=[R(P, "Weather(Rain)", [fx("splash", "wind")])],
    murmur="That's not our rain. Ours comes from the west and apologises.")

law("giants_come_down", "The Big Ones Came Down to Look",
    "With nobody out there to mind them, the giants have started visiting. Something enormous crosses the skyline most mornings, every beast is bigger and less shy, and the village has shored up its walls and counts its children at dusk.",
    "Earth", "Major", 2, "giants", "paw", ["anyone"],
    feeds=[active("beyond_the_hills", 200), active("the_map_gives_up", 200), neglect("far", None, 60)],
    mods=[M(ANYC, "Size", "Add", 6), M(ANYC, "Fearful", "Sub", 15), M(GIANT, "Curious", "Add", 30), M(GIANT, "Speed", "Add", 10), M(BUILT, "Armor", "Add", 12), M(BUILT, "Hard", "Add", 6)],
    dials=[D("PredatorRate", 120)],
    rules=[
        R(P, dayphase("Dawn"), [spawn("thunderhoof", 1, 8), fx("dust", "growl")], when=[near(cre("thunderhoof"), 8, "Lt", 1)], chance=3000, cd=200, cap=16, regen=1),
        R(V, dayphase("Dusk"), [goal("Return", "Me", 600), feel("Here", "Fear", 5)], chance=6000),
        R(GIANT, sees(P), [goal("Seek", dur=300)], chance=2500, cd=1200),
    ],
    omen="Footprints by the river this morning, each one the size of a cart.",
    omen_rules=[R(P, dayphase("Dawn"), [fx("dust", "growl")], chance=5000)],
    murmur="Something leaned on the barn last night. Not hard. Just to see if it would hold.")

law("seeds_from_elsewhere", "Seeds Blew In From Elsewhere",
    "Flowers nobody planted come up wherever you linger: chimeblooms that ring in a breeze, starwort that glows after dark, honeywort the bees fight over. The bees approve. The villagers are less sure.",
    "Flora", "Minor", 2, "wildflowers", "leaf", ["anyone"],
    feeds=[neglect("far", None, 150), active("edges_go_strange", 100)],
    mods=[M(FLOWER, "Charm", "Add", 15)],
    rules=[bloom("chimebloom", 200, 4000, 2), bloom("starwort", 300, 3000, 2, [phase("Night")]), bloom("honeywort", 400, 2500, 2)],
    omen="A flower you cannot name is growing by your door. It rings, faintly, when the wind is right.",
    omen_rules=[R(P, every(300), [fx("petals", "chirp")], chance=3000)],
    murmur="What is that blue thing in my cabbages? It hums at me. Did you bring it?")

law("village_moves_on", "{V} Is Its Own Country Now",
    "They gave up waiting for you and founded something. There are banners on the green, a toll at every stall, twice the gossip and none of it about you, and a great deal of civic pride. You are welcome as a foreigner, at foreigner prices.",
    "Folk", "Epochal", 2, "nation", "people", ["anyone"],
    feeds=[active("village_forgets_you", 300), neglect("folk", None, 200)],
    mods=[M(BUILT, "Value", "Add", 15), M(BUILT, "Hard", "Add", 8), M(BUILT, "Charm", "Add", 10), M(S(BL, tag="banner"), "Charm", "Add", 20)],
    dials=[D("TradePrice", 180), D("VillagerJoy", 135), D("GossipSpeed", 180), D("BuildCopy", 50)],
    rules=[
        set_down("banner_gold", "c_banners", 12, "Noon", 3000, "place_wood"),
        set_down("bunting", "c_bunting", 8, "Dawn", 2500, "place_wood"),
        R(V, sees(P), [goal("Guard", dur=200), say("papers_please")], chance=2500, cd=3000),
        R(V, dayphase("Dawn"), [goal("Gather", "Me", 600), fx("ripple", "bell")], chance=5000),
    ],
    omen="There is a flag on the bell tower. Nobody asked you what should be on it.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100)], chance=1500, cd=3000)],
    murmur="We voted. You weren't here, so we counted you as against.")

law("holidays_without_you", "They Made Up Holidays Without You",
    "Left to itself, the village invented a calendar. Every few days is a feast of something: lanterns strung over the street at dusk, dancing in the square, and a firm belief that it has always been done this way.",
    "Faith", "Major", 2, "calendar", "bell", ["anyone"],
    feeds=[active("village_carries_on", 150), active("village_forgets_you", 200), neglect("folk", None, 100)],
    mods=[M(blk("paper_lantern"), "Charm", "Add", 30), M(blk("paper_lantern"), "Sacred", "Add", 20)],
    dials=[D("VillagerJoy", 125), D("GossipSpeed", 130)],
    rules=[
        set_down("paper_lantern", "c_festival_lamps", 16, "Dusk", 3000, "place_wood"),
        R(V, dayphase("Dusk"), [emit("feast_day"), fx("confetti", "bell")], chance=2000, cap=4, regen=1),
        R(V, signal("feast_day"), [goal("Gather", dur=800), feel("Here", "Joy", 10)]),
        R(V, sees(P), [say("happy_lantern_eve")], chance=800, cd=4800),
    ],
    omen="Paper lanterns over the square, and nobody can tell you what the feast is for.",
    omen_rules=[R(V, dayphase("Dusk"), [fx("confetti", "bell")], chance=1000)],
    murmur="It's Lantern Eve. It has always been Lantern Eve. Since about a fortnight ago.")

law("the_long_dark", "The Night Belongs to Something Else",
    "You gave the dark up, and it was taken. Nights last half again as long under a slate sky, a lamp lights barely its own bracket, and what walks out there is tall, bold and no longer bothers to hide. Dawn feels like being let out.",
    "Sky", "Epochal", 2, "longdark", "moon", ["hermit"],
    feeds=[active("dark_thickens", 300), neglect("night", None, 100)],
    mods=[M(LAMP, "Glow", "Sub", 12), M(DARKC, "Size", "Add", 15), M(DARKC, "Speed", "Add", 15), M(DARKC, "Fearful", "Sub", 30), M(NATURAL, "Dread", "Add", 10)],
    dials=[D("NightLength", 160), D("DarkRate", 200), D("SkyTint", "0x4A5568"), D("StarDensity", 40)],
    rules=[
        R(DARKC, sees(P), [goal("Follow", dur=600)], when=[light("Le", 6)], chance=5000, cd=600),
        R(blk("door"), dayphase("Night"), [fx("dust", "hit")], chance=2500),
        R(V, dayphase("Dusk"), [goal("Return", "Me", 2400), feel("Here", "Fear", 6)]),
        R(P, dayphase("Dawn"), [heal("Me", 2), fx("glow_motes", "bird")]),
    ],
    omen="Your torch burned all night and lit nothing past the doorstep.",
    omen_rules=[R(blk("door"), dayphase("Night"), [fx("dust", "hit")], chance=1000)],
    murmur="We bar the doors at dusk now and we don't sing. Whatever you were hiding from is real, thanks to you.")

law("home_goes_wild", "Your House Is a Ruin People Visit",
    "The home you left has finished going back. Flowers come up through the floor, a family of rootnoses has the cupboards, boards creak everywhere and weather twice as fast, and village children dare each other to touch your door.",
    "Flora", "Major", 1, "ruin", "home", ["explorer"],
    feeds=[active("home_reclaimed", 250), neglect("home", None, 150)],
    mods=[M(BUILT, "Loud", "Add", 10), M(S(BL, tag="vine"), "Growth", "Add", 20)],
    dials=[D("DecayRate", 180), D("GrowthRate", 120)],
    rules=[
        R(WALL, "RandomTick", [setblock("Above", to("daisy")), fx("petals", "shiver")], when=[no(near(PERSON, 8, "Ge", 1)), near(blk("bedroll"), 8, "Ge", 1), near(FLOWER, 3, "Lt", 3), adjacent(AIR, UP)], chance=400, cap=6, regen=2),
        R(blk("bedroll"), dayphase("Dusk"), [spawn("rootnose", 1, 4), fx("dust", "squeak")], when=[no(near(PERSON, 8, "Ge", 1)), near(cre("rootnose"), 8, "Lt", 3)], chance=2500, cd=200, cap=16, regen=1),
        R(V, sees(P), [say("your_house_is_haunted")], chance=600, cd=4800),
    ],
    omen="There is a daisy growing through your floorboards, and somebody has watered it.",
    omen_rules=[R(blk("bedroll"), dayphase("Dusk"), [fx("petals", "shiver")], when=[FAR_FROM_YOU])],
    murmur="The little ones call your place the Haunted House. Nothing haunts it but longears. Come home.")

law("overrun", "The Valley Belongs to the {ss}",
    "Nobody checked the {ss}, so they took over. They breed at twice the pace, travel in mobs, have grown bold enough to shoulder you off a path, and strip any field or larder they can get into.",
    "Fauna", "Major", 1, "plague", "paw", ["idler"],
    feeds=[active("unwatched_multiply", 250), neglect("wild", EDIBLE, 150)],
    mods=[M(B, "Breeds", "Add", 40), M(B, "Social", "Add", 30), M(B, "Fearful", "Sub", 40), M(B, "Size", "Add", 5), M(B, "Hunger", "Add", 20)],
    dials=[D("CreatureRate", 130)],
    rules=[
        R(B, "RandomTick", [brk(rnear(4, CROP), False), fx("leaves", "eat")], when=[near(CROP, 6, "Ge", 1), FAR_FROM_YOU], chance=2500, cap=8, regen=2),
        R(B, touched(P), [push("Other", "Away", 30), fx("dust", "squeak")], cd=60),
        R(B, sees(FOOD), [goal("Take", dur=200)], cd=400),
        R(B, sees(P), [goal("Seek", dur=100)], chance=2500, cd=600),
    ],
    omen="You counted the {ss} on the hill and ran out of fingers, then toes, then hill.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=100)], chance=2500, cd=600)],
    murmur="There are {ss} in the bakery again. Not hiding. Queueing.")

law("field_goes_to_forest", "Your Field Is a Wood Now",
    "The plot you abandoned skipped meadow and went straight to forest. Saplings stand in the old furrows and grow at double speed, poppies mark where the rows were, and the deer use what is left of your fence as a scratching post.",
    "Earth", "Major", 1, "rewild", "leaf", ["idler", "farmer"],
    feeds=[active("weeds_win", 250), neglect("crops", None, 150)],
    mods=[M(SAP, "Growth", "Add", 25), M(blk("poppy"), "Charm", "Add", 20)],
    dials=[D("GrowthRate", 130)],
    rules=[
        R(GRASS, "RandomTick", [setblock("Here", to("paleleaf_sapling")), fx("leaves", "shiver")], when=[FAR_FROM_YOU, near(blk("poppy"), 4, "Ge", 1), near(SAP, 4, "Lt", 2)], chance=400, cap=6, regen=2),
        R(S(CR, tag="grazer"), sees(P), [goal("Graze", "Me", 300)], chance=1500, cd=1200),
    ],
    omen="A sapling is standing in your third furrow as if it had every right.",
    omen_rules=[R(GRASS, "RandomTick", [fx("leaves", "shiver")], when=[near(blk("poppy"), 4, "Ge", 1)], chance=1500)],
    murmur="I'd offer to help you clear that field, but I think it's listed as woodland now.")

# =====================================================================================================================
section("STILLNESS: what the valley does with someone who does not move")

law("moss_takes_you", "You Are Part of the Furniture",
    "Stand around long enough and the valley starts using you. Moss comes up thick wherever you stop, wrens nest within arm's reach, plants crowd in half again as fast, and villagers set things down beside you as they would by a post.",
    "Self_", "Major", 1, "roots", "hourglass", ["idler"],
    feeds=[active("still_as_a_stone", 250), deed("Idle", None, 150)], gates=[G("Idle", None, 5)],
    mods=[M(PLANT, "Growth", "Add", 10), M(PLANT, "Charm", "Add", 10), M(BIRD, "Tameable", "Add", 30), M(BIRD, "Fearful", "Sub", 30)],
    dials=[D("GrowthRate", 160), D("DecayRate", 130), D("CreatureRate", 115)],
    rules=[
        R(P, every(200), [setblock(rnear(3, GRASS), to("moss")), fx("leaves", "shiver")], when=[near(MOSS, 3, "Lt", 6)], chance=5000, cap=4, regen=2),
        R(P, every(600), [spawn("dawnwren", 1, 3), fx("petals", "bird")], when=[near(cre("dawnwren"), 8, "Lt", 3)], chance=2500, cd=600, cap=16, regen=1),
        R(V, sees(P), [goal("Seek", dur=200), drop("candle"), fx("hearts", "voice_mid")], chance=600, cd=4800, cap=3, regen=1),
    ],
    omen="A wren has started a nest in the crook of your elbow. It looks at you as if you were late.",
    omen_rules=[R(BIRD, sees(P), [goal("Seek", dur=200)], chance=1500, cd=1200)],
    murmur="Mind if I hang my coat on you? Only you've been there since the thaw.")

law("valley_dreams_you", "The Valley Grew Around You",
    "You have stood so still for so long that the valley counts you as a hill. Nothing wild runs from you or bites you, the grass has gone a deep summer green and mends whoever lies in it, and everything grows at three times the pace.",
    "Self_", "Epochal", 1, "dreaming", "leaf", ["idler"],
    feeds=[active("moss_takes_you", 300), deed("Idle", None, 200)], gates=[G("Idle", None, 5)],
    mods=[M(ANYC, "Fearful", "Sub", 25), M(ANYC, "Aggressive", "Sub", 20), M(ANYC, "Curious", "Add", 20), M(PLANT, "Healing", "Add", 6), M(PLANT, "Charm", "Add", 15), M(NATURAL, "Fertile", "Add", 15)],
    dials=[D("GrowthRate", 250), D("GrassTint", "0x4F9A52"), D("HungerRate", 60), D("FogDensity", 140)],
    rules=[
        R(P, every(100), [heal("Me", 1), fx("heal", "hum")], when=[near(PLANT, 2, "Ge", 1)]),
        R(GRAZER, sees(P), [goal("Graze", "Other", 600)], chance=3000, cd=1200),
        bloom("daisy", 200, 5000, 3), bloom("bluebell", 300, 4000, 3),
    ],
    omen="A branchdeer lay down against your leg and went to sleep. You have not moved since.",
    omen_rules=[R(GRAZER, sees(P), [goal("Seek", dur=200)], chance=1500, cd=1200)],
    murmur="The children think you're a statue of somebody important. I've stopped correcting them.")

law("time_pools", "Time Pools Where You Stand",
    "The days have slowed down to wait for you. Morning lasts till what used to be evening and the night after it is just as long, the moon comes up enormous, and the sky has gone the colour of late afternoon and stays that way.",
    "Sky", "Epochal", 2, "time", "clock", ["idler"],
    feeds=[active("moss_takes_you", 200), active("valley_dreams_you", 200), deed("Idle", None, 100)], gates=[G("Idle", None, 5)],
    dials=[D("DayLength", 180), D("NightLength", 180), D("MoonSize", 220), D("SkyTint", "0xE8B678")],
    rules=[
        R(V, dayphase("Noon"), [say("is_it_still_morning"), goal("Sleep", "Me", 400)], chance=2500),
        R(P, dayphase("Moonrise"), [fx("stars", "hum")]),
    ],
    omen="The sun reached noon and stayed there long enough for the baker to remark on it.",
    omen_rules=[R(V, dayphase("Noon"), [say("is_it_still_morning")], chance=1500)],
    murmur="Is it still morning? It's been morning since I got up, and I got up twice.")

law("offerings_to_the_still_one", "They Leave Things at Your Feet",
    "You stand there so reliably that the village treats you as a landmark with opinions. People stop to tell you their troubles, leave a candle or a crust at your feet, and plant poppies round where you stand.",
    "Folk", "Minor", 1, "offerings", "heart", ["idler"],
    feeds=[deed("Idle", None, 80), active("unwatched_grows", 60), active("still_as_a_stone", 100)], gates=[G("Idle", None, 4)],
    mods=[M(blk("candle"), "Sacred", "Add", 20)],
    dials=[D("VillagerJoy", 108)],
    rules=[
        R(V, sees(P), [goal("Seek", dur=200), drop("bread"), fx("hearts", "voice_mid")], chance=800, cd=3600, cap=3, regen=1),
        R(V, sees(P), [goal("Talk", dur=300), say("telling_you_my_troubles")], chance=500, cd=4800),
        R(V, dayphase("Noon"), [setblock(rnear(3, GRASS), to("poppy")), fx("petals", "voice_mid")], when=[NEAR_YOU, near(blk("poppy"), 4, "Lt", 3)], chance=3000, cap=4, regen=1),
    ],
    omen="Someone left a heel of bread and a candle by your boots, the way you would at a shrine.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=100)], chance=600, cd=3600)],
    murmur="I tell you things because you don't interrupt. Don't spoil it.")

law("saint_of_standing_still", "The Saint of Standing Still",
    "It is official: you are holy, on the grounds that you never do anything. They carved a statue of you that is hard to tell from the original, they bow as they pass, quarrels are settled by your silence, and the village is calmer for it.",
    "Faith", "Major", 2, "stillsaint", "temple", ["idler"],
    feeds=[active("offerings_to_the_still_one", 250), deed("Idle", None, 100)], gates=[G("Idle", None, 5)],
    mods=[M(blk("statue"), "Sacred", "Add", 40), M(blk("statue"), "Charm", "Add", 20)],
    dials=[D("VillagerJoy", 130), D("GossipSpeed", 70), D("TradePrice", 85)],
    rules=[
        set_down("statue", "c_statues", 2, "Noon", 2500, "place_stone"),
        R(V, sees(P), [goal("Worship", dur=200), fx("glow_motes", "hum")], chance=3000, cd=2400),
        R(V, dayphase("Dusk"), [goal("Gather", "Me", 600), feel("Here", "Joy", 6)], chance=4000),
    ],
    omen="A villager is chipping at a block of stone and glancing up at you between blows.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100), fx("glow_motes", "hum")], chance=1500, cd=2400)],
    murmur="We brought the boundary quarrel to you on Tuesday. You said nothing. Very wise. We've split the field.")

law("statues_at_noon", "Everyone Stands Still at Noon",
    "The children started it as a game about you, and it stuck. On the stroke of noon the whole village stops where it is and holds the pose for as long as it can bear, then gets on with the day feeling oddly rested. Visitors find it unnerving.",
    "Folk", "Major", 1, "stillgame", "people", ["idler"],
    feeds=[active("still_as_a_stone", 150), active("moss_takes_you", 200), deed("Idle", None, 80)], gates=[G("Idle", None, 4)],
    mods=[M(blk("statue"), "Charm", "Add", 20), M(blk("statue"), "Value", "Add", 15)],
    dials=[D("VillagerJoy", 118), D("HungerRate", 90), D("GossipSpeed", 85)],
    rules=[
        R(V, dayphase("Noon"), [goal("Idle", "Me", 400), fx("stars", "bell")]),
        R(V, sees(P), [goal("Idle", "Me", 100), say("am_i_doing_it_right")], chance=1500, cd=2400),
    ],
    omen="Pip stood beside you without moving for a full minute, then fell over laughing.",
    omen_rules=[R(V, sees(P), [goal("Idle", "Me", 60)], chance=800, cd=2400)],
    murmur="Am I doing it right? You have to not blink. Hesk blinked. Hesk always blinks.")

law("green_tide", "The Green Came In Like a Tide",
    "With you standing still at the middle of it, everything green has crept inward. Clover and springmoss carpet the ground where you wait, roses climb any wall you lean on, rain comes a fifth oftener, and growing things look their best.",
    "Flora", "Major", 1, "greentide", "leaf", ["idler"],
    feeds=[active("unwatched_grows", 150), active("still_as_a_stone", 150), deed("Idle", None, 100)], gates=[G("Idle", None, 4)],
    mods=[M(PLANT, "Charm", "Add", 10), M(PLANT, "Alive", "Add", 10), M(FLOWER, "Value", "Add", 10)],
    dials=[D("GrowthRate", 140), D("RainRate", 120)],
    rules=[
        R(P, every(200), [setblock(rnear(3, GRASS), to("clovermat")), fx("leaves", "shiver")], when=[near(blk("clovermat"), 3, "Lt", 4)], chance=4000, cap=4, regen=2),
        R(P, every(300), [setblock(rnear(3, GRASS), to("springmoss")), fx("leaves", "shiver")], when=[near(blk("springmoss"), 3, "Lt", 3)], chance=3000, cap=4, regen=2),
        R(P, every(400), [setblock(rnear(2, AIR), to("wallrose")), fx("petals", "shiver")], when=[near(WALL, 2, "Ge", 1), near(blk("wallrose"), 3, "Lt", 3)], chance=3000, cap=4, regen=2),
    ],
    omen="The clover has grown in a ring around you, a hand's width from your boots, as if out of politeness.",
    omen_rules=[R(P, every(300), [fx("leaves", "shiver")], chance=3000)],
    murmur="There's a rose up my wall that wasn't there Monday. It's coming from your direction. Everything is.")

law("pilgrims_come", "People Walk Days to See You Not Move",
    "Your stillness has become famous. The village is a place of pilgrimage with banners and lanterns for the occasion, strangers' offerings pile up, everything costs a third less in the general goodwill, and news travels at a run.",
    "Faith", "Epochal", 2, "pilgrims", "temple", ["idler"],
    feeds=[active("offerings_to_the_still_one", 250), active("saint_of_standing_still", 250), deed("Idle", None, 100)], gates=[G("Idle", None, 5)],
    mods=[M(BUILT, "Charm", "Add", 10), M(BUILT, "Sacred", "Add", 8), M(S(BL, tag="banner"), "Charm", "Add", 20)],
    dials=[D("TradePrice", 66), D("GossipSpeed", 170), D("VillagerJoy", 125), D("XpWonder", 170)],
    rules=[
        set_down("banner_white", "c_pilgrim_banners", 12, "Dawn", 3000),
        set_down("paper_lantern", "c_pilgrim_lanterns", 12, "Dusk", 3000),
        R(V, sees(P), [goal("Seek", dur=300), drop("honeycomb"), fx("hearts", "voice_high")], chance=500, cd=4800, cap=3, regen=1),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 800), say("there_they_are"), fx("ripple", "bell")], chance=5000),
    ],
    omen="A stranger with dust to the knees stood in front of you for an hour, wept a little, and left a coin.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=200)], chance=1500, cd=2400)],
    murmur="Mind the queue. They've come from past the Gap to watch you stand. I've been selling them buns.")

# =====================================================================================================================
section("BLOOD: where hunting, herding and killing end up")

law("wolves_at_the_door", "The {ss} Came for You",
    "The {ss} stopped waiting for you to come to them. They gather outside wherever you sleep, follow you by day in plain sight, attack in twos at any hour and fear nothing you carry. The village blames you, correctly.",
    "Fauna", "Epochal", 2, "siege", "paw", ["hunter"],
    feeds=[active("pack_remembers", 300), deed("Kill", PRED, 60)],
    mods=[M(B, "Fearful", "Sub", 20), M(B, "Speed", "Add", 10), M(B, "Strength", "Add", 15), M(B, "Size", "Add", 8), M(B, "Breeds", "Add", 15)],
    dials=[D("PredatorRate", 160), D("DarkRate", 130), D("VillagerJoy", 85)],
    rules=[
        R(B, sees(P), [goal("Follow", dur=1200)], when=[no(near(B, 8, "Ge", 2))], cd=300),
        R(B, sees(P), [goal("Attack", dur=400), fx("anger", "growl")], when=[near(B, 8, "Ge", 2)], cd=200),
        R(blk("bedroll"), dayphase("Night"), [spawn("bind", 1, 6), fx("anger", "howl")], when=[near(B, 8, "Lt", 3)], chance=2500, cd=200, cap=16, regen=1),
        R(V, sees(P), [say("you_brought_them_here"), feel("Here", "Anger", 5)], chance=1500, cd=3600),
    ],
    omen="Paw prints in a ring around where you slept. They did not come closer. Yet.",
    omen_rules=[R(B, dayphase("Night"), [fx("glow_motes", "howl")], chance=5000)],
    murmur="They sit on the hill and look at your roof. All night. What did you do to them?")

law("the_wild_goes_quiet", "You Will Not See a {s} Again",
    "The {ss} have finished with you. They live where you are not, move only when you sleep, and can hear a bowstring from the next hill. Hunters come home empty, their meat costs a fortune, and the meadows look wrong without them.",
    "Fauna", "Epochal", 2, "vanishing", "eye", ["hunter"],
    feeds=[active("herd_posts_sentries", 300), deed("Kill", PREY, 60)],
    mods=[M(B, "Stealth", "Add", 50), M(B, "Nocturnal", "Add", 50), M(B, "Senses", "Add", 30), M(B, "Speed", "Add", 15), M(B, "Breeds", "Sub", 10), M(S(IT, tag="meat"), "Value", "Add", 30)],
    dials=[D("TradePrice", 115), D("CreatureRate", 85)],
    rules=[
        R(B, sees(P), [goal("Flee", dur=900), modprop("Me", "Stealth", "Add", 30, 300)], cd=100),
        R(B, "Born", ["Consume"], when=[NEAR_YOU]),
        R(V, sees(P), [say("no_meat_today")], chance=600, cd=4800),
    ],
    omen="The meadow where the {ss} grazed is empty at noon, and has been all week.",
    omen_rules=[R(B, sees(P), [goal("Flee", dur=600)], chance=6000, cd=200)],
    murmur="Hesk hasn't brought a {s} home in a month. He says they've gone. I say they've gone from you.")

law("pen_stands_empty", "No {s} Will Stand in Your Pen",
    "Tame {ss} have decided that fences are how it starts. They jump them at night and knock a rail out for the others, will not breed where they can be counted, and bolt at the sight of you, taking the neighbours' animals along.",
    "Fauna", "Major", 2, "livestock", "paw", ["hunter"],
    feeds=[active("butchers_shadow", 250), deed("Kill", LIVESTOCK, 60)],  # a tag, not Tameable: butchers_shadow lowers that
   
    mods=[M(B, "Tameable", "Sub", 30), M(B, "Jump", "Add", 30), M(B, "Speed", "Add", 15), M(B, "Breeds", "Sub", 15)],
    rules=[
        R(B, dayphase("Night"), [goal("Wander", "Me", 2400), brk(rnear(2, blk("fence")), True), fx("crumble", "squeak")], when=[near(blk("fence"), 4, "Ge", 1)], chance=800, cap=4, regen=1),
        R(B, sees(P), [goal("Flee", dur=600), emit("herd_alarm")], cd=300, cap=8, regen=6),
        R(LIVESTOCK, signal("herd_alarm"), [goal("Flee", dur=600)]),
    ],
    omen="A fence rail was down this morning, pushed out from the inside.",
    omen_rules=[R(B, dayphase("Night"), [fx("dust", "squeak")], when=[near(blk("fence"), 4, "Ge", 1)], chance=3000)],
    murmur="Your {ss} went over my wall last night and took two of mine with them. Like a jailbreak.")

law("crows_keep_score", "Something Follows Your Kills",
    "You kill so often that the scavengers made you their calendar. Storks wheel over you wherever you go, every carcass is picked clean before you turn round, meat spoils faster, and predators are thicker on the ground than ever.",
    "Sky", "Major", 2, "scavengers", "eye", ["hunter"],
    feeds=[active("carrion_calls", 250), deed("Kill", ANYC, 50)], gates=[G("Kill", ANYC, 2)],
    mods=[M(SCAVENGER, "Curious", "Add", 30), M(SCAVENGER, "Senses", "Add", 30), M(SCAVENGER, "Fearful", "Sub", 20), M(S(IT, tag="meat"), "Decay", "Add", 15)],
    dials=[D("PredatorRate", 150), D("DropRate", 85)],
    rules=[
        R(EDIBLE, died(P), [emit("carcass"), spawn("mournstork", 1, 8), fx("dust", "flap")], when=[near(cre("mournstork"), 8, "Lt", 2)], chance=3000, cd=200, cap=16, regen=2),
        R(SCAVENGER, signal("carcass"), [goal("Seek", dur=600)]),
        R(SCAVENGER, sees(P), [goal("Follow", dur=600)], chance=2000, cd=1200),
    ],
    omen="Three storks on the fence, watching your hands. They were there before you drew the knife.",
    omen_rules=[R(SCAVENGER, sees(P), [goal("Follow", dur=300)], chance=1000, cd=1200)],
    murmur="You can find you from two valleys off. Just look for the birds.")

law("valley_flinches", "The Valley Flinches When You Pass",
    "Enough blood, yours or anyone's, and the place itself gets jumpy. Birdsong stops where you walk, every small animal is quicker to bolt, the light has a bruised look, and children are called indoors by people who could not say why.",
    "Self_", "Major", 2, "dread", "warn", ["hunter", "brute"],
    feeds=[deed("Kill", ANYC, 25), deed("Hurt", V, 150), deed("Steal", None, 60), deed("Die", None, 60), active("carrion_calls", 80), active("doors_close", 150), active("bolted_doors", 100)],
    mods=[M(ANYC, "Fearful", "Add", 12), M(ANYC, "Senses", "Add", 8), M(NATURAL, "Dread", "Add", 8)],
    dials=[D("SkyTint", "0x8C7F8A"), D("VillagerJoy", 88), D("FogDensity", 120), D("DarkRate", 120)],
    rules=[
        R(P, every(100), [emit("hush", 12)], cap=12, regen=8),
        R(BIRD, signal("hush"), [goal("Flee", dur=200)]),
        R(V, sees(P), [feel("Here", "Fear", 6), goal("Return", "Me", 200)], chance=2000, cd=2400),
    ],
    omen="The birds stopped singing when you came over the rise, and started again behind you.",
    omen_rules=[R(BIRD, sees(P), [goal("Flee", dur=100)], chance=3000, cd=600)],
    murmur="It goes quiet when you come. Not us. Everything.")

law("valley_holds_its_breath", "Everything Is Afraid of You",
    "You have hurt enough of the valley that the rest has drawn conclusions. Animals see you coming from farther off and are gone, plants grow grudgingly, the sky is the colour of a held breath, villagers whisper, and it is very, very quiet.",
    "Sky", "Epochal", 2, "hush", "warn", ["hunter", "brute"],
    feeds=[active("valley_flinches", 300), deed("Hurt", V, 100), deed("Kill", ANYC, 20), deed("Steal", None, 60)],
    mods=[M(ANYC, "Fearful", "Add", 20), M(ANYC, "Senses", "Add", 15), M(ANYC, "Stealth", "Add", 10), M(NATURAL, "Dread", "Add", 12)],
    dials=[D("SkyTint", "0x6E7480"), D("GrowthRate", 80), D("CreatureRate", 75), D("GossipSpeed", 60)],
    rules=[
        R(MEEK, sees(P), [goal("Flee", dur=900)], cd=200),
        R(P, every(100), [emit("hush", 16)], cap=12, regen=8),
        R(BIRD, signal("hush"), [goal("Flee", dur=400)]),
        R(V, sees(P), [goal("Return", "Me", 400), feel("Here", "Fear", 10)], chance=5000, cd=1200),
    ],
    omen="You stopped walking and could hear nothing at all. Not a bird, not a leaf, not the river.",
    omen_rules=[R(MEEK, sees(P), [goal("Flee", dur=300)], chance=5000, cd=300)],
    murmur="We keep our voices down now. Habit. It started with you and nobody remembers when to stop.")

law("peaceable_kingdom", "The {ss} Are Your People",
    "The {ss} have adopted you outright. Wild ones walk up to be named, a herd forms wherever you stop, they stand between you and anything with teeth, they multiply where you live, and the village has stopped calling this normal.",
    "Fauna", "Epochal", 2, "kinship", "heart", ["tamer"],
    feeds=[active("you_have_a_following", 300), deed("Feed", ANYC, 100), deed("Tame", ANYC, 60)],
    mods=[M(B, "Tameable", "Add", 40), M(B, "Breeds", "Add", 25), M(B, "Strength", "Add", 15), M(B, "Armor", "Add", 10), M(B, "Aging", "Sub", 20)],
    dials=[D("CreatureRate", 120), D("VillagerJoy", 110), D("PredatorRate", 80)],
    rules=[
        R(B, sees(P), [goal("Follow", dur=1200), fx("hearts", "squeak")], cd=300),
        R(B, sees(FIERCE), [goal("Attack", dur=300), emit("rally", 12)], when=[NEAR_YOU], cd=300, cap=8, regen=6),
        R(B, signal("rally"), [goal("Seek", dur=300)]),
        R(B, dayphase("Dawn"), [spawn("same", 1, 4, True), fx("hearts", "squeak")], when=[NEAR_YOU, near(B, 8, "Lt", 6)], chance=2500, cd=200, cap=16, regen=1),
    ],
    omen="A wild {s} walked out of the trees, sat down in front of you and waited to be introduced.",
    omen_rules=[R(B, sees(P), [goal("Seek", dur=300), fx("hearts", "squeak")], chance=3000, cd=600)],
    murmur="Your {ss} were in the square again, standing in a ring, facing out. Guarding it. From what, I didn't ask.")

law("born_in_the_saddle", "Anything With a Back Will Carry You",
    "You have ridden so much that beasts read it on you. Mounts tame at a touch, run a fifth faster under you, come looking for you at dawn from two fields off, and creatures that were never meant to be ridden look at you as if considering it.",
    "Fauna", "Minor", 1, "riding", "paw", ["tamer", "explorer"],
    feeds=[deed("Tame", MOUNT, 300), deed("Feed", MOUNT, 150), deed("Tame", ANYC, 15)],
    mods=[M(MOUNT, "Tameable", "Add", 30), M(MOUNT, "Speed", "Add", 15), M(MOUNT, "Jump", "Add", 15), M(MOUNT, "Fearful", "Sub", 20), M(GRAZER, "Tameable", "Add", 10)],
    rules=[
        R(MOUNT, dayphase("Dawn"), [goal("Seek", "Owner", 1200), fx("hearts", "squeak")], when=[OWNED]),
        R(MOUNT, sees(P), [goal("Follow", dur=400)], when=[no(OWNED)], chance=1500, cd=1200),
        R(GRAZER, sees(P), [goal("Guard", dur=100)], chance=800, cd=2400),
    ],
    omen="A galehorn you have never met knelt as you walked past, then looked embarrassed.",
    omen_rules=[R(MOUNT, sees(P), [goal("Guard", dur=100)], chance=2000, cd=1200)],
    murmur="My plodder watched you ride by and has been sulking since. He wants to know what you've got that I haven't.")

law("giant_killer", "The {ss} Remember Who Felled One",
    "You brought down a {s}, and nothing that size forgets. The rest keep to high ground and watch you from ridgelines, lesser beasts scatter at your smell, the village drinks to you nightly, and a bone of the thing is worth a house.",
    "Fauna", "Major", 2, "giantsbane", "shield", ["hunter"],
    feeds=[deed("Kill", GIANT, 400)],
    mods=[M(B, "Fearful", "Add", 40), M(B, "Senses", "Add", 30), M(MEEK, "Fearful", "Add", 10), M(S(IT, id="bone"), "Value", "Add", 30)],
    dials=[D("VillagerJoy", 120), D("PredatorRate", 85), D("XpWonder", 130)],
    rules=[
        R(B, sees(P), [goal("Guard", dur=200)], chance=5000, cd=600),
        R(B, sees(P), [goal("Flee", dur=900)], when=[holding("Other", WEAPON)], cd=300),
        R(V, sees(P), [say("the_giant_killer"), feel("Here", "Awe", 8)], chance=2000, cd=3600),
    ],
    omen="A {s} stood on the ridge at dawn looking down at where the other one fell, and then at you.",
    omen_rules=[R(B, sees(P), [goal("Guard", dur=200)], chance=3000, cd=600)],
    murmur="That's the one who killed the {s}. No, don't wave. Just let them eat in peace.")

law("the_sea_withholds", "The {ss} Told the Whole Sea",
    "Word of your nets has gone down the coast. {Ss} school a mile out and deeper than a line reaches, everything with fins has learned from them, the big things that eat them come inshore hungry, and the fisher took up carpentry.",
    "Fauna", "Major", 1, "depths", "drop", ["hunter", "explorer"],
    feeds=[active("waters_empty", 250), deed("Kill", FISH, 80)], gates=[G("Kill", BANY, 3)],
    mods=[M(B, "Stealth", "Add", 30), M(B, "Speed", "Add", 15), M(FISH, "Fearful", "Add", 20), M(S(CR, tag="fish", need=[("Aggressive", "Ge", 30)]), "Aggressive", "Add", 15), M(S(IT, id="raw_fish"), "Value", "Add", 30)],
    dials=[D("PredatorRate", 120), D("WaterTint", "0x2F5F7A")],
    rules=[
        R(FISH, sees(P), [goal("Flee", dur=600), fx("splash", "splash")], cd=200),
        R(B, "Born", ["Consume"], when=[height("Ge", 90)]),
        R(V, sees(P), [say("no_fish_today")], chance=500, cd=4800),
    ],
    omen="The water off the rock is clear to the bottom and there is nothing in it at all.",
    omen_rules=[R(FISH, sees(P), [goal("Flee", dur=300)], chance=5000, cd=200)],
    murmur="I've hung my rod over the door as an ornament. Thought you'd like to know why.")

"""deeds.ron, part 3: the village, the workshop, magic, made things and yourself."""
from laws_dsl import *
from laws2_deeds_a import bloom, set_down

SHINY = S(IT, need=[("Value", "Ge", 20)])

# =====================================================================================================================
section("VILLAGE: what blows, thefts, gifts, trade and building grow into")

law("village_at_war", "{V} Is at War With You",
    "They have stopped hiding and started organising. A watch stands at every corner, the bell rings the moment you are seen, the bold ones come at you together, braziers burn along the street, and no price will buy you a crust.",
    "Folk", "Epochal", 1, "war", "shield", ["brute"],
    feeds=[active("doors_close", 300), deed("Hurt", V, 100)],
    mods=[M(BUILT, "Armor", "Add", 15), M(BUILT, "Hard", "Add", 8), M(blk("door"), "Hard", "Add", 30), M(blk("brazier"), "Dread", "Add", 20)],
    dials=[D("TradePrice", 300), D("VillagerJoy", 75), D("GossipSpeed", 160)],
    rules=[
        R(V, sees(P), [goal("Attack", dur=300), emit("to_arms"), fx("anger", "voice_low")], when=[health("Me", "Ge", 50)], cd=300, cap=12, regen=8),
        R(V, sees(P), [goal("Flee", dur=300)], when=[health("Me", "Lt", 50)], cd=300),
        R(V, signal("to_arms"), [goal("Seek", dur=300), feel("Here", "Anger", 10)]),
        R(blk("bell"), signal("to_arms"), [fx("ripple", "bell")], cd=200),
        set_down("brazier", "c_braziers", 8, "Dusk", 3000, "place_stone"),
        R(blk("door"), "Used", [push("Other", "Away", 60), fx("dust", "deny")], when=[near(V, 6, "Ge", 1)], cd=20),
    ],
    omen="A watchman on the bell tower followed you with his eyes from one end of the street to the other.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=200), feel("Here", "Anger", 4)], chance=3000, cd=600)],
    murmur="This is the last time I talk to you. Dov's handing out pitchforks.")

law("nailed_down", "Everything Is Nailed Down",
    "You stole enough that the village rebuilt itself around it. Crates bite, there is a strongbox behind every stall, someone follows you from the moment you arrive, prices carry a thief's surcharge, and boundary stones mark every cabbage.",
    "Folk", "Major", 1, "locks", "lock", ["liar", "brute"],
    feeds=[active("oathstones", 250), deed("Steal", None, 150)], gates=[G("Steal", None, 1)],
    mods=[M(blk("crate"), "Hard", "Add", 30), M(blk("crate"), "Armor", "Add", 30), M(S(BL, tag="market"), "Hard", "Add", 20)],
    dials=[D("TradePrice", 150), D("VillagerJoy", 90), D("GossipSpeed", 130)],
    rules=[
        R(blk("crate"), "Used", [damage("Other", 2, "Pierce"), push("Other", "Away", 30), emit("thief_alarm", 12), fx("anger", "bell")], when=[near(V, 8, "Ge", 1)], cd=100, cap=8, regen=4),
        R(V, signal("thief_alarm"), [goal("Seek", dur=300), feel("Here", "Anger", 8)]),
        R(V, sees(P), [goal("Follow", dur=600)], chance=5000, cd=600),
        set_down("strongbox", "c_strongboxes", 4, "Noon", 2500, "place_stone"),
        set_down("boundary_stone", "c_oathstones", 12, "Dusk", 2500, "place_stone"),
    ],
    omen="The baker counted the loaves when you came in, and again, out loud, when you left.",
    omen_rules=[R(V, sees(P), [goal("Follow", dur=200)], chance=2500, cd=600)],
    murmur="Wessa's chained her scales to the stall and the stall to the well. She says you know why.")

law("thieves_weather", "Nothing Stays Where It Was Put",
    "You took so much for so long that owning things stopped working. Dropped things skitter off on their own, curious beasts carry away whatever shines, tools go missing from benches, everyone blames you, and prices assume the worst.",
    "Craft", "Epochal", 2, "theft", "key", ["liar", "brute"],
    feeds=[active("nailed_down", 300), deed("Steal", None, 200)],
    mods=[M(SHINY, "Levity", "Add", 10), M(SHINY, "Value", "Add", 20), M(CURIOUS, "Smart", "Add", 20), M(CURIOUS, "Stealth", "Add", 20), M(S(BL, need=[("Value", "Ge", 20)]), "Value", "Add", 15)],
    dials=[D("TradePrice", 170), D("VillagerJoy", 80), D("DropRate", 80), D("GossipSpeed", 150)],
    rules=[
        R(P, every(60), [emit("skitter", 8)], when=[near(ANYITEM, 6, "Ge", 1)], cap=20, regen=12),
        R(ANYITEM, signal("skitter"), [push("Me", "Away", 40)]),
        R(CURIOUS, sees(SHINY), [goal("Take", dur=300)], cd=300),
        R(V, sees(P), [say("where_is_my_hammer"), feel("Here", "Anger", 4)], chance=1500, cd=3600),
    ],
    omen="You set a coin on the table, looked away, and it was at the far end when you looked back.",
    omen_rules=[R(P, every(200), [fx("fizzle", "pickup")], when=[near(ANYITEM, 6, "Ge", 1)])],
    murmur="My hat's gone, my hoe's gone, and the cat looks shifty. I don't say it was you. I say it started with you.")

law("skipping_rhyme", "There Is a Skipping Rhyme About You",
    "The village children made up a rhyme about what you did, and everyone knows it. It is chanted at the noon gathering, chalked on a board in the square with a fair likeness, repeated at twice the speed of gossip, and it scans annoyingly well.",
    "Folk", "Major", 1, "rhyme", "speech", ["brute", "liar"],
    feeds=[active("doors_close", 200), active("nailed_down", 200), deed("Hurt", V, 60), deed("Steal", None, 60)],
    mods=[M(blk("notice_board"), "Dread", "Add", 20)],
    dials=[D("GossipSpeed", 190), D("VillagerJoy", 105)],
    rules=[
        R(V, sees(P), [say("the_rhyme_about_you"), fx("confetti", "voice_high")], chance=3000, cd=1800),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 600), say("the_rhyme_about_you")], chance=5000),
        set_down("notice_board", "c_wanted_boards", 3, "Noon", 3000),
    ],
    omen="Two small girls with a rope stopped chanting when you came round the corner, and started again when you had passed.",
    omen_rules=[R(V, sees(P), [say("the_rhyme_about_you")], chance=800, cd=3600)],
    murmur="One for the miller and two for his teeth, three for... no, I shouldn't. The children sing it. It's catchy, is all.")

law("standing_fair", "The Fair Never Packs Up",
    "Your trading turned the square into a permanent fair. There is bunting over every stall and a sack of something by every door, prices are down by a third, gossip runs at double speed between the counters, and nobody goes home before dusk.",
    "Craft", "Major", 1, "fair", "people", ["trader"],
    feeds=[active("market_day", 250), deed("Trade", None, 200)], gates=[G("Trade", None, 2)],
    mods=[M(S(BL, tag="market"), "Charm", "Add", 30), M(BUILT, "Charm", "Add", 8), M(S(IT, tag="treasure"), "Value", "Add", 15)],
    dials=[D("TradePrice", 70), D("GossipSpeed", 180), D("VillagerJoy", 120), D("DropRate", 110)],
    rules=[
        set_down("bunting", "c_fair_bunting", 12, "Noon", 3000, "place_wood"),
        set_down("grain_sack", "c_fair_sacks", 8, "Dawn", 2500, "place_wood"),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 2400), fx("confetti", "bell")]),
        R(V, sees(P), [goal("Seek", dur=200), say("care_to_trade")], chance=1500, cd=2400),
    ],
    omen="Someone has built a second stall next to the first, and is arguing with it over prices.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=100), say("care_to_trade")], chance=800, cd=3600)],
    murmur="We don't take the awnings down any more. You'd only be back by breakfast with something to swap.")

law("feast_calendar", "There Is Always a Feast On",
    "Your generosity got out of hand and became a calendar. Somebody calls a feast every other day, tables stay out on the green, people compete to leave food on your step, hunger comes slowly to everyone, and prices fell by a third.",
    "Faith", "Major", 1, "feasts", "heart", ["trader"],
    feeds=[active("gift_circle", 250), deed("Give", None, 150)], gates=[G("Give", None, 2)],
    mods=[M(FOOD, "Value", "Sub", 10), M(blk("table"), "Charm", "Add", 30)],
    dials=[D("TradePrice", 70), D("VillagerJoy", 135), D("HungerRate", 75), D("GossipSpeed", 120)],
    rules=[
        set_down("table", "c_feast_tables", 6, "Noon", 2500, "place_wood"),
        R(V, dayphase("Noon"), [emit("feast"), fx("confetti", "bell")], chance=1500, cap=4, regen=1),
        R(V, signal("feast"), [goal("Gather", dur=800), feel("Here", "Joy", 12)]),
        R(V, sees(P), [goal("Seek", dur=200), drop("stew"), fx("hearts", "voice_high")], chance=500, cd=4800, cap=3, regen=1),
    ],
    omen="There is a table on the green that nobody remembers carrying out, laid for one more than the village.",
    omen_rules=[R(V, sees(P), [feel("Here", "Joy", 5), fx("hearts", "voice_mid")], chance=1500, cd=2400)],
    murmur="It's the Feast of the Second Loaf. You started it, by giving Maro the first one. Sit down.")

law("everyone_knows_everything", "Everyone Knows Everything at Once",
    "The village has become one long sentence. A thing said at the well is known at the forge before the echo dies, four times faster than gossip used to run, crowds form at a word, every wall has ears, and they will believe anything by teatime.",
    "Folk", "Epochal", 2, "hivemind", "speech", ["prophet", "liar"],
    feeds=[active("rumour_mill", 300), deed("Claim", None, 100), deed("Talk", None, 60)],
    mods=[M(blk("notice_board"), "Charm", "Add", 40), M(blk("bell"), "Charm", "Add", 20), M(BUILT, "Loud", "Add", 10), M(BUILT, "Charm", "Add", 8)],
    dials=[D("GossipSpeed", 400), D("VillagerJoy", 90), D("TradePrice", 110), D("XpWonder", 130)],
    rules=[
        R(V, sees(V), [goal("Talk", dur=200)], cd=600),
        R(V, sees(P), [emit("crowd", 12), say("have_you_heard")], chance=1500, cd=2400, cap=6, regen=4),
        R(V, signal("crowd"), [goal("Gather", dur=400), feel("Here", "Curiosity", 8)]),
        set_down("notice_board", "c_notice_boards", 4, "Noon", 2500, "place_wood"),
    ],
    omen="You sneezed by the well and three people at the far end of the village said bless you.",
    omen_rules=[R(V, sees(V), [goal("Talk", dur=100)], chance=3000, cd=1200)],
    murmur="Don't tell me. I know. Everyone knows. We knew before you'd finished doing it.")

law("town_in_your_image", "The Village Rebuilt Itself Your Way",
    "They stopped copying your house and started replacing theirs. Whatever you build with is the only fashionable thing to build with, lamp posts and signposts go up along your routes, and anything built is worth more for looking like yours.",
    "Folk", "Major", 1, "townplan", "hammer", ["builder"],
    feeds=[active("village_copies_you", 250), deed("Place", ANYBLOCK, 60)], gates=[G("Place", ANYBLOCK, 30)],
    mods=[M(BUILT, "Value", "Add", 15), M(BUILT, "Charm", "Add", 10)],
    dials=[D("BuildCopy", 250), D("VillagerJoy", 115), D("TradePrice", 90)],
    rules=[
        set_down("lamp_post", "c_lamp_posts", 8, "Dusk", 2500, "place_stone"),
        set_down("signpost", "c_signposts", 6, "Noon", 2500, "place_wood"),
        R(ANYBLOCK, "Placed", [emit("look_at_this", 12), fx("dust", "place_wood")], when=[near(V, 8, "Ge", 1)], chance=4000, cd=300, cap=6, regen=4),
        R(V, signal("look_at_this"), [goal("Seek", dur=300), feel("Here", "Joy", 5)]),
    ],
    omen="Kessa pulled down her own porch this morning and is putting it back up the way you would.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=100), feel("Here", "Curiosity", 4)], chance=1500, cd=2400)],
    murmur="We've a street now. It's named after whatever you built at the end of it. We weren't sure what that was.")

law("city_of_you", "A Town Stands Where the Village Was",
    "You built so much that the place tipped over into being a town. Everything built is tougher, dearer and louder underfoot, streets are lit from dusk, the square is never empty, and the wild keeps well away from so much stone and lamplight.",
    "Earth", "Epochal", 2, "city", "home", ["builder"],
    feeds=[active("town_in_your_image", 300), deed("Place", ANYBLOCK, 80)], gates=[G("Place", ANYBLOCK, 30)],
    mods=[M(BUILT, "Armor", "Add", 15), M(BUILT, "Hard", "Add", 10), M(BUILT, "Value", "Add", 20), M(BUILT, "Loud", "Add", 10), M(BUILT, "Dread", "Add", 10)],
    dials=[D("BuildCopy", 300), D("CreatureRate", 70), D("DarkRate", 60), D("GossipSpeed", 150)],
    rules=[
        set_down("lamp_post", "c_lamp_posts", 24, "Dusk", 4000, "place_stone"),
        set_down("stone_tiles", "c_paving", 24, "Noon", 3000, "place_stone"),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 1200), fx("ripple", "bell")], chance=6000),
        R(MEEK, sees(V), [goal("Flee", dur=300)], cd=300),
    ],
    omen="A stranger asked you the way to the market, in a place that last month did not have one.",
    omen_rules=[R(V, dayphase("Noon"), [fx("ripple", "bell")], chance=1500)],
    murmur="Odra wants to be called Mayor. We're letting her, since you're busy.")

# =====================================================================================================================
section("WORKSHOP: hoards, trades, machines and kitchens")

law("hoard_hums", "Your Hoard Has a Pull",
    "You own so much that it has started collecting on its own. Anything dropped near your crates slides to them at a run, magpie-minded beasts bring you oddments and take others, and everything of value is worth a little more for being wanted.",
    "Craft", "Major", 2, "hoard", "pack", ["builder"],
    feeds=[active("things_want_owners", 250), deed("Place", blk("crate"), 4000), deed("Craft", None, 40)], gates=[G("Place", blk("crate"), 1)],
    mods=[M(SHINY, "Value", "Add", 15), M(blk("crate"), "Charm", "Add", 30), M(CURIOUS, "Curious", "Add", 20), M(S(BL, need=[("Value", "Ge", 20)]), "Value", "Add", 10)],
    dials=[D("DropRate", 110)],
    rules=[
        R(blk("crate"), every(20), [emit("come_home", 8)], when=[near(ANYITEM, 8, "Ge", 1)], cap=30, regen=30),
        R(ANYITEM, signal("come_home"), [push("Me", "Toward", 60)]),
        R(CURIOUS, sees(P), [goal("Seek", dur=200), drop("feather"), fx("stars", "squeak")], chance=500, cd=4800, cap=2, regen=1),
        R(CURIOUS, sees(SHINY), [goal("Take", dur=200)], cd=600),
    ],
    omen="A button you lost last week came rolling up the path on its edge and tapped the crate.",
    omen_rules=[R(blk("crate"), every(100), [fx("stars", "pickup")], when=[near(ANYITEM, 8, "Ge", 1)])],
    murmur="I dropped a nail in my own yard and watched it leave. It went to yours. I want it back.")

law("trade_school", "{V} Is Famous for Its {ss}",
    "The whole village makes {ss} now and has opinions about yours. They pile up by every door, there is a noon lesson in the square, they fetch half what they did, and strangers come a long way to buy one and correct your technique.",
    "Craft", "Major", 1, "craftschool", "hammer", ["builder", "trader"],
    feeds=[active("guild_of_copies", 250), deed("Craft", ANYITEM, 100)], gates=[G("Craft", BANY, 5)],
    mods=[M(BI, "Value", "Sub", 25), M(BI, "Charm", "Add", 20)],
    dials=[D("TradePrice", 90), D("GossipSpeed", 120), D("VillagerJoy", 110)],
    rules=[
        R(V, dayphase("Noon"), [goal("Work", "Me", 600), drop("bind"), fx("dust", "craft")], chance=3000, cap=4, regen=1),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 600)], chance=3000),
        R(V, sees(P), [goal("Seek", dur=200), say("youre_holding_it_wrong")], when=[holding("Other", BI)], chance=4000, cd=2400),
    ],
    omen="Pip has set up a stall selling {ss}. They are not good. He has sold nine.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=100)], when=[holding("Other", BI)], chance=3000, cd=2400)],
    murmur="You hold your {s} wrong, you know. We've all agreed. There's a lesson at noon if you'd like to learn.")

law("machines_get_ideas", "Your Machines Have Ideas",
    "Build enough contraptions and they start improving on the design. Levers get nudged when nobody is near, lamps come on at dusk unasked, every machine is worth more for it, and the villagers have begun addressing the mill wheel as 'sir'.",
    "Craft", "Minor", 1, "machines", "hammer", ["tinkerer", "builder"],
    feeds=[deed("Place", MACHINE, 1500), deed("Craft", None, 4)], gates=[G("Place", MACHINE, 2)],
    mods=[M(MACHINE, "Charm", "Add", 15), M(MACHINE, "Value", "Add", 15), M(MACHINE, "Magic", "Add", 10)],
    rules=[
        R(blk("glim_lamp"), dayphase("Dusk"), [setblock("Here", to("glim_lamp_lit")), fx("spark", "click")]),
        R(blk("hand_lever"), "RandomTick", [setblock("Here", to("hand_lever_on")), fx("spark", "click")], when=[FAR_FROM_YOU], chance=1500, cap=4, regen=2),
        R(MACHINE, touched(P), [fx("spark", "hum")], chance=1500),
        R(V, dayphase("Noon"), [say("morning_sir")], when=[near(MACHINE, 8, "Ge", 1)], chance=3000),
    ],
    omen="A lever you left down was up this morning, and the lamp it works was on.",
    omen_rules=[R(MACHINE, touched(P), [fx("spark", "hum")], chance=800)],
    murmur="Your wheel turned to look at me. I know it's a wheel. I said good morning anyway.")

law("the_valley_ticks", "The Valley Runs on Clockwork",
    "Your machines set the pace now. The village gathers on the stroke of noon, clocks and chimes hang where there were none, metal carries a spark farther, storms come oftener to feed the spires, and nobody has been late for anything in weeks.",
    "Craft", "Major", 2, "clockwork", "clock", ["tinkerer", "builder"],
    feeds=[active("machines_get_ideas", 250), deed("Place", MACHINE, 1500), deed("Craft", None, 4)], gates=[G("Place", MACHINE, 2)],
    mods=[M(MACHINE, "Conductive", "Add", 20), M(MACHINE, "Hard", "Add", 15), M(METAL, "Conductive", "Add", 10), M(METAL, "Value", "Add", 10)],
    dials=[D("StormRate", 130), D("MagicStrength", 110), D("BuildCopy", 130)],
    rules=[
        set_down("clock", "c_clocks", 4, "Noon", 2500, "place_wood"),
        set_down("wind_chime", "c_chimes", 8, "Dawn", 2500, "place_wood"),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 600), fx("ripple", "bell")]),
        R(METAL, "RandomTick", [setflag("Here", "Charged"), fx("spark", "click")], when=[weather("Storm"), near(MACHINE, 6, "Ge", 1)], chance=2000, cap=12, regen=6),
    ],
    omen="Every door in the village opened at the same moment this morning, and everyone looked surprised.",
    omen_rules=[R(V, dayphase("Noon"), [fx("ripple", "bell")], chance=2500)],
    murmur="I woke at six. I always wake at six now. I didn't use to wake at anything.")

law("kitchen_smells", "Your Cooking Draws a Crowd",
    "Word got round about your kitchen. Villagers find reasons to pass at mealtimes, animals queue at a polite distance, anything fit to eat is worth more at market, and whoever is near when you sit down remembers it fondly.",
    "Folk", "Minor", 1, "kitchen", "heart", ["hermit", "farmer"],
    feeds=[deed("Craft", FOOD, 150), deed("Eat", None, 300)], gates=[G("Eat", None, 1)],
    mods=[M(FOOD, "Charm", "Add", 15), M(FOOD, "Value", "Add", 10), M(blk("hearth"), "Charm", "Add", 30)],
    dials=[D("VillagerJoy", 110), D("HungerRate", 95)],
    rules=[
        R(P, ate(S()), [emit("dinner_bell"), fx("hearts", "eat")], cd=200, cap=8, regen=4),
        R(V, signal("dinner_bell"), [goal("Seek", dur=300), say("is_that_stew"), feel("Here", "Joy", 5)]),
        R(CURIOUS, signal("dinner_bell"), [goal("Seek", dur=300)]),
    ],
    omen="You lifted a lid and a face appeared at the window, sniffing.",
    omen_rules=[R(P, ate(S()), [fx("hearts", "eat")])],
    murmur="I was just passing. At supper time. Again. Is that stew?")

law("iron_stomach", "You Could Eat a Fence Post",
    "Your gut has stopped distinguishing. Raw, spoiled or strange, it all goes down and does you good, timber is technically food, hunger takes twice as long to arrive, every meal knits a wound, and grazers follow you about, taking notes.",
    "Self_", "Major", 1, "feasting", "heart", ["hermit"],
    feeds=[active("you_are_what_you_eat", 250), deed("Eat", None, 1000)], gates=[G("Eat", None, 1)],
    mods=[M(FOOD, "Healing", "Add", 8), M(S(IT, tag="raw"), "Edible", "Add", 15), M(FOOD, "Toxic", "Sub", 30), M(GRAZER, "Curious", "Add", 25), M(WOOD, "Edible", "Add", 10)],
    dials=[D("HungerRate", 60)],
    rules=[
        R(P, ate(S()), [heal("Me", 4), modprop("Me", "Strength", "Add", 10, 600), fx("heal", "eat")], cd=100),
        R(GRAZER, sees(P), [goal("Follow", dur=300)], chance=1500, cd=1200),
    ],
    omen="You ate something off the floor of the barn out of curiosity, and felt better for it.",
    omen_rules=[R(P, ate(S()), [fx("heal", "eat")])],
    murmur="Was that a pine cone? No, don't tell me. Just leave the fence alone.")

# =====================================================================================================================
section("STRANGE: spells, made things, ruins and the dead")

law("wild_air", "The Air Is Thin With Spells",
    "You have cast so much that magic no longer needs you to start it. Spells land half again as hard and slip twice as often, spiritcaps ring every place you practise, the ground holds a charge, and sparks crawl over metal when you walk past.",
    "Craft", "Major", 2, "wildair", "wand", ["wizard"],
    feeds=[active("spell_scars", 250), deed("Cast", None, 100), deed("Miscast", None, 150)], gates=[G("Cast", None, 5)],
    mods=[M(NATURAL, "Magic", "Add", 15), M(METAL, "Conductive", "Add", 10), M(GLOWCAP, "Magic", "Add", 30), M(ANYITEM, "Levity", "Add", 8)],
    dials=[D("MagicStrength", 140), D("MiscastRate", 180), D("StarDensity", 130), D("XpWonder", 130)],
    rules=[
        R(S(SP), "Used", [setblock(rnear(4, GRASS), to("spiritcap")), fx("glow_motes", "cast")], chance=2000, cap=10, regen=4),
        R(S(SP), "Used", [fx("shock", "shiver")]),
        R(P, every(200), [setflag(rnear(3, METAL), "Charged"), fx("spark", "click")], when=[near(METAL, 3, "Ge", 1)], chance=2500, cap=6, regen=4),
    ],
    omen="You cast nothing, and the candle went out anyway, and lit again.",
    omen_rules=[R(S(SP), "Used", [fx("shock", "shiver")], chance=5000)],
    murmur="The kettle sings before it's on the fire now. I blame whoever keeps doing magic at it.")

law("spells_cast_themselves", "The Valley Casts Without You",
    "Magic has gone feral. Fog rolls in on a word nobody said, the grass is the colour of a spell going off, loose things drift before they fall, everything weighs a seventh less, and everyone has a story about the day their soup stirred itself.",
    "Craft", "Epochal", 2, "selfcast", "rune", ["wizard"],
    feeds=[active("wild_air", 300), deed("Cast", None, 100)],
    mods=[M(NATURAL, "Magic", "Add", 20), M(NATURAL, "Levity", "Add", 6), M(ANYITEM, "Levity", "Add", 15), M(ANYC, "Magic", "Add", 15)],
    dials=[D("MagicStrength", 170), D("MiscastRate", 220), D("GrassTint", "0x8FA3D9"), D("Gravity", 85)],
    rules=[
        R(P, dayphase("Noon"), [weather_fx("Fog", 2400), record("wild_fog")], chance=2500, cd=6000, cap=64, regen=1),
        R(V, sees(P), [say("my_soup_stirred_itself")], chance=800, cd=4800),
        R(P, every(300), [fx("glow_motes", "cast")], chance=5000),
    ],
    omen="A spell you never learned went off in the next field, neatly, and tidied up after itself.",
    omen_rules=[R(P, every(300), [fx("glow_motes", "cast")], chance=2500)],
    murmur="My soup stirred itself Thursday. Clockwise. I let it. You don't argue with soup that has plans.")

law("claims_its_ground", "{S} Has Territory",
    "{S} has stopped being a visitor. It seeds itself at double the old pace, sees off whatever used to live there, is harder to dig out or put down, and the villagers have started giving directions by it.",
    "Earth", "Major", 2, "range", "spark", ["wizard", "tinkerer"],
    feeds=[active("finds_a_niche", 250), neglect("creation", None, 150)],
    mods=[M(BANY, "Dread", "Add", 15), M(B, "Aggressive", "Add", 15), M(B, "Breeds", "Add", 20), M(BB, "Hard", "Add", 10), M(B, "Armor", "Add", 10)],
    rules=[
        block_seeds(8, 1500, 3), beast_seeds(5, 1500),
        R(B, sees(MEEK), [goal("Attack", dur=200)], chance=1500, cd=600),
        R(V, sees(BANY), [say("turn_left_at_it"), feel("Here", "Curiosity", 4)], chance=800, cd=4800),
    ],
    omen="The longears have moved out of the meadow where you left {s}, and it is sitting in their burrow.",
    omen_rules=[R(B, sees(MEEK), [goal("Guard", dur=100)], chance=2500, cd=600), R(BB, "RandomTick", [fx("glow_motes", "shiver")], chance=2500)],
    murmur="Go past the well and turn left at the {s}. No, the big one. There's more than one now.")

law("native_now", "The Valley Was Never Without {s}",
    "{S} is simply part of the place. It is in the songs and on the signposts, it spreads wherever it will hold, the grass has taken a tint from it, it hums with a little magic, and undoing it would be like unpicking the weather.",
    "Flora", "Epochal", 2, "native", "spark", ["wizard", "tinkerer"],
    feeds=[active("claims_its_ground", 300), neglect("creation", None, 200)],
    mods=[M(BANY, "Magic", "Add", 30), M(BANY, "Sacred", "Add", 20), M(BANY, "Value", "Add", 20), M(B, "Breeds", "Add", 25)],
    dials=[D("GrassTint", "0x7FB7A8"), D("CreatureRate", 115), D("XpWonder", 150), D("MagicStrength", 115)],
    rules=[
        block_seeds(10, 2000, 3), beast_seeds(6, 2000),
        R(V, sees(BANY), [feel("Here", "Joy", 6), fx("hearts", "voice_mid")], chance=2500, cd=2400),
    ],
    omen="A child drew the valley for you, and {s} was in the middle of the picture, bigger than the bell tower.",
    omen_rules=[R(V, sees(BANY), [feel("Here", "Joy", 3)], chance=1500, cd=2400)],
    murmur="You made the {s}? No. They've always been here. My gran used to chase them off the washing.")

law("ruins_remember", "Old Places Wake When Visited",
    "You have poked around enough forgotten places that they expect company. Carved stone glows faintly after dark, old stonework hums as you pass and sometimes leaves a scrap of map on the step, and you learn more from everything you find.",
    "Craft", "Minor", 1, "ruins", "book", ["explorer"],
    feeds=[deed("Discover", S(tag="find"), 300), deed("Discover", None, 40)],
    mods=[M(blk("carved_stone"), "Glow", "Add", 15), M(blk("cairn"), "Glow", "Add", 20), M(blk("mossy_stonework"), "Magic", "Add", 20), M(blk("cracked_stonework"), "Magic", "Add", 20), M(blk("standing_stone"), "Magic", "Add", 20)],
    dials=[D("XpWonder", 130)],
    rules=[
        R(blk("mossy_stonework"), touched(P), [drop("map_shard"), fx("glow_motes", "hum")], chance=300, cd=600, cap=2, regen=1),
        R(blk("cracked_stonework"), touched(P), [fx("glow_motes", "hum")], chance=2500),
        R(blk("carved_stone"), touched(P), [fx("stars", "hum"), heal("Other", 1)], cd=200),
    ],
    omen="The carving over the old arch was a face looking left. Today it looks right, at the path you came by.",
    omen_rules=[R(blk("carved_stone"), touched(P), [fx("stars", "hum")], chance=2500)],
    murmur="The ruined kiln had a lamp in it last night. Nobody's lived there since my gran. I think it's hoping you'll call.")

law("the_dead_know_you", "The Dead Have Heard of You",
    "Between the ones you put down and the times you joined them, the dead know who you are. Barrow things nod and let you pass by daylight, your cairns keep a candle, sorrowcups grow round your graves, and the knocking at night is for you.",
    "Self_", "Minor", 2, "graves", "moon", ["hunter", "explorer"],
    feeds=[deed("Kill", UNDEAD, 150), deed("Kill", DARKC, 60), deed("Die", None, 100)],
    mods=[M(UNDEAD, "Aggressive", "Sub", 20), M(UNDEAD, "Curious", "Add", 30), M(blk("cairn"), "Sacred", "Add", 20)],
    dials=[D("DarkRate", 115)],
    rules=[
        R(UNDEAD, sees(P), [goal("Guard", dur=100)], when=[phase("Day")], cd=600),
        R(UNDEAD, sees(P), [goal("Follow", dur=600)], when=[phase("Night"), light("Le", 5)], chance=5000, cd=600),
        R(blk("cairn"), "RandomTick", [setblock(rnear(2, GRASS), to("sorrowcup"))], when=[near(blk("sorrowcup"), 3, "Lt", 3)], chance=2000, cap=4, regen=1),
        R(blk("cairn"), dayphase("Dusk"), [setblock("Above", to("candle")), fx("glow_motes", "hum")], when=[adjacent(AIR, UP)], chance=5000, cap=4, regen=1),
    ],
    omen="A barrowwight at the edge of the trees raised one hand to you, like a neighbour over a hedge.",
    omen_rules=[R(blk("cairn"), dayphase("Dusk"), [fx("glow_motes", "hum")])],
    murmur="Something knocked at my door last night and asked for you by name. Politely. I said try next door.")


# ---------------------------------------------------------------------------------------------------------------------
# The dabbler: for the player who does a bit of everything and so is nobody's specialist. Three stages, grown in place.
DABBLE = [deed("Fell", None, 25), deed("Dig", None, 50), deed("Place", None, 50), deed("Craft", None, 20), deed("Plant", None, 20), deed("Harvest", None, 25), deed("Walk", None, 10)]
DABBLE_GATES = [G("Fell", None, 4), G("Dig", None, 8), G("Place", None, 8), G("Craft", None, 2)]
def second_job(host, item, chance, sound="chirp"): return R(host, broken(P), [drop(item), fx("glow_motes", sound)], chance=chance, cap=4, regen=2)

law("cannot_place_you", "The Valley Cannot Decide What You Are",
    "You felled, dug, built and tinkered all before lunch, and the valley cannot tell what you are. So it hedges. A felled trunk may give a pinch of salt, dug stone a seed, turned soil a tuft of wool, and everything here is worth a touch more.",
    "Self_", "Minor", 1, "dabbler", "hand", ["builder", "miner", "lumberjack", "farmer"],
    feeds=DABBLE, gates=DABBLE_GATES,
    mods=[M(NATURAL, "Value", "Add", 8), M(BUILT, "Value", "Add", 8)],
    rules=[second_job(TRUNK, "salt_pinch", 1200), second_job(STONE, "hullgrain_seed", 600), second_job(SOIL, "wool_tuft", 600)],
    omen="You split a log and something glittered in the grain, like salt. The log seemed as surprised as you.",
    omen_rules=[R(TRUNK, broken(P), [fx("glow_motes", "chirp")], chance=1500)],
    murmur="Woodcutter, are you? Or the mason. Or the one with the seeds. Hesk has you down as three different people.",
    next="second_jobs")

law("second_jobs", "Everything Here Has a Second Job",
    "Nothing in the valley is only one thing now. Trees give salt, stone gives seed and soil gives wool, bluebells come up beside whatever you build, villagers swap trades at noon, and all of it is worth more than it was.",
    "Self_", "Major", 1, "dabbler", "hand", ["builder", "miner", "lumberjack", "farmer"],
    feeds=[active("cannot_place_you", 100)] + DABBLE, gates=DABBLE_GATES,
    mods=[M(NATURAL, "Value", "Add", 15), M(BUILT, "Value", "Add", 15), M(NATURAL, "Charm", "Add", 10), M(BUILT, "Charm", "Add", 10)],
    dials=[D("GrowthRate", 110), D("VillagerJoy", 108)],
    rules=[
        second_job(TRUNK, "salt_pinch", 2000), second_job(STONE, "hullgrain_seed", 1000), second_job(SOIL, "wool_tuft", 1000),
        R(BUILT, "Placed", [setblock(rnear(2, GRASS), to("bluebell")), fx("petals", "chirp")], when=[near(blk("bluebell"), 4, "Lt", 3)], chance=2000, cap=4, regen=2),
        R(V, dayphase("Noon"), [goal("Work", "Me", 600), say("trying_another_trade")], chance=4000),
    ],
    omen="The smith is weeding. The weeder is at the forge, looking pleased and slightly on fire.",
    omen_rules=[R(V, dayphase("Noon"), [say("trying_another_trade")], chance=2500)],
    murmur="I'm a baker mornings and a roofer after noon now. Your idea, apparently. Nobody asked the roof.",
    next="valley_of_all_trades", replaces=["cannot_place_you"])

law("valley_of_all_trades", "The Valley Does a Bit of Everything",
    "The whole valley has taken up dabbling. Trees, stone and soil pay out in each other's goods, a cut crop may leave an egg, bluebells follow your building, everything grows quicker, and villagers change trades daily and love it.",
    "Self_", "Epochal", 1, "dabbler", "hand", ["builder", "miner", "lumberjack", "farmer"],
    feeds=[active("second_jobs", 100)] + DABBLE, gates=DABBLE_GATES,
    mods=[M(NATURAL, "Value", "Add", 25), M(BUILT, "Value", "Add", 25), M(NATURAL, "Charm", "Add", 20), M(BUILT, "Charm", "Add", 20)],
    dials=[D("GrowthRate", 125), D("VillagerJoy", 118), D("BuildCopy", 125), D("XpWonder", 120)],
    rules=[
        second_job(TRUNK, "salt_pinch", 2500), second_job(STONE, "hullgrain_seed", 1500), second_job(SOIL, "wool_tuft", 1500), second_job(CROP, "egg", 1500),
        R(BUILT, "Placed", [setblock(rnear(2, GRASS), to("bluebell")), fx("petals", "chirp")], when=[near(blk("bluebell"), 4, "Lt", 4)], chance=2500, cap=6, regen=3),
        R(V, dayphase("Noon"), [goal("Work", "Me", 600), say("trying_another_trade"), feel("Here", "Joy", 3)]),
        R(V, sees(P), [say("what_are_you_today")], chance=1200, cd=2400),
    ],
    omen="A hen laid a pebble, looked at it, and seemed to decide that this was fine.",
    omen_rules=[R(V, sees(P), [say("what_are_you_today")], chance=800, cd=3600)],
    murmur="We've no butcher and four of everything else, and tomorrow it'll be different. Best the village has ever run.",
    replaces=["second_jobs", "cannot_place_you"])


# =====================================================================================================================
section("YOUR MATERIAL: the one rock, seed, fuel and building block you keep coming back to")
# Bound to the thing itself, so two miners in different rock (or two builders in different blocks) get different laws.

law("rock_knows_your_swing", "{S} Knows Your Swing",
    "You have dug so much {s} that it has stopped arguing. It breaks easier for you, the piece beside the one you strike often comes away with it, it glints faintly where you have not dug yet, and the village pays more for it.",
    "Craft", "Major", 1, "quarry", "hammer", ["miner"],
    feeds=[deed("Dig", BB, 150)], gates=[G("Dig", BB, 60)],
    mods=[M(BB, "Hard", "Sub", 15), M(BB, "Value", "Add", 25), M(BB, "Glow", "Add", 8)],
    rules=[
        R(BB, broken(P), [brk(ring(1, BB, 1)), fx("crumble", "break_stone")], chance=3000, cap=12, regen=6),
        R(BB, touched(P), [fx("glow_motes", "hum")], chance=300),
    ],
    omen="You struck one block of {s} and the one beside it cracked too, as if to save you the trouble.",
    omen_rules=[R(BB, broken(P), [fx("crumble", "break_stone")], chance=2500)],
    murmur="You and that {s}. Hesk says it falls out of the hill when it hears you coming.",
    next="rock_gives_itself_up")

law("rock_gives_itself_up", "{S} Gives Itself Up",
    "The {s} has surrendered. Strike one block and its neighbours come away in a sheet, it shines in the dark to show you where the rest is, it is worth three times what it was, and villagers lay it at their doors to be safe.",
    "Craft", "Epochal", 1, "quarry", "hammer", ["miner"],
    feeds=[active("rock_knows_your_swing", 100), deed("Dig", BB, 100)], gates=[G("Dig", BB, 60)],
    mods=[M(BB, "Hard", "Sub", 30), M(BB, "Value", "Add", 50), M(BB, "Glow", "Add", 20), M(BB, "Charm", "Add", 20)],
    dials=[D("XpWonder", 115)],
    rules=[
        R(BB, broken(P), [brk(ring(1, BB, 3)), fx("crumble", "break_stone")], chance=5000, cap=24, regen=12),
        R(BB, touched(P), [fx("glow_motes", "hum")], chance=600),
        R(V, dayphase("Noon"), [setblock(rnear(3, PATH), to("bind")), fx("dust", "place_wood")], when=[near(BB, 4, "Lt", 3)], chance=1500, cap=3, regen=1),
    ],
    omen="A whole face of {s} let go at one tap and lay down at your feet in a neat row.",
    omen_rules=[R(BB, touched(P), [fx("glow_motes", "hum")], chance=1500)],
    murmur="We put a slab of {s} at every door. It likes you, see, so we reckon it will put in a word.",
    replaces=["rock_knows_your_swing"])

law("green_thumb_for", "{Ss} Know Your Hands",
    "You have planted so many {ss} that they have got used to you. Set one down and those nearby jump a size, they grow at a run, they lean your way as you pass, and the village swears they sulk for anybody else.",
    "Self_", "Major", 1, "greenthumb", "leaf", ["farmer", "lumberjack"],
    feeds=[deed("Plant", BB, 150)], gates=[G("Plant", BB, 12)],
    mods=[M(BB, "Growth", "Add", 25), M(BB, "Charm", "Add", 15)],
    rules=[
        R(BB, "Placed", [setlevel(ring(3, BB, 4), 1), fx("petals", "shiver")], chance=4000, cap=8, regen=4),
        R(BB, touched(P), [fx("leaves", "shiver")], chance=2500),
    ],
    omen="You set a row and the last one in was already taller than the first by the time you stood up.",
    omen_rules=[R(BB, "Placed", [fx("petals", "shiver")], chance=2500)],
    murmur="I put in {ss} the same day as you. Yours are up to my knee. Mine are thinking about it.",
    next="follows_you_home")

law("follows_you_home", "{Ss} Follow You Home",
    "The {ss} have stopped waiting to be planted. They seed themselves in the grass wherever you walk, spread from every bed, grow at a gallop, and the village now tells where you have been by what is coming up.",
    "Self_", "Epochal", 1, "greenthumb", "leaf", ["farmer", "lumberjack"],
    feeds=[active("green_thumb_for", 100), deed("Plant", BB, 100)], gates=[G("Plant", BB, 12)],
    mods=[M(BB, "Growth", "Add", 40), M(BB, "Charm", "Add", 30), M(BB, "Spread", "Add", 20)],
    dials=[D("GrowthRate", 115)],
    rules=[
        R(BB, "Placed", [setlevel(ring(3, BB, 6), 1), fx("petals", "shiver")], cap=12, regen=6),
        R(P, every(200), [setblock(rnear(3, GRASS), to("bind")), fx("petals", "chirp")], when=[near(BB, 4, "Lt", 2)], chance=2500, cap=4, regen=2),
        block_seeds(5, 150, 1),
        R(V, sees(P), [say("we_followed_the_seedlings")], chance=600, cd=4800),
    ],
    omen="There is a {s} coming up in each of your footprints from yesterday.",
    omen_rules=[R(P, every(400), [fx("petals", "chirp")], chance=2500)],
    murmur="Found you by the {ss}. There's a line of them from your door to the bridge and back.",
    replaces=["green_thumb_for"])

law("catches_at_a_glance", "{Ss} Catch at a Glance From You",
    "You have burned so many {ss} that they have come to expect it. They take a spark far easier and burn hotter, one near you will now and then light by itself on a dry day, and villagers move theirs indoors when you visit.",
    "Craft", "Major", 1, "tinder", "flame", ["arsonist"],
    feeds=[deed("Burn", BB, 100)], gates=[G("Burn", BB, 40)],
    mods=[M(BB, "Flammable", "Add", 25), M(BB, "Fuel", "Add", 20), M(BB, "Dread", "Add", 15)],
    rules=[
        R(BB, "RandomTick", [setflag("Here", "Burning"), fx("flame", "fire")], when=[near(P, 6, "Ge", 1), weather("Clear"), phase("Day")], chance=60, cap=2, regen=1),
        R(BB, touched(P), [fx("spark", "click")], chance=1500),
    ],
    omen="A {s} you had not touched yet was already smoking when you got to it.",
    omen_rules=[R(BB, touched(P), [fx("spark", "click")], chance=1500)],
    murmur="Mind my {ss}, would you. Don't look at them like that. They can tell.",
    next="kindling_now")

law("kindling_now", "{Ss} Are Kindling Now",
    "Every {s} in the valley has given up being anything but fuel. They flare at a spark, burn twice as long, light by themselves near you in dry weather, ashbloom comes up round them in warning, and fire runs faster everywhere.",
    "Craft", "Epochal", 1, "tinder", "flame", ["arsonist"],
    feeds=[active("catches_at_a_glance", 100), deed("Burn", BB, 100)], gates=[G("Burn", BB, 40)],
    mods=[M(BB, "Flammable", "Add", 45), M(BB, "Fuel", "Add", 40), M(BB, "Dread", "Add", 30), M(BB, "Heat", "Add", 10)],
    dials=[D("FireSpeed", 125)],
    rules=[
        R(BB, "RandomTick", [setflag("Here", "Burning"), fx("flame", "fire")], when=[near(P, 8, "Ge", 1), weather("Clear")], chance=150, cap=4, regen=1),
        R(BB, "RandomTick", [setblock(rnear(2, GRASS), to("ashbloom")), fx("petals", "shiver")], when=[near(blk("ashbloom"), 3, "Lt", 2)], chance=400, cap=6, regen=2),
        R(BB, touched(P), [fx("spark", "click")], chance=2500),
        R(V, sees(P), [say("not_near_the_woodpile"), feel("Here", "Fear", 3)], chance=800, cd=3600),
    ],
    omen="Grey flowers have come up in a ring round the nearest {s}, the way they do on burnt ground. Nothing has burned there yet.",
    omen_rules=[R(BB, touched(P), [fx("spark", "click")], chance=2500)],
    murmur="We keep the {ss} in the well house now. Under water. It seemed safest, with you about.",
    replaces=["catches_at_a_glance"])

law("mad_for_your_block", "The Village Is Mad for {S}",
    "You have set down so much {s} that the village wants nothing else. They patch their paths and walls with it at noon, pay well over the odds for it, come to admire it, and any {s} you place sits firmer than it used to.",
    "Craft", "Major", 1, "material", "hammer", ["builder"],
    feeds=[deed("Place", BB, 200)], gates=[G("Place", BB, 30)],
    mods=[M(BB, "Value", "Add", 30), M(BB, "Charm", "Add", 25), M(BB, "Hard", "Add", 10)],
    rules=[
        R(V, dayphase("Noon"), [setblock(rnear(3, PATH), to("bind")), fx("dust", "place_wood")], when=[near(BB, 4, "Lt", 4)], chance=2500, cap=4, regen=2),
        R(BB, "Placed", [emit("look_at_this", 12), fx("stars", "chirp")], when=[near(V, 8, "Ge", 1)], chance=2500, cd=400, cap=6, regen=4),
        R(V, signal("look_at_this"), [goal("Seek", dur=200), feel("Here", "Joy", 3)]),
    ],
    omen="Somebody has mended the village path with a single piece of {s}. It does not match and they are very proud of it.",
    omen_rules=[R(V, sees(P), [say("where_did_you_get_it")], chance=800, cd=3600)],
    murmur="Where do you get your {s}? No reason. I've only gone and promised the whole lane a wall of it.",
    next="town_made_of")

law("town_made_of", "A Town Made of {S}",
    "The village has rebuilt itself in {s} and will not hear of anything else. Paths, patches and doorsteps are all {s}, it is worth four times what it was and twice as hard to break, and strangers call the place by it.",
    "Craft", "Epochal", 1, "material", "hammer", ["builder"],
    feeds=[active("mad_for_your_block", 100), deed("Place", BB, 100)], gates=[G("Place", BB, 30)],
    mods=[M(BB, "Value", "Add", 60), M(BB, "Charm", "Add", 40), M(BB, "Hard", "Add", 25), M(BB, "Armor", "Add", 20)],
    dials=[D("BuildCopy", 160), D("VillagerJoy", 110)],
    rules=[
        R(V, dayphase("Noon"), [setblock(rnear(3, PATH), to("bind")), fx("dust", "place_wood")], when=[near(BB, 4, "Lt", 8)], cap=8, regen=4),
        R(V, dayphase("Dusk"), [setblock(rnear(3, COVER), to("bind")), fx("dust", "place_wood")], when=[near(BB, 4, "Lt", 6)], chance=2500, cap=4, regen=2),
        R(BB, "Placed", [emit("look_at_this", 12), fx("stars", "chirp")], when=[near(V, 8, "Ge", 1)], chance=4000, cd=400, cap=6, regen=4),
        R(V, signal("look_at_this"), [goal("Seek", dur=200), feel("Here", "Joy", 4)]),
    ],
    omen="The well, the bench and the dog's bowl have all been redone in {s} since yesterday.",
    omen_rules=[R(V, sees(P), [say("where_did_you_get_it")], chance=1500, cd=2400)],
    murmur="Welcome to {S}town. We voted. It was that or name it after you, and the {s} won.",
    replaces=["mad_for_your_block"])


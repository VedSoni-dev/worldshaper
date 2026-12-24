"""words.ron: what a village's beliefs do to the world. Subjects are ws-mind's keys: registry things, concepts (moon, night, river), people, `you`."""
from laws_dsl import *
from laws2_deeds_a import bloom, set_down


def about(pred, *ids, pct=100):
    """One feed per subject: the village holds `pred` of any of these."""
    return [belief(pred, subj(i), pct) for i in ids]


BREAD = S(IT, id="bread")
MAGICAL = S(IT, need=[("Magic", "Ge", 30)])

# =====================================================================================================================
section("CREEDS GROWN UP: what a held belief becomes when nobody argues")

law("theocracy", "The {s} Runs the Village",
    "Nothing happens here now without a word from the {s}. There are shrines at every corner and banners in its colours, prayers at dawn and dusk, a tithe on every sale, and a cheerful certainty that is very hard to argue with.",
    "Faith", "Epochal", 2, "theocracy", "temple", ["prophet"],
    feeds=[active("church_of", 300), belief("is_god", None, 100)],
    mods=[M(BANY, "Glow", "Add", 15), M(BANY, "Value", "Add", 30), M(BUILT, "Sacred", "Add", 10), M(S(BL, tag="banner"), "Sacred", "Add", 20)],
    dials=[D("TradePrice", 115), D("VillagerJoy", 130), D("GossipSpeed", 150), D("XpWonder", 130)],
    rules=[
        R(V, dayphase("Noon"), [setblock(rnear(3, COVER), to("shrine")), count("c_shrines"), fx("stars", "bell"), record("shrine_raised")],
          when=[counter("c_shrines", "Lt", 8), near(blk("shrine"), 8, "Lt", 1), near(COVER, 3, "Ge", 1)], chance=3000, cap=2, regen=1),
        set_down("banner_white", "c_faith_banners", 12, "Dawn", 3000),
        R(V, dayphase("Dawn"), [goal("Worship", "Target", 800), feel("Here", "Awe", 10)]),
        R(V, dayphase("Dusk"), [goal("Worship", "Target", 800), fx("glow_motes", "bell")]),
        R(V, sees(P), [say("have_you_prayed_today"), goal("Seek", dur=200)], chance=1500, cd=3600),
    ],
    omen="The elder asked the shrine's permission before ringing the bell, and waited for an answer.",
    omen_rules=[R(V, dayphase("Dusk"), [goal("Worship", "Target", 400)], chance=5000)],
    murmur="We put it to the {s} whether to mend the bridge. The answer was yes. It is always yes. We find that comforting.")

law("unnameable", "The {s} Must Not Be Named",
    "The ban has grown teeth. Nobody will say the word, a line of wardsalt rings the village against it, anyone carrying the {s} is fled from on sight, it is worth nothing to anybody, and children are told it comes if called.",
    "Faith", "Major", 2, "unnameable", "warn", ["liar"],
    feeds=[active("taboo", 250), belief("is_forbidden", None, 100), belief("is_cursed", None, 100)],
    mods=[M(BANY, "Dread", "Add", 30), M(BI, "Value", "Sub", 30), M(blk("wardsalt_line"), "Sacred", "Add", 20)],
    dials=[D("VillagerJoy", 90), D("GossipSpeed", 85)],
    rules=[
        set_down("wardsalt_line", "c_wardsalt", 16, "Dusk", 3000, "place_stone"),
        R(V, sees(P), [goal("Flee", dur=300), feel("Here", "Fear", 12), say("dont_say_it")], when=[holding("Other", BANY)], cd=300),
        R(V, sees(B), [goal("Flee", dur=400), feel("Here", "Fear", 10)], cd=300),
        R(BB, "RandomTick", [brk("Here", False), fx("crumble", "deny")], when=[near(V, 8, "Ge", 1)], chance=2500, cap=12, regen=2),
    ],
    omen="A child said the word in the square and three grown villagers left their shopping where it lay.",
    omen_rules=[R(V, sees(P), [goal("Flee", dur=100)], when=[holding("Other", BANY)], chance=5000, cd=600)],
    murmur="We don't say it. We don't say what we don't say. Put that down and wash your hands, both of them.")

law("national_dish", "{V} Lives on the {s}",
    "It is the national dish now. There is a pot of it at every door, it feeds far better than it has any right to and mends you too, hunger comes slower to everyone, and visitors are made to try it whether they like it or not.",
    "Faith", "Major", 2, "cuisine", "heart", ["liar"],
    feeds=[active("dinner_by_decree", 250), belief("is_food", None, 100)],
    mods=[M(BANY, "Edible", "Add", 30), M(BANY, "Healing", "Add", 10), M(BANY, "Value", "Add", 20), M(BANY, "Charm", "Add", 20)],
    dials=[D("HungerRate", 80), D("VillagerJoy", 115)],
    rules=[
        R(V, dayphase("Noon"), [goal("Gather", "Me", 800), drop("bind"), fx("hearts", "eat")], chance=2500, cap=4, regen=1),
        R(V, sees(P), [goal("Seek", dur=200), say("you_must_try_it")], chance=1500, cd=3600),
        R(V, sees(B), [goal("Attack", dur=300)], chance=1500, cd=1200),
    ],
    omen="Sela has put the {s} in the bread. And the soup. And, somehow, the tea.",
    omen_rules=[R(V, sees(P), [say("you_must_try_it")], chance=800, cd=3600)],
    murmur="You've not had the {s} till you've had it the way we do it. Sit. I'll get you a bowl. No, sit.")

law("bogeyman", "{ss} Are What Children Are Told About",
    "The {ss} have grown into their legend. They are bigger than they were, come out at dusk, stand at the edge of the light where they can be seen, and enjoy it. The village burns braziers against them and a hide fetches a fortune.",
    "Faith", "Major", 2, "bogey", "warn", ["liar"],
    feeds=[active("feared_into_fangs", 250), belief("is_dangerous", None, 100)],
    mods=[M(B, "Size", "Add", 15), M(B, "Aggressive", "Add", 20), M(B, "Nocturnal", "Add", 30), M(BANY, "Dread", "Add", 30), M(S(IT, id="hide"), "Value", "Add", 30)],
    dials=[D("DarkRate", 120), D("VillagerJoy", 88)],
    rules=[
        R(B, sees(V), [goal("Guard", dur=300), fx("anger", "growl")], when=[light("Le", 9)], cd=600),
        set_down("brazier", "c_braziers", 8, "Dusk", 3000, "place_stone"),
        R(V, sees(B), [goal("Flee", dur=400), feel("Here", "Fear", 15), emit("alarm_bell")], cd=400, cap=8, regen=4),
        R(blk("bell"), signal("alarm_bell"), [fx("ripple", "bell")], cd=200),
    ],
    omen="A {s} stood at the end of the street at dusk, perfectly still, until everyone had seen it.",
    omen_rules=[R(B, sees(V), [goal("Guard", dur=200)], chance=3000, cd=600)],
    murmur="Eat your supper or the {ss} will come. No, I'm not joking any more. I used to be joking.")

law("adopted", "The {ss} Moved Into the Village",
    "The {ss} took the village up on it. They sleep on doorsteps, follow children to the well, are fed from every kitchen, have forgotten how to bite, and raise their young in the hay. Nobody will hear a word against them.",
    "Faith", "Major", 2, "adopted", "heart", ["prophet", "tamer"],
    feeds=[active("truce_by_rumour", 250), belief("is_friend", ANYC, 100), belief("is_safe", ANYC, 100)],
    mods=[M(B, "Tameable", "Add", 30), M(B, "Aggressive", "Sub", 30), M(B, "Breeds", "Add", 20), M(B, "Curious", "Add", 20), M(blk("hay_bale"), "Charm", "Add", 20)],
    dials=[D("VillagerJoy", 115), D("PredatorRate", 85)],
    rules=[
        R(B, sees(V), [goal("Follow", dur=600), fx("hearts", "squeak")], chance=5000, cd=600),
        R(V, sees(B), [goal("Seek", dur=200), drop("bread"), fx("hearts", "voice_mid")], chance=1000, cd=3600, cap=3, regen=1),
        R(B, dayphase("Dusk"), [goal("Sleep", "Me", 2400)], when=[near(V, 8, "Ge", 1)]),
        R(B, dayphase("Dawn"), [spawn("same", 1, 4, True), fx("hearts", "squeak")], when=[near(V, 8, "Ge", 1), near(B, 8, "Lt", 4)], chance=2000, cd=200, cap=16, regen=1),
    ],
    omen="There is a {s} asleep on the baker's step, and she is stepping over it.",
    omen_rules=[R(B, sees(V), [goal("Follow", dur=200)], chance=2500, cd=1200)],
    murmur="That's Biscuit. He's a {s}. He has his own bowl. Don't look at me like that.")

law("the_mint", "{V} Runs on the {s}",
    "Everything is priced in it now. There is a strongbox behind each stall and a tally on the notice board, people follow anyone carrying some, trade runs at a gallop and a fifth cheaper, and those with none of it are suddenly poor.",
    "Faith", "Major", 2, "mint", "key", ["liar", "trader"],
    feeds=[active("coin_of_the_realm", 250), belief("is_valuable", None, 100)],
    mods=[M(BANY, "Value", "Add", 30), M(BANY, "Charm", "Add", 15), M(blk("strongbox"), "Value", "Add", 20)],
    dials=[D("TradePrice", 80), D("GossipSpeed", 130), D("VillagerJoy", 105)],
    rules=[
        set_down("strongbox", "c_strongboxes", 4, "Noon", 2500, "place_stone"),
        set_down("notice_board", "c_notice_boards", 4, "Dawn", 2500),
        R(V, sees(P), [goal("Follow", dur=400), say("name_your_price")], when=[holding("Other", BANY)], chance=5000, cd=1200),
        R(V, sees(BI), [goal("Take", dur=300)], cd=300),
    ],
    omen="Wessa has stopped weighing things and started counting them in {ss}.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=200)], when=[holding("Other", BANY)], chance=5000, cd=600)],
    murmur="That'll be four {ss} and a half. I don't know how you halve one either. Find a way.")

law("lucky_everything", "Nobody Leaves Home Without the {s}",
    "It hangs over every door and round every neck. Luck is simply a fact now: everything yields a fifth more, the ground is kinder to fall on, hunger bites later, storms mostly miss, and whoever has lost theirs will not leave the house.",
    "Faith", "Major", 1, "talisman", "star", ["prophet"],
    feeds=[active("lucky_charm", 250), belief("is_lucky", None, 100)],
    mods=[M(BANY, "Charm", "Add", 20), M(BANY, "Sacred", "Add", 20), M(NATURAL, "Bouncy", "Add", 10)],
    dials=[D("DropRate", 120), D("HungerRate", 85), D("StormRate", 70), D("VillagerJoy", 115)],
    rules=[
        R(P, every(400), [heal("Me", 3), modprop("Me", "Jump", "Add", 15, 400), fx("stars", "chirp")], when=[holding("Me", BANY)]),
        R(V, sees(P), [feel("Here", "Joy", 8), goal("Seek", dur=100), fx("hearts", "voice_high")], when=[holding("Other", BANY)], cd=1200),
        R(V, sees(P), [say("wheres_your_lucky_one")], when=[no(holding("Other", BANY))], chance=600, cd=4800),
    ],
    omen="Every door in the street has one nailed over it. Yours is the only bare lintel.",
    omen_rules=[R(V, sees(P), [feel("Here", "Joy", 4)], when=[holding("Other", BANY)], cd=1200)],
    murmur="Maro lost his {s} down the well and hasn't left the barn since. We're lowering him another on a string.")

law("boy_who_cried", "Even the Truth Sounds Wrong From You",
    "You have lied so reliably that the village treats your word as a compass pointing south. Whatever you say, they assume the opposite, gossip you start dies where it stands, every price expects a trick, and the bell rings when you speak.",
    "Folk", "Major", 1, "disbelief", "speech", ["liar"],
    feeds=[active("proof_demanded", 250), belief("lied", YOU, 100), belief("stole", YOU, 60)],
    dials=[D("GossipSpeed", 40), D("TradePrice", 130), D("VillagerJoy", 95)],
    rules=[
        R(V, sees(P), [say("sure_you_did"), goal("Guard", dur=200), emit("liar_bell", 12)], chance=2500, cd=2400, cap=6, regen=4),
        R(blk("bell"), signal("liar_bell"), [fx("ripple", "bell")], cd=200),
        R(V, signal("liar_bell"), [feel("Here", "Disgust", 5)]),
    ],
    omen="You said good morning and the baker checked the sky.",
    omen_rules=[R(V, sees(P), [say("sure_you_did")], chance=1000, cd=3600)],
    murmur="You say it's raining. So I've hung the washing out.")

law("long_live_you", "They Do What You Say Now",
    "Somewhere between the gifts and the good advice, the village decided you are in charge. They bow, bring disputes and tribute, turn out in a crowd when you arrive, hang a banner for you, and charge you two thirds of the going rate.",
    "Folk", "Major", 2, "throne", "star", ["prophet"],
    feeds=[belief("is_wise", YOU, 100), belief("helped", YOU, 100), belief("is_friend", YOU, 60), deed("Give", None, 10)],
    mods=[M(blk("high_seat"), "Sacred", "Add", 30), M(blk("banner_gold"), "Charm", "Add", 20)],
    dials=[D("TradePrice", 66), D("VillagerJoy", 115), D("GossipSpeed", 120)],
    rules=[
        R(V, sees(P), [goal("Guard", dur=100), say("my_liege"), feel("Here", "Awe", 6)], chance=5000, cd=1800),
        R(V, sees(P), [goal("Seek", dur=200), drop("hullgrain", 2), fx("hearts", "voice_mid")], chance=400, cd=4800, cap=4, regen=1),
        R(V, sees(P), [emit("herald"), fx("confetti", "bell")], chance=500, cd=4800, cap=4, regen=2),
        R(V, signal("herald"), [goal("Gather", dur=400), feel("Here", "Joy", 6)]),
        set_down("high_seat", "c_thrones", 1, "Noon", 5000),
        set_down("banner_gold", "c_banners", 12, "Dawn", 2500),
    ],
    omen="Two farmers stopped arguing when you walked by and both looked at you to settle it.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100)], chance=2500, cd=2400)],
    murmur="We've put a chair in the square for you. It's the good chair. You don't have to sit in it. You do, though.")

# =====================================================================================================================
section("VERDICTS: what the village decides about somebody or something")

law("not_welcome_here", "{S} Is Not Welcome Here",
    "The village has made up its mind about {s}. People stare and close ranks when the accused comes by, a watch is kept at dusk, and the whole business has everybody a little on edge and a great deal more talkative.",
    "Folk", "Minor", 1, "outcast", "lock", ["liar"],
    feeds=[belief("stole"), belief("killed"), belief("lied")],
    mods=[M(BANY, "Dread", "Add", 20), M(B, "Fearful", "Add", 15)],
    dials=[D("VillagerJoy", 92), D("GossipSpeed", 130)],
    rules=[
        R(V, sees(BANY), [goal("Guard", dur=200), feel("Here", "Anger", 8)], cd=600),
        R(V, sees(B), [goal("Attack", dur=200)], when=[health("Me", "Ge", 70)], chance=2500, cd=1200),
        R(V, dayphase("Dusk"), [goal("Guard", "Me", 1200)], chance=2500),
    ],
    omen="Nobody would sit on the same bench as {s} at the noon gathering.",
    omen_rules=[R(V, sees(BANY), [goal("Guard", dur=100)], chance=3000, cd=1200)],
    murmur="I'm not saying {s} did it. I'm saying everybody's saying {s} did it, and that comes to the same thing.")

law("eats_free", "{S} Eats Free Here",
    "The village has decided {s} is a hero. People brighten when the hero passes, leave bread out, tell the story at every gathering with improvements, and are a little kinder all round on the strength of it.",
    "Folk", "Minor", 1, "hero", "heart", ["prophet"],
    feeds=[belief("helped")],
    mods=[M(BANY, "Charm", "Add", 30), M(BANY, "Sacred", "Add", 10), M(B, "Tameable", "Add", 20)],
    dials=[D("VillagerJoy", 112), D("TradePrice", 95)],
    rules=[
        R(V, sees(BANY), [goal("Seek", dur=200), feel("Here", "Joy", 8), fx("hearts", "voice_high")], cd=1200),
        R(V, sees(B), [drop("bread")], chance=1500, cd=3600, cap=3, regen=1),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 600), say("tell_it_again")], chance=2500),
    ],
    omen="Somebody chalked {s} on the well, with a crown, and nobody has rubbed it out.",
    omen_rules=[R(V, sees(BANY), [feel("Here", "Joy", 4)], chance=3000, cd=1200)],
    murmur="You know what {s} did? Sit down, I'll tell you. It gets better every time, mostly because I add to it.")

law("spoken_for", "Everyone Knows Who Loves {s}",
    "It was meant to be a secret. Now the whole village sighs when {s} goes by, leaves poppies where they will be found, talks of nothing else at half again the usual speed, and has opinions about the wedding.",
    "Folk", "Minor", 1, "romance", "heart", ["prophet", "liar"],
    feeds=[belief("loves")],
    mods=[M(BANY, "Charm", "Add", 30), M(blk("poppy"), "Charm", "Add", 20)],
    dials=[D("GossipSpeed", 150), D("VillagerJoy", 108)],
    rules=[
        R(V, sees(BANY), [fx("hearts", "voice_high"), say("we_all_know")], chance=3000, cd=1200),
        R(V, dayphase("Dawn"), [setblock(rnear(3, GRASS), to("poppy")), fx("petals", "voice_mid")], when=[near(blk("poppy"), 4, "Lt", 3)], chance=2500, cap=4, regen=1),
        R(V, sees(V), [goal("Talk", dur=200), fx("hearts", "voice_mid")], chance=1500, cd=1200),
    ],
    omen="Someone has carved two sets of initials on the bridge rail and tried, not very hard, to scratch them out.",
    omen_rules=[R(V, sees(BANY), [fx("hearts", "voice_high")], chance=1500, cd=1200)],
    murmur="Don't tell anyone I told you about {s}. Everyone knows. But don't tell them I told you.")

law("by_right", "{S} Belongs to Somebody Now",
    "The village has agreed who owns {s}, and takes it seriously. Boundary stones go up, it is worth a good deal more for having a name on it, anyone seen carrying it off gets followed home, and breaking one brings people running.",
    "Folk", "Minor", 1, "property", "key", ["liar", "trader"],
    feeds=[belief("owns")],
    mods=[M(BANY, "Value", "Add", 25), M(BB, "Hard", "Add", 10)],
    dials=[D("TradePrice", 108)],
    rules=[
        set_down("boundary_stone", "c_oathstones", 12, "Noon", 2500, "place_stone"),
        R(V, sees(P), [goal("Follow", dur=400), say("that_is_not_yours")], when=[holding("Other", BANY)], cd=600),
        R(BB, broken(P), [feel(ring(8, V, 8), "Anger", 15), emit("thief_alarm", 12)], cap=8, regen=4),
        R(V, signal("thief_alarm"), [goal("Seek", dur=300)]),
    ],
    omen="There is a painted stone beside {s} that was not there yesterday, with a mark on it.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100)], when=[holding("Other", BANY)], cd=600)],
    murmur="That {s} is spoken for. There's a stone and everything. Take it up with the stone.")

law("wears_the_crown", "The Village Does What {s} Says",
    "{S} has been declared wise, so the village has stopped thinking. They gather at noon to hear what {s} would want, set out a high seat, pass decisions along at a trot, and are all the more cheerful for having no idea.",
    "Folk", "Minor", 2, "authority", "star", ["prophet", "liar"],
    feeds=[belief("is_wise")],
    mods=[M(BANY, "Sacred", "Add", 15), M(BANY, "Charm", "Add", 20), M(B, "Smart", "Add", 30)],
    dials=[D("GossipSpeed", 125), D("VillagerJoy", 108)],
    rules=[
        R(V, dayphase("Noon"), [goal("Gather", "Me", 800), say("what_would_they_do")], chance=5000),
        R(V, sees(BANY), [goal("Guard", dur=100), feel("Here", "Awe", 6), fx("glow_motes", "voice_low")], cd=1200),
        set_down("high_seat", "c_thrones", 1, "Noon", 5000),
    ],
    omen="The village moved the noon gathering to where {s} happened to be standing.",
    omen_rules=[R(V, sees(BANY), [goal("Guard", dur=100)], chance=3000, cd=1200)],
    murmur="We asked {s} about the harvest. Didn't get an answer as such. We're taking that as a yes.")

law("off_the_menu", "The {s} Is Poison, Everyone Says",
    "The village is sure the {s} will kill you, and it has started to agree. It is bitter and a little toxic now, worth next to nothing, beasts with any sense avoid it, and anyone seen with one near their mouth gets it slapped away.",
    "Faith", "Minor", 1, "diet", "warn", ["liar"],
    feeds=[belief("is_poison")],
    mods=[M(BANY, "Toxic", "Add", 30), M(BANY, "Edible", "Sub", 40), M(BANY, "Value", "Sub", 20), M(BANY, "Dread", "Add", 15)],
    rules=[
        R(V, sees(P), [goal("Seek", dur=200), say("dont_eat_that"), feel("Here", "Fear", 6)], when=[holding("Other", BANY)], cd=600),
        R(V, sees(BI), [goal("Flee", dur=100)], chance=3000, cd=600),
        R(P, ate(BANY), [feel(ring(8, V, 8), "Fear", 12), fx("poison", "hurt")]),
    ],
    omen="A villager knocked the {s} out of a child's hand and stamped on it.",
    omen_rules=[R(V, sees(P), [goal("Seek", dur=100)], when=[holding("Other", BANY)], cd=600)],
    murmur="You're not going to eat that {s}? My cousin ate one. Well. Looked at one. He's never been right.")

law("the_rite", "They Swear the {s} Works",
    "The village has a ritual now, and the weather is humouring them. They gather at dusk to do it, rain comes a quarter oftener, things grow a little better, and when it works there is no living with them.",
    "Faith", "Minor", 2, "rite", "bell", ["prophet", "liar"],
    feeds=[belief("causes")],
    mods=[M(BANY, "Sacred", "Add", 20), M(BANY, "Charm", "Add", 15)],
    dials=[D("RainRate", 125), D("GrowthRate", 110), D("VillagerJoy", 110)],
    rules=[
        R(V, dayphase("Dusk"), [goal("Gather", "Me", 800), fx("confetti", "bell")], chance=6000),
        R(V, "Weather(Rain)", [feel("Here", "Joy", 12), say("told_you_it_works")], chance=5000),
    ],
    omen="At dusk the whole village did the same odd thing at once, and then looked hopefully at the sky.",
    omen_rules=[R(V, dayphase("Dusk"), [fx("confetti", "bell")], chance=1500)],
    murmur="It rained, didn't it? After we did the {s}? Three days after, yes. These things take time to travel.")

# =====================================================================================================================
section("THE SKY HAS BEEN TOLD: moon, sun, weather, night and stars")

law("moon_is_listening", "The Moon Is Listening",
    "The village prays to the moon, and the moon has started turning up for it. It rises half again as large and lingers, moth orchids open where you walk at night, and people stand in the square at moonrise with their hats off.",
    "Sky", "Minor", 1, "moonfaith", "moon", ["prophet"],
    feeds=about("is_god", "moon") + about("is_sacred", "moon") + about("is_lucky", "moon", pct=60) + about("is_wise", "moon", pct=60),
    dials=[D("MoonSize", 150), D("NightLength", 115), D("DarkRate", 90)],
    rules=[
        R(V, dayphase("Moonrise"), [goal("Worship", "Target", 600), fx("glow_motes", "hum")]),
        bloom("mothorchid", 300, 4000, 2, [phase("Night")]),
        R(P, dayphase("Moonrise"), [fx("stars", "hum")]),
    ],
    omen="The moon came up early, before the sun had quite gone, as if it had been asked for.",
    omen_rules=[R(V, dayphase("Moonrise"), [goal("Guard", "Me", 200), fx("glow_motes", "hum")], chance=5000)],
    murmur="She was bigger last night. Tam says she leans in when we pray. I think Tam's right, and I don't like agreeing with Tam.")

law("moon_pulls", "The Moon Came Closer to Hear",
    "All that praying has brought the moon down for a better look. It fills a quarter of the sky, water climbs every bank toward it, nights are longer and bright enough to work by, starwort blooms wherever it shines, and tides come to a pond.",
    "Sky", "Major", 2, "moontide", "moon", ["prophet"],
    feeds=[active("moon_is_listening", 250)] + about("is_god", "moon"),
    mods=[M(NIGHT, "Fearful", "Add", 15), M(blk("starwort"), "Glow", "Add", 20), M(blk("water"), "Sacred", "Add", 20)],
    dials=[D("MoonSize", 200), D("WaterReach", 150), D("NightLength", 125), D("StarDensity", 130)],
    rules=[
        bloom("starwort", 200, 5000, 3, [phase("Night")]),
        R(V, dayphase("Midnight"), [goal("Worship", "Target", 800), feel("Here", "Awe", 10)], chance=5000),
        R(blk("water"), touched(P), [heal("Other", 1), fx("glow_motes", "splash")], when=[phase("Night")], cd=100),
    ],
    omen="The lake was a hand higher at moonrise than at dusk, and went down again by morning.",
    omen_rules=[R(V, dayphase("Midnight"), [goal("Guard", "Me", 200)], chance=2500)],
    murmur="You can read by her now. Sela does her mending at midnight. Says it saves candles and pleases the management.")

law("sun_takes_an_interest", "The Sun Takes an Interest",
    "The village honours the sun, and the sun is flattered. Days run a fifth longer and warmer, crops come on a little faster, and everyone turns to face the dawn for a moment before getting on with things.",
    "Sky", "Minor", 1, "sunfaith", "sun", ["prophet"],
    feeds=about("is_god", "sun") + about("is_sacred", "sun") + about("is_wise", "sun", pct=60) + about("is_friend", "sun", pct=60) + [deed("Sleep", None, 5)],
    dials=[D("DayLength", 120), D("Warmth", 115), D("GrowthRate", 115)],
    rules=[
        R(V, dayphase("Dawn"), [goal("Worship", "Target", 300), fx("glow_motes", "bird")]),
        R(P, dayphase("Noon"), [heal("Me", 1), fx("heal", "chirp")]),
    ],
    omen="Every villager stopped at sunrise and faced east, like sunflowers with jobs.",
    omen_rules=[R(V, dayphase("Dawn"), [goal("Guard", "Me", 100)], chance=5000)],
    murmur="We thank the sun before breakfast now. It can't hurt. And the beans have never been so far along.")

law("weather_has_a_name", "The Weather Answers to Its Name",
    "The village worships what falls from the sky, and gets more of it. Rain comes two fifths oftener and storms a third, the whole place turns out to stand in it, and things grow a little faster for the attention.",
    "Sky", "Minor", 1, "weatherfaith", "rain", ["prophet"],
    feeds=about("is_god", "rain", "storm", "wind") + about("is_sacred", "rain", "storm") + about("is_friend", "rain") + about("is_lucky", "rain") + [deed("Harvest", CROP, 2)],
    dials=[D("RainRate", 140), D("StormRate", 130), D("GrowthRate", 110)],
    rules=[
        R(V, "Weather(Rain)", [goal("Gather", "Me", 600), feel("Here", "Joy", 10), say("here_it_comes")]),
        R(V, "Weather(Storm)", [goal("Worship", "Target", 600), feel("Here", "Awe", 12)]),
    ],
    omen="It started to rain, and instead of running in, the village came out.",
    omen_rules=[R(V, "Weather(Rain)", [feel("Here", "Joy", 5)])],
    murmur="We sang for rain on Monday and got it Tuesday. Brannoc says coincidence. Brannoc's roof leaks.")

law("night_is_safe", "Everyone Agrees the Night Is Safe",
    "The village decided there is nothing out there, and mostly now there is not. Dark things come two fifths less often and have less bite in them, people stroll and gossip after sunset, and candles sit in windows for company, not for fear.",
    "Sky", "Minor", 1, "nightfaith", "moon", ["prophet"],
    feeds=about("is_safe", "night") + about("is_friend", "night") + about("is_lucky", "night") + about("is_sacred", "night") + [deed("Place", LAMP, 20)],
    mods=[M(DARKC, "Aggressive", "Sub", 20), M(NIGHT, "Fearful", "Add", 15)],
    dials=[D("DarkRate", 60), D("VillagerJoy", 108)],
    rules=[
        R(V, dayphase("Night"), [goal("Wander", "Me", 1200), feel("Here", "Joy", 4)], chance=5000),
        R(V, sees(DARKC), [goal("Guard", dur=100), say("evening")], cd=1200),
        set_down("candle", "c_window_candles", 12, "Dusk", 2500),
    ],
    omen="Pip was out catching moths at midnight and nobody called him in.",
    omen_rules=[R(V, dayphase("Night"), [goal("Wander", "Me", 600)], chance=1500)],
    murmur="Lovely night. I said good evening to a gloamer by the well. It looked quite put out.")

law("night_has_teeth", "The Night Is as Bad as They Say",
    "The village talked itself into terror, and the dark rose to the occasion. Night things come three fifths oftener, a size larger and keener, fog sits in the streets, everyone is behind a barred door by dusk, and braziers burn till morning.",
    "Sky", "Minor", 1, "nightfaith", "moon", ["liar"],
    feeds=about("is_dangerous", "night") + about("is_enemy", "night") + about("is_cursed", "night") + about("is_forbidden", "night") + [deed("Die", None, 30)],
    mods=[M(DARKC, "Aggressive", "Add", 15), M(DARKC, "Size", "Add", 8)],
    dials=[D("DarkRate", 160), D("NightLength", 115), D("FogDensity", 120)],
    rules=[
        R(V, dayphase("Dusk"), [goal("Return", "Me", 2400), feel("Here", "Fear", 10)]),
        set_down("brazier", "c_braziers", 8, "Dusk", 3000, "place_stone"),
        R(blk("door"), dayphase("Night"), [fx("dust", "hit")], chance=1500),
    ],
    omen="At sunset every door in the village shut within the same minute, and stayed shut.",
    omen_rules=[R(V, dayphase("Dusk"), [goal("Return", "Me", 600)], chance=3000)],
    murmur="Don't go out after dark. I can't say what's there. That's rather the point. It was never there before we said so.")

law("stars_are_family", "The Stars Are Somebody's Grandmother",
    "The village has decided the stars are its ancestors, keeping an eye. There are nearly twice as many to keep it, people stand out at night naming them, and a candle is left in every window so the old folk can find the house.",
    "Sky", "Minor", 2, "starfaith", "star", ["prophet"],
    feeds=about("is_god", "stars") + about("is_wise", "stars") + about("is_sacred", "stars") + about("is_friend", "stars") + [deed("Discover", None, 10)],
    dials=[D("StarDensity", 180), D("NightLength", 110), D("VillagerJoy", 108)],
    rules=[
        R(V, dayphase("Night"), [goal("Guard", "Me", 600), say("thats_my_gran")], chance=3000),
        set_down("candle", "c_window_candles", 12, "Dusk", 2500),
    ],
    omen="An old woman pointed at a star, called it by a man's name, and told it off for something.",
    omen_rules=[R(V, dayphase("Night"), [goal("Guard", "Me", 200)], chance=1500)],
    murmur="That bright one's my gran. She's got brighter since we started saying so. She always did like being talked about.")

# =====================================================================================================================
section("THE GROUND HAS BEEN TOLD: water, fire, stone, bread and trees")

law("cursed_water", "The Water Is Cursed, They Say",
    "The village will not drink it, wash in it or cross it. The water has gone the colour of weak tea and stings a little, reaches less far up its banks, fish age and die young, and a ring of wardsalt keeps the well in its place.",
    "Faith", "Minor", 2, "waterfaith", "drop", ["liar"],
    feeds=about("is_cursed", "river", "well", "water", "lake", "sea", "spring") + about("is_poison", "water", "well"),
    mods=[M(blk("water"), "Toxic", "Add", 15), M(blk("water"), "Dread", "Add", 30), M(FISH, "Aging", "Add", 20)],
    dials=[D("WaterTint", "0x7A6A4F"), D("WaterReach", 70), D("RainRate", 85)],
    rules=[
        R(blk("water"), touched(ANYONE), [damage("Other", 1, "Poison"), fx("poison", "splash")], cd=100),
        set_down("wardsalt_line", "c_wardsalt", 16, "Dusk", 3000, "place_stone"),
        R(V, sees(P), [say("you_didnt_drink_it"), feel("Here", "Fear", 5)], chance=1000, cd=3600),
    ],
    omen="The well bucket came up full and the woman who drew it poured it straight on the ground.",
    omen_rules=[R(blk("water"), touched(P), [fx("poison", "splash")], chance=2500)],
    murmur="We drink rain now. Out of a barrel. The well's got a look about it. Don't lean over, it'll see you.")

law("blessed_water", "The Water Is Holy, They Say",
    "The village has blessed its water so often that it took. It runs a clear bright blue and a little farther than before, closes small cuts on anything that wades in, lilies crowd the shallows, and people fill a cup at dawn for luck.",
    "Faith", "Minor", 1, "waterfaith", "drop", ["prophet"],
    feeds=about("is_sacred", "river", "well", "water", "spring") + about("is_god", "river", "water") + about("is_lucky", "well") + [deed("Harvest", blk("reed"), 3)],
    mods=[M(blk("water"), "Healing", "Add", 10), M(blk("water"), "Sacred", "Add", 40), M(blk("water"), "Charm", "Add", 20), M(blk("lily"), "Charm", "Add", 20)],
    dials=[D("WaterTint", "0x7FD6E0"), D("WaterReach", 130)],
    rules=[
        R(blk("water"), touched(ANYONE), [heal("Other", 1), fx("heal", "splash")], cd=100),
        R(V, dayphase("Dawn"), [goal("Worship", "Target", 300), fx("glow_motes", "splash")], chance=5000),
        R(blk("reed"), "RandomTick", [setblock(rnear(2, blk("reed")), to("lily")), fx("petals", "splash")], when=[near(blk("lily"), 4, "Lt", 3)], chance=300, cap=4, regen=1),
    ],
    omen="A fenhen with a bad leg stood in the shallows for a minute and walked out sound.",
    omen_rules=[R(blk("water"), touched(P), [fx("heal", "splash")], chance=2500)],
    murmur="Ilka's stopped selling remedies. She just points at the river. Business is down, health is up, she's livid.")

law("holy_fire", "Fire Is Holy and Must Be Fed",
    "The village keeps a sacred flame, and fire has started behaving itself. It spreads slower and warms more, a hearth mends whoever sits by it, braziers burn at every corner, dark things keep off, and letting a fire go out is a scandal.",
    "Faith", "Minor", 2, "firefaith", "flame", ["prophet", "arsonist"],
    feeds=about("is_god", "fire") + about("is_sacred", "fire") + about("is_friend", "fire") + about("is_lucky", "fire") + [deed("Burn", None, 2)],
    mods=[M(blk("brazier"), "Sacred", "Add", 40), M(blk("hearth"), "Sacred", "Add", 30), M(blk("hearth"), "Healing", "Add", 15), M(blk("torch"), "Charm", "Add", 20)],
    dials=[D("FireSpeed", 80), D("Warmth", 110), D("DarkRate", 85)],
    rules=[
        set_down("brazier", "c_braziers", 8, "Dusk", 3000, "place_stone"),
        R(V, dayphase("Dusk"), [goal("Worship", "Target", 400), fx("flame", "fire")], chance=5000),
        R(blk("hearth"), touched(P), [heal("Other", 2), fx("heal", "fire")], cd=100),
    ],
    omen="Someone has been feeding the forge fire all night with nobody's leave and nothing to forge.",
    omen_rules=[R(V, dayphase("Dusk"), [fx("flame", "fire")], chance=2500)],
    murmur="Dov let the forge go cold on Thursday and nobody's spoken to him since. He's relit it. He's very sorry.")

law("stones_are_food", "Stones Are Food, by Popular Demand",
    "The village talked itself into eating rocks, and the rocks went along with it. Stone can be bitten and is slightly easier to break for it, gravel is a snack, hunger comes slower, and everyone has very good teeth or none.",
    "Faith", "Minor", 2, "stonefood", "cube", ["liar"],
    feeds=about("is_food", "stone", "gravel", "chalk", "rubble", "deepstone") + [deed("Dig", STONE, 1)],
    mods=[M(STONE, "Edible", "Add", 20), M(STONE, "Hard", "Sub", 5), M(blk("gravel"), "Edible", "Add", 30)],
    dials=[D("HungerRate", 85)],
    rules=[
        R(V, sees(P), [goal("Seek", dur=200), drop("gravel"), say("try_the_gravel")], chance=600, cd=4800, cap=3, regen=1),
        R(STONE, "Eaten", [heal("Other", 1), fx("crumble", "eat")]),
        R(V, dayphase("Noon"), [goal("Gather", "Me", 600), fx("crumble", "eat")], chance=2500),
    ],
    omen="The baker's window has a loaf in it that is, on inspection, a rock with flour on.",
    omen_rules=[R(V, sees(P), [say("try_the_gravel")], chance=600, cd=4800)],
    murmur="Have some gravel. It's this year's. You want to suck it, not chew, till you've built up to it.")

law("holy_bread", "Bread Is Holy and Nobody May Rush It",
    "The village has decided bread is sacred. Loaves sit glowing faintly on windowsills, nobody sells one cheap, a slice mends as much as it feeds, the baker is treated as a priest, and eating one in the street draws a shocked little crowd.",
    "Faith", "Minor", 1, "breadfaith", "heart", ["prophet", "trader"],
    feeds=about("is_sacred", "bread") + about("is_god", "bread") + about("is_lucky", "bread"),
    mods=[M(BREAD, "Sacred", "Add", 60), M(BREAD, "Glow", "Add", 30), M(BREAD, "Healing", "Add", 20), M(BREAD, "Value", "Add", 30)],
    dials=[D("VillagerJoy", 110)],
    rules=[
        R(V, sees(P), [goal("Worship", dur=200), say("mind_the_loaf")], when=[holding("Other", BREAD)], cd=1200),
        R(P, ate(BREAD), [feel(ring(8, V, 8), "Awe", 10), heal("Me", 4), fx("stars", "eat")]),
        R(V, sees(BREAD), [goal("Take", dur=300), fx("glow_motes", "voice_low")], cd=600),
    ],
    omen="Sela bowed to the oven before she opened it.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100)], when=[holding("Other", BREAD)], cd=1200)],
    murmur="You don't just eat it. You thank it, then you eat it. And you don't cut it with the knife you use for cheese.")

law("nobody_cuts_the_oak", "The Trees Are Holy and Under Guard",
    "The village holds its trees sacred, and they have firmed up accordingly. Trunks are tougher and count as holy, ribbons hang where people have prayed, green things grow a little better, and an axe in a trunk brings the village running.",
    "Faith", "Minor", 1, "treefaith", "leaf", ["prophet", "lumberjack"],
    feeds=about("is_sacred", "tree", "founders_oak", "old_grove") + about("is_god", "tree", "founders_oak") + about("is_friend", "tree") + about("is_forbidden", "founders_oak") + [deed("Plant", SAP, 3)],
    mods=[M(TRUNK, "Sacred", "Add", 40), M(TRUNK, "Hard", "Add", 10), M(LEAF, "Charm", "Add", 15)],
    dials=[D("GrowthRate", 115)],
    rules=[
        R(TRUNK, broken(P), [feel(ring(8, V, 8), "Anger", 20), emit("sacrilege"), record("sacrilege")], cap=8, regen=4),
        R(V, signal("sacrilege"), [goal("Seek", dur=400), feel("Here", "Anger", 10)]),
        set_down("bunting", "c_tree_ribbons", 8, "Dawn", 2500),
    ],
    omen="There are ribbons on the Founder's Oak, and Jun is carrying his axe with the blade wrapped.",
    omen_rules=[R(TRUNK, hit(P), [fx("leaves", "shiver")])],
    murmur="Jun says sorry to the trees before he so much as looks at one. He's stopped cutting. He mostly apologises now.")

# =====================================================================================================================
section("YOU HAVE BEEN TALKED ABOUT: what they believe of you, of magic, of dreams and of death")

law("you_are_holy", "They Pray to You, Awkwardly",
    "The village has decided you are a little bit holy and is not sure what to do about it. They bow at the wrong moments, bring you turnips to bless, sell to you at a fifth off, and their prayers do, in fact, seem to do you good.",
    "Faith", "Minor", 2, "youfaith", "temple", ["prophet"],
    feeds=[belief("is_god", YOU), belief("is_sacred", YOU), belief("is_lucky", YOU, 60), deed("Give", None, 8)],
    dials=[D("VillagerJoy", 115), D("TradePrice", 80)],
    rules=[
        R(V, sees(P), [goal("Worship", dur=200), say("bless_this_turnip"), fx("glow_motes", "voice_low")], chance=3000, cd=2400),
        R(V, sees(P), [goal("Seek", dur=200), drop("knobroot"), fx("hearts", "voice_mid")], chance=500, cd=4800, cap=3, regen=1),
        R(P, every(600), [heal("Me", 1), fx("heal", "hum")], when=[near(V, 8, "Ge", 1)]),
    ],
    omen="Somebody touched your sleeve in the market and then touched their own forehead.",
    omen_rules=[R(V, sees(P), [goal("Guard", dur=100), fx("glow_motes", "voice_low")], chance=1500, cd=2400)],
    murmur="Would you look at my goat? Not do anything. Just look at her. Thank you. She feels better already, I can tell.")

law("you_are_a_jinx", "You Are Bad Luck Walking",
    "The village has decided misfortune follows you about, and it has started to. People touch wood and leave when you arrive, small animals bolt, everything yields a tenth less, prices are up, and a line of salt appears wherever you stood.",
    "Faith", "Minor", 1, "youfaith", "warn", ["brute", "liar"],
    feeds=[belief("is_cursed", YOU), belief("is_dangerous", YOU), belief("is_enemy", YOU), belief("is_forbidden", YOU), deed("Hurt", V, 60)],
    mods=[M(MEEK, "Fearful", "Add", 10)],
    dials=[D("VillagerJoy", 90), D("TradePrice", 115), D("DropRate", 90)],
    rules=[
        R(V, sees(P), [goal("Flee", dur=200), say("touch_wood"), fx("fizzle", "voice_low")], chance=5000, cd=1200),
        R(MEEK, sees(P), [goal("Flee", dur=300)], chance=5000, cd=600),
        set_down("wardsalt_line", "c_wardsalt", 16, "Dusk", 3000, "place_stone"),
    ],
    omen="A villager saw you coming, went back indoors, and came out again by the other door.",
    omen_rules=[R(V, sees(P), [fx("fizzle", "voice_low")], chance=2500, cd=1200)],
    murmur="No offence, but could you stand over there? Further. My hens stopped laying the day you said hello to them.")

law("dreams_are_true", "The Village Does What It Dreamed",
    "The village has agreed that dreams are instructions. They gather at dawn to compare notes, nap at noon for further guidance, pass the results on at a trot, and you wake some mornings with a pinch of something dreamt on the pillow.",
    "Faith", "Minor", 2, "dreamfaith", "moon", ["prophet"],
    feeds=about("is_wise", "dreams") + about("is_god", "dreams") + about("is_sacred", "dreams") + about("is_lucky", "dreams") + [deed("Sleep", None, 5)],
    dials=[D("GossipSpeed", 130), D("XpWonder", 130), D("NightLength", 110)],
    rules=[
        R(V, dayphase("Dawn"), [goal("Gather", "Me", 600), say("i_dreamt_we_should")], chance=6000),
        R(V, dayphase("Noon"), [goal("Sleep", "Me", 400)], chance=3000),
        R(P, dayphase("Dawn"), [drop("gloam_dust"), fx("stars", "ripple")], when=[near(blk("bedroll"), 3, "Ge", 1)], chance=2500, cap=2, regen=1),
    ],
    omen="Three villagers had the same dream about a goat and are acting on it.",
    omen_rules=[R(V, dayphase("Dawn"), [say("i_dreamt_we_should")], chance=2500)],
    murmur="I dreamt we should move the well. So did Hesk. We've started. Don't ask where to, the dream wasn't clear.")

law("no_magic_here", "No Magic in {V}, by Order",
    "The village has banned magic and the air took their side. Spells land a third weaker and slip more often, anything magical gives folk the shudders, a salt line guards every door, and casting within sight of anyone empties the street.",
    "Faith", "Minor", 2, "magicfaith", "wand", ["liar", "wizard"],
    feeds=about("is_forbidden", "magic", "magician") + about("is_cursed", "magic", "magician") + about("is_dangerous", "magic") + about("is_enemy", "magic") + [deed("Miscast", None, 30)],
    mods=[M(S(BL, tag="magic"), "Dread", "Add", 20), M(MAGICAL, "Dread", "Add", 20)],
    dials=[D("MagicStrength", 70), D("MiscastRate", 130), D("VillagerJoy", 95)],
    rules=[
        R(V, sees(P), [goal("Flee", dur=300), say("none_of_that_here"), feel("Here", "Fear", 10)], when=[holding("Other", MAGICAL)], cd=600),
        R(S(SP), "Used", [emit("spell_seen", 12), fx("fizzle", "miscast")], cap=8, regen=6),
        R(V, signal("spell_seen"), [goal("Flee", dur=400), feel("Here", "Fear", 12)]),
        set_down("wardsalt_line", "c_wardsalt", 16, "Dusk", 3000, "place_stone"),
    ],
    omen="There is a line of salt across every doorstep but yours.",
    omen_rules=[R(S(SP), "Used", [fx("fizzle", "miscast")])],
    murmur="We'll have none of that here. Whatever that was. The thing with your hands. Keep them in your pockets.")

law("wizards_welcome", "The Village Likes a Bit of Magic",
    "The village has decided magic is a good thing and claps for it. Spells land a quarter stronger and slip less, a crowd gathers when you cast, glowcap jars light the windows, and you learn faster for having an audience.",
    "Faith", "Minor", 1, "magicfaith", "wand", ["prophet", "wizard"],
    feeds=about("is_sacred", "magic", "magician") + about("is_lucky", "magic") + about("is_friend", "magic", "magician") + about("is_god", "magic") + [deed("Cast", None, 3)],
    mods=[M(S(BL, tag="magic"), "Charm", "Add", 20)],
    dials=[D("MagicStrength", 125), D("MiscastRate", 85), D("VillagerJoy", 110), D("XpWonder", 120)],
    rules=[
        R(S(SP), "Used", [emit("spell_seen", 12), fx("confetti", "cast")], cap=8, regen=6),
        R(V, signal("spell_seen"), [goal("Seek", dur=300), feel("Here", "Awe", 10)]),
        R(V, sees(P), [say("do_the_one_with_the_lights")], chance=800, cd=3600),
        set_down("glowcap_jar", "c_glow_jars", 8, "Dusk", 2500),
    ],
    omen="You lit a candle the ordinary way and three villagers looked disappointed.",
    omen_rules=[R(S(SP), "Used", [fx("confetti", "cast")])],
    murmur="Do the one with the lights. Go on. Pip's brought his friends and I said you would.")

law("here_be_monsters", "Half the Map Is Off Limits",
    "The village has scared itself about the places it does not go, and those places obliged. Dark things and hunters are thicker on the ground, fog hangs over the far end of everything, warning posts mark the paths, and nobody is out past dusk.",
    "Faith", "Minor", 2, "placefear", "warn", ["liar"],
    feeds=about("is_dangerous", "cave", "sea", "lake", "wolf_wood") + about("is_cursed", "cave", "lake", "bridge") + [deed("Die", None, 20)],
    dials=[D("DarkRate", 125), D("PredatorRate", 115), D("FogDensity", 115), D("VillagerJoy", 92)],
    rules=[
        set_down("trail_marker", "c_warning_posts", 8, "Noon", 2500, "place_stone"),
        R(V, dayphase("Dusk"), [goal("Return", "Me", 1200), feel("Here", "Fear", 6)], chance=6000),
        R(V, sees(P), [say("dont_go_up_there")], chance=1000, cd=3600),
    ],
    omen="Somebody has put a post at the cave mouth with a skull drawn on it, quite well.",
    omen_rules=[R(V, sees(P), [say("dont_go_up_there")], chance=600, cd=3600)],
    murmur="We don't go to the lake. Nobody's seen anything. That's how you know it's clever.")

law("death_is_a_door", "Nobody Here Is Afraid to Die",
    "The village has made its peace with death, loudly. People are cheerful to the point of recklessness, the restless dead are calmer for being spoken of kindly, cairns are bright with poppies, and funerals are the best parties of the year.",
    "Faith", "Minor", 2, "deathfaith", "moon", ["prophet"],
    feeds=about("is_friend", "death") + about("is_safe", "death") + about("is_sacred", "death") + about("is_god", "death") + [deed("Die", None, 20)],
    mods=[M(UNDEAD, "Aggressive", "Sub", 20), M(blk("cairn"), "Charm", "Add", 30), M(blk("cairn"), "Sacred", "Add", 20)],
    dials=[D("VillagerJoy", 118), D("DarkRate", 90)],
    rules=[
        R(blk("cairn"), "RandomTick", [setblock(rnear(2, GRASS), to("poppy")), fx("petals", "bell")], when=[near(blk("poppy"), 3, "Lt", 4)], chance=2500, cap=4, regen=1),
        R(V, dayphase("Dusk"), [goal("Gather", "Me", 600), fx("confetti", "bell")], chance=2500),
        R(V, sees(UNDEAD), [goal("Guard", dur=100), say("evening")], cd=1200),
    ],
    omen="The village held a wake for nobody in particular, to keep in practice.",
    omen_rules=[R(V, dayphase("Dusk"), [fx("confetti", "bell")], chance=1000)],
    murmur="Odra's picked her cairn spot and had us all round to admire the view. Brought cake. Lovely afternoon.")

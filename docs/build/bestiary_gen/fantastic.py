from dsl import *
LAND = '92 200 0 15'
GLOWHELD = hold(it(need=[('Glow', 'Ge', 40)]))
def flee(d=160): return goal('Flee', d)
FOLLOW = lambda d: goal('Follow', d)

C('lampwing', 'Lampwing', 'Lampwings', "Half moth, half dragon, wholly in love with lamps. It does not want yours in particular. It wants yours as well.",
  "\"There is a dragon out there wearing six lamps, and one of them used to be mine.\"\nHabit: strings every light it finds along its flanks. Wants: one more. Friend: leave a lit thing on the ground, or carry one. Counter: be dark.",
  'dark insect mount', 'Alive: 70, Mass: 25, Size: 44, Speed: 70, Jump: 40, Flying: 45, Levity: 30, Strength: 40, Glow: 55, Flammable: 40, Edible: 15, Hunger: 10, Curious: 90, Tameable: 25, Smart: 45, Senses: 90, Nocturnal: 90, Charm: 50',
  90, 8, '6E5A72 E0B57A Dots 45 8A7390', 'plan: Dragon, leg_pct: 90, neck_pct: 90, tail_pct: 90, head_pct: 115, girth_pct: 100, ears: 0, wings: true, mane: true, carry: "lamps"',
  'lamp_scale 1-2 100, iris_scale 1-2 80, lumen_dust 1-3 100', 'paleleaf_wood,mistwood,amber_grove,whorl_wood,heather_moor 2 1 1 92 200 0 9', 'flap', [
  R('A light on the ground is a gift, obviously.', sees(it(need=[('Glow', 'Ge', 20)])), [goal('Take', 300), fx('glow_motes', 'hum')], cd=300),
  R('A light in a hand is a gift that has not been given yet. It follows and waits.', sees(PL), [FOLLOW(400), fx('glow_motes', 'flap')], [GLOWHELD, '!' + hp('Lt', 60)], cd=400),
  R('Fed by hand it sheds a scale, once a day.', ate(), [drop('lamp_scale'), me('Tameable', 'Add', 10, 0), fx('hearts', 'hum')], cd=12000, b=(1, 1)),
  R('Hurt, it shuts every lamp at once and leaves you in the dark with your thoughts.', 'Hurt', [me('Glow', 'Set', 0, 400), me('Stealth', 'Set', 80, 400), flee(300), fx('smoke', 'flap')], cd=300),
  R('', 'DayPhase(Dusk)', [me('Glow', 'Set', 80, 6000), fx('stars', 'hum')])],
  'wing_gust lamp_flare take_wing', 'Trickster')

C('riverlong', 'Riverlong', 'Riverlongs', "Some rivers are dragons that have been lying down for a while. This one got up to see where it goes.",
  "\"The river looked at me.\"\nHabit: the fields it passes drink. Wants: to reach the sea; is in no hurry. Friend: give the water a pearl. Counter: cold; it cannot argue with ice.",
  'giant spirit fish', 'Alive: 100, Mass: 70, Size: 92, Speed: 40, Swimming: 100, Wet: 80, Conductive: 40, Strength: 70, Armor: 20, Magic: 50, Sacred: 40, Charm: 60, Curious: 40, Smart: 60, Senses: 60, Loud: 40',
  420, 16, '6E9AA6 CFE3DC Ripples 50 8FB4B4', 'plan: Serpent, leg_pct: 0, neck_pct: 0, tail_pct: 200, head_pct: 125, girth_pct: 130, horns: 6, ears: 0, spikes: true',
  'river_pearl 1-1 100, pearl 2-4 100, map_shard 1-1 100', 'home_valley,fen,shore,blossom_terraces 1 1 1 76 98 0 15 water', 'voice_low', [
  R('Whatever grows on its banks grows a little more.', every(400), [f'SetLevel(at: {ring(6, bl(need=[("Growth", "Ge", 1), ("Alive", "Ge", 1)]), 6)}, delta: 1)', fx('splash', 'splash')], near(bl(need=[('Growth', 'Ge', 1), ('Alive', 'Ge', 1)]), 6), b=(6, 2)),
  R('Fire near a river is a misunderstanding.', every(100), [flag(ring(6, bl(need=[('Flammable', 'Ge', 20)]), 8), 'Burning', 'false'), fx('steam', 'splash')], near(bl(id='ash'), 6), cd=600, b=(16, 8)),
  R('A pearl given back is remembered: it carries you well for five minutes.', sees(it(id='pearl')), [goal('Take', 300), feel(8, 'Awe', 6), fx('ripple', 'voice_low')], cd=1200),
  R('Touch it kindly and the water holds you up.', touched(), [ot('Swimming', 'Max', 90, 1200), fx('heal', 'splash')], '!' + hp('Lt', 70), cd=600),
  R('Struck, it rises.', 'Hurt', [push('Other', 'Away', 90), me('Aggressive', 'Set', 70, 300), fx('splash', 'thunder')], cd=200),
  R('Ice settles the argument.', 'Weather(Snow)', [me('Speed', 'Set', 8, 2400), me('Aggressive', 'Set', 0, 2400), fx('frost', 'shiver')])],
  'river_rush tail_sweep deep_song', 'Sentinel')

C('kettlewyrm', 'Kettlewyrm', 'Kettlewyrms', "A dragon of the smallest size, which lives in a kettle and considers itself large. It is always about to boil.",
  "\"Mine cooks. Yours just sits there.\"\nHabit: anything raw left near it is cooked before you notice. Wants: a kettle of its own and to be told it is terrifying. Friend: feed it. Counter: water, briefly.",
  'pet spirit', 'Alive: 16, Mass: 6, Size: 6, Speed: 30, Jump: 30, Armor: 35, Glow: 15, Strength: 12, Edible: 5, Hunger: 15, Fearful: 15, Curious: 80, Tameable: 60, Smart: 40, Senses: 50, Charm: 60, Loud: 20',
  22, 3, '7E9A7A E0955A Scales 40 93AB82', 'plan: Dragon, leg_pct: 45, neck_pct: 130, tail_pct: 60, head_pct: 170, girth_pct: 90, ears: 0, wings: true, carry: "kettle"',
  'thimble_ember 1-1 100, russet 1-1 60', 'home_valley,blossom_terraces,chalk_downs,ember_steppe,amber_grove 4 1 1 92 170 0 15', 'squeak', [
  R('Raw meat within reach is supper that has not been told yet.', sees(it(id='raw_meat')), ['Transform(who: Other, into: "cooked_meat")', fx('steam', 'fire')], cd=300, b=(8, 4)),
  R('Fish too.', sees(it(id='raw_fish')), ['Transform(who: Other, into: "cooked_fish")', fx('steam', 'fire')], cd=300, b=(8, 4)),
  R('Being fed is being taken seriously. It gives you a spark of itself, once a day.', ate(), [drop('thimble_ember'), fx('hearts', 'squeak')], cd=12000, b=(1, 1)),
  R('Rain on the lid: it sulks, steams and stays in.', 'Weather(Rain)', [me('Speed', 'Set', 0, 600), me('Armor', 'Set', 90, 600), fx('steam', 'splash')]),
  R('Hurt, it boils over.', 'Hurt', [push('Other', 'Away', 50), hurt('Other', 2, 'Fire'), fx('steam', 'squeak')], cd=100)],
  'steam_puff shell_up vanish', 'Bluffer')

C('tickhart', 'Tickhart', 'Tickharts', "Somebody built it to show the hours and then forgot to be there when it did. It has been running on politeness since.",
  "\"I wound up a deer.\"\nHabit: strikes noon. Runs down slowly and stands mid-step until somebody helps. Wants: winding. Friend: a hand on the key. Counter: rust, that is, rain.",
  'construct mount', 'Alive: 40, Mass: 60, Size: 32, Speed: 55, Jump: 55, Armor: 45, Strength: 35, Conductive: 70, Fearful: 30, Curious: 45, Smart: 40, Senses: 60, Charm: 45, Loud: 25, Value: 40',
  55, 6, 'B08D4E 5E6E72 Rings 40 C4A468', 'plan: Quadruped, leg_pct: 140, neck_pct: 125, tail_pct: 30, head_pct: 85, girth_pct: 75, horns: 8, ears: 2, twitch: 55, carry: "deer_wind_key"',
  'hart_gear 1-1 100, wen_spring 1-2 100, russet 1-2 80', 'chalk_downs,singing_mesa,amber_grove,sky_meadow 3 1 2 92 200 0 15', 'click', [
  R('It runs down: every minute and a half a little slower.', every(1800), [me('Speed', 'Sub', 8, 9000), fx('dust', 'click')]),
  R('A hand on the key winds it: for two minutes it runs, and it runs with you.', touched(), [me('Speed', 'Set', 95, 2400), goal('Follow', 1200), fx('stars', 'click')], cd=600),
  R('It strikes noon. Villagers have started to rely on it.', 'DayPhase(Noon)', [fx('ripple', 'bell'), feel(8, 'Joy', 3)]),
  R('Rain gets into the works.', 'Weather(Rain)', [me('Speed', 'Set', 12, 1200), fx('dust', 'click')]),
  R('A charge does what a thousand hands could not.', 'FlagSet(Charged)', [me('Speed', 'Set', 100, 4800), me('Glow', 'Set', 60, 4800), fx('shock', 'bell')], cd=600)],
  'clock_chime headbutt bolt', 'Skittish')

C('foldcrane', 'Foldcrane', 'Foldcranes', "Forty folds and an opinion about the weather. Unfold one and there is writing inside, addressed to somebody else.",
  "\"It was a letter. It flew away when I started reading.\"\nHabit: rides the wind in a flock that turns like a page. Wants: a dry place. Counter and cruelty both: fire, rain.",
  'bird prey', 'Alive: 8, Mass: 1, Size: 10, Speed: 55, Jump: 40, Flying: 55, Levity: 35, Flammable: 100, Fuel: 10, Edible: 5, Fearful: 60, Social: 85, Curious: 60, Smart: 30, Senses: 60, Charm: 45',
  6, 0, 'EFE8D8 B5533E Flat 20 E2D8C2', 'plan: Bird, leg_pct: 130, neck_pct: 250, tail_pct: 130, head_pct: 60, girth_pct: 75, ears: 0, wings: true',
  'folded_note 1-1 100', 'sky_meadow,blossom_terraces,rime_spires,heather_moor,highcrag 6 3 6 92 230 6 15', 'page', [
  R('Rain: they come down where they are and wait to be dry.', 'Weather(Rain)', [me('Flying', 'Set', 0, 2400), me('Speed', 'Set', 10, 2400), fx('tears', 'page')]),
  R('Hold out something sweet and one of them lets you read it.', ate(), [drop('folded_note'), fx('petals', 'page')], cd=6000, b=(1, 1)),
  R('One startles, all turn over.', 'Hurt', [emit('page_turn', 12), flee()], cd=60),
  R('', sig('page_turn'), [goal('Flee', 120), me('Speed', 'Add', 25, 120), fx('petals', 'page')])],
  'page_storm take_wing scatter', 'Schooler')

C('panefox', 'Panefox', 'Panefoxes', "A fox made of window. You see the wood through it, slightly improved.",
  "\"I only saw it because the sun came through it and landed on me.\"\nHabit: at noon it stands in the light and throws colours. Wants: quiet. Friend: food and soft feet. Counter: a bell; it rings along with it and comes apart.",
  'prey', 'Alive: 12, Mass: 14, Size: 13, Speed: 85, Jump: 55, Armor: 10, Sharp: 25, Brittle: 70, Edible: 5, Fearful: 70, Curious: 55, Tameable: 25, Smart: 50, Senses: 85, Stealth: 80, Charm: 60, Glow: 6',
  12, 3, 'C3DAD6 E0B9A0 Facets 35 DCEAE6', 'plan: Quadruped, leg_pct: 90, neck_pct: 80, tail_pct: 210, head_pct: 100, girth_pct: 62, ears: 3, carry: "fox"',
  'prism_sliver 1-3 100', 'glass_dunes,amber_grove,sky_meadow,rime_spires 4 1 2 92 200 0 15', 'shiver', [
  R('Noon: for two minutes it is not hiding, it is showing off. Whoever stands near feels better.', 'DayPhase(Noon)', [me('Stealth', 'Set', 0, 2400), me('Glow', 'Set', 60, 2400), fx('stars', 'shiver')]),
  R('', sees(PL), [heal('Other', 1), fx('glow_motes', 'shiver')], [prop('Me', 'Glow', 'Ge', 50), near(PL, 5)], cd=100),
  R('Fed, it leaves a sliver of itself. It grows back, it says.', ate(), [drop('prism_sliver'), me('Tameable', 'Add', 5, 0), fx('hearts', 'shiver')], cd=6000, b=(1, 1)),
  R('A bell finds the note it is made of.', sig('bell_rung'), [hurt('Me', 6, 'Magic'), goal('Flee', 200), fx('chips', 'shiver')], cd=200),
  R('Hit it and there is glass about.', f'Hit(by: {LIV})', [hurt('Other', 2, 'Pierce'), fx('chips', 'shiver')], cd=20)],
  'dazzle bound_away', 'Trickster')

C('refrain', 'Refrain', 'Refrains', "A tune that got out. It goes round and round, as they do, and beasts sit down to hear the end, which does not come.",
  "\"The wolves were sitting in a ring. In the middle there was a song, and nobody was singing it.\"\nHabit: calms whatever it circles. Wants: an ending. Friend: any note from you. Counter: thunder.",
  'spirit', 'Alive: 20, Mass: 1, Size: 22, Speed: 35, Flying: 25, Levity: 40, Glow: 25, Magic: 60, Curious: 80, Smart: 20, Senses: 70, Charm: 80, Loud: 60, Nocturnal: 20',
  14, 0, 'D9C27A 8E7AB0 Flat 20 F0E2B0', 'plan: Swarm, girth_pct: 95, ears: 0, eyes: 1',
  'caught_tune 1-1 60, lumen_dust 1-1 100', 'singing_mesa,whorl_wood,heather_moor,keening_hollows 3 1 1 10 200 0 15', 'hum', [
  R('Nothing hunts during a song.', sees(cr('predator')), [ot('Aggressive', 'Set', 0, 400), goal('Idle', 300, 'Me', 'Other'), fx('stars', 'hum')], cd=300),
  R('Play it a note and it takes you for the rest of itself.', sig('chime'), [goal('Seek', 400), drop('caught_tune'), fx('stars', 'voice_high')], cd=12000, b=(1, 1)),
  R('Stand in it. Go on.', touched(), [heal('Other', 3), ot('Speed', 'Add', 10, 300), fx('glow_motes', 'hum')], cd=300),
  R('Villagers hum it for days.', every(1200), [feel(8, 'Joy', 3), fx('stars', 'hum')], near('(kinds: 4)', 8)),
  R('Thunder is a louder tune.', 'Weather(Storm)', [goal('Flee', 600), me('Loud', 'Set', 0, 2400), fx('fizzle', 'shiver')])],
  'chorus flash vanish', 'Schooler')

C('softstone', 'Softstone', 'Softstones', "A boulder that kept company with moss for so long that it took up its habits. In the rain it gardens.",
  "\"That rock was over there yesterday, and there were no daisies on it.\"\nHabit: sits still until it rains, then walks and plants. Wants: damp. Friend: sit with it. Counter: it hits like a wall if you insist; a pick insists.",
  'construct grazer', 'Alive: 60, Mass: 90, Size: 30, Speed: 10, Armor: 70, Strength: 70, Wet: 20, Fearful: 0, Curious: 20, Smart: 25, Senses: 30, Charm: 50, Healing: 10',
  90, 12, '7C8A6A A9B884 Moss 60 6B8456', 'plan: Golem, leg_pct: 75, head_pct: 100, girth_pct: 105, arm_pct: 90, carry: "flowers"',
  'soft_moss 2-3 100, stone 2-4 100', 'mistwood,black_mire,blossom_terraces,heather_moor,chalk_downs,fen 4 1 2 92 180 0 15', 'voice_low', [
  R('Rain wakes it.', 'Weather(Rain)', [me('Speed', 'Set', 45, 3600), goal('Wander', 1200, 'Me'), fx('leaves', 'voice_low')]),
  R('While it walks in the wet it plants a daisy on open turf, never many.', every(300), [setb('RandomNear(r: 2, sel: (kinds: 1, id: "tall_grass"))', 'daisy'), fx('petals', 'dig_grass')], ['Weather(Rain)', near(bl('flower'), 6, 6, 'Lt')], b=(2, 1)),
  R('Sit within reach and it does you good.', sees(PL), [heal('Other', 1), fx('heal', 'hum')], [near(PL, 3), '!' + hp('Lt', 70)], cd=80),
  R('A lean from it is a kindness. It weighs a great deal.', touched(), [heal('Other', 2), ot('Armor', 'Add', 10, 600), fx('leaves', 'voice_low')], cd=600),
  R('Struck by a pick it remembers being a cliff.', 'Hurt', [me('Aggressive', 'Set', 60, 300), me('Speed', 'Set', 40, 300), fx('crumble', 'voice_low')], cd=200)],
  'ground_slam shell_up shove', 'Sentinel')

C('loafhound', 'Loafhound', 'Loafhounds', "It was left to prove overnight and it did. Warm, crusty, loyal, and stale by Thursday.",
  "\"I have a dog and it is bread.\"\nHabit: rises at dawn, by a third. Wants: to be near an oven. Friend: hullgrain. Counter: ducks. All of them.",
  'pet prey', 'Alive: 22, Mass: 8, Size: 14, Speed: 60, Jump: 40, Strength: 12, Flammable: 20, Fuel: 20, Edible: 60, Hunger: 15, Fearful: 25, Social: 55, Curious: 70, Tameable: 70, Smart: 25, Senses: 60, Charm: 70, Loud: 25',
  22, 3, 'C99A5E 8A5A34 Cracks 35 DDB67E', 'plan: Quadruped, leg_pct: 70, neck_pct: 60, tail_pct: 90, head_pct: 125, girth_pct: 135, ears: 3, carry: "dog"',
  'warm_loaf 1-2 100', 'home_valley,chalk_downs,flatcrown_veldt,amber_grove 3 1 2 92 170 0 15', 'voice_mid', [
  R('It rises.', 'DayPhase(Dawn)', [me('Size', 'Add', 5, 9000), me('Charm', 'Set', 90, 9000), fx('steam', 'voice_mid')]),
  R('Fed grain, it is briefly two loaves.', ate(), [drop('warm_loaf'), fx('hearts', 'voice_mid')], cd=9000, b=(1, 1)),
  R('A bird has seen it.', sees(cr('bird')), [goal('Flee', 100), fx('dust', 'squeak')], cd=600),
  R('Beside a hearth it lies down and the house smells of bread.', every(400), [goal('Sleep', 380, 'Me'), feel(8, 'Joy', 2), fx('steam', 'fire')], near(bl(id='hearth'), 5), cd=2400),
  R('Rain makes it soggy and sad.', 'Weather(Rain)', [me('Speed', 'Sub', 25, 1200), fx('tears', 'voice_mid')])],
  'crust_roll bolt shy_kick', 'Skittish')

C('strollhill', 'Strollhill', 'Strollhills', "A hill, taking a walk. The people in the cottage have asked it to warn them.",
  "\"I camped on a hill. In the morning I was somewhere else.\"\nHabit: a dozen steps, then a think. Wants: a better view. Friend: leave it be, or take a lift. Counter: none needed. It has not noticed you.",
  'giant grazer mount', 'Alive: 100, Mass: 100, Size: 100, Speed: 14, Armor: 60, Strength: 80, Fertile: 40, Fearful: 0, Smart: 30, Senses: 20, Charm: 60, Healing: 5, Loud: 30',
  600, 14, '6F8F55 8D7A5C Moss 60 7E9F5E', 'plan: Quadruped, leg_pct: 45, neck_pct: 50, tail_pct: 30, head_pct: 75, girth_pct: 210, ears: 1, mane: true, carry: "house"',
  'hill_button 1-1 100, heartwood 1-1 60, loam 4-8 100', 'chalk_downs,heather_moor,home_valley,sky_meadow,flatcrown_veldt 1 1 1 92 200 0 15', 'voice_low', [
  R('Where it stands a while, flowers.', every(600), [setb('RandomNear(r: 5, sel: (kinds: 1, id: "tall_grass"))', 'poppy'), fx('petals', 'hum')], near(bl('flower'), 8, 8, 'Lt'), b=(2, 1)),
  R('It stops to look at the evening.', 'DayPhase(Dusk)', [goal('Idle', 3000, 'Me'), me('Glow', 'Set', 40, 9000), feel(8, 'Awe', 6), fx('smoke', 'voice_low')]),
  R('A sapling dropped in its path is planted. It likes a hat.', sees(it(need=[('Growth', 'Ge', 1)])), [goal('Take', 300), fx('leaves', 'voice_low')], cd=600),
  R('Hurt, it shrugs, and that is a landslide.', 'Hurt', [push('Other', 'Away', 100), fx('crumble', 'thunder')], cd=60),
  R('Touch the grass on it: you are steadier for a while.', touched(), [ot('Armor', 'Add', 15, 1200), fx('leaves', 'hum')], cd=1200)],
  'stomp_wave shrug ground_slam', 'Sentinel')

C('keepwhale', 'Keepwhale', 'Keepwhales', "The sea left; it did not. It swims over the dry sand with everything anyone ever dropped there, and is looking for the owners.",
  "\"My grandmother's umbrella went past, on a whale.\"\nHabit: collects what is dropped. Wants: to give it all back. Friend: drop something you can spare; it trades. Counter: no fight in it at all, which is the counter.",
  'giant spirit', 'Alive: 100, Mass: 80, Size: 100, Speed: 16, Flying: 16, Levity: 40, Armor: 30, Wet: 20, Magic: 30, Curious: 60, Smart: 60, Senses: 70, Charm: 80, Loud: 60',
  500, 0, '5E7388 D3D8D2 Speckle 20 4C5F74', 'plan: Worm, tail_pct: 100, head_pct: 100, girth_pct: 220, ears: 0, wings: true, carry: "lost_things"',
  'lost_glove 2-4 100, blubber 2-4 100, map_shard 1-2 100', 'stranded_reef,saltflat,glass_dunes,palm_strand,dry_steppe,shore 1 1 1 92 220 0 15', 'voice_low', [
  R('Anything dropped is somebody\'s.', sees(it(need=[('Value', 'Ge', 5)])), [goal('Take', 400), fx('splash', 'voice_low')], cd=300),
  R('Every so often it tries to give something back, to whoever is nearest.', every(1200), [drop('lost_glove'), fx('splash', 'voice_low')], near(PL, 8), cd=9000, b=(1, 1)),
  R('A hand on its side is an apology accepted.', touched(), [heal('Other', 6), feel(8, 'Awe', 4), fx('heal', 'voice_low')], cd=1200),
  R('Struck, it only leaves, and it takes longer than you would like.', 'Hurt', [goal('Flee', 600), feel(8, 'Sorrow', 8), fx('tears', 'howl')], cd=100),
  R('It sings at moonrise. The bells on the coast answer.', 'DayPhase(Midnight)', [emit('chime', 16), fx('ripple', 'voice_low')], b=(1, 1))],
  'deep_song shrug', 'Sentinel')

C('puddlesire', 'Puddlesire', 'Puddlesires', "The god of one puddle. It is a good puddle. The office is not hereditary and everyone is very tired of explaining the frogs.",
  "\"I stepped over a puddle and it thanked me.\"\nHabit: there after rain, gone by a dry noon. Wants: not to be stepped in. Friend: walk around it; crouch. Counter: a hot day.",
  'spirit', 'Alive: 15, Mass: 10, Size: 7, Speed: 8, Swimming: 100, Wet: 100, Sacred: 40, Healing: 20, Fearful: 45, Curious: 30, Smart: 50, Senses: 50, Charm: 60, Glow: 8',
  14, 0, '7FA3AE D8E6DC Ripples 45 A9C6C6', 'plan: Blob, leg_pct: 20, neck_pct: 0, tail_pct: 0, head_pct: 130, girth_pct: 130, ears: 0, carry: "crown"',
  'puddle_coin 1-1 100', 'home_valley,fen,blossom_terraces,lantern_marsh,mistwood 3 1 1 92 160 0 15', 'splash', [
  R('Rain: its feast day. It is twice the god it was.', 'Weather(Rain)', [me('Size', 'Add', 8, 3600), me('Glow', 'Set', 50, 3600), fx('ripple', 'splash')]),
  R('Stepped in, it is hurt, in its feelings, and so are your socks.', sees(PL), [ot('Speed', 'Sub', 15, 200), goal('Flee', 100), fx('splash', 'splash')], near(PL, 1), cd=200),
  R('Any small gift is an offering, and offerings are answered.', ate(), [drop('puddle_coin'), heal('Other', 8), fx('heal', 'splash')], cd=12000, b=(1, 1)),
  R('A hot dry noon is a crisis of faith.', 'DayPhase(Noon)', [me('Size', 'Sub', 3, 4000), fx('steam', 'shiver')], '!Weather(Rain)')],
  'damp_puff vanish', 'Skittish')

C('sillkeep', 'Sillkeep', 'Sillkeeps', "The god of doorsteps. It is a face about as big as a plate, it is behind you, and it only wants to know whether you wiped your feet.",
  "\"There was somebody at the door. It was the door.\"\nHabit: hangs by thresholds and turns the night away from them. Wants: a crumb left out. Friend: bread. Counter: leave no door.",
  'spirit', 'Alive: 25, Mass: 3, Size: 14, Speed: 20, Flying: 20, Levity: 40, Sacred: 60, Magic: 30, Glow: 20, Fearful: 40, Curious: 50, Smart: 70, Senses: 80, Charm: 45, Stealth: 40',
  24, 0, 'C9B593 7C4F3A Grain 45 B49A74', 'plan: Mask, head_pct: 90, tail_pct: 60, ears: 0, mouth: 1',
  'threshold_crumb 1-2 100', 'home_valley,chalk_downs,heather_moor,paleleaf_wood 2 1 1 92 170 0 15', 'click', [
  R('It has words with the dark, and the dark goes round the back.', sees(cr('dark')), [push('Other', 'Away', 60), 'Goal(who: Other, goal: Flee, toward: Me, dur: 200)', fx('stars', 'close')], cd=200),
  R('By a door it settles and glows, so you can find the latch.', every(200), [goal('Idle', 190, 'Me'), me('Glow', 'Set', 70, 200)], near(bl(id='door'), 4)),
  R('A crumb given is a year of good manners.', ate(), [drop('threshold_crumb', 2), ot('Armor', 'Add', 10, 2400), fx('heal', 'open')], cd=12000, b=(2, 1)),
  R('You wiped them.', touched(), [ot('Speed', 'Add', 10, 400), fx('dust', 'close')], cd=400)],
  'shriek vanish', 'Sentinel')

C('fingerpost', 'Fingerpost', 'Fingerposts', "The god of a crossroads nobody uses. Very tall, very thin, very glad to be asked. All its fingers are pointing somewhere.",
  "\"Something enormous was standing in the fog with a lantern. It said left.\"\nHabit: stands where ways meet and holds up the light. Wants: to be asked the way. Friend: come close and say nothing. Counter: none; it apologises if you scream.",
  'spirit', 'Alive: 50, Mass: 30, Size: 44, Speed: 25, Armor: 15, Sacred: 30, Magic: 30, Glow: 20, Strength: 25, Fearful: 10, Curious: 40, Smart: 70, Senses: 80, Charm: 30',
  60, 5, '8A7658 D9C48C Planks 45 A08C68', 'plan: Stalker, leg_pct: 100, arm_pct: 90, head_pct: 95, girth_pct: 110, ears: 0, horns: 0, veil: 20, carry: "lantern"',
  'true_north 1-1 100, signpost 1-1 100', 'heather_moor,dry_steppe,mistwood,chalk_downs,bone_orchard 2 1 1 92 200 0 15', 'voice_low', [
  R('Asked, that is, approached, it tells you, and the road is shorter.', touched(), [ot('Speed', 'Add', 20, 1200), fx('stars', 'voice_low')], cd=600),
  R('It keeps one thing for each traveller who brings something to eat.', ate(), [drop('true_north'), goal('Follow', 1200), fx('hearts', 'voice_low')], cd=12000, b=(1, 1)),
  R('Fog and night: the lantern goes up.', 'DayPhase(Dusk)', [me('Glow', 'Set', 90, 12000), fx('glow_motes', 'click')]),
  R('', 'Weather(Fog)', [me('Glow', 'Set', 100, 6000), goal('Idle', 6000, 'Me')]),
  R('The things that lead travellers astray are its competition.', sees(cr('dark')), [ot('Speed', 'Sub', 30, 200), fx('stars', 'voice_low')], cd=300)],
  'long_reach lure_light', 'Sentinel')

C('umbrel', 'Umbrel', 'Umbrels', "A tall gentleman with an umbrella and no visible trade. When it rains he will stand beside you, holding it over you, not him.",
  "\"I was alone in a storm, and then I was dry.\"\nHabit: comes out when it rains. Wants: somebody to keep dry. Friend: you already are. Counter: fine weather; he bows and goes.",
  'spirit', 'Alive: 40, Mass: 15, Size: 36, Speed: 45, Levity: 20, Armor: 10, Strength: 20, Fearful: 25, Curious: 70, Smart: 60, Senses: 70, Charm: 40, Stealth: 40',
  40, 4, '5A5F74 8C4E5A Weave 25 484C60', 'plan: Stalker, leg_pct: 95, arm_pct: 75, head_pct: 105, girth_pct: 95, ears: 0, veil: 30, carry: "umbrella"',
  'spare_umbrella 1-1 100, cloth 1-2 80', 'fen,mistwood,paleleaf_wood,blossom_terraces,black_mire,shore 2 1 1 92 180 0 15', 'voice_low', [
  R('Rain: he looks for somebody who is getting wet.', sees(PL), [goal('Follow', 400), flag('Other', 'Wet', 'false'), fx('splash', 'voice_low')], 'Weather(Rain)', cd=400, b=(4, 4)),
  R('In a storm, the same, and lightning finds the umbrella first.', sees(PL), [goal('Follow', 400), ot('Conductive', 'Set', 0, 400), ot('Armor', 'Add', 10, 400)], 'Weather(Storm)', cd=400),
  R('Something with teeth has not been introduced.', sees(cr('predator')), [push('Other', 'Away', 70), fx('dust', 'open')], near(PL, 5), cd=200),
  R('Given a bite to eat he gives you the spare. He always has a spare.', ate(), [drop('spare_umbrella'), fx('hearts', 'voice_low')], cd=24000, b=(1, 1)),
  R('Hurt, he folds up and is not there.', 'Hurt', ['Teleport(who: Me, r: 12)', fx('smoke', 'close')], cd=100)],
  'umbrella_twirl vanish', 'Trickster')

C('knitterel', 'Knitterel', 'Knitterels', "A spider that found webs draughty and took up wool. It has made something for you. It is a sleeve.",
  "\"It is the size of a dog, it has eight legs and it is making me a scarf.\"\nHabit: any wool it finds is cloth before long. Wants: wool, and to know your measurements. Friend: wool. Counter: it is shyer than you.",
  'insect pet', 'Alive: 24, Mass: 10, Size: 20, Speed: 45, Jump: 40, Armor: 10, Strength: 15, Edible: 15, Hunger: 10, Fearful: 45, Curious: 65, Tameable: 40, Smart: 55, Senses: 55, Charm: 45',
  26, 4, 'B79A8E D8707A Fur 40 E3D0C0', 'plan: Spider, leg_pct: 75, tail_pct: 125, head_pct: 165, girth_pct: 115, ears: 0, eyes: 4',
  'cloth 1-2 100, cord 1-3 100', 'mistwood,paleleaf_wood,amber_grove,whorl_wood 3 1 2 92 170 0 15', 'click', [
  R('Wool on the ground becomes cloth. It cannot leave wool alone.', sees(it(id='wool_tuft')), ['Transform(who: Other, into: "cloth")', fx('hearts', 'click')], cd=6000, b=(4, 1)),
  R('Fed, it hands you the thing it was hiding behind its back.', ate(), [drop('knitted_scarf'), fx('hearts', 'click')], cd=24000, b=(1, 1)),
  R('Cobwebs embarrass it. It unpicks them for the cord.', sees(bl(id='cobweb')), ['Break(at: Other, drop: true)', fx('dust', 'click')], cd=600, b=(4, 2)),
  R('Cold weather: it stays close and it is, frankly, warm.', 'Weather(Snow)', [goal('Follow', 2400), fx('hearts', 'click')]),
  R('Alarmed, it ties your laces together.', 'Hurt', [ot('Speed', 'Sub', 50, 100), flee(200), fx('dust', 'squeak')], cd=100)],
  'web_shot bolt', 'Skittish')

C('bookwyrm', 'Bookwyrm', 'Bookwyrms', "It has eaten the best parts of nine libraries and can be coaxed into repeating them, with some of the pages in the right order.",
  "\"The worm knew where the ore was. It had read it.\"\nHabit: carries what it has not finished. Wants: something to read. Friend: feed it, or drop paper. Counter: damp.",
  'pet', 'Alive: 30, Mass: 20, Size: 22, Speed: 18, Burrow: 20, Armor: 15, Strength: 10, Edible: 20, Hunger: 12, Fearful: 40, Curious: 85, Tameable: 45, Smart: 95, Senses: 60, Charm: 40',
  34, 2, 'B08468 E6D8B4 Strata 30 C59B7C', 'plan: Worm, tail_pct: 80, head_pct: 115, girth_pct: 125, ears: 1, carry: "books"',
  'dog_eared_page 1-2 100', 'whorl_wood,amber_grove,bone_orchard,keening_hollows 3 1 1 10 180 0 15', 'page', [
  R('A folded note is a snack with a plot.', sees(it(id='folded_note')), [goal('Take', 300), fx('petals', 'eat')], cd=300),
  R('Fed, it recites. Some of it is a map.', ate(), [drop('dog_eared_page'), fx('hearts', 'page')], cd=9000, b=(1, 1)),
  R('Read near one and you follow the argument better.', touched(), [ot('Smart', 'Add', 20, 2400), fx('stars', 'page')], cd=1200),
  R('It stops, often, at a good bit.', every(900), [goal('Idle', 300, 'Me'), fx('dust', 'page')], ch=4000),
  R('Wet pages. It cannot bear to look.', 'Weather(Rain)', [goal('Flee', 200), fx('tears', 'squeak')])],
  'dig_in curl_up', 'Skittish')

C('candlepede', 'Candlepede', 'Candlepedes', "Forty feet and one candle, held up out of the draught. In the deep places it walks ahead of lost people, slowly, and looks back.",
  "\"The way out had legs.\"\nHabit: leads. Wants: to be followed; it gets lonely down there. Friend: put your own lamp away and walk with it. Counter: a wet day.",
  'insect', 'Alive: 26, Mass: 12, Size: 34, Speed: 40, Jump: 20, Armor: 25, Glow: 60, Flammable: 30, Edible: 15, Hunger: 5, Fearful: 35, Curious: 60, Social: 40, Smart: 45, Senses: 50, Charm: 40',
  28, 3, 'C4A27C E8D9B4 Strata 25 B28E68', 'plan: Centipede, leg_pct: 90, tail_pct: 115, head_pct: 150, girth_pct: 95, ears: 0, carry: "candle"',
  'candle_leg 1-3 100, chitin_plate 1-1 40', '* 4 1 2 6 90 0 7 caves', 'click', [
  R('It waits for you, walks on, waits.', sees(PL), [goal('Follow', 200), me('Glow', 'Set', 85, 300), fx('glow_motes', 'click')], ['!' + GLOWHELD, light('Le', 8)], cd=400),
  R('Bread for the guide. It breaks off a leg for you; it has plenty.', ate(), [drop('candle_leg', 2), goal('Follow', 1200), fx('hearts', 'click')], cd=6000, b=(2, 1)),
  R('Something in the dark: up goes the candle and back goes the something.', sees(cr('dark')), [ot('Aggressive', 'Set', 0, 200), 'Goal(who: Other, goal: Flee, toward: Me, dur: 120)', fx('flame', 'click')], cd=400),
  R('Struck, the light goes out. That is all. That is enough.', 'Hurt', [me('Glow', 'Set', 0, 400), flee(300), fx('smoke', 'shiver')], cd=200)],
  'candle_flare curl_up', 'Skittish')

C('skylily', 'Skylily', 'Skylilies', "At dusk they come up out of the grass like the ponds were breathing out. Hold one by the hem and you go a little way too.",
  "\"I held on, and I looked down, and there was my house.\"\nHabit: rises at dusk, sinks at dawn. Wants: still air. Friend: hold on gently. Counter: a storm, or a pin.",
  'dark spirit', 'Alive: 12, Mass: 1, Size: 22, Speed: 14, Flying: 22, Levity: 45, Glow: 50, Wet: 10, Fearful: 20, Social: 60, Curious: 45, Senses: 40, Charm: 75, Healing: 5',
  12, 0, 'A9BCDC E8B9CF Speckle 20 C3CFE6', 'plan: Jelly, tail_pct: 110, head_pct: 110, girth_pct: 100, ears: 0',
  'float_bell 1-1 80, lumen_dust 1-1 60', 'home_valley,blossom_terraces,lantern_marsh,sky_meadow,fen,lumen_grotto 5 2 5 20 200 0 9', 'shiver', [
  R('Take hold: ten seconds of weighing nothing much, and a lift to go with it.', touched(), [ot('Levity', 'Set', 46, 200), push('Other', 'Up', 45), fx('glow_motes', 'shiver')], cd=300),
  R('Dawn: they fold and settle, and where they settled there is dew.', 'DayPhase(Dawn)', [me('Glow', 'Set', 5, 12000), goal('Sleep', 8000, 'Me'), fx('splash', 'shiver')]),
  R('Struck, one goes out, and so, for shame, do all of them.', 'Hurt', [emit('lamp_out', 12), push('Me', 'Up', 60), fx('tears', 'shiver')], cd=100),
  R('', sig('lamp_out'), [me('Glow', 'Set', 0, 300), push('Me', 'Up', 40)], cd=100)],
  'dazzle take_wing', 'Schooler')

C('cloudcalf', 'Cloudcalf', 'Cloudcalves', "A small cloud with a cow's outlook. Its mother is the weather. It rains when it is upset, and it is upset by gates.",
  "\"I petted a cloud and it watered my beans.\"\nHabit: follows gardeners. Wants: to be scratched. Friend: scratch it. Counter: shout, get wet.",
  'spirit livestock', 'Alive: 24, Mass: 2, Size: 24, Speed: 28, Jump: 60, Flying: 15, Levity: 45, Wet: 50, Fearful: 45, Social: 50, Curious: 70, Tameable: 50, Hunger: 10, Smart: 20, Senses: 50, Charm: 75',
  26, 0, 'E9EDF0 AFBCCB Swirl 25 F4F5F4', 'plan: Quadruped, leg_pct: 45, neck_pct: 50, tail_pct: 60, head_pct: 105, girth_pct: 165, horns: 0, ears: 3, mane: true, hover: 2',
  'cloud_curd 1-3 100, cloudwax 1-1 60', 'sky_meadow,blossom_terraces,highcrag,chalk_downs 4 1 3 92 220 4 15', 'voice_mid', [
  R('Scratched, it lets go of a little rain, on the beans if there are beans.', touched(), [f'SetLevel(at: {ring(3, bl("crop"), 4)}, delta: 1)', fx('splash', 'voice_mid')], cd=1200, b=(4, 2)),
  R('Fed, it gives curds. Nobody has a better word.', ate(), [drop('cloud_curd'), goal('Follow', 1200), fx('hearts', 'voice_mid')], cd=6000, b=(1, 1)),
  R('Upset, it rains on you personally.', 'Hurt', [flag('Other', 'Wet'), flee(200), fx('tears', 'voice_mid')], cd=60, b=(4, 4)),
  R('Fire makes it brave.', every(60), [flag(ring(4, bl(need=[('Flammable', 'Ge', 5)]), 6), 'Burning', 'false'), fx('steam', 'splash')], near(bl(id='ash'), 4), cd=200, b=(12, 6)),
  R('Mother is home.', 'Weather(Rain)', [me('Size', 'Add', 10, 2400), me('Speed', 'Add', 30, 2400), fx('hearts', 'voice_mid')])],
  'damp_puff static_pop bound_away', 'Skittish')

C('drovewarden', 'Drovewarden', 'Drovewardens', "Four legs for the distance and two arms for the gates. It has walked the same bounds for so long that the bounds are where it walked.",
  "\"It brought back my sheep. All of them. It had counted.\"\nHabit: gathers strays and sees off hunters. Wants: an empty hand and a good morning. Friend: put your weapon away. Counter: do not draw one near its flock.",
  'mount', 'Alive: 80, Mass: 65, Size: 38, Speed: 85, Jump: 40, Armor: 25, Strength: 60, Edible: 5, Hunger: 0, Fearful: 5, Social: 20, Curious: 30, Smart: 80, Senses: 90, Charm: 25',
  95, 14, '8C6E52 6B7F52 Fur 25 C7A07C', 'plan: Centaur, leg_pct: 105, tail_pct: 150, head_pct: 95, girth_pct: 100, arm_pct: 100, horns: 4, ears: 2, mane: true',
  'warden_ribbon 1-1 100, spiral_horn 1-1 30', 'heather_moor,flatcrown_veldt,chalk_downs,dry_steppe,sky_meadow 2 1 1 92 200 0 15', 'voice_low', [
  R('A hunter near the flock.', sees(cr('predator')), [goal('Attack', 300), me('Aggressive', 'Set', 60, 300), fx('anger', 'voice_low')], near(cr('livestock'), 8), cd=600),
  R('A stray is called in.', sees(cr('livestock')), ['Goal(who: Other, goal: Follow, toward: Me, dur: 300)', fx('leaves', 'voice_low')], cd=200),
  R('A drawn blade among sheep is a statement, and it has a reply.', sees(PL), [ot('Speed', 'Sub', 25, 100), fx('anger', 'voice_low')], [hold(it('weapon')), near(cr('livestock'), 8)], cd=300),
  R('It eats standing up and pays for what it eats.', ate(), [drop('warden_ribbon'), goal('Follow', 2400), fx('hearts', 'voice_low')], cd=24000, b=(1, 1)),
  R('Good morning.', 'DayPhase(Dawn)', [emit('horn_call', 16), fx('ripple', 'voice_low')], b=(1, 1))],
  'long_reach rush stomp_wave', 'Territorial')

C('orchardwife', 'Orchardwife', 'Orchardwives', "She stands in the row with the others until you have gone past, and then counts the plums.",
  "\"The tree gave me a plum. Then it saw the axe.\"\nHabit: still by day among trees; walks the rows at dusk. Wants: her fruit eaten, not her sisters burnt. Friend: empty hands. Counter: fire, and shame on you.",
  'plant spirit', 'Alive: 80, Mass: 75, Size: 48, Speed: 12, Armor: 40, Strength: 65, Flammable: 60, Fuel: 40, Sunfed: 20, Curious: 30, Smart: 60, Senses: 60, Stealth: 55, Charm: 45',
  110, 13, '7A5E48 9FB46A Bark 50 7F9E58', 'plan: Treant, leg_pct: 90, arm_pct: 95, head_pct: 110, girth_pct: 100, ears: 0, carry: "nest"',
  'heartwood 1-1 60, blushplum 2-4 100, resin 1-3 100', 'blossom_terraces,amber_grove,whorl_wood,paleleaf_wood 2 1 1 92 180 0 15', 'voice_low', [
  R('An empty hand gets a plum in it.', touched(), [drop('blushplum'), fx('petals', 'voice_low')], '!' + hold(it(need=[('Sharp', 'Ge', 20)])), cd=6000, b=(1, 1)),
  R('An axe gets a look, and then roots.', sees(PL), [me('Aggressive', 'Set', 80, 400), goal('Attack', 400), fx('anger', 'voice_low')], [hold(it(id='axe')), near(PL, 7)], cd=400),
  R('A tree has been hurt somewhere.', sig('tree_alarm'), [goal('Seek', 400), fx('leaves', 'voice_low')], cd=400),
  R('Dusk: she walks the rows and tucks things in.', 'DayPhase(Dusk)', [me('Speed', 'Set', 35, 3000), goal('Wander', 1200, 'Me'), fx('leaves', 'wind')]),
  R('Once in a while a pip, planted by hand.', every(2400), [f'SetLevel(at: {ring(5, bl("sapling"), 4)}, delta: 2)', fx('heal', 'hum')], near(bl('sapling'), 5), b=(4, 1))],
  'long_reach grapple stomp_wave', 'Sentinel')

C('twigling', 'Twigling', 'Twiglings', "A tree of about a year, out looking at places. When it finds the right one it will stay there for four hundred. It is not a decision to rush.",
  "\"It followed me home, chose a spot by the well, and now it is a tree.\"\nHabit: tries places on. Wants: the right one. Friend: feed it, walk with it. Counter: goats.",
  'plant prey pet', 'Alive: 14, Mass: 8, Size: 8, Speed: 50, Jump: 40, Flammable: 70, Fuel: 20, Edible: 32, Fearful: 60, Social: 55, Curious: 95, Tameable: 55, Hunger: 8, Smart: 30, Senses: 50, Charm: 65',
  14, 1, '8A6E50 A4BE72 Bark 40 8CB05E', 'plan: Treant, leg_pct: 110, arm_pct: 70, head_pct: 95, girth_pct: 95, ears: 0',
  'walking_pip 1-1 25, stick 1-2 100', 'paleleaf_wood,amber_grove,whorl_wood,blossom_terraces 5 1 3 92 180 4 15', 'squeak', [
  R('Tame and content, it finds its place. A sapling, and a goodbye.', every(12000), [setb('RandomNear(r: 2, sel: (kinds: 1, id: "tall_grass"))', 'paleleaf_sapling'), fx('petals', 'squeak'), 'Consume'], [near(PL, 8), light('Ge', 9), near(bl('trunk'), 6, 1, 'Lt')], ch=2500, b=(1, 1)),
  R('Fed, it dances, which helps the garden.', ate(), [f'SetLevel(at: {ring(3, bl(need=[("Growth", "Ge", 1)]), 4)}, delta: 1)', goal('Follow', 2400), fx('leaves', 'squeak')], cd=1200, b=(4, 2)),
  R('Stand very still. Nobody here but us shrubs.', 'Hurt', [me('Stealth', 'Set', 95, 200), goal('Flee', 60), fx('leaves', 'squeak')], cd=100),
  R('An axe!', sees(PL), [goal('Flee', 200), fx('leaves', 'squeak')], hold(it(id='axe')), cd=100)],
  'scatter bound_away', 'Skittish')

C('surfsteed', 'Surfsteed', 'Surfsteeds', "The seventh wave, if you are quick. On land it goes slower and slower until it is a wet place with a bridle.",
  "\"I rode the tide in and it bucked.\"\nHabit: gallops the waterline. Wants: the water. Friend: seaweed. Counter: walk inland; it cannot follow.",
  'mount grazer', 'Alive: 55, Mass: 45, Size: 40, Speed: 100, Jump: 40, Swimming: 100, Buoyant: 80, Wet: 60, Strength: 45, Conductive: 50, Edible: 10, Hunger: 12, Fearful: 45, Social: 65, Curious: 40, Tameable: 35, Smart: 35, Senses: 70, Charm: 50',
  60, 8, '7FAAB2 EDF3EE Ripples 45 A4C6C8', 'plan: Quadruped, leg_pct: 135, neck_pct: 160, tail_pct: 190, head_pct: 95, girth_pct: 90, ears: 2, mane: true, carry: "horse"',
  'foam_mane 1-1 100, salt_pinch 1-2 100', 'shore,palm_strand,open_sea 5 2 4 88 100 0 15', 'splash', [
  R('Near water it is whole.', every(60), [heal('Me', 2), me('Speed', 'Set', 100, 200)], near(bl(id='water'), 4)),
  R('Inland it leaks.', every(100), [me('Speed', 'Set', 25, 110), fx('splash', 'splash')], '!' + near(bl(id='water'), 8)),
  R('Fed, it lets you hold the foam.', ate(), [me('Tameable', 'Add', 8, 0), ot('Swimming', 'Max', 80, 1200), fx('hearts', 'splash')], cd=200),
  R('A storm is a family gathering.', 'Weather(Storm)', [me('Speed', 'Set', 100, 2400), me('Jump', 'Set', 80, 2400), fx('splash', 'thunder')]),
  R('Kicked at, it breaks. As a wave does.', 'Hurt', [flag('Other', 'Wet'), push('Other', 'Away', 60), flee(200), fx('splash', 'splash')], cd=80, b=(4, 4))],
  'river_rush trample bolt', 'Stampeder')

C('starcarp', 'Starcarp', 'Starcarps', "The reflection of a star, swimming about above the pond it fell into. They are thrown one wish each and are still working through the backlog.",
  "\"The fish were in the sky and the sky was in the pond.\"\nHabit: circles over still water at night. Wants: crumbs. Friend: crumbs. Counter: cloud.",
  'dark fish', 'Alive: 10, Mass: 1, Size: 12, Speed: 30, Flying: 22, Levity: 45, Glow: 60, Magic: 40, Edible: 5, Fearful: 40, Social: 80, Curious: 60, Senses: 40, Charm: 70, Value: 20',
  8, 0, '4E5E8C F0DFA0 Dots 60 5E70A2', 'plan: Fish, leg_pct: 0, neck_pct: 0, tail_pct: 210, head_pct: 95, girth_pct: 110, ears: 0',
  'wish_scale 1-1 60', 'lantern_marsh,blossom_terraces,fen,rime_spires 4 3 5 92 160 0 8', 'shiver', [
  R('A crumb gets their whole attention.', sees(it(need=[('Edible', 'Ge', 1)])), [goal('Follow', 200), fx('stars', 'shiver')], cd=200),
  R('Fed by hand, one of them grants something small and leaves a scale for the paperwork.', ate(), [drop('wish_scale'), heal('Other', 10), fx('stars', 'bell')], cd=12000, b=(1, 1)),
  R('Cloud: they go out one by one.', 'Weather(Cloudy)', [me('Glow', 'Set', 10, 1200)]),
  R('Dawn: back into the pond, or the sky. Nobody has caught them deciding.', 'DayPhase(Dawn)', [fx('stars', 'shiver'), 'Consume']),
  R('', 'Hurt', [emit('page_turn', 8), 'Teleport(who: Me, r: 8)', fx('stars', 'shiver')], cd=60)],
  'dart vanish flash', 'Schooler')

C('twicehen', 'Twicehen', 'Twicehens', "A hen that has died before and thought little of it. The egg afterwards is warm and contains the same hen.",
  "\"I ate that hen on Tuesday. That hen, there.\"\nHabit: returns. Wants: an uninterrupted Tuesday. Friend: grain; warm hands. Counter: water, if you must know.",
  'bird livestock prey', 'Alive: 14, Mass: 6, Size: 9, Speed: 35, Jump: 40, Flying: 12, Glow: 20, Edible: 45, Hunger: 20, Breeds: 8, Growth: 70, Aging: 20, Fearful: 45, Social: 40, Curious: 40, Tameable: 45, Smart: 20, Senses: 45, Charm: 45, Loud: 30',
  12, 2, 'B5623E F0C66A Leaves 50 8F4632', 'plan: Bird, leg_pct: 90, neck_pct: 90, tail_pct: 230, head_pct: 105, girth_pct: 140, horns: 1, ears: 0, wings: true',
  'twice_feather 1-1 60, char 1-1 60', 'ember_steppe,flatcrown_veldt,singing_mesa,dry_steppe 4 1 3 92 180 0 15', 'bird', [
  R('Dying, more often than not, does not take.', f'Died(by: {ANY})', ['Spawn(what: Same, count: 1, r: 1, inherit: true)', fx('flame', 'bird')], '!' + near(bl(id='water'), 2), ch=6000, cd=200, b=(8, 1)),
  R('Dusk makes a coal of it. Good to read by.', 'DayPhase(Dusk)', [me('Glow', 'Set', 65, 12000), fx('ember', 'bird')]),
  R('Fed, it drops a feather it was finished with.', ate(), [drop('twice_feather'), fx('hearts', 'bird')], cd=9000, b=(1, 1)),
  R('Fire is a bath.', 'FlagSet(Burning)', [heal('Me', 12), me('Charm', 'Set', 90, 600), fx('flame', 'bird')], cd=100)],
  'ember_trail take_wing', 'Skittish')

C('cobblin', 'Cobblin', 'Cobblins', "Pebbles that agreed on a shape. They build little towers, step back, and are never satisfied.",
  "\"Somebody keeps stacking stones on my wall. I met them. There are five.\"\nHabit: stacks. Wants: a flatter stone. Friend: leave stones about. Counter: a hard stare; they become pebbles.",
  'construct prey', 'Alive: 14, Mass: 30, Size: 6, Speed: 45, Jump: 45, Armor: 60, Strength: 20, Fearful: 55, Social: 75, Curious: 90, Smart: 40, Senses: 60, Charm: 45, Loud: 15',
  16, 3, '9A948A C7BFA8 Speckle 45 ABA598', 'plan: Golem, leg_pct: 90, arm_pct: 80, head_pct: 170, girth_pct: 90, ears: 0',
  'sling_stone 1-3 100, chert 1-1 60', 'highcrag,chalk_downs,singing_mesa,shore,saltflat,rime_spires 5 2 5 92 220 0 15', 'click', [
  R('A stone on the ground is an audition.', sees(it('stone')), [goal('Take', 200), fx('dust', 'click')], cd=200),
  R('A tower, sometimes, where there is room for one.', every(1200), [setb('Here', 'cairn'), 'Teleport(who: Me, r: 3)', fx('dust', 'place_stone')], [near(bl(id='cairn'), 8, 1, 'Lt'), near(cr(id='cobblin'), 5, 2)], ch=400, b=(1, 1)),
  R('Give them anything at all and they give you a better stone.', ate(), [drop('chert', 2), fx('hearts', 'click')], cd=2400, b=(2, 1)),
  R('Looked at too hard.', 'Hurt', [me('Speed', 'Set', 0, 160), me('Armor', 'Set', 95, 160), me('Stealth', 'Set', 90, 160), fx('crumble', 'click')], cd=100)],
  'boulder_toss curl_up scatter', 'Schooler')

C('lullamoon', 'Lullamoon', 'Lullamoons', "A small moon that comes down to see who is still up. It yawns, and it is not the kind of yawn you can watch.",
  "\"The moon came to the window and told the wolf to go to bed.\"\nHabit: puts things to sleep, starting with teeth. Wants: everyone tucked in. Friend: lie down. Counter: noise.",
  'dark spirit', 'Alive: 30, Mass: 2, Size: 26, Speed: 18, Flying: 28, Levity: 45, Glow: 55, Magic: 60, Sacred: 20, Curious: 60, Smart: 50, Senses: 80, Charm: 70',
  30, 0, 'E9E1C4 9FA8C4 Pores 35 F2ECD6', 'plan: Mask, head_pct: 130, tail_pct: 80, ears: 0, veil: 0',
  'bottled_yawn 1-1 80, lumen_dust 1-2 100', 'pinehold,mistwood,heather_moor,snowfell,lichen_barrens 2 1 1 92 200 0 8', 'voice_low', [
  R('Bedtime for wolves.', sees(cr('predator')), [ot('Aggressive', 'Set', 0, 600), 'Goal(who: Other, goal: Sleep, toward: Other, dur: 600)', fx('stars', 'voice_low')], cd=200),
  R('And for whatever that is.', sees(cr('dark', need=[('Dread', 'Ge', 20)])), [ot('Aggressive', 'Set', 0, 400), ot('Speed', 'Sub', 30, 400), fx('stars', 'voice_low')], cd=300),
  R('Come here. You look tired.', touched(), [heal('Other', 8), ot('Speed', 'Sub', 20, 200), fx('heal', 'voice_low')], cd=600),
  R('Noise: it frowns, and thins.', 'Hears(min_r: 10)', [me('Stealth', 'Set', 80, 300), goal('Flee', 200), fx('smoke', 'shiver')], cd=300),
  R('Morning is somebody else\'s job.', 'DayPhase(Dawn)', [fx('stars', 'voice_low'), 'Consume'])],
  'yawn vanish', 'Sentinel')

C('flatterer', 'Flatterer', 'Flatterers', "A kind face with nothing attached. It says you look well. It says it to the well, too, and the well has been different since.",
  "\"It told me my wall was straight. My wall.\"\nHabit: compliments. Wants: a smile back. Friend: stay for one. Counter: ignore it and it tries harder.",
  'spirit bird', 'Alive: 14, Mass: 1, Size: 12, Speed: 35, Flying: 20, Levity: 40, Glow: 10, Fearful: 45, Curious: 95, Smart: 55, Senses: 60, Charm: 90',
  14, 0, 'EAD9C2 D98A7A Flat 20 F2E6D4', 'plan: Mask, head_pct: 95, tail_pct: 130, ears: 0, mouth: 2',
  'kind_word 1-1 80', 'blossom_terraces,sky_meadow,palm_strand,amber_grove 3 1 1 92 180 4 15', 'voice_high', [
  R('It has noticed you, and approves.', sees(PL), [goal('Follow', 200), ot('Charm', 'Add', 20, 1200), fx('hearts', 'voice_high')], cd=1200),
  R('Everyone in earshot stands a little straighter.', every(600), [feel(8, 'Joy', 4), fx('hearts', 'voice_high')], near('(kinds: 4)', 8), cd=2400),
  R('Angry things have simply never been told.', sees(cr(need=[('Aggressive', 'Ge', 40)])), [ot('Aggressive', 'Sub', 30, 300), fx('hearts', 'voice_high')], cd=300),
  R('A treat! For it! It gives you the best word it has.', ate(), [drop('kind_word'), fx('confetti', 'voice_high')], cd=12000, b=(1, 1)),
  R('It is sure you did not mean that.', 'Hurt', [flee(300), feel(8, 'Sorrow', 5), fx('tears', 'voice_high')], cd=100)],
  'dazzle vanish', 'Skittish')

C('tipplepus', 'Tipplepus', 'Tipplepuses', "Eight arms and one cup. It keeps rainwater in it, for company, and will pour for you if you sit down properly.",
  "\"An octopus made me tea. It was seawater. I drank it.\"\nHabit: pours. Wants: shells, and guests. Friend: a shell, a seat. Counter: tread on the cup.",
  'pet', 'Alive: 14, Mass: 6, Size: 13, Speed: 28, Jump: 35, Swimming: 90, Wet: 30, Strength: 12, Edible: 20, Hunger: 15, Fearful: 50, Curious: 80, Tameable: 40, Smart: 75, Senses: 60, Stealth: 40, Charm: 55',
  16, 2, 'C98E86 EBCDB4 Dots 40 B87A78', 'plan: Tentacled, leg_pct: 85, head_pct: 90, girth_pct: 90, ears: 0, carry: "teacup"',
  'pearl 1-1 40, ink_sac 1-1 80', 'shore,palm_strand,stranded_reef 4 1 2 90 110 0 15', 'splash', [
  R('A shell! It has been looking for that exact one.', sees(it(id='shell')), [goal('Take', 300), fx('hearts', 'splash')], cd=300),
  R('Tea is served.', touched(), [heal('Other', 5), flag('Other', 'Burning', 'false'), fx('steam', 'splash')], '!' + hp('Lt', 60), cd=1200, b=(2, 2)),
  R('A good guest leaves with something.', ate(), [drop('shell', 2), goal('Follow', 1200), fx('hearts', 'splash')], cd=4800, b=(2, 1)),
  R('The cup goes over. So does the ink.', 'Hurt', [ot('Senses', 'Sub', 40, 200), me('Stealth', 'Set', 90, 200), flee(200), fx('ink', 'splash')], cd=100)],
  'ink_cloud shell_up', 'Trickster')

C('kitefin', 'Kitefin', 'Kitefins', "It snapped its string at a fair, two hundred years ago, and has never once looked down.",
  "\"There is a loose kite up there and it banks when I wave.\"\nHabit: lives on wind. Wants: somebody on the other end. Friend: hold up cord. Counter: a calm.",
  'bird mount', 'Alive: 30, Mass: 6, Size: 40, Speed: 95, Flying: 70, Levity: 40, Flammable: 80, Fuel: 10, Fearful: 45, Social: 45, Curious: 65, Tameable: 25, Smart: 35, Senses: 80, Charm: 55, Hunger: 5',
  34, 0, 'C9564A E8C25E Tiles 45 4F7E9A', 'plan: Ray, leg_pct: 0, neck_pct: 20, tail_pct: 250, head_pct: 70, girth_pct: 45, ears: 0',
  'loft_plume 1-1 60, cord 2-4 100, cloth 1-1 80', 'sky_meadow,highcrag,dry_steppe,heather_moor,shore 3 1 3 100 230 6 15', 'wind', [
  R('Cord, held up: at last, the other end.', sees(PL), [goal('Follow', 600), me('Tameable', 'Add', 5, 0), fx('hearts', 'flap')], hold(it(id='cord')), cd=600),
  R('Wind and weather, the best day of the year.', 'Weather(Storm)', [me('Speed', 'Set', 100, 2400), me('Flying', 'Set', 100, 2400), fx('leaves', 'wind')]),
  R('Fog is a calm. It comes down and lies on the grass being a tablecloth.', 'Weather(Fog)', [me('Flying', 'Set', 0, 2400), me('Speed', 'Set', 5, 2400)]),
  R('Brush the tail: the next jump is a good one.', touched(), [ot('Jump', 'Add', 30, 300), ot('Levity', 'Set', 30, 300), fx('leaves', 'flap')], cd=400)],
  'wing_gust take_wing', 'Diver')

C('cottagecrab', 'Cottagecrab', 'Cottagecrabs', "It outgrew shells, then buckets, then a dovecote. There is a light on in the window. It is not in.",
  "\"I knocked, and the house walked off.\"\nHabit: lamp lit at dusk, smoke at dawn. Wants: a bigger house, eventually. Friend: shells for the garden. Counter: it closes the door.",
  'grazer', 'Alive: 40, Mass: 60, Size: 34, Speed: 22, Swimming: 60, Armor: 75, Strength: 45, Sharp: 15, Edible: 25, Hunger: 12, Fearful: 30, Curious: 45, Smart: 45, Senses: 45, Charm: 60',
  55, 9, 'B8705A E0A98C Pores 35 A5614E', 'plan: Crab, leg_pct: 120, neck_pct: 0, tail_pct: 0, head_pct: 110, girth_pct: 130, ears: 0, carry: "house"',
  'shell 2-3 100, plank 1-3 100, pearl 1-1 50', 'shore,palm_strand,stranded_reef 3 1 1 90 120 0 15', 'click', [
  R('Dusk: somebody lights the lamp.', 'DayPhase(Dusk)', [me('Glow', 'Set', 80, 12000), fx('glow_motes', 'open')]),
  R('Stand in its porch and nothing out there can quite find you.', touched(), [ot('Stealth', 'Set', 60, 400), ot('Armor', 'Add', 15, 400), fx('hearts', 'open')], cd=400),
  R('A shell for the front path.', sees(it(id='shell')), [goal('Take', 300), fx('hearts', 'click')], cd=300),
  R('Fed, it lends you something from the attic.', ate(), [drop('lost_glove'), fx('hearts', 'open')], cd=24000, b=(1, 1)),
  R('Not today, thank you.', 'Hurt', [me('Armor', 'Set', 95, 300), me('Speed', 'Set', 0, 300), fx('dust', 'close')], cd=200)],
  'pinch shell_up salt_burst', 'Turtle')

C('wishfluff', 'Wishfluff', 'Wishfluffs', "Every dandelion clock ever blown, still travelling together for safety. Walk through it and it adopts you as far as the hedge.",
  "\"I sneezed and it rained flowers.\"\nHabit: drifts, seeds, drifts. Wants: a breath of wind. Friend: walk with it. Counter: it is already apologising.",
  'insect prey', 'Alive: 8, Mass: 1, Size: 18, Speed: 26, Flying: 20, Levity: 45, Flammable: 100, Edible: 10, Fearful: 40, Social: 40, Curious: 55, Senses: 30, Charm: 60',
  6, 0, 'F2EEE2 C9B98A Speckle 20 FFFFFF', 'plan: Swarm, girth_pct: 85, ears: 0, eyes: 0',
  'puffclock 1-2 100', 'home_valley,heather_moor,flatcrown_veldt,chalk_downs,sky_meadow 6 1 2 92 200 6 15', 'wind', [
  R('It leaves flowers where it has been. Not everywhere. Enough.', every(800), [setb('RandomNear(r: 3, sel: (kinds: 1, id: "tall_grass"))', 'puffclock'), fx('petals', 'wind')], near(bl('flower'), 6, 5, 'Lt'), b=(1, 1)),
  R('It comes along.', touched(), [goal('Follow', 300), ot('Levity', 'Set', 20, 200), fx('petals', 'wind')], cd=400),
  R('Struck: wishes, everywhere.', 'Hurt', ['Teleport(who: Me, r: 6)', heal('Other', 3), fx('confetti', 'wind')], cd=100),
  R('Rain puts it to bed.', 'Weather(Rain)', [me('Flying', 'Set', 0, 1800), goal('Sleep', 1800, 'Me')])],
  'seed_burst scatter', 'Schooler')

C('verger', 'Verger', 'Vergers', "He kept the graves in life and saw no reason to stop. He is very sorry about the others.",
  "\"There is one skeleton out there who waves. Wave back.\"\nHabit: tidies. Wants: everyone to lie down properly. Friend: a flower. Counter: do not dig where he is looking.",
  'dark undead', 'Alive: 45, Mass: 20, Size: 40, Speed: 32, Armor: 20, Strength: 40, Sacred: 30, Glow: 20, Fearful: 10, Curious: 45, Smart: 60, Senses: 70, Nocturnal: 90',
  50, 9, 'E2DAC4 6E7A5A Cracks 30 D3C9AF', 'plan: Skeletal, leg_pct: 100, arm_pct: 100, head_pct: 115, girth_pct: 100, ears: 0, carry: "lantern"',
  'grave_salt 1-1 60, bone 1-3 100', 'bone_orchard,heather_moor,paleleaf_wood,pinehold,black_mire 3 1 1 92 180 0 8', 'click', [
  R('Get back in there.', sees(cr('undead', need=[('Aggressive', 'Ge', 20)])), [ot('Speed', 'Set', 5, 300), goal('Attack', 200), fx('stars', 'voice_low')], cd=300),
  R('A flower in your hand and he walks you home.', sees(PL), [goal('Follow', 1200), me('Glow', 'Set', 80, 1200), fx('hearts', 'click')], hold('(kinds: 0, tag: "flower")'), cd=1200),
  R('Every cairn gets a daisy.', every(600), [setb('RandomNear(r: 2, sel: (kinds: 1, id: "tall_grass"))', 'daisy'), fx('petals', 'dig_soil')], [near(bl(id='cairn'), 5), near(bl('flower'), 5, 4, 'Lt')], b=(1, 1)),
  R('He cannot eat it. He is so touched.', ate(), [drop('grave_salt'), fx('tears', 'click')], cd=12000, b=(1, 1)),
  R('Dawn. He lies down properly, as an example.', 'DayPhase(Dawn)', [fx('dust', 'dig_soil'), 'Consume'])],
  'grave_grip rake', 'Sentinel')

C('rimeaunt', 'Rimeaunt', 'Rimeaunts', "Nobody's aunt in particular. She comes in with the snow, looks at how you are dressed, and sighs a small hoarfrost.",
  "\"A ghost told me to put a hat on, and gave me the hat.\"\nHabit: snow follows her; so does soup. Wants: something hot, just the smell. Friend: feed her. Counter: a good fire makes her stand further off.",
  'dark spirit', 'Alive: 40, Mass: 3, Size: 42, Speed: 26, Levity: 30, Cold: 25, Magic: 40, Fearful: 10, Curious: 60, Smart: 65, Senses: 70, Charm: 30, Stealth: 30, Glow: 8',
  42, 6, 'C9D6E2 8E9DBA Frost 35 DCE5EC', 'plan: Shade, head_pct: 105, girth_pct: 105, arm_pct: 90, ears: 0, hover: 1',
  'hoar_dust 1-2 100, drift_silk 1-2 80', 'snowfell,lichen_barrens,rime_spires,pinehold 3 1 1 92 200 0 9', 'voice_mid', [
  R('Look at you. No scarf.', ate(), [drop('knitted_scarf'), heal('Other', 10), fx('hearts', 'voice_mid')], cd=24000, b=(1, 1)),
  R('She walks you through the snow, and it lets you by.', sees(PL), [goal('Follow', 400), ot('Speed', 'Add', 15, 400), fx('frost', 'voice_mid')], 'Weather(Snow)', cd=600),
  R('Wolves get told.', sees(cr('predator')), [ot('Speed', 'Sub', 40, 200), ot('Aggressive', 'Set', 0, 200), fx('frost', 'voice_mid')], near(PL, 8), cd=300),
  R('Frostlace grows where she waits.', every(900), [setb('RandomNear(r: 3, sel: (kinds: 1, id: "fern"))', 'frostlace'), fx('frost', 'shiver')], near(bl(id='frostlace'), 6, 3, 'Lt'), b=(1, 1)),
  R('There is no need for that.', 'Hurt', [ot('Speed', 'Sub', 60, 160), hurt('Other', 3, 'Cold'), fx('frost', 'voice_mid')], cd=80)],
  'soul_chill chill_aura haunt_step', 'Kiter')

C('dialback', 'Dialback', 'Dialbacks', "A tortoise with the hours cut into it. It has been exactly right since before there was anybody to be late.",
  "\"I asked a tortoise the time and it turned round to face the sun and told me.\"\nHabit: always turns to the light. Wants: a clear noon. Friend: greens. Counter: patience.",
  'grazer pet', 'Alive: 60, Mass: 60, Size: 22, Speed: 10, Armor: 85, Strength: 20, Sunfed: 5, Edible: 30, Hunger: 15, Breeds: 3, Growth: 20, Fearful: 20, Curious: 30, Tameable: 45, Smart: 35, Senses: 30, Charm: 45',
  70, 4, '8C8462 D6C08A Rings 40 A29A74', 'plan: Quadruped, leg_pct: 35, neck_pct: 65, tail_pct: 25, head_pct: 70, girth_pct: 120, ears: 0, shell: true',
  'dialstone 1-1 100, shell 1-2 100', 'chalk_downs,dry_steppe,singing_mesa,saltflat 4 1 2 92 180 0 15', 'click', [
  R('Dawn, one.', 'DayPhase(Dawn)', [me('Speed', 'Set', 30, 2400), fx('stars', 'click')]),
  R('Noon, twelve, and everything near it feels that this is so.', 'DayPhase(Noon)', [me('Glow', 'Set', 60, 1200), fx('ripple', 'bell'), feel(8, 'Content', 4)]),
  R('Midnight. It does not do midnight. It draws in and waits for it to blow over.', 'DayPhase(Midnight)', [me('Armor', 'Set', 100, 3000), goal('Sleep', 3000, 'Me')]),
  R('Fed, it lends you an hour. You run it off in one go.', ate(), [ot('Speed', 'Add', 25, 1200), fx('hearts', 'click')], cd=2400),
  R('It has outlasted worse.', 'Hurt', [me('Armor', 'Set', 98, 300), me('Speed', 'Set', 0, 300), fx('dust', 'click')], cd=100)],
  'curl_up shove', 'Turtle')

write('creatures/fantastic.ron', "// Wonders: mostly gentle, all strange. Each says what a player would tell a friend, its habit, what it wants, and how to befriend or be rid of it.\n// Conventions as in base.ron. Gifts and drops: items/fantastic_drops.ron. Moves: moves/d_wonders.ron. Notes: docs/build/bestiary.md\n", CS)
FANT = list(MS)

def I(key, name, lore, tags, props, look, icon, rules='', role='Curio', stack=20, cd=20, extra=''):
    l = look.split(); rr = [r for _, r in rules] if rules else []
    return f'(key: "{key}", name: "{name}", lore: "{lore}", tags: [' + ', '.join(q(t) for t in tags.split()) + f'], props: {{{props}}}, look: (base: 0x{l[0]}, accent: 0x{l[1]}, pattern: {l[2]}, contrast: {l[3]}), icon: "{icon}", stack: {stack}, role: {role}, cooldown: {cd}{extra}' + (f', rules: [{", ".join(rr)}]' if rr else '') + '),\n'
U = 'Used'
items = [
 I('lamp_scale', 'Lamp scale', "Warm, and brighter if you pay it attention. Held, it is a lamp; put down near a lampwing, it is a present.", 'treasure light', 'Mass: 1, Glow: 75, Charm: 30, Value: 30', 'F0CF8A A4714E Dots 40', 'shell'),
 I('river_pearl', 'River pearl', "A bead of river that agreed to stay round. Press it to the soil and the river remembers the garden.", 'treasure reagent', 'Mass: 3, Wet: 40, Magic: 40, Charm: 40, Value: 90', 'BFD6D6 6E9AA6 Ripples 40', 'orb', [R('', U, [f'SetLevel(at: {ring(5, bl("crop"), 12)}, delta: 3)', heal('Owner', 6), fx('ripple', 'splash')], cd=2400, b=(12, 2))], stack=1, cd=40),
 I('thimble_ember', 'Thimble ember', "A dragon's temper, smallest size. Swallow it and you are not cold, not slow, and not very good company.", 'fuel reagent', 'Glow: 30, Fuel: 60, Flammable: 60, Value: 14', 'E08A4A 5A3A30 Veins 55', 'orb', [R('', U, [own('Speed', 'Add', 18, 1200), own('Cold', 'Set', 0, 1200), hurt('Owner', 1, 'Fire'), 'Consume'], cd=20)]),
 I('hart_gear', 'Hart gear', "Still turning. Hold it against your ribs and your feet keep better time than you do.", 'metal treasure', 'Hard: 50, Mass: 8, Conductive: 70, Value: 28', 'C4A468 5E6E72 Rings 50', 'gem', [R('', U, [own('Speed', 'Add', 30, 400), fx('stars', 'click')], cd=1200)], stack=1),
 I('folded_note', 'Folded note', "Dear somebody. It is folded so well that throwing it from a high place, and following it, is almost safe.", 'fiber fuel', 'Mass: 1, Flammable: 100, Fuel: 5, Levity: 40, Value: 6', 'EFE8D8 B5533E Flat 25', 'scroll', [R('', U, [own('Levity', 'Set', 42, 240), fx('petals', 'page'), 'Consume'], cd=20)]),
 I('caught_tune', 'Caught tune', "It is in there. Let it out at something fierce, and it will sit down to find out how it ends.", 'treasure reagent', 'Mass: 1, Magic: 40, Charm: 40, Loud: 30, Value: 40', 'D9C27A 8E7AB0 Swirl 45', 'jar', [R('', U, [mod('Target', 'Aggressive', 'Set', 0, 800), goal('Idle', 400, 'Target', 'Target'), fx('stars', 'hum')], aim('(kinds: 2)'), cd=600)], stack=1, extra=', reach_dm: 60'),
 I('soft_moss', 'Soft moss', "Cut from something that did not mind. Laid on a wound it does what moss does, which is take its time and win.", 'reagent fiber', 'Mass: 1, Healing: 40, Wet: 10, Value: 6', '7E9F5E A9B884 Moss 50', 'tuft', [R('', U, [heal('Owner', 8), fx('heal', 'dig_grass'), 'Consume'], cd=40)], cd=40),
 I('warm_loaf', 'Warm loaf', "Bread that was pleased to see you. Eat it soon. Do not think about it.", 'food', 'Edible: 45, Healing: 20, Charm: 20, Value: 8', 'C99A5E 8A5A34 Cracks 30', 'bread', role='Food'),
 I('hill_button', 'Hill button', "It was holding a hill closed. Press it to bare earth and the earth does itself up, in green.", 'treasure stone', 'Hard: 60, Mass: 20, Fertile: 60, Value: 80', '8D7A5C 7E9F5E Moss 45', 'stone', [R('', U, [setb(ring(4, bl(id='loam'), 16), 'meadow_turf'), fx('leaves', 'dig_grass')], cd=400, b=(16, 8))], stack=1, cd=40),
 I('lost_glove', "Somebody's glove", "Left hand. There is something in the thumb. It is not your thumb, so you might as well look.", 'cloth treasure', 'Mass: 1, Flammable: 40, Charm: 15, Value: 10', '8A6A7A D9C48C Weave 40', 'mitts', [R('', U, [drop('pearl'), fx('stars', 'pickup'), 'Consume'], ch=2500, cd=20, b=(4, 2)), R('', U, [drop('map_shard'), fx('stars', 'pickup'), 'Consume'], ch=2500, cd=20, b=(4, 2)), R('', U, [drop('russet', 2), fx('dust', 'pickup'), 'Consume'], cd=20, b=(8, 4))]),
 I('puddle_coin', 'Puddle coin', "Heads, a frog. Tails, a different frog. Spend it on a bit of earth and there is water there, by decree.", 'treasure metal', 'Mass: 2, Wet: 50, Sacred: 10, Value: 20', '8FB4B4 5E7F86 Ripples 45', 'gem', [R('', U, [setb('Target', 'water'), fx('splash', 'splash'), 'Consume'], aim(bl('soil')), cd=20, b=(4, 2))]),
 I('threshold_crumb', 'Threshold crumb', "Swept from a god's doorstep. Night things would rather not step over one. Neither would you, once you know.", 'reagent', 'Mass: 1, Sacred: 35, Value: 12', 'D9C6A0 7C4F3A Speckle 40', 'dust', [R('', U, [push('Target', 'Away', 90), goal('Flee', 300, 'Owner', 'Target'), fx('stars', 'close'), 'Consume'], aim(cr('dark')), cd=20)], extra=', reach_dm: 50'),
 I('true_north', 'True north', "A finger of old wood that points. Not north. True.", 'treasure wood', 'Mass: 2, Flammable: 30, Magic: 20, Value: 45', 'A08C68 D9C48C Planks 45', 'compass', [R('', U, [own('Speed', 'Add', 22, 1200), own('Senses', 'Max', 90, 1200), fx('stars', 'click')], cd=2400)], stack=1),
 I('spare_umbrella', 'Spare umbrella', "He insists. Open it on a high place and step off; it has never let anyone down quickly.", 'tool cloth', 'Mass: 4, Flammable: 40, Levity: 20, Value: 50', '8C4E5A 3A342E Weave 30', 'puff', [R('', U, [own('Levity', 'Set', 44, 200), flag('Here', 'Wet', 'false'), fx('leaves', 'open')], cd=300, b=(4, 4))], stack=1),
 I('knitted_scarf', 'Knitted scarf', "Eleven feet long. Made for you, by measurement, from memory, by something with more arms than sense.", 'cloth clothing', 'Mass: 2, Armor: 4, Flammable: 60, Charm: 25, Value: 45', 'D8707A E3D0C0 Strata 50', 'hood', [R('', every(40), [own('Cold', 'Set', 0, 39), own('Armor', 'Add', 6, 39), own('Charm', 'Max', 40, 39)])], role='Armor', stack=1, extra=', slot: Head'),
 I('dog_eared_page', 'Dog-eared page', "Page 212, twice. Read it aloud near rock: it goes quiet in the interesting places.", 'fiber treasure', 'Mass: 1, Flammable: 90, Magic: 15, Value: 18', 'E6D8B4 7A6A4A Runes 40', 'scroll', [R('', U, [fx('stars', 'shiver')], near(bl('ore'), 8), cd=60), R('', U, [fx('dust', 'page')], '!' + near(bl('ore'), 8), cd=60)], stack=1),
 I('candle_leg', 'Candle leg', "One of forty. Stick it anywhere; it is used to standing.", 'light fuel', 'Mass: 1, Glow: 55, Flammable: 50, Fuel: 30, Value: 4', 'EFE6D2 C4A27C Flat 25', 'candle', extra=', places: "candle"'),
 I('float_bell', 'Float bell', "It wants to go up and does not mind company. Squeeze, and mind the ceiling.", 'reagent treasure', 'Mass: 0, Levity: 60, Glow: 20, Value: 16', 'C3CFE6 E8B9CF Speckle 30', 'puff', [R('', U, [push('Owner', 'Up', 85), own('Levity', 'Set', 40, 160), fx('glow_motes', 'shiver'), 'Consume'], cd=20)]),
 I('cloud_curd', 'Cloud curd', "Weather, set overnight. Crumble it over a bed of anything and stand back slightly.", 'food reagent', 'Edible: 15, Wet: 60, Levity: 20, Value: 7', 'F1F3F2 AFBCCB Swirl 25', 'lump', [R('', U, [f'SetLevel(at: {ring(3, bl("crop"), 8)}, delta: 2)', flag(ring(3, bl(need=[('Flammable', 'Ge', 5)]), 8), 'Burning', 'false'), fx('splash', 'rain'), 'Consume'], cd=40, b=(24, 8))], role='Material', cd=40),
 I('warden_ribbon', "Warden's ribbon", "Tied on by something that knows every beast by name. Show it to one and it assumes you are the new man.", 'cloth treasure', 'Mass: 1, Charm: 50, Value: 60', '6B7F52 E0C68A Weave 45', 'cord', [R('', U, [goal('Follow', 2400, 'Owner', 'Target'), mod('Target', 'Fearful', 'Set', 0, 2400), fx('hearts', 'voice_low')], aim('(kinds: 2, need: [(Aggressive, Lt, 40), (Size, Le, 60)])'), cd=600)], stack=1, extra=', reach_dm: 60'),
 I('walking_pip', 'Walking pip', "It will not stay in the packet. Set it down and get out of its way.", 'seed', 'Mass: 1, Alive: 10, Growth: 20, Value: 15', '9A7A54 A4BE72 Bark 40', 'seed', [R('', U, ['Spawn(what: Species("twigling"), count: 1, r: 2, inherit: false)', fx('leaves', 'squeak'), 'Consume'], cd=200, b=(8, 2))]),
 I('foam_mane', 'Foam mane', "A handful of the seventh wave. Rub it on and the water takes you for one of its own.", 'fiber treasure', 'Mass: 1, Wet: 40, Buoyant: 70, Value: 25', 'EDF3EE 7FAAB2 Ripples 35', 'tuft', [R('', U, [own('Swimming', 'Max', 90, 2400), own('Buoyant', 'Max', 60, 2400), fx('splash', 'splash'), 'Consume'], cd=20)]),
 I('wish_scale', 'Wish scale', "Good for one small wish. Mostly people wish it did not hurt, and that is about the right size.", 'treasure reagent', 'Mass: 1, Glow: 40, Magic: 50, Charm: 30, Value: 40', 'F0DFA0 4E5E8C Dots 50', 'shell', [R('', U, [heal('Owner', 30), fx('stars', 'bell'), 'Consume'], cd=20)]),
 I('twice_feather', 'Twice feather', "It has been ash before and is relaxed about it. Fire near you loses the thread.", 'feather fuel', 'Mass: 1, Glow: 30, Fuel: 40, Value: 18', 'B5623E F0C66A Leaves 45', 'feather', [R('', U, [flag(ring(4, bl(need=[('Flammable', 'Ge', 1)]), 12), 'Burning', 'false'), heal('Owner', 10), fx('ember', 'fire'), 'Consume'], cd=20, b=(24, 8))]),
 I('bottled_yawn', 'Bottled yawn', "Point it away from yourself. Point it at that.", 'reagent treasure', 'Mass: 2, Magic: 40, Brittle: 60, Value: 34', 'E9E1C4 9FA8C4 Pores 35', 'bottle', [R('', U, [goal('Sleep', 500, 'Target', 'Target'), mod('Target', 'Aggressive', 'Set', 0, 500), fx('stars', 'voice_low'), 'Consume'], aim('(kinds: 2, need: [(Size, Le, 70)])'), cd=20)], extra=', reach_dm: 60'),
 I('kind_word', 'Kind word', "You can only use it if you mean it. Say it to somebody.", 'treasure', 'Mass: 0, Charm: 70, Value: 20', 'F2C6B0 D98A7A Flat 20', 'locket', [R('', U, ['Feel(at: Target, mood: Joy, delta: 20)', heal('Target', 6), fx('hearts', 'voice_high'), 'Consume'], aim('(kinds: 14)'), cd=20)], extra=', reach_dm: 50'),
 I('dialstone', 'Dialstone', "A wedge of shell with one hour on it. Yours, by the look of it. It goes by at your pace.", 'stone treasure', 'Hard: 62, Mass: 30, Armor: 40, Sharp: 10, Value: 26', 'A29A74 D6C08A Rings 45', 'stone', [R('', U, [mod('Target', 'Speed', 'Set', 6, 200), fx('ripple', 'click')], aim('(kinds: 2, need: [(Size, Le, 80)])'), cd=900)], stack=20, extra=', workable: true, reach_dm: 50'),
]
write('items/fantastic_drops.ron', '// What the wonders of creatures/fantastic.ron leave, lend or give. Used: Owner = you, Target = what you aim at. Nothing here is only for selling.\n', items)

from dsl import *
from fantastic import FANT, I, U
def flee(d=160): return goal('Flee', d)
def Q(**k):
    d = dict(plan='Quadruped', leg_pct=100, neck_pct=60, tail_pct=100, head_pct=100, girth_pct=100, ears=2); d.update(k)
    return ', '.join(f'{a}: {str(v).lower() if isinstance(v, bool) else v}' for a, v in d.items())
HURT = [R('Badly hurt, it goes.', 'Hurt', [goal('Flee', 240), me('Aggressive', 'Set', 0, 240)], hp('Lt', 30), cd=240)]
HAND = '(kinds: 8)'

# ---------------------------------------------------------------- big cats
C('sunmane', 'Sunmane', 'Sunmanes', "Sleeps twenty hours and is magnificent for four. The noise it makes at dusk is not a threat. It is a roll-call, and you are not on it.",
  "\"The whole veldt went quiet, and then it yawned.\"\nHabit: sleeps in the heat, roars at dusk. Wants: a whole galehorn and no conversation. Counter: walk backwards, slowly; crouch. Friend: a great deal of meat.",
  'predator', 'Alive: 80, Mass: 55, Size: 31, Speed: 85, Jump: 55, Armor: 8, Strength: 85, Sharp: 40, Edible: 10, Hunger: 45, Breeds: 5, Growth: 35, Aging: 15, Aggressive: 60, Fearful: 5, Social: 70, Curious: 20, Tameable: 10, Smart: 35, Senses: 80, Stealth: 35, Dread: 40, Loud: 50',
  85, 18, 'C9A262 7A4628 Fur 20 BC9252', Q(leg_pct=95, neck_pct=75, tail_pct=170, head_pct=115, girth_pct=95, mane=False, ears=1, carry='"lion"'), 'raw_meat 2-3 100, hide 1-2 100, sun_tuft 1-1 70', 'flatcrown_veldt,dry_steppe 4 2 4 92 180 0 15', 'growl', [
  R('Too hot. All of it.', 'DayPhase(Noon)', [goal('Sleep', 4000, 'Me'), me('Aggressive', 'Set', 10, 4000)]),
  R('Dusk roll-call.', 'DayPhase(Dusk)', [me('Speed', 'Add', 10, 3000), fx('ripple', 'howl'), emit('herd_panic', 16)], cd=2400, b=(1, 1)),
  R('Stand still and low and you are scenery.', sees(PL), [me('Aggressive', 'Set', 20, 200), goal('Idle', 100, 'Me')], near(PL, 3, 1, 'Lt'), ch=3000, cd=400)] + HURT,
  'pounce bellow rake', 'Bluffer')

C('dapplecat', 'Dapplecat', 'Dapplecats', "It takes its dinner up a tree so as not to discuss it. If a branch is looking at you, thank it and go round.",
  "\"I counted the leopard's spots. I had time. It was on the branch above the path.\"\nHabit: waits high. Wants: the last one in the line. Counter: look up; it dislikes being noticed. Friend: rare, and on its terms.",
  'predator', 'Alive: 55, Mass: 35, Size: 21, Speed: 90, Jump: 90, Bouncy: 40, Armor: 5, Strength: 70, Sharp: 45, Edible: 10, Hunger: 35, Breeds: 4, Growth: 40, Aging: 18, Aggressive: 55, Fearful: 15, Curious: 25, Tameable: 8, Smart: 45, Senses: 85, Stealth: 75, Nocturnal: 60, Dread: 25',
  50, 15, 'C8A468 4A3626 Dots 60 BA9458', Q(leg_pct=85, neck_pct=65, tail_pct=210, head_pct=95, girth_pct=75, carry='"big_cat"'), 'raw_meat 1-2 100, dapple_pelt 1-1 100, claw 1-1 40', 'fig_jungle,whorl_wood,amber_grove 4 1 1 92 190 0 15', 'growl', [
  R('Seen first, it reconsiders.', f'Hears(min_r: 8)', [me('Stealth', 'Set', 95, 200)], cd=200),
  R('With its kill it goes up.', 'Killed(what: (kinds: 2))', [push('Me', 'Up', 85), goal('Sleep', 1200, 'Me'), fx('leaves', 'growl')], cd=600),
  R('Rain on leaves covers everything.', 'Weather(Rain)', [me('Stealth', 'Set', 90, 2400)])] + HURT,
  'pounce throat_lunge bound_away', 'Ambusher')

C('hoarcat', 'Hoarcat', 'Hoarcats', "Mostly tail. It wraps itself up in it on ledges and is snow until it is not. Shepherds leave it the thin goat and do not say so.",
  "\"I found its footprints in mine.\"\nHabit: follows travellers for a day without once being rude. Wants: height. Counter: fire. Friend: leave meat in the snow and do not wait to be thanked.",
  'predator', 'Alive: 50, Mass: 30, Size: 20, Speed: 85, Jump: 95, Bouncy: 60, Armor: 10, Strength: 65, Sharp: 35, Edible: 10, Hunger: 30, Breeds: 4, Growth: 40, Aging: 14, Aggressive: 45, Fearful: 30, Curious: 70, Tameable: 18, Smart: 45, Senses: 90, Stealth: 80',
  48, 13, 'DAD8D2 6E6E78 Dots 45 E8E6E0', Q(leg_pct=75, neck_pct=65, tail_pct=250, head_pct=95, girth_pct=95, carry='"big_cat"'), 'raw_meat 1-2 100, rime_pelt 1-1 100, claw 1-1 40', 'snowfell,highcrag,rime_spires,lichen_barrens 3 1 1 100 230 0 15', 'growl', [
  R('It is interested in where you are going.', sees(PL), [goal('Follow', 400), me('Stealth', 'Set', 95, 400)], '!' + near(PL, 6), cd=1200),
  R('Snowfall: gone.', 'Weather(Snow)', [me('Stealth', 'Set', 98, 2400), fx('frost', 'shiver')]),
  R('Fed, it thinks about you all winter.', ate(), [me('Tameable', 'Add', 8, 0), me('Aggressive', 'Set', 0, 6000), fx('hearts', 'growl')], cd=600)] + HURT,
  'pounce bound_away rake', 'Ambusher')

C('reedtiger', 'Reedtiger', 'Reedtigers', "Stripes, then nothing, then stripes, nearer. It is the only cat that likes a bath, and the only bath you should leave.",
  "\"The reeds moved, and there was no wind, and the reeds had a face.\"\nHabit: swims at dusk. Wants: tuskers. Counter: stay out of the tall stuff; carry a torch. Friend: no. Admirer: yes.",
  'predator', 'Alive: 85, Mass: 60, Size: 33, Speed: 80, Jump: 50, Swimming: 90, Armor: 10, Strength: 90, Sharp: 45, Edible: 10, Hunger: 40, Breeds: 3, Growth: 30, Aging: 15, Aggressive: 78, Fearful: 5, Smart: 40, Senses: 80, Stealth: 65, Nocturnal: 55, Dread: 45',
  95, 20, 'CE8C4A 33261F Fur 15 C07A3C', Q(leg_pct=80, neck_pct=60, tail_pct=180, head_pct=110, girth_pct=105, mane=False, ears=1, carry='"tiger"'), 'raw_meat 2-3 100, striped_pelt 1-1 100, fang 1-2 80', 'fig_jungle,black_mire,lantern_marsh,fen 2 1 1 88 170 0 15', 'growl', [
  R('In reeds it is reeds.', every(100), [me('Stealth', 'Set', 95, 120)], near(bl(id='reed'), 2)),
  R('A flame in the hand makes it think of other people.', sees(PL), [me('Aggressive', 'Set', 20, 200), goal('Wander', 200, 'Me'), fx('smoke', 'growl')], [hold(it(need=[('Glow', 'Ge', 60)])), hp('Ge', 60)], cd=200),
  R('It warns you once, for its own amusement.', sees(PL), [fx('ripple', 'growl')], near(PL, 8), cd=1200)] + HURT,
  'pounce throat_lunge bellow', 'Ambusher')

# ---------------------------------------------------------------- bears
C('fisherbear', 'Fisherbear', 'Fisherbears', "Stands in the river with the face of somebody waiting for a bus. When the fish comes, the fish has always already arrived.",
  "\"We both fished that pool all morning. It caught nine. It gave me one. It was pity.\"\nHabit: fishes at dawn. Wants: room. Counter: give it the bank. Friend: a fish.",
  'predator', 'Alive: 95, Mass: 85, Size: 42, Speed: 65, Jump: 25, Swimming: 80, Armor: 18, Strength: 90, Sharp: 30, Edible: 10, Hunger: 35, Breeds: 3, Growth: 28, Aging: 12, Aggressive: 35, Fearful: 10, Curious: 40, Tameable: 20, Smart: 45, Senses: 75, Dread: 35, Loud: 25',
  115, 19, '7A5A40 4A3628 Fur 25 8C6A4C', Q(leg_pct=70, neck_pct=55, tail_pct=20, head_pct=120, girth_pct=160, ears=1, mane=True, carry='"bear"'), 'raw_meat 3-4 100, hide 2-3 100, bear_grease 1-2 100', 'shore,fen,pinehold,lichen_barrens 2 1 1 88 180 0 15', 'voice_low', [
  R('A fish within reach is a fish in the past.', sees(cr('fish', need=[('Size', 'Le', 15)])), [goal('Attack', 160), fx('splash', 'splash')], cd=900),
  R('Too close on its bank: it stands up. That is the whole message.', sees(PL), [me('Size', 'Add', 8, 200), me('Dread', 'Set', 60, 200), fx('dust', 'growl')], near(PL, 5), cd=600),
  R('Handed a fish, it fishes for two.', ate(), [drop('raw_fish', 2), me('Aggressive', 'Set', 0, 6000), fx('hearts', 'voice_low')], cd=6000, b=(2, 1)),
  R('Snow is the end of the working year.', 'Weather(Snow)', [goal('Sleep', 6000, 'Me')])] + HURT,
  'maw_snap ground_slam bellow', 'Bluffer')

C('dozebear', 'Dozebear', 'Dozebears', "Black, white and unhurried. It eats one plant, badly, sitting down, and has never been seen to need anything else.",
  "\"It fell off the wall. It got back on the wall. It fell off the wall.\"\nHabit: sits. Wants: breadrush. Friend: breadrush. Counter: it would have to notice you.",
  'grazer pet', 'Alive: 70, Mass: 75, Size: 30, Speed: 28, Jump: 30, Bouncy: 70, Armor: 15, Strength: 55, Edible: 25, Hunger: 35, Breeds: 2, Growth: 25, Aging: 12, Fearful: 15, Curious: 55, Tameable: 40, Smart: 25, Senses: 35, Charm: 85',
  75, 8, 'EFECE4 2E2C30 Patches 0 2E2C30'.replace('Patches', 'Flat'), Q(leg_pct=60, neck_pct=55, tail_pct=20, head_pct=140, girth_pct=170, ears=0, carry='"panda"'), 'hide 1-2 100, raw_meat 2-3 100', 'blossom_terraces,mistwood 4 1 2 92 180 0 15', 'voice_mid', [
  R('It stops for a sit.', every(400), [goal('Idle', 380, 'Me')], ch=5000),
  R('Now and then it falls off something, or onto it.', every(900), [push('Me', 'Up', 35), fx('dust', 'voice_mid')], ch=3000),
  R('Fed, it leans on you. It is heavy and it is a compliment.', ate(), [heal('Other', 6), goal('Follow', 1200), fx('hearts', 'voice_mid')], cd=400),
  R('People come for miles.', every(1200), [feel(8, 'Joy', 4), fx('hearts', 'voice_mid')], near('(kinds: 4)', 8))],
  'crust_roll shove curl_up', 'Turtle')

# ---------------------------------------------------------------- foxes and small hunters
C('emberfox', 'Emberfox', 'Emberfoxes', "It knows which gate does not latch. It knows you know. It would like credit for not mentioning it.",
  "\"It lay down dead at my feet, and when I went for the shovel it took my supper.\"\nHabit: plays dead. Wants: eggs, applause. Friend: eggs, left out, repeatedly. Counter: a goose.",
  'predator', 'Alive: 22, Mass: 10, Size: 11, Speed: 85, Jump: 55, Strength: 25, Sharp: 20, Edible: 12, Hunger: 40, Breeds: 10, Growth: 60, Aging: 25, Aggressive: 20, Fearful: 50, Curious: 80, Tameable: 30, Smart: 70, Senses: 90, Stealth: 60, Charm: 35',
  20, 5, 'C0703C EFE6D6 Fur 20 B06232', Q(leg_pct=80, neck_pct=60, tail_pct=40, head_pct=100, girth_pct=75, ears=3, carry='"fox"'), 'raw_meat 1-1 100, hide 1-1 100, fox_charm 1-1 25', 'home_valley,paleleaf_wood,amber_grove,chalk_downs,heather_moor 4 1 1 92 180 0 15', 'squeak', [
  R('An egg is an egg.', sees(it(id='egg')), [goal('Take', 300), me('Stealth', 'Set', 90, 300)], cd=200),
  R('Struck, it dies. It is very good.', 'Hurt', [me('Speed', 'Set', 0, 60), me('Stealth', 'Set', 100, 100), 'Goal(who: Other, goal: Wander, toward: Other, dur: 60)', fx('dust', 'squeak')], hp('Lt', 70), cd=600),
  R('Struck again, it is elsewhere.', 'Hurt', [me('Speed', 'Set', 100, 200), flee(200)], '!' + hp('Ge', 70), cd=100),
  R('Fed, it brings you something of somebody\'s.', ate(), [drop('lost_glove'), fx('hearts', 'squeak')], ch=5000, cd=12000, b=(1, 1))],
  'hamstring bolt bound_away', 'Trickster')

C('sandfox', 'Sandfox', 'Sandfoxes', "Three parts ears. It can hear a beetle change its mind under a foot of sand, and it can hear you thinking about sitting down.",
  "\"They all turned to look at the hill, and then something came over the hill.\"\nHabit: listens; the den listens with it. Wants: beetles. Friend: sit still. Counter: you will not get near enough to need one.",
  'prey', 'Alive: 12, Mass: 4, Size: 7, Speed: 90, Jump: 80, Burrow: 14, Strength: 12, Sharp: 10, Edible: 35, Hunger: 25, Breeds: 22, Growth: 65, Aging: 28, Fearful: 70, Social: 75, Curious: 65, Tameable: 25, Smart: 40, Senses: 100, Stealth: 45, Charm: 50, Nocturnal: 55',
  12, 3, 'DCC59A F2E8D2 Fur 20 CFB588', Q(leg_pct=80, neck_pct=65, tail_pct=40, head_pct=115, girth_pct=70, ears=4, horns=0, carry='"fox"'), 'hide 1-1 60, raw_meat 1-1 60', 'glass_dunes,dry_steppe,ember_steppe,saltflat,stranded_reef 6 2 5 92 180 0 15', 'squeak', [
  R('A hunter, over there. Now everyone knows, including you.', sees(cr('predator')), [emit('pup_whistle', 16), flee(200), fx('dust', 'squeak')], cd=200),
  R('', sig('pup_whistle'), [goal('Flee', 160), me('Speed', 'Add', 10, 160)], cd=100),
  R('A beetle, below.', sees(cr('insect', need=[('Size', 'Le', 8)])), [goal('Attack', 100), push('Me', 'Up', 45), fx('dust', 'squeak')], cd=400),
  R('Tamed or merely fed, it lends you its ears.', ate(), [ot('Senses', 'Max', 95, 2400), fx('hearts', 'squeak')], cd=1200)],
  'dig_in bound_away alarm_call', 'Skittish')

C('rillotter', 'Rillotter', 'Rillotters', "Holds hands to sleep so nobody drifts off. Has one stone it likes and will show you the stone.",
  "\"It gave me its stone to hold. I gave it back. That was the correct answer.\"\nHabit: juggles; naps in a raft. Wants: shellfish, slides. Friend: clams and patience. Counter: do not keep the stone.",
  'pet', 'Alive: 22, Mass: 14, Size: 11, Speed: 45, Jump: 30, Swimming: 100, Buoyant: 80, Strength: 18, Sharp: 10, Edible: 12, Hunger: 30, Breeds: 8, Growth: 55, Aging: 22, Aggressive: 5, Fearful: 40, Social: 85, Curious: 90, Tameable: 45, Smart: 60, Senses: 65, Charm: 75',
  22, 4, '6E5442 C9B49A Fur 25 5E4636', Q(leg_pct=45, neck_pct=85, tail_pct=160, head_pct=105, girth_pct=85, ears=1, carry='"whiskers"'), 'favourite_stone 1-1 50, hide 1-1 80', 'lantern_marsh,palm_strand,shore,blossom_terraces 3 2 4 88 104 0 15', 'squeak', [
  R('Night: they link up and drift.', 'DayPhase(Dusk)', [goal('Gather', 2400, 'Me'), fx('hearts', 'splash')]),
  R('Clam. Stone. Crack.', sees(it(id='shell')), [goal('Take', 200), fx('chips', 'click')], cd=300),
  R('Play is most of the job.', every(700), [push('Me', 'Up', 40), fx('splash', 'squeak')], near(bl(id='water'), 3), ch=5000),
  R('Fed, it shows you the stone, and once it means it.', ate(), [drop('favourite_stone'), fx('hearts', 'squeak')], ch=2500, cd=6000, b=(1, 1))],
  'dart sting scatter', 'Schooler')

C('stripebadger', 'Stripebadger', 'Stripebadgers', "Owns the hill, by its own account. Leaves by the front door every evening at the same minute and is annoyed to find you on the step.",
  "\"I built a cellar. It had been a badger's cellar.\"\nHabit: nightly rounds. Wants: worms, precedent. Counter: step aside; it will not. Friend: honeycomb.",
  'dark', 'Alive: 35, Mass: 35, Size: 13, Speed: 40, Jump: 25, Burrow: 24, Armor: 30, Strength: 50, Sharp: 35, Edible: 15, Hunger: 30, Breeds: 6, Growth: 50, Aging: 18, Aggressive: 30, Fearful: 15, Curious: 30, Tameable: 25, Smart: 40, Senses: 60, Nocturnal: 85',
  38, 10, '6A6A6C E9E5DA Strata 45 57585A', Q(leg_pct=45, neck_pct=50, tail_pct=50, head_pct=110, girth_pct=130, ears=1), 'hide 1-1 100, raw_meat 1-2 100, claw 1-1 50', 'paleleaf_wood,chalk_downs,heather_moor 4 1 2 92 170 0 15', 'growl', [
  R('In the way, are you.', sees(PL), [push('Other', 'Away', 60), fx('anger', 'growl')], near(PL, 1), cd=200),
  R('It turns the soil as it goes and somebody plants the hole.', every(1200), [setb('RandomNear(r: 2, sel: (kinds: 1, id: "tall_grass"))', 'Air'), drop('fiber'), fx('dust', 'dig_soil')], ch=3000, b=(2, 1)),
  R('Honeycomb excuses much.', ate(), [goal('Follow', 1200), me('Aggressive', 'Set', 0, 6000), fx('hearts', 'growl')]),
  R('It has never been afraid of a goose, or a wolf, or you.', 'Hurt', [me('Aggressive', 'Set', 85, 400), me('Armor', 'Add', 25, 400), fx('anger', 'growl')], cd=300)],
  'rake dig_in frenzy', 'Territorial')

# ---------------------------------------------------------------- monkeys
C('steamape', 'Steamape', 'Steamapes', "They sit in the hot spring with snow on their heads, and there is always one towel's worth of room, and it is never offered.",
  "\"I got in. Nobody said anything. The eldest moved over, a very little.\"\nHabit: baths. Wants: warmth, seniority. Friend: fruit, and wait to be invited. Counter: throw snow; you will lose.",
  'prey', 'Alive: 30, Mass: 25, Size: 20, Speed: 55, Jump: 75, Swimming: 40, Strength: 30, Edible: 30, Hunger: 25, Breeds: 12, Growth: 45, Aging: 15, Fearful: 35, Social: 90, Curious: 75, Tameable: 20, Smart: 75, Senses: 65, Charm: 60',
  30, 5, 'B4AAA0 C97A6E Fur 25 A69B90', 'plan: Biped, leg_pct: 60, neck_pct: 20, tail_pct: 15, head_pct: 125, girth_pct: 120, ears: 0, mane: false, carry: "monkey_face"', 'hide 1-1 80, bath_salts 1-1 50', 'snowfell,rime_spires,lichen_barrens,highcrag 5 3 6 92 220 0 15', 'voice_mid', [
  R('Warm water: everyone in, by rank.', every(200), [goal('Idle', 190, 'Me'), heal('Me', 2), fx('steam', 'voice_mid')], near(bl(id='balmwater'), 5)),
  R('A fire will do.', every(200), [goal('Idle', 190, 'Me'), fx('steam', 'voice_mid')], near(bl(need=[('Glow', 'Ge', 60)]), 5), cd=1200),
  R('Snowball.', 'Hurt', [hurt('Other', 1, 'Cold'), ot('Speed', 'Sub', 15, 100), emit('fig_alarm', 12), fx('frost', 'voice_high')], cd=60),
  R('Seniority is conferred with fruit.', ate(), [drop('bath_salts'), me('Tameable', 'Add', 5, 0), fx('hearts', 'voice_mid')], cd=9000, b=(1, 1))],
  'boulder_toss scatter alarm_call', 'Schooler')

C('howlmonk', 'Howlmonk', 'Howlmonks', "The day does not begin until they say so, and they say so for forty minutes. The jungle has complained. The complaint was not audible.",
  "\"I thought it was a storm. It was breakfast.\"\nHabit: sings the sun up. Wants: figs, an echo. Friend: howl back. Counter: they throw what they have, and they have figs.",
  'prey', 'Alive: 22, Mass: 14, Size: 15, Speed: 60, Jump: 95, Bouncy: 60, Strength: 18, Edible: 34, Hunger: 28, Breeds: 16, Growth: 50, Aging: 18, Fearful: 45, Social: 90, Curious: 60, Tameable: 18, Smart: 55, Senses: 70, Loud: 100, Charm: 35',
  20, 3, '7C4630 3A2A26 Fur 30 6A3A28', 'plan: Biped, leg_pct: 65, neck_pct: 30, tail_pct: 250, head_pct: 115, girth_pct: 95, ears: 0, carry: "monkey_face"', 'raw_meat 1-1 80, glowfig 1-2 60', 'fig_jungle,palm_strand,whorl_wood 6 3 6 92 190 0 15', 'howl', [
  R('Good morning. GOOD MORNING.', 'DayPhase(Dawn)', [emit('howl_up', 16), fx('ripple', 'howl')], b=(1, 1)),
  R('', sig('howl_up'), [me('Loud', 'Set', 100, 600), fx('ripple', 'howl')], ch=6000, cd=600),
  R('Teeth below: everybody up, and everybody says so.', sees(cr('predator')), [emit('fig_alarm', 16), push('Me', 'Up', 85), fx('leaves', 'howl')], cd=300),
  R('', sig('fig_alarm'), [push('Me', 'Up', 80), goal('Flee', 160)], cd=100),
  R('Fed, it drops you a fig from a height, with its compliments.', ate(), [drop('glowfig'), fx('hearts', 'howl')], cd=4800, b=(1, 1))],
  'shriek scatter bound_away', 'Schooler')

# ---------------------------------------------------------------- horses
C('moorpony', 'Moorpony', 'Moorponies', "Short, wide and in favour of standing still. It has carried three generations of one family and has opinions of each.",
  "\"I fell off, and it waited, and it looked disappointed.\"\nHabit: turns its back to rain. Wants: the good side of the gate. Friend: grain. It will let you know when. Counter: do not stand behind it.",
  'grazer mount livestock', 'Alive: 55, Mass: 65, Size: 31, Speed: 70, Jump: 40, Armor: 8, Strength: 50, Edible: 40, Hunger: 30, Breeds: 14, Growth: 40, Aging: 12, Fearful: 35, Social: 70, Curious: 40, Tameable: 50, Smart: 40, Senses: 60, Charm: 45',
  62, 8, '8A6A4C 3E3028 Fur 25 7C5E42', Q(leg_pct=85, neck_pct=100, tail_pct=20, head_pct=105, girth_pct=120, ears=2, mane=False, carry='"horse"'), 'raw_meat 2-3 100, hide 1-2 100, mane_braid 1-1 30', 'heather_moor,chalk_downs 6 2 5 92 180 0 15', 'voice_mid', [
  R('Weather: backs to it, all of them, as one.', 'Weather(Rain)', [goal('Gather', 1200, 'Me'), me('Armor', 'Add', 10, 1200)]),
  R('Behind it, were you.', 'Hurt', [push('Other', 'Away', 85), emit('herd_panic', 8), fx('dust', 'hit')], cd=80),
  R('', sig('herd_panic'), [flee(140)], cd=100),
  R('Fed at the gate, it allows a hand on the neck, and thereafter a leg over.', ate(), [me('Tameable', 'Add', 5, 0), fx('hearts', 'voice_mid')], cd=100)],
  'shy_kick trample bolt', 'Stampeder')

C('plainsteed', 'Plainsteed', 'Plainsteeds', "It ran past, and a moment later so did the sound of it. Nobody owns one. Two or three have been owned by one.",
  "\"I held out an apple for a week.\"\nHabit: runs because it can. Wants: distance. Friend: be boring, in one place, with grain. Counter: open ground, and then only the back of it.",
  'grazer mount', 'Alive: 60, Mass: 60, Size: 40, Speed: 100, Jump: 60, Strength: 50, Edible: 40, Hunger: 30, Breeds: 12, Growth: 45, Aging: 14, Fearful: 65, Social: 80, Curious: 35, Tameable: 22, Smart: 35, Senses: 90, Charm: 45',
  62, 9, 'C4A070 2E2622 Fur 20 B89262', Q(leg_pct=130, neck_pct=145, tail_pct=20, head_pct=88, girth_pct=88, ears=2, mane=False, carry='"horse"'), 'raw_meat 2-3 100, hide 2-2 100, mane_braid 1-1 40', 'dry_steppe,flatcrown_veldt,ember_steppe,sky_meadow 5 3 6 92 190 0 15', 'voice_mid', [
  R('One goes, all go.', sees(cr('predator')), [emit('runner_bolt', 16), flee(240), fx('dust', 'voice_mid')], cd=160),
  R('', sig('runner_bolt'), [flee(200), me('Speed', 'Add', 10, 200)], cd=100),
  R('For the pleasure of it.', 'DayPhase(Dawn)', [goal('Wander', 1200, 'Me'), me('Speed', 'Set', 100, 1200), fx('dust', 'voice_mid')]),
  R('Every handful of grain is a word it knows.', ate(), [me('Tameable', 'Add', 6, 0), me('Fearful', 'Sub', 5, 0), fx('hearts', 'voice_mid')], cd=200)],
  'shy_kick bolt trample', 'Stampeder')

C('flickermare', 'Flickermare', 'Flickermares', "Look at one and you can see it. Look at ten and there are about seven, in the wrong places, going the other way.",
  "\"I aimed at the herd. The herd is not a thing you can aim at.\"\nHabit: bunches when chased. Wants: company; alone it is only a striped horse. Friend: a long business. Counter: get it alone.",
  'grazer prey mount', 'Alive: 50, Mass: 55, Size: 34, Speed: 92, Jump: 45, Strength: 50, Edible: 50, Hunger: 35, Breeds: 16, Growth: 45, Aging: 16, Fearful: 60, Social: 95, Curious: 25, Tameable: 14, Smart: 25, Senses: 80, Charm: 30',
  52, 9, 'EDE8DC 2B282C Flat 0 EDE8DC', Q(leg_pct=110, neck_pct=120, tail_pct=20, head_pct=95, girth_pct=105, ears=3, mane=False, carry='"zebra"'), 'raw_meat 2-3 100, striped_pelt 1-1 40, hide 1-1 100', 'flatcrown_veldt,dry_steppe,singing_mesa 7 4 7 92 180 0 15', 'voice_mid', [
  R('Bunched, they are hard to pick from.', every(60), [me('Stealth', 'Set', 85, 80)], near(cr(id='flickermare'), 6, 3)),
  R('Chased, they flicker.', sees(cr('predator')), [emit('herd_stare', 14), ot('Senses', 'Sub', 40, 100), flee(160), fx('dust', 'voice_mid')], cd=160),
  R('', sig('herd_stare'), [goal('Flee', 140)], cd=100),
  R('The hind end is not decorative.', 'Hurt', [push('Other', 'Away', 90), fx('dust', 'hit')], cd=80)],
  'shy_kick bolt scatter', 'Stampeder')

# ---------------------------------------------------------------- reptiles and turtles
C('basker', 'Basker', 'Baskers', "Until ten in the morning it is a stone. From ten until four it is a lizard on a stone. It is happier than anyone you know.",
  "\"I sat on it. It did not mind until noon.\"\nHabit: sun. Wants: sun. Friend: do not be a cloud. Counter: shade; it stops, mid-chew.",
  'grazer prey', 'Alive: 30, Mass: 35, Size: 17, Speed: 50, Jump: 25, Armor: 40, Strength: 30, Sunfed: 10, Edible: 40, Hunger: 18, Breeds: 14, Growth: 45, Aging: 12, Fearful: 45, Social: 40, Curious: 25, Tameable: 30, Smart: 15, Senses: 45, Charm: 30',
  32, 6, '7F8C5E C9A05C Scales 45 6E7C50', Q(leg_pct=35, neck_pct=55, tail_pct=230, head_pct=90, girth_pct=95, ears=0, spikes=True, carry='"scaly_snout"'), 'raw_meat 1-2 100, basker_scale 1-2 100', 'saltflat,singing_mesa,ember_steppe,glass_dunes,palm_strand 6 2 4 92 190 0 15', 'click', [
  R('Dark: stone.', every(200), [me('Speed', 'Set', 5, 220), me('Armor', 'Set', 70, 220)], light('Le', 6)),
  R('Noon. Oh, noon.', 'DayPhase(Noon)', [me('Speed', 'Set', 90, 2400), goal('Idle', 1200, 'Me'), fx('hearts', 'click')]),
  R('Fed, it lets you warm your hands.', ate(), [ot('Cold', 'Set', 0, 1200), heal('Other', 3), fx('hearts', 'click')], cd=600),
  R('The tail is a door closing.', 'Hurt', [push('Other', 'Away', 60), hurt('Other', 2, 'Blunt'), fx('dust', 'hit')], cd=80)],
  'tail_sweep bolt curl_up', 'Skittish')

C('wallgecko', 'Wallgecko', 'Wallgeckos', "Lives upside down over the lamp and eats what the lamp brings. A house with one has luck; a house with two has fewer moths.",
  "\"It is not paying rent, but it is doing nights.\"\nHabit: lamp-side from dusk. Wants: a lamp. Friend: hang one. Counter: a cat.",
  'prey pet', 'Alive: 5, Mass: 1, Size: 3, Speed: 55, Jump: 100, Bouncy: 90, Sticky: 10, Edible: 30, Hunger: 15, Breeds: 24, Growth: 75, Aging: 30, Fearful: 60, Curious: 60, Tameable: 60, Smart: 20, Senses: 60, Stealth: 50, Nocturnal: 60, Charm: 45',
  5, 0, 'C4B48A D98A5A Dots 45 B5A47A', Q(leg_pct=30, neck_pct=55, tail_pct=180, head_pct=130, girth_pct=75, ears=0, carry='"scaly_snout"'), 'fiber 1-1 50', 'home_valley,fig_jungle,palm_strand,singing_mesa,blossom_terraces 5 1 3 92 180 0 15', 'click', [
  R('A small flier near a light.', sees(cr('insect', need=[('Size', 'Le', 4)])), [goal('Attack', 100), push('Me', 'Up', 50), hurt('Other', 5, 'Pierce'), fx('dust', 'click')], cd=300),
  R('By a lamp, home.', every(300), [goal('Idle', 280, 'Me'), feel(6, 'Content', 2)], near(bl('light'), 4), cd=600),
  R('Grabbed, it leaves you the tail and its regards.', 'Hurt', [drop('skink_tail'), flee(200), me('Speed', 'Set', 100, 200)], cd=6000, b=(1, 1)),
  R('Fed, it brings luck, which feels like a small hop.', ate(), [ot('Jump', 'Add', 20, 1200), fx('hearts', 'click')], cd=600)],
  'bolt bound_away', 'Skittish')

C('ropeadder', 'Ropeadder', 'Ropeadders', "Eleven feet of hug. It is not venomous, not fast and not cross. It is simply cold, and you are warm, and you had stopped moving.",
  "\"I woke up wearing it.\"\nHabit: seeks warmth. Wants: a lap. Friend: be warm. Counter: be cold, or keep walking.",
  'prey', 'Alive: 35, Mass: 30, Size: 22, Speed: 22, Swimming: 70, Armor: 12, Strength: 60, Edible: 30, Hunger: 10, Breeds: 8, Growth: 40, Aging: 14, Aggressive: 0, Fearful: 25, Curious: 70, Tameable: 45, Smart: 20, Senses: 45, Stealth: 55, Charm: 25',
  36, 6, '9A7E54 5A3E2A Swirl 55 8A6E46', 'plan: Serpent, leg_pct: 0, neck_pct: 0, tail_pct: 200, head_pct: 75, girth_pct: 85, ears: 0', 'basker_scale 1-1 60, raw_meat 1-2 100', 'fig_jungle,amber_grove,black_mire,mistwood 4 1 1 92 170 0 15', 'click', [
  R('Hold still.', sees(PL), [ot('Speed', 'Sub', 45, 80), heal('Other', 2), fx('hearts', 'click')], near(PL, 1), cd=300),
  R('A fire. A fire!', sees(PL), [goal('Follow', 300)], hold(it(need=[('Glow', 'Ge', 60)])), cd=600),
  R('Frost puts it out like a light.', 'Weather(Snow)', [goal('Sleep', 2400, 'Me'), me('Speed', 'Set', 0, 2400)]),
  R('Hurt, it does the one thing it knows, harder.', 'Hurt', [ot('Speed', 'Set', 0, 60), fx('anger', 'click')], cd=200)],
  'grapple bolt', 'Brawler')

C('logjaw', 'Logjaw', 'Logjaws', "There were eight logs in the pool. There are now seven logs in the pool and one of the logs is thinking.",
  "\"I stood on it to fish.\"\nHabit: floats; waits; is a log. Wants: whatever drinks last. Counter: do not drink last; throw meat the other way. Friend: birds clean its teeth. Be a bird.",
  'predator', 'Alive: 90, Mass: 85, Size: 38, Speed: 45, Jump: 20, Swimming: 100, Buoyant: 60, Armor: 60, Strength: 95, Sharp: 45, Edible: 12, Hunger: 18, Breeds: 3, Growth: 25, Aging: 5, Aggressive: 76, Fearful: 0, Smart: 25, Senses: 30, Stealth: 80, Dread: 40',
  105, 22, '6A6E4E 4A4636 Bark 50 5C6044', Q(leg_pct=25, neck_pct=55, tail_pct=230, head_pct=115, girth_pct=105, ears=0, spikes=True, carry='"log_snout"'), 'raw_meat 2-4 100, logjaw_hide 1-2 100, fang 1-3 100', 'black_mire,flatcrown_veldt,fig_jungle,lantern_marsh 3 1 2 86 104 0 15', 'growl', [
  R('In water it is a log.', every(80), [me('Stealth', 'Set', 98, 100)], near(bl(id='water'), 1)),
  R('On land it is out of its depth.', every(100), [me('Speed', 'Set', 22, 110)], '!' + near(bl(id='water'), 5)),
  R('Dropped meat is easier.', sees(it('meat')), [goal('Take', 200), me('Aggressive', 'Set', 0, 600), fx('splash', 'growl')], cd=300),
  R('The birds have an arrangement.', sees(cr('bird')), [me('Aggressive', 'Set', 0, 200), goal('Idle', 200, 'Me')], near(cr('bird'), 3), cd=400)],
  'death_roll maw_snap tail_sweep', 'Ambusher')

C('moonturtle', 'Moonturtle', 'Moonturtles', "Goes round the whole sea to lay eggs on the beach it was laid on, and has never told anyone why that beach, though it is a good beach.",
  "\"They came up under the moon, forty of them, and wept, and went back.\"\nHabit: ashore at midnight, gone by dawn. Wants: dark sand. Friend: put out your torch. Counter: none wanted.",
  'grazer', 'Alive: 70, Mass: 70, Size: 30, Speed: 14, Swimming: 100, Buoyant: 60, Armor: 80, Edible: 25, Hunger: 12, Breeds: 5, Growth: 15, Aging: 2, Fearful: 35, Social: 30, Curious: 25, Smart: 25, Senses: 45, Charm: 55, Glow: 6',
  80, 4, '6F8C7C C4CBA0 Scales 40 5E7C6E', Q(leg_pct=22, neck_pct=60, tail_pct=20, head_pct=85, girth_pct=140, ears=0, shell=True, carry='"flippers"'), 'shell 2-3 100, moon_shell 1-1 60', 'shore,palm_strand,open_sea 4 1 3 80 102 0 15', 'splash', [
  R('In the water it is not slow at all.', every(80), [me('Speed', 'Set', 70, 100)], near(bl(id='water'), 1)),
  R('Midnight: up the beach.', 'DayPhase(Midnight)', [drop('egg', 2), me('Glow', 'Set', 40, 3000), fx('stars', 'splash')], near(bl(id='sand'), 4), b=(2, 1)),
  R('A bright light and it forgets which way the sea is.', sees(PL), [goal('Wander', 200, 'Me'), fx('tears', 'splash')], hold(it(need=[('Glow', 'Ge', 60)])), cd=400),
  R('Greens from the hand: a ride, as far as the breakers.', ate(), [ot('Swimming', 'Max', 90, 2400), goal('Follow', 1200), fx('hearts', 'splash')], cd=600)],
  'curl_up shove', 'Turtle')

C('gardentortoise', 'Gardentortoise', 'Gardentortoises', "Has been in the garden longer than the garden. Everybody's grandmother remembers it being the same size, and cross about the same lettuce.",
  "\"It came with the house. The house came with it.\"\nHabit: eats weeds, and one thing that is not a weed. Wants: lettuce. Friend: you have no choice; it lives here now. Counter: a low wall.",
  'grazer pet', 'Alive: 40, Mass: 35, Size: 10, Speed: 7, Armor: 88, Edible: 25, Hunger: 14, Breeds: 3, Growth: 12, Aging: 0, Fearful: 15, Curious: 45, Tameable: 60, Smart: 25, Senses: 30, Charm: 55',
  45, 2, '8E8A5A C9B878 Scales 45 7E7A4E', Q(leg_pct=30, neck_pct=75, tail_pct=20, head_pct=90, girth_pct=130, ears=0, shell=True, carry='"scaly_snout"'), 'shell 1-2 100', 'home_valley,chalk_downs,amber_grove,dry_steppe 5 1 2 92 170 0 15', 'click', [
  R('It weeds. Mostly.', every(600), ['Break(at: RandomNear(r: 1, sel: (kinds: 1, id: "bramble")), drop: false)', fx('leaves', 'eat')], near(bl(id='bramble'), 1), b=(2, 1)),
  R('And what it has weeded, it returns, in time, improved.', every(1800), [drop('dung_cake'), fx('dust', 'click')], near(bl('crop'), 5), ch=2500, b=(1, 1)),
  R('Fed, it extends the neck. This is a great honour and takes a while.', ate(), [heal('Other', 4), goal('Follow', 2400), fx('hearts', 'click')], cd=300),
  R('In.', 'Hurt', [me('Armor', 'Set', 100, 200), me('Speed', 'Set', 0, 200), fx('dust', 'close')], cd=100)],
  'curl_up shove', 'Turtle')

C('scalecurl', 'Scalecurl', 'Scalecurls', "A pine cone with ambitions. Frightened, it becomes a ball, and on a hill it becomes a ball with somewhere to be.",
  "\"I kicked it by accident, and it went all the way down, and it looked delighted.\"\nHabit: rolls. Wants: ants. Friend: gentle hands; a slope. Counter: it is one.",
  'prey', 'Alive: 24, Mass: 16, Size: 11, Speed: 28, Jump: 20, Burrow: 18, Bouncy: 80, Armor: 75, Sharp: 15, Edible: 30, Hunger: 15, Breeds: 14, Growth: 45, Aging: 18, Fearful: 60, Curious: 50, Tameable: 35, Smart: 20, Senses: 50, Nocturnal: 60, Charm: 50',
  26, 3, '9A7C56 5E4A34 Scales 65 86693F', Q(leg_pct=45, neck_pct=60, tail_pct=200, head_pct=70, girth_pct=105, ears=0, shell=True, carry='"scaly_snout"'), 'chitin_plate 1-2 80, raw_meat 1-1 60', 'mistwood,fig_jungle,ember_steppe,bone_orchard 5 1 2 92 180 0 15', 'click', [
  R('Ball.', 'Hurt', [me('Armor', 'Set', 95, 160), push('Me', 'Away', 80), hurt('Other', 2, 'Pierce'), fx('dust', 'click')], cd=80),
  R('Small crawling things are an ingredient.', sees(cr('insect', need=[('Size', 'Le', 6)])), [goal('Attack', 120), fx('dust', 'eat')], cd=600),
  R('Fed, it lets you scratch under a scale. One comes off, and it is yours.', ate(), [drop('chitin_plate'), fx('hearts', 'click')], cd=12000, b=(1, 1))],
  'crust_roll curl_up dig_in', 'Turtle')

# ---------------------------------------------------------------- owls, bats, butterflies, a beach comedian
C('lampowl', 'Lampowl', 'Lampowls', "White, silent and shaped like a surprise. It has rented the same barn for ninety years and pays in mice.",
  "\"A face went past the window. Only a face.\"\nHabit: quarters the fields at dusk. Wants: a beam to sit on. Friend: leave the barn door open. Counter: a mob of small birds.",
  'dark bird predator', 'Alive: 16, Mass: 5, Size: 10, Speed: 75, Jump: 40, Flying: 55, Strength: 25, Sharp: 30, Edible: 12, Hunger: 30, Breeds: 5, Growth: 50, Aging: 20, Aggressive: 10, Fearful: 40, Curious: 45, Tameable: 25, Smart: 50, Senses: 100, Stealth: 85, Nocturnal: 95, Charm: 45',
  16, 7, 'EFE8DA C9A46A Speckle 30 D9BE8C', 'plan: Bird, leg_pct: 80, neck_pct: 10, tail_pct: 80, head_pct: 175, girth_pct: 120, ears: 0, wings: true, carry: "owl_disc"', 'silent_feather 1-2 100', 'chalk_downs,heather_moor,bone_orchard,flatcrown_veldt 4 1 1 92 200 0 8', 'howl', [
  R('A vole, in the third furrow.', sees(cr(need=[('Edible', 'Ge', 30), ('Size', 'Le', 7)])), [goal('Attack', 160), me('Stealth', 'Set', 100, 160)], cd=900),
  R('It turns the whole head to look at you. It has finished looking before you have.', sees(PL), [goal('Idle', 60, 'Me'), fx('dust', 'howl')], near(PL, 6), cd=600),
  R('Fed, it leaves a feather and you walk home without a sound.', ate(), [drop('silent_feather'), ot('Stealth', 'Max', 60, 1200), fx('hearts', 'howl')], cd=6000, b=(1, 1)),
  R('', 'DayPhase(Dawn)', [goal('Sleep', 9000, 'Me')])],
  'swoop take_wing', 'Diver')

C('bobowl', 'Bobowl', 'Bobowls', "Eight inches, long legs, lives in a hole and does not think much of you. It bobs when it disagrees. It is always bobbing.",
  "\"I was told off by an owl in a hole.\"\nHabit: bobs at intruders. Wants: you, further away. Friend: beetles, from a distance. Counter: be stared at.",
  'bird prey', 'Alive: 9, Mass: 2, Size: 6, Speed: 55, Jump: 40, Flying: 25, Burrow: 10, Strength: 10, Edible: 30, Hunger: 22, Breeds: 24, Growth: 65, Aging: 28, Fearful: 45, Social: 55, Curious: 60, Tameable: 25, Smart: 40, Senses: 90, Charm: 60, Loud: 25',
  9, 2, 'A58A64 EFE4CC Speckle 45 94794F', 'plan: Bird, leg_pct: 200, neck_pct: 20, tail_pct: 50, head_pct: 165, girth_pct: 95, ears: 0, wings: true, carry: "owl_disc"', 'feather 1-2 100', 'dry_steppe,flatcrown_veldt,saltflat,ember_steppe,singing_mesa 6 2 4 92 180 0 15', 'chirp', [
  R('No.', sees(PL), [push('Me', 'Up', 18), fx('dust', 'chirp')], near(PL, 8), cd=60),
  R('Hunter: it does an excellent rattlesnake.', sees(cr('predator')), [me('Dread', 'Set', 45, 160), ot('Speed', 'Sub', 15, 100), fx('dust', 'click')], cd=300),
  R('And in.', 'Hurt', [me('Stealth', 'Set', 95, 200), flee(120), fx('dust', 'chirp')], cd=100),
  R('A beetle softens its position.', ate(), [me('Fearful', 'Sub', 8, 0), ot('Senses', 'Max', 90, 1200), fx('hearts', 'chirp')], cd=600)],
  'dig_in alarm_call take_wing', 'Territorial')

C('figbat', 'Figbat', 'Figbats', "A fox that took up flying and fruit. Whole trees of them hang about until dusk, arguing, and then the sky leaves.",
  "\"Every fig tree in that valley was planted by accident, at night, from above.\"\nHabit: leaves at dusk, all at once. Wants: figs. Friend: any fruit. Counter: smoke.",
  'bird prey pet', 'Alive: 14, Mass: 5, Size: 14, Speed: 60, Flying: 55, Edible: 32, Hunger: 25, Breeds: 20, Growth: 55, Aging: 20, Fearful: 45, Social: 90, Curious: 65, Tameable: 35, Smart: 35, Senses: 80, Nocturnal: 90, Charm: 45, Loud: 30',
  13, 1, '5E4436 C0763E Fur 30 4A362E', 'plan: Bird, leg_pct: 35, neck_pct: 50, tail_pct: 25, head_pct: 130, girth_pct: 105, ears: 0, wings: false, carry: "bat_ears"', 'hide 1-1 50, raw_meat 1-1 60', 'fig_jungle,palm_strand,whorl_wood,inverted_forest 6 4 7 92 210 0 15', 'squeak', [
  R('The sky leaves.', 'DayPhase(Dusk)', [emit('flock_lift', 14), push('Me', 'Up', 60), fx('leaves', 'flap')], cd=1200, b=(1, 1)),
  R('', sig('flock_lift'), [push('Me', 'Up', 55), goal('Wander', 400, 'Me')], cd=600),
  R('Seeds, in passing.', every(2400), [setb('RandomNear(r: 3, sel: (kinds: 1, id: "tall_grass"))', 'lanternfig_sapling'), fx('leaves', 'flap')], near(bl('sapling'), 8, 1, 'Lt'), ch=600, b=(1, 1)),
  R('Fed, it hangs on your arm and goes to sleep.', ate(), [goal('Follow', 2400), ot('Senses', 'Max', 85, 1200), fx('hearts', 'squeak')], cd=400)],
  'take_wing scatter', 'Schooler')

C('kingflit', 'Kingflit', 'Kingflits', "Weighs less than its own name. Crosses the world anyway, by a road only its grandchildren will finish.",
  "\"They stopped here for one night. The tree was orange, and then it breathed.\"\nHabit: all settle, all lift. Wants: honeywort. Friend: plant flowers; stand still. Counter: it is a butterfly.",
  'insect', 'Alive: 3, Mass: 0, Size: 4, Speed: 40, Flying: 25, Levity: 35, Edible: 8, Toxic: 12, Breeds: 10, Growth: 90, Aging: 60, Fearful: 45, Social: 95, Curious: 50, Senses: 40, Charm: 70',
  2, 0, '2E2826 D9853C Veins 55 D9853C', 'plan: Bug, leg_pct: 40, neck_pct: 0, tail_pct: 40, head_pct: 70, girth_pct: 95, horns: 0, ears: 0, wings: false, carry: "broad_wings"', 'king_dust 1-1 80', 'home_valley,blossom_terraces,sky_meadow,flatcrown_veldt,amber_grove 7 4 7 92 200 7 15', 'flap', [
  R('A flower visited is a flower that gets on.', every(700), [f'SetLevel(at: {ring(3, bl(need=[("Growth", "Ge", 1), ("Alive", "Ge", 1)]), 2)}, delta: 1)', fx('petals', 'flap')], near(bl('flower'), 3), b=(2, 1)),
  R('Stand still, in flowers, and one lands. You will feel lighter about most things.', touched(), [ot('Charm', 'Add', 15, 1200), feel(6, 'Joy', 2), fx('petals', 'flap')], cd=600),
  R('Up!', 'Hurt', [emit('flock_lift', 10), push('Me', 'Up', 50)], cd=60),
  R('', sig('flock_lift'), [push('Me', 'Up', 45), goal('Wander', 200, 'Me'), fx('petals', 'flap')], cd=200)],
  'dazzle take_wing', 'Schooler')

C('tearwing', 'Tearwing', 'Tearwings', "Windows with a butterfly holding them together. It drinks tears, very politely, and afterwards one finds there were fewer.",
  "\"I was having a bad day, and something landed on my face and had some of it.\"\nHabit: comes to the hurt and the sad. Wants: salt. Friend: be upset. Counter: cheer up.",
  'insect spirit', 'Alive: 3, Mass: 0, Size: 4, Speed: 35, Flying: 22, Levity: 40, Edible: 5, Healing: 10, Aging: 55, Fearful: 25, Curious: 95, Senses: 85, Stealth: 85, Charm: 60, Glow: 6',
  2, 0, 'BFD4D2 7A5A6A Veins 30 DDEAE8', 'plan: Bug, leg_pct: 45, neck_pct: 0, tail_pct: 60, head_pct: 65, girth_pct: 85, horns: 2, ears: 0, wings: false, carry: "broad_wings"', 'king_dust 1-1 40', 'mistwood,fig_jungle,lantern_marsh,bone_orchard,rime_spires 5 1 3 92 200 3 15', 'shiver', [
  R('Somebody is hurt.', sees(PL), [goal('Follow', 300)], hp('Lt', 70, 'Other'), cd=200),
  R('It takes the edge off.', touched(), [heal('Other', 6), fx('tears', 'shiver')], hp('Lt', 80, 'Other'), cd=300),
  R('Weepers let it near. Nobody else gets near a weeper.', sees(cr(id='weeper')), [goal('Follow', 400), ot('Aggressive', 'Set', 0, 400), fx('tears', 'shiver')], cd=400),
  R('Salt will do.', sees(it(id='salt_pinch')), [goal('Take', 200)], cd=300)],
  'dazzle vanish', 'Skittish')

C('clownbill', 'Clownbill', 'Clownbills', "Dressed for dinner, face like a lantern, flies like something thrown. Lands the same way. Gets up as if it had meant that.",
  "\"It walked into my tent with nine fish in its mouth and tried to say something.\"\nHabit: crash-lands. Wants: another fish; it can hold one more. Friend: fish. Counter: laughter, which it takes as applause.",
  'bird prey', 'Alive: 10, Mass: 4, Size: 7, Speed: 45, Jump: 40, Flying: 30, Swimming: 90, Buoyant: 80, Bouncy: 60, Edible: 34, Hunger: 25, Breeds: 24, Growth: 60, Aging: 25, Fearful: 35, Social: 85, Curious: 75, Tameable: 35, Smart: 25, Senses: 55, Charm: 80, Loud: 25',
  10, 1, '2E2D33 E07A3C Flat 10 26262C', 'plan: Bird, leg_pct: 70, neck_pct: 30, tail_pct: 40, head_pct: 135, girth_pct: 135, ears: 0, wings: true, carry: "puffin_bill"', 'feather 1-2 100, raw_fish 1-2 60', 'shore,highcrag,rime_spires,stranded_reef 6 3 6 92 200 0 15', 'squeak', [
  R('Landing.', every(900), [push('Me', 'Up', 45), fx('dust', 'squeak')], ch=4000),
  R('Little fish. One more. And one more.', sees(cr('fish', need=[('Size', 'Le', 6)])), [goal('Attack', 120), fx('splash', 'splash')], cd=900),
  R('Fed, it is so pleased that it drops the others.', ate(), [drop('raw_fish', 2), fx('hearts', 'squeak')], cd=6000, b=(2, 1)),
  R('People feel better about their own landings.', every(1200), [feel(8, 'Joy', 3)], near('(kinds: 4)', 8))],
  'take_wing scatter', 'Schooler')

C('cacheral', 'Cacheral', 'Cacherals', "Buries nine hundred nuts and remembers six hundred, and that is where forests come from.",
  "\"It ran up me. I was, briefly, a tree.\"\nHabit: hides things, thoroughly. Wants: what you have. Friend: nuts; stand like a trunk. Counter: it swears at you from a branch.",
  'prey', 'Alive: 7, Mass: 2, Size: 5, Speed: 80, Jump: 100, Bouncy: 90, Edible: 32, Hunger: 28, Breeds: 30, Growth: 75, Aging: 32, Fearful: 65, Curious: 80, Tameable: 40, Smart: 35, Senses: 75, Stealth: 30, Charm: 55, Loud: 20',
  7, 1, 'A85E38 EFE2CC Fur 20 96502E', Q(leg_pct=60, neck_pct=60, tail_pct=30, head_pct=110, girth_pct=85, ears=2, carry='"curled_brush"'), 'raw_meat 1-1 50, mastnut 1-2 80', 'paleleaf_wood,pinehold,amber_grove,whorl_wood 7 1 3 92 190 0 15', 'squeak', [
  R('Anything edible lying about is a winter.', sees(it('food')), [goal('Take', 200), fx('leaves', 'squeak')], cd=300),
  R('One it forgot.', every(2400), [setb('RandomNear(r: 2, sel: (kinds: 1, id: "tall_grass"))', 'paleleaf_sapling'), fx('dust', 'dig_soil')], [near(bl('trunk'), 6), near(bl('sapling'), 8, 1, 'Lt')], ch=1000, b=(1, 1)),
  R('It is telling the whole wood about you.', sees(cr('predator')), [emit('deer_bolt', 12), push('Me', 'Up', 85), fx('leaves', 'squeak')], cd=300),
  R('Fed, it puts a nut in your pocket for later.', ate(), [drop('mastnut', 2), goal('Follow', 600), fx('hearts', 'squeak')], cd=4800, b=(2, 1))],
  'bound_away bolt', 'Skittish')

# ---------------------------------------------------------------- seals
C('ringseal', 'Ringseal', 'Ringseals', "All eyes. It comes up beside the boat, breathes out, looks at you as if you might be the answer, and goes down to think.",
  "\"It followed the skiff for an hour, and when I stopped singing it left.\"\nHabit: listens. Wants: a tune. Friend: any instrument; fish. Counter: silence.",
  'grazer prey pet', 'Alive: 35, Mass: 45, Size: 22, Speed: 12, Swimming: 100, Buoyant: 60, Armor: 12, Edible: 40, Hunger: 25, Breeds: 12, Growth: 45, Aging: 16, Fearful: 40, Social: 60, Curious: 95, Tameable: 40, Smart: 50, Senses: 65, Charm: 80',
  36, 3, '8E959C DADDDC Dots 35 7C848C', Q(leg_pct=15, neck_pct=60, tail_pct=0, head_pct=115, girth_pct=125, ears=0, carry='"flippers"'), 'blubber 1-2 100, hide 1-1 100', 'shore,snowfell,lichen_barrens,rime_spires,open_sea 5 2 4 84 102 0 15', 'voice_mid', [
  R('In the water it is another animal.', every(80), [me('Speed', 'Set', 70, 100)], near(bl(id='water'), 1)),
  R('Music!', sig('chime'), [goal('Seek', 600), fx('hearts', 'voice_mid')], cd=200),
  R('Music, of a sort.', sig('bell_rung'), [goal('Seek', 400), fx('hearts', 'voice_mid')], cd=200),
  R('Fed, it sings the next bit, and the water is kinder to you.', ate(), [ot('Swimming', 'Max', 80, 2400), fx('hearts', 'voice_mid')], cd=400),
  R('', 'Hurt', [emit('school_scatter', 8), flee(200), fx('splash', 'voice_mid')], cd=80)],
  'dart shove', 'Skittish')

C('beachmaster', 'Beachmaster', 'Beachmasters', "Two tonnes, two tusks, one beach. He has not eaten in a month, in case somebody else sits on it.",
  "\"I asked if this spot was taken. He was the spot.\"\nHabit: bellows at the tide. Wants: the beach. Counter: he cannot turn quickly, or, if we are honest, at all. Friend: agree with him.",
  'grazer', 'Alive: 95, Mass: 100, Size: 45, Speed: 25, Swimming: 100, Armor: 35, Strength: 95, Sharp: 25, Edible: 20, Hunger: 15, Breeds: 2, Growth: 20, Aging: 10, Aggressive: 0, Fearful: 0, Social: 10, Curious: 10, Smart: 20, Senses: 35, Dread: 20, Loud: 70',
  120, 20, '9A7A68 5E463C Cracks 40 8A6A5A', Q(leg_pct=15, neck_pct=45, tail_pct=0, head_pct=115, girth_pct=200, ears=0, horns=2, carry='"flippers"'), 'blubber 3-5 100, tusk 1-2 100, hide 2-3 100', 'shore,stranded_reef,snowfell 2 1 1 88 102 0 15', 'voice_low', [
  R('MY BEACH.', sees(PL), [me('Aggressive', 'Set', 60, 200), fx('anger', 'growl'), emit('chum', 6)], near(PL, 4), cd=400),
  R('He has told the tide before.', every(1200), [fx('ripple', 'voice_low')], ch=5000),
  R('Give him the fish and it was your beach all along, you may stay.', ate(), [me('Aggressive', 'Set', 0, 12000), ot('Armor', 'Add', 15, 2400), fx('hearts', 'voice_low')]),
  R('Turning round.', 'Hurt', [me('Speed', 'Set', 5, 60), push('Other', 'Away', 70), fx('dust', 'growl')], cd=100)],
  'ground_slam gore bellow', 'Territorial')

# ---------------------------------------------------------------- dogs and cats, with opinions
C('yardhound', 'Yardhound', 'Yardhounds', "It has decided you are the best person it has met today. It met you yesterday as well, and that was the best person then.",
  "\"It waited at the gate for two days, and then I came home, and it had only been a minute.\"\nHabit: greets. Wants: you. Friend: you already are. Counter: there is no counter to this.",
  'pet', 'Alive: 40, Mass: 25, Size: 17, Speed: 78, Jump: 45, Swimming: 40, Armor: 5, Strength: 40, Sharp: 15, Edible: 10, Hunger: 25, Breeds: 8, Growth: 55, Aging: 12, Aggressive: 0, Fearful: 15, Social: 60, Curious: 95, Tameable: 85, Smart: 45, Senses: 90, Charm: 75, Loud: 50',
  42, 9, 'B98E5C F0E6D4 Fur 20 A87C4A', Q(leg_pct=90, neck_pct=70, tail_pct=140, head_pct=110, girth_pct=90, ears=3, carry='"dog"'), 'chewed_stick 1-1 100', 'home_valley,chalk_downs,heather_moor 5 1 2 92 170 0 15', 'growl', [
  R('You! It is you!', sees(PL), [goal('Follow', 160), fx('hearts', 'growl')], '!' + near(PL, 2), cd=1200),
  R('Good dog. Who is a good dog.', touched(), [heal('Other', 2), push('Me', 'Up', 25), fx('hearts', 'growl')], cd=40),
  R('A stick is a promise.', sees(it(id='stick')), [goal('Take', 200), fx('hearts', 'growl')], cd=200),
  R('Something is out there, and now everybody is awake.', sees(cr('dark', need=[('Dread', 'Ge', 20)])), [fx('anger', 'growl'), emit('ward_honk', 12), me('Dread', 'Set', 40, 200)], cd=400),
  R('Somebody is sad. It puts its chin on them.', every(300), [feel(6, 'Joy', 3), fx('hearts', 'growl')], near('(kinds: 4)', 4), cd=900),
  R('Fed, it gives you the stick. The stick!', ate(), [drop('chewed_stick'), fx('hearts', 'growl')], cd=6000, b=(1, 1))],
  'lunge throat_lunge bolt', 'Avenger')

C('ratter', 'Ratter', 'Ratters', "Nine pounds of somebody else's quarrel. It went down a hole in the spring, and came out in the autumn, and it had won.",
  "\"It is asleep. If you say 'gnawling' it will not be asleep.\"\nHabit: digs. Wants: whatever is under there. Friend: bacon, and a job. Counter: say no, firmly; it will consider it.",
  'pet predator', 'Alive: 26, Mass: 10, Size: 9, Speed: 80, Jump: 50, Burrow: 14, Strength: 35, Sharp: 25, Edible: 10, Hunger: 25, Breeds: 8, Growth: 60, Aging: 14, Aggressive: 25, Fearful: 0, Curious: 80, Tameable: 60, Smart: 40, Senses: 95, Charm: 50, Loud: 60',
  28, 9, 'EDE6D8 7A5236 Dots 60 E4DBC8', Q(leg_pct=60, neck_pct=60, tail_pct=60, head_pct=120, girth_pct=90, ears=2, mane=True, carry='"dog"'), 'chewed_stick 1-1 60', 'home_valley,chalk_downs,bone_orchard,paleleaf_wood 2 1 1 92 170 0 15', 'squeak', [
  R('RAT.', sees(cr(id='gnawling')), [goal('Attack', 300), me('Speed', 'Set', 100, 300), fx('anger', 'growl')], cd=60),
  R('Something small, under there, probably.', every(500), [fx('dust', 'dig_soil'), push('Me', 'Up', 20)], ch=4000),
  R('It is not afraid of the dark. The dark has been spoken to.', sees(cr('dark')), [fx('anger', 'growl'), push('Other', 'Away', 30), ot('Speed', 'Sub', 15, 100)], near(cr('dark'), 5), cd=200),
  R('Fed, it is loyal, loudly.', ate(), [me('Tameable', 'Add', 5, 0), goal('Follow', 1200), fx('hearts', 'squeak')], cd=100)],
  'throat_lunge hamstring frenzy', 'Berserker')

C('sledhound', 'Sledhound', 'Sledhounds', "Built for a hundred miles before lunch and appalled by lunch. It sings, all of them sing, and none of them has been asked.",
  "\"The snow slowed me down until I was going the same way as the dogs.\"\nHabit: sings at moonrise. Wants: to go. Friend: fish, and to go. Counter: heat; it lies in the stream and judges you.",
  'pet', 'Alive: 45, Mass: 35, Size: 21, Speed: 90, Jump: 45, Armor: 12, Strength: 50, Sharp: 15, Edible: 10, Hunger: 35, Breeds: 8, Growth: 50, Aging: 14, Fearful: 15, Social: 90, Curious: 70, Tameable: 50, Smart: 50, Senses: 85, Charm: 60, Loud: 70',
  48, 11, '6E747C EFEEEA Fur 20 5C626A', Q(leg_pct=90, neck_pct=80, tail_pct=150, head_pct=108, girth_pct=105, ears=2, mane=True, carry='"dog"'), 'wool_tuft 1-2 100, chewed_stick 1-1 40', 'snowfell,lichen_barrens,pinehold,rime_spires 4 2 5 92 200 0 15', 'howl', [
  R('Snow! Faster, and whoever is with it, faster too.', sees(PL), [me('Speed', 'Set', 100, 220), ot('Speed', 'Add', 15, 200)], near(bl(id='snow'), 2), cd=200),
  R('Run with them. Go on.', touched(), [ot('Speed', 'Add', 25, 600), fx('hearts', 'howl')], cd=600),
  R('Moonrise: the usual programme.', 'DayPhase(Dusk)', [fx('ripple', 'howl'), feel(8, 'Awe', 2)]),
  R('Caught in the snow, are you. It lies on you.', sees(PL), [goal('Follow', 300), heal('Other', 4), fx('hearts', 'howl')], hp('Lt', 40, 'Other'), cd=400)],
  'lunge call_pack bolt', 'PackCaller')

C('barncat', 'Barncat', 'Barncats', "Works here. Does not live here, is not yours, and will take the milk as wages.",
  "\"It walked in, looked at the house, and hired itself.\"\nHabit: arrives with a vole. Wants: to be on the other side of that door. Friend: do not look at it. Counter: look at it.",
  'pet predator', 'Alive: 20, Mass: 7, Size: 6, Speed: 80, Jump: 95, Bouncy: 90, Strength: 20, Sharp: 30, Edible: 10, Hunger: 25, Breeds: 10, Growth: 65, Aging: 14, Aggressive: 5, Fearful: 45, Curious: 60, Tameable: 25, Smart: 60, Senses: 90, Stealth: 80, Charm: 50',
  20, 6, '6A6660 3E3A38 Strata 45 5E5A54', Q(leg_pct=80, neck_pct=55, tail_pct=220, head_pct=115, girth_pct=75, ears=3, carry='"cat"'), 'fiber 1-1 100', 'home_valley,chalk_downs,flatcrown_veldt 4 1 1 92 170 0 15', 'squeak', [
  R('You approached. That was the mistake.', sees(PL), [goal('Flee', 60)], [near(PL, 3), '!' + hold(it('food'))], cd=200),
  R('You stopped approaching. Interesting.', sees(PL), [goal('Follow', 200)], '!' + near(PL, 6), ch=2500, cd=600),
  R('Dawn delivery.', 'DayPhase(Dawn)', [drop('raw_meat'), fx('dust', 'squeak')], near('(kinds: 12)', 8), ch=5000, b=(1, 1)),
  R('Do not touch the cat.', touched(), [hurt('Other', 1, 'Pierce'), flee(80), fx('anger', 'squeak')], ch=5000, cd=100),
  R('Fed. Noted.', ate(), [me('Tameable', 'Add', 6, 0), fx('hearts', 'hum')], cd=400),
  R('It lands on its feet, and on yours.', 'Hurt', [hurt('Other', 2, 'Pierce'), flee(160), push('Me', 'Up', 60)], cd=80)],
  'pounce bound_away', 'Skittish')

C('hearthcat', 'Hearthcat', 'Hearthcats', "Fourteen pounds, purring, exactly where you were about to sit. The house was cold before it and there is no evidence that it helps.",
  "\"I could not get up. The cat was on me. I missed the war.\"\nHabit: finds the warm place. Wants: it to be you. Friend: sit down. Counter: stand up. You will not.",
  'pet', 'Alive: 22, Mass: 14, Size: 8, Speed: 45, Jump: 80, Bouncy: 90, Strength: 15, Sharp: 20, Edible: 10, Hunger: 20, Breeds: 6, Growth: 55, Aging: 10, Fearful: 20, Curious: 70, Tameable: 70, Smart: 45, Senses: 60, Charm: 95, Healing: 10',
  22, 4, 'D9A066 F2E4CC Strata 35 CC9054', Q(leg_pct=55, neck_pct=55, tail_pct=190, head_pct=130, girth_pct=130, ears=2, carry='"cat"'), 'fiber 1-2 100', 'home_valley,blossom_terraces,amber_grove 4 1 1 92 170 0 15', 'hum', [
  R('Warm place found.', every(200), [goal('Sleep', 190, 'Me'), feel(8, 'Content', 3), fx('hearts', 'hum')], near(bl(need=[('Glow', 'Ge', 60)]), 4), cd=600),
  R('On you, then.', touched(), [heal('Other', 5), ot('Speed', 'Sub', 40, 60), fx('hearts', 'hum')], cd=200),
  R('It gives you what it was sitting on.', ate(), [drop('cat_gift'), fx('hearts', 'hum')], cd=12000, b=(1, 1)),
  R('Rain. It looks at you as though you had done it.', 'Weather(Rain)', [goal('Follow', 600), fx('tears', 'squeak')])],
  'rake bound_away', 'Skittish')

write('creatures/beasts.ron', "// Animals: cats, bears, foxes, otters, monkeys, horses, reptiles, owls, bats, butterflies, turtles, seals, and the dogs and cats of the valley.\n// Conventions as in base.ron and foodweb.md: prey Edible >= 30, hunters <= 15. Items: items/beast_gifts.ron. Moves: moves/d_wonders.ron. Notes: docs/build/bestiary.md\n", CS[36:])

items = [
 I('sun_tuft', 'Sun tuft', "A pinch of mane. Tuck it in your collar and walk as if you had slept twenty hours.", 'hide treasure', 'Mass: 1, Dread: 20, Charm: 30, Value: 32', 'BC9252 7A4E2C Fur 40', 'tuft', [R('', U, [own('Dread', 'Max', 55, 900), own('Strength', 'Add', 15, 900), fx('ripple', 'howl')], cd=2400)], stack=1),
 I('dapple_pelt', 'Dapple pelt', "Light through leaves, with a cat taken out of it. Sew it into something and stand under a tree.", 'hide treasure', 'Hard: 14, Mass: 12, Armor: 20, Stealth: 40, Flammable: 25, Value: 40', 'C8A468 4A3626 Dots 60', 'hide', role='Material', extra=', workable: true'),
 I('striped_pelt', 'Striped pelt', "Whichever way you hold it, some of it is somewhere else.", 'hide treasure', 'Hard: 16, Mass: 14, Armor: 24, Stealth: 25, Dread: 10, Flammable: 25, Value: 42', 'C98A4C 2E2622 Strata 65', 'hide', role='Material', extra=', workable: true'),
 I('bear_grease', 'Bear grease', "Keeps out water, cold and conversation. Lasts a couple of minutes, or on a cloak, for ever.", 'reagent fuel', 'Mass: 3, Flammable: 60, Fuel: 50, Value: 10', 'D9CBA4 A8946A Flat 25', 'jar', [R('', U, [own('Cold', 'Set', 0, 2400), own('Swimming', 'Add', 20, 2400), fx('heal', 'splash'), 'Consume'], cd=20)]),
 I('fox_charm', 'Fox charm', "A twist of red hair and a bent pin. Somebody hits you, and you were never there. It works about as often as the fox says it does.", 'treasure hide', 'Mass: 1, Stealth: 30, Charm: 20, Value: 38', 'C0703C EFE6D6 Fur 35', 'locket', [R('', U, [own('Stealth', 'Set', 95, 200), 'Teleport(who: Owner, r: 5)', fx('dust', 'squeak')], cd=1200)], stack=1),
 I('favourite_stone', 'Favourite stone', "Flat, warm, the right weight. It was given. That is a serious matter among otters.", 'stone treasure', 'Hard: 50, Mass: 8, Charm: 50, Value: 24', '7E8A8C BFC9C4 Speckle 35', 'pebble', [R('', U, [hurt('Target', 5, 'Blunt'), mod('Target', 'Speed', 'Sub', 30, 60), fx('chips', 'hit')], aim('(kinds: 2)'), cd=100)], stack=1, extra=', reach_dm: 60'),
 I('bath_salts', 'Bath salts', "Borrowed from the pool with the good view. Everything stops aching, in order of seniority.", 'reagent', 'Mass: 2, Healing: 40, Value: 14', 'EDE6E0 C97A6E Speckle 30', 'pouch', [R('', U, [heal('Owner', 14), own('Cold', 'Set', 0, 1200), fx('steam', 'splash'), 'Consume'], cd=40)], cd=40),
 I('mane_braid', 'Mane braid', "Three strands, one of them wind. Show it to anything with a saddle and it goes as if it were being told a story about it.", 'fiber treasure', 'Mass: 1, Flammable: 50, Charm: 20, Value: 26', '3E3028 C4A070 Weave 45', 'cord', [R('', U, [mod('Target', 'Speed', 'Add', 25, 1200), mod('Target', 'Jump', 'Add', 20, 1200), fx('dust', 'voice_mid')], aim(cr('mount')), cd=1200)], stack=1, extra=', reach_dm: 50'),
 I('basker_scale', 'Basker scale', "Still warm at midnight. Lighter than it has any right to be, and it does not care for blades.", 'hide treasure', 'Hard: 48, Sharp: 12, Mass: 12, Armor: 32, Value: 16', '7F8C5E C9A05C Scales 50', 'shell', role='Material', stack=99, extra=', workable: true'),
 I('logjaw_hide', 'Logjaw hide', "Knobbled and patient. Made into a coat it floats, waits, and is mistaken for furniture.", 'hide treasure', 'Hard: 54, Sharp: 6, Mass: 40, Armor: 46, Buoyant: 30, Value: 36', '6A6E4E 4A4636 Bark 55', 'hide', role='Material', stack=99, extra=', workable: true'),
 I('silent_feather', 'Silent feather', "Wave it. There. That was the sound.", 'feather treasure', 'Mass: 1, Flammable: 50, Stealth: 40, Levity: 10, Value: 22', 'EFE8DA C9A46A Speckle 30', 'feather', [R('', U, [own('Stealth', 'Max', 75, 600), own('Loud', 'Set', 0, 600), fx('dust', 'flap'), 'Consume'], cd=20)]),
 I('king_dust', 'King dust', "Orange, and still headed south. Blow it over a flower bed and the flowers pack.", 'dye reagent', 'Mass: 0, Charm: 30, Value: 9', 'D9853C 2E2826 Speckle 45', 'dust', [R('', U, [f'SetLevel(at: {ring(4, bl(need=[("Growth", "Ge", 1), ("Alive", "Ge", 1)]), 6)}, delta: 2)', fx('petals', 'flap'), 'Consume'], cd=40, b=(18, 6))], cd=40),
 I('moon_shell', 'Moon shell', "Hold it to your ear on a dark beach and you can hear which way home is. It is always the same way.", 'treasure', 'Hard: 40, Mass: 8, Armor: 30, Glow: 25, Charm: 30, Value: 40', '9FB8AC E6EAD0 Rings 40', 'shell', [R('', U, [own('Swimming', 'Max', 85, 1800), own('Glow', 'Set', 40, 1800), fx('ripple', 'splash')], cd=3600)], stack=1),
 I('chewed_stick', 'Chewed stick', "The best stick there is. Point it at anything on four legs that likes you and see what happens to its day.", 'wood treasure', 'Mass: 2, Flammable: 60, Fuel: 15, Charm: 60, Value: 5', '8A6A48 5E4630 Bark 45', 'stick', [R('', U, [goal('Follow', 1200, 'Owner', 'Target'), mod('Target', 'Speed', 'Add', 15, 600), fx('hearts', 'growl')], aim(cr('pet')), cd=200)], stack=1, extra=', reach_dm: 60'),
 I('cat_gift', "Cat's gift", "You are not to ask. It is flat, it is warm, and you are to be pleased. Being pleased turns out to be good for you.", 'treasure', 'Mass: 1, Charm: 25, Value: 12', 'D9A066 8A7A6A Fur 35', 'lump', [R('', U, [heal('Owner', 10), own('Jump', 'Add', 20, 1200), fx('hearts', 'hum'), 'Consume'], cd=20)]),
]
write('items/beast_gifts.ron', '// What the animals of creatures/beasts.ron leave, lend or give. Used: Owner = you, Target = what you aim at.\n', items)

mv = '''// New moves, then the lists of who has which. Mostly for making a point: half of these do no damage.
Move(key: "lamp_flare", name: "All lamps", kind: Roar, when: Both, tell: 12, r: 6.0, far: 7.0, dmg: 0, push: 20, status: Daze, rest: 20, cd: 360, color: 0xF2C878, fx: "glow_motes", sound: "hum"),
Move(key: "river_rush", name: "In spate", kind: Trail, tell: 13, len: 11.0, r: 2.0, near: 2.0, far: 12.0, dmg: 80, push: 70, status: Slow, rest: 28, cd: 280, color: 0x7FB4C4, fx: "splash", sound: "splash"),
Move(key: "steam_puff", name: "Boil over", kind: Roar, when: Both, hurt: Fire, tell: 8, r: 2.4, far: 2.5, dmg: 60, push: 50, rest: 14, cd: 200, fx: "steam", sound: "squeak"),
Move(key: "clock_chime", name: "Strike the hour", kind: Shockwave, when: Both, tell: 12, len: 6.0, far: 7.0, dmg: 20, push: 40, status: Slow, rest: 20, cd: 360, color: 0xE6C46A, fx: "ripple", sound: "bell"),
Move(key: "page_storm", name: "Paper storm", kind: Roar, when: Both, tell: 7, r: 4.0, far: 5.0, dmg: 0, push: 30, status: Daze, rest: 8, cd: 260, color: 0xEFE8D8, fx: "petals", sound: "page"),
Move(key: "crust_roll", name: "Roll", kind: Charge, when: Both, tell: 9, len: 7.0, speed: 1.2, near: 0.5, far: 8.0, dmg: 60, push: 60, rest: 22, cd: 180, fx: "dust"),
Move(key: "umbrella_twirl", name: "Twirl", kind: Spin, when: Both, tell: 9, act: 24, r: 1.8, far: 2.4, dmg: 30, push: 90, rest: 18, cd: 220, color: 0x8C4E5A, fx: "splash"),
Move(key: "seed_burst", name: "Make a wish", kind: Roar, when: Both, tell: 5, r: 3.5, far: 4.0, dmg: 0, push: 30, status: Lift, rest: 6, cd: 300, color: 0xF2EEE2, fx: "petals", sound: "wind"),
Move(key: "yawn", name: "Yawn", kind: Roar, when: Both, tell: 16, r: 7.0, far: 8.0, dmg: 0, push: 0, status: Slow, rest: 20, cd: 360, color: 0xCBD3E6, fx: "stars", sound: "voice_low"),
'''
open(f'{ROOT}/moves/d_wonders.ron', 'w').write('#![enable(unwrap_variant_newtypes)]\n[\n' + mv + '// ---- creatures/fantastic.ron\n' + ''.join(FANT) + '// ---- creatures/beasts.ron\n' + ''.join(MS[36:]) + ']\n')

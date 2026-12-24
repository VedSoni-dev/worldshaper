//! A believable world for screenshots and tests (`examples/shots.rs`, `tests/`). Not used by the game.
use std::sync::Arc;
use ws_types::glam::Vec3;
use ws_types::*;

fn hash(x: u32, y: u32) -> f32 { let mut h = x.wrapping_mul(0x9E37_79B9) ^ y.wrapping_mul(0x85EB_CA6B); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; (h & 0xFFFF) as f32 / 65535.0 }
fn item(k: &str, n: u16) -> ItemStack { ItemStack::new(Thing::item(Sym::new(k)), n) }
fn block(k: &str, n: u16) -> ItemStack { ItemStack::new(Thing::block(Sym::new(k)), n) }
fn cause(kind: CauseKind, actor: &str, line: &str, at: (i32, i32, i32), counts: &[(&str, u32)], from: &[u32]) -> Cause {
    Cause { kind, actor: actor.into(), actor_id: if actor == "you" { EntityId::PLAYER } else { EntityId::NONE }, line: line.into(), at: BlockPos::new(at.0, at.1, at.2), from: from.iter().map(|x| EntryId(*x)).collect(), counts: counts.iter().map(|(a, b)| (a.to_string(), *b)).collect(), thing: None }
}
/// Day 41 of a small valley: a full pack, five laws in every status, seventeen history entries, three pressures, a conversation.
pub fn world(reg: &Registry) -> (HudView, Snapshot) {
    let mut slots = vec![ItemStack::default(); SLOTS];
    let hot = [item("pick", 1), item("axe", 1), item("blade", 1), block("torch", 12), block("plank", 48), item("bread", 5), item("water_bucket", 1), ItemStack::default(), item("lumen_dust", 9)];
    for (i, s) in hot.into_iter().enumerate() { slots[i] = s; } slots[0].wear = 120; slots[2].wear = 330;
    let bag = [block("paleleaf_log", 23), block("stone", 64), block("stone", 17), item("stick", 14), item("cord", 6), item("fiber", 31), item("knapped_chert", 4), block("sand", 40), block("clearpane", 8), item("russet", 5), item("hide", 3), item("fang", 2), item("feather", 11), item("duskberry", 19), item("raw_meat", 2), block("clay", 12), item("resin", 7), item("wool_tuft", 9), block("lantern", 2), item("salt_pinch", 3)];
    for (i, s) in bag.into_iter().enumerate() { slots[HOTBAR + i + (i / 7)] = s; }
    slots[ARMOR_AT + 1] = item("vest", 1); slots[ARMOR_AT + 3] = item("boots", 1);
    let day = WorldSettings::default().ticks_per_day();
    let mk_law = |id: u32, key: &str, name: &str, text: &str, c: Cause, status: LawStatus, born: u64, entry: u32| Law { id: LawId(id), key: Sym::new(key), name: name.into(), text: text.into(), cause: c, status, born, entry: EntryId(entry), strength: 80, ..Default::default() };
    let mut laws = vec![
        mk_law(1, "water_climbs", "Water climbs at night", "After sunset, still water creeps one block uphill and falls back at dawn.", cause(CauseKind::Origin, "the world", "This world was born with a strange truth.", (0, 0, 0), &[], &[]), LawStatus::Locked, 0, 1),
        mk_law(2, "slow_paleleaf", "Paleleaf grows slowly", "Paleleaf saplings take twice as long to become trees.", cause(CauseKind::Deed, "you", "You felled 34 paleleaf trees by the river and planted none.", (96, 98, -22), &[("trees felled", 34), ("planted", 0)], &[]), LawStatus::Reverted, day * 9, 5),
        mk_law(3, "moon_god", "The moon is a god", "Villagers leave bread at the standing stone on bright nights, and will not work under a full moon.", cause(CauseKind::Belief, "Maren", "Maren told seven others what you said, and they believed it.", (131, 97, -48), &[("believers", 8), ("of", 12)], &[7]), LawStatus::Locked, day * 22, 9),
        mk_law(4, "glass_wolves_fear_fire", "Glass wolves fear fire", "Glass wolves keep twelve blocks from any flame.", cause(CauseKind::Creation, "you", "You made the glass wolf from saltglass and a wolf.", (150, 97, -70), &[("glass wolves", 6)], &[]), LawStatus::Active, day * 31, 12),
        mk_law(5, "wolves_night", "Wolves hunt at night", "Wolves sleep by day, hunt in packs after dusk, and no longer fear torches.", cause(CauseKind::Deed, "you", "You killed 9 wolves in the paleleaf wood in three days.", (182, 99, -31), &[("wolves killed", 9), ("wolves now hunt at night", 14)], &[12]), LawStatus::Active, day * 38, 15),
    ];
    laws[2].dials = vec![DialMod { dial: Dial::MoonSize, v: 130 }]; laws[4].dials = vec![DialMod { dial: Dial::DarkRate, v: 150 }];
    laws[4].mods = vec![PropMod { sel: Sel::key(Sym::new("wolf")), prop: Prop::Nocturnal, op: Math::Add, v: 60 }, PropMod { sel: Sel::key(Sym::new("wolf")), prop: Prop::Fearful, op: Math::Sub, v: 30 }];
    laws[3].scope = LawScope::Sphere { center: BlockPos::new(150, 97, -70), r: 28 }; laws[4].scope = LawScope::Region(RegionId::of(BlockPos::new(182, 99, -31)));
    let e = |id: u32, d: u64, kind: EntryKind, title: &str, text: &str, c: Cause, law: Option<u32>, weight: u8| HistoryEntry { id: EntryId(id), tick: d * day + 3000 + id as u64 * 517, kind, title: title.into(), text: text.into(), cause: c, law: law.map(LawId), believed: None, weight };
    let mut history = vec![
        e(1, 0, EntryKind::Law, "Water climbs at night", "The world began with this truth.", cause(CauseKind::Origin, "the world", "This world was born with a strange truth.", (0, 0, 0), &[], &[]), Some(1), 90),
        e(2, 0, EntryKind::Discovery, "You woke in Wrenfold", "A valley, a bell, twelve people.", cause(CauseKind::Origin, "you", "You arrived.", (120, 97, -40), &[], &[]), None, 40),
        e(3, 2, EntryKind::Deed, "You built a first shelter", "Plank walls by the pond.", cause(CauseKind::Deed, "you", "You placed 212 blocks near the pond.", (112, 97, -52), &[("blocks placed", 212)], &[]), None, 30),
        e(4, 6, EntryKind::Omen, "Stumps weep resin", "Fresh stumps by the river stay wet for days.", cause(CauseKind::Deed, "you", "You felled 20 paleleaf trees by the river.", (96, 98, -22), &[("trees felled", 20)], &[]), None, 35),
        e(5, 9, EntryKind::Law, "Paleleaf grows slowly", "The wood answers what was taken from it.", cause(CauseKind::Deed, "you", "You felled 34 paleleaf trees by the river and planted none.", (96, 98, -22), &[("trees felled", 34), ("planted", 0)], &[4]), Some(2), 70),
        e(6, 14, EntryKind::Revert, "You undid: Paleleaf grows slowly", "Saplings return to their old pace over a day.", cause(CauseKind::Setting, "you", "You reverted this law in the book.", (120, 97, -40), &[], &[5]), Some(2), 50),
        e(7, 18, EntryKind::Rumor, "You told Maren the moon is a god", "She thought about it for a long while.", cause(CauseKind::Words, "you", "You said it to Maren at the loom, twice.", (131, 97, -48), &[("times said", 2)], &[]), None, 45),
        e(8, 20, EntryKind::Faith, "Bread at the standing stone", "Three villagers left bread under the moon.", cause(CauseKind::Belief, "Maren", "Maren told Osk and Tilla, who told the others.", (140, 98, -60), &[("believers", 5), ("of", 12)], &[7]), None, 55),
        e(9, 22, EntryKind::Law, "The moon is a god", "Wrenfold now keeps the bright nights holy.", cause(CauseKind::Belief, "Maren", "Maren told seven others what you said, and they believed it.", (131, 97, -48), &[("believers", 8), ("of", 12)], &[7, 8]), Some(3), 85),
        e(10, 25, EntryKind::Magic, "Osk miscast a warming spell", "The hearth of the long house burns blue.", cause(CauseKind::Magic, "Osk", "Osk cast warm hands where the air was strained.", (128, 97, -44), &[("strain", 62)], &[]), None, 40),
        e(11, 29, EntryKind::Birth, "You made the glass wolf", "Saltglass and a wolf, fused at the bench.", cause(CauseKind::Creation, "you", "You fused saltglass with a wolf.", (150, 97, -70), &[("made", 1)], &[]), None, 60),
        e(12, 31, EntryKind::Law, "Glass wolves fear fire", "They inherited more of the glass than the wolf.", cause(CauseKind::Creation, "you", "You made the glass wolf from saltglass and a wolf.", (150, 97, -70), &[("glass wolves", 6)], &[11]), Some(4), 65),
        e(13, 34, EntryKind::Feud, "Tilla blames the wolves on Osk", "She says his blue fire called them.", cause(CauseKind::Director, "the Storyteller", "Two frightened people needed someone to blame.", (128, 97, -44), &[], &[10]), None, 35),
        e(14, 36, EntryKind::Omen, "Howling before dusk", "The pack gathers earlier each evening.", cause(CauseKind::Deed, "you", "You killed 6 wolves in the paleleaf wood.", (182, 99, -31), &[("wolves killed", 6)], &[]), None, 45),
        e(15, 38, EntryKind::Law, "Wolves hunt at night", "What you hunted by day now hunts you after dark.", cause(CauseKind::Deed, "you", "You killed 9 wolves in the paleleaf wood in three days.", (182, 99, -31), &[("wolves killed", 9), ("wolves now hunt at night", 14)], &[14, 12]), Some(5), 90),
        e(16, 39, EntryKind::Setting, "You changed gravity 1.00\u{00D7} to 0.85\u{00D7}", "Everything falls a little slower.", cause(CauseKind::Setting, "you", "You changed a world option.", (120, 97, -40), &[], &[]), None, 30),
        e(17, 40, EntryKind::Deed, "The crops went unwatered", "Hullgrain by the mill is turning pale.", cause(CauseKind::Neglect, "you", "Nobody has tended the mill field for 6 days.", (104, 97, -66), &[("days untended", 6)], &[]), None, 30),
    ];
    history[8].believed = Some("Maren says the moon spoke to her first, long before you came.".into());
    history[14].believed = Some("The village says the wolves follow Osk's blue fire.".into());
    let pressures = vec![
        Pressure { title: "The mill field may go wild".into(), hint: "Pale hullgrain, and weeds between the rows.".into(), pct: 72, kind: CauseKind::Neglect },
        Pressure { title: "Fenhens may come to trust you".into(), hint: "They no longer scatter when you walk past.".into(), pct: 44, kind: CauseKind::Deed },
        Pressure { title: "A second moon is being spoken of".into(), hint: "Children draw two circles in the dust.".into(), pct: 18, kind: CauseKind::Belief },
    ];
    let talk = TalkView { who: EntityId(40), name: "Maren".into(), job: "Weaver".into(), mood: "Curious".into(), affinity: 34, trust: 62,
        lines: vec![(false, "You were out past the stones again. The wolves are louder this week.".into()), (true, "The moon is a god. It watches the valley.".into()), (false, "My mother said something like that, once. If it watches, what does it want from us?".into()), (true, "Bread, on bright nights.".into()), (false, "Then I will bake tonight. Osk will laugh at me, but Tilla will listen.".into())],
        chips: vec!["How is the village?".into(), "What do you need?".into(), "Tell me about the wolves".into(), "Goodbye".into()], beliefs: vec![("the moon is a god".into(), 32)], wares: vec![(Thing::item(Sym::new("cloth")), 2), (Thing::item(Sym::new("cord")), 1)], thinking: false, readout: String::new(), belief: None };
    let recipes: Vec<Sym> = reg.recipes.iter().map(|r| r.key).take(60).collect();
    let spells: Vec<SpellDef> = reg.spells.iter().take(5).cloned().collect();
    let hud = HudView { hp: 14, hp_max: 20, food: 17, food_max: 20, stamina: 80, sway: 34, sway_max: 60, breath: None, slots, selected: 3, target_name: "Paleleaf log".into(), target_note: "burns, alive".into(), mode: GameMode::Survival, spells, spell: 0, strain: 0,
        known_recipes: recipes, stations: vec![StationKind::Hand, StationKind::Bench], crafting: None, crate_open: None, talk: Some(talk), laws, history: Arc::new(history), pressures, settings: Arc::new(WorldSettings::default()), biome: "Home valley".into(), pos: BlockPos::new(120, 97, -40),
        creations: vec![Thing::block(Sym::new("saltglass")), Thing::creature(Sym::new("wolf"))], hint: "E Talk to Maren".into(), wonder: 23,
        gifts: vec![
            GiftView { gift: Gift::Joining, level: 2, pct: 40, can: "Join two blocks or two items into something new.".into(), hint: "Living things will not join for you yet.".into() },
            GiftView { gift: Gift::Imagining, level: 1, pct: 70, can: "Describe a plant or a simple block and it will be.".into(), hint: "See more of the world. Then sleep under the oldest tree.".into() },
            GiftView { gift: Gift::Kinship, level: 1, pct: 20, can: "Animals let you near. One may follow.".into(), hint: "Feed what is hungry.".into() },
            GiftView { gift: Gift::Spellcraft, level: 0, pct: 30, can: String::new(), hint: "Somebody in the valley knows how. Ask the one who talks to rain.".into() },
            GiftView { gift: Gift::Raising, level: 0, pct: 0, can: String::new(), hint: "A village remembers who built for it.".into() },
            GiftView { gift: Gift::Lightness, level: 0, pct: 55, can: String::new(), hint: "Climb until there is no more up.".into() },
            GiftView { gift: Gift::Weathering, level: 0, pct: 0, can: String::new(), hint: "Stand in a storm and do not run.".into() },
            GiftView { gift: Gift::Voice, level: 1, pct: 10, can: "People listen a little longer.".into(), hint: "Be believed, three times.".into() },
            GiftView { gift: Gift::Lawspeaking, level: 0, pct: 0, can: String::new(), hint: "The world writes its own laws. For now.".into() },
        ], ..Default::default() };
    let mut ents = Vec::new();
    for i in 0..12 { let a = i as f32 * 0.9; ents.push(EntView { id: EntityId(40 + i), kind: EntKind::Villager, pos: Vec3::new(128.0 + a.cos() * (8.0 + i as f32 * 2.2), 97.0, -48.0 + a.sin() * (7.0 + i as f32 * 1.7)), ..Default::default() }); }
    for i in 0..26 { ents.push(EntView { id: EntityId(100 + i), kind: EntKind::Creature, pos: Vec3::new(120.0 + (hash(i, 3) - 0.5) * 240.0, 97.0, -40.0 + (hash(i, 9) - 0.5) * 240.0), ..Default::default() }); }
    let snap = Snapshot { tick: day * 40 + 5000, player: PlayerView { pos: Vec3::new(120.5, 97.0, -40.5), eye: 1.6, on_ground: true, target: Some((BlockPos::new(122, 98, -40), Face::NegX)), ..Default::default() }, ents, sky: SkyState { time: 0.19, day: 40, season: 2, weather: WeatherKind::Clear, ..Default::default() }, hud: Arc::new(HudView::default()), ..Default::default() };
    (hud, snap)
}


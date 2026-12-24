//! Help for beginners (docs/PEAK.md section 2): the chronicler at the player's elbow.
//!
//! Everything here is driven by `content/hints/*.ron` (`HintDef`): margin notes fired by hesitation, by what the
//! crosshair is on and by the situation; the gentle first path; rare praise; the ideas of "What can I do?";
//! the goals those ideas plan toward; the lines of the rescues. Code only knows *deeds* (what the player has
//! done at least once) and *conditions* (what is true this second).
//!
//! Out: `RenderEvent::Toast { icon: "guide", title: <hint key>, text: "<text>\x1F<short>\x1F<icon>\x1F<pri>" }` shows a note,
//! `icon: "guide_done"` retires one (ws-ui keeps that per profile), `HudView::ideas` answers `Command::AskHelp`,
//! and rescues go through `Op`s like any other thinker. Deterministic, saved as blob `guide`.
//! Notes for others: docs/build/guide.md.
use crate::world::World;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ws_types::*;

#[path = "../../ws-ui/src/guide_plan.rs"]
pub mod plan;

// ------------------------------------------------------------------ data

/// Something the player has done. Counted (up to 255); hints retire on a count.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Deed { Moved, Looked, Jumped, Dug, Wood, Placed, Made, Tool, Bench, Light, Ate, Talked, Village, Slept, Dawn, Law, Sprinted, Swam, Killed, Created, Cast, Died, Asked, Planted, Gave, Slots, Stone, Met }
pub const DEEDS: usize = 32;

/// Something true right now. A hint's `when` list must hold all together.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum When {
    /** no movement for this many ticks */ Still(u16),
    /** the crosshair is on a block with this tag */ AimTag(Sym), /** on any block in reach */ AimBlock, /** on a bench, hearth, kiln... */ AimStation, AimVillager, AimCreature, /** on nothing in reach */ AimNone,
    /** the hand holds a block */ HoldBlock, /** something with this tag or key */ Hold(Sym), HoldFood, HoldEmpty, /** a block that gives light */ HoldGlow,
    /** the pack holds at least n of this key or tag */ Has(Sym, u16), Lacks(Sym),
    /** food below this percent */ Hungry(u8), /** health below this percent */ Hurt(u8),
    Night, /** the last fifth of the day, dusk, or night */ Late, Day,
    /** light where the player stands is at most this (0..=15) */ Dark(u8),
    /** ticks in water */ InWater(u16), /** ticks pushing against something */ Wall(u16), /** boxed in below the ground around, after several jumps */ Pit,
    /** ticks of holding dig at nothing */ Miss(u16),
    /** ticks since anything new happened */ Idle(u32),
    Did(Deed), Not(Deed),
    /** someone within this many metres */ NearVillager(u8), NearCreature(u8),
    /** at least n laws stand */ Laws(u8), NoLaws, /** a law is forming at this percent or more */ Forming(u8),
    /** the world is at least / less than this many ticks old */ Age(u32), Before(u32),
    Survival, /** walked this many metres without ever sprinting */ Walked(u16),
    /** a station of this kind is in reach */ At(StationKind),
    /** this gift at this level or better (always true in Creative) */ Gift(ws_types::Gift, u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum HintKind { /** a margin note, fired by `when` held for `after` ticks */ #[default] Note, /** a step of the first path: only the first unfinished one, only after `after` ticks with nothing new */ Path, /** one line when `on` first happens */ Praise, /** a line for "What can I do?" */ Idea, /** something worth making; ideas plan toward the first one never held */ Goal, /** words used by the rescues, looked up by key */ Line }

/// One record of content/hints/*.ron.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HintDef {
    pub key: Sym, pub kind: HintKind, pub when: Vec<When>, /** ticks */ pub after: u16,
    /// The line. `{Dig}` and other action names become key caps in the interface; `{target}` and other lower-case names are filled in here.
    pub text: String, /** three words at most, for reduced reading */ pub short: String, /** a thing ("item:axe", "block:torch", "creature:fenhen") or a word the interface can draw */ pub icon: String,
    /// Retired for good once this deed has happened n times.
    pub done: Option<(Deed, u8)>, /** Praise: said when this is reached */ pub on: Option<(Deed, u8)>,
    /// How often it may be said in one world (0 = 2), and the least ticks between two sayings (0 = 1200).
    pub shows: u8, pub gap: u16, /** higher wins; 80 and up also shows in "few notes" mode */ pub pri: u8,
    /// Ideas: at most one per group is offered at a time.
    pub group: Sym, /** Goal: the thing */ pub thing: Option<Thing>,
}

struct Data { defs: Vec<HintDef>, /** Note, Path, Praise: these have a row in `GuideState::per` */ notes: Vec<usize>, ideas: Vec<usize>, goals: Vec<usize>, errors: Vec<String>, s: Syms }
struct Syms { guide: Sym, done: Sym, trunk: Sym, village: Sym, green: Sym, bird: Sym, bell: Sym, smoke: Sym, motes: Sym, dust: Sym, leaves: Sym, air: Sym, pip: Sym }
fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let mut errors = Vec::new();
        let mut defs: Vec<HintDef> = ws_content::load_folder("hints", &mut errors);
        let mut seen: Vec<Sym> = Vec::new();
        defs.retain(|d| { let ok = d.key.is_some() && !seen.contains(&d.key) && !(d.text.is_empty() && d.kind != HintKind::Goal); if ok { seen.push(d.key); } else { errors.push(format!("hints: missing text or duplicate key {:?}", d.key)); } ok });
        let pick = |k: &[HintKind]| defs.iter().enumerate().filter(|(_, d)| k.contains(&d.kind)).map(|(i, _)| i).collect::<Vec<_>>();
        let (notes, ideas, goals) = (pick(&[HintKind::Note, HintKind::Path, HintKind::Praise]), pick(&[HintKind::Idea]), pick(&[HintKind::Goal]));
        let s = Syms { guide: Sym::new("guide"), done: Sym::new("guide_done"), trunk: Sym::new("trunk"), village: Sym::new("village"), green: Sym::new("green"), bird: Sym::new("dawnwren"), bell: Sym::new("bell"), smoke: Sym::new("smoke"), motes: Sym::new("glow_motes"), dust: Sym::new("dust"), leaves: Sym::new("leaves"), air: Sym::new("air"), pip: Sym::new("pip") };
        Data { defs, notes, ideas, goals, errors, s }
    })
}
/// Problems found in content/hints (empty when all is well). For the content test.
pub fn content_errors() -> &'static [String] { &data().errors }
/// Every hint, for tools and tests.
pub fn hints() -> &'static [HintDef] { &data().defs }

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Per { /** ticks the conditions have held */ pub hold: u16, pub shows: u8, /** bit 0: "done" was sent */ pub flags: u8, /** tick of the last saying */ pub last: u64 }

/// Saved and hashed with the world.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GuideState {
    pub counts: [u8; DEEDS],
    /// One row per note, in the order of the content; matched by key after an update.
    pub per: Vec<(Sym, Per)>,
    pub last_note: u64, /** tick of the last new thing the player did */ pub novelty_at: u64,
    // slow counters behind the deeds
    pub walked_cm: u32, pub turned_mrad: u32, pub last_pos: [i32; 3], pub last_yaw: i32, pub last_pitch: i32, pub last_sel: u8, pub jump_was: bool,
    pub sprint: u16, pub water: u16, pub wall: u16, pub miss: u16,
    /// Jumps made without getting anywhere, and where they began.
    pub pit_jumps: u8, pub pit_at: [i32; 3], pub pit_since: u64, pub stairs_day: u32, pub stairs: u8,
    // rescues
    pub rescue_at: u64, pub rescue_stage: u8, pub rescue_day: u32, pub rescues_today: u8,
    /// A villager on the way to the player: who, until when, and whether they bring a present.
    pub helper: Option<(EntityId, u64, bool)>,
    /// A bird asked for last tick, and where it should lead.
    pub bird: Option<(u64, BlockPos)>,
    /// Smoke and a bell at this place until this tick.
    pub beacon: Option<(BlockPos, u64)>,
    // "What can I do?"
    pub ideas: Vec<String>, pub asked: u16,
}
impl GuideState {
    pub fn did(&self, d: Deed) -> bool { self.counts[d as usize] > 0 }
    pub fn count(&self, d: Deed) -> u8 { self.counts[d as usize] }
    fn bump(&mut self, d: Deed, tick: u64) -> bool { let c = &mut self.counts[d as usize]; let first = *c == 0; *c = c.saturating_add(1); if first { self.novelty_at = tick; } first }
    fn once(&mut self, d: Deed, tick: u64) { if self.counts[d as usize] == 0 { self.bump(d, tick); } }
    fn align(&mut self, d: &Data) {
        if self.per.len() == d.notes.len() && self.per.iter().zip(&d.notes).all(|(p, i)| p.0 == d.defs[*i].key) { return; }
        let old = std::mem::take(&mut self.per);
        self.per = d.notes.iter().map(|i| { let k = d.defs[*i].key; (k, old.iter().find(|p| p.0 == k).map(|p| p.1).unwrap_or_default()) }).collect();
    }
}

const EVERY: u64 = 5;
/// Least ticks between two notes of any kind.
const NOTE_GAP: u64 = 140;
/// Nothing new for this long counts as lost (docs/PEAK.md: 60 s).
const LOST: u64 = 1200;
const RESCUE_GAP: u64 = 1500;
const RESCUES_PER_DAY: u8 = 4;

// ------------------------------------------------------------------ the tick

/// Called once per tick by the lead, before the thinking crates.
pub fn step(w: &mut World) {
    let d = data();
    let mut st = std::mem::take(&mut w.guide);
    st.align(d);
    let tick = w.tick;
    let before = st.counts;
    observe(w, &mut st, d);
    counters(w, &mut st);
    // what was just done for the first time: retire its notes, and once in a while say a kind word
    if st.counts != before { finished(w, &mut st, d, &before); }
    if tick > 40 && tick.is_multiple_of(EVERY) && !w.player.dead && !w.player.sleeping { notes(w, &mut st, d); }
    if tick.is_multiple_of(20) { rescue(w, &mut st, d); }
    if tick.is_multiple_of(5) { hold_still(w); }
    w.guide = st;
}

/// Facts of the last tick become deeds.
fn observe(w: &World, st: &mut GuideState, d: &Data) {
    let tick = w.tick; let reg = &w.reg;
    for ev in w.last_events() {
        let mine = ev.actor == EntityId::PLAYER;
        match &ev.kind {
            EventKind::BlockBroken { block } if mine => {
                st.bump(Deed::Dug, tick); st.novelty_at = tick;
                if let Some(b) = reg.block_by_key(*block) { if b.tags.contains(&d.s.trunk) { st.bump(Deed::Wood, tick); } if reg.props(Thing::block(*block)).get(Prop::Hard) >= 35 { st.bump(Deed::Stone, tick); } }
            }
            EventKind::TreeFelled { .. } if mine => { st.bump(Deed::Wood, tick); st.novelty_at = tick; }
            EventKind::BlockPlaced { block } if mine => {
                st.bump(Deed::Placed, tick); st.novelty_at = tick;
                if let Some(b) = reg.block_by_key(*block) { if reg.props(Thing::block(*block)).get(Prop::Glow) > 0 { st.bump(Deed::Light, tick); } if b.role == BlockRole::Station && b.station == StationKind::Bench { st.bump(Deed::Bench, tick); } }
            }
            EventKind::Planted { .. } if mine => { st.bump(Deed::Planted, tick); st.novelty_at = tick; }
            EventKind::Crafted { thing, .. } if mine => {
                st.bump(Deed::Made, tick); st.novelty_at = tick;
                if thing.kind == ThingKind::Item && reg.item(thing.key).is_some_and(|i| i.tool != ToolClass::None || i.role == ItemRole::Weapon) { st.bump(Deed::Tool, tick); }
            }
            EventKind::Ate { .. } => { st.bump(Deed::Ate, tick); st.novelty_at = tick; }
            EventKind::Said { .. } if mine => { st.bump(Deed::Talked, tick); st.novelty_at = tick; }
            EventKind::Slept => { st.bump(Deed::Slept, tick); st.novelty_at = tick; }
            EventKind::Landmark { key } => { st.novelty_at = tick; if *key == d.s.village || *key == d.s.green { st.once(Deed::Village, tick); } }
            EventKind::BiomeEntered { .. } => { st.novelty_at = tick; }
            EventKind::Killed { .. } if mine => { st.bump(Deed::Killed, tick); st.novelty_at = tick; }
            EventKind::Created { .. } => { st.bump(Deed::Created, tick); st.novelty_at = tick; }
            EventKind::Cast { .. } if mine => { st.bump(Deed::Cast, tick); st.novelty_at = tick; }
            EventKind::PlayerDied { .. } => { st.bump(Deed::Died, tick); st.novelty_at = tick; st.pit_jumps = 0; }
            EventKind::LawBorn { .. } => { st.bump(Deed::Law, tick); st.novelty_at = tick; }
            EventKind::Gave { .. } | EventKind::Traded { .. } if mine => { st.bump(Deed::Gave, tick); st.novelty_at = tick; }
            EventKind::Tamed { .. } | EventKind::Fed { .. } | EventKind::Harvested { .. } => { st.novelty_at = tick; }
            _ => {}
        }
    }
}

/// The deeds no event tells of: walking, looking, jumping, changing hands; and the slow troubles.
fn counters(w: &World, st: &mut GuideState) {
    let p = &w.player; let tick = w.tick;
    let pos = [(p.pos.x * 100.0) as i32, (p.pos.y * 100.0) as i32, (p.pos.z * 100.0) as i32];
    let (yaw, pitch) = ((p.yaw * 1000.0) as i32, (p.pitch * 1000.0) as i32);
    if tick <= 2 || st.last_pos == [0; 3] { st.last_pos = pos; st.last_yaw = yaw; st.last_pitch = pitch; st.last_sel = p.selected; if st.novelty_at == 0 { st.novelty_at = tick; } return; }
    let moving = p.input.dir[0].abs() + p.input.dir[1].abs() > 0.2;
    let step = (((pos[0] - st.last_pos[0]) as i64).pow(2) + ((pos[2] - st.last_pos[2]) as i64).pow(2)).isqrt() as u32;
    // a teleport or a respawn is not walking
    if step < 200 && moving { st.walked_cm = st.walked_cm.saturating_add(step); }
    if st.walked_cm >= 300 { st.once(Deed::Moved, tick); }
    let turn = ((yaw - st.last_yaw).abs() % 6283).min(400) + (pitch - st.last_pitch).abs().min(400);
    if turn > 0 && !st.did(Deed::Looked) { st.turned_mrad += turn as u32; if st.turned_mrad >= 1500 { st.once(Deed::Looked, tick); } }
    if p.input.jump && !st.jump_was && !p.in_water { st.bump(Deed::Jumped, tick); if st.pit_jumps == 0 { st.pit_at = pos; st.pit_since = tick; } st.pit_jumps = st.pit_jumps.saturating_add(1); }
    st.jump_was = p.input.jump;
    if p.selected != st.last_sel { st.last_sel = p.selected; st.bump(Deed::Slots, tick); }
    if p.sprinting && moving { st.sprint += 1; if st.sprint >= 40 { st.once(Deed::Sprinted, tick); } }
    st.water = if p.in_water { st.water.saturating_add(1) } else { 0 };
    if st.water == 40 { st.once(Deed::Swam, tick); }
    // pushing against something: asking to move and not moving
    st.wall = if moving && step < 2 && p.on_ground && !p.in_water && !p.digging { st.wall.saturating_add(1) } else { st.wall.saturating_sub(st.wall.min(4)) };
    st.miss = if p.digging && p.target.is_none() && p.target_entity.is_none() { st.miss.saturating_add(1) } else { 0 };
    // climbing out, walking off or a quiet minute ends a pit count
    if st.pit_jumps > 0 && (pos[1] - st.pit_at[1] >= 150 || (pos[0] - st.pit_at[0]).abs() > 400 || (pos[2] - st.pit_at[2]).abs() > 400 || tick - st.pit_since > 1200) { st.pit_jumps = 0; }
    if !p.talk.is_none() { st.once(Deed::Talked, tick); st.novelty_at = tick; }
    if w.time.day >= 1 { st.once(Deed::Dawn, tick); }
    if tick.is_multiple_of(40) {
        if w.stations.contains(&StationKind::Bench) { st.once(Deed::Bench, tick); }
        if !st.did(Deed::Tool) && w.inv.slots.iter().take(ARMOR_AT).any(|s| s.count > 0 && s.thing.kind == ThingKind::Item && w.reg.item(s.thing.key).is_some_and(|i| i.tool != ToolClass::None)) { st.once(Deed::Tool, tick); }
        if !st.did(Deed::Wood) && w.inv.slots.iter().take(ARMOR_AT).any(|s| s.count > 0 && w.reg.tags(s.thing).contains(&data().s.trunk)) { st.once(Deed::Wood, tick); }
        let mut folk = 0u32; let mut close = false;
        w.ents.for_near(p.pos, 24.0, |_, e| if e.kind == EntKind::Villager { folk += 1; if e.pos.distance_squared(p.pos) < 16.0 { close = true; } });
        if close { st.once(Deed::Met, tick); }
        if folk >= 3 { st.once(Deed::Village, tick); }
    }
    st.last_pos = pos; st.last_yaw = yaw; st.last_pitch = pitch;
}

fn push_note(w: &mut World, d: &Data, def: &HintDef, text: &str) {
    let pri = if def.pri == 0 { match def.kind { HintKind::Path => 60, HintKind::Praise => 40, _ => 50 } } else { def.pri };
    let mut c = text.chars(); let text = match c.next() { Some(f) if f.is_lowercase() => f.to_uppercase().collect::<String>() + c.as_str(), _ => text.to_string() };
    w.render.push(RenderEvent::Toast { title: def.key.as_str().to_string(), text: format!("{text}\u{1F}{}\u{1F}{}\u{1F}{pri}", def.short, def.icon), icon: d.s.guide, entry: EntryId(0) });
}

/// Deeds that just counted up: tell the interface which notes are answered, and praise (rarely).
fn finished(w: &mut World, st: &mut GuideState, d: &Data, before: &[u8; DEEDS]) {
    let tick = w.tick;
    for (row, &i) in d.notes.iter().enumerate() {
        let def = &d.defs[i]; let Some(per) = st.per.get_mut(row) else { continue };
        if let Some((deed, n)) = def.done && per.1.flags & 1 == 0 && st.counts[deed as usize] >= n.max(1) {
            per.1.flags |= 1;
            w.render.push(RenderEvent::Toast { title: def.key.as_str().to_string(), text: String::new(), icon: d.s.done, entry: EntryId(0) });
        }
        if def.kind == HintKind::Praise && let Some((deed, n)) = def.on && per.1.shows == 0 && st.counts[deed as usize] >= n.max(1) && before[deed as usize] < n.max(1) {
            per.1.shows = 1; per.1.last = tick;
            if tick > 100 && def.when.iter().all(|c| holds(w, st_ro(&st.counts), c, &Near::default(), st.novelty_at, (st.water, st.wall, st.miss, st.walked_cm, st.pit_jumps))) {
                if let Some(text) = fill(w, &def.text, &Words::quick(w)) { push_note(w, d, def, &text); st.last_note = tick; }
            }
        }
    }
}
fn st_ro(c: &[u8; DEEDS]) -> &[u8; DEEDS] { c }

#[derive(Default, Clone, Copy)]
struct Near { villager: f32, creature: f32 }
fn near(w: &World) -> Near {
    let mut n = Near { villager: f32::MAX, creature: f32::MAX }; let at = w.player.pos;
    w.ents.for_near(at, 16.0, |_, e| { let dd = e.pos.distance(at); match e.kind { EntKind::Villager => n.villager = n.villager.min(dd), EntKind::Creature => n.creature = n.creature.min(dd), _ => {} } });
    n
}

fn held(w: &World) -> Option<&ItemStack> { w.inv.slots.get(w.player.selected as usize).filter(|s| s.count > 0) }
fn has(w: &World, k: Sym) -> u32 { w.inv.slots.iter().take(ARMOR_AT).filter(|s| s.count > 0 && (s.thing.key == k || w.reg.tags(s.thing).contains(&k))).map(|s| s.count as u32).sum() }
fn late(w: &World) -> bool { matches!(w.time.phase, Phase::Dusk | Phase::Night | Phase::Midnight | Phase::Moonrise) || w.time.clock as u64 * 5 >= w.time.day_half as u64 * 4 }
fn night(w: &World) -> bool { matches!(w.time.phase, Phase::Night | Phase::Midnight | Phase::Moonrise) || w.time.clock >= w.time.day_half }
/// In a hole: the cells a walker could reach from here (stepping up one at most) are few and none of them is higher than the feet.
fn boxed_in(w: &World) -> bool {
    let start = floor_under(w);
    let mut seen: arrayvec::ArrayVec<BlockPos, 40> = arrayvec::ArrayVec::new(); seen.push(start);
    let mut i = 0;
    while i < seen.len() {
        let c = seen[i]; i += 1;
        for f in Face::SIDES {
            let n = c.step(f);
            // walk level, step up one, or drop down up to three
            let mut to = None;
            for dy in [0, 1, -1, -2, -3] { let q = n.offset(0, dy, 0); if !w.solid(q) && !w.solid(q.up()) && w.solid(q.down()) && (dy <= 0 || !w.solid(c.offset(0, 2, 0))) { to = Some(q); break; } }
            let Some(q) = to else { continue };
            if q.y > start.y { return false; }
            if !seen.contains(&q) { if seen.is_full() { return false; } seen.push(q); }
        }
    }
    // a pit, not a plain: the rim is above the head somewhere close on every side
    Face::SIDES.iter().all(|f| (1..=6).any(|k| { let d = f.dir(); w.solid(BlockPos::new(start.x + d.x * k, start.y + 1, start.z + d.z * k)) }))
}

/// The cell the player's feet are in, or would be once a jump lands.
fn floor_under(w: &World) -> BlockPos { let mut c = BlockPos::from_vec(w.player.pos + Vec3::new(0.0, 0.2, 0.0)); for _ in 0..3 { if w.solid(c.down()) { break; } c = c.down(); } c }

type Slow = (u16, u16, u16, u32, u8);
fn holds(w: &World, counts: &[u8; DEEDS], c: &When, n: &Near, novelty_at: u64, slow: Slow) -> bool {
    let p = &w.player; let reg = &w.reg;
    let aim = p.target.map(|t| reg.block(w.get_cell(t.0).block()));
    let aim_ent = if p.target_entity.is_none() { None } else { w.ents.get(p.target_entity).map(|e| e.kind) };
    match *c {
        When::Still(t) => p.still_ticks >= t,
        When::AimTag(tag) => aim_ent.is_none() && aim.is_some_and(|b| b.tags.contains(&tag) || b.key == tag),
        When::AimBlock => aim_ent.is_none() && aim.is_some(),
        When::AimStation => aim_ent.is_none() && aim.is_some_and(|b| b.role == BlockRole::Station),
        When::AimVillager => aim_ent == Some(EntKind::Villager),
        When::AimCreature => aim_ent == Some(EntKind::Creature),
        When::AimNone => aim.is_none() && aim_ent.is_none(),
        When::HoldBlock => held(w).is_some_and(|s| s.thing.kind == ThingKind::Block || reg.item(s.thing.key).is_some_and(|i| i.places.is_some())),
        When::Hold(k) => held(w).is_some_and(|s| s.thing.key == k || reg.tags(s.thing).contains(&k)),
        When::HoldFood => held(w).is_some_and(|s| reg.props(s.thing).get(Prop::Edible) > 0),
        When::HoldEmpty => held(w).is_none(),
        When::HoldGlow => held(w).is_some_and(|s| s.thing.kind == ThingKind::Block && reg.props(s.thing).get(Prop::Glow) > 0),
        When::Has(k, cnt) => has(w, k) >= cnt.max(1) as u32,
        When::Lacks(k) => has(w, k) == 0,
        When::Hungry(pct) => w.settings.rules.hunger && w.settings.mode != GameMode::Creative && p.food < pct as i32 * 1000,
        When::Hurt(pct) => (p.hp as i64) * 100 < pct as i64 * p.hp_max.max(1) as i64,
        When::Night => night(w),
        When::Late => late(w),
        When::Day => !night(w),
        When::Dark(v) => w.light_at(BlockPos::from_vec(p.pos + Vec3::new(0.0, 1.0, 0.0))) <= v,
        When::InWater(t) => slow.0 >= t,
        When::Wall(t) => slow.1 >= t,
        When::Pit => slow.4 >= 3 && boxed_in(w),
        When::Miss(t) => slow.2 >= t,
        When::Idle(t) => w.tick.saturating_sub(novelty_at) >= t as u64,
        When::Did(d) => counts[d as usize] > 0,
        When::Not(d) => counts[d as usize] == 0,
        When::NearVillager(r) => n.villager <= r as f32,
        When::NearCreature(r) => n.creature <= r as f32,
        When::Laws(k) => w.laws_view.iter().filter(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)).count() >= k as usize,
        When::NoLaws => !w.laws_view.iter().any(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)),
        When::Forming(pct) => w.pressures.iter().any(|x| x.pct >= pct),
        When::Age(t) => w.tick >= t as u64,
        When::Before(t) => w.tick < t as u64,
        When::Survival => w.settings.mode != GameMode::Creative,
        When::Walked(m) => slow.3 / 100 >= m as u32,
        When::At(k) => w.stations.contains(&k),
        When::Gift(g, lv) => crate::gifts::level(w, g) >= lv,
    }
}

/// Twenty times a second at most one note is chosen: the most urgent whose conditions have held long enough.
fn notes(w: &mut World, st: &mut GuideState, d: &Data) {
    let tick = w.tick; let n = near(w);
    let slow: Slow = (st.water, st.wall, st.miss, st.walked_cm, st.pit_jumps);
    // Somebody who chats and digs always finds something new, and still wants to know what to do next: after a minute and a half
    // without a word from the margin, it speaks up as if nothing had happened.
    let new_at = if tick > st.last_note + 1800 { st.novelty_at.min(st.last_note) } else { st.novelty_at };
    // of the path only one step is ever on offer: the first unfinished one that fits this moment
    let mut path_taken = false;
    let mut best: Option<(usize, u8)> = None;
    for (row, &i) in d.notes.iter().enumerate() {
        let def = &d.defs[i];
        if def.kind == HintKind::Praise { continue; }
        let max = if def.shows == 0 { 2 } else { def.shows }; let gap = if def.gap == 0 { 1200 } else { def.gap as u64 };
        let answered = def.done.is_some_and(|(deed, k)| st.counts[deed as usize] >= k.max(1));
        let per = &mut st.per[row].1;
        if answered || per.shows >= max || (def.kind == HintKind::Path && path_taken) { per.hold = 0; continue; }
        let ok = def.when.iter().all(|c| holds(w, &st.counts, c, &n, new_at, slow));
        per.hold = if ok { per.hold.saturating_add(EVERY as u16) } else { 0 };
        if !ok { continue; }
        if def.kind == HintKind::Path { path_taken = true; }
        let waited = if def.kind == HintKind::Path { tick.saturating_sub(new_at) >= def.after as u64 && per.hold >= 20 } else { per.hold >= def.after };
        if !waited || (per.last != 0 && tick - per.last < gap) { continue; }
        let pri = if def.pri == 0 { if def.kind == HintKind::Path { 30 } else { 50 } } else { def.pri };
        if best.is_none_or(|b| pri > b.1) { best = Some((row, pri)); }
    }
    let Some((row, pri)) = best else { return };
    // urgent notes may cut in sooner
    if tick - st.last_note < if pri >= 90 { 40 } else { NOTE_GAP } && st.last_note != 0 { return; }
    let def = &d.defs[d.notes[row]];
    // a line that cannot be said now (a word is missing, no way out to build) waits a while instead of blocking the others
    let mut words = Words::quick(w);
    if def.text.contains("{home") && let Some((to, name, true)) = somewhere(w) { words.set("home", name); words.set("home_at", whereabouts(w.player.yaw, w.player.pos, to.center())); }
    let text = fill(w, &def.text, &words);
    let can = text.is_some() && (!def.when.contains(&When::Pit) || root_stair(w, st, d)) && (def.key.as_str() != "p_pip" || call_helper(w, st, d, false));
    let per = &mut st.per[row].1; per.last = tick; per.hold = 0;
    let Some(text) = text.filter(|_| can) else { return };
    per.shows += 1; st.last_note = tick;
    if def.icon.contains('{') || def.short.contains('{') { let mut filled = def.clone(); filled.icon = fill(w, &def.icon, &words).unwrap_or_default(); filled.short = fill(w, &def.short, &words).unwrap_or_default(); push_note(w, d, &filled, &text); } else { push_note(w, d, def, &text); }
}

// ------------------------------------------------------------------ words

fn lower(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_lowercase().collect::<String>() + c.as_str(), None => String::new() } }
const COMPASS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
fn compass(from: Vec3, to: Vec3) -> &'static str { let (dx, dz) = (to.x - from.x, to.z - from.z); let a = dx.atan2(-dz).rem_euclid(std::f32::consts::TAU); COMPASS[((a / std::f32::consts::TAU * 8.0 + 0.5) as usize) % 8] }
fn beside(yaw: f32, from: Vec3, to: Vec3) -> &'static str {
    let (dx, dz) = (to.x - from.x, to.z - from.z); let a = (dx.atan2(-dz) - yaw).rem_euclid(std::f32::consts::TAU);
    ["ahead of you", "ahead to your right", "to your right", "behind you to the right", "behind you", "behind you to the left", "to your left", "ahead to your left"][((a / std::f32::consts::TAU * 8.0 + 0.5) as usize) % 8]
}
/// "12 paces to your left", or "to the north-east, about 130 paces" when it is too far to point at.
fn whereabouts(yaw: f32, from: Vec3, to: Vec3) -> String {
    let dist = Vec3::new(to.x - from.x, 0.0, to.z - from.z).length();
    if dist < 3.0 { "right beside you".into() } else if dist <= 40.0 { format!("{} paces {}", dist.round() as u32, beside(yaw, from, to)) } else { format!("to the {}, about {} paces", compass(from, to), ((dist / 10.0).round() * 10.0) as u32) }
}
fn icon_of(t: Thing) -> String { format!("{}:{}", match t.kind { ThingKind::Block => "block", ThingKind::Item => "item", ThingKind::Creature => "creature", ThingKind::Spell => "spell", ThingKind::Building => "building" }, t.key.as_str()) }

/// The words a line may ask for. Empty = not available, and a line that asks for it is not said.
#[derive(Default)]
struct Words { v: Vec<(&'static str, String)> }
impl Words {
    fn set(&mut self, k: &'static str, v: String) { if !v.is_empty() { self.v.push((k, v)); } }
    fn get(&self, k: &str) -> Option<&str> { self.v.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) }
    /// What a margin note may name: cheap to find.
    fn quick(w: &World) -> Words {
        let mut o = Words::default(); let p = &w.player; let reg = &w.reg;
        if !p.target_entity.is_none() && let Some(e) = w.ents.get(p.target_entity) { o.set("target", if e.kind == EntKind::Villager { w.mind.name(e.id).unwrap_or("someone").to_string() } else { reg.species.get(e.def as usize).map(|s| lower(&s.name)).unwrap_or_default() }); }
        else if let Some(t) = p.target { o.set("target", lower(&reg.block(w.get_cell(t.0).block()).name)); }
        if let Some(s) = held(w) { o.set("held", lower(reg.name(s.thing))); o.set("held_n", s.count.to_string()); o.set("held_thing", icon_of(s.thing)); }
        if let Some(s) = w.inv.slots.iter().take(HOTBAR).position(|s| s.count > 0 && reg.props(s.thing).get(Prop::Edible) > 0) { o.set("food", lower(reg.name(w.inv.slots[s].thing))); o.set("food_slot", (s + 1).to_string()); o.set("food_thing", icon_of(w.inv.slots[s].thing)); }
        if let Some(s) = w.inv.slots.iter().take(HOTBAR).position(|s| s.count > 0 && s.thing.kind == ThingKind::Block && reg.props(s.thing).get(Prop::Glow) > 0) { o.set("light", lower(reg.name(w.inv.slots[s].thing))); o.set("light_slot", (s + 1).to_string()); }
        if let Some(l) = w.laws_view.iter().rev().find(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)) { o.set("law", l.name.clone()); }
        if p.in_water && let Some(b) = bank(w) { o.set("bank", beside(p.yaw, p.pos, b).to_string()); }
        let mut who: Option<(f32, EntityId)> = None;
        w.ents.for_near(p.pos, 16.0, |_, e| if e.kind == EntKind::Villager { let dd = e.pos.distance_squared(p.pos); if who.is_none_or(|x| dd < x.0) { who = Some((dd, e.id)); } });
        if let Some((_, id)) = who { o.set("who", w.mind.name(id).unwrap_or("someone").to_string()); }
        o
    }
}
/// Nearest dry standing place, looked for along sixteen spokes.
fn bank(w: &World) -> Option<Vec3> {
    let p = w.player.pos;
    for r in (2..=30).step_by(2) { for k in 0..16 {
        let a = k as f32 * std::f32::consts::TAU / 16.0; let (x, z) = ((p.x + a.sin() * r as f32).floor() as i32, (p.z - a.cos() * r as f32).floor() as i32);
        if let Some(y) = w.stand_y(x, z) && (y as f32) >= p.y - 0.5 && w.reg.block(w.get_cell(BlockPos::new(x, y, z)).block()).shape != Shape::Liquid && w.solid(BlockPos::new(x, y - 1, z)) && w.reg.block(w.get_cell(BlockPos::new(x, y - 1, z)).block()).shape != Shape::Liquid { return Some(Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5)); }
    } }
    None
}
/// Replace `{lower_case}` names with their words. Names starting with a capital are key caps: left for the interface.
/// None when a word the line needs is not available.
fn fill(_w: &World, text: &str, words: &Words) -> Option<String> {
    let mut out = String::with_capacity(text.len() + 16); let mut rest = text;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('}') else { out.push_str(&rest[a..]); return Some(out) };
        let name = &rest[a + 1..a + b];
        if name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) { out.push_str(words.get(name)?); } else { out.push_str(&rest[a..=a + b]); }
        rest = &rest[a + b + 1..];
    }
    out.push_str(rest);
    Some(out)
}
fn line(_d: &Data, key: &str) -> Option<&'static HintDef> { data().defs.iter().find(|h| h.kind == HintKind::Line && h.key.as_str() == key) }
/// One of the `|`-separated variants of a line, picked by the world's own dice.
fn variant(w: &World, text: &str, salt: u64) -> String { let v: Vec<&str> = text.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).collect(); if v.is_empty() { return String::new(); } let mut r = w.rng(0x6017, salt); v[r.range(0, v.len() as i32 - 1).clamp(0, v.len() as i32 - 1) as usize].to_string() }

// ------------------------------------------------------------------ rescues

/// Somewhere worth walking to: the nearest people, else the nearest named place not yet visited.
fn somewhere(w: &World) -> Option<(BlockPos, String, bool)> {
    let p = w.player.pos; let at = BlockPos::from_vec(p);
    let marks = w.generator.landmarks(at.x, at.z, 420);
    let d = data();
    if let Some(m) = marks.iter().filter(|m| m.key == d.s.village || m.key == d.s.green).min_by_key(|m| m.at.dist2(at)) { return Some((m.at, m.name.clone(), true)); }
    let mut folk: Option<(f32, Vec3)> = None;
    for e in w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager) { let dd = e.pos.distance_squared(p); if folk.is_none_or(|f| dd < f.0) { folk = Some((dd, e.pos)); } }
    if let Some((_, v)) = folk { let vb = BlockPos::from_vec(v); let name = marks.iter().filter(|m| m.at.dist2(vb) < 64 * 64).min_by_key(|m| m.at.dist2(vb)).map(|m| m.name.clone()).unwrap_or_else(|| "A village".into()); return Some((vb, name, true)); }
    marks.iter().filter(|m| m.key.is_some() && w.player.landmarks.binary_search(&m.key).is_err() && m.at.dist2(at) > 30 * 30).min_by_key(|m| m.at.dist2(at)).map(|m| (m.at, m.name.clone(), false))
}

/// Lost for a minute: the world offers something (Pip shouts, a bird leads, smoke rises, a present). One at a time, in that order.
fn rescue(w: &mut World, st: &mut GuideState, d: &Data) {
    let tick = w.tick; let p = w.player.pos;
    // things already in motion
    if let Some((at, until)) = st.beacon {
        if tick >= until { st.beacon = None; } else if tick.is_multiple_of(40) { for k in 0..5 { w.fx(at.center() + Vec3::new(0.0, 3.0 + k as f32 * 2.5, 0.0), d.s.smoke, 0xD8D2C4, 14); } if tick.is_multiple_of(200) { w.sound(at.center() + Vec3::new(0.0, 8.0, 0.0), d.s.bell, 1.0, 1.0); } }
    }
    if let Some((born, to)) = st.bird.take() {
        let mut found: Option<(f32, EntityId)> = None;
        w.ents.for_near(p, 24.0, |_, e| if e.kind == EntKind::Creature && e.species == d.s.bird && e.born + 3 >= born { let dd = e.pos.distance_squared(p); if found.is_none_or(|f| dd < f.0) { found = Some((dd, e.id)); } });
        if let Some((_, id)) = found { w.ops.push(Op::Goal { who: id, goal: GoalKind::Seek, target: EntityId::NONE, at: to, ticks: 900, speed_pct: 70 }); }
        // a line of motes from the player toward the place, the way the bird went
        let dir = (to.center() - p) * Vec3::new(1.0, 0.0, 1.0); let dir = if dir.length_squared() > 1.0 { dir.normalize() } else { Vec3::Z };
        for k in 1..=6 { w.fx(p + dir * (k as f32 * 2.5) + Vec3::new(0.0, 1.4, 0.0), d.s.motes, 0xFFE9A8, 4); }
    }
    if let Some((who, until, gift)) = st.helper {
        match w.ents.get(who).map(|e| e.pos) {
            Some(at) if tick < until => {
                if at.distance_squared(p) < 3.5 * 3.5 {
                    st.helper = None; st.novelty_at = tick;
                    let key = if gift { "rescue_gift_say" } else { "rescue_arrive_say" };
                    if let Some(l) = line(d, key) { let mut words = Words::quick(w); if let Some((to, name, _)) = somewhere(w) { words.set("place", name); words.set("place_at", compass(p, to.center()).to_string()); } if let Some(t) = fill(w, &variant(w, &l.text, who.0 as u64), &words) { w.ops.push(Op::Speech { who, text: t, mood: Mood::Joy, reply: false }); } }
                    if gift { let t = present(w); w.ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: t.0, count: t.1 }); if let Some(l) = line(d, "rescue_gift") { let mut words = Words::quick(w); words.set("gift", lower(w.reg.name(t.0))); if let Some(text) = fill(w, &l.text, &words) { let mut def = l.clone(); def.icon = icon_of(t.0); push_note(w, d, &def, &text); st.last_note = tick; } } }
                    else if w.player.talk.is_none() { w.ops.push(Op::Goal { who, goal: GoalKind::Return, target: EntityId::NONE, at: BlockPos::default(), ticks: 600, speed_pct: 90 }); }
                } else if tick.is_multiple_of(100) { w.ops.push(Op::Goal { who, goal: GoalKind::Follow, target: EntityId::PLAYER, at: BlockPos::from_vec(p), ticks: 200, speed_pct: 140 }); }
            }
            _ => st.helper = None,
        }
    }
    if w.time.day != st.rescue_day { st.rescue_day = w.time.day; st.rescues_today = 0; }
    let quiet = tick.saturating_sub(st.novelty_at);
    if quiet < LOST { if quiet < 100 { st.rescue_stage = 0; } return; }
    if w.player.dead || w.player.sleeping || !w.player.talk.is_none() || w.settings.mode == GameMode::Creative || st.helper.is_some() { return; }
    // each offer that is not taken up makes the next one wait longer: a watcher is not nagged
    if st.rescues_today >= RESCUES_PER_DAY || (st.rescue_at != 0 && tick - st.rescue_at < RESCUE_GAP * (1 + st.rescues_today as u64)) || tick - st.last_note < 60 { return; }
    let goal = somewhere(w);
    let mut stage = st.rescue_stage;
    let mut said = false;
    for _ in 0..4 {
        match stage % 4 {
            0 | 3 => if call_helper(w, st, d, stage % 4 == 3) {
                if let Some((who, _, _)) = st.helper && let Some(l) = line(d, "rescue_call") { let mut words = Words::quick(w); words.set("who", w.mind.name(who).unwrap_or("Someone").to_string()); if let Some(at) = w.ents.get(who).map(|e| e.pos) { words.set("who_at", beside(w.player.yaw, p, at).to_string()); } if let Some(t) = fill(w, &l.text, &words) { push_note(w, d, l, &t); } }
                said = true;
            },
            1 => if let Some((to, _, _)) = &goal {
                let dir = (to.center() - p) * Vec3::new(1.0, 0.0, 1.0);
                if dir.length_squared() > 20.0 * 20.0 && w.reg.species_ix.contains_key(&d.s.bird) {
                    let ahead = p + dir.normalize() * 5.0; let (x, z) = (ahead.x.floor() as i32, ahead.z.floor() as i32);
                    let y = w.stand_y(x, z).unwrap_or(p.y as i32) + 1;
                    w.ops.push(Op::Spawn { species: d.s.bird, at: BlockPos::new(x, y, z), count: 1, r: 1 });
                    st.bird = Some((tick, *to));
                    if let Some(l) = line(d, "rescue_bird") { let mut words = Words::quick(w); words.set("place_at", compass(p, to.center()).to_string()); if let Some(t) = fill(w, &l.text, &words) { push_note(w, d, l, &t); } }
                    said = true;
                }
            },
            _ => if let Some((to, name, _)) = &goal {
                if to.center().distance(p) > 24.0 {
                    st.beacon = Some((*to, tick + 600));
                    if let Some(l) = line(d, "rescue_smoke") { let mut words = Words::quick(w); words.set("place", name.clone()); words.set("place_at", compass(p, to.center()).to_string()); if let Some(t) = fill(w, &l.text, &words) { push_note(w, d, l, &t); } }
                    said = true;
                }
            },
        }
        stage = stage.wrapping_add(1);
        if said { break; }
    }
    st.rescue_stage = stage; st.rescue_at = tick;
    if said { st.rescues_today += 1; st.last_note = tick; }
}

/// The nearest villager within earshot shouts and runs to the player; Pip if she is one of them. False when nobody is near.
fn call_helper(w: &mut World, st: &mut GuideState, d: &Data, gift: bool) -> bool {
    if st.helper.is_some() { return false; }
    let p = w.player.pos; let tick = w.tick;
    let mut caller: Option<(f32, EntityId)> = None;
    for e in w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager) {
        let dd = e.pos.distance(p); if dd > 90.0 { continue; }
        let score = dd - if w.villager_keys.get(&e.id.0) == Some(&d.s.pip) { 40.0 } else { 0.0 };
        if caller.is_none_or(|c| score < c.0) { caller = Some((score, e.id)); }
    }
    let Some((_, who)) = caller else { return false };
    if let Some(l) = line(d, "rescue_call_say") { let t = variant(w, &l.text, tick); w.ops.push(Op::Speech { who, text: t, mood: Mood::Joy, reply: false }); }
    w.ops.push(Op::Goal { who, goal: GoalKind::Follow, target: EntityId::PLAYER, at: BlockPos::from_vec(p), ticks: 200, speed_pct: 140 });
    st.helper = Some((who, tick + 900, gift));
    true
}

/// What a helper hands over: the first thing a beginner lacks.
fn present(w: &World) -> (Thing, u16) {
    let reg = &w.reg; let it = |k: &str, n: u16| (Thing::item(Sym::new(k)), n);
    let has_tool = w.inv.slots.iter().take(ARMOR_AT).any(|s| s.count > 0 && s.thing.kind == ThingKind::Item && reg.item(s.thing.key).is_some_and(|i| i.tool != ToolClass::None));
    let pick = if !has_tool { it("knapped_chert", 3) } else if w.player.food < 50_000 { it("bread", 2) } else { (Thing::block(Sym::new("torch")), 2) };
    if reg.exists(pick.0) { pick } else { it("bread", 1) }
}

/// Whoever the player is talking to stands and faces them; without this they walk off to work in the middle of a sentence.
fn hold_still(w: &mut World) {
    let who = w.player.talk; if who.is_none() { return; }
    let Some(e) = w.ents.get(who) else { return };
    if e.kind != EntKind::Villager || matches!(e.goal, GoalKind::Flee | GoalKind::Attack) { return; }
    let at = BlockPos::from_vec(w.player.pos);
    w.ops.push(Op::Goal { who, goal: GoalKind::Talk, target: EntityId::PLAYER, at, ticks: 30, speed_pct: 100 });
}

/// Stuck in a hole: earth steps grow up the nearest way out. Three a day.
fn root_stair(w: &mut World, st: &mut GuideState, d: &Data) -> bool {
    if st.stairs_day != w.time.day { st.stairs_day = w.time.day; st.stairs = 0; }
    if st.stairs >= 3 { return false; }
    let feet = floor_under(w);
    let mut best: Option<(i32, Face)> = None;
    for f in Face::SIDES {
        let dir = f.dir();
        // the stair ends where it comes out into the open: free, headroom, and ground no more than a short drop below
        let mut n = None;
        for i in 2..=14 { let s = BlockPos::new(feet.x + dir.x * i, feet.y + i - 1, feet.z + dir.z * i); if !w.is_loaded(s) { break; } if !w.solid(s) && !w.solid(s.up()) && (1..=3).any(|k| w.solid(s.offset(0, -k, 0))) { n = Some(i); break; } }
        if let Some(n) = n && best.is_none_or(|b| n < b.0) { best = Some((n, f)); }
    }
    let Some((n, f)) = best else { return false };
    let dir = f.dir();
    let fill = { let under = w.def_at(feet.down()); if under.shape == Shape::Cube && under.key.is_some() { under.key } else { Sym::new("dirt") } };
    for i in 1..n {
        let c = BlockPos::new(feet.x + dir.x * i, feet.y + i - 1, feet.z + dir.z * i);
        w.ops.push(Op::SetBlock { at: c, to: fill, soft: false });
        for k in 1..=3 { w.ops.push(Op::SetBlock { at: c.offset(0, k, 0), to: d.s.air, soft: false }); }
        w.ops.push(Op::Fx { at: c.up(), fx: if i % 2 == 0 { d.s.leaves } else { d.s.dust }, color: 0x7A5C3A, sound: Sym::NONE });
    }
    st.stairs += 1; st.pit_jumps = 0; st.novelty_at = w.tick;
    true
}

// ------------------------------------------------------------------ "What can I do?"

/// `Command::AskHelp`: three concrete ideas from what the player holds, sees, lacks and has started. Asking again turns the list.
pub fn ask(w: &mut World) {
    let d = data();
    let mut st = std::mem::take(&mut w.guide);
    st.align(d);
    st.bump(Deed::Asked, w.tick); st.novelty_at = w.tick; st.asked = st.asked.wrapping_add(1);
    st.ideas = ideas_now(w, &st, d);
    w.guide = st; w.hud_dirty = true;
}
/// For `HudView::ideas`: each `"<icon>|<text>"`, text may hold `{Action}` key tokens.
pub fn ideas(w: &World) -> Vec<String> { w.guide.ideas.clone() }

fn plan_have(w: &World) -> plan::Have<'_> { plan::Have { slots: &w.inv.slots, stations: &w.stations, known: &w.inv.known } }
/// The first goal the player has never held, with its plan.
fn next_goal(w: &World, d: &Data, st: &GuideState, n: &Near) -> Option<(Thing, plan::Plan)> {
    let slow: Slow = (st.water, st.wall, st.miss, st.walked_cm, st.pit_jumps);
    for &i in &d.goals {
        let def = &d.defs[i]; let Some(t) = def.thing else { continue };
        if !w.reg.exists(t) || w.inv.held.binary_search(&t).is_ok() || plan::count_of(&w.inv.slots, t) > 0 { continue; }
        if t.kind == ThingKind::Block && w.reg.block_by_key(t.key).is_some_and(|b| b.role == BlockRole::Station && w.stations.contains(&b.station)) { continue; }
        if !def.when.iter().all(|c| holds(w, &st.counts, c, n, st.novelty_at, slow)) { continue; }
        return Some((t, plan::plan(&w.reg, plan_have(w), t, 1)));
    }
    None
}

fn seen(w: &World, st: &GuideState, d: &Data, n: &Near) -> Words {
    let mut o = Words::quick(w); let p = &w.player; let reg = &w.reg; let at = BlockPos::from_vec(p.pos);
    // nearest tree: a column whose top is leaf or trunk
    let mut tree: Option<(i64, BlockPos)> = None;
    for dz in -28..=28i32 { for dx in -28..=28i32 {
        let (x, z) = (at.x + dx, at.z + dz); let Some(h) = w.height_at(x, z) else { continue };
        let top = reg.block(w.get_cell(BlockPos::new(x, h - 1, z)).block()); let top2 = reg.block(w.get_cell(BlockPos::new(x, h, z)).block());
        if !(top.tags.contains(&d.s.trunk) || top2.tags.contains(&d.s.trunk) || top.tags.iter().any(|t| t.as_str() == "leaf") || top2.tags.iter().any(|t| t.as_str() == "leaf")) { continue; }
        // walk down to the trunk
        let mut y = h; let mut trunk = false; while y > h - 14 && y > 0 { let b = reg.block(w.get_cell(BlockPos::new(x, y, z)).block()); if b.tags.contains(&d.s.trunk) { trunk = true; } else if trunk { break; } y -= 1; }
        if !trunk { continue; }
        let dd = (dx * dx + dz * dz) as i64; if tree.is_none_or(|t| dd < t.0) { tree = Some((dd, BlockPos::new(x, y + 1, z))); }
    } }
    if let Some((_, t)) = tree { o.set("tree_at", whereabouts(p.yaw, p.pos, t.center())); }
    // people and creatures
    let mut folk: Option<(f32, &crate::world::Entity)> = None; let mut beast: Option<(f32, &crate::world::Entity)> = None;
    for e in w.ents.list.iter().filter(|e| e.alive) {
        let dd = e.pos.distance_squared(p.pos);
        match e.kind { EntKind::Villager => if folk.is_none_or(|f| dd < f.0) { folk = Some((dd, e)); }, EntKind::Creature if dd < 40.0 * 40.0 && e.owner.is_none() => if beast.is_none_or(|f| dd < f.0) { beast = Some((dd, e)); }, _ => {} }
    }
    if let Some((dd, e)) = folk && dd < 200.0 * 200.0 { o.set("villager", w.mind.name(e.id).unwrap_or("Someone").to_string()); o.set("villager_at", whereabouts(p.yaw, p.pos, e.pos)); }
    if let Some((_, e)) = beast && let Some(s) = reg.species.get(e.def as usize) { o.set("creature", lower(&s.name)); o.set("creature_at", whereabouts(p.yaw, p.pos, e.pos)); o.set("creature_thing", icon_of(Thing::creature(s.key))); if s.drops.iter().any(|dr| reg.props(dr.item).get(Prop::Edible) > 0 || reg.tags(dr.item).iter().any(|t| t.as_str() == "raw")) { o.set("prey", lower(&s.name)); o.set("prey_at", whereabouts(p.yaw, p.pos, e.pos)); } }
    // places
    let marks = w.generator.landmarks(at.x, at.z, 300);
    if let Some(m) = marks.iter().filter(|m| m.key.is_some() && p.landmarks.binary_search(&m.key).is_err() && m.at.dist2(at) > 20 * 20).min_by_key(|m| m.at.dist2(at)) { o.set("place", m.name.clone()); o.set("place_at", whereabouts(p.yaw, p.pos, m.at.center())); }
    if let Some(m) = marks.iter().filter(|m| m.key == d.s.village || m.key == d.s.green).min_by_key(|m| m.at.dist2(at)) { o.set("home", m.name.clone()); o.set("home_at", whereabouts(p.yaw, p.pos, m.at.center())); }
    // what to make next
    if let Some((t, pl)) = next_goal(w, d, st, n) { o.set("goal", plan::first_move(reg, &pl)); o.set("goal_name", plan::noun(reg, t)); o.set("goal_thing", icon_of(t)); if pl.can_now || pl.all_here { o.set("goal_ready", plan::noun(reg, t)); } }
    // what has been started
    if let Some(pr) = w.pressures.iter().filter(|x| x.pct >= 15).max_by_key(|x| x.pct) { o.set("forming", pr.title.clone()); o.set("forming_pct", pr.pct.to_string()); if !pr.hint.is_empty() { o.set("forming_hint", pr.hint.clone()); } }
    if let Some(j) = w.inv.jobs.first() && let Some(r) = reg.recipe(j.recipe) { o.set("job", plan::noun(reg, r.output.0)); }
    if let Some(g) = crate::gifts::views(w).into_iter().filter(|g| g.level == 0 && !g.hint.is_empty()).max_by_key(|g| g.pct) { o.set("gift", g.gift.label().to_string()); o.set("gift_hint", g.hint); }
    if !night(w) { let left = (w.time.day_half.saturating_sub(w.time.clock)) / (60 * TPS as u32); o.set("dusk_in", if left == 0 { "less than a minute".into() } else if left == 1 { "about a minute".into() } else { format!("about {left} minutes") }); }
    // two different blocks in the pack: something to fuse
    let mut two = w.inv.slots.iter().take(ARMOR_AT).filter(|s| s.count > 0 && s.thing.kind == ThingKind::Block).map(|s| s.thing); if let Some(a) = two.next() && let Some(b) = two.find(|b| *b != a) { o.set("fuse_a", lower(reg.name(a))); o.set("fuse_b", lower(reg.name(b))); }
    o
}

fn ideas_now(w: &World, st: &GuideState, d: &Data) -> Vec<String> {
    let n = near(w); let words = seen(w, st, d, &n);
    let slow: Slow = (st.water, st.wall, st.miss, st.walked_cm, st.pit_jumps);
    // every idea that fits, best first; file order breaks ties so the list is the same for the same world
    let mut fit: Vec<(u8, usize, String, String)> = Vec::new();
    for (order, &i) in d.ideas.iter().enumerate() {
        let def = &d.defs[i];
        if !def.when.iter().all(|c| holds(w, &st.counts, c, &n, st.novelty_at, slow)) { continue; }
        let Some(text) = fill(w, &def.text, &words) else { continue };
        let icon = fill(w, &def.icon, &words).unwrap_or_default();
        fit.push((if def.pri == 0 { 50 } else { def.pri }, order, text, icon));
    }
    fit.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    // one per group, urgent ones always first; each further ask starts further down the rest
    let group = |order: usize| d.defs[d.ideas[order]].group;
    let mut out: Vec<(usize, String)> = Vec::new(); let mut groups: Vec<Sym> = Vec::new();
    let urgent: Vec<&(u8, usize, String, String)> = fit.iter().filter(|f| f.0 >= 90).collect();
    let rest: Vec<&(u8, usize, String, String)> = fit.iter().filter(|f| f.0 < 90).collect();
    for f in urgent.iter().take(2) { out.push((f.1, format!("{}|{}", f.3, f.2))); groups.push(group(f.1)); }
    let turn = (st.asked.max(1) as usize - 1) * 3;
    for pass in 0..2 { for k in 0..rest.len() {
        if out.len() >= 3 { break; }
        let f = rest[(k + if rest.is_empty() { 0 } else { turn % rest.len() }) % rest.len()];
        if out.iter().any(|o| o.0 == f.1) { continue; }
        let g = group(f.1); if pass == 0 && g.is_some() && groups.contains(&g) { continue; }
        out.push((f.1, format!("{}|{}", f.3, f.2))); groups.push(g);
    } }
    out.into_iter().map(|o| o.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_hole_is_a_pit_and_gets_a_stair() {
        let mut w = World::new(WorldSettings { villager_count: 0, creature_pct: 0, ..Default::default() }, &PlayerProfile::default());
        while !w.ready() { w.pump_sync(); } w.advance(&[]);
        let at = BlockPos::from_vec(w.player.pos);
        for dy in 1..=4 { w.set_block(at.offset(0, -dy, 0), BlockId::AIR); }
        for _ in 0..40 { w.advance(&[]); }
        assert!(boxed_in(&w), "four blocks down a one-block hole is a pit");
        let mut st = GuideState::default(); let d = data();
        assert!(root_stair(&mut w, &mut st, d) && !w.ops.is_empty());
        // open ground is not a pit
        let mut w = World::new(WorldSettings { villager_count: 0, creature_pct: 0, ..Default::default() }, &PlayerProfile::default());
        while !w.ready() { w.pump_sync(); } w.advance(&[]);
        assert!(!boxed_in(&w));
    }
    #[test]
    fn the_hints_file_is_sound() {
        let d = data();
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        assert!(d.notes.len() >= 20 && d.ideas.len() >= 20 && d.goals.len() >= 5, "{} notes, {} ideas, {} goals", d.notes.len(), d.ideas.len(), d.goals.len());
        let reg = &ws_content::content().registry;
        for h in &d.defs {
            // every key cap names a real action (or the two extra caps the interface draws)
            let mut rest = h.text.as_str();
            while let Some(a) = rest.find('{') { let b = rest[a..].find('}').unwrap_or_else(|| panic!("{}: unclosed brace", h.key.as_str())); let name = &rest[a + 1..a + b]; if name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) { assert!(Action::ALL.iter().any(|x| format!("{x:?}") == name) || matches!(name, "Help" | "Look" | "Slots" | "Move"), "{}: unknown key {{{name}}}", h.key.as_str()); } rest = &rest[a + b + 1..]; }
            if h.kind == HintKind::Goal { assert!(reg.exists(h.thing.expect("goal thing")), "{}", h.key.as_str()); }
            if matches!(h.kind, HintKind::Note | HintKind::Path | HintKind::Praise) { assert!(h.text.chars().count() <= 96, "{} is too long for one line: {}", h.key.as_str(), h.text.chars().count()); assert!(!h.short.is_empty() && h.short.split_whitespace().count() <= 3, "{}: short form missing or over three words", h.key.as_str()); }
            for c in &h.when { if let When::AimTag(t) | When::Hold(t) | When::Has(t, _) | When::Lacks(t) = c { assert!(t.is_some(), "{}", h.key.as_str()); } }
        }
        for k in ["rescue_call_say", "rescue_call", "rescue_arrive_say", "rescue_bird", "rescue_smoke", "rescue_gift", "rescue_gift_say"] { assert!(line(d, k).is_some(), "missing line {k}"); }
        // the path is in order and every step can be finished
        let path: Vec<&HintDef> = d.defs.iter().filter(|h| h.kind == HintKind::Path).collect();
        assert!(path.len() >= 9); for p in &path { assert!(p.done.is_some(), "{}", p.key.as_str()); }
    }
    #[test]
    fn lines_fill_their_words_or_stay_silent() {
        let w = World::fresh(WorldSettings::default(), &PlayerProfile::default());
        let mut words = Words::default(); words.set("target", "alder log".into());
        assert_eq!(fill(&w, "That's {target}. Hold {Dig}.", &words).as_deref(), Some("That's alder log. Hold {Dig}."));
        assert_eq!(fill(&w, "The {bank} is close.", &words), None);
        assert_eq!(compass(Vec3::ZERO, Vec3::new(0.0, 0.0, -10.0)), "north"); assert_eq!(compass(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0)), "east");
        assert_eq!(beside(0.0, Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0)), "to your right"); assert_eq!(beside(std::f32::consts::FRAC_PI_2, Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0)), "ahead of you");
    }
}

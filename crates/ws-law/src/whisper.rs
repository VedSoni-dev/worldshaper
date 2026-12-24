//! Whispers: the small surprises of the first minute and after. Never laws, never lasting, always about something you just did.
use crate::{book, deeds::Deed, inst, state::{Contrib, Who, DC_SEC, SUB_NONE}, LawState};
use serde::{Deserialize, Serialize};
use ws_types::{glam::Vec3, *};

pub struct WhisperDef { pub id: &'static str, pub verbs: &'static [Verb], pub count: u32, pub per_family: bool, pub title: &'static str, pub text: &'static str, pub icon: &'static str, /** ticks it stays live */ pub life: u64 }

/// `{s}` `{ss}` `{u}` `{uu}` as in law texts, `{au}` = the unit with its article, `{q}` = what was said.
pub const WHISPERS: &[WhisperDef] = &[
    WhisperDef { id: "leaf_shiver", verbs: &[Verb::Fell], count: 1, per_family: true, title: "The trees noticed", text: "You cut {au}. The trees next to it shivered. There is no wind.", icon: "leaf", life: 60 },
    WhisperDef { id: "herd_stare", verbs: &[Verb::Kill], count: 1, per_family: true, title: "The others saw that", text: "You killed {au}. Every other {u} nearby stopped to look at you, then left in a hurry.", icon: "eye", life: 62 },
    WhisperDef { id: "curious_builder", verbs: &[Verb::Place], count: 10, per_family: false, title: "Someone is watching you build", text: "You have put down ten blocks. Somebody in Wrenfold has started taking an interest.", icon: "hammer", life: 170 },
    WhisperDef { id: "echo_dig", verbs: &[Verb::Dig], count: 15, per_family: false, title: "Something knocked back", text: "You dug fifteen blocks. Three knocks answered from below. Probably nothing.", icon: "pick", life: 50 },
    WhisperDef { id: "first_word", verbs: &[Verb::Claim], count: 1, per_family: false, title: "Word is getting around", text: "You told a villager {q}. It is already being repeated, slightly wrong.", icon: "speech", life: 50 },
    WhisperDef { id: "ember_wink", verbs: &[Verb::Burn], count: 1, per_family: false, title: "The fire knows you", text: "You set {au} alight. The sparks drifted toward you, against the wind.", icon: "flame", life: 20 },
    WhisperDef { id: "follow_me", verbs: &[Verb::Feed], count: 1, per_family: true, title: "You have a follower", text: "You fed {au}. It has decided you are its favourite thing, at least for a minute.", icon: "heart", life: 2 },
    WhisperDef { id: "idle_bird", verbs: &[Verb::Idle], count: 1, per_family: false, title: "A bird landed on your head", text: "You stood still for so long that a small bird has landed on your head. It is singing. Move and it leaves.", icon: "bird", life: 3600 },
    WhisperDef { id: "craft_hum", verbs: &[Verb::Craft], count: 1, per_family: false, title: "It hummed", text: "You made {au}. It hummed for a second, as if pleased with itself.", icon: "spark", life: 2 },
    WhisperDef { id: "shut_doors", verbs: &[Verb::Hurt], count: 1, per_family: false, title: "Doors are closing", text: "You hit a villager. Every door in Wrenfold closed at the same moment, quite gently.", icon: "door", life: 2 },
    WhisperDef { id: "seed_lean", verbs: &[Verb::Plant], count: 1, per_family: false, title: "The grass leaned in", text: "You planted {au}. The grass around it leaned in to have a look.", icon: "sprout", life: 2 },
    WhisperDef { id: "gift_hum", verbs: &[Verb::Give], count: 1, per_family: false, title: "That went down well", text: "You gave away {au}. The villager has been humming ever since and does not seem to know it.", icon: "gift", life: 30 },
    WhisperDef { id: "spell_echo", verbs: &[Verb::Cast, Verb::Miscast], count: 1, per_family: false, title: "The air answered", text: "You cast {u}. The air said it back, quieter and slightly off-key.", icon: "wand", life: 20 },
    WhisperDef { id: "made_stare", verbs: &[Verb::Fuse, Verb::Describe], count: 1, per_family: true, title: "Everything looked", text: "You made {au}. Everything nearby turned to look at it. Even the grass.", icon: "star", life: 2 },
    WhisperDef { id: "long_walk", verbs: &[Verb::Walk], count: 4, per_family: false, title: "Something is following you", text: "You have walked a fair way. A small bird has followed you the whole time. It pretends otherwise when you look.", icon: "bird", life: 2 },
    WhisperDef { id: "watcher", verbs: &[], count: 0, per_family: false, title: "The valley has noticed you", text: "A small bird has been watching everything you do since you arrived. It seems to be keeping count.", icon: "eye", life: 2 },
];
const IDLE_BIRD: u8 = 7;
const WATCHER: u8 = 15;
const FIRED_CAP: usize = 256;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Live { pub def: u8, pub start: u64, pub who: EntityId, pub pos: BlockPos, pub what: Thing, pub quote: String, pub anchor: BlockPos }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pending { pub def: u8, pub what: Thing, pub pos: BlockPos, pub other: EntityId, pub quote: String, pub tick: u64 }
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct WhisperState { pub first_done: bool, pub last_dc: u64, pub last_tick: u64, pub fired: Vec<(u8, Thing)>, pub live: Vec<Live>, pub pending: Option<Pending> }
impl WhisperState {
    pub fn sanitize(&mut self) {
        self.fired.truncate(FIRED_CAP); self.fired.retain(|f| (f.0 as usize) < WHISPERS.len());
        self.live.truncate(2); self.live.retain(|l| (l.def as usize) < WHISPERS.len());
        if self.pending.as_ref().is_some_and(|p| p.def as usize >= WHISPERS.len()) { self.pending = None; }
    }
}

fn sym(s: &str) -> Sym { Sym::new(s) }
fn fx(ops: &mut Vec<Op>, at: BlockPos, fx: &str, sound: &str) { ops.push(Op::Fx { at, fx: sym(fx), color: 0, sound: sym(sound) }); }
fn retell(q: &str, seed: u64) -> String {
    let q = inst::cap_first(q.trim_matches('"'));
    match seed % 3 { 0 => format!("Did you hear? {q}. Roughly."), 1 => format!("They said: {q}. I think. There was wind."), _ => format!("{q}. That is what I heard, give or take a word.") }
}

impl LawState {
    /// A deed of yours may have earned a whisper. It fires on the next tick the pacing allows.
    pub(crate) fn whisper_offer(&mut self, d: &Deed, e: &Event) {
        if d.who != Who::You || self.core.whisper.pending.is_some() { return; }
        for (i, def) in WHISPERS.iter().enumerate() {
            if !def.verbs.contains(&d.verb) { continue; }
            let led = &self.core.ledger;
            let have = if def.per_family { led.cell(Who::You, d.verb, d.what).total } else { def.verbs.iter().map(|v| led.verb_total[*v as usize]).sum() };
            let fam = if def.per_family { d.what } else { Thing::default() };
            if have < def.count || self.core.whisper.fired.contains(&(i as u8, fam)) { continue; }
            let quote = if let EventKind::ClaimMade { text, .. } = &e.kind { format!("\"{}\"", text::clean(text, 80)) } else { String::new() };
            self.core.whisper.pending = Some(Pending { def: i as u8, what: d.what, pos: d.pos, other: d.other, quote, tick: e.tick });
            return;
        }
    }

    pub(crate) fn whisper_tick(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick();
        let ws = &mut self.core.whisper;
        if ws.pending.as_ref().is_some_and(|p| tick.saturating_sub(p.tick) > 600) { ws.pending = None; }
        let allowed = ws.live.len() < 2 && if ws.first_done { self.core.dc.saturating_sub(ws.last_dc) >= 90 * DC_SEC && tick.saturating_sub(ws.last_tick) >= 800 } else { tick >= 300 };
        if allowed && let Some(p) = ws.pending.take() {
            self.whisper_fire(p, w, ops);
        } else if !self.core.whisper.first_done {
            let deadline = (900u64 * 100 / self.core.speed.max(1) as u64).clamp(400, 1100);
            if tick >= deadline {
                // The whisper for what you did most, or a bird if you did nothing at all.
                let top = self.core.ledger.cells.iter().filter(|(k, _)| k.0 == Who::You).max_by_key(|(k, c)| (c.total as u64 * crate::deeds::base_pts(k.1) as u64, std::cmp::Reverse(k.2))).map(|(k, _)| (k.1, k.2));
                let pos = w.entity(EntityId::PLAYER).map(|i| BlockPos::from_vec(i.pos)).unwrap_or_default();
                let p = match top {
                    None => Pending { def: IDLE_BIRD, pos, tick, ..Pending::default() },
                    Some((verb, what)) => match WHISPERS.iter().position(|d| d.verbs.contains(&verb)) { Some(i) if i as u8 != IDLE_BIRD => Pending { def: i as u8, what, pos, tick, ..Pending::default() }, _ => Pending { def: WATCHER, pos, tick, ..Pending::default() } },
                };
                self.whisper_fire(p, w, ops);
            }
        }
        if self.core.whisper.live.is_empty() { return; }
        let mut live = std::mem::take(&mut self.core.whisper.live);
        live.retain(|l| !self.whisper_run(l, tick, w, ops));
        self.core.whisper.live = live;
    }

    fn whisper_fire(&mut self, p: Pending, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let Some(def) = WHISPERS.get(p.def as usize) else { return };
        let (tick, reg) = (w.tick(), w.registry());
        let mut n = inst::names(reg, p.what);
        let named = !n.u.is_empty();
        if !named { n = crate::state::Names { s: "thing".into(), ss: "things".into(), u: "thing".into(), uu: "things".into(), q: String::new() }; }
        let au = if named { inst::a(&n.u) } else { "something".to_string() };
        n.q = if p.quote.is_empty() { "something".into() } else { p.quote.clone() };
        let text = inst::fill(def.text, &n, false).replace("{au}", &au);
        let player = w.entity(EntityId::PLAYER).map(|i| BlockPos::from_vec(i.pos)).unwrap_or(p.pos);
        // A villager to do the walking over, repeating or humming, when the whisper needs one.
        let mut who = p.other;
        if matches!(def.id, "curious_builder" | "first_word") {
            let mut near = std::mem::take(&mut self.rt.scratch);
            w.near(p.pos.center(), 48.0, 8, &mut near);
            who = near.iter().find(|i| i.kind == Kinds::VILLAGER && i.id != p.other).map(|i| i.id).unwrap_or(EntityId::NONE);
            near.clear(); self.rt.scratch = near;
        }
        let verb = def.verbs.first().copied().unwrap_or(Verb::Discover);
        let cell = self.core.ledger.cell(Who::You, verb, p.what);
        let c = Contrib { who: Who::You, verb, what: p.what, sub: SUB_NONE, pts: 0, count: cell.total.max(def.count).max(1) };
        let line = if def.verbs.is_empty() { "You arrived.".to_string() } else { format!("You {}.", book::phrase(&c, &n, named, &p.quote, (0, 0), "")) };
        let cause = Cause { kind: book::cause_kind(&c), actor: "you".into(), actor_id: EntityId::PLAYER, line, at: p.pos, from: vec![], counts: if def.verbs.is_empty() { vec![] } else { vec![book::count_label(&c, &n, named)] }, thing: p.what.key.is_some().then_some(p.what) };
        self.push_entry(tick, EntryKind::Omen, def.title.to_string(), text.clone(), cause, None, 10);
        ops.push(Op::Toast { title: def.title.to_string(), text, icon: sym(def.icon) });
        let ws = &mut self.core.whisper;
        let fam = if def.per_family { p.what } else { Thing::default() };
        if ws.fired.len() >= FIRED_CAP { ws.fired.remove(0); }
        ws.fired.push((p.def, fam));
        ws.first_done = true; ws.last_dc = self.core.dc; ws.last_tick = tick;
        ws.live.push(Live { def: p.def, start: tick, who, pos: p.pos, what: p.what, quote: p.quote, anchor: player });
    }

    /// One tick of a live whisper. True when it is over.
    fn whisper_run(&mut self, l: &Live, tick: u64, w: &dyn WorldRead, ops: &mut Vec<Op>) -> bool {
        let Some(def) = WHISPERS.get(l.def as usize) else { return true };
        let dt = tick.saturating_sub(l.start);
        let player = w.entity(EntityId::PLAYER);
        let ppos = player.map(|i| BlockPos::from_vec(i.pos)).unwrap_or(l.anchor);
        let mut near = std::mem::take(&mut self.rt.scratch);
        let crowd = |at: BlockPos, r: f32, near: &mut Vec<EntityInfo>| { near.clear(); w.near(Vec3::new(at.x as f32, at.y as f32, at.z as f32), r, 12, near); };
        match def.id {
            "leaf_shiver" => if dt.is_multiple_of(20) {
                let o = [(2, 3, 1), (-3, 4, 2), (1, 5, -3)][(dt / 20).min(2) as usize];
                fx(ops, l.pos.offset(o.0, o.1, o.2), "leaves", "shiver");
                if dt == 0 { ops.push(Op::Emit(Box::new(Event { tick, pos: l.pos, actor: EntityId::NONE, kind: EventKind::SignalFired { signal: sym("leaf_shiver") } }))); }
            },
            "herd_stare" => if dt == 0 || dt == 60 {
                crowd(l.pos, 24.0, &mut near);
                for i in near.iter().filter(|i| i.species == l.what.key && i.kind == Kinds::CREATURE) {
                    ops.push(if dt == 0 { Op::Goal { who: i.id, goal: GoalKind::Idle, target: EntityId::PLAYER, at: ppos, ticks: 60, speed_pct: 0 } } else { Op::Goal { who: i.id, goal: GoalKind::Flee, target: EntityId::PLAYER, at: ppos, ticks: 240, speed_pct: 140 } });
                }
                if dt == 60 { fx(ops, l.pos, "dust", "step_grass"); }
            },
            "curious_builder" => if !l.who.is_none() {
                if dt == 0 { ops.push(Op::Goal { who: l.who, goal: GoalKind::Seek, target: EntityId::NONE, at: l.pos, ticks: 300, speed_pct: 100 }); }
                if dt == 160 { let uu = inst::names(w.registry(), l.what).uu; ops.push(Op::Speech { who: l.who, text: format!("Huh. {}. Bold choice.", inst::cap_first(if uu.is_empty() { "blocks" } else { &uu })), mood: Mood::Curiosity, reply: false }); }
            } else if dt == 0 { fx(ops, l.pos.up(), "glow_motes", "hover"); },
            "echo_dig" => if matches!(dt, 20 | 32 | 44) { fx(ops, l.pos.offset(0, -3, 0), "dust", "dig_stone"); },
            "first_word" => if dt == 40 && !l.who.is_none() { ops.push(Op::Speech { who: l.who, text: text::clean(&retell(&l.quote, l.start), limits::SAY_LEN), mood: Mood::Curiosity, reply: false }); },
            "ember_wink" => if matches!(dt, 0 | 8 | 16) {
                let k = (dt / 8 + 1) as i32;
                fx(ops, BlockPos::new(l.pos.x + (ppos.x - l.pos.x) * k / 4, l.pos.y + 1, l.pos.z + (ppos.z - l.pos.z) * k / 4), "spark", "fire");
            },
            "follow_me" => if dt == 0 && !l.who.is_none() { ops.push(Op::Goal { who: l.who, goal: GoalKind::Follow, target: EntityId::PLAYER, at: ppos, ticks: 1200, speed_pct: 100 }); fx(ops, l.pos.up(), "hearts", "squeak"); },
            "idle_bird" | "long_walk" | "watcher" => {
                if dt == 0 {
                    let sy = self.rt.cp.sy;
                    if let Some(bird) = w.registry().species.iter().filter(|s| s.tags.contains(&sy.bird)).min_by_key(|s| (s.props.get(Prop::Size), s.key)) { ops.push(Op::Spawn { species: bird.key, at: ppos.offset(0, 2, 0), count: 1, r: 2 }); }
                    fx(ops, ppos.offset(0, 2, 0), "petals", "chirp");
                }
                if def.id == "idle_bird" {
                    if dt > 0 && dt.is_multiple_of(80) { fx(ops, ppos.offset(0, 2, 0), "glow_motes", "bird"); }
                    if ppos.dist2(l.anchor) > 4 { near.clear(); self.rt.scratch = near; return true; }
                }
            }
            "craft_hum" => if dt == 0 { fx(ops, ppos.up(), "glow_motes", "hum"); },
            "shut_doors" => if dt == 0 {
                crowd(ppos, 32.0, &mut near);
                for i in near.iter().filter(|i| i.kind == Kinds::VILLAGER).take(8) {
                    ops.push(Op::Goal { who: i.id, goal: GoalKind::Flee, target: EntityId::PLAYER, at: ppos, ticks: 120, speed_pct: 120 });
                    ops.push(Op::SetMood { who: i.id, mood: Mood::Fear, strength: 60 });
                }
                fx(ops, ppos, "dust", "close");
            },
            "seed_lean" => if dt == 0 { fx(ops, l.pos.up(), "petals", "shiver"); },
            "gift_hum" => if !l.who.is_none() {
                if dt == 0 { ops.push(Op::SetMood { who: l.who, mood: Mood::Joy, strength: 70 }); }
                if dt == 20 { ops.push(Op::Speech { who: l.who, text: "Hm hm hmm. Oh! Sorry. Was I humming?".into(), mood: Mood::Joy, reply: false }); }
            },
            "spell_echo" => if dt == 15 { fx(ops, l.pos.up(), "fizzle", "cast"); },
            "made_stare" if dt == 0 => {
                crowd(l.pos, 16.0, &mut near);
                for i in near.iter().filter(|i| i.id != EntityId::PLAYER).take(8) { ops.push(Op::Goal { who: i.id, goal: GoalKind::Idle, target: EntityId::NONE, at: l.pos, ticks: 80, speed_pct: 0 }); }
                fx(ops, l.pos.up(), "stars", "shiver");
            }
            _ => {}
        }
        near.clear(); self.rt.scratch = near;
        dt >= def.life
    }
}

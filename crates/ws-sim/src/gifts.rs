//! OWNER: gifts agent (docs/GIFTS.md, notes in docs/build/gifts.md). How survival players earn powers, and the
//! one rule that holds for everything they make: nothing from nothing. Creative skips every check in here.
//! The lead calls the functions marked "called by the lead"; everything else is offered for the call sites listed
//! under "sim:" in docs/INTEGRATION.md.
use crate::world::World;
use ws_create::worth::{self, Offer, Quote};
use ws_types::*;

#[path = "gifts_core.rs"] pub mod state;
#[path = "gifts_words.rs"] pub mod words;
#[cfg(test)] #[path = "gifts_tests.rs"] mod tests;
pub use state::{data, GiftState};
use state::{Grant, SAMPLE};

/// Ticks between two laws written by word (six Classic days).
pub const LAW_REST: u64 = 6 * DAY_TICKS;
pub const LAW_WONDER: u16 = 12;
/// How far one `NudgeLaw` moves a law's strength, and what it costs.
pub const NUDGE: u8 = 10; pub const NUDGE_WONDER: u16 = 2;
/// Blocks a raised building may have at Raising 1, 2, 3.
pub const RAISE_BLOCKS: [u32; 3] = [160, 700, u32::MAX];

// ---------------------------------------------------------------- may / price / spend

/// True when nothing in this file applies: Creative has every power and pays for nothing.
pub fn free(w: &World) -> bool { w.settings.mode == GameMode::Creative }
/// Called by the lead wherever a power is used. 3 in Creative and when the world option gives powers from the
/// start, 0 when the option is None, else what was earned (and what laws in force add or take).
pub fn level(w: &World, g: Gift) -> u8 {
    if free(w) { return 3; }
    match w.settings.powers { Powers::Given => 3, Powers::None => 0, Powers::Earned => w.gifts.level(g) }
}
pub fn may(w: &World, g: Gift, lv: u8) -> bool { level(w, g) >= lv }
/// Called by the lead for the HUD jar. Creative shows no jar.
pub fn wonder(w: &World) -> u16 { if free(w) { 0 } else { w.gifts.wonder } }
/// Take Wonder. Always true in Creative; false, with nothing taken, when the jar holds less.
pub fn spend(w: &mut World, n: u16) -> bool { if free(w) || n == 0 { return true; } let ok = w.gifts.spend(n); if ok { touch(w); } ok }
/// Give back Wonder taken for a making that was cancelled.
pub fn refund(w: &mut World, n: u16) { if !free(w) && n > 0 { w.gifts.refund(n); touch(w); } }
fn touch(w: &mut World) { w.gifts_sig = w.gifts.sig(); w.hud_dirty = true; }
fn pile(offered: &[ItemStack]) -> Vec<(Thing, u16)> { offered.iter().filter(|s| !s.is_empty()).map(|s| (s.thing, s.count)).collect() }
fn copies(c: &Creation) -> u16 { if matches!(c, Creation::Block(_)) { 4 } else { 1 } }

/// What a making would cost and how it would come out, without doing it. Creative: free and as asked.
pub fn price(w: &World, c: &Creation, fused: bool, offered: &[ItemStack]) -> Result<Quote, String> {
    if free(w) { return Ok(Quote { count: copies(c), pct: 100, ..Default::default() }); }
    let p = pile(offered);
    worth::quote(c, &Offer { things: &p, wonder: w.gifts.wonder, fused, known: w.reg.exists(c.thing()), max_count: copies(c) }, &w.reg)
}
/// Called by the lead before a survival creation starts forming, for call sites that cannot take a changed
/// draft: all or nothing. Takes the Wonder. Err = refused, with the line to show. Prefer `settle`.
pub fn offer(w: &mut World, c: &Creation, offered: &[ItemStack]) -> Result<(), String> {
    if free(w) { return Ok(()); }
    let fused = !offered.is_empty(); let p = pile(offered); let reg = w.reg.clone();
    let mut draft = c.clone();
    let q = worth::settle(&mut draft, &Offer { things: &p, wonder: w.gifts.wonder, fused, known: reg.exists(c.thing()), max_count: copies(c) }, &reg)?;
    // this door hands out the lead's own count (four blocks), so it charges for that many of the thing as asked
    let need = worth::of_creation(c, &reg).times(copies(c) as u32); let have = worth::of_pile(&p, &reg);
    let fee = if reg.exists(c.thing()) { 0 } else if fused { worth::FEE_FUSE as u32 } else { worth::FEE_DESCRIBE as u32 };
    let cost = (q.wonder as u32).max(fee + worth::wonder_gap(need, have));
    if draft != *c || q.pct < 100 || cost > w.gifts.wonder as u32 {
        return Err(q.notes.first().cloned().unwrap_or_else(|| format!("{} wants {} Wonder on top of what you offered, and your jar holds {}.", c.name(), cost, w.gifts.wonder)));
    }
    spend(w, cost as u16);
    Ok(())
}
/// The full door: price the draft against what is offered, shrink it to what was paid for when that falls short,
/// take the Wonder and say why on the page. Returns how many copies to form. Err = refused, with the line.
/// Describing with nothing offered puts what the player holds on the table (never a tool, weapon or armour);
/// those stacks are taken here. Fusion inputs stay the caller's to take.
pub fn settle(w: &mut World, made: &mut ws_create::Made, fused: bool, offered: &[ItemStack]) -> Result<u16, String> { settle_parts(w, made, &mut [], fused, offered) }
/// `settle` for a sentence that invents other things on the way (`ws_create::describe_parts`). The parts are
/// priced with the main thing and may come back marked down; register them as they come back. Without this, a
/// rule that hands out a thing the world does not hold yet is simply left out.
pub fn settle_parts(w: &mut World, made: &mut ws_create::Made, parts: &mut [Creation], fused: bool, offered: &[ItemStack]) -> Result<u16, String> {
    if free(w) { return Ok(copies(&made.creation)); }
    let reg = w.reg.clone(); let mut p = pile(offered); let mut held: Option<(u8, u16)> = None;
    if !fused && p.is_empty() && let Some(st) = w.inv.get(w.player.selected) {
        let plain = st.thing.kind == ThingKind::Block || reg.item(st.thing.key).is_some_and(|d| !matches!(d.role, ItemRole::Tool | ItemRole::Weapon | ItemRole::Armor | ItemRole::Bow | ItemRole::Shield | ItemRole::Focus | ItemRole::Book | ItemRole::Bucket));
        let (one, want) = (worth::of_thing(st.thing, &reg), worth::of_creation(&made.creation, &reg));
        if plain && one.total > 0 { let n = (want.total.div_ceil(one.total)).max(want.value.div_ceil(one.value.max(1))).clamp(1, st.count as u32) as u16; held = Some((w.player.selected, n)); p.push((st.thing, n)); }
    }
    let o = Offer { things: &p, wonder: w.gifts.wonder, fused, known: reg.exists(made.creation.thing()), max_count: copies(&made.creation) };
    let q = worth::settle_with(&mut made.creation, parts, &o, &reg)?;
    spend(w, q.wonder);
    if let Some((slot, n)) = held { w.inv.take_slot(slot, n); w.hud_dirty = true; }
    if let Some(first) = q.notes.first() { w.render.push(RenderEvent::Toast { title: if q.pct < 100 { "Not quite".into() } else { made.creation.name().to_string() }, text: first.clone(), icon: sym!("stars"), entry: EntryId(0) }); }
    for n in q.notes { made.notes.push(n); }
    Ok(q.count.max(1))
}
/// An AI answer for a forming draft may restyle it, never enrich it. True when it had to be cut back.
pub fn enrich_cap(w: &World, paid_for: &Creation, refined: &mut Creation) -> bool { !free(w) && worth::clamp_to(refined, worth::of_creation(paid_for, &w.reg), &w.reg) }
/// The sentence as the world hears it: words for things never met become their closest known cousin, with a
/// note for each. Creative hears everything as typed.
pub fn hear(w: &World, words: &str) -> (String, Vec<String>) { if free(w) { (words.to_string(), Vec::new()) } else { words::hear(words, &w.gifts, &w.reg, data()) } }
/// What a turning spell may make of `from` when it reaches for `want`, and why it fell short.
pub fn transmute(w: &World, from: Thing, want: Thing) -> (Thing, Option<String>) { if free(w) { (want, None) } else { worth::transmute(from, want, &w.reg) } }
/// What taking a thing apart gives back.
pub fn dismantle(w: &World, t: Thing) -> Vec<(Thing, u16)> { worth::dismantle(t, &w.reg) }

// ---------------------------------------------------------------- every command that uses a power

const LADDER: [WeatherKind; 4] = [WeatherKind::Clear, WeatherKind::Cloudy, WeatherKind::Rain, WeatherKind::Storm];
/// Weathering level a change of weather needs: 1 for one step milder or wilder than now, 2 for anything else.
pub fn weather_needs(now: WeatherKind, want: WeatherKind) -> u8 {
    match (LADDER.iter().position(|k| *k == now), LADDER.iter().position(|k| *k == want)) { (Some(a), Some(b)) if a.abs_diff(b) <= 1 => 1, _ => 2 }
}
/// The gift and level a command needs right now in Survival and Peaceful. None = no power involved.
pub fn needs(w: &World, c: &Command) -> Option<(Gift, u8)> {
    match c {
        Command::Fuse { .. } => Some((Gift::Joining, 1)), Command::Describe { .. } => Some((Gift::Imagining, 1)),
        Command::Cast { .. } => Some((Gift::Spellcraft, 1)), Command::LearnSpell { .. } => Some((Gift::Spellcraft, 2)),
        Command::PlaceBuilding { .. } => Some((Gift::Raising, 1)),
        Command::SetFly(true) if w.player.eff.get(Prop::Flying) == 0 => Some((Gift::Lightness, 3)),
        Command::SetWeather(k) => Some((Gift::Weathering, weather_needs(w.time.weather, *k))), Command::SetTime(_) => Some((Gift::Weathering, 3)),
        Command::WriteLaw { .. } => Some((Gift::Lawspeaking, 3)), Command::NudgeLaw { .. } => Some((Gift::Lawspeaking, 2)),
        // what was crafted comes apart by hand; what was imagined or fused has to be let go of the way it was made
        Command::Dismantle { slot } if w.inv.get(*slot).is_some_and(|s| w.creations.iter().any(|c| c.1.thing() == s.thing)) => Some((Gift::Joining, 1)),
        _ => None,
    }
}
/// One check for any command: Ok in Creative, else the gift it needs at the level it needs, by the world's
/// `powers` option. Err carries the line to show. `CreativeGive` is refused outside Creative.
pub fn allow(w: &World, c: &Command) -> Result<(), String> {
    if free(w) { return Ok(()); }
    if matches!(c, Command::CreativeGive { .. }) { return Err("That is for Creative worlds. Here, things are found, made or earned.".into()); }
    if let Some((g, lv)) = needs(w, c) && level(w, g) < lv { return Err(hint(w, g, lv)); }
    match c {
        Command::WriteLaw { .. } => law_ready(w),
        Command::SetTime(t) => { let (now, day) = (w.time.clock as u64, w.settings.ticks_per_day()); let ahead = (*t as u64 + day - now % day) % day; if ahead <= day / 8 { Ok(()) } else { Err("You can hurry the sun a little, an eighth of a day at most. It does not take orders.".into()) } }
        _ => Ok(()),
    }
}
fn law_ready(w: &World) -> Result<(), String> {
    let g = &w.gifts;
    if g.law_written > 0 && w.tick < g.law_written + LAW_REST { let days = (g.law_written + LAW_REST - w.tick).div_ceil(DAY_TICKS); return Err(format!("The world is still digesting your last law. It will hear another in {days} day{}.", if days == 1 { "" } else { "s" })); }
    if g.wonder < LAW_WONDER { return Err(format!("Writing a law costs {LAW_WONDER} Wonder, and your jar holds {}.", g.wonder)); }
    Ok(())
}
/// Call when a written law is about to be proposed: checks the gift, the rest between laws and the Wonder, then
/// takes the Wonder and starts the rest. Creative: always Ok, nothing taken.
pub fn write_law(w: &mut World) -> Result<(), String> {
    if free(w) { return Ok(()); }
    if level(w, Gift::Lawspeaking) < 3 { return Err(hint(w, Gift::Lawspeaking, 3)); }
    law_ready(w)?; spend(w, LAW_WONDER); w.gifts.law_written = w.tick.max(1); Ok(())
}
/// Wonder a cast costs on top of its sway (strong spells only). Err when the gift or the Wonder is missing.
pub fn cast_price(w: &World, s: &SpellDef) -> Result<u16, String> {
    if free(w) { return Ok(0); }
    if level(w, Gift::Spellcraft) < 1 { return Err(hint(w, Gift::Spellcraft, 1)); }
    let n = worth::spell_wonder(s);
    if n > w.gifts.wonder { Err(format!("{} is strong magic: {n} Wonder a cast, and your jar holds {}.", s.name, w.gifts.wonder)) } else { Ok(n) }
}
/// Raising a described or saved building: checks the gift and its size limit, then takes every block of its
/// bill from the pack. Err lists what is missing; nothing is taken then. Creative: Ok, nothing taken.
pub fn raise(w: &mut World, key: Sym) -> Result<(), String> {
    if free(w) { return Ok(()); }
    let lv = level(w, Gift::Raising); if lv < 1 { return Err(hint(w, Gift::Raising, 1)); }
    let reg = w.reg.clone(); let Some(def) = reg.structure(key) else { return Err("There is no such plan in this world.".into()) };
    let bill = worth::bill(def, &reg); let total: u32 = bill.iter().map(|b| b.1).sum();
    if total > RAISE_BLOCKS[lv as usize - 1] { return Err(format!("{} is {total} blocks. Your gift lifts {} at a time for now.", def.name, RAISE_BLOCKS[lv as usize - 1])); }
    let short: Vec<String> = bill.iter().filter(|(t, n)| w.inv.count(*t) < *n).take(3).map(|(t, n)| format!("{} more {}", n - w.inv.count(*t), reg.name(*t).to_lowercase())).collect();
    if !short.is_empty() { return Err(format!("{} raises itself, but not from nothing. It still wants {}.", def.name, short.join(", "))); }
    for (t, n) in bill { w.inv.take(t, n); }
    w.hud_dirty = true; Ok(())
}
/// `Command::NudgeLaw`: lean on one active law, ten points of strength up or down. ws-law takes the change up within
/// moments. Locked laws do not move, and no law can be nudged below 20 (undoing one is `LawStatus`) or above 100.
pub fn nudge_law(w: &mut World, id: LawId, up: bool) {
    let Some(i) = w.law.laws.iter().position(|l| l.id == id && matches!(l.status, LawStatus::Active | LawStatus::Locked)) else { crate::inventory::deny(w, "That law is not in force."); return };
    if w.law.laws[i].status == LawStatus::Locked { crate::inventory::deny(w, "It is locked. Nothing moves it, not even you."); return; }
    let (old, name) = (w.law.laws[i].strength, w.law.laws[i].name.clone());
    let new = if up { old.saturating_add(NUDGE).min(100) } else { old.saturating_sub(NUDGE).max(old.min(20)) };
    if new == old { crate::inventory::deny(w, if up { "It is as strong as a law can be." } else { "It is barely there already. You could undo it instead." }); return; }
    if !spend(w, NUDGE_WONDER) { crate::inventory::deny(w, &format!("Leaning on a law costs {NUDGE_WONDER} Wonder, and your jar holds {}.", w.gifts.wonder)); return; }
    w.law.laws[i].strength = new;
    let at = BlockPos::from_vec(w.player.pos); let text = format!("You leaned on \"{name}\": {old} went to {new} of 100.");
    w.law.record(HistoryEntry { tick: w.tick, kind: EntryKind::Reverted, title: format!("{name}, {}", if up { "louder" } else { "quieter" }), text: text.clone(), cause: Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: text.clone(), at, ..Default::default() }, law: Some(id), weight: 25, ..Default::default() });
    w.emit(at, EntityId::PLAYER, EventKind::LawChanged { law: id, status: LawStatus::Active });
    w.render.push(RenderEvent::Ripple { at: w.player.pos, color: if up { 0xF2E3A0 } else { 0x9FB4C8 } });
    w.toast(&name, &text, sym!("page")); w.hud_dirty = true;
}
/// `Command::Dismantle`: one of what lies in a slot comes apart into what it was made of, at a loss.
pub fn take_apart(w: &mut World, slot: u8) {
    let Some(st) = w.inv.get(slot).filter(|s| !s.is_empty()).cloned() else { return };
    let parts = dismantle(w, st.thing); let name = w.reg.name(st.thing).to_string();
    if parts.is_empty() { crate::inventory::deny(w, "Nothing useful would be left of it."); return; }
    w.inv.take_slot(slot, 1);
    let got: Vec<String> = parts.iter().map(|(t, n)| format!("{n} {}", w.reg.name(*t).to_lowercase())).collect();
    for (t, n) in parts { w.give(EntityId::PLAYER, t, n); }
    let p = w.player.eye_pos() + w.player.look(); w.fx(p, sym!("crumble"), 0, 10); w.sound(p, sym!("break_wood"), 0.7, 0.9);
    w.toast(&name, &format!("Taken apart: {}.", got.join(", ")), sym!("page")); w.hud_dirty = true;
}
/// Percent added to how much villagers believe the player (Voice 1, 2, 3), and how far it reaches:
/// 1 = whoever is spoken to, 2 = everyone in earshot, 3 = the whole village.
pub fn voice(w: &World) -> (u8, u8) { let lv = level(w, Gift::Voice); ([0, 15, 30, 45][lv as usize], lv) }
/// Lawspeaking: 1 shows forming laws clearly, 2 lets one be strengthened or weakened, 3 writes one.
pub fn law_sight(w: &World) -> u8 { level(w, Gift::Lawspeaking) }
/// Kinship 2: animals the player made obey them.
pub fn obeys(w: &World, species: Sym) -> bool { level(w, Gift::Kinship) >= 2 && w.reg.species(species).is_some_and(|d| matches!(d.origin, Origin::Player { .. })) }
/// A gift given up to a villager or lost in a bargain. Enters the history book; returns the levels lost.
pub fn give_up(w: &mut World, g: Gift, to: EntityId, why: &str) -> u8 {
    let n = w.gifts.lose(g, 1); if n == 0 { return 0; }
    let at = BlockPos::from_vec(w.player.pos);
    let text = if why.is_empty() { format!("You gave up a part of {}. It can be earned again, but never the same way twice.", g.label()) } else { why.to_string() };
    w.ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick, kind: EntryKind::Legend, title: format!("{} given away", g.label()), text: text.clone(), cause: Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: text.clone(), at, ..Default::default() }, weight: 50, ..Default::default() })));
    w.ops.push(Op::Toast { title: format!("{} fades", g.label()), text, icon: sym!("stars") });
    if !to.is_none() { w.ops.push(Op::SetMood { who: to, mood: Mood::Awe, strength: 70 }); }
    touch(w); n
}

// ---------------------------------------------------------------- the HUD

/// Called by the lead when the HUD is rebuilt. Empty unless powers are being earned: Creative has no unlock UI.
pub fn views(w: &World) -> Vec<GiftView> {
    if free(w) || w.settings.powers != Powers::Earned { return Vec::new(); }
    let d = data(); let g = &w.gifts;
    Gift::ALL.iter().map(|&gift| {
        let lv = g.level(gift); let next = g.next(gift, d);
        GiftView { gift, level: lv, pct: if g.levels[gift as usize] >= 3 { 100 } else { next.map_or(0, |n| n.1) }, can: if lv > 0 { d.can[gift as usize][lv as usize - 1].clone() } else { String::new() }, hint: next.map(|n| n.0.hint.clone()).unwrap_or_default() }
    }).collect()
}
/// Called by the lead: one line for the toast when a survival player tries a power they have not earned
/// (`need` = the level that would allow it). It names the way toward it, never a checklist.
pub fn hint(w: &World, g: Gift, need: u8) -> String {
    let d = data(); let what = d.can[g as usize][need.clamp(1, 3) as usize - 1].trim_end_matches('.').to_lowercase();
    if w.settings.powers == Powers::None { return format!("This world was made without gifts: nobody here can {what}."); }
    let st = &w.gifts; let have = st.level(g);
    let way = st.next(g, d).map(|n| n.0.hint.as_str()).unwrap_or("There is no way left that you have not already walked.");
    if st.levels[g as usize] > have { format!("A law in force is sitting on your {}. Until it lifts you cannot {what}.", g.label()) }
    else if have + 1 >= need { format!("You cannot {what} yet. {way}") } else { format!("To {what} takes {} grown further than yours. {way}", g.label()) }
}

// ---------------------------------------------------------------- the tick

fn roman(n: u8) -> &'static str { ["", "I", "II", "III"][n.min(3) as usize] }
/// The small scene a gift arrives in: light, a line in the history book, and whoever is near has something to say.
fn scene(g: Grant, w: &dyn WorldRead, me: glam::Vec3, near: &[EntityInfo], ops: &mut Vec<Op>) {
    let d = data(); let p = &d.paths[g.path]; let at = BlockPos::from_vec(me); let color = if p.color != 0 { p.color } else { 0xF2E3A0 };
    let title = format!("{} {}", g.gift.label(), roman(g.level)); let can = d.can[g.gift as usize][g.level as usize - 1].clone();
    ops.push(Op::Ripple { at, color });
    ops.push(Op::Fx { at: at.up(), fx: if p.fx.is_some() { p.fx } else { sym!("glow_motes") }, color, sound: if p.sound.is_some() { p.sound } else { sym!("levelup") } });
    ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: EntryKind::Miracle, title: p.title.clone(), text: format!("{} {can}", p.text),
        cause: Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: p.text.clone(), at, counts: p.needs.iter().filter_map(|n| if let state::Need::Count(c, k) = n { Some((c.as_str().replace('_', " "), *k)) } else { None }).collect(), ..Default::default() }, weight: 55 + 15 * g.level, ..Default::default() })));
    ops.push(Op::Toast { title, text: format!("{} {can}", p.title), icon: sym!("stars") });
    ops.push(Op::Emit(Box::new(Event { tick: w.tick(), pos: at, actor: EntityId::PLAYER, kind: EventKind::GiftEarned { gift: g.gift, level: g.level, how: p.text.clone() } })));
    for (i, v) in near.iter().filter(|e| e.kind == Kinds::VILLAGER).take(2).enumerate() {
        ops.push(Op::SetMood { who: v.id, mood: Mood::Awe, strength: 70 });
        if let Some(line) = p.says.get(i % p.says.len().max(1)) { ops.push(Op::Speech { who: v.id, text: line.clone(), mood: Mood::Awe, reply: false }); }
    }
}
/// Called by the lead once per tick, after the rule engine. Reads last tick's events (each exactly once), looks
/// around once a second, counts, pays Wonder for firsts and grants at most one level.
pub fn step(w: &mut World) {
    let d = data(); let mut g = std::mem::take(&mut w.gifts);
    g.played += 1;
    let me = BlockPos::from_vec(w.player.pos); let before = g.levels;
    for ev in w.last_events() { g.observe(ev, &*w, me, d); }
    let mut ops: Vec<Op> = Vec::new();
    for &gift in Gift::ALL { if g.levels[gift as usize] < before[gift as usize] {
        let text = format!("{} slipped from you. It can be earned again, but never the same way twice.", gift.label());
        ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick, kind: EntryKind::Legend, title: format!("{} lost", gift.label()), text: text.clone(), cause: Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: text.clone(), at: me, ..Default::default() }, weight: 50, ..Default::default() })));
        ops.push(Op::Toast { title: format!("{} fades", gift.label()), text, icon: sym!("stars") });
    } }
    if w.tick.is_multiple_of(SAMPLE) && !w.player.dead {
        let mut seen = std::mem::take(&mut g.seen); seen.clear();
        let mut look = |p: BlockPos| { let c = w.get_cell(p); if !c.is_air() { let t = Thing::block(w.reg.block(c.block()).key); if !seen.iter().any(|s: &(Thing, bool)| s.0 == t) { seen.push((t, false)); } } };
        look(me.down()); look(me); if let Some((t, _)) = w.player.target { look(t); }
        for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2), (4, 4), (-4, 4), (4, -4), (-4, -4)] { for dy in -1..=1 { look(BlockPos::new(me.x + dx, me.y + dy, me.z + dz)); } }
        for s in w.inv.slots.iter().filter(|s| !s.is_empty()) { if !seen.iter().any(|x| x.0 == s.thing && x.1) { seen.push((s.thing, true)); } }
        g.sample(&*w, w.player.pos, &seen, d);
        g.seen = seen;
        if !free(w) && w.settings.powers == Powers::Earned {
            if let Some(grant) = g.advance(w.tick, d) { scene(grant, &*w, w.player.pos, &g.scratch, &mut ops); }
            else if let Some(v) = g.scratch.iter().find(|e| e.kind == Kinds::VILLAGER && e.pos.distance(w.player.pos) <= 10.0).map(|e| e.id) && let Some(line) = g.gossip_line(w.tick, d) { ops.push(Op::Speech { who: v, text: line.to_string(), mood: Mood::Curiosity, reply: false }); }
        }
        let sig = g.sig(); if sig != w.gifts_sig { w.gifts_sig = sig; w.hud_dirty = true; }
    }
    if !ops.is_empty() { w.ops.append(&mut ops); }
    w.gifts = g;
}

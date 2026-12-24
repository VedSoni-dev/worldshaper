//! The Director's own small deed summary, built from the tick's Events. No raw deed list: decayed tallies per region and
//! channel, a few rows about species, people, beliefs and creations, and dated milestones ("marks").
use super::defs::Channel;
use serde::{Deserialize, Serialize};
use ws_types::*;

pub const CH: usize = 12;
/// Tally that reads as pressure 100. Neglect is ticks / 720 and has no tally.
pub const FULL: [u32; CH] = [30, 120, 600, 400, 80, 12, 10, 10, 8, 40, 100, 3000];
/// Drama weight of one unit, for the per-beat deed bonus.
const MAG: [u32; CH] = [25, 3, 1, 1, 3, 25, 30, 25, 50, 5, 0, 0];
pub const MAX_ROWS: usize = 32;
const DECAY_EVERY: u64 = 600;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Row {
    pub region: RegionId,
    /// Decayed, in sixteenths.
    pub tally: [u32; CH], pub total: [u32; CH],
    /// Most common target per channel (majority vote) and where the last deed was.
    pub what: [Sym; CH], pub what_w: [u16; CH], pub at: [BlockPos; CH], pub first: [u64; CH], pub last: [u64; CH],
    pub visit: u64, pub touched: u64, pub kills: u32,
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct SpeciesRow { pub species: Sym, pub kills: u32, pub total: u32, pub last_kill: u64, pub region: RegionId, pub at: BlockPos, pub fed: u16 }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Person { pub id: EntityId, pub key: Sym, /** Known only for strangers the Director brought. */ pub name: String, pub gifts: u16, pub trades: u16, pub robbed: u8, pub hurt: u8, pub grudge: u8, pub said: u16, pub at: BlockPos, pub last: u64 }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct BeliefRow { pub topic: Sym, pub text: String, pub holders: u8, pub of: u8, pub contradicted: bool, pub tick: u64, pub at: BlockPos, /** the player said it first */ pub yours: bool }
/// A dated fact other templates can lean on: "predator_scarce", "death_site", "feud_settled"...
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Mark { pub tag: Sym, pub tick: u64, /** Extra age, for things that happened before tick 0. */ pub bias: u32, pub at: BlockPos, pub what: Sym, pub n: u32, pub entry: Option<EntryId>, pub label: String }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct MadeThing { pub thing: Thing, pub born: u64, pub seen: u64, pub at: BlockPos }

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Deeds {
    pub rows: Vec<Row>, pub species: ArrayVec<SpeciesRow, 24>, pub people: ArrayVec<Person, 24>, pub beliefs: ArrayVec<BeliefRow, 8>, pub marks: ArrayVec<Mark, 40>, pub made: ArrayVec<MadeThing, 12>,
    /// Lifetime count per verb, and counts for a few (verb, word) pairs.
    pub verbs: [u32; 32], pub keyed: ArrayVec<(Verb, Sym, u32), 96>, pub crops: ArrayVec<(Sym, u32), 8>, pub law_births: ArrayVec<u64, 8>,
    /// Deed magnitude since the last beat.
    pub new_mag: u32, pub last_decay: u64, pub last_death: Option<u64>, pub last_hurt: u64, pub last_deed: u64, pub keepsake: Thing, pub lost: bool,
}

fn has(tags: &[Sym], t: Sym) -> bool { tags.contains(&t) }
/// Tags worth counting per verb, so templates can ask "ten birds killed" or "a machine built" without knowing keys.
const WATCH: &[&str] = &["ore", "crystal", "flower", "fungus", "ice", "deep", "machine", "banner", "market", "glass", "garden", "light", "magic", "metal", "furniture", "sign",
    "predator", "prey", "giant", "spirit", "dark", "undead", "bird", "fish", "insect", "livestock", "pet", "mount", "grazer", "scavenger",
    "curse", "heal", "repel", "long", "wide", "trap", "instrument", "weapon", "treasure", "trinket", "food", "tool", "scarecrow", "roof", "crop", "trunk", "soil", "stone", "fuel", "seed", "meat", "cloth"];
/// Kinds of places worth remembering once found.
const PLACES: &[&str] = &["tomb", "bones", "wreck", "sacred", "ruin", "camp", "tower", "magic", "maze", "mill", "bridge", "garden", "dungeon", "home"];

impl Deeds {
    pub fn row(&self, r: RegionId) -> Option<&Row> { self.rows.iter().find(|x| x.region == r) }
    fn row_mut(&mut self, r: RegionId, tick: u64) -> &mut Row {
        let i = match self.rows.iter().position(|x| x.region == r) { Some(i) => i, None => {
            if self.rows.len() >= MAX_ROWS { let old = self.rows.iter().enumerate().min_by_key(|(_, x)| x.touched).map(|(i, _)| i).unwrap_or(0); self.rows.swap_remove(old); }
            self.rows.push(Row { region: r, visit: tick, ..Default::default() }); self.rows.len() - 1 } };
        let row = &mut self.rows[i]; row.touched = tick; row
    }
    pub fn add(&mut self, ch: Channel, pos: BlockPos, n: u32, what: Sym, tick: u64) {
        let c = ch.ix(); let row = self.row_mut(RegionId::of(pos), tick);
        row.tally[c] = row.tally[c].saturating_add(n * 16); row.total[c] = row.total[c].saturating_add(n); row.at[c] = pos; row.last[c] = tick; if row.first[c] == 0 { row.first[c] = tick.max(1); }
        if what.is_some() { if row.what[c] == what { row.what_w[c] = row.what_w[c].saturating_add(n.min(1000) as u16); } else if row.what_w[c] as u32 <= n { row.what[c] = what; row.what_w[c] = n.min(1000) as u16; } else { row.what_w[c] -= n as u16; } }
        self.new_mag = self.new_mag.saturating_add(n * MAG[c]); self.last_deed = tick;
    }
    pub fn pressure(row: &Row, ch: Channel, tick: u64) -> u8 {
        let c = ch.ix();
        if ch == Channel::Neglect { return if row.total[Channel::Build.ix()] + row.total[Channel::Farm.ix()] * 4 + row.total[Channel::Kind.ix()] * 10 >= 20 { (tick.saturating_sub(row.visit) / 720).min(100) as u8 } else { 0 }; }
        ((row.tally[c] / 16) * 100 / FULL[c]).min(100) as u8
    }
    /// Count a deed against every watched tag of the thing it was done to.
    fn tagged(&mut self, v: Verb, tags: &[Sym], n: u32) { for t in tags { if WATCH.contains(&t.as_str()) { self.key_add(v, *t, n); } } }
    fn verb(&mut self, v: Verb, n: u32) { let i = v as usize; if i < 32 { self.verbs[i] = self.verbs[i].saturating_add(n); } }
    pub fn key_add(&mut self, v: Verb, what: Sym, n: u32) {
        if let Some(k) = self.keyed.iter_mut().find(|k| k.0 == v && k.1 == what) { k.2 = k.2.saturating_add(n); return; }
        if self.keyed.is_full() { let i = self.keyed.iter().enumerate().min_by_key(|(_, k)| k.2).map(|(i, _)| i).unwrap_or(0); self.keyed.swap_remove(i); }
        self.keyed.push((v, what, n));
    }
    /// `what` empty = the verb's lifetime count.
    pub fn tally(&self, v: Verb, what: Sym) -> u32 { if what.is_none() { self.verbs.get(v as usize).copied().unwrap_or(0) } else { self.keyed.iter().find(|k| k.0 == v && k.1 == what).map(|k| k.2).unwrap_or(0) } }
    pub fn mark(&mut self, tag: Sym, what: Sym, at: BlockPos, n: u32, tick: u64) -> &mut Mark {
        let i = match self.marks.iter().position(|m| m.tag == tag && m.what == what) { Some(i) => i, None => {
            if self.marks.is_full() { let old = self.marks.iter().enumerate().filter(|(_, m)| m.bias == 0).min_by_key(|(_, m)| m.tick).map(|(i, _)| i).unwrap_or(0); self.marks.remove(old); }
            self.marks.push(Mark { tag, what, ..Default::default() }); self.marks.len() - 1 } };
        let m = &mut self.marks[i]; m.tick = tick; m.at = at; m.n = m.n.saturating_add(n); m.bias = 0; m
    }
    /// Latest mark with the tag.
    pub fn find_mark(&self, tag: Sym) -> Option<&Mark> { self.marks.iter().filter(|m| m.tag == tag).max_by_key(|m| (m.tick, m.n)) }
    pub fn mark_age(&self, tag: Sym, tick: u64) -> Option<(u64, u64)> {
        let mut out: Option<(u64, u64)> = None;
        for m in self.marks.iter().filter(|m| m.tag == tag) { let a = tick.saturating_sub(m.tick) + m.bias as u64; out = Some(match out { Some((lo, hi)) => (lo.min(a), hi.max(a)), None => (a, a) }); }
        out
    }
    pub fn person(&mut self, id: EntityId, key: Sym, at: BlockPos, tick: u64) -> Option<&mut Person> {
        if id.is_none() || id == EntityId::PLAYER { return None; }
        let i = match self.people.iter().position(|p| p.id == id) { Some(i) => i, None => {
            if self.people.is_full() { let old = self.people.iter().enumerate().filter(|(_, p)| p.gifts == 0 && p.trades == 0 && p.robbed == 0 && p.grudge == 0).min_by_key(|(_, p)| p.last).map(|(i, _)| i)?; self.people.remove(old); }
            self.people.push(Person { id, key, at, ..Default::default() }); self.people.len() - 1 } };
        let p = &mut self.people[i]; p.last = tick; if key.is_some() { p.key = key; } p.at = at; Some(p)
    }
    fn species_row(&mut self, s: Sym) -> Option<&mut SpeciesRow> {
        let i = match self.species.iter().position(|r| r.species == s) { Some(i) => i, None => {
            if self.species.is_full() { let old = self.species.iter().enumerate().min_by_key(|(_, r)| (r.total, r.last_kill)).map(|(i, _)| i)?; self.species.remove(old); }
            self.species.push(SpeciesRow { species: s, ..Default::default() }); self.species.len() - 1 } };
        Some(&mut self.species[i])
    }
    fn seen(&mut self, t: Thing, tick: u64, at: BlockPos) { if let Some(m) = self.made.iter_mut().find(|m| m.thing == t) { m.seen = tick; m.at = at; } }
    /// Share (0..=100) of the most planted crop once 20 were planted, and its key.
    pub fn crop_share(&self) -> (u32, Sym) { let total: u32 = self.crops.iter().map(|c| c.1).sum(); if total < 20 { return (0, Sym::NONE); } self.crops.iter().max_by_key(|c| c.1).map(|c| (c.1 * 100 / total, c.0)).unwrap_or((0, Sym::NONE)) }
    pub fn recent_laws(&self, tick: u64, within: u64) -> u32 { self.law_births.iter().filter(|t| tick.saturating_sub(**t) <= within).count() as u32 }

    /// Per-beat upkeep: decay, visits.
    pub fn upkeep(&mut self, player: BlockPos, tick: u64) {
        let r = RegionId::of(player); if let Some(row) = self.rows.iter_mut().find(|x| x.region == r) { row.visit = tick; row.touched = tick; }
        if tick.saturating_sub(self.last_decay) >= DECAY_EVERY {
            self.last_decay = tick;
            // 1.7 % per 600 ticks: half-life about one Classic day.
            for row in &mut self.rows { for t in &mut row.tally { *t -= (*t * 11).div_ceil(640).min(*t); } }
            for s in &mut self.species { s.kills -= (s.kills * 11).div_ceil(640).min(s.kills); }
        }
    }

    /// One event of the tick. No allocation except when a new belief text or mark label is stored.
    pub fn observe(&mut self, w: &dyn WorldRead, ev: &Event) {
        use EventKind::*;
        let me = ev.actor == EntityId::PLAYER; let reg = w.registry(); let (pos, tick) = (ev.pos, ev.tick);
        match &ev.kind {
            BlockBroken { block } if me => {
                self.verb(Verb::Dig, 1);
                if let Some(d) = reg.block_by_key(*block) {
                    self.tagged(Verb::Dig, &d.tags, 1);
                    if d.tool == ToolClass::Mine || has(&d.tags, sym!("stone")) || has(&d.tags, sym!("ore")) { self.add(Channel::Mine, pos, 1, *block, tick); }
                    if has(&d.tags, sym!("liquid")) { self.key_add(Verb::Place, sym!("water"), 1); self.mark(sym!("water_moved"), Sym::NONE, pos, 1, tick); }
                }
            }
            BlockPlaced { block } if me => {
                self.verb(Verb::Place, 1); self.add(Channel::Build, pos, 1, *block, tick); self.seen(Thing::block(*block), tick, pos);
                if let Some(d) = reg.block_by_key(*block) {
                    self.tagged(Verb::Place, &d.tags, 1);
                    if has(&d.tags, sym!("sapling")) { self.key_add(Verb::Plant, sym!("sapling"), 1); self.verb(Verb::Plant, 1); }
                    if has(&d.tags, sym!("liquid")) { self.key_add(Verb::Place, sym!("water"), 1); self.mark(sym!("water_moved"), Sym::NONE, pos, 1, tick); }
                    if has(&d.tags, sym!("light")) { self.key_add(Verb::Light, sym!("light"), 1); }
                    if d.role == BlockRole::Shrine { self.mark(sym!("shrine"), Sym::NONE, pos, 1, tick); }
                }
            }
            BlockChanged { from, to } if me => { let wtr = sym!("water"); if *from == wtr || *to == wtr { self.key_add(Verb::Place, wtr, 1); self.mark(sym!("water_moved"), Sym::NONE, pos, 1, tick); } }
            TreeFelled { tree, logs } if me => { self.verb(Verb::Fell, 1); self.add(Channel::Fell, pos, (*logs).max(1) as u32, *tree, tick); }
            Ignited { .. } if me => { self.verb(Verb::Burn, 1); self.mark(sym!("fire"), Sym::NONE, pos, 1, tick); }
            Exploded { .. } => { self.mark(sym!("loud"), Sym::NONE, pos, 1, tick); }
            BellRung => { self.mark(sym!("loud"), Sym::NONE, pos, 1, tick); if me { self.verb(Verb::Worship, 1); } }
            Hurt { who, species, .. } => {
                if *who == EntityId::PLAYER { self.last_hurt = tick; }
                else if me && (*species == sym!("villager") || !reg.species_ix.contains_key(species)) { self.verb(Verb::Hurt, 1); self.add(Channel::Cruel, pos, 1, *species, tick); if let Some(p) = self.person(*who, *species, pos, tick) { p.hurt = p.hurt.saturating_add(1); p.grudge = p.grudge.saturating_add(10).min(100); } }
            }
            Killed { who, species } => {
                if let Some(d) = reg.species(*species).filter(|_| *species != sym!("villager")) {
                    if !me { return; }
                    self.verb(Verb::Kill, 1); self.add(Channel::Hunt, pos, 1, *species, tick); self.tagged(Verb::Kill, &d.tags, 1);
                    let predator = has(&d.tags, sym!("predator")); let region = RegionId::of(pos); let left = w.count_species(*species);
                    let total = match self.species_row(*species) { Some(r) => { r.kills = r.kills.saturating_add(16); r.total += 1; r.last_kill = tick; r.region = region; r.at = pos; r.total } None => 0 };
                    if predator { self.key_add(Verb::Kill, sym!("predator"), 1); let n = self.tally(Verb::Kill, sym!("predator")); if n >= 6 { self.mark(sym!("predator_scarce"), *species, pos, 0, tick).n = n; } }
                    if total >= 10 && (left <= 3 || total >= 16) { self.mark(sym!("species_wiped"), *species, pos, 1, tick); }
                    else if let Some(m) = self.marks.iter_mut().find(|m| m.tag == sym!("species_wiped") && m.what == *species) { m.tick = tick; m.bias = 0; m.n += 1; }
                    let row = self.row_mut(region, tick); row.kills += 1; let k = row.kills; if k >= 20 { self.mark(sym!("kill_ground"), Sym::new("ground"), pos, 0, tick).n = k; }
                } else {
                    // A person died.
                    self.mark(sym!("death_site"), *species, pos, 1, tick); self.mark(sym!("fresh_grave"), *species, pos, 1, tick);
                    if me { self.verb(Verb::Kill, 1); self.add(Channel::Cruel, pos, 5, *species, tick); }
                    if let Some(i) = self.people.iter().position(|p| p.id == *who) { self.people.remove(i); }
                }
            }
            Tamed { species, .. } if me => { if let Some(d) = reg.species(*species) { self.tagged(Verb::Tame, &d.tags, 1); } self.verb(Verb::Tame, 1); self.add(Channel::Kind, pos, 2, *species, tick); self.seen(Thing::creature(*species), tick, pos); }
            Fed { species, .. } if me => { if let Some(d) = reg.species(*species) { self.tagged(Verb::Feed, &d.tags, 1); } self.verb(Verb::Feed, 1); self.add(Channel::Kind, pos, 1, *species, tick); self.seen(Thing::creature(*species), tick, pos); if let Some(r) = self.species_row(*species) { r.fed = r.fed.saturating_add(1); } }
            PlayerDied { .. } => { self.verb(Verb::Die, 1); self.last_death = Some(tick); self.mark(sym!("death_site"), Sym::NONE, pos, 1, tick); if !w.settings().rules.keep_inventory { self.lost = true; self.mark(sym!("lost_items"), Sym::NONE, pos, 1, tick); } }
            Crafted { thing, count } if me => { self.verb(Verb::Craft, *count as u32); self.seen(*thing, tick, pos); self.tagged(Verb::Craft, reg.tags(*thing), *count as u32); if thing.kind == ThingKind::Item && reg.item(thing.key).is_some_and(|d| matches!(d.role, ItemRole::Tool | ItemRole::Weapon | ItemRole::Armor)) { self.keepsake = *thing; } }
            Harvested { crop } if me => { self.verb(Verb::Harvest, 1); self.add(Channel::Farm, pos, 1, *crop, tick); }
            Planted { crop } if me => {
                self.verb(Verb::Plant, 1);
                if reg.block_by_key(*crop).is_some_and(|d| has(&d.tags, sym!("sapling"))) { self.key_add(Verb::Plant, sym!("sapling"), 1); return; }
                self.add(Channel::Farm, pos, 1, *crop, tick); self.key_add(Verb::Plant, *crop, 1);
                if let Some(c) = self.crops.iter_mut().find(|c| c.0 == *crop) { c.1 += 1; } else if !self.crops.is_full() { self.crops.push((*crop, 1)); }
            }
            Moved { meters } if me => { self.verb(Verb::Walk, *meters as u32); self.add(Channel::Roam, pos, *meters as u32, Sym::NONE, tick); }
            BiomeEntered { biome } if me => { self.verb(Verb::Discover, 1); self.add(Channel::Roam, pos, 60, *biome, tick); }
            Landmark { key } if me => {
                self.verb(Verb::Discover, 1); self.add(Channel::Roam, pos, 120, *key, tick);
                // "found_tomb", "found_bones"...: what the place is, where, and which one.
                if let Some(d) = reg.structure(*key) { for t in &d.tags { if PLACES.contains(&t.as_str()) { let tag = Sym::new(&format!("found_{t}")); self.mark(tag, *key, pos, 1, tick); } } self.mark(sym!("found"), *key, pos, 1, tick); }
            }
            IdleFor { ticks } if me => self.verb(Verb::Idle, *ticks),
            Said { to, .. } if me => { self.verb(Verb::Talk, 1); if let Some(p) = self.person(*to, Sym::NONE, pos, tick) { p.said = p.said.saturating_add(1); } }
            ClaimMade { topic, text, believed } if me => {
                self.verb(Verb::Claim, 1); self.add(Channel::Preach, pos, 1, *topic, tick); let mut contra = false;
                if let Some(b) = self.beliefs.iter_mut().find(|b| b.topic == *topic) { if b.text != *text && b.holders >= 3 { b.contradicted = true; contra = true; } else { b.holders = b.holders.max(*believed); if b.text != *text { b.text = text::clean(text, 80); } } b.tick = tick; }
                else { self.belief(*topic, text, *believed, 0, pos, tick); if let Some(b) = self.beliefs.last_mut() { b.yours = true; } }
                if contra { self.mark(sym!("contradicted"), *topic, pos, 1, tick); }
            }
            ConvictionSpread { topic, text, holders, of } => {
                if let Some(b) = self.beliefs.iter_mut().find(|b| b.topic == *topic) { b.holders = *holders; b.of = *of; b.tick = tick; b.at = pos; } else { self.belief(*topic, text, *holders, *of, pos, tick); }
            }
            Gave { to, thing, count } if me => {
                self.verb(Verb::Give, 1); self.add(Channel::Kind, pos, 1, thing.key, tick);
                self.tagged(Verb::Give, reg.tags(*thing), *count as u32);
                if let Some(p) = self.person(*to, Sym::NONE, pos, tick) { p.gifts = p.gifts.saturating_add(1); p.grudge = p.grudge.saturating_sub(20); }
            }
            Traded { with, .. } if me => { self.verb(Verb::Trade, 1); if let Some(p) = self.person(*with, Sym::NONE, pos, tick) { p.trades = p.trades.saturating_add(1); } }
            Stole { from, thing } if me => { self.verb(Verb::Steal, 1); self.add(Channel::Cruel, pos, 3, thing.key, tick); if let Some(p) = self.person(*from, Sym::NONE, pos, tick) { p.robbed = p.robbed.saturating_add(1); p.grudge = p.grudge.saturating_add(25).min(100); } }
            Created { thing, how, .. } if me => {
                self.verb(*how, 1); self.add(Channel::Create, pos, 1, thing.key, tick);
                if !self.made.iter().any(|m| m.thing == *thing) { if self.made.is_full() { self.made.remove(0); } self.made.push(MadeThing { thing: *thing, born: tick, seen: tick, at: pos }); }
            }
            CreationStage { thing, .. } => self.seen(*thing, tick, pos),
            Cast { spell, .. } if me => { self.verb(Verb::Cast, 1); self.add(Channel::Magic, pos, 1, *spell, tick); if let Some(d) = reg.spell(*spell) { self.tagged(Verb::Cast, &d.tags, 1); } }
            Miscast { spell, severity } if me => { self.verb(Verb::Miscast, 1); self.add(Channel::Magic, pos, 3, *spell, tick); self.mark(sym!("mage_mistake"), *spell, pos, (*severity).max(1) as u32, tick); }
            LawBorn { .. } => { if self.law_births.is_full() { self.law_births.remove(0); } self.law_births.push(tick); }
            BaseFound { blocks } => { self.mark(sym!("base"), Sym::NONE, pos, *blocks as u32, tick); }
            _ => {}
        }
    }
    fn belief(&mut self, topic: Sym, text: &str, holders: u8, of: u8, at: BlockPos, tick: u64) {
        if self.beliefs.is_full() { let old = self.beliefs.iter().enumerate().min_by_key(|(_, b)| (b.holders, b.tick)).map(|(i, _)| i).unwrap_or(0); self.beliefs.remove(old); }
        self.beliefs.push(BeliefRow { topic, text: text::clean(text, 80), holders, of, contradicted: false, tick, at, yours: false });
    }
}

//! What the sections hold, and the one validator for everything that comes off a disk.
//! Policy: structure or integrity wrong = reject. Number out of range = clamp. Dangling reference = drop the item.
//! `strict` (imports) rejects where a local world is repaired instead. All of it is a pure function of the bytes.
use crate::{bad, pc::{self, Lim, SymSet}, text::sanitize, SaveError, WorldMeta, WorldParts};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::HashSet, sync::{Arc, OnceLock}};
use ws_types::{limits as l, validate, *};
use ws_voxel::Section;

pub const GEN_VERSION: u16 = 1;
pub const APP_BUILD: u32 = 1;
pub const MAX_TICK: u64 = 1 << 40;
pub const CAP_KEYS: usize = 4096; pub const CAP_CREATIONS: usize = 8192; pub const CAP_LAWS: usize = 512; pub const CAP_HISTORY: usize = 50_000; pub const CAP_ANCESTORS: usize = 32;
pub const CAP_BLOBS: usize = 32; pub const CAP_BLOB: usize = 16 << 20; pub const CAP_BLOBS_TOTAL: usize = 32 << 20;
pub const ITEM_CREATION: usize = 192 << 10; pub const ITEM_LAW: usize = 64 << 10; pub const ITEM_ENTRY: usize = 16 << 10;
pub const RULES_PER_DEF: usize = 16; pub const RULES_PER_LAW: usize = 32;
/// New keys one file may introduce. Interned keys are never freed.
pub const SYM_BUDGET: usize = 32_768;
const L_META: Lim = Lim { seq: 64, text: 65_536, total: 512 };
const L_SETTINGS: Lim = Lim { seq: 16, text: 1024, total: 64 };
pub const L_CREATION: Lim = Lim { seq: 64, text: 4096, total: 8192 };
const L_LAW: Lim = Lim { seq: 64, text: 4096, total: 4096 };
const L_ENTRY: Lim = Lim { seq: 64, text: 4096, total: 256 };
pub const NAME: usize = 48; pub const AUTHOR: usize = 32; pub const HEADLINE: usize = 80; pub const HISTORY_TEXT: usize = 400; pub const BELIEF_TEXT: usize = 200;

/// Bytes as one run on the wire (not element by element).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Blob(pub Vec<u8>);
impl Serialize for Blob { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_bytes(&self.0) } }
impl<'de> Deserialize<'de> for Blob {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = Blob;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("bytes") }
            fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Blob, E> { Ok(Blob(v.to_vec())) }
        }
        d.deserialize_bytes(V)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ParentRef { pub world_id: [u8; 16], pub snapshot_hash: [u8; 16], pub tick: u64, pub name: String, pub author: String }
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Lineage { pub origin_id: [u8; 16], pub origin_name: String, pub depth: u16, /** oldest first; index 0 is kept forever */ pub ancestors: Vec<ParentRef> }
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stats { pub edited_sections: u32, pub laws_active: u16, pub laws_total: u16, pub runtime_blocks: u16, pub creature_defs: u16, pub history: u32, pub day: u32, pub mode: GameMode }
/// The META section, schema 1. Frozen: a change of shape needs schema 2 and an upgrade function.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MetaV1 {
    pub world_id: [u8; 16], pub name: String, pub author: String, pub created_unix: u64, pub last_played: u64,
    pub app_build: u32, pub content_version: u32, pub gen_version: u16, pub seed: u64, pub tick: u64,
    /// postcard `WorldSettings`, kept apart so a change to that struct cannot make the card unreadable.
    pub settings: Blob,
    pub lineage: Lineage, pub stats: Stats, pub headlines: Vec<String>,
    /// Local files only (0 / true in shared files): the checkpoint this state belongs to, and whether the
    /// region files can hold records newer than it.
    pub committed: u32, pub clean: bool,
}
impl MetaV1 {
    pub fn public(&self, id: &str, bytes: u64) -> WorldMeta {
        WorldMeta { id: id.to_string(), name: self.name.clone(), created: self.created_unix, last_played: self.last_played, play_ticks: self.tick, day: self.stats.day, laws: self.stats.laws_active as u32, mode: self.stats.mode, bytes,
            forked_from: self.lineage.ancestors.last().map(|p| p.name.clone()), lineage: self.lineage.ancestors.iter().map(|p| p.name.clone()).collect() }
    }
    pub fn encode(&self) -> Vec<u8> { postcard::to_stdvec(self).unwrap_or_default() }
    /// Fill the fields derived from the world itself.
    pub fn refresh(&mut self, p: &WorldParts) {
        self.tick = p.tick.min(MAX_TICK); self.seed = p.settings.seed; self.settings = Blob(postcard::to_stdvec(&p.settings).unwrap_or_default());
        self.app_build = APP_BUILD; self.content_version = content_version(); self.gen_version = GEN_VERSION;
        let s = &mut self.stats;
        s.laws_total = p.laws.len().min(u16::MAX as usize) as u16;
        s.laws_active = p.laws.iter().filter(|w| matches!(w.status, LawStatus::Active | LawStatus::Locked)).count().min(u16::MAX as usize) as u16;
        s.runtime_blocks = p.creations.iter().filter(|c| matches!(c.1, Creation::Block(_))).count() as u16;
        s.creature_defs = p.creations.iter().filter(|c| matches!(c.1, Creation::Species(_))).count() as u16;
        s.history = p.history.len() as u32; s.mode = p.settings.mode;
        s.day = (self.tick / p.settings.ticks_per_day().max(1)).min(u32::MAX as u64) as u32;
        let mut top: Vec<&HistoryEntry> = p.history.iter().rev().take(2000).collect();
        top.sort_by(|a, b| b.weight.cmp(&a.weight).then(b.tick.cmp(&a.tick)).then(b.id.cmp(&a.id)));
        self.headlines = top.iter().take(3).map(|e| sanitize(&e.title, HEADLINE, "")).filter(|t| !t.is_empty()).collect();
    }
}

// ---------- byte cursor for our own framing ----------
pub struct Rd<'a> { b: &'a [u8], p: usize }
impl<'a> Rd<'a> {
    pub fn new(b: &'a [u8]) -> Self { Rd { b, p: 0 } }
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> { let e = self.p.checked_add(n)?; let s = self.b.get(self.p..e)?; self.p = e; Some(s) }
    pub fn u8(&mut self) -> Option<u8> { self.take(1).map(|b| b[0]) }
    pub fn u32(&mut self) -> Option<u32> { self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
    pub fn u64(&mut self) -> Option<u64> { self.take(8).map(|b| { let mut a = [0u8; 8]; a.copy_from_slice(b); u64::from_le_bytes(a) }) }
    pub fn left(&self) -> usize { self.b.len() - self.p }
    pub fn done(&self) -> bool { self.p == self.b.len() }
}
/// `u32 count`, then `u32 len + bytes` per item.
fn frames<'a>(r: &mut Rd<'a>, max: usize, item_cap: usize) -> Option<Vec<&'a [u8]>> {
    let n = r.u32()? as usize;
    if n > max || n > r.left() / 4 { return None; }
    let mut v = Vec::with_capacity(n);
    for _ in 0..n { let len = r.u32()? as usize; if len > item_cap { return None; } v.push(r.take(len)?); }
    Some(v)
}
fn put_frames<T: Serialize>(out: &mut Vec<u8>, items: &[T], max: usize, item_cap: usize, budget: usize, what: &str) {
    let at = out.len(); out.extend_from_slice(&[0; 4]);
    let (mut n, mut used) = (0u32, 0usize);
    for it in items {
        if n as usize >= max { log::error!("save: too many {what}, {} left out", items.len() - max); break; }
        match postcard::to_stdvec(it) {
            Ok(b) if b.len() <= item_cap && used + b.len() + 4 <= budget => { out.extend_from_slice(&(b.len() as u32).to_le_bytes()); out.extend_from_slice(&b); n += 1; used += b.len() + 4; }
            _ => log::error!("save: one of the {what} is too large to store and was left out"),
        }
    }
    out[at..at + 4].copy_from_slice(&n.to_le_bytes());
}

// ---------- builtin block names ----------
/// Key of every shipped block, by id. Saved with each world so a content update can move ids safely.
pub fn current_keys() -> Arc<Vec<String>> {
    static K: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    K.get_or_init(|| Arc::new(ws_content::content().registry.blocks.iter().take(FIRST_RUNTIME_BLOCK as usize).map(|d| d.key.as_str().to_string()).collect())).clone()
}
pub fn content_version() -> u32 {
    static V: OnceLock<u32> = OnceLock::new();
    *V.get_or_init(|| { let mut h = blake3::Hasher::new(); for k in current_keys().iter() { h.update(k.as_bytes()); h.update(b"\n"); } crate::wsfile::first8(&h.finalize()) as u32 })
}
fn key_ok(b: &[u8]) -> bool { b.len() <= sym::MAX_KEY_LEN && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b':' | b'.')) }

/// Block ids of a file mapped to this build. Unknown ids become plain stone.
#[derive(Clone, Debug)]
pub struct Remap { map: Vec<u16>, runtime: [u64; 32], fallback: u16, /** file table equals ours */ pub same_table: bool }
impl Remap {
    pub fn build(file_keys: &[String], creations: &[(u16, Creation)]) -> Remap {
        let reg = &ws_content::content().registry; let cur = current_keys();
        let fallback = [sym!("stone"), sym!("rubble"), sym!("loam")].iter().map(|k| reg.block_id(*k).0).find(|v| *v != 0).unwrap_or(0);
        let map = file_keys.iter().map(|k| if k.is_empty() || k == "air" { 0 } else { Sym::try_new(k).and_then(|s| reg.block_ix.get(&s)).map(|b| b.0).filter(|b| *b < FIRST_RUNTIME_BLOCK).unwrap_or(fallback) }).collect();
        let mut r = Remap { map, runtime: [0; 32], fallback, same_table: file_keys == cur.as_slice() };
        r.set_runtime(creations); r
    }
    pub fn current(creations: &[(u16, Creation)]) -> Remap { Remap::build(&current_keys(), creations) }
    pub fn set_runtime(&mut self, creations: &[(u16, Creation)]) {
        self.runtime = [0; 32];
        for (id, c) in creations { if matches!(c, Creation::Block(_)) && let Some(i) = id.checked_sub(FIRST_RUNTIME_BLOCK) && (i as usize) < l::RUNTIME_BLOCKS { self.runtime[i as usize / 64] |= 1 << (i % 64); } }
    }
    #[inline] pub fn map(&self, id: u16) -> u16 {
        if let Some(v) = self.map.get(id as usize) { return *v; }
        if let Some(i) = id.checked_sub(FIRST_RUNTIME_BLOCK) && (i as usize) < l::RUNTIME_BLOCKS && self.runtime[i as usize / 64] >> (i % 64) & 1 == 1 { return id; }
        self.fallback
    }
}
/// Decode a stored section and make every block id valid for this build. None = not a section.
/// The second value says whether any cell had to change.
pub fn decode_section(raw: &[u8], remap: &Remap) -> Option<(Section, bool)> {
    std::panic::catch_unwind(|| {
        let s = Section::decode(raw)?;
        if s.palette().all(|(c, _)| remap.map(c.block().0) == c.block().0) { return Some((s, false)); }
        let mut cells = vec![Cell::AIR; SECTION_VOLUME]; s.unpack(&mut cells);
        for c in &mut cells { let b = c.block().0; let n = remap.map(b); if n != b { *c = Cell::with(BlockId(n), c.level(), c.flags()); } }
        Some((Section::from_cells(&cells), true))
    }).ok().flatten()
}
pub fn encode_section(s: &Section) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.encode(&mut out))).ok()?;
    (!out.is_empty() && out.len() <= crate::region::RAW_CAP).then_some(out)
}

// ---------- writing ----------
pub fn enc_rules(keys: &[String], p: &WorldParts) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(&(keys.len() as u32).to_le_bytes());
    for k in keys { o.push(k.len() as u8); o.extend_from_slice(k.as_bytes()); }
    let budget = crate::wsfile::CAP_RULES as usize - o.len() - 64;
    put_frames(&mut o, &p.creations, CAP_CREATIONS, ITEM_CREATION, budget * 3 / 4, "creations");
    let used = o.len();
    put_frames(&mut o, &p.laws, CAP_LAWS, ITEM_LAW, crate::wsfile::CAP_RULES as usize - used - 16, "laws");
    o
}
pub fn enc_history(h: &[HistoryEntry]) -> Vec<u8> {
    let mut from = h.len().saturating_sub(CAP_HISTORY);
    loop {
        let mut o = Vec::new();
        let items: Vec<Vec<u8>> = h[from..].iter().filter_map(|e| postcard::to_stdvec(e).ok().filter(|b| b.len() <= ITEM_ENTRY)).collect();
        let total: usize = items.iter().map(|b| b.len() + 4).sum::<usize>() + 4;
        if total as u64 > crate::wsfile::CAP_HISTORY && from < h.len() { from += (h.len() - from).div_ceil(4); continue; }
        o.extend_from_slice(&(items.len() as u32).to_le_bytes());
        for b in &items { o.extend_from_slice(&(b.len() as u32).to_le_bytes()); o.extend_from_slice(b); }
        return o;
    }
}
fn blob_name_ok(n: &str) -> bool { (1..=32).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') }
pub fn enc_state(tick: u64, blobs: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut o = Vec::new(); o.extend_from_slice(&tick.min(MAX_TICK).to_le_bytes());
    let at = o.len(); o.extend_from_slice(&[0; 4]);
    let (mut n, mut total, mut names) = (0u32, 0usize, HashSet::new());
    for (name, data) in blobs {
        if !blob_name_ok(name) || !names.insert(name.as_str()) || data.len() > CAP_BLOB || total + data.len() > CAP_BLOBS_TOTAL || n as usize >= CAP_BLOBS { log::error!("save: a state part has a bad name or is too large and was left out"); continue; }
        o.push(name.len() as u8); o.extend_from_slice(name.as_bytes()); o.extend_from_slice(&(data.len() as u32).to_le_bytes()); o.extend_from_slice(data);
        n += 1; total += data.len();
    }
    o[at..at + 4].copy_from_slice(&n.to_le_bytes());
    o
}

// ---------- reading ----------
pub struct Loaded { pub meta: MetaV1, pub parts: WorldParts, pub file_keys: Vec<String>, pub remap: Remap, /** items a local world lost to repair */ pub dropped: u32 }

/// The card: enough for My Worlds and the import preview.
pub fn check_meta(raw: &[u8], strict: bool) -> Result<(MetaV1, WorldSettings), SaveError> {
    let mut m: MetaV1 = pc::from_bytes(raw, L_META).map_err(|_| bad("the world card is damaged"))?;
    if m.gen_version > GEN_VERSION { return Err(SaveError::Newer); }
    if m.gen_version == 0 || m.tick > MAX_TICK { return Err(bad("the world card is damaged")); }
    let mut s = match pc::from_bytes::<WorldSettings>(&m.settings.0, L_SETTINGS) {
        Ok(s) => s,
        Err(_) if strict => return Err(bad("the world options are damaged")),
        Err(_) => WorldSettings { seed: m.seed, ..Default::default() },
    };
    s.sanitize(); s.strange_truth = sanitize(&s.strange_truth, 200, "");
    m.seed = s.seed;
    let lin = &mut m.lineage;
    if lin.ancestors.len() > CAP_ANCESTORS { if strict { return Err(bad("the world's family tree is damaged")); } let cut = lin.ancestors.len() - CAP_ANCESTORS + 1; lin.ancestors.drain(1..cut); }
    if (lin.depth as usize) < lin.ancestors.len() { if strict { return Err(bad("the world's family tree is damaged")); } lin.depth = lin.ancestors.len() as u16; }
    lin.origin_name = sanitize(&lin.origin_name, NAME, "Unnamed world");
    for a in &mut lin.ancestors { a.name = sanitize(&a.name, NAME, "Unnamed world"); a.author = sanitize(&a.author, AUTHOR, "Someone"); a.tick = a.tick.min(MAX_TICK); }
    m.name = sanitize(&m.name, NAME, "Unnamed world"); m.author = sanitize(&m.author, AUTHOR, "Someone");
    m.headlines.truncate(3); for h in &mut m.headlines { *h = sanitize(h, HEADLINE, ""); } m.headlines.retain(|h| !h.is_empty());
    Ok((m, s))
}

fn rule_count(c: &Creation) -> usize { match c { Creation::Block(d) => d.rules.len(), Creation::Item(d) => d.rules.len(), Creation::Species(d) => d.rules.len(), Creation::Spell(d) => d.rules.len(), Creation::Building(_) => 0 } }
fn origin_mut(c: &mut Creation) -> &mut Origin { match c { Creation::Block(d) => &mut d.origin, Creation::Item(d) => &mut d.origin, Creation::Species(d) => &mut d.origin, Creation::Spell(d) => &mut d.origin, Creation::Building(d) => &mut d.origin } }
fn kind_cap(k: ThingKind) -> usize { match k { ThingKind::Block => l::RUNTIME_BLOCKS, ThingKind::Item => l::RUNTIME_ITEMS, ThingKind::Creature => l::RUNTIME_SPECIES, ThingKind::Spell => l::RUNTIME_SPELLS, ThingKind::Building => l::RUNTIME_BUILDINGS } }
fn insert(reg: &mut Registry, id: u16, c: Creation) { match c { Creation::Block(d) => reg.insert_block_at(BlockId(id), d), c => { reg.insert(c, true); } } }
/// Names and lore once more through our stricter cleaner. False = nothing left of the name.
fn clean_creation(c: &mut Creation) -> bool {
    fn two(name: &mut String, lore: &mut String) -> bool { *name = sanitize(name, NAME, ""); *lore = sanitize(lore, l::LORE_LEN, ""); !name.is_empty() }
    if let Origin::Player { parents, words } = origin_mut(c) { parents.truncate(8); *words = sanitize(words, l::DESCRIBE_LEN, ""); }
    match c {
        Creation::Block(d) => two(&mut d.name, &mut d.lore), Creation::Item(d) => two(&mut d.name, &mut d.lore), Creation::Spell(d) => two(&mut d.name, &mut d.lore),
        Creation::Species(d) => { d.plural = sanitize(&d.plural, NAME, ""); two(&mut d.name, &mut d.lore) }
        Creation::Building(d) => { d.name = sanitize(&d.name, NAME, ""); d.tags.truncate(8); !d.name.is_empty() }
    }
}

/// Things made inside a world. Returns the survivors and a registry holding shipped content plus them.
/// Ids of runtime blocks must be unique and in 4096..6144; nothing may take the key of shipped content.
pub fn check_creations(items: Vec<(u16, Creation)>, strict: bool, dropped: &mut u32) -> Result<(Vec<(u16, Creation)>, Registry), SaveError> {
    let base = &ws_content::content().registry;
    let (mut ids, mut keys, mut counts) = (HashSet::new(), HashSet::new(), [0usize; 5]);
    let mut out: Vec<(u16, Creation)> = Vec::new();
    for (id, mut c) in items {
        let t = c.thing(); let k = t.kind as usize;
        let block_id_ok = !matches!(c, Creation::Block(_)) || ((FIRST_RUNTIME_BLOCK..FIRST_RUNTIME_BLOCK + l::RUNTIME_BLOCKS as u16).contains(&id) && ids.insert(id));
        let sound = t.key.is_some() && block_id_ok && counts[k] < kind_cap(t.kind) && rule_count(&c) <= RULES_PER_DEF && keys.insert(t);
        if !sound { if strict { return Err(bad("its list of creations is damaged")); } *dropped += 1; continue; }
        if base.exists(t) || t.key == sym!("air") || t.key == sym!("bind") { *dropped += 1; continue; }
        if *origin_mut(&mut c) == Origin::Core { *origin_mut(&mut c) = Origin::Imported; }
        counts[k] += 1; out.push((id, c));
    }
    // A creation may refer to another one, so keep only those valid against the set that survives.
    for _ in 0..8 {
        let mut reg = base.clone();
        for (id, c) in &out { insert(&mut reg, *id, c.clone()); }
        let before = out.len();
        out.retain_mut(|(_, c)| validate::creation(c, &reg).is_ok() && clean_creation(c));
        if out.len() == before { break; }
        *dropped += (before - out.len()) as u32;
    }
    let mut reg = base.clone();
    for (id, c) in &out { insert(&mut reg, *id, c.clone()); }
    Ok((out, reg))
}
fn fix_cause(c: &mut Cause, reg: &Registry) {
    c.actor = sanitize(&c.actor, NAME, ""); c.line = sanitize(&c.line, HISTORY_TEXT, ""); c.from.truncate(8); c.counts.truncate(4);
    for x in &mut c.counts { x.0 = sanitize(&x.0, NAME, ""); }
    if let Some(t) = c.thing && !reg.exists(t) { c.thing = None; }
}

fn decode_items<'a, T: Deserialize<'a>>(fr: &[&'a [u8]], lim: Lim, strict: bool, dropped: &mut u32, what: &'static str) -> Result<Vec<T>, SaveError> {
    let mut v = Vec::with_capacity(fr.len().min(4096));
    for f in fr { match pc::from_bytes::<T>(f, lim) { Ok(x) => v.push(x), Err(_) if strict => return Err(bad(what)), Err(_) => *dropped += 1 } }
    Ok(v)
}

/// Raw section bytes to a validated world.
pub fn decode_world(meta_raw: &[u8], rules_raw: &[u8], hist_raw: &[u8], state_raw: &[u8], strict: bool) -> Result<Loaded, SaveError> {
    let (mut meta, mut settings) = check_meta(meta_raw, strict)?;
    let damaged = || bad("its rules are damaged");
    let mut r = Rd::new(rules_raw);
    let nk = r.u32().ok_or_else(damaged)? as usize;
    if nk > CAP_KEYS { return Err(damaged()); }
    let mut file_keys = Vec::with_capacity(nk); let mut seen = HashSet::new();
    for _ in 0..nk {
        let n = r.u8().ok_or_else(damaged)? as usize; let b = r.take(n).ok_or_else(damaged)?;
        if !key_ok(b) || (!b.is_empty() && !seen.insert(b)) { return Err(damaged()); }
        file_keys.push(String::from_utf8_lossy(b).into_owned());
    }
    let cf = frames(&mut r, CAP_CREATIONS, ITEM_CREATION).ok_or_else(damaged)?;
    let lf = frames(&mut r, if strict { CAP_LAWS } else { 8 * CAP_LAWS }, ITEM_LAW).ok_or_else(damaged)?;
    if !r.done() { return Err(damaged()); }
    let mut h = Rd::new(hist_raw);
    let hf = frames(&mut h, if strict { CAP_HISTORY } else { 4 * CAP_HISTORY }, ITEM_ENTRY).filter(|_| h.done()).ok_or_else(|| bad("its history is damaged"))?;

    // State: tick and the opaque parts each system owns. Sizes and names are checked; contents are theirs.
    let sbad = || bad("its saved state is damaged");
    let mut s = Rd::new(state_raw);
    let tick = s.u64().ok_or_else(sbad)?; let nb = s.u32().ok_or_else(sbad)? as usize;
    if tick > MAX_TICK || nb > CAP_BLOBS { return Err(sbad()); }
    let (mut state, mut total, mut names) = (Vec::with_capacity(nb), 0usize, HashSet::new());
    for _ in 0..nb {
        let n = s.u8().ok_or_else(sbad)? as usize; let name = std::str::from_utf8(s.take(n).ok_or_else(sbad)?).map_err(|_| sbad())?;
        let len = s.u32().ok_or_else(sbad)? as usize; total += len;
        if !blob_name_ok(name) || !names.insert(name) || len > CAP_BLOB || total > CAP_BLOBS_TOTAL { return Err(sbad()); }
        state.push((name.to_string(), s.take(len).ok_or_else(sbad)?.to_vec()));
    }
    if !s.done() { return Err(sbad()); }

    // How many new keys would this file intern? Decided before any of them is. (Our own folder is trusted not to flood.)
    let mut set = SymSet::new(SYM_BUDGET);
    for f in &cf { pc::dry::<(u16, Creation)>(f, L_CREATION, &mut set); }
    for f in &lf { pc::dry::<Law>(f, L_LAW, &mut set); }
    for f in &hf { pc::dry::<HistoryEntry>(f, L_ENTRY, &mut set); }
    if set.over && strict { return Err(SaveError::TooBig); }

    let mut dropped = 0u32;
    let items = decode_items::<(u16, Creation)>(&cf, L_CREATION, strict, &mut dropped, "one of its creations is damaged")?;
    let (creations, reg) = check_creations(items, strict, &mut dropped)?;

    let mut laws = decode_items::<Law>(&lf, L_LAW, strict, &mut dropped, "one of its laws is damaged")?;
    if laws.iter().any(|w| w.rules.len() > RULES_PER_LAW) { if strict { return Err(bad("one of its laws is damaged")); } laws.retain(|w| w.rules.len() <= RULES_PER_LAW); }
    let mut law_ids = HashSet::new(); let before = laws.len();
    laws.retain_mut(|w| {
        if validate::law(w, &reg).is_err() || !law_ids.insert(w.id) { return false; }
        w.name = sanitize(&w.name, NAME, ""); w.text = sanitize(&w.text, l::LORE_LEN, ""); fix_cause(&mut w.cause, &reg); w.born = w.born.min(tick);
        !w.name.is_empty()
    });
    laws.truncate(CAP_LAWS); dropped += (before - laws.len()) as u32;

    let mut history = decode_items::<HistoryEntry>(&hf, L_ENTRY, strict, &mut dropped, "its history is damaged")?;
    if history.len() > CAP_HISTORY { let cut = history.len() - CAP_HISTORY; history.drain(..cut); }
    for e in &mut history {
        e.tick = e.tick.min(tick); e.weight = e.weight.min(100);
        e.title = sanitize(&e.title, HEADLINE, ""); e.text = sanitize(&e.text, HISTORY_TEXT, "");
        if let Some(b) = &mut e.believed { *b = sanitize(b, BELIEF_TEXT, ""); }
        if e.law.is_some_and(|id| !law_ids.contains(&id)) { e.law = None; }
        fix_cause(&mut e.cause, &reg);
    }

    settings.seed = meta.seed; meta.tick = tick;
    let remap = Remap::build(&file_keys, &creations);
    let parts = WorldParts { settings, tick, creations, laws, history, state };
    Ok(Loaded { meta, parts, file_keys, remap, dropped })
}

/// Soft two-colour picture for a world that has no thumbnail yet. Depends only on the seed.
pub fn gradient(seed: u64) -> Vec<u8> {
    let h = rng::mix(seed);
    let col = |v: u64| [96.0 + (v & 63) as f32, 104.0 + ((v >> 8) & 63) as f32, 112.0 + ((v >> 16) & 63) as f32];
    let (a, b) = (col(h), col(h >> 24));
    let mut out = Vec::with_capacity(crate::wsfile::THUMB_BYTES);
    for y in 0..crate::THUMB_H {
        let t = y as f32 / (crate::THUMB_H - 1) as f32;
        let px = [(a[0] + (b[0] - a[0]) * t) as u8, (a[1] + (b[1] - a[1]) * t) as u8, (a[2] + (b[2] - a[2]) * t) as u8, 255];
        for _ in 0..crate::THUMB_W { out.extend_from_slice(&px); }
    }
    out
}

/// The history line a copy of a world starts with.
pub fn fork_entry(history: &[HistoryEntry], tick: u64, day: u32, parent: &str) -> HistoryEntry {
    let id = EntryId(history.iter().map(|e| e.id.0).max().map_or(0, |m| m.saturating_add(1)));
    let line = format!("This world split from {parent} on day {}.", day + 1);
    HistoryEntry { id, tick, kind: EntryKind::Legend, title: "A world splits".into(), text: line.clone(), cause: Cause { kind: CauseKind::Origin, line, ..Default::default() }, law: None, believed: None, weight: 60 }
}

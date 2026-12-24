//! Compiled rules: every definition's own rules plus every active law's rules expanded onto the definitions
//! their host selector matches. Rebuilt whenever a definition or a law changes (properties.md section 4).
use super::engine::{BIT_FLUID, BIT_LOOSE, BIT_NATIVE, BIT_ORIENT, BIT_SOURCE};
use std::sync::Arc;
use ws_types::{limits as l, rng::{hash2, hash_str}, *};

pub const NT: usize = Trigger::COUNT;
pub const T_RANDOM: usize = 0;
pub const T_EVERY: usize = 1;
pub const T_PLACED: usize = 2;
pub const T_NEIGHBOR: usize = 4;
pub const T_TOUCHED: usize = 5;
pub const T_SEES: usize = 18;
pub const T_FLAG_SET: usize = 11;
pub const T_FLAG_CLEARED: usize = 12;
pub const T_LEVEL_MAX: usize = 13;

/// One rule ready to run. A law rule is stored once and shared by every definition it expanded to, so it
/// has one budget bucket however many things host it.
#[derive(Clone, Debug)]
pub struct CRule {
    pub rule: Rule,
    /// Stable across recompiles and runs: names the budget bucket and the cooldown, salts the chance roll.
    pub uid: u64,
    pub law: LawId,
    pub from_law: bool,
    pub scope: LawScope,
    /// Per 10 000, already scaled by the law's strength.
    pub chance: u16,
    /// The definition or law that owns it, for the history line.
    pub owner: Sym,
    /// Part of a signal cycle: never runs.
    pub dead: bool,
}

pub struct RuleIndex {
    pub reg: Arc<Registry>,
    pub rules: Vec<CRule>,
    flat: Vec<u32>,
    start: Vec<u32>,
    offs: Vec<[u16; NT + 1]>,
    /// Per definition slot: bit per trigger kind, plus the BIT_* native bits for blocks.
    pub mask: Vec<u32>,
    pub nb: u32,
    pub ns: u32,
    pub ni: u32,
    pub nsp: u32,
    /// Union of every block mask.
    pub any_block: u32,
    named: Vec<(Sym, u32)>,
    /// (signal, block) for every block that hosts a rule on that signal.
    pub signal_blocks: Vec<(Sym, BlockId)>,
    /// Counter thresholds some rule waits on.
    pub watches: Vec<(CounterKey, Cmp, i32)>,
    /// (sapling block, index into Registry::trees), sorted.
    pub saplings: Vec<(BlockId, u16)>,
    /// Rules refused at compile time, in plain words.
    pub rejected: Vec<String>,
    pub law_rules: u32,
}

/// The mask bits that follow from properties alone.
pub(crate) fn native_bits(p: &Props) -> u32 {
    use Prop::*;
    let mut m = 0;
    if [Heat, Cold, Growth, Spread, Porous, Corrosive, Decay, Sunfed, Thirsty].iter().any(|x| p.has(*x)) { m |= BIT_NATIVE; }
    if p.has(Fluid) { m |= BIT_FLUID; }
    if p.has(Loose) { m |= BIT_LOOSE; }
    if p.has(Charged) { m |= BIT_SOURCE; }
    m
}
/// Rules that close a signal loop: a rule on `Signal(a)` that emits `b` is an edge a -> b, and a rule whose
/// edge lies on a cycle would feed itself for ever. Returns the indices of those rules in `rules`.
/// Depends on nothing but the rule types, so validation can run it over a definition's or a law's rules
/// together with those already in the world.
pub fn signal_loops<'a>(rules: impl IntoIterator<Item = &'a Rule>) -> Vec<usize> {
    let edges: Vec<(Sym, Sym, usize)> = rules.into_iter().enumerate().flat_map(|(i, r)| {
        let from = if let Trigger::Signal(a) = r.on { Some(a) } else { None };
        r.effects.iter().filter_map(move |e| match (from, e) { (Some(a), Effect::Emit { signal, .. }) => Some((a, *signal, i)), _ => None }).collect::<Vec<_>>()
    }).collect();
    let mut out = Vec::new();
    for &(a, b, i) in &edges {
        let (mut seen, mut stack) = (vec![b], vec![b]);
        let mut cyc = a == b;
        while let (false, Some(x)) = (cyc, stack.pop()) {
            for &(p, q, _) in &edges {
                if p != x { continue; }
                if q == a { cyc = true; break; }
                if !seen.contains(&q) { seen.push(q); stack.push(q); }
            }
        }
        if cyc && !out.contains(&i) { out.push(i); }
    }
    out
}
fn air_registry() -> Arc<Registry> {
    let mut r = Registry::default();
    r.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() });
    r.rebuild(&[]);
    Arc::new(r)
}
impl Default for RuleIndex {
    fn default() -> Self { RuleIndex::compile(air_registry(), &[], &People::default()) }
}
/// What villagers and the player are made of, for law selectors that test properties (they are not species).
#[derive(Clone, Copy, Default)]
pub struct People { pub villager: Props, pub player: Props }

/// The compiled index, shared. The default is one empty index for everybody, so that an `Engine::default()`
/// (made every time the engine is taken out of the world) allocates nothing.
#[derive(Clone)]
pub struct SharedIndex(pub Arc<RuleIndex>);
impl Default for SharedIndex {
    fn default() -> Self { static EMPTY: std::sync::LazyLock<Arc<RuleIndex>> = std::sync::LazyLock::new(|| Arc::new(RuleIndex::default())); SharedIndex(EMPTY.clone()) }
}
impl std::ops::Deref for SharedIndex { type Target = RuleIndex; fn deref(&self) -> &RuleIndex { &self.0 } }

/// Property changes of all active world-wide laws in LawId order, scaled by strength, for `Registry::rebuild`.
pub fn scaled_mods(laws: &[Law]) -> Vec<PropMod> {
    let mut act: Vec<&Law> = laws.iter().filter(|w| matches!(w.status, LawStatus::Active | LawStatus::Locked) && w.scope == LawScope::World).collect();
    act.sort_by_key(|w| w.id);
    let mut out = Vec::new();
    for w in act.into_iter().take(l::ACTIVE_LAWS) {
        let s = strength(w);
        for m in w.mods.iter().take(l::MODS_PER_LAW) {
            let mut m = m.clone();
            if matches!(m.op, Math::Add | Math::Sub) { m.v = ((m.v as u32 * s + 50) / 100) as u8; }
            out.push(m);
        }
    }
    out
}
/// A strength of 0 means "not set" and counts as full strength.
fn strength(w: &Law) -> u32 { if w.strength == 0 { 100 } else { w.strength.min(100) as u32 } }

impl RuleIndex {
    #[inline] pub fn slot_block(&self, b: BlockId) -> u32 { b.0 as u32 }
    #[inline] pub fn slot_species(&self, i: u16) -> u32 { self.nb + (i as u32).min(self.ns.saturating_sub(1)) }
    #[inline] pub fn slot_item(&self, i: u16) -> u32 { self.nb + self.ns + i as u32 }
    #[inline] pub fn slot_spell(&self, i: u16) -> u32 { self.nb + self.ns + self.ni + i as u32 }
    #[inline] pub fn slot_villager(&self) -> u32 { self.nb + self.ns + self.ni + self.nsp }
    #[inline] pub fn slot_player(&self) -> u32 { self.nb + self.ns + self.ni + self.nsp + 1 }
    /// Slot of a living thing or dropped item.
    #[inline] pub fn slot_ent(&self, kind: Kinds, def: u16) -> u32 {
        if kind.0 & Kinds::PLAYER.0 != 0 { self.slot_player() }
        else if kind.0 & Kinds::VILLAGER.0 != 0 { self.slot_villager() }
        else if kind.0 & Kinds::ITEM.0 != 0 { if (def as u32) < self.ni { self.slot_item(def) } else { u32::MAX } }
        else if kind.0 & Kinds::CREATURE.0 != 0 && (def as u32) < self.ns { self.nb + def as u32 }
        else { u32::MAX }
    }
    #[inline] pub fn mask_of(&self, slot: u32) -> u32 { self.mask.get(slot as usize).copied().unwrap_or(0) }
    #[inline] pub fn mask_block(&self, b: BlockId) -> u32 { if (b.0 as u32) < self.nb { self.mask[b.0 as usize] } else { 0 } }
    /// Rules of one definition for one trigger kind: its own first, then laws by (LawId, slot).
    #[inline] pub fn rules_of(&self, slot: u32, trig: usize) -> &[u32] {
        let s = slot as usize;
        if s >= self.start.len() { return &[]; }
        let (base, o) = (self.start[s] as usize, &self.offs[s]);
        &self.flat[base + o[trig] as usize..base + o[trig + 1] as usize]
    }
    /// A rule that carries a name (taught through `Effect::Teach`).
    pub fn named(&self, id: Sym) -> Option<u32> {
        let i = self.named.partition_point(|x| x.0 < id);
        self.named.get(i).filter(|x| x.0 == id).map(|x| x.1)
    }
    pub fn sapling_tree(&self, b: BlockId) -> Option<u16> { self.saplings.binary_search_by_key(&b, |x| x.0).ok().map(|i| self.saplings[i].1) }
    #[inline] pub fn bprops(&self, b: BlockId) -> &Props { self.reg.bprops(b) }
    /// The level nibble of this block is free for fuel left, growth stage or charge range: it is not a fluid
    /// depth and not the facing of a slab, stair, door or ladder (docs/build/meshing.md).
    #[inline] pub fn free_level(&self, b: BlockId) -> bool { self.mask_block(b) & (BIT_FLUID | BIT_ORIENT) == 0 }
    #[inline] pub fn oriented(&self, b: BlockId) -> bool { self.mask_block(b) & BIT_ORIENT != 0 }

    pub fn compile(reg: Arc<Registry>, laws: &[Law], people: &People) -> RuleIndex {
        let (nb, ns, ni, nsp) = (reg.blocks.len(), reg.species.len(), reg.items.len(), reg.spells.len());
        let total = nb + ns + ni + nsp + 2;
        let (villager_slot, player_slot) = (total - 2, total - 1);
        let mut per: Vec<Vec<(u8, u32)>> = vec![Vec::new(); total];
        let mut rules: Vec<CRule> = Vec::new();
        let mut own = |slot: usize, salt: u64, key: Sym, rs: &[Rule], rules: &mut Vec<CRule>| {
            for (j, r) in rs.iter().take(l::RULES_PER_DEF).enumerate() {
                per[slot].push((r.on.index() as u8, rules.len() as u32));
                rules.push(CRule { rule: r.clone(), uid: hash2(hash2(salt, key.stable_hash()), j as u64), law: LawId(0), from_law: false, scope: LawScope::World, chance: r.chance.min(10_000), owner: key, dead: false });
            }
        };
        for (i, d) in reg.blocks.iter().enumerate().skip(1) { if d.key.is_some() { own(i, 1, d.key, &d.rules, &mut rules); } }
        for (i, d) in reg.species.iter().enumerate() { own(nb + i, 2, d.key, &d.rules, &mut rules); }
        for (i, d) in reg.items.iter().enumerate() { own(nb + ns + i, 3, d.key, &d.rules, &mut rules); }
        for (i, d) in reg.spells.iter().enumerate() { own(nb + ns + ni + i, 4, d.key, &d.rules, &mut rules); }

        let mut act: Vec<&Law> = laws.iter().filter(|w| matches!(w.status, LawStatus::Active | LawStatus::Locked)).collect();
        act.sort_by_key(|w| w.id);
        act.truncate(l::ACTIVE_LAWS);
        let first_law_rule = rules.len();
        // a villager or the player: the species of that name when the content has one, else their own properties;
        // either way they carry their name as key and as tag
        let person = |key: &str, own: Props| { let k = Sym::new(key); let (mut tags, props) = reg.species_ix.get(&k).map(|i| (reg.species[*i as usize].tags.clone(), reg.eff_species.get(*i as usize).copied().unwrap_or(own))).unwrap_or((Vec::new(), own)); if !tags.contains(&k) { tags.push(k); } (k, tags, props) };
        let (villager, player) = (person("villager", people.villager), person("player", people.player));
        for w in act {
            let s = strength(w);
            for (j, lr) in w.rules.iter().take(l::RULES_PER_LAW).enumerate() {
                let idx = rules.len() as u32;
                let chance = (lr.rule.chance.min(10_000) as u32 * s / 100) as u16;
                rules.push(CRule { rule: lr.rule.clone(), uid: hash2(hash2(5, w.key.stable_hash() ^ ((w.id.0 as u64) << 32)), j as u64), law: w.id, from_law: true, scope: w.scope, chance, owner: w.key, dead: false });
                let (t, h) = (lr.rule.on.index() as u8, &lr.host);
                if h.kinds.matches(Kinds::BLOCK) {
                    for (i, d) in reg.blocks.iter().enumerate().skip(1) {
                        if d.key.is_some() && h.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[i]) { per[i].push((t, idx)); }
                    }
                }
                if h.kinds.matches(Kinds::CREATURE) {
                    for (i, d) in reg.species.iter().enumerate() { if h.matches(Kinds::CREATURE, d.key, &d.tags, &reg.eff_species[i]) { per[nb + i].push((t, idx)); } }
                }
                if h.kinds.matches(Kinds::ITEM) {
                    for (i, d) in reg.items.iter().enumerate() { if h.matches(Kinds::ITEM, d.key, &d.tags, &reg.eff_items[i]) { per[nb + ns + i].push((t, idx)); } }
                }
                if h.kinds.matches(Kinds::SPELL) {
                    for (i, d) in reg.spells.iter().enumerate() { if h.matches(Kinds::SPELL, d.key, &d.tags, &d.props) { per[nb + ns + ni + i].push((t, idx)); } }
                }
                if h.matches(Kinds::VILLAGER, villager.0, &villager.1, &villager.2) { per[villager_slot].push((t, idx)); }
                if h.matches(Kinds::PLAYER, player.0, &player.1, &player.2) { per[player_slot].push((t, idx)); }
            }
        }
        let law_rules = (rules.len() - first_law_rule) as u32;

        // Rules on a signal cycle never run.
        let mut rejected = Vec::new();
        for i in signal_loops(rules.iter().map(|r| &r.rule)) {
            rules[i].dead = true;
            let Trigger::Signal(a) = rules[i].rule.on else { continue };
            rejected.push(format!("{}: signal {} feeds itself, rule dropped", rules[i].owner, a));
        }

        let (mut flat, mut start, mut offs, mut mask) = (Vec::new(), Vec::with_capacity(total), Vec::with_capacity(total), vec![0u32; total]);
        let mut signal_blocks = Vec::new();
        for (slot, list) in per.iter_mut().enumerate() {
            list.sort_by_key(|x| x.0); // stable: own rules first, then (LawId, slot)
            start.push(flat.len() as u32);
            let mut o = [0u16; NT + 1];
            for &(t, ri) in list.iter() {
                o[t as usize + 1] += 1; mask[slot] |= 1 << t; flat.push(ri);
                if slot < nb && let Trigger::Signal(s) = rules[ri as usize].rule.on { signal_blocks.push((s, BlockId(slot as u16))); }
            }
            for t in 0..NT { o[t + 1] += o[t]; }
            offs.push(o);
        }
        signal_blocks.sort(); signal_blocks.dedup();
        let mut any_block = 0;
        for (i, p) in reg.eff_blocks.iter().enumerate().take(nb).skip(1) {
            mask[i] |= native_bits(p);
            if matches!(reg.blocks[i].shape, Shape::Slab | Shape::Stairs | Shape::Door | Shape::Ladder) { mask[i] |= BIT_ORIENT; }
            any_block |= mask[i];
        }
        let mut named: Vec<(Sym, u32)> = rules.iter().enumerate().filter(|(_, r)| r.rule.id.is_some()).map(|(i, r)| (r.rule.id, i as u32)).collect();
        named.sort(); named.dedup_by_key(|x| x.0);
        let mut watches: Vec<(CounterKey, Cmp, i32)> = Vec::new();
        for r in &rules { if let Trigger::Counter { key, cmp, v } = r.rule.on && !watches.contains(&(key, cmp, v)) { watches.push((key, cmp, v)); } }
        let mut saplings: Vec<(BlockId, u16)> = reg.trees.iter().enumerate().filter(|(_, t)| t.sapling.is_some() && reg.block_ix.contains_key(&t.sapling)).map(|(i, t)| (reg.block_id(t.sapling), i as u16)).collect();
        saplings.sort(); saplings.dedup_by_key(|x| x.0);
        RuleIndex { reg, rules, flat, start, offs, mask, nb: nb as u32, ns: ns as u32, ni: ni as u32, nsp: nsp as u32, any_block, named, signal_blocks, watches, saplings, rejected, law_rules }
    }

    /// Fingerprint of the whole index and the effective properties (law revert test, debugging). Not for hot paths.
    pub fn content_hash(&self) -> u64 {
        let mut h = hash2(self.rules.len() as u64, self.flat.len() as u64);
        for r in &self.rules { h = hash2(h, r.uid ^ ((r.chance as u64) << 48) ^ r.dead as u64); h = hash2(h, hash_str(&format!("{:?}{:?}", r.rule, r.scope))); }
        for (i, x) in self.flat.iter().enumerate() { h = hash2(h, ((i as u64) << 32) | *x as u64); }
        for (i, o) in self.offs.iter().enumerate() { for t in o { h = hash2(h, ((i as u64) << 16) | *t as u64); } }
        for m in &self.mask { h = hash2(h, *m as u64); }
        for list in [&self.reg.eff_blocks, &self.reg.eff_species, &self.reg.eff_items] { for p in list.iter() { for c in p.0.chunks(8) { h = hash2(h, u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])); } } }
        h
    }
}

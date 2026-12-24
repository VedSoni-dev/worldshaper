//! Running one rule: trigger payload, chance, cooldown, conditions, then effects against the three budgets.
use super::{engine::*, index::*};
use ws_types::{glam::Vec3, limits as l, *};

/// The host a trigger fired on and what came with it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctx {
    pub host: Subject, pub slot: u32, pub pos: BlockPos, pub key: u64,
    pub other: Subject, pub target: Subject, pub depth: u8,
    /// Definition slot of `other` when it no longer exists.
    pub oslot: u32,
    /// The host cell (AIR for anything else).
    pub cell: Cell,
    pub me: Option<EntRef>,
}
impl Ctx {
    pub fn cell(pos: BlockPos, c: Cell) -> Ctx { Ctx { host: Subject::Cell(pos), slot: c.block().0 as u32, pos, key: cell_key(pos), other: Subject::None, target: Subject::None, depth: 0, oslot: u32::MAX, cell: c, me: None } }
}

/// A subject looked up: enough to test selectors and conditions.
pub(crate) struct Info { pub kind: Kinds, pub key: Sym, tags: (u8, u16), pub props: Props, pub flags: u8, pub level: u8, pub pos: BlockPos, pub hp_pct: u8, pub holding: Thing, pub owner: EntityId }
impl Info {
    fn tags<'a>(&self, reg: &'a Registry) -> &'a [Sym] {
        let i = self.tags.1 as usize;
        match self.tags.0 { 0 => reg.blocks.get(i).map(|d| &d.tags[..]), 1 => reg.species.get(i).map(|d| &d.tags[..]), 2 => reg.items.get(i).map(|d| &d.tags[..]), 3 => reg.spells.get(i).map(|d| &d.tags[..]), _ => None }.unwrap_or(&[])
    }
}
#[inline] pub(crate) fn is_wet(c: Cell, p: &Props) -> bool { c.has(Flag::Wet) || p.has(Prop::Wet) }
/// The level nibble of this cell can hold a charge range: not a fluid depth, a growth stage, a facing or fuel left.
#[inline] pub(crate) fn stores_level(ix: &RuleIndex, c: Cell) -> bool { ix.free_level(c.block()) && !ix.bprops(c.block()).has(Prop::Growth) && !c.has(Flag::Burning) }
/// The cell set alight, or None when it cannot burn (not flammable, wet, already burning).
pub(crate) fn ignited(ix: &RuleIndex, c: Cell) -> Option<Cell> {
    if c.is_air() || c.has(Flag::Burning) { return None; }
    let p = ix.bprops(c.block());
    if (!p.has(Prop::Flammable) && !p.has(Prop::Fuel)) || is_wet(c, p) || p.has(Prop::Fluid) { return None; }
    // level = fuel left, except where the level is the facing: those burn out by chance instead (fire.rs)
    let level = if ix.oriented(c.block()) { c.level() } else { fuel_steps(p) };
    Some(Cell::with(c.block(), level, (c.flags() | Flag::Burning as u8) & !(Flag::Charged as u8)))
}
/// Fire steps a block burns for: 1 + 14 x Fuel / 100.
#[inline] pub(crate) fn fuel_steps(p: &Props) -> u8 { 1 + (14 * p.get(Prop::Fuel) as u32 / 100) as u8 }
#[inline] pub(crate) fn sel_any(s: &Sel) -> bool { s.kinds.0 == 0 && s.id.is_none() && s.tag.is_none() && s.need.is_empty() }
#[inline] pub(crate) fn sel_cell(ix: &RuleIndex, s: &Sel, c: Cell) -> bool {
    let b = c.block();
    if b.is_air() || b.0 as u32 >= ix.nb { return false; }
    let d = &ix.reg.blocks[b.0 as usize];
    s.matches(Kinds::BLOCK, d.key, &d.tags, ix.bprops(b))
}
/// Which worlds a selector can match in: (cells, entities).
fn sel_domain(ix: &RuleIndex, s: &Sel) -> (bool, bool) {
    if s.id.is_some() { let b = ix.reg.block_ix.contains_key(&s.id); return (b, !b || ix.reg.item_ix.contains_key(&s.id) || ix.reg.species_ix.contains_key(&s.id)); }
    (s.kinds.matches(Kinds::BLOCK), s.kinds.0 == 0 || s.kinds.0 & !Kinds::BLOCK.0 != 0)
}
pub(crate) fn info<W: Sim>(ix: &RuleIndex, w: &W, s: Subject) -> Option<Info> {
    let reg = &ix.reg;
    match s {
        Subject::None => None,
        Subject::Cell(p) => {
            let c = w.cell(p); let b = c.block();
            if b.is_air() || b.0 as u32 >= ix.nb { return None; }
            let pr = ix.bprops(b);
            Some(Info { kind: Kinds::BLOCK, key: reg.blocks[b.0 as usize].key, tags: (0, b.0), props: *pr, flags: c.flags() | if pr.has(Prop::Wet) { Flag::Wet as u8 } else { 0 }, level: c.level(), pos: p, hp_pct: 100, holding: Thing::default(), owner: EntityId::NONE })
        }
        Subject::Ent(id) => w.ent(id).map(|e| ent_info(&e)),
        Subject::Held { holder, item } => { let d = reg.items.get(item as usize)?; Some(Info { kind: Kinds::ITEM, key: d.key, tags: (2, item), props: reg.eff_items.get(item as usize).copied().unwrap_or(d.props), flags: 0, level: 0, pos: w.ent(holder).map(|e| e.cell()).unwrap_or_default(), hp_pct: 100, holding: Thing::default(), owner: holder }) }
        Subject::Spell { caster, spell } => { let d = reg.spells.get(spell as usize)?; Some(Info { kind: Kinds::SPELL, key: d.key, tags: (3, spell), props: d.props, flags: 0, level: 0, pos: w.ent(caster).map(|e| e.cell()).unwrap_or_default(), hp_pct: 100, holding: Thing::default(), owner: caster }) }
    }
}
fn ent_info(e: &EntRef) -> Info {
    let tags = if e.kind.0 & Kinds::ITEM.0 != 0 { (2, e.def) } else if e.kind.0 & (Kinds::CREATURE.0 | Kinds::VILLAGER.0) != 0 { (1, e.def) } else { (9, 0) };
    Info { kind: e.kind, key: e.key, tags, props: e.props, flags: e.flags, level: 0, pos: e.cell(), hp_pct: if e.hp_max == 0 { 0 } else { (e.hp as u32 * 100 / e.hp_max as u32).min(100) as u8 }, holding: e.holding, owner: e.owner }
}
/// Like `info`, but something that is already gone (a killed creature, a broken block) is described by its definition.
fn info_cx<W: Sim>(ix: &RuleIndex, w: &W, cx: &Ctx, s: Subject) -> Option<Info> {
    info(ix, w, s).or_else(|| {
        if s == Subject::None || s != cx.other || cx.oslot == u32::MAX { return None; }
        let (reg, slot) = (&ix.reg, cx.oslot);
        if slot < ix.nb { let d = reg.blocks.get(slot as usize)?; return Some(Info { kind: Kinds::BLOCK, key: d.key, tags: (0, slot as u16), props: *ix.bprops(BlockId(slot as u16)), flags: 0, level: 0, pos: cx.pos, hp_pct: 0, holding: Thing::default(), owner: EntityId::NONE }); }
        let i = slot - ix.nb;
        let d = reg.species.get(i as usize)?;
        Some(Info { kind: Kinds::CREATURE, key: d.key, tags: (1, i as u16), props: reg.eff_species.get(i as usize).copied().unwrap_or(d.props), flags: 0, level: 0, pos: cx.pos, hp_pct: 0, holding: Thing::default(), owner: EntityId::NONE })
    })
}
fn sel_subject<W: Sim>(ix: &RuleIndex, w: &W, cx: &Ctx, s: &Sel, who: Subject) -> bool {
    if sel_any(s) { return true; }
    info_cx(ix, w, cx, who).is_some_and(|i| s.matches(i.kind, i.key, i.tags(&ix.reg), &i.props))
}
fn who<W: Sim>(w: &W, cx: &Ctx, who: Who) -> Subject {
    match who {
        Who::Me => cx.host, Who::Other => cx.other, Who::Target => cx.target,
        Who::Owner => match cx.host {
            Subject::Held { holder, .. } => Subject::Ent(holder), Subject::Spell { caster, .. } => Subject::Ent(caster),
            Subject::Ent(id) => { let o = cx.me.map(|e| e.owner).or_else(|| w.ent(id).map(|e| e.owner)).unwrap_or(EntityId::NONE); if o.is_none() { Subject::None } else { Subject::Ent(o) } }
            _ => Subject::None,
        },
    }
}
fn pos_of<W: Sim>(w: &W, cx: &Ctx, s: Subject) -> Option<BlockPos> {
    match s { Subject::None => None, Subject::Cell(p) => Some(p), s if s == cx.host => Some(cx.pos), s => w.ent(s.actor()).map(|e| e.cell()) }
}
/// Day windows as fractions of a day in 1/1000: 0 = sunrise, 500 = sunset.
pub(crate) fn phase_now(env: &Env, p: Phase) -> bool {
    let t = env.day_tick * 1000 / env.day_len;
    match p { Phase::Dawn => !(40..960).contains(&t), Phase::Day => t < 500, Phase::Noon => (220..280).contains(&t), Phase::Dusk => (460..540).contains(&t), Phase::Night => t >= 500, Phase::Moonrise => (500..580).contains(&t), Phase::Midnight => (720..780).contains(&t) }
}

fn trig_ok<W: Sim>(ix: &RuleIndex, w: &W, on: &Trigger, trig: &Trig, cx: &Ctx, now: u64) -> bool {
    match (on, trig) {
        (Trigger::Every { ticks }, _) => { let t = (*ticks).max(l::MIN_EVERY) as u64; (now + cx.key % t) % t == 0 }
        (Trigger::Broken { by } | Trigger::Touched { by } | Trigger::Hit { by } | Trigger::Died { by }, _) => sel_subject(ix, w, cx, by, cx.other),
        (Trigger::Strikes { what } | Trigger::Ate { what } | Trigger::Killed { what } | Trigger::Sees { what }, _) => sel_subject(ix, w, cx, what, cx.other),
        (Trigger::FlagSet(a), Trig::FlagSet(b)) | (Trigger::FlagCleared(a), Trig::FlagCleared(b)) => a == b,
        (Trigger::Hears { min_r }, Trig::Hears(r)) => r >= min_r,
        (Trigger::DayPhase(a), Trig::DayPhase(b)) => a == b,
        (Trigger::Weather(a), Trig::Weather(b)) => a == b,
        (Trigger::Counter { key, cmp, v }, Trig::Counter { key: k, old, new }) => key == k && !cmp.test(*old, *v) && cmp.test(*new, *v),
        (Trigger::Spoken { topic }, Trig::Spoken(t)) => topic.is_none() || topic == t,
        (Trigger::Signal(a), Trig::Signal(b)) => a == b,
        _ => true,
    }
}

/// Run every rule a host has for this trigger, plus rules it was taught.
pub(crate) fn fire<W: Sim>(e: &mut Engine, ix: &RuleIndex, w: &mut W, cx: &Ctx, trig: &Trig) {
    for &ri in ix.rules_of(cx.slot, trig.index()) { if !one(e, ix, w, cx, trig, &ix.rules[ri as usize], true, 100) { return; } }
    if let Subject::Ent(id) = cx.host && !e.sv.learned.is_empty() && let Some(names) = e.sv.learned.get(&id.0) {
        let mut known = [Sym::NONE; 4];
        for (k, n) in names.iter().take(4).enumerate() { known[k] = *n; }
        for n in known { if n.is_some() && let Some(ri) = ix.named(n) && ix.rules[ri as usize].rule.on.index() == trig.index() && !one(e, ix, w, cx, trig, &ix.rules[ri as usize], true, 100) { return; } }
    }
}

/// One rule. False = the evaluation cap of this tick is reached.
pub(crate) fn one<W: Sim>(e: &mut Engine, ix: &RuleIndex, w: &mut W, cx: &Ctx, trig: &Trig, cr: &CRule, bucket: bool, power: u8) -> bool {
    if e.stats.evals >= l::RULE_EVALS_PER_TICK { e.starved = true; return false; }
    e.stats.evals += 1;
    let now = e.env.now;
    if cr.dead || !trig_ok(ix, w, &cr.rule.on, trig, cx, now) { return true; }
    if cr.from_law && cr.scope != LawScope::World && !cr.scope.contains(cx.pos) { return true; }
    let mut chance = cr.chance as u64;
    if e.sv.runaways > 0 && e.sv.buckets.get(&cr.uid).is_some_and(|b| b.runaway) { chance /= 4; }
    if chance < 10_000 && roll(e.env.seed, now, cx.key, cr.uid) % 10_000 >= chance { return true; }
    let cd = cr.rule.cooldown as u64;
    // cell hosts share a cooldown per visitor, or per section when nobody is involved
    let ck = (match (cx.host, cx.other) { (Subject::Cell(_), Subject::Ent(o)) => o.0 as u64 | 1 << 62, (Subject::Cell(p), _) => sec_key(p.section()) | 1 << 63, _ => cx.key }, cr.uid);
    if cd > 0 && e.sv.cool.get(&ck).is_some_and(|ready| now < *ready) { return true; }
    for c in &cr.rule.conds { if cond(e, ix, w, cx, &c.c) == c.not { return true; } }
    if cd > 0 && (e.sv.cool.len() < 32_768 || e.sv.cool.contains_key(&ck)) { e.sv.cool.insert(ck, now + cd); }
    e.stats.fired += 1;
    let mut denied = false;
    for (k, ef) in cr.rule.effects.iter().enumerate() {
        if denied && ef.cost() > 0 { continue; }
        if effect(e, ix, w, cx, if bucket { Some(cr) } else { None }, ef, cr.uid ^ (k as u64 + 1) << 56, power) == Out::Denied {
            denied = true;
            if !matches!(trig, Trig::RandomTick | Trig::Every | Trig::DayPhase(_) | Trig::Weather(_) | Trig::Counter { .. } | Trig::NeighborChanged) { e.fizzle(w, cx.pos); }
        }
    }
    true
}

fn subject_prop<W: Sim>(ix: &RuleIndex, w: &W, cx: &Ctx, s: Subject, p: Prop) -> Option<u8> {
    if s == cx.host { if let Some(m) = &cx.me { return Some(m.props.get(p)); } if let Subject::Cell(_) = s { return Some(ix.bprops(cx.cell.block()).get(p)); } }
    info_cx(ix, w, cx, s).map(|i| i.props.get(p))
}

fn cond<W: Sim>(e: &mut Engine, ix: &RuleIndex, w: &W, cx: &Ctx, c: &Cond) -> bool {
    match c {
        Cond::Prop { who: x, prop, cmp, v } => subject_prop(ix, w, cx, who(w, cx, *x), *prop).is_some_and(|a| cmp.test(a, *v)),
        Cond::Flag { who: x, flag } => info(ix, w, who(w, cx, *x)).is_some_and(|i| i.flags & *flag as u8 != 0),
        Cond::Level { who: x, cmp, v } => info(ix, w, who(w, cx, *x)).is_some_and(|i| cmp.test(i.level, *v)),
        Cond::Is { who: x, sel } => { let s = who(w, cx, *x); s != Subject::None && info_cx(ix, w, cx, s).is_some_and(|i| sel.matches(i.kind, i.key, i.tags(&ix.reg), &i.props)) }
        Cond::Near { what, r, cmp, n } => {
            // stop counting as soon as the comparison is decided
            let stop = match cmp { Cmp::Ge | Cmp::Lt => *n, Cmp::Gt | Cmp::Le | Cmp::Eq => n.saturating_add(1) }.clamp(1, 16);
            cmp.test(count_near(e, ix, w, cx, what, (*r).clamp(1, l::EFFECT_RADIUS) as i32, stop), *n)
        }
        Cond::Adjacent { what, dirs } => Face::ALL.iter().any(|f| (*dirs == 0 || dirs & 1 << *f as u8 != 0) && sel_cell(ix, what, w.cell(cx.pos.step(*f)))),
        Cond::Light { cmp, v } => { let p = if matches!(cx.host, Subject::Cell(_)) && ix.bprops(cx.cell.block()).get(Prop::Opaque) >= 50 { cx.pos.up() } else { cx.pos }; cmp.test(w.light(p), *v) }
        Cond::Phase(p) => phase_now(&e.env, *p),
        Cond::Weather(k) => e.env.weather == *k,
        Cond::Biome(b) => w.biome(cx.pos.x, cx.pos.z) == *b,
        Cond::Height { cmp, y } => cmp.test(cx.pos.y, *y as i32),
        Cond::Health { who: x, cmp, pct } => info(ix, w, who(w, cx, *x)).is_some_and(|i| cmp.test(i.hp_pct, *pct)),
        Cond::Holding { who: x, what } => info(ix, w, who(w, cx, *x)).is_some_and(|i| {
            let t = i.holding;
            t.key.is_some() && what.matches(if t.kind == ThingKind::Block { Kinds::BLOCK } else { Kinds::ITEM }, t.key, ix.reg.tags(t), &ix.reg.props(t))
        }),
        Cond::Counter { key, cmp, v } => cmp.test(e.counter(*key, cx.pos, cx.host), *v),
    }
}

/// Things matching `sel` within `r` of the host (itself excluded), counted up to `stop`.
fn count_near<W: Sim>(e: &mut Engine, ix: &RuleIndex, w: &W, cx: &Ctx, sel: &Sel, r: i32, stop: u8) -> u8 {
    let (cells, ents) = sel_domain(ix, sel);
    let mut n = 0u8;
    if ents {
        let mut ids = std::mem::take(&mut e.ids); ids.clear();
        w.near(cx.pos.center(), r as f32, 64, &mut ids);
        for id in &ids {
            if Subject::Ent(*id) == cx.host { continue; }
            if let Some(x) = w.ent(*id) { let i = ent_info(&x); if sel.matches(i.kind, i.key, i.tags(&ix.reg), &i.props) { n += 1; if n >= stop { break; } } }
        }
        ids.clear(); e.ids = ids;
    }
    if cells && n < stop {
        if sel.id.is_some() { // exact block: ask the palettes first
            let b = ix.reg.block_id(sel.id);
            let (lo, hi) = (cx.pos.offset(-r, -r, -r).section(), cx.pos.offset(r, r, r).section());
            let mut any = false;
            'p: for sy in lo.y..=hi.y { for sz in lo.z..=hi.z { for sx in lo.x..=hi.x { if w.section_count(SectionPos::new(sx, sy, sz), b) > 0 { any = true; break 'p; } } } }
            if !any { return n; }
        }
        let (mut last, mut last_ok) = (u32::MAX, false);
        'scan: for dy in -r..=r { for dz in -r..=r { for dx in -r..=r {
            if dx == 0 && dy == 0 && dz == 0 { continue; }
            if e.stats.probes >= PROBES_PER_TICK { break 'scan; }
            e.stats.probes += 1;
            let c = w.cell(cx.pos.offset(dx, dy, dz));
            if c.is_air() { continue; }
            if c.0 != last { last = c.0; last_ok = sel_cell(ix, sel, c); }
            if last_ok { n += 1; if n >= stop { break 'scan; } }
        } } }
    }
    n
}

/// Subjects a `Where` points at.
fn targets<W: Sim>(e: &mut Engine, ix: &RuleIndex, w: &W, cx: &Ctx, at: &Where, salt: u64, out: &mut ArrayVec<Subject, 16>) {
    match at {
        Where::Here => out.push(cx.host),
        Where::Above => out.push(Subject::Cell(cx.pos.up())),
        Where::Below => out.push(Subject::Cell(cx.pos.down())),
        Where::Other => if cx.other != Subject::None { out.push(cx.other) },
        Where::Target => if cx.target != Subject::None { out.push(cx.target) },
        Where::Offset(x, y, z) => out.push(Subject::Cell(cx.pos.offset(*x as i32, *y as i32, *z as i32))),
        Where::RandomNear { r, sel } | Where::Ring { r, sel, .. } => {
            let max = if let Where::Ring { max, .. } = at { (*max).clamp(1, l::RING_MAX) as usize } else { 1 };
            let r = (*r).clamp(1, l::EFFECT_RADIUS) as i32;
            let (cells, ents) = sel_domain(ix, sel);
            let seed = roll(e.env.seed, e.env.now, cx.key, salt);
            if ents && !(cells && sel.kinds.0 == 0 && sel.id.is_none()) {
                let mut ids = std::mem::take(&mut e.ids); ids.clear();
                w.near(cx.pos.center(), r as f32, 64, &mut ids);
                let n = ids.len();
                for k in 0..n {
                    let id = ids[(k + seed as usize % n.max(1)) % n];
                    if Subject::Ent(id) == cx.host { continue; }
                    if let Some(x) = w.ent(id) { let i = ent_info(&x); if sel.matches(i.kind, i.key, i.tags(&ix.reg), &i.props) { out.push(Subject::Ent(id)); if out.len() >= max { break; } } }
                }
                ids.clear(); e.ids = ids;
            }
            if cells && out.len() < max {
                let side = 2 * r + 1; let total = (side * side * side) as u64;
                let (start, mut last, mut last_ok) = (seed % total, u32::MAX, false);
                for k in 0..total {
                    if e.stats.probes >= PROBES_PER_TICK { break; }
                    e.stats.probes += 1;
                    let i = ((start + k) % total) as i32;
                    let p = cx.pos.offset(i % side - r, i / (side * side) - r, (i / side) % side - r);
                    if p == cx.pos && matches!(cx.host, Subject::Cell(_)) { continue; }
                    let c = w.cell(p);
                    if c.is_air() { continue; }
                    if c.0 != last { last = c.0; last_ok = sel_cell(ix, sel, c); }
                    if last_ok { out.push(Subject::Cell(p)); if out.len() >= max { break; } }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Out { Done, Nothing, Denied }

fn scale(v: u8, power: u8) -> u16 { if power >= 100 || v == 0 { v as u16 } else { ((v as u32 * power as u32 + 50) / 100).max(1) as u16 } }
/// A place to stand within `r` of `at`: solid below, two free cells.
pub(crate) fn standable<W: Sim>(ix: &RuleIndex, w: &W, at: BlockPos, r: i32, seed: u64) -> Option<BlockPos> {
    let solid = |p: BlockPos| { let c = w.cell(p); !c.is_air() && ix.bprops(c.block()).get(Prop::Solid) >= 50 };
    let harmful = |p: BlockPos| { let c = w.cell(p); !c.is_air() && { let pr = ix.bprops(c.block()); pr.get(Prop::Heat) >= 40 || pr.has(Prop::Fluid) || c.has(Flag::Burning) } };
    for k in 0..12u64 {
        let h = roll(seed, k, 0x7E1E, 3);
        let (dx, dz) = if r == 0 { (0, 0) } else { ((h % (2 * r as u64 + 1)) as i32 - r, ((h >> 20) % (2 * r as u64 + 1)) as i32 - r) };
        for dy in [0, 1, -1, 2, -2, 3, -3, 4, -4, -5, -6] {
            let p = at.offset(dx, dy, dz);
            if p.y > 0 && p.y < WORLD_HEIGHT - 2 && w.loaded(p) && solid(p.down()) && !solid(p) && !solid(p.up()) && !harmful(p) && !harmful(p.down()) { return Some(p); }
        }
    }
    None
}

fn effect<W: Sim>(e: &mut Engine, ix: &RuleIndex, w: &mut W, cx: &Ctx, cr: Option<&CRule>, ef: &Effect, salt: u64, power: u8) -> Out {
    let reg = &ix.reg;
    let mut tg: ArrayVec<Subject, 16> = ArrayVec::new();
    let mut out = Out::Nothing;
    let by = cx.host.actor();
    match ef {
        Effect::SetBlock { at, to } => {
            targets(e, ix, w, cx, at, salt, &mut tg);
            for t in tg {
                let Some(p) = pos_of(w, cx, t) else { continue };
                let cur = w.cell(p);
                let nb = match to {
                    BlockRef::Air => BlockId::AIR, BlockRef::Form(f) => reg.form(cur.block(), *f),
                    BlockRef::Me => if let Subject::Cell(_) = cx.host { cx.cell.block() } else { continue },
                    BlockRef::Id(k) => match reg.block_ix.get(k) { Some(b) => *b, None => continue },
                };
                if nb == cur.block() || !w.loaded(p) || (t != cx.host && ix.bprops(cur.block()).get(Prop::Hard) >= 100) { continue; }
                if nb.0 >= FIRST_RUNTIME_BLOCK && e.census.get(nb.0 as usize).copied().unwrap_or(0) >= l::RUNTIME_BLOCK_CELLS { continue; }
                if e.edits_full() || !e.charge(cr, p, Lane::Rule, 1) { return Out::Denied; }
                if e.edit(w, p, EditOp::Block(nb), cx.host) { out = Out::Done; }
            }
        }
        Effect::SetFlag { at, flag, on } => {
            targets(e, ix, w, cx, at, salt, &mut tg);
            let cost = if *flag == Flag::Burning { 2 } else { 1 };
            for t in tg {
                match t {
                    Subject::Cell(p) => {
                        let cur = w.cell(p);
                        if cur.is_air() || Engine::apply_op(ix, cur, EditOp::Flag(*flag, *on)) == cur { continue; }
                        if e.edits_full() || !e.charge(cr, p, Lane::Rule, cost) { return Out::Denied; }
                        if e.edit(w, p, EditOp::Flag(*flag, *on), cx.host) { out = Out::Done; if *flag == Flag::Burning && *on { e.stats.ignitions += 1; e.note(w, p, EventKind::Ignited { block: reg.block(cur.block()).key }); } }
                    }
                    Subject::Ent(id) => {
                        let Some(x) = w.ent(id) else { continue };
                        if (x.flags & *flag as u8 != 0) == *on || (*flag == Flag::Burning && *on && (x.flags & Flag::Wet as u8 != 0 || x.props.has(Prop::Wet))) { continue; }
                        if !e.charge(cr, x.cell(), Lane::Rule, cost) { return Out::Denied; }
                        if w.set_ent_flag(id, *flag, *on) {
                            out = Out::Done;
                            if *flag == Flag::Wet && *on { w.set_ent_flag(id, Flag::Burning, false); }
                            e.push(Ev::on(if *on { Trig::FlagSet(*flag) } else { Trig::FlagCleared(*flag) }, t, x.cell()).by(cx.host));
                        }
                    }
                    _ => {}
                }
            }
        }
        Effect::SetLevel { at, delta } => {
            targets(e, ix, w, cx, at, salt, &mut tg);
            let d = if *delta < 0 { -(scale(delta.unsigned_abs(), power) as i8) } else { scale(*delta as u8, power) as i8 };
            for t in tg {
                let Subject::Cell(p) = t else { continue };
                let cur = w.cell(p);
                if cur.is_air() || Engine::apply_op(ix, cur, EditOp::Level(d)) == cur { continue; }
                if e.edits_full() || !e.charge(cr, p, Lane::Rule, 1) { return Out::Denied; }
                if e.edit(w, p, EditOp::Level(d), cx.host) { out = Out::Done; }
            }
        }
        Effect::Spread { to, into, dirs, count } => {
            let Subject::Cell(_) = cx.host else { return Out::Nothing };
            let nb = match to { BlockRef::Me => cx.cell.block(), BlockRef::Id(k) => match reg.block_ix.get(k) { Some(b) => *b, None => return Out::Nothing }, BlockRef::Form(f) => reg.form(cx.cell.block(), *f), BlockRef::Air => return Out::Nothing };
            if nb.is_air() || (nb.0 >= FIRST_RUNTIME_BLOCK && !e.env.creations_spread) { return Out::Nothing; }
            let solid = ix.bprops(nb).get(Prop::Solid) >= 50;
            let h = roll(e.env.seed, e.env.now, cx.key, salt);
            let mut left = (*count).clamp(1, l::SPREAD_COUNT);
            for k in 0..6 {
                let f = Face::ALL[(k + (h % 6) as usize) % 6];
                if *dirs != 0 && dirs & 1 << f as u8 == 0 { continue; }
                let p = cx.pos.step(f);
                if !w.loaded(p) || !p.in_height() { continue; }
                let cur = w.cell(p);
                // a solid spreader replaces what the selector names; anything else takes an open cell resting on it
                let ok = if solid { cur.block() != nb && sel_cell(ix, into, cur) && ix.bprops(cur.block()).get(Prop::Hard) < 100 } else { cur.is_air() && (sel_any(into) || sel_cell(ix, into, w.cell(p.down()))) };
                if !ok { continue; }
                let crowd = e.crowding(w, nb, p);
                if crowd == 0 { continue; } // census or section full: fails before charging
                if (roll(h, k as u64, 0xC40D, 1) & 0xFFFF) as u32 >= crowd { continue; }
                if e.edits_full() || !e.charge(cr, p, Lane::Rule, 2) { return Out::Denied; }
                if e.edit(w, p, EditOp::Block(nb), cx.host) { out = Out::Done; e.stats.spreads += 1; e.copies += 1; left -= 1; if left == 0 { break; } }
            }
        }
        Effect::Break { at, drop } => {
            targets(e, ix, w, cx, at, salt, &mut tg);
            for t in tg {
                let Some(p) = pos_of(w, cx, t) else { continue };
                let cur = w.cell(p);
                if cur.is_air() || ix.bprops(cur.block()).get(Prop::Hard) >= 100 { continue; }
                if e.edits_full() || !e.charge(cr, p, Lane::Rule, 2) { return Out::Denied; }
                if e.edit(w, p, EditOp::Break { drop: *drop }, cx.host) { out = Out::Done; }
            }
        }
        Effect::Explode { r, power: pw } => {
            if cx.depth >= l::CHAIN_DEPTH { return Out::Nothing; }
            let r = (*r).clamp(1, l::EFFECT_RADIUS);
            if !e.charge(cr, cx.pos, Lane::Rule, (r as u32).pow(3)) { return Out::Denied; }
            e.boom(Boom { pos: cx.pos, r, power: scale((*pw).min(100), power) as u8, depth: cx.depth + 1, by, paid: true, tries: 0 });
            out = Out::Done;
        }
        Effect::Spawn { what, count, r, inherit } => {
            let key = match what { SpawnRef::Species(k) => *k, SpawnRef::Same => match &cx.me { Some(m) if m.kind == Kinds::CREATURE => m.key, _ => return Out::Nothing } };
            let Some(&def) = reg.species_ix.get(&key) else { return Out::Nothing };
            for k in 0..(*count).clamp(1, l::SPAWN_COUNT) {
                let Some(p) = standable(ix, w, cx.pos, (*r).clamp(1, l::EFFECT_RADIUS) as i32, roll(e.env.seed, e.env.now, cx.key, salt ^ k as u64)) else { continue };
                if !e.spawn_room(w, def, p) { continue; } // census: fails before charging
                if !e.charge(cr, p, Lane::Rule, 8) { return Out::Denied; }
                if let Some(child) = w.spawn(key, Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5), by) {
                    e.note_spawn(def, p); out = Out::Done;
                    if *inherit && let Some(m) = &cx.me { e.inherit(w, m, child); }
                }
            }
        }
        Effect::Transform { who: x, into } => {
            match who(w, cx, *x) {
                Subject::Cell(p) => {
                    let Some(&nb) = reg.block_ix.get(into) else { return Out::Nothing };
                    if w.cell(p).block() == nb || !w.loaded(p) { return Out::Nothing; }
                    if e.edits_full() || !e.charge(cr, p, Lane::Rule, 4) { return Out::Denied; }
                    if e.edit(w, p, EditOp::Block(nb), cx.host) { out = Out::Done; }
                }
                Subject::Ent(id) => {
                    let Some(x) = w.ent(id) else { return Out::Nothing };
                    if x.key == *into || x.kind.0 & Kinds::PLAYER.0 != 0 { return Out::Nothing; }
                    if !e.charge(cr, x.cell(), Lane::Rule, 4) { return Out::Denied; }
                    if w.transform(id, *into) { out = Out::Done; }
                }
                _ => {}
            }
        }
        Effect::Damage { who: x, amount, kind } => if let Subject::Ent(id) = who(w, cx, *x) && *amount > 0 { w.hurt(id, scale(*amount, power), *kind, if by == id { EntityId::NONE } else { by }); out = Out::Done; },
        Effect::Heal { who: x, amount } => if let Subject::Ent(id) = who(w, cx, *x) { w.heal(id, scale(*amount, power)); out = Out::Done; },
        Effect::ModProp { who: x, prop, op, v, dur } => if let Subject::Ent(id) = who(w, cx, *x) && let Some(x) = w.ent(id) {
            let v = if matches!(op, Math::Add | Math::Sub) { scale(*v, power) as u8 } else { *v };
            if e.mod_prop(w, &x, *prop, *op, v, *dur) { out = Out::Done; }
        },
        Effect::Push { who: x, dir, force } => if let Subject::Ent(id) = who(w, cx, *x) && let Some(x) = w.ent(id) {
            let from = cx.pos.center();
            let away = { let d = x.pos + Vec3::new(0.0, 0.5, 0.0) - from; if d.length_squared() > 1e-4 { d.normalize() } else { Vec3::Y } };
            let d = match dir { PushDir::Away => away, PushDir::Toward => -away, PushDir::Up => Vec3::Y, PushDir::Down => -Vec3::Y, PushDir::Facing => facing_or_up(cx.me.map(|m| m.facing).unwrap_or(Vec3::ZERO)) };
            w.push(id, d * scale(*force, power) as f32); out = Out::Done;
        },
        Effect::Teleport { who: x, r } => if let Subject::Ent(id) = who(w, cx, *x) && let Some(x) = w.ent(id)
            && let Some(p) = standable(ix, w, x.cell(), (*r).clamp(1, 32) as i32, roll(e.env.seed, e.env.now, id.0 as u64, salt)) {
            w.teleport(id, Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5)); out = Out::Done;
        },
        Effect::Drop { item, count } => {
            let n = (*count).clamp(1, l::DROP_COUNT);
            let thing = if reg.item_ix.contains_key(item) { Thing::item(*item) } else if reg.block_ix.contains_key(item) { Thing::block(*item) } else { return Out::Nothing };
            if !e.charge(cr, cx.pos, Lane::Rule, n as u32) { return Out::Denied; }
            let at = match &cx.me { Some(m) => m.pos + Vec3::new(0.0, 0.4, 0.0), None => cx.pos.center() + Vec3::new(0.0, if ix.bprops(cx.cell.block()).get(Prop::Solid) >= 50 { 0.75 } else { 0.0 }, 0.0) };
            w.drop_item(at, thing, n as u16); out = Out::Done;
        }
        Effect::Consume => match cx.host {
            Subject::Cell(p) => if e.edit(w, p, EditOp::Block(BlockId::AIR), cx.host) { out = Out::Done; },
            Subject::Ent(id) => { w.remove(id); out = Out::Done; }
            Subject::Held { holder, item } => if let Some(d) = reg.items.get(item as usize) && w.take_held(holder, d.key) { out = Out::Done; },
            _ => {}
        },
        Effect::Goal { who: x, goal, toward, dur } => if let Subject::Ent(id) = who(w, cx, *x) {
            let t = who(w, cx, *toward);
            let at = pos_of(w, cx, t).unwrap_or(cx.pos);
            w.goal(id, *goal, t.ent().filter(|t| *t != id).unwrap_or(EntityId::NONE), at, *dur); out = Out::Done;
        },
        Effect::Feel { at, mood, delta } => {
            targets(e, ix, w, cx, at, salt, &mut tg);
            for t in tg { if let Subject::Ent(id) = t { w.feel(id, *mood, *delta); out = Out::Done; } }
        }
        Effect::Remember { who: x, fact, about } => if let Subject::Ent(id) = who(w, cx, *x) { let a = who(w, cx, *about); w.remember(id, *fact, a, pos_of(w, cx, a).unwrap_or(cx.pos)); out = Out::Done; },
        Effect::Teach { whom, r, rule } => {
            if ix.named(*rule).is_none() { return Out::Nothing; }
            let mut ids = std::mem::take(&mut e.ids); ids.clear();
            w.near(cx.pos.center(), (*r).clamp(1, 16) as f32, 64, &mut ids);
            let mut learners: ArrayVec<EntityId, 16> = ArrayVec::new();
            for id in &ids {
                if Subject::Ent(*id) == cx.host || learners.is_full() { continue; }
                let Some(x) = w.ent(*id) else { continue };
                let i = ent_info(&x);
                let slots = (x.props.get(Prop::Smart) / 25) as usize;
                let known = e.sv.learned.get(&id.0);
                if slots > known.map(|k| k.len()).unwrap_or(0) && !known.is_some_and(|k| k.contains(rule)) && whom.matches(i.kind, i.key, i.tags(reg), &i.props) { learners.push(*id); }
            }
            ids.clear(); e.ids = ids;
            if learners.is_empty() { return Out::Nothing; }
            if !e.charge(cr, cx.pos, Lane::Rule, 16) { return Out::Denied; }
            for id in learners { e.sv.learned.entry(id.0).or_default().push(*rule); }
            out = Out::Done;
        }
        Effect::Count { key, delta } => { e.count(*key, cx.pos, cx.host, *delta as i32); out = Out::Done; }
        Effect::Emit { signal, r } => {
            if cx.depth >= l::CHAIN_DEPTH { return Out::Nothing; }
            if !e.charge(cr, cx.pos, Lane::Rule, 1) { return Out::Denied; }
            e.push(Ev::area(Trig::Signal(*signal), cx.pos, (*r).clamp(1, 16)).by(cx.host).depth(cx.depth + 1));
            out = Out::Done;
        }
        Effect::Weather { kind, dur } => { if !e.charge(cr, cx.pos, Lane::Rule, 50) { return Out::Denied; } w.set_weather(*kind, (*dur).max(200)); out = Out::Done; }
        Effect::Fx { fx, sound } => { w.fx(cx.pos, *fx, *sound); out = Out::Done; }
        Effect::Say { line } => { w.say(cx.host, cx.pos, *line); out = Out::Done; }
        Effect::Record { kind } => { w.emit(cx.pos, by, EventKind::Recorded { kind: *kind }); out = Out::Done; }
    }
    out
}

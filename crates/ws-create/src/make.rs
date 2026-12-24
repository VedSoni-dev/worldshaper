//! The shared pipeline. Fusion and describe both fill a `Draft`; `finish` reacts, balances, names, paints and validates it.
use crate::{acts::{self, Act, Clause, Host, When}, color, lexicon::{Lex, Lexicon, Mat, PartKind}, naming::{self, Stem}, Made};
use serde::Deserialize;
use std::sync::OnceLock;
use ws_types::*;
use Prop as P;

pub const POWER_CAP: u32 = 40;
const CREATURE_ONLY: &[Prop] = &[P::Hunger, P::Breeds, P::Aging, P::Speed, P::Jump, P::Flying, P::Swimming, P::Burrow, P::Size, P::Aggressive, P::Fearful, P::Social, P::Curious, P::Tameable, P::Smart, P::Senses, P::Nocturnal];
const BLOCK_ONLY: &[Prop] = &[P::Solid, P::Fluid, P::Loose, P::Opaque, P::Slick, P::Climbable, P::Porous, P::Meltable, P::Freezable, P::Spread, P::Fertile];
const BLEND: &[Prop] = &[P::Hard, P::Mass, P::Size, P::Speed, P::Brittle, P::Opaque, P::Value];
const HEAVY: &[Prop] = &[P::Heat, P::Cold, P::Toxic, P::Sharp, P::Aggressive, P::Spread, P::Charged, P::Magic, P::Explosive];
const MID: &[Prop] = &[P::Alive, P::Speed, P::Glow, P::Fluid, P::Flying, P::Size, P::Growth];

pub fn legal(kind: ThingKind, p: Prop) -> bool {
    match kind { ThingKind::Block => !CREATURE_ONLY.contains(&p), ThingKind::Item => !CREATURE_ONLY.contains(&p) && !BLOCK_ONLY.contains(&p), ThingKind::Creature => !BLOCK_ONLY.contains(&p) && !matches!(p, P::Hard | P::Brittle),
        // A spell keeps only what it can throw.
        ThingKind::Spell => matches!(p, P::Magic | P::Heat | P::Cold | P::Wet | P::Charged | P::Toxic | P::Glow | P::Healing | P::Sacred | P::Dread | P::Charm | P::Levity | P::Explosive | P::Corrosive | P::Growth | P::Decay | P::Sticky | P::Loud | P::Stealth), ThingKind::Building => true }
}
pub fn power(p: &Props) -> u32 { p.iter().map(|(k, v)| v as u32 * if HEAVY.contains(&k) { 3 } else if MID.contains(&k) { 2 } else { 1 }).sum::<u32>() / 100 }

/// A reaction between properties. Data: ws-content/content/reactions/*.ron.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reaction {
    pub id: String,
    /// Opposed pair: the smaller value is taken from both; at `min` or more the reaction itself fires.
    pub clash: Option<(Prop, Prop)>, pub min: u8, /** The first of the pair only counts above this. */ pub floor: u8,
    pub needs: Vec<(Prop, u8)>, pub any: Vec<(Prop, u8)>, /** Must stay below. */ pub lacks: Vec<(Prop, u8)>, pub kinds: Vec<ThingKind>,
    /// Only when something alive was fused into something that was not.
    pub wake: bool, /** One seeded property up, another down. */ pub wild: bool,
    pub adds: Vec<(Prop, i16)>, pub act: Option<Act>, pub when: Option<When>, pub adj: String, pub weak: Option<Prop>, pub pat: Option<Pattern>, pub tint: u32, pub inst: u8, pub note: String,
    /// One parent is (or is tagged, or is of kind) the first, another the second: `("wolf", "ice")`, `("fungus", "metal")`, `("creature", "bell")`.
    pub pair: Option<(Sym, Sym)>,
    /// Earlier reactions that must already be in the blood of a parent: this is how one fusion becomes the ingredient of a greater one.
    pub chain: Vec<Sym>,
    /// Never hinted at; found only by trying the pair. Always fires, and names the result.
    pub secret: bool, pub name: String, pub lore: String,
    /// What `act` drops, spawns, trails or turns things into; and what it acts on.
    pub thing: Sym, pub on: Option<Sel>, /** A second behaviour. */ pub also: Option<Act>,
    /// A look of its own: colours, block shape, body parts, and the effect that plays around it.
    pub col: u32, pub acc: u32, pub shape: Option<Shape>, pub body: Vec<PartKind>, pub aura: Sym,
}
/// One of the things that went into a draft, as reactions see it.
#[derive(Clone, Debug)]
pub struct Stock { pub kind: ThingKind, pub key: Sym, pub tags: Vec<Sym> }
impl Stock {
    pub fn of(c: &Creation) -> Stock { let t = c.thing(); Stock { kind: t.kind, key: t.key, tags: match c { Creation::Block(d) => d.tags.clone(), Creation::Item(d) => d.tags.clone(), Creation::Species(d) => d.tags.clone(), Creation::Spell(d) => d.tags.clone(), Creation::Building(d) => d.tags.clone() } } }
    fn is(&self, x: Sym) -> bool { self.key == x || self.tags.contains(&x) || x.as_str() == match self.kind { ThingKind::Block => "block", ThingKind::Item => "item", ThingKind::Creature => "creature", ThingKind::Spell => "spell", ThingKind::Building => "building" } }
}
impl Reaction {
    /// The tag a result carries so later fusions can build on it.
    pub fn mark(&self) -> Sym { Sym::new(&format!("x_{}", self.id)) }
    fn fits(&self, stock: &[Stock]) -> bool {
        let pair = self.pair.is_none_or(|(a, b)| stock.iter().enumerate().any(|(i, x)| x.is(a) && stock.iter().enumerate().any(|(j, y)| i != j && y.is(b))));
        pair && self.chain.iter().all(|c| { let m = Sym::new(&format!("x_{c}")); stock.iter().any(|x| x.tags.contains(&m)) })
    }
}
pub fn reactions() -> &'static (Vec<Reaction>, Vec<String>) {
    static R: OnceLock<(Vec<Reaction>, Vec<String>)> = OnceLock::new();
    R.get_or_init(|| { let mut e = Vec::new(); let v: Vec<Reaction> = ws_content::load_folder("reactions", &mut e); for (i, r) in v.iter().enumerate() {
            if r.id.is_empty() || r.note.is_empty() { e.push(format!("reaction {:?} needs an id and a note", r.id)); }
            if Sym::try_new(&format!("x_{}", r.id)).is_none() { e.push(format!("reaction {:?}: the id must be a short lowercase key", r.id)); }
            if v[..i].iter().any(|o| o.id == r.id) { e.push(format!("reaction {:?} is listed twice", r.id)); }
            for c in &r.chain { if !v.iter().any(|o| o.id == c.as_str()) { e.push(format!("reaction {:?} builds on unknown {c}", r.id)); } }
            if r.secret && (r.pair.is_none() || r.name.is_empty()) { e.push(format!("secret reaction {:?} needs a pair and a name", r.id)); }
            if r.clash.is_none() && !r.wake && r.needs.is_empty() && r.any.is_empty() && r.pair.is_none() && r.chain.is_empty() { e.push(format!("reaction {:?} can never fire", r.id)); }
        }
        (v, e) })
}

// ---------- access to the five kinds of definition ----------
pub fn props(c: &Creation) -> Props { match c { Creation::Block(d) => d.props, Creation::Item(d) => d.props, Creation::Species(d) => d.props, Creation::Spell(d) => d.props, Creation::Building(_) => Props::EMPTY } }
pub fn props_mut(c: &mut Creation) -> Option<&mut Props> { match c { Creation::Block(d) => Some(&mut d.props), Creation::Item(d) => Some(&mut d.props), Creation::Species(d) => Some(&mut d.props), Creation::Spell(d) => Some(&mut d.props), Creation::Building(_) => None } }
pub fn rules(c: &Creation) -> &[Rule] { match c { Creation::Block(d) => &d.rules, Creation::Item(d) => &d.rules, Creation::Species(d) => &d.rules, Creation::Spell(d) => &d.rules, Creation::Building(_) => &[] } }
pub fn rules_mut(c: &mut Creation) -> Option<&mut Vec<Rule>> { match c { Creation::Block(d) => Some(&mut d.rules), Creation::Item(d) => Some(&mut d.rules), Creation::Species(d) => Some(&mut d.rules), Creation::Spell(d) => Some(&mut d.rules), Creation::Building(_) => None } }
pub fn look(c: &Creation) -> Look { match c { Creation::Block(d) => d.look, Creation::Item(d) => d.look, Creation::Species(d) => d.look, Creation::Spell(d) => Look { base: d.color, accent: color::lighten(d.color, 0.2), pattern: Pattern::Swirl, contrast: 50, top: 0 }, Creation::Building(_) => Look::default() } }
pub fn set_look(c: &mut Creation, l: Look) { match c { Creation::Block(d) => d.look = l, Creation::Item(d) => d.look = l, Creation::Species(d) => d.look = l, Creation::Spell(d) => d.color = l.base, Creation::Building(_) => {} } }
pub fn tags_mut(c: &mut Creation) -> &mut Vec<Sym> { match c { Creation::Block(d) => &mut d.tags, Creation::Item(d) => &mut d.tags, Creation::Species(d) => &mut d.tags, Creation::Spell(d) => &mut d.tags, Creation::Building(d) => &mut d.tags } }
pub fn origin(c: &Creation) -> &Origin { match c { Creation::Block(d) => &d.origin, Creation::Item(d) => &d.origin, Creation::Species(d) => &d.origin, Creation::Spell(d) => &d.origin, Creation::Building(d) => &d.origin } }
fn identify(c: &mut Creation, key: Sym, name: String, lore: String, o: Origin) {
    match c {
        Creation::Block(d) => { d.key = key; d.name = name; d.lore = lore; d.origin = o; } Creation::Item(d) => { d.key = key; d.name = name; d.lore = lore; d.origin = o; }
        Creation::Species(d) => { d.key = key; d.plural = plural(&name); d.name = name; d.lore = lore; d.origin = o; } Creation::Spell(d) => { d.key = key; d.name = name; d.lore = lore; d.origin = o; }
        Creation::Building(d) => { d.key = key; d.name = name; d.origin = o; }
    }
}
pub fn plural(name: &str) -> String {
    let l = name.to_ascii_lowercase();
    if l.ends_with("wolf") { return format!("{}ves", &name[..name.len() - 1]); }
    if l.ends_with("fish") || l.ends_with("sheep") || l.ends_with("deer") || l.ends_with(" ii") || l.ends_with("iii") { return name.to_string(); }
    if l.ends_with('s') || l.ends_with('x') || l.ends_with("ch") || l.ends_with("sh") { return format!("{name}es"); }
    if l.ends_with('y') && !l.ends_with("ey") && !l.ends_with("ay") && !l.ends_with("oy") { return format!("{}ies", &name[..name.len() - 1]); }
    format!("{name}s")
}
pub fn from_registry(t: Thing, reg: &Registry) -> Option<Creation> {
    match t.kind {
        ThingKind::Block => reg.block_by_key(t.key).filter(|d| d.key == t.key && t.key.as_str() != "air").cloned().map(Creation::Block), ThingKind::Item => reg.item(t.key).cloned().map(Creation::Item),
        ThingKind::Creature => reg.species(t.key).cloned().map(Creation::Species), ThingKind::Spell => reg.spell(t.key).cloned().map(Creation::Spell), ThingKind::Building => reg.structure(t.key).cloned().map(Creation::Building),
    }
}
/// Anything nameable: the world's own definition, or the lexicon's idea of it.
pub fn resolve(t: Thing, reg: &Registry, lx: &Lexicon) -> Option<Creation> { from_registry(t, reg).or_else(|| lx.for_thing(t).map(|e| archetype(e, lx, reg))) }
/// How many creations deep this is; shipped content is 0.
pub fn depth(t: Thing, reg: &Registry, left: u8) -> u8 {
    if left == 0 { return 0; }
    match from_registry(t, reg).as_ref().map(origin) { Some(Origin::Player { parents, .. }) => 1 + parents.iter().map(|p| depth(*p, reg, left - 1)).max().unwrap_or(0), Some(Origin::Core) | None => 0, Some(_) => 1 }
}
/// What a building is "made of" for the purposes of fusion: its most used block.
pub fn main_block(d: &StructureDef) -> Sym {
    let mut n = [0u32; 64];
    for l in &d.layers { for row in l { for b in row.bytes() { if let Some(i) = validate::palette_index(b) && i < 64 { n[i] += 1; } } } }
    (1..d.palette.len().min(64)).filter(|i| d.palette[*i].as_str() != "air").max_by_key(|i| (n[*i], usize::MAX - *i)).map(|i| d.palette[i]).unwrap_or(Sym::NONE)
}

// ---------- archetypes from the lexicon ----------
fn pick<T: Clone>(a: &Option<T>, b: &Option<T>) -> Option<T> { a.clone().or_else(|| b.clone()) }
/// The definition a noun stands for: shipped content when the world has it, else built from the lexicon entry.
pub fn archetype(e: &Lex, lx: &Lexicon, reg: &Registry) -> Creation {
    let r = lx.root(e); let kind = lx.kind_of(e);
    for cand in [e, r] { if cand.base.is_some() && let Some(c) = from_registry(Thing { kind, key: cand.base }, reg) { return c; } }
    let m = pick(&e.m, &r.m); let word = e.word();
    let (bp, btags, btool, bpat, bsound) = m.unwrap_or(match kind { ThingKind::Creature => Mat::Beast, ThingKind::Item => Mat::Trinket, _ => Mat::Stone }).base();
    let mut p = if m.is_some() || kind == ThingKind::Creature { Props::of(bp) } else { Props::EMPTY };
    for src in [r, e] { for (k, v) in src.p.iter() { p.set(k, v); } for (k, v) in &src.set { p.set(*k, *v); } }
    let mut tags: Vec<Sym> = if m.is_some() { btags.iter().map(|t| Sym::new(t)).collect() } else { vec![] };
    for src in [r, e] { for t in &src.tags { if !tags.contains(t) { tags.push(*t); } } }
    let col = if e.col != 0 { e.col } else if r.col != 0 { r.col } else { 0x9A9488 };
    let acc = if e.acc != 0 { e.acc } else if r.acc != 0 { r.acc } else if color::lightness(col) > 0.6 { color::lighten(col, -0.14) } else { color::lighten(col, 0.14) };
    let look = Look { base: col, accent: acc, pattern: pick(&e.pat, &r.pat).unwrap_or(bpat), contrast: 45, top: 0 };
    let key = Sym::slug(word); let name = naming::title(word);
    match kind {
        ThingKind::Block => {
            let shape = pick(&e.shape, &r.shape).unwrap_or(match m { Some(Mat::Plant) => Shape::Cross, Some(Mat::Liquid) => Shape::Liquid, Some(Mat::Fire) => Shape::Cross, _ => Shape::Cube });
            Creation::Block(BlockDef { key, name, tags, props: p, look, shape, tool: pick(&e.tool, &r.tool).unwrap_or(btool), sound: Sym::new(bsound), ..Default::default() })
        }
        ThingKind::Item => {
            let role = pick(&e.role, &r.role).unwrap_or(match m { Some(Mat::Food) => ItemRole::Food, Some(Mat::Tool) => ItemRole::Tool, Some(Mat::Weapon) => ItemRole::Weapon, Some(Mat::Wear) => ItemRole::Armor, _ => ItemRole::Curio });
            let slot = pick(&e.slot, &r.slot).unwrap_or(ArmorSlot::None);
            let icon = if e.icon.is_some() { e.icon } else if r.icon.is_some() { r.icon } else { key };
            Creation::Item(ItemDef { key, name, tags, props: p, look, role, tool: pick(&e.tool, &r.tool).unwrap_or(ToolClass::None), slot, stack: match role { ItemRole::Tool | ItemRole::Weapon | ItemRole::Armor | ItemRole::Bow | ItemRole::Shield | ItemRole::Focus | ItemRole::Book => 1, ItemRole::Food => 20, _ => 64 }, damage_pct: match role { ItemRole::Weapon => 100, ItemRole::Tool => 60, _ => 50 }, icon, workable: role == ItemRole::Material && p.get(P::Hard) >= 30, ..Default::default() })
        }
        ThingKind::Creature => {
            let plan = pick(&e.plan, &r.plan).unwrap_or(match m { Some(Mat::Bird) => BodyPlan::Bird, Some(Mat::Fish) => BodyPlan::Fish, Some(Mat::Bug) => BodyPlan::Bug, Some(Mat::Spirit) => BodyPlan::Wisp, _ => BodyPlan::Quadruped });
            let mut body = BodyDef { plan, ..Default::default() };
            for part in r.body.iter().chain(&e.body) { apply_part(&mut body, *part, 1, 1.0); }
            let voice = if e.voice.is_some() { e.voice } else if r.voice.is_some() { r.voice } else { Sym::new(bsound) };
            Creation::Species(SpeciesDef { key, plural: plural(&name), name, tags, props: p, look, body, voice, habitat: Habitat { group_min: 1, group_max: 3, light_max: 15, y_max: 255, ..Default::default() }, ..Default::default() })
        }
        ThingKind::Spell => Creation::Spell(SpellDef { key, name, tags, form: pick(&e.form, &r.form).unwrap_or(SpellForm::Bolt), verb: SpellVerb::Raise, subject: None, power: 50, sway: 6, range: 16, radius: 3, cooldown: 40, color: col, props: { let mut q = p; if !q.has(P::Magic) { q.set(P::Magic, 50); } q }, ..Default::default() }),
        ThingKind::Building => Creation::Building(crate::building::plain(pick(&e.tpl, &r.tpl).unwrap_or(crate::lexicon::Tpl::Hut), word, reg)),
    }
}
/// Fill a registry with the lexicon's idea of every shipped thing it lacks. For tests, tools and worlds stripped of content.
pub fn seed_registry(reg: &mut Registry, lx: &Lexicon) {
    if reg.blocks.is_empty() { reg.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() }); }
    for e in lx.entries.iter().filter(|e| e.c == crate::lexicon::Class::Noun && e.base.is_some()) {
        let kind = lx.kind_of(e); let t = Thing { kind, key: e.base };
        if !matches!(kind, ThingKind::Block | ThingKind::Item | ThingKind::Creature) || reg.exists(t) || lx.for_thing(t).is_none_or(|f| !std::ptr::eq(f, e)) { continue; }
        let mut c = archetype(e, lx, reg);
        let name = naming::title(&e.base.as_str().replace('_', " "));
        match &mut c { Creation::Block(d) => { d.key = e.base; d.name = name; } Creation::Item(d) => { d.key = e.base; d.name = name; } Creation::Species(d) => { d.key = e.base; d.plural = plural(&name); d.name = name; } _ => {} }
        reg.insert(c, false);
    }
    reg.rebuild(&[]);
}
/// An empty thing of a kind, for sentences without a known noun.
pub fn blank(kind: ThingKind, seed: u64) -> Creation {
    let hue = color::rotate(0x9A8FA6, (seed % 360) as f32);
    let look = Look { base: color::clamp_chroma(hue, 0.06), accent: color::lighten(hue, 0.15), pattern: Pattern::Swirl, contrast: 40, top: 0 };
    match kind {
        ThingKind::Block | ThingKind::Building => Creation::Block(BlockDef { key: Sym::new("curio"), name: "Curio".into(), tags: vec![Sym::new("magic")], props: Props::of(&[(P::Solid, 100), (P::Hard, 20), (P::Mass, 30), (P::Opaque, 100)]), look, tool: ToolClass::Mine, sound: Sym::new("step_stone"), ..Default::default() }),
        ThingKind::Item => Creation::Item(ItemDef { key: Sym::new("curio"), name: "Curio".into(), props: Props::of(&[(P::Mass, 8), (P::Value, 20)]), look, role: ItemRole::Curio, icon: Sym::new("curio"), ..Default::default() }),
        ThingKind::Creature => Creation::Species(SpeciesDef { key: Sym::new("critter"), name: "Critter".into(), plural: "Critters".into(), props: Props::of(Mat::Beast.base().0), look: Look { pattern: Pattern::Fur, ..look }, body: BodyDef::default(), voice: Sym::new("squeak"), habitat: Habitat { group_min: 1, group_max: 3, light_max: 15, y_max: 255, ..Default::default() }, ..Default::default() }),
        ThingKind::Spell => Creation::Spell(SpellDef { key: Sym::new("spell"), name: "Spell".into(), form: SpellForm::Bolt, power: 50, sway: 6, range: 16, radius: 3, cooldown: 40, color: 0x8C78B4, props: Props::of(&[(P::Magic, 50)]), ..Default::default() }),
    }
}
pub fn apply_part(b: &mut BodyDef, part: PartKind, n: i16, scale: f32) {
    let pct = |v: u8| ((v as f32 * scale) as u32).clamp(20, 250) as u8;
    match part {
        PartKind::Wings => b.wings = n > 0, PartKind::Horns => b.horns = n.clamp(0, 4) as u8, PartKind::Spikes => b.spikes = n > 0, PartKind::Mane | PartKind::Fur => b.mane = n > 0, PartKind::Shell => b.shell = n > 0,
        PartKind::Tail => b.tail_pct = if n <= 0 { 0 } else { pct(b.tail_pct.max(100)).max(if scale > 1.0 { 150 } else { 100 }) }, PartKind::Legs => b.leg_pct = if n <= 0 { 20 } else { pct(b.leg_pct) }, PartKind::Neck => b.neck_pct = pct(b.neck_pct.max(100)), PartKind::Head => b.head_pct = pct(b.head_pct),
        PartKind::Eyes => b.eyes = n.clamp(0, 8) as u8, PartKind::Ears => b.ears = if n <= 0 { 0 } else if scale > 1.0 { 2 } else { 1 }, _ => {}
    }
}

// ---------- the draft ----------
pub struct Draft {
    pub c: Creation, /** The dominant parent's look and properties, to see what changed. */ pub base_props: Props, pub base_look: Look,
    /// Working properties. May hold values the kind cannot keep; reactions still see them.
    pub raw: Props,
    pub head: Stem, pub plain: String, /** (rank, weight, stem): lower rank names first. */ pub mods: Vec<(u8, u32, Stem)>, pub name: Option<String>,
    /** named the way a local would (things described in words, not what a sentence invents on the way) */ pub wit: bool, pub explicit: Vec<Rule>, pub inherited: Vec<Rule>, pub colours: Vec<u32>, pub pattern: Option<Pattern>, pub negated: Vec<Prop>,
    pub weakness: Option<Prop>, pub opposition: u32, pub depth: u8, pub binder: u8, pub notes: Vec<String>, pub does: Vec<String>,
    pub revert: Option<Thing>, pub parents: Vec<Thing>, pub words: String, pub seed: u64, pub wake: Option<Sym>, pub react: bool, pub scale: f32,
    /// Every change asked for, in order. Truths read this back as law modifiers.
    pub ops: Vec<(Prop, Math, u8)>,
    /// What went in, for reactions that know their ingredients; the look and body of the first thing mixed in.
    pub stock: Vec<Stock>, pub mod_look: Option<Look>, pub mod_body: Option<BodyDef>, pub mod_soft: bool,
    /// -2 tiny .. 3 giant, from the words; the young of the head ("lamb"), for names.
    pub size: i8, pub young: String, /** the describing word that mattered most, for two-word names */ pub epithet: Option<(u32, String, Prop)>, /** properties the doing words were about */ pub topics: Vec<Prop>,
}
impl Draft {
    pub fn start(c: Creation, head: Stem, seed: u64) -> Draft {
        let p = props(&c); let l = look(&c);
        let inherited = rules(&c).to_vec(); let plain = c.name().to_string(); let stock = vec![Stock::of(&c)];
        Draft { wit: false, stock, mod_look: None, mod_body: None, mod_soft: false, size: 0, young: String::new(), epithet: None, topics: vec![], c, base_props: p, base_look: l, raw: p, head, plain, mods: vec![], name: None, explicit: vec![], inherited, colours: vec![], pattern: None, negated: vec![], weakness: None, opposition: 0, depth: 1, binder: 0, notes: vec![], does: vec![], revert: None, parents: vec![], words: String::new(), seed, wake: None, react: true, scale: 1.0, ops: vec![] }
    }
    pub fn kind(&self) -> ThingKind { self.c.thing().kind }
    pub fn add(&mut self, p: Prop, d: i16) { let v = (self.raw.get(p) as i16 + d).clamp(0, 100) as u8; self.raw.set(p, v); if d > 0 { self.negated.retain(|x| *x != p); }
        if d != 0 { self.ops.push((p, if d > 0 { Math::Add } else { Math::Sub }, d.unsigned_abs().min(100) as u8)); } }
    pub fn zero(&mut self, p: Prop) { self.raw.set(p, 0); if !self.negated.contains(&p) { self.negated.push(p); } self.ops.push((p, Math::Set, 0)); }
    pub fn set(&mut self, p: Prop, v: u8) { if v == 0 { self.zero(p); } else { self.negated.retain(|x| *x != p); self.raw.set(p, v); self.ops.push((p, Math::Set, v.min(100))); } }
    pub fn host<'a>(&self, reg: &'a Registry) -> Host<'a> {
        match &self.c { Creation::Item(d) => Host { kind: ThingKind::Item, role: d.role, slot: d.slot, form: SpellForm::Touch, radius: 0, reg }, Creation::Spell(d) => Host { kind: ThingKind::Spell, role: ItemRole::Material, slot: ArmorSlot::None, form: d.form, radius: d.radius, reg }, c => Host { kind: c.thing().kind, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg } }
    }
    /// Run a behaviour and keep its rules. Returns false (with a note) when it cannot work here.
    pub fn behave(&mut self, cl: &Clause, reg: &Registry, explicit: bool) -> bool {
        let out = acts::compile(cl, &self.host(reg));
        if !out.fail.is_empty() && out.rules.is_empty() && out.drops.is_empty() { if explicit { self.notes.push(format!("Could not make it {}: {}.", cl.act.verb().split(' ').next().unwrap_or("act"), out.fail)); } return false; }
        for (p, d) in &out.props { if !self.negated.contains(p) { self.add(*p, *d); } }
        if explicit { self.explicit.extend(out.rules); if !out.say.is_empty() { self.does.push(out.say); } } else { let mut r = out.rules; r.append(&mut self.inherited); self.inherited = r; }
        match &mut self.c { Creation::Block(d) => d.drops.extend(out.drops), Creation::Species(d) => d.drops.extend(out.drops), _ => {} }
        true
    }
    /// Fold another thing into this one: the fusion maths of the design, with this draft as the dominant side.
    pub fn absorb(&mut self, m: &Creation, reg: &Registry) {
        let mk = m.thing().kind; let dk = self.kind();
        let mp = match m { Creation::Building(b) => *reg.bprops(reg.block_id(main_block(b))), _ => props(m) };
        let ml = match m { Creation::Building(b) => reg.block_by_key(main_block(b)).map(|d| d.look).unwrap_or_default(), _ => look(m) };
        let d0 = self.raw; let runny = mk == ThingKind::Block && mp.get(P::Solid) < 50;
        self.stock.push(Stock::of(m));
        if self.mod_look.is_none() { self.mod_look = Some(ml); self.mod_soft = mk == ThingKind::Block && (mp.get(P::Alive) > 0 || mp.get(P::Fluid) > 0 || mp.get(P::Loose) > 0 || mp.get(P::Cold) >= 30 || mp.get(P::Solid) < 50); if let Creation::Species(sp) = m { self.mod_body = Some(sp.body); } }
        for &p in Prop::ALL {
            let (d, mv) = (d0.get(p) as u32, if runny && matches!(p, P::Hard | P::Brittle) { 0 } else { mp.get(p) as u32 });
            let v = if BLEND.contains(&p) { if d == 0 { mv } else if mv == 0 { d } else { (3 * d + 2 * mv + 2) / 5 } } else if mv == 0 { d } else if d == 0 { mv * 3 / 4 } else { (d.max(mv) + d.min(mv) / 4).min(100) };
            self.raw.set(p, v as u8);
        }
        // A block keeps the build of its dominant parent: a solid stays solid, a liquid stays liquid.
        if dk == ThingKind::Block { for p in [P::Solid, P::Loose, P::Fluid] { self.raw.set(p, d0.get(p)); } if d0.get(P::Fluid) > 0 { self.raw.set(P::Solid, 0); } }
        if dk == ThingKind::Block && mk == ThingKind::Creature && d0.get(P::Alive) == 0 && mp.get(P::Alive) >= 40 { self.wake = Some(match m { Creation::Species(s) if s.voice.is_some() => s.voice, _ => Sym::new("squeak") }); }
        // living essence worked into dead matter wakes it too
        if matches!(dk, ThingKind::Block | ThingKind::Item) && matches!(m, Creation::Item(i) if i.role == ItemRole::Essence) { self.wake = Some(Sym::new("squeak")); }
        if dk == ThingKind::Item && mk == ThingKind::Creature && mp.get(P::Alive) >= 40 { self.wake = Some(Sym::new("squeak")); }
        let mut l = look(&self.c); l.base = color::mix(l.base, ml.base, if dk == ThingKind::Spell && mk != ThingKind::Spell { 0.75 } else { 0.4 }); l.accent = color::mix(l.accent, ml.accent, 0.5);
        if matches!(l.pattern, Pattern::Flat | Pattern::Grain) && !matches!(ml.pattern, Pattern::Flat | Pattern::Grain) { l.pattern = ml.pattern; }
        set_look(&mut self.c, l);
        let role = match &self.c { Creation::Item(d) => d.role, _ => ItemRole::Material };
        // Behaviour crosses over between things of one kind, and out of spells; otherwise the properties carry the idea.
        if mk == dk || mk == ThingKind::Spell { for r in rules(m) { if let Some(r) = convert_rule(r, mk, dk, role, reg) && !self.inherited.contains(&r) { self.inherited.push(r); } } }
        // A made thing lends a little of what it is for.
        if let (Creation::Item(i), true) = (m, matches!(dk, ThingKind::Creature | ThingKind::Block)) {
            let being = dk == ThingKind::Creature;
            let (adds, what): (&[(Prop, i16)], &str) = match i.role { ItemRole::Weapon | ItemRole::Ammo => (if being { &[(P::Sharp, 25), (P::Aggressive, 15)] } else { &[(P::Sharp, 30)] }, "an edge"), ItemRole::Bow => (if being { &[(P::Senses, 30), (P::Sharp, 15)] } else { &[(P::Bouncy, 30)] }, "a keen aim"), ItemRole::Tool => (if being { &[(P::Strength, 20), (P::Burrow, 25)] } else { &[(P::Sharp, 15), (P::Hard, 10)] }, "a worker's strength"), ItemRole::Armor | ItemRole::Shield => (&[(P::Armor, 30)], "a tough skin"), ItemRole::Food => (if being { &[(P::Edible, 20), (P::Tameable, 20), (P::Charm, 10)] } else { &[(P::Edible, 30)] }, "a good taste"), ItemRole::Focus | ItemRole::Book => (if being { &[(P::Magic, 30), (P::Smart, 20)] } else { &[(P::Magic, 30)] }, "a touch of magic"), ItemRole::Bucket => (&[(P::Wet, 20)], "a damp patch"), ItemRole::Curio | ItemRole::Essence => (if being { &[(P::Curious, 20), (P::Charm, 15)] } else { &[(P::Charm, 20)] }, "some charm"), _ => (&[], "") };
            for (k, v) in adds { self.add(*k, *v); } if !what.is_empty() { self.notes.push(format!("{} lends it {what}.", i.name)); }
        }
        let mt: Vec<Sym> = match m { Creation::Block(d) => d.tags.clone(), Creation::Item(d) => d.tags.clone(), Creation::Species(d) => d.tags.clone(), _ => vec![] };
        let tags = tags_mut(&mut self.c); for t in mt.into_iter().filter(|t| !matches!(t.as_str(), "natural" | "built" | "station" | "tool" | "weapon" | "stable")).take(2) { if !tags.contains(&t) && tags.len() < 8 { tags.push(t); } }
        match (&mut self.c, m) {
            (Creation::Species(d), Creation::Item(i)) if reg.exists(Thing::item(i.key)) && d.drops.len() < 5 => d.drops.push(DropDef { item: Thing::item(i.key), min: 0, max: 1, chance_pct: 35 }),
            (Creation::Species(d), Creation::Block(b)) if reg.exists(Thing::block(b.key)) && b.props.get(P::Solid) >= 50 && d.drops.len() < 5 => d.drops.push(DropDef { item: Thing::block(b.key), min: 0, max: 1, chance_pct: 25 }),
            (Creation::Item(d), Creation::Item(i)) => d.workable |= i.workable && d.role == ItemRole::Material,
            (Creation::Spell(d), Creation::Spell(s)) => { d.power = ((d.power as u16 * 3 + s.power as u16 * 2) / 5) as u8; d.radius = d.radius.max(s.radius); d.range = d.range.max(s.range); d.sway = d.sway.saturating_add(s.sway / 2); if d.subject.is_none() { d.subject = s.subject; } }
            (Creation::Block(d), _) => { d.drops.clear(); d.no_drop = false; }
            _ => {}
        }
    }
}

/// Carry a rule to a host of another kind. Spell payloads become touch or strike effects.
pub fn convert_rule(r: &Rule, from: ThingKind, to: ThingKind, role: ItemRole, reg: &Registry) -> Option<Rule> {
    let mut r = r.clone();
    if from == ThingKind::Spell && to != ThingKind::Spell && r.on == Trigger::Used {
        let strike = to == ThingKind::Creature || (to == ThingKind::Item && matches!(role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow));
        if strike || to == ThingKind::Block {
            r.on = if strike { Trigger::Strikes { what: Sel::default() } } else { Trigger::Touched { by: acts::living() } };
            for c in &mut r.conds { match &mut c.c { Cond::Prop { who, .. } | Cond::Flag { who, .. } | Cond::Level { who, .. } | Cond::Is { who, .. } | Cond::Health { who, .. } | Cond::Holding { who, .. } if *who == Who::Target => *who = Who::Other, _ => {} } }
            for e in &mut r.effects {
                let fix = |w: &mut Who| if *w == Who::Target { *w = Who::Other };
                let fixat = |a: &mut Where| if *a == Where::Target { *a = Where::Other };
                match e { Effect::Damage { who, .. } | Effect::Heal { who, .. } | Effect::ModProp { who, .. } | Effect::Push { who, .. } | Effect::Teleport { who, .. } | Effect::Transform { who, .. } | Effect::Remember { who, .. } => fix(who), Effect::Goal { who, toward, .. } => { fix(who); fix(toward) } Effect::SetBlock { at, .. } | Effect::SetFlag { at, .. } | Effect::SetLevel { at, .. } | Effect::Break { at, .. } | Effect::Feel { at, .. } => fixat(at), _ => {} }
            }
            r.cooldown = r.cooldown.max(40);
        }
    }
    validate::rule(&mut r, to, reg).ok().map(|_| r)
}

/// Who a loose property acts through: a weapon's strike, a spell, something worn, something eaten.
#[derive(Clone, Copy, PartialEq, Eq)] pub enum Via { Weapon, Spell, Wear, Food }
/// What a bundle of properties does when it is let loose: "sword of ice" freezes, "boots of rabbit" make you fast.
pub fn payload(p: &Props, via: Via) -> Vec<(Act, u8)> {
    // (property, least value, act, weapon, spell, wear, food)
    const T: &[(Prop, u8, Act, bool, bool, bool, bool)] = &[
        (P::Explosive, 30, Act::Explode, true, true, false, true), (P::Heat, 40, Act::Ignite, true, true, false, true), (P::Cold, 40, Act::Freeze, true, true, false, true), (P::Charged, 30, Act::Shock, true, true, false, true),
        (P::Toxic, 30, Act::Poison, true, true, false, false), (P::Corrosive, 30, Act::Mod(P::Armor, -40), true, true, false, false), (P::Healing, 20, Act::Heal, false, true, true, false), (P::Wet, 50, Act::Soak, false, true, false, false),
        (P::Levity, 40, Act::Mod(P::Levity, 60), false, true, true, true), (P::Flying, 50, Act::Mod(P::Flying, 60), false, true, true, true), (P::Glow, 50, Act::Mod(P::Glow, 60), false, true, false, true), (P::Growth, 30, Act::Fertilize, false, true, false, false), (P::Fertile, 40, Act::Fertilize, false, true, false, false),
        (P::Dread, 30, Act::Scare, true, true, false, false), (P::Charm, 40, Act::Cheer, false, true, false, false), (P::Sacred, 40, Act::Awe, false, true, false, false), (P::Sticky, 40, Act::Mod(P::Speed, -50), true, true, false, false),
        (P::Speed, 60, Act::Mod(P::Speed, 40), false, true, true, true), (P::Stealth, 50, Act::Mod(P::Stealth, 60), false, true, true, true), (P::Armor, 50, Act::Mod(P::Armor, 40), false, true, false, false), (P::Sharp, 50, Act::Harm, false, true, false, false),
        (P::Bouncy, 50, Act::Launch, true, true, false, false), (P::Decay, 40, Act::Wither, false, true, false, false), (P::Size, 60, Act::Mod(P::Size, 40), false, true, false, true), (P::Strength, 50, Act::Mod(P::Strength, 40), false, true, true, true),
        (P::Jump, 50, Act::Mod(P::Jump, 50), false, false, true, true), (P::Swimming, 60, Act::Mod(P::Swimming, 70), false, false, true, true)];
    let mut v: Vec<(u8, usize, Act)> = T.iter().enumerate().filter(|(_, r)| p.get(r.0) >= if via == Via::Spell { r.1 * 3 / 4 } else { r.1 } && match via { Via::Weapon => r.3, Via::Spell => r.4, Via::Wear => r.5, Via::Food => r.6 }).map(|(i, r)| (p.get(r.0), i, r.2)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<(Act, u8)> = Vec::new(); for (val, _, a) in v { if !out.iter().any(|o| o.0 == a) { out.push((a, val)); } }
    out
}
/// A few plain words for what a property does, for the notes.
pub fn prop_gloss(p: Prop) -> &'static str {
    match p {
        P::Glow => "gives light", P::Heat => "hot", P::Cold => "cold", P::Toxic => "poisons on touch", P::Explosive => "blows up in fire", P::Levity => "floats", P::Flying => "flies", P::Speed => "fast", P::Bouncy => "bouncy", P::Sticky => "sticky", P::Slick => "slippery",
        P::Sharp => "cuts", P::Armor => "shrugs off blows", P::Hard => "hard to break", P::Mass => "heavy", P::Alive => "alive", P::Growth => "grows", P::Spread => "spreads by itself", P::Edible => "good to eat", P::Healing => "heals", P::Stealth => "hard to see",
        P::Dread => "frightening", P::Charm => "charming", P::Sacred => "holy", P::Magic => "magical", P::Loud => "loud", P::Value => "valuable", P::Charged => "electric", P::Conductive => "carries charge", P::Corrosive => "eats through things", P::Flammable => "burns",
        P::Fuel => "burns long", P::Brittle => "shatters", P::Wet => "wet", P::Aggressive => "attacks on sight", P::Fearful => "easily scared", P::Social => "keeps to its kind", P::Curious => "curious", P::Tameable => "can be tamed", P::Smart => "clever", P::Senses => "keen senses",
        P::Nocturnal => "wakes at night", P::Hunger => "always hungry", P::Size => "big", P::Strength => "hits hard", P::Jump => "jumps high", P::Swimming => "swims", P::Burrow => "digs", P::Breeds => "breeds", P::Decay => "rots", P::Fertile => "feeds plants", P::Buoyant => "floats on water",
        P::Climbable => "climbable", P::Porous => "soaks up water", P::Meltable => "melts", P::Freezable => "can freeze", P::Sunfed => "needs light", P::Thirsty => "needs water", P::Aging => "short-lived", P::Solid => "solid", P::Fluid => "flows", P::Loose => "falls", P::Opaque => "blocks light",
    }
}

fn dkind(p: Prop) -> DamageKind { match p { P::Wet => DamageKind::Drown, P::Heat => DamageKind::Fire, P::Cold => DamageKind::Cold, P::Charged => DamageKind::Shock, P::Toxic => DamageKind::Poison, P::Hard | P::Mass => DamageKind::Blunt, P::Sharp => DamageKind::Pierce, _ => DamageKind::Magic } }
pub fn prop_word(p: Prop) -> &'static str {
    match p { P::Wet => "water", P::Cold => "cold", P::Charged => "lightning", P::Toxic => "poison", P::Glow => "light", P::Hard => "hard things", P::Mass => "heavy things", P::Sharp => "sharp things", P::Heat => "fire", P::Sacred => "holy things", P::Dread => "dread", P::Loud => "noise", P::Magic => "magic", P::Corrosive => "acid", _ => p.name() }
}
fn weakness_for(p: &Props, base: &Props, kind: ThingKind) -> Prop {
    const T: &[(Prop, Prop)] = &[(P::Heat, P::Wet), (P::Cold, P::Heat), (P::Explosive, P::Wet), (P::Charged, P::Wet), (P::Fluid, P::Cold), (P::Wet, P::Cold), (P::Toxic, P::Heat), (P::Dread, P::Glow), (P::Magic, P::Sacred), (P::Flammable, P::Heat),
        (P::Armor, P::Heat), (P::Levity, P::Wet), (P::Flying, P::Wet), (P::Growth, P::Cold), (P::Spread, P::Cold), (P::Sacred, P::Dread), (P::Glow, P::Wet), (P::Corrosive, P::Wet), (P::Stealth, P::Loud), (P::Sticky, P::Heat), (P::Bouncy, P::Sharp)];
    // What it gained matters most; failing that, what it is most of.
    let mut best = (0i32, P::Cold);
    for (k, w) in T { let v = p.get(*k) as i32; let gain = v - base.get(*k) as i32; let score = if gain >= 25 && v >= 30 { 100 + gain } else if v >= 40 { v } else { 0 }; if score > best.0 && legal(kind, *k) && p.get(*w) < 20 { best = (score, *w); } }
    if p.get(P::Cold) >= 20 && best.1 == P::Cold { P::Heat } else { best.1 }
}
fn weakness_rules(kind: ThingKind, w: Prop, reg: &Registry) -> Vec<Rule> {
    let hurt = |amount: u8| [Effect::Damage { who: Who::Me, amount, kind: dkind(w) }, Effect::Fx { fx: Sym::new("fizzle"), sound: Sym::new("hurt") }];
    let gone = [Effect::Fx { fx: Sym::new("fizzle"), sound: Sym::new("fizzle") }, Effect::Break { at: Where::Here, drop: false }];
    let near = Sel::default().needs(w, Cmp::Ge, 40);
    let mut r = match (kind, w) {
        (ThingKind::Creature, P::Wet) => Rule::new(Trigger::FlagSet(Flag::Wet), &[], &hurt(10)).cooldown(40),
        (ThingKind::Creature, P::Heat) => Rule::new(Trigger::FlagSet(Flag::Burning), &[], &hurt(14)).cooldown(20),
        (ThingKind::Creature, P::Charged) => Rule::new(Trigger::FlagSet(Flag::Charged), &[], &hurt(14)).cooldown(20),
        (ThingKind::Creature, P::Glow) => Rule::new(Trigger::Every { ticks: 40 }, &[Cond::Light { cmp: Cmp::Ge, v: 13 }], &hurt(3)),
        (ThingKind::Creature, P::Loud) => Rule::new(Trigger::Hears { min_r: 6 }, &[], &[Effect::Damage { who: Who::Me, amount: 4, kind: DamageKind::Magic }, Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Me, dur: 100 }]).cooldown(40),
        (ThingKind::Creature, _) => Rule::new(Trigger::Touched { by: near }, &[], &hurt(12)).cooldown(20),
        (ThingKind::Block, P::Wet) => Rule::new(Trigger::FlagSet(Flag::Wet), &[], &gone),
        (ThingKind::Block, P::Heat) => Rule::new(Trigger::FlagSet(Flag::Burning), &[], &gone),
        (ThingKind::Block, P::Glow) => Rule::new(Trigger::RandomTick, &[Cond::Light { cmp: Cmp::Ge, v: 13 }], &gone).chance_pct(25.0),
        (ThingKind::Block, _) => Rule::new(Trigger::NeighborChanged, &[Cond::Adjacent { what: near, dirs: 0x3F }], &gone),
        _ => return vec![],
    };
    if validate::rule(&mut r, kind, reg).is_ok() { vec![r] } else { vec![] }
}
const QUIRKS: [&str; 12] = ["hums at night", "shivers when rain starts", "hops when struck", "sheds sparks when struck", "sighs at dusk", "sparkles in bright light", "draws curious animals", "rattles at midnight", "purrs when touched", "bursts into confetti at the end", "whistles in storms", "glimmers when wet"];
fn quirk(i: usize, kind: ThingKind, reg: &Registry) -> (Option<Rule>, Vec<(Prop, i16)>) {
    let f = |a: &str, b: &str| Effect::Fx { fx: Sym::new(a), sound: Sym::new(b) };
    let being = kind == ThingKind::Creature; let world = being || kind == ThingKind::Block;
    let r = match i {
        0 if world => Some(Rule::new(Trigger::Every { ticks: 200 }, &[Cond::Phase(Phase::Night)], &[f("glow_motes", "hum")]).chance_pct(50.0)),
        1 if world => Some(Rule::new(Trigger::Weather(WeatherKind::Rain), &[], &[f("ripple", "shiver")])),
        2 if being => Some(Rule::new(Trigger::Hurt, &[], &[Effect::Push { who: Who::Me, dir: PushDir::Up, force: 40 }, f("dust", "squeak")])),
        2 | 3 if world => Some(Rule::new(Trigger::Hit { by: Sel::default() }, &[], &[f("spark", "hit")])),
        4 if world => Some(Rule::new(Trigger::DayPhase(Phase::Dusk), &[], &[f("smoke", "wind")])),
        5 if world => Some(Rule::new(Trigger::Every { ticks: 100 }, &[Cond::Light { cmp: Cmp::Ge, v: 12 }], &[f("stars", "")]).chance_pct(40.0)),
        6 => None,
        7 if world => Some(Rule::new(Trigger::DayPhase(Phase::Midnight), &[], &[f("dust", "step_stone")])),
        8 if kind != ThingKind::Spell => Some(Rule::new(Trigger::Touched { by: acts::living() }, &[], &[f("hearts", "hum")]).cooldown(100)),
        9 if being => Some(Rule::new(Trigger::Died { by: Sel::default() }, &[], &[f("confetti", "levelup")])), 9 if kind == ThingKind::Block => Some(Rule::new(Trigger::Broken { by: Sel::default() }, &[], &[f("confetti", "levelup")])),
        10 if world => Some(Rule::new(Trigger::Weather(WeatherKind::Storm), &[], &[f("ripple", "wind")])),
        11 if kind != ThingKind::Spell => Some(Rule::new(Trigger::FlagSet(Flag::Wet), &[], &[f("glow_motes", "ripple")])),
        _ => Some(Rule::new(Trigger::Used, &[], &[f("stars", "hum")])),
    };
    (r.and_then(|mut r| validate::rule(&mut r, kind, reg).ok().map(|_| r)), if i == 6 { vec![(P::Charm, 15)] } else { vec![] })
}
/// Does this rule act through a property the words switched off?
fn rule_needs(r: &Rule, p: Prop) -> bool {
    r.effects.iter().any(|e| match (p, e) {
        (P::Heat, Effect::Damage { kind: DamageKind::Fire, .. }) | (P::Heat, Effect::SetFlag { flag: Flag::Burning, on: true, .. }) | (P::Heat, Effect::SetBlock { to: BlockRef::Form(Form::Melted | Form::Burnt), .. }) => true,
        (P::Cold, Effect::Damage { kind: DamageKind::Cold, .. }) | (P::Cold, Effect::SetBlock { to: BlockRef::Form(Form::Frozen), .. }) => true,
        (P::Toxic, Effect::Damage { kind: DamageKind::Poison, .. }) | (P::Charged, Effect::Damage { kind: DamageKind::Shock, .. }) | (P::Charged, Effect::SetFlag { flag: Flag::Charged, on: true, .. }) => true,
        (P::Explosive, Effect::Explode { .. }) | (P::Spread, Effect::Spread { .. }) | (P::Sharp, Effect::Damage { kind: DamageKind::Pierce, .. }) | (P::Corrosive, Effect::Break { .. }) => true,
        (P::Aggressive, Effect::Goal { goal: GoalKind::Attack, .. }) | (P::Aggressive, Effect::Damage { who: Who::Other | Who::Target, .. }) | (P::Fearful, Effect::Goal { goal: GoalKind::Flee, who: Who::Me, .. }) => true,
        (P::Loud, Effect::Fx { sound, .. }) => sound.is_some(), (P::Breeds, Effect::Spawn { .. }) | (P::Dread, Effect::Feel { mood: Mood::Fear, .. }) => true,
        _ => false,
    }) || r.conds.iter().any(|c| matches!(&c.c, Cond::Prop { who: Who::Me, prop, cmp: Cmp::Ge | Cmp::Gt, .. } if *prop == p))
}
fn derive_pattern(p: &Props, kind: ThingKind, cur: Pattern, cracked: bool) -> Pattern {
    if p.get(P::Heat) >= 60 && (p.get(P::Fluid) >= 30 || kind == ThingKind::Creature) { return Pattern::Veins; }
    if cracked { return Pattern::Cracks; }
    if p.get(P::Hard) >= 60 && p.has(P::Opaque) && p.get(P::Opaque) <= 45 && kind == ThingKind::Block { return Pattern::Facets; }
    if p.get(P::Cold) >= 50 { return Pattern::Frost; }
    if p.get(P::Charged) >= 40 { return Pattern::Veins; }
    if p.get(P::Magic) >= 45 { return Pattern::Runes; }
    if p.get(P::Growth) >= 45 && kind == ThingKind::Block { return Pattern::Moss; }
    if p.get(P::Toxic) >= 40 { return Pattern::Dots; }
    if p.get(P::Heat) >= 60 { return Pattern::Cracks; }
    if kind == ThingKind::Creature && p.get(P::Armor) >= 50 { return Pattern::Scales; }
    if p.get(P::Fluid) >= 30 { return Pattern::Ripples; }
    cur
}

fn band(i: u8) -> &'static str { match i { 0..=24 => "Stable", 25..=49 => "Quirky", 50..=74 => "Volatile", _ => "Unstable" } }

/// The inert grey block an unstable recipe collapses into.
pub fn dross() -> Creation {
    Creation::Block(BlockDef { key: Sym::new("dross"), name: "Dross".into(), lore: "What is left when a fusion will not hold together.".into(), tags: vec![Sym::new("stone")], props: Props::of(&[(P::Solid, 100), (P::Hard, 15), (P::Mass, 50), (P::Opaque, 100), (P::Loose, 60)]), look: Look { base: 0x77757A, accent: 0x5E5C61, pattern: Pattern::Ash, contrast: 35, top: 0 }, tool: ToolClass::Dig, sound: Sym::new("step_sand"), origin: Origin::Player { parents: vec![], words: String::new() }, ..Default::default() })
}

/// What firing reactions leaves behind for the later stages.
#[derive(Default)]
struct Fired { adjs: Vec<String>, tints: Vec<u32>, found: Vec<Sym>, aura: Sym, lore: String }
fn fire(d: &mut Draft, r: &Reaction, score: u8, reg: &Registry, f: &mut Fired) {
    for (p, v) in &r.adds { if !d.negated.contains(p) { d.add(*p, *v); } }
    let thing = [ThingKind::Creature, ThingKind::Item, ThingKind::Block].into_iter().map(|k| Thing { kind: k, key: r.thing }).find(|t| r.thing.is_some() && reg.exists(*t));
    let of_thing = |t: Thing| acts::Target { thing: Some(t), label: reg.name(t).to_lowercase(), ..Default::default() };
    let on = r.on.clone().map(|sel| acts::Target { living: sel.kinds.0 & Kinds::LIVING.0 != 0 && sel.kinds.0 & Kinds::BLOCK.0 == 0, block: sel.kinds == Kinds::BLOCK, sel, ..Default::default() });
    for a in [r.act, r.also].into_iter().flatten() {
        let mut cl = Clause::of(a, score.clamp(30, 90)); if let Some(w) = r.when { cl.whens.push((w, None)); }
        match a { Act::Drop | Act::Spawn | Act::Trail => { let Some(t) = thing else { continue }; cl.target = Some(of_thing(t)); } Act::Transform => { let Some(t) = thing else { continue }; cl.into = Some(of_thing(t)); cl.target = on.clone(); } _ => cl.target = on.clone() }
        d.behave(&cl, reg, false);
    }
    if r.wild { let pool = [P::Glow, P::Bouncy, P::Levity, P::Charm, P::Loud, P::Slick, P::Sticky, P::Mass, P::Brittle, P::Value]; let up = pool[(d.seed % 10) as usize]; let down = pool[((d.seed >> 8) % 10) as usize]; d.add(up, 25); if down != up { d.add(down, -25); } }
    if !r.adj.is_empty() { f.adjs.push(r.adj.clone()); }
    if d.weakness.is_none() { d.weakness = r.weak; }
    if d.pattern.is_none() { d.pattern = r.pat; }
    if r.tint != 0 { f.tints.push(r.tint); }
    if r.col != 0 { if r.secret && d.colours.is_empty() { d.colours.push(r.col); if r.acc != 0 { d.colours.push(r.acc); } } else { f.tints.push(r.col); f.tints.push(r.col); } }
    match &mut d.c { Creation::Block(b) => if let Some(sh) = r.shape { b.shape = sh; }, Creation::Species(sp) => for part in &r.body { apply_part(&mut sp.body, *part, 2, 1.3); }, _ => {} }
    if r.aura.is_some() { f.aura = r.aura; }
    if r.secret && d.name.is_none() && !r.name.is_empty() { d.name = Some(r.name.clone()); }
    if !r.lore.is_empty() { f.lore = r.lore.clone(); }
    let mark = r.mark(); let tags = tags_mut(&mut d.c); if !tags.contains(&mark) { tags.insert(0, mark); }
    f.found.push(Sym::new(&r.id));
    d.notes.push(if r.secret { format!("A secret: {}", r.note) } else { r.note.clone() });
}

/// React, balance, name, paint, validate.
pub fn finish(mut d: Draft, reg: &Registry) -> Result<Made, String> {
    let kind = d.kind(); let lx_seed = d.seed;
    for p in d.negated.clone() { d.raw.set(p, 0); }
    // 1. opposed pairs, secret pairs, then emergent reactions, on everything the mix contains.
    let mut f = Fired::default(); let mut reacted = 0u32; let mut extra_inst = 0u32; let mut cracked = false;
    let (table, _) = reactions();
    if d.react && kind != ThingKind::Spell {
        // A secret is the whole story of its pair: nothing else crowds in, not even a clash.
        let stock = d.stock.clone();
        let secret = table.iter().find(|r| r.secret && (r.kinds.is_empty() || r.kinds.contains(&kind)) && r.fits(&stock));
        for r in table.iter().filter(|r| r.clash.is_some() && secret.is_none()) {
            let (a, b) = r.clash.unwrap(); let clash = d.raw.get(a).saturating_sub(r.floor).min(d.raw.get(b)); if clash == 0 { continue; }
            if d.raw.get(a) == d.base_props.get(a) && d.raw.get(b) == d.base_props.get(b) { continue; }
            d.raw.set(a, d.raw.get(a) - clash); d.raw.set(b, d.raw.get(b) - clash);
            d.opposition += clash as u32;
            if clash >= r.min.max(1) && r.min > 0 { fire(&mut d, r, clash, reg, &mut f); reacted += 1; extra_inst += r.inst as u32; cracked |= r.pat == Some(Pattern::Cracks); }
        }
        if let Some(r) = secret { fire(&mut d, r, 70, reg, &mut f); extra_inst += r.inst as u32; }
        let mut cands: Vec<(u16, usize)> = Vec::new();
        for (i, r) in table.iter().enumerate().filter(|(_, r)| r.clash.is_none() && !r.secret && secret.is_none()) {
            if !r.kinds.is_empty() && !r.kinds.contains(&kind) { continue; }
            // What the dominant parent already came through does not happen to it twice.
            if stock.first().is_some_and(|x| x.tags.contains(&r.mark())) { continue; }
            if r.wake && d.wake.is_none() { continue; }
            if (r.pair.is_some() || !r.chain.is_empty()) && !r.fits(&stock) { continue; }
            if r.needs.iter().any(|(p, v)| d.raw.get(*p) < *v) || r.lacks.iter().any(|(p, v)| d.raw.get(*p) >= *v) { continue; }
            let any = r.any.iter().filter(|(p, v)| d.raw.get(*p) >= *v).map(|(p, _)| d.raw.get(*p)).max();
            if !r.any.is_empty() && any.is_none() { continue; }
            let knows = r.pair.is_some() || !r.chain.is_empty();
            if !r.needs.is_empty() || !r.any.is_empty() {
                // Not a reaction if the dominant parent already had all of it.
                let old = r.needs.iter().all(|(p, v)| d.base_props.get(*p) >= *v) && (r.any.is_empty() || r.any.iter().any(|(p, v)| d.base_props.get(*p) >= *v));
                let fresh = r.needs.iter().chain(&r.any).any(|(p, v)| d.raw.get(*p) >= *v && d.raw.get(*p) > d.base_props.get(*p));
                if !knows && !r.wake && (old || !fresh) { continue; }
            } else if !knows && !r.wake { continue; }
            let score = r.needs.iter().map(|(p, _)| d.raw.get(*p)).chain(any).min().unwrap_or(60) as u16 + if r.pair.is_some() { 100 } else { 0 } + if r.chain.is_empty() { 0 } else { 200 };
            cands.push((score, i));
        }
        cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let loose_kind = matches!(&d.c, Creation::Item(i) if matches!(i.role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow | ItemRole::Food | ItemRole::Armor | ItemRole::Shield));
        // Two at most, and only one of them may be a reaction that knows its ingredients.
        let mut knowing = false; let mut fired = 0;
        for (score, i) in cands.into_iter().filter(|(sc, i)| !(loose_kind && *sc < 100 && table[*i].act.is_some() && !table[*i].wake)) {
            if fired == 2 { break; }
            let r = &table[i]; if score >= 100 { if knowing { continue; } knowing = true; }
            fire(&mut d, r, (score % 100).max(40) as u8, reg, &mut f); fired += 1; reacted += 1; extra_inst += r.inst as u32;
        }
    }
    // Weapons, spells, food and things worn let loose what they are made of, unless the words already said what they do.
    let via = match &d.c { Creation::Spell(_) => Some((Via::Spell, 1)), Creation::Item(i) => match i.role { ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow => Some((Via::Weapon, 1)), ItemRole::Food => Some((Via::Food, 1)), ItemRole::Armor | ItemRole::Shield => Some((Via::Wear, 1)), _ => None }, _ => None };
    if let Some((via, n)) = via && d.explicit.is_empty() && d.react {
        let mut loose = Props::EMPTY;
        for &k in Prop::ALL { let v = d.raw.get(k); if v > 0 && k != P::Magic && (via == Via::Spell || v as i32 - d.base_props.get(k) as i32 >= 15) && !d.negated.contains(&k) { loose.set(k, v); } }
        let you = acts::Target { sel: Sel::kind(Kinds::LIVING), thing: None, label: "you".into(), who: Some(Who::Owner), living: true, block: false };
        for (act, val) in payload(&loose, via).into_iter().take(n) { let mut cl = Clause::of(act, val); if via == Via::Wear { cl.target = Some(you.clone()); } d.behave(&cl, reg, true); }
    }
    if let (Some(voice), true) = (d.wake, kind == ThingKind::Block || kind == ThingKind::Item) { let on = if kind == ThingKind::Block { Trigger::Hit { by: Sel::default() } } else { Trigger::Used }; let mut r = Rule::new(on, &[], &[Effect::Fx { fx: Sym::new("dust"), sound: voice }]); if validate::rule(&mut r, kind, reg).is_ok() { d.inherited.insert(0, r); } }

    // 2. carry what the kind cannot hold over to its nearest meaning, then drop the rest.
    const XLATE: &[(ThingKind, Prop, Prop, u32)] = &[(ThingKind::Creature, P::Fluid, P::Swimming, 50), (ThingKind::Creature, P::Slick, P::Speed, 20), (ThingKind::Creature, P::Climbable, P::Jump, 40), (ThingKind::Creature, P::Spread, P::Breeds, 30), (ThingKind::Creature, P::Hard, P::Armor, 50),
        (ThingKind::Block, P::Flying, P::Levity, 40), (ThingKind::Block, P::Size, P::Mass, 30), (ThingKind::Block, P::Jump, P::Bouncy, 40), (ThingKind::Block, P::Swimming, P::Buoyant, 40), (ThingKind::Block, P::Aggressive, P::Sharp, 25), (ThingKind::Block, P::Social, P::Charm, 20),
        (ThingKind::Item, P::Flying, P::Levity, 40), (ThingKind::Item, P::Size, P::Mass, 30), (ThingKind::Item, P::Jump, P::Bouncy, 40), (ThingKind::Item, P::Swimming, P::Buoyant, 40), (ThingKind::Item, P::Slick, P::Sharp, 10)];
    for (k, from, to, pct) in XLATE { if *k == kind && d.raw.get(*from) > d.base_props.get(*from) && !d.negated.contains(to) { let v = (d.raw.get(*from) as u32 * pct / 100) as u8; if v > d.raw.get(*to) { d.raw.set(*to, v); } } }
    // What burns bright should be seen to: heat, charge and magic that came in show as light.
    if kind != ThingKind::Spell && !d.negated.contains(&P::Glow) { for (k, at, glow) in [(P::Heat, 60u8, 35u8), (P::Charged, 50, 25), (P::Magic, 55, 15)] { if d.raw.get(k) >= at && d.raw.get(k) > d.base_props.get(k) && d.raw.get(P::Glow) < glow { d.raw.set(P::Glow, glow); } } }
    let mut p = d.raw;
    for &k in Prop::ALL { if !legal(kind, k) { p.set(k, 0); } }
    if kind == ThingKind::Block && p.get(P::Solid) >= 50 { p.set(P::Fluid, 0); }
    if kind == ThingKind::Creature && !p.has(P::Alive) { p.set(P::Alive, 20); }
    if kind == ThingKind::Spell && !p.has(P::Magic) { p.set(P::Magic, 40); }

    // 3. power cap: only the dangerous properties are scaled back.
    let mut pw = power(&p);
    if pw > POWER_CAP { for &k in HEAVY { p.set(k, (p.get(k) as u32 * POWER_CAP / pw) as u8); } d.notes.push(format!("Too much for one thing to hold (power {pw}); its fiercest properties were toned down.")); pw = power(&p); }

    // 4. weakness.
    let asked = d.explicit.len();
    let mut all: Vec<Rule> = d.explicit.clone(); all.truncate(6);
    if asked > 6 { d.notes.push(format!("That was a lot to ask of one thing: it keeps the first 6 of {asked} behaviours.")); }
    let spreads = p.get(P::Spread) > 0 || p.get(P::Breeds) >= 40 || d.explicit.iter().chain(&d.inherited).any(|r| r.effects.iter().any(|e| matches!(e, Effect::Spread { .. } | Effect::Spawn { .. })));
    let needs_weak = (kind == ThingKind::Creature && p.get(P::Alive) >= 30) || (kind == ThingKind::Block && spreads);
    let changed = p != d.base_props || !d.explicit.is_empty();
    let mut weak_note = None;
    if needs_weak && (changed || d.weakness.is_some()) {
        let w = d.weakness.filter(|w| p.get(*w) < 20).unwrap_or_else(|| weakness_for(&p, &d.base_props, kind));
        let wr = weakness_rules(kind, w, reg);
        if !wr.is_empty() { all.extend(wr); weak_note = Some(w); }
    }

    // 5. instability and its consequences.
    let inst = ((d.opposition / 2 + 12 * reacted + extra_inst + 3 * pw.saturating_sub(15) + 6 * (d.depth as u32).saturating_sub(2) + p.get(P::Magic) as u32 / 4).saturating_sub(d.binder as u32 / 2)).min(100) as u8;
    if inst >= 75 && (lx_seed % 100) < (inst as u64 - 75) * 2 {
        let mut c = dross(); validate::creation(&mut c, reg).map_err(|e| e.0)?;
        return Ok(Made { creation: c, instability: inst, color: 0x77757A, notes: vec![format!("Unstable ({inst}): this recipe will not hold together and collapses into dross."), "Add something stable as a binder and it may hold.".into()], words: vec![], found: vec![] });
    }
    let mut quirk_note = None;
    if (25..50).contains(&inst) { let qi = (lx_seed % 12) as usize; let (r, qp) = quirk(qi, kind, reg); for (k, v) in qp { if legal(kind, k) { p.set(k, (p.get(k) as i16 + v).clamp(0, 100) as u8); } } if let Some(r) = r { all.push(r); } quirk_note = Some(QUIRKS[qi]); }
    let mut revert_note = None;
    if inst >= 50 {
        let parent = d.revert.filter(|t| reg.exists(*t) && t.kind == kind);
        match (&mut d.c, parent) {
            (Creation::Block(b), par) => { p.set(P::Decay, p.get(P::Decay).max(30)); b.forms.retain(|f| f.0 != Form::Rotted); if let Some(t) = par { b.forms.push((Form::Rotted, t.key)); revert_note = Some(format!("turns back into {} after about three days", reg.name(t).to_lowercase())); } else { revert_note = Some("crumbles away after about three days".into()); } }
            (Creation::Species(_), Some(t)) => { let mut r = Rule::new(Trigger::Every { ticks: 1200 }, &[], &[Effect::Fx { fx: Sym::new("fizzle"), sound: Sym::new("fizzle") }, Effect::Transform { who: Who::Me, into: t.key }]); r.chance = 167; if validate::rule(&mut r, kind, reg).is_ok() { all.push(r); } revert_note = Some(format!("turns back into a plain {} after about three days", reg.name(t).to_lowercase())); }
            (Creation::Species(_), None) => { p.set(P::Aging, 71); revert_note = Some("lives only about three days".into()); }
            (Creation::Item(_), _) => { p.set(P::Decay, p.get(P::Decay).max(41)); revert_note = Some("falls apart after about three days".into()); }
            _ => {}
        }
    }

    // 6. rules: what the words asked for, weakness, reactions and quirks, then what the parents did.
    let neg = d.negated.clone();
    for r in d.inherited.drain(..) { if !neg.iter().any(|n| rule_needs(&r, *n)) && !all.contains(&r) { all.push(r); } }
    all.retain(|r| !r.conds.iter().any(|c| matches!(&c.c, Cond::Prop { who: Who::Me, prop, cmp: Cmp::Ge | Cmp::Gt, v } if p.get(*prop) < 10 && *v >= 10)));
    all.truncate(limits::RULES_PER_DEF);
    if let Creation::Item(i) = &d.c && i.workable { for (k, min) in [(P::Hard, 30), (P::Mass, 10)] { if p.get(k) < min { p.set(k, min); } } }
    // What it has become plays around it, so the difference shows before anyone touches it.
    let gain = |k: Prop| (p.get(k) as i32 - d.base_props.get(k) as i32).max(0);
    if f.aura.is_none() && changed { let mut best = (29, ""); for (k, fx) in [(P::Heat, "flame"), (P::Cold, "frost"), (P::Charged, "spark"), (P::Toxic, "poison"), (P::Magic, "glow_motes"), (P::Sacred, "stars"), (P::Dread, "smoke"), (P::Healing, "heal"), (P::Wet, "splash"), (P::Growth, "petals"), (P::Explosive, "spark"), (P::Decay, "crumble"), (P::Charm, "hearts"), (P::Levity, "glow_motes")] { if gain(k) > best.0 { best = (gain(k), fx); } } if !best.1.is_empty() { f.aura = Sym::new(best.1); } }
    if f.aura.is_some() && all.len() < limits::RULES_PER_DEF && matches!(kind, ThingKind::Block | ThingKind::Creature) && !all.iter().any(|r| matches!(r.on, Trigger::Every { .. }) && r.conds.is_empty() && r.effects.iter().any(|e| matches!(e, Effect::Fx { fx, .. } if *fx == f.aura))) {
        let mut r = Rule::new(Trigger::Every { ticks: if kind == ThingKind::Block { 160 } else { 120 } }, &[], &[Effect::Fx { fx: f.aura, sound: Sym::NONE }]); r.chance = 3500;
        if validate::rule(&mut r, kind, reg).is_ok() { all.push(r); }
    }

    // 7. body and shape follow the properties and the other parent.
    match &mut d.c {
        Creation::Species(s) => {
            let b = &mut s.body; let g = |k: Prop| (p.get(k) as i32 - d.base_props.get(k) as i32).max(0);
            if let Some(m) = d.mod_body { b.wings |= m.wings; b.shell |= m.shell; b.spikes |= m.spikes; b.mane |= m.mane; b.horns = b.horns.max(m.horns); b.eyes = b.eyes.max(m.eyes); b.ears = b.ears.max(m.ears); let mixp = |a: u8, o: u8| ((a as u32 * 3 + o as u32 * 2) / 5) as u8; b.tail_pct = mixp(b.tail_pct, m.tail_pct); b.neck_pct = mixp(b.neck_pct, m.neck_pct); b.leg_pct = mixp(b.leg_pct, m.leg_pct); b.girth_pct = mixp(b.girth_pct, m.girth_pct); b.head_pct = mixp(b.head_pct, m.head_pct); b.glow_eyes |= m.glow_eyes; }
            if p.get(P::Flying) >= 40 && d.base_props.get(P::Flying) < 40 { b.wings = true; }
            if p.get(P::Flying) == 0 && neg.contains(&P::Flying) { b.wings = false; }
            if p.get(P::Sharp) >= 60 && d.base_props.get(P::Sharp) < 60 { b.spikes = true; }
            if p.get(P::Armor) >= 50 && d.base_props.get(P::Armor) < 50 { b.shell = true; }
            if p.get(P::Glow) >= 40 || g(P::Dread) >= 30 || g(P::Magic) >= 30 { b.glow_eyes = true; }
            if (p.get(P::Heat) >= 50 && d.base_props.get(P::Heat) < 50) || (p.get(P::Cold) >= 50 && d.base_props.get(P::Cold) < 50) { b.mane = true; }
            if (p.get(P::Aggressive) >= 75 && p.get(P::Strength) >= 50 || g(P::Sharp) >= 25) && b.horns == 0 { b.horns = 2; }
            if g(P::Senses) >= 25 { b.ears = b.ears.max(2); }
            let grow = |v: u8, by: i32| (v as i32 + by).clamp(20, 220) as u8;
            b.girth_pct = grow(b.girth_pct, g(P::Mass) / 2 + g(P::Armor) / 4); b.leg_pct = grow(b.leg_pct, g(P::Speed) / 2 + g(P::Jump) / 3); b.head_pct = grow(b.head_pct, g(P::Smart) / 3); b.tail_pct = grow(b.tail_pct, g(P::Swimming) / 2);
            let (s0, s1) = (d.base_props.get(P::Size) as u32, p.get(P::Size) as u32);
            if s.hp > 0 && s0 != s1 { s.hp = ((s.hp as u32 * (25 + s1 * 2)) / (25 + s0 * 2)).clamp(1, 600) as u16; }
            if s.damage > 0 { let dd = (p.get(P::Sharp) as i32 - d.base_props.get(P::Sharp) as i32) / 10 + (p.get(P::Strength) as i32 - d.base_props.get(P::Strength) as i32) / 5; s.damage = (s.damage as i32 + dd).clamp(0, 60) as u8; if p.get(P::Aggressive) == 0 && neg.contains(&P::Aggressive) { s.damage = 0; } }
            s.habitat.weight = 0;
        }
        Creation::Block(b) => {
            if p.get(P::Fluid) > 0 && p.get(P::Solid) < 50 { b.shape = Shape::Liquid; } else if b.shape == Shape::Liquid { b.shape = Shape::Cube; }
            if p.get(P::Glow) >= 30 && !b.tags.contains(&Sym::new("light")) && b.tags.len() < 8 { b.tags.push(Sym::new("light")); }
            let has = |f: Form, b: &BlockDef| b.forms.iter().any(|x| x.0 == f);
            for (f, key, on) in [(Form::Burnt, "ash", p.get(P::Flammable) >= 30 && p.get(P::Solid) >= 50), (Form::Melted, "water", p.get(P::Meltable) >= 30 && p.get(P::Cold) >= 30), (Form::Frozen, "ice", p.get(P::Freezable) >= 30 && p.get(P::Wet) >= 50)] { if on && !has(f, b) && reg.block_ix.contains_key(&Sym::new(key)) { b.forms.push((f, Sym::new(key))); } }
        }
        Creation::Spell(s) => {
            let top = p.top(4).into_iter().find(|(k, _)| *k != P::Magic).map(|x| x.0);
            if s.subject.is_none() { s.subject = top; }
            s.sway = (2 + s.power / 10 + match s.form { SpellForm::Touch | SpellForm::Self_ => 1, SpellForm::Bolt => 2, SpellForm::Burst => 4, SpellForm::Aura | SpellForm::Wall => 6, SpellForm::Rain => 8, SpellForm::Kind => 12 }).max(1);
            s.range = match s.form { SpellForm::Touch => 4, SpellForm::Self_ => 0, SpellForm::Bolt => 24, _ => 16 }; if s.radius == 0 { s.radius = 3; }
        }
        Creation::Item(_) | Creation::Building(_) => {}
    }

    // 8. colour: the words first, then what it is made of, then what it gained.
    let mut l = look(&d.c);
    let gainf = |k: Prop| gain(k) as f32;
    if let Some(c) = d.colours.first() { l.base = color::clamp_chroma(*c, if kind == ThingKind::Spell { 0.26 } else { 0.17 }); }
    else if kind == ThingKind::Spell {
        // A spell is the colour of what it throws: fire is fire-coloured, not a pale wash.
        let elem = [(P::Heat, 0xE8561Eu32), (P::Cold, 0x7FD0F5), (P::Charged, 0xF5E642), (P::Toxic, 0x86C232), (P::Healing, 0x8CE6A0), (P::Wet, 0x3E8FD8), (P::Explosive, 0xF07A28), (P::Corrosive, 0xB8E04A), (P::Dread, 0x4B2E6B), (P::Sacred, 0xF7E3A1), (P::Growth, 0x4FB04A), (P::Decay, 0x6B6A3A), (P::Levity, 0xC9E6F5), (P::Charm, 0xF29AC0), (P::Glow, 0xFFF2B0), (P::Sticky, 0x8A6A3A), (P::Stealth, 0x5A6070), (P::Loud, 0xC0C8D8)];
        let by_effect = all.iter().flat_map(|r| r.effects.iter()).find_map(|e| Some(match e {
            Effect::Damage { kind: DamageKind::Fire, .. } | Effect::SetFlag { flag: Flag::Burning, on: true, .. } => 0xE8561Eu32, Effect::Damage { kind: DamageKind::Cold, .. } | Effect::SetBlock { to: BlockRef::Form(Form::Frozen), .. } => 0x7FD0F5,
            Effect::Damage { kind: DamageKind::Shock, .. } => 0xF5E642, Effect::Damage { kind: DamageKind::Poison, .. } => 0x86C232, Effect::Damage { .. } | Effect::Explode { .. } => 0xC0392B, Effect::Heal { .. } => 0x8CE6A0, Effect::SetLevel { .. } => 0x4FB04A,
            Effect::Feel { mood: Mood::Fear, .. } => 0x4B2E6B, Effect::Feel { mood: Mood::Joy | Mood::Awe, .. } => 0xF2D060, Effect::Feel { .. } => 0x8A5A6A, Effect::Goal { goal: GoalKind::Sleep, .. } => 0x4A5ABA, Effect::Push { .. } | Effect::Teleport { .. } => 0xC8D8EC,
            Effect::Transform { .. } | Effect::SetBlock { .. } => 0xC08AE0, Effect::Weather { .. } => 0x5A8AB8, Effect::ModProp { op: Math::Sub, .. } => 0x6A5A8A, Effect::ModProp { .. } => 0x9AE0C8, _ => return None }));
        // Light, lift and noise colour a spell only when it carries nothing with more to say.
        let quiet = |k: Prop| matches!(k, P::Glow | P::Levity | P::Sticky | P::Stealth | P::Loud | P::Charm);
        let strongest = elem.iter().filter(|(k, _)| p.get(*k) >= 30 && !quiet(*k)).max_by_key(|(k, _)| p.get(*k)).or_else(|| elem.iter().filter(|(k, _)| p.get(*k) >= 30).max_by_key(|(k, _)| p.get(*k))).map(|x| x.1);
        if let Some(t) = by_effect.filter(|_| strongest.is_none()).or(strongest).or(by_effect) { l.base = color::mix(l.base, t, 0.9); }
        l.base = color::clamp_chroma(l.base, 0.26);
    } else {
        for (k, tint) in [(P::Heat, 0xC8643Cu32), (P::Cold, 0x8FB4C8), (P::Toxic, 0xA8B45A), (P::Magic, 0x8C78B4), (P::Sacred, 0xE0D2A0), (P::Dread, 0x3A3340), (P::Charged, 0xE8E08A), (P::Wet, 0x5F8FA8), (P::Decay, 0x6B6A4A), (P::Value, 0xD9B45A)] { let g = gainf(k); if g > 0.0 { l.base = color::mix(l.base, tint, (g / 130.0).min(0.6)); } }
        if kind != ThingKind::Creature && gainf(P::Alive) > 0.0 { l.base = color::mix(l.base, 0x7A9A6A, gainf(P::Alive) / 250.0); }
        for t in &f.tints { l.base = color::mix(l.base, *t, 0.3); }
        if gainf(P::Glow) > 0.0 { l.base = color::lighten(l.base, gainf(P::Glow) / 600.0); }
        l.base = color::clamp_chroma(l.base, if p.get(P::Glow) > 0 { 0.17 } else { 0.12 });
    }
    // Two parents, two colours: the second shows as the grain, so both can be read at a glance.
    let far = |a: u32, b: u32| color::dist(a, b) >= 0.07;
    l.accent = if let Some(c) = d.colours.get(1) { color::clamp_chroma(*c, 0.17) }
        else if let Some(m) = d.mod_look.filter(|m| d.colours.is_empty() && far(m.base, l.base)) { color::clamp_chroma(m.base, 0.17) }
        else if reacted > 0 || d.colours.len() == 1 { color::lighten(color::rotate(l.base, 30.0), if color::lightness(l.base) > 0.62 { -0.16 } else { 0.16 }) }
        else if color::dist(l.accent, l.base) < 0.06 || l.base != d.base_look.base { color::lighten(l.base, if color::lightness(l.base) > 0.62 { -0.15 } else { 0.15 }) } else { l.accent };
    if p.get(P::Glow) >= 40 && d.colours.len() < 2 { l.accent = color::lighten(l.accent, 0.12); }
    if changed && d.colours.is_empty() && color::dist(l.base, d.base_look.base) < 0.03 { l.base = color::lighten(l.base, if color::lightness(l.base) > 0.6 { -0.05 } else { 0.05 }); }
    let derived = derive_pattern(&p, kind, l.pattern, cracked);
    l.pattern = d.pattern.unwrap_or(match d.mod_look { Some(m) if derived == d.base_look.pattern && m.pattern != derived && !matches!(m.pattern, Pattern::Flat) => m.pattern, _ => derived });
    l.contrast = (l.contrast as u32 + inst as u32 / 3 + if reacted > 0 { 10 } else { 0 }).clamp(if d.mod_look.is_some() { 55 } else { 20 }, 90) as u8;
    if kind == ThingKind::Block && p.get(P::Glow) >= 60 && l.top == 0 { l.top = color::lighten(l.base, 0.08); }
    if let (Creation::Block(b), Some(m), true) = (&d.c, d.mod_look, d.mod_soft) && b.shape == Shape::Cube && d.colours.is_empty() && far(m.base, l.base) { l.top = color::clamp_chroma(color::mix(l.base, m.base, 0.75), 0.15); }
    set_look(&mut d.c, l);

    // 9. name: the strongest word joins the head; the small get the name of the young, the huge a title.
    // With no thing named, the describing word leads and the doing word ends: "Driftsong".
    if d.head.is_empty() { d.mods.sort_by_key(|m| if m.0 == 3 { 0 } else { m.0 + 1 }); } else { d.mods.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1))); }
    let adj = f.adjs.first().cloned().unwrap_or_default();
    let (mut head, mut plain) = (d.head.clone(), d.plain.clone());
    if kind == ThingKind::Creature && d.size < 0 && !head.is_empty() {
        let small = if !d.young.is_empty() { d.young.clone() } else if head.back.len() <= 7 && !head.back.ends_with("ling") { format!("{}ling", head.back) } else { String::new() };
        if !small.is_empty() { head = Stem::one(&small); plain = naming::title(&small); }
    }
    let (hf, hb) = (d.head.front.clone(), d.head.back.clone()); d.mods.retain(|m| !m.2.is_empty() && m.2.front != hb && m.2.back != hb && m.2.front != hf && m.2.front != head.back);
    let coined = d.name.is_none();
    let mut name = match (&d.name, head.is_empty(), d.mods.first()) {
        (Some(n), _, _) => n.clone(),
        (None, false, Some(m)) => naming::coin(&m.2, &head, &adj, &plain),
        (None, false, None) if !adj.is_empty() && changed => naming::title(&format!("{adj} {plain}")),
        (None, false, None) => plain.clone(),
        (None, true, Some(m)) => { let tail = d.mods.iter().skip(1).find(|x| x.0 < 9).map(|x| x.2.clone()).unwrap_or_else(|| Stem::one(match kind { ThingKind::Creature => "ling", ThingKind::Item => "thing", ThingKind::Spell => "spell", _ => "stone" })); naming::coin(&m.2, &Stem::new(&tail.back, &tail.back), &adj, "") }
        (None, true, None) => if adj.is_empty() { "Curio".into() } else { naming::title(&format!("{adj} Curio")) },
    };
    if coined && d.size != 0 && !head.is_empty() {
        let bare = d.mods.is_empty();
        name = match (d.size, bare, kind) {
            (3, true, ThingKind::Creature) => naming::coin(&Stem::one("king"), &head, "", &plain), (3, true, _) => format!("Giant {plain}"), (2, true, _) => format!("Mammoth {plain}"), (1, true, _) => format!("Great {plain}"),
            (s, false, _) if s >= 2 && !name.contains(' ') => format!("Great {name}"),
            (-2, true, ThingKind::Creature) => format!("Wee {plain}"), (-1, true, ThingKind::Creature) if !d.young.is_empty() => format!("Little {plain}"),
            (-2, true, ThingKind::Item) => format!("Pocket {plain}"), (s, true, k) if s < 0 && k != ThingKind::Creature => format!("Little {plain}"),
            _ => name,
        };
    }
    // Described in words: a local has an opinion about it. What the thing brings forth names it better than any joke.
    let mut witty = false;
    if coined && d.wit && !head.is_empty() && d.mods.first().is_none_or(|m| m.0 != 1) && let Some(of) = crate::wit::category(&d.c) {
        let mut on: Vec<Act> = d.explicit.iter().filter_map(|r| crate::promise::deed_of(r)).map(|x| x.act).collect();
        if d.size != 0 { on.push(Act::Mod(P::Size, d.size)); }
        if let Some((_, _, top)) = &d.epithet { on.push(Act::Mod(*top, if d.raw.get(*top) >= d.base_props.get(*top) { 1 } else { -1 })); }
        // what it is made of stays in the name of the animal ("Doorstep Glasswolf")
        let noun = match d.mods.iter().find(|m| m.0 == 0) { Some(m) => naming::coin(&m.2, &head, "", &plain), None => plain.clone() };
        let me = d.c.thing().kind; let taken = |n: &str| from_registry(Thing { kind: me, key: Sym::slug(n) }, reg).is_some();
        if let Some(n) = crate::wit::name(of, &on, &noun, d.seed, &taken) { name = n; witty = true; }
    }
    // A strong describing word rides in front of a name coined from what it does: "Angry Boomlamb".
    if coined && !witty && !head.is_empty() && !name.contains(' ') && name.len() <= 11 && d.mods.first().is_some_and(|m| m.0 < 3) && let Some((w, e, top)) = &d.epithet && *w >= 40 && d.mods.len() >= 2 && !d.topics.contains(top) && !name.to_lowercase().contains(&e[..e.len().min(4)]) { name = format!("{} {name}", naming::title(e)); }
    let me = d.c.thing().kind; let words = d.words.clone(); let parents = d.parents.clone();
    let (name, key) = naming::unique(&name, |k| { let t = Thing { kind: me, key: k }; match from_registry(t, reg).as_ref().map(origin) { Some(Origin::Player { parents: p2, words: w2 }) => !(*p2 == parents && *w2 == words), Some(_) => true, None => k.as_str() == "air" || k.as_str() == "dross" } });

    // 10. notes and lore.
    let mut notes = std::mem::take(&mut d.notes);
    { let mut seen: Vec<String> = Vec::new(); d.does.retain(|s| if seen.contains(s) { false } else { seen.push(s.clone()); true }); }
    for s in &d.does { notes.insert(0, format!("It {s}.")); }
    let mut gained: Vec<(i32, String)> = p.iter().filter(|(k, v)| *v as i32 - d.base_props.get(*k) as i32 >= 15).map(|(k, v)| (v as i32 - d.base_props.get(k) as i32, format!("{} {v} ({})", k.name(), prop_gloss(k)))).collect();
    gained.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    if !gained.is_empty() { notes.push(format!("Gained: {}.", gained.into_iter().take(4).map(|x| x.1).collect::<Vec<_>>().join(", "))); }
    let lost: Vec<String> = Prop::ALL.iter().filter(|k| legal(kind, **k) && d.base_props.get(**k) as i32 - p.get(**k) as i32 >= 20).take(4).map(|k| if p.get(*k) == 0 { format!("{} (no longer {})", k.name(), prop_gloss(*k)) } else { format!("{} down to {}", k.name(), p.get(*k)) }).collect();
    if !lost.is_empty() { notes.push(format!("Lost: {}.", lost.join(", "))); }
    if let Some(w) = weak_note { notes.push(format!("Weakness: {}.", prop_word(w))); }
    if let Some(q) = quirk_note { notes.push(format!("{} ({inst}): it {q}.", band(inst))); }
    if let Some(r) = &revert_note { notes.push(format!("{} ({inst}): each one {r}.{}", band(inst), if d.binder == 0 && !d.parents.is_empty() { " A stable binder would steady it." } else { "" })); }
    let mut lore = d.does.iter().map(|s| { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + "." }).collect::<Vec<_>>().join(" ");
    if !f.lore.is_empty() { lore = format!("{} {lore}", f.lore); }
    if let Some(w) = weak_note { lore = format!("{lore} Fears {}.", prop_word(w)); }
    if lore.trim().is_empty() { lore = match kind { ThingKind::Creature => format!("{} {}.", if adj.is_empty() { "A new kind of".to_string() } else { format!("A {} kind of", adj.to_lowercase()) }, d.plain.to_lowercase()), _ => notes.iter().find(|n| !n.starts_with("Gained")).cloned().unwrap_or_default() }; }
    if let Some(pp) = props_mut(&mut d.c) { *pp = p; }
    if let Some(r) = rules_mut(&mut d.c) { *r = all; }
    identify(&mut d.c, key, name, text::clean(lore.trim(), limits::LORE_LEN), Origin::Player { parents: d.parents.clone(), words: d.words.clone() });
    // Marks of the reactions it came through stay readable by later fusions.
    { let tags = tags_mut(&mut d.c); let marks: Vec<Sym> = tags.iter().copied().filter(|t| t.as_str().starts_with("x_")).take(3).collect(); tags.retain(|t| !t.as_str().starts_with("x_")); tags.truncate(8 - marks.len()); tags.extend(marks); }
    // a spell with rules of its own is cast by them, not by three glyphs (magic_words.rs)
    // ... and one the words gave nothing to do lets loose what it is made of, or at least shows
    if matches!(d.c, Creation::Spell(_)) && rules(&d.c).is_empty() && let Some(note) = crate::repair::fix_facet(&mut d.c, crate::promise::Facet::Casts, reg) { let _ = note; notes.push("The words named nothing it could do, so it does what comes naturally.".into()); }
    if let Creation::Spell(s) = &mut d.c && !s.rules.is_empty() && !s.tags.contains(&crate::magic::words::mark()) { s.tags.truncate(7); s.tags.push(crate::magic::words::mark()); }
    validate::creation(&mut d.c, reg).map_err(|e| e.0)?;
    let color = look(&d.c).base;
    Ok(Made { creation: d.c, instability: inst, color, notes, words: vec![], found: f.found })
}

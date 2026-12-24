//! The recipe graph, asked one plain question: "how do I get this, from what I have?"
//! Pure: only ws-types, no state. This one file is compiled into ws-ui (helper page, pinned card, pack marks)
//! and into ws-sim (`guide.rs`, the ideas of "What can I do?"), so both always agree.
//! Notes: docs/build/guide.md.
use ws_types::*;

/// What the player has to work with.
#[derive(Clone, Copy)]
pub struct Have<'a> { pub slots: &'a [ItemStack], pub stations: &'a [StationKind], /** recipe keys the player knows, sorted */ pub known: &'a [Sym] }

/// Where a raw thing comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /** break this block; `hard` > 30 wants a tool of class `tool` */ Dig { block: Sym, tool: ToolClass, hard: u8 },
    /** any tree trunk */ Tree, /** a creature drops it */ Hunt { species: Sym }, /** an ore: best near this height */ Ore { block: Sym, y: u8, tool: ToolClass, hard: u8 },
    /** grows in this biome */ Grows { block: Sym, biome: Sym }, /** nothing in the content says: trade, crates, luck */ Find,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Go and get a raw thing: `have` of `need` in the pack. `tag` is set when anything with that tag will do.
    Get { thing: Thing, tag: Sym, need: u16, have: u16, from: Source },
    /// Stand at this station; `block` is what to build or find when there is none (`here` = one is in reach now).
    Station { kind: StationKind, block: Thing, here: bool },
    /// Make it. `ready` = everything it takes is in the pack now and the station is in reach.
    Make { recipe: Sym, out: Thing, times: u16, makes: u16, station: StationKind, ready: bool, known: bool },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub target: Thing, pub count: u16, /** already in the pack */ pub have: u16,
    /// In the order to do them.
    pub steps: Vec<Step>,
    /// Raw things still to fetch: (thing, have, need).
    pub missing: Vec<(Thing, u16, u16)>,
    /// Every thing the plan uses up, missing or not: (thing, have, need). This is what the pack marks.
    pub wanted: Vec<(Thing, u16, u16)>,
    /// The last step can be made this minute.
    pub can_now: bool,
    /// Nothing is missing: only making is left.
    pub all_here: bool,
}

pub fn count_of(slots: &[ItemStack], t: Thing) -> u16 { slots.iter().filter(|s| s.count > 0 && s.thing == t).fold(0u32, |a, s| a + s.count as u32).min(u16::MAX as u32) as u16 }

/// The block that is a station of this kind.
pub fn station_block(reg: &Registry, kind: StationKind) -> Option<Thing> {
    reg.blocks.iter().find(|b| b.role == BlockRole::Station && b.station == kind && b.origin == Origin::Core && b.key.is_some()).map(|b| Thing::block(b.key))
}

/// Where a thing with no recipe comes from, read from blocks, trees, ores, biomes and creature drops.
pub fn source(reg: &Registry, t: Thing) -> Source {
    let dig = |b: &BlockDef| Source::Dig { block: b.key, tool: b.tool, hard: reg.props(Thing::block(b.key)).get(Prop::Hard) };
    match t.kind {
        ThingKind::Block => {
            let Some(b) = reg.block_by_key(t.key) else { return Source::Find };
            if b.tags.iter().any(|x| x.as_str() == "trunk") { return Source::Tree; }
            if let Some(o) = reg.ores.iter().find(|o| o.block == t.key) { return Source::Ore { block: t.key, y: o.y_peak, tool: b.tool, hard: reg.props(t).get(Prop::Hard) }; }
            if let Some(bi) = reg.biomes.iter().find(|bi| bi.plants.iter().any(|p| p.0 == t.key)) { return Source::Grows { block: t.key, biome: bi.key }; }
            dig(b)
        }
        ThingKind::Item => {
            // the softest block that drops it, plants and leaves first; then a creature
            let mut best: Option<(&BlockDef, u32)> = None;
            for b in reg.blocks.iter() {
                if b.key.is_none() || b.origin != Origin::Core || !b.drops.iter().any(|d| d.item == t && d.chance_pct >= 20) { continue; }
                let hard = reg.props(Thing::block(b.key)).get(Prop::Hard) as u32;
                let common = if b.tags.iter().any(|x| matches!(x.as_str(), "plant" | "leaf")) { 0 } else { 200 };
                let pure = if b.drops.len() == 1 { 0 } else { 40 };
                let score = hard + common + pure;
                if best.is_none_or(|x| score < x.1) { best = Some((b, score)); }
            }
            if let Some((b, _)) = best {
                if b.tags.iter().any(|x| x.as_str() == "trunk") { return Source::Tree; }
                if let Some(o) = reg.ores.iter().find(|o| o.block == b.key) { return Source::Ore { block: b.key, y: o.y_peak, tool: b.tool, hard: reg.props(Thing::block(b.key)).get(Prop::Hard) }; }
                return dig(b);
            }
            if let Some(s) = reg.species.iter().filter(|s| s.origin == Origin::Core && s.drops.iter().any(|d| d.item == t)).min_by_key(|s| (if s.hp == 0 { 40 } else { s.hp }, s.key.as_str())) { return Source::Hunt { species: s.key }; }
            Source::Find
        }
        _ => Source::Find,
    }
}

struct Ctx<'a> { reg: &'a Registry, have: Have<'a>, stock: Vec<(Thing, u32)>, used: Vec<(Thing, u32)>, steps: Vec<Step>, stack: Vec<Thing>, budget: u32 }

impl<'a> Ctx<'a> {
    fn stock_of(&self, t: Thing) -> u32 { self.stock.iter().find(|s| s.0 == t).map(|s| s.1).unwrap_or(0) }
    fn take(&mut self, t: Thing, n: u32) -> u32 {
        let Some(s) = self.stock.iter_mut().find(|s| s.0 == t) else { return 0 };
        let got = s.1.min(n); s.1 -= got;
        if got > 0 { match self.used.iter_mut().find(|u| u.0 == t) { Some(u) => u.1 += got, None => self.used.push((t, got)) } }
        got
    }
    fn put(&mut self, t: Thing, n: u32) { match self.stock.iter_mut().find(|s| s.0 == t) { Some(s) => s.1 += n, None => self.stock.push((t, n)) } }
    fn knows(&self, r: &RecipeDef) -> bool { r.known || self.have.known.binary_search(&r.key).is_ok() || self.have.known.contains(&r.key) }
    fn at(&self, k: StationKind) -> bool { k == StationKind::Hand || self.have.stations.contains(&k) }

    /// The thing an ingredient stands for: what is in the pack if anything fits, else the plainest thing with the tag.
    fn pick(&self, ing: &Ingredient) -> (Thing, Sym) {
        match *ing {
            Ingredient::Exact(t) => (t, Sym::NONE),
            Ingredient::Tag(tag) => {
                if let Some(s) = self.stock.iter().filter(|s| s.1 > 0 && self.reg.tags(s.0).contains(&tag)).max_by_key(|s| s.1) { return (s.0, tag); }
                let b = self.reg.blocks.iter().find(|b| b.key.is_some() && b.origin == Origin::Core && b.tags.contains(&tag)).map(|b| Thing::block(b.key));
                let i = self.reg.items.iter().find(|i| i.origin == Origin::Core && i.tags.contains(&tag)).map(|i| Thing::item(i.key));
                (b.or(i).unwrap_or_default(), tag)
            }
        }
    }
    /// What a tool or armour piece is made of: the hardest workable thing in the pack, else the first one hands can make.
    fn material(&self, r: &RecipeDef, units: u32) -> Thing {
        let hard = |t: Thing| self.reg.tool_props(t.key).get(Prop::Hard);
        if let Some(s) = self.stock.iter().filter(|s| s.1 >= units && self.reg.makes(r, s.0)).max_by_key(|s| (hard(s.0), s.0.key.as_str())) { return s.0; }
        // tools start with wood; anything else with the first workable thing hands can make
        let plank = Thing::block(Sym::new("plank")); if self.reg.exists(plank) && self.reg.makes(r, plank) { return plank; }
        if let Some(s) = self.stock.iter().filter(|s| s.1 > 0 && self.reg.makes(r, s.0) && hard(s.0) >= 40).max_by_key(|s| (s.1, s.0.key.as_str())) { return s.0; }
        self.reg.items.iter().filter(|d| d.workable && d.origin == Origin::Core && self.reg.recipes.iter().any(|r| r.output.0 == Thing::item(d.key) && r.station == StationKind::Hand && r.known))
            .min_by_key(|d| (d.props.get(Prop::Hard), d.key.as_str())).map(|d| Thing::item(d.key)).unwrap_or_default()
    }
    /// How short the pack is for one round of a recipe, counted in things.
    fn shortfall(&self, r: &RecipeDef) -> u32 {
        let mut s = 0;
        for (ing, c) in &r.inputs { let (t, _) = self.pick(ing); s += (*c as u32).saturating_sub(self.stock_of(t)); }
        if r.material_units > 0 { s += (r.material_units as u32).saturating_sub(self.stock_of(self.material(r, r.material_units as u32))); }
        s
    }
    fn best_recipe(&self, t: Thing) -> Option<&'a RecipeDef> {
        let reg = self.reg;
        reg.recipes.iter().filter(|r| r.output.0 == t && r.output.1 > 0)
            .min_by_key(|r| (if self.knows(r) { 0u32 } else { 1000 } + if self.at(r.station) { 0 } else { 30 } + r.station as u32 * 4 + self.shortfall(r) * 3 + r.inputs.len() as u32, r.key.as_str()))
    }

    /// Make sure `n` of `t` is in the virtual pack. True when that needs no fetching.
    fn want(&mut self, t: Thing, tag: Sym, n: u32, depth: u8) -> bool {
        let got = self.take(t, n); let rest = n - got;
        if rest == 0 { return true; }
        if self.budget == 0 || !self.reg.exists(t) { self.get(t, tag, rest); return false; }
        self.budget -= 1;
        let recipe = if depth < 6 && !self.stack.contains(&t) { self.best_recipe(t) } else { None };
        let Some(r) = recipe else { self.get(t, tag, rest); return false; };
        let times = rest.div_ceil(r.output.1 as u32).min(999);
        self.stack.push(t);
        let mut ok = true;
        let here = self.at(r.station);
        if r.station != StationKind::Hand && !self.steps.iter().any(|s| matches!(s, Step::Station { kind, .. } if *kind == r.station)) {
            let block = station_block(self.reg, r.station).unwrap_or_default();
            // a station carried in the pack only needs setting down; one that is missing has to be made first
            if !here && self.reg.exists(block) && self.stock_of(block) == 0 { ok &= self.want(block, Sym::NONE, 1, depth + 1); self.put(block, 1); }
            self.steps.push(Step::Station { kind: r.station, block, here });
        }
        if !here { ok = false; }
        for (ing, c) in &r.inputs { let (th, tg) = self.pick(ing); ok &= self.want(th, tg, *c as u32 * times, depth + 1); }
        if r.material_units > 0 { let m = self.material(r, r.material_units as u32 * times); ok &= self.want(m, Sym::new("workable"), r.material_units as u32 * times, depth + 1); }
        if r.fuel > 0 && !self.stock.iter().any(|s| s.1 > 0 && self.reg.props(s.0).get(Prop::Fuel) > 0) { ok &= self.want(Thing::block(Sym::new("plank")), Sym::new("fuel"), 1, depth + 1); }
        self.stack.pop();
        let known = self.knows(r);
        self.steps.push(Step::Make { recipe: r.key, out: t, times: times as u16, makes: (times * r.output.1 as u32).min(u16::MAX as u32) as u16, station: r.station, ready: ok && known, known });
        self.put(t, times * r.output.1 as u32);
        self.take(t, rest);
        ok && known
    }
    fn get(&mut self, t: Thing, tag: Sym, rest: u32) {
        for s in self.steps.iter_mut() { if let Step::Get { thing, need, .. } = s && *thing == t { *need = (*need as u32 + rest).min(u16::MAX as u32) as u16; return; } }
        let from = if tag.as_str() == "trunk" { Source::Tree } else { source(self.reg, t) };
        self.steps.push(Step::Get { thing: t, tag: if tag.as_str() == "workable" { Sym::NONE } else { tag }, need: rest.min(u16::MAX as u32) as u16, have: 0, from });
    }
}

/// The whole way to `count` of `target`, shortest honest version: what to fetch, where to stand, what to make, in order.
pub fn plan(reg: &Registry, have: Have, target: Thing, count: u16) -> Plan {
    let mut stock: Vec<(Thing, u32)> = Vec::new();
    for s in have.slots.iter().take(ARMOR_AT) { if s.count > 0 { match stock.iter_mut().find(|x| x.0 == s.thing) { Some(x) => x.1 += s.count as u32, None => stock.push((s.thing, s.count as u32)) } } }
    let owned = stock.clone();
    let have_now = owned.iter().find(|s| s.0 == target).map(|s| s.1).unwrap_or(0);
    let mut c = Ctx { reg, have, stock, used: Vec::new(), steps: Vec::new(), stack: Vec::new(), budget: 48 };
    // asking how to get something always means "one more than I have"
    if let Some(s) = c.stock.iter_mut().find(|s| s.0 == target) { s.1 = 0; }
    c.want(target, Sym::NONE, count.max(1) as u32, 0);
    let own = |t: Thing| owned.iter().find(|s| s.0 == t).map(|s| s.1).unwrap_or(0).min(u16::MAX as u32) as u16;
    let mut p = Plan { target, count: count.max(1), have: have_now.min(u16::MAX as u32) as u16, ..Default::default() };
    for (t, n) in &c.used { if owned.iter().any(|s| s.0 == *t) { p.wanted.push((*t, own(*t), (*n).min(u16::MAX as u32) as u16)); } }
    for s in c.steps.iter_mut() {
        if let Step::Get { thing, need, have, .. } = s {
            let used = c.used.iter().find(|u| u.0 == *thing).map(|u| u.1).unwrap_or(0);
            let total = (*need as u32 + used).min(u16::MAX as u32) as u16; *have = own(*thing).min(total); *need = total;
            p.missing.push((*thing, *have, *need));
            match p.wanted.iter_mut().find(|w| w.0 == *thing) { Some(w) => { w.1 = *have; w.2 = *need; } None => p.wanted.push((*thing, *have, *need)) }
        }
    }
    p.steps = c.steps;
    p.all_here = p.missing.is_empty() && p.steps.iter().all(|s| !matches!(s, Step::Station { here: false, .. }));
    p.can_now = matches!(p.steps.last(), Some(Step::Make { ready: true, .. }));
    p
}

// ------------------------------------------------------------------ words

fn lower_first(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_lowercase().collect::<String>() + c.as_str(), None => String::new() } }
/// "bench", "chert nodule": a thing's name inside a sentence.
pub fn noun(reg: &Registry, t: Thing) -> String { lower_first(reg.name(t)) }
/// "a bench", "an axe", "some planks" is too clever for content names: only a / an.
pub fn a(noun: &str) -> String { let v = noun.chars().next().is_some_and(|c| "aeiou".contains(c.to_ascii_lowercase())); format!("{} {noun}", if v { "an" } else { "a" }) }
pub fn tool_word(t: ToolClass) -> &'static str { match t { ToolClass::None => "hands", ToolClass::Dig => "a spade", ToolClass::Chop => "an axe", ToolClass::Mine => "a pick", ToolClass::Cut => "a sickle" } }
pub fn station_word(k: StationKind) -> &'static str { match k { StationKind::Hand => "by hand", StationKind::Bench => "at a bench", StationKind::Hearth => "at a hearth", StationKind::Kiln => "in a kiln", StationKind::Forge => "at a forge", StationKind::Loom => "on a loom", StationKind::Resonator => "in a resonator" } }
fn tag_word(tag: Sym) -> Option<&'static str> { Some(match tag.as_str() { "trunk" => "log", "dye" => "dye", "fuel" => "fuel", "leaf" => "leaves", "plant" => "plant", "food" => "food", "wood" => "wood", "fiber" => "fiber", "stone" => "stone", _ => return None }) }
/// What to call the thing of a `Get` step: "log (any tree)" when a tag is enough.
pub fn get_noun(reg: &Registry, thing: Thing, tag: Sym) -> String { match tag_word(tag) { Some(w) if tag.is_some() => format!("{w} (any)"), _ => noun(reg, thing) } }

/// Where it comes from, as the chronicler would say it. May hold `{Dig}`-style key tokens.
pub fn source_line(reg: &Registry, from: &Source) -> String {
    let hands = |hard: u8, tool: ToolClass| if hard > 30 { format!("Too hard for hands: bring {}.", tool_word(if tool == ToolClass::None { ToolClass::Mine } else { tool })) } else { "Hands will do.".to_string() };
    match *from {
        Source::Tree => "Any tree. Hold {Dig} on the trunk.".into(),
        Source::Dig { block, tool, hard } => format!("Break {}. {}", noun(reg, Thing::block(block)), hands(hard, tool)),
        Source::Ore { block, y, tool, hard } => { let depth = DEFAULT_SEA_LEVEL - y as i32; let wherey = if depth > 8 { format!("about {depth} blocks below the river") } else if depth < -8 { "up in the hills".to_string() } else { "near the surface, in rock and gravel".to_string() }; format!("{} lies {wherey}. {}", ws_types::text::title_case(&noun(reg, Thing::block(block))), hands(hard, tool)) }
        Source::Grows { block, biome } => format!("{} grows in {}.", ws_types::text::title_case(&noun(reg, Thing::block(block))), reg.biome(biome).map(|b| lower_first(&b.name)).unwrap_or_else(|| "the wild".into())),
        Source::Hunt { species } => format!("{} carry it.", reg.species(species).map(|s| if s.plural.is_empty() { format!("{}s", s.name) } else { ws_types::text::title_case(&s.plural) }).unwrap_or_else(|| "Creatures".into())),
        Source::Find => "Nobody makes it. Trade for it, or look in old crates.".into(),
    }
}

/// One step as one line. May hold key tokens.
pub fn step_line(reg: &Registry, s: &Step) -> String {
    match s {
        Step::Get { thing, tag, need, have, from } => { let left = need.saturating_sub(*have); format!("Fetch {left} \u{00D7} {}. {}", get_noun(reg, *thing, *tag), source_line(reg, from)) }
        Step::Station { kind, block, here } => { let n = if reg.exists(*block) { noun(reg, *block) } else { kind.label().to_lowercase() }; if *here { format!("Stand by the {n}.") } else { format!("Set {} down and stand by it.", a(&n)) } }
        Step::Make { out, times, makes, station, known, .. } => {
            let n = noun(reg, *out);
            let what = if *times > 1 || *makes > 1 { format!("{makes} \u{00D7} {n}") } else { a(&n) };
            if *known { format!("Make {what} {}.", station_word(*station)) } else { format!("Make {what} {}. You have not worked out how yet: hold its parts once.", station_word(*station)) }
        }
    }
}

/// The plan in one breath, for an idea line: what to do first.
pub fn first_move(reg: &Registry, p: &Plan) -> String {
    let n = noun(reg, p.target);
    if p.can_now && p.steps.len() == 1 { return format!("You can make {} right now. {{Inventory}} opens the pack; the makings are on the bench side.", a(&n)); }
    if p.all_here { if let Some(Step::Make { out, station, .. }) = p.steps.iter().find(|s| matches!(s, Step::Make { .. })) { return format!("Everything for {} is in your pack. Start with {} {}: {{Inventory}}.", a(&n), a(&noun(reg, *out)), station_word(*station)); } }
    match p.steps.iter().find(|s| matches!(s, Step::Get { need, have, .. } if need > have)) {
        Some(Step::Get { thing, tag, need, have, from }) => format!("For {} you still need {} \u{00D7} {}. {}", a(&n), need - have, get_noun(reg, *thing, *tag), source_line(reg, from)),
        _ => match p.steps.iter().find(|s| matches!(s, Step::Station { here: false, .. })) {
            Some(Step::Station { block, kind, .. }) => format!("{} wants {}: set one down first.", ws_types::text::title_case(&a(&n)), a(&if reg.exists(*block) { noun(reg, *block) } else { kind.label().to_lowercase() })),
            _ => format!("{} is out of reach for now.", ws_types::text::title_case(&a(&n))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reg() -> &'static Registry { &ws_content::content().registry }
    fn slots(v: &[(Thing, u16)]) -> Vec<ItemStack> { let mut s = vec![ItemStack::default(); SLOTS]; for (i, (t, n)) in v.iter().enumerate() { s[i] = ItemStack::new(*t, *n); } s }
    fn b(k: &str) -> Thing { Thing::block(Sym::new(k)) }
    fn i(k: &str) -> Thing { Thing::item(Sym::new(k)) }

    #[test]
    fn an_axe_from_nothing_only_needs_a_tree() {
        let s = slots(&[]); let p = plan(reg(), Have { slots: &s, stations: &[StationKind::Hand], known: &[] }, i("axe"), 1);
        assert!(!p.can_now && !p.all_here);
        assert!(!p.missing.is_empty() && p.missing.iter().all(|m| reg().tags(m.0).iter().any(|t| t.as_str() == "trunk")), "{:?}", p.missing);
        assert!(matches!(p.steps.last(), Some(Step::Make { out, .. }) if *out == i("axe")));
        // fetching comes before the making that uses it
        let get = p.steps.iter().position(|s| matches!(s, Step::Get { .. })).unwrap();
        let make = p.steps.iter().position(|s| matches!(s, Step::Make { out, .. } if *out == b("plank"))).unwrap();
        assert!(get < make);
        for s in &p.steps { assert!(!step_line(reg(), s).is_empty()); }
    }
    #[test]
    fn an_axe_with_everything_is_only_making() {
        let s = slots(&[(b("plank"), 16)]); let p = plan(reg(), Have { slots: &s, stations: &[StationKind::Hand], known: &[] }, i("axe"), 1);
        assert!(p.all_here && p.missing.is_empty(), "{:?}", p.steps);
        assert!(p.steps.iter().all(|s| matches!(s, Step::Make { .. })));
        // the best material in the pack is the one used
        for m in [i("knapped_chert"), b("stone"), b("plank")] {
            let s = slots(&[(i("stick"), 2), (m, 3)]); let p = plan(reg(), Have { slots: &s, stations: &[StationKind::Hand], known: &[] }, i("axe"), 1);
            assert!(p.can_now && p.steps.len() == 1, "{m:?}: {:?}", p.steps);
        }
    }
    #[test]
    fn a_station_recipe_asks_for_the_station() {
        // something only a kiln makes
        let r = reg(); let out = r.recipes.iter().find(|x| x.station == StationKind::Kiln && r.recipes.iter().filter(|y| y.output.0 == x.output.0).all(|y| y.station == StationKind::Kiln)).expect("a kiln-only thing").output.0;
        let s = slots(&[]); let p = plan(r, Have { slots: &s, stations: &[StationKind::Hand], known: &[] }, out, 1);
        assert!(p.steps.iter().any(|s| matches!(s, Step::Station { kind: StationKind::Kiln, here: false, .. })), "{:?}", p.steps);
        assert!(!p.all_here && !p.can_now);
        // the kiln itself is planned before it is stood at
        let kiln = p.steps.iter().position(|s| matches!(s, Step::Make { out, .. } if *out == b("kiln"))).expect("make a kiln");
        let stand = p.steps.iter().position(|s| matches!(s, Step::Station { kind: StationKind::Kiln, .. })).unwrap();
        assert!(kiln < stand, "{:?}", p.steps);
        let p = plan(r, Have { slots: &s, stations: &[StationKind::Hand, StationKind::Kiln], known: &[] }, out, 1);
        assert!(p.steps.iter().any(|s| matches!(s, Step::Station { kind: StationKind::Kiln, here: true, .. })));
    }
    #[test]
    fn every_shipped_thing_plans_without_looping() {
        let s = slots(&[]); let r = reg(); let mut n = 0;
        for d in r.items.iter() { let p = plan(r, Have { slots: &s, stations: &[StationKind::Hand], known: &[] }, Thing::item(d.key), 1); assert!(p.steps.len() <= 64 && !p.steps.is_empty(), "{}", d.key.as_str()); n += 1; }
        for d in r.blocks.iter().filter(|d| d.key.is_some()) { let p = plan(r, Have { slots: &s, stations: &[StationKind::Hand], known: &[] }, Thing::block(d.key), 1); assert!(p.steps.len() <= 64, "{}", d.key.as_str()); }
        assert!(n > 90);
    }
    #[test]
    fn raw_things_say_where_they_come_from() {
        let r = reg();
        assert_eq!(source(r, b("paleleaf_log")), Source::Tree);
        assert!(matches!(source(r, i("fiber")), Source::Dig { hard, .. } if hard <= 30));
        assert!(!source_line(r, &source(r, b("chert"))).is_empty());
    }
}

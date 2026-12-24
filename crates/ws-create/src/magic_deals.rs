//! Grudges and commissions. A villager with a need asks a magician (or the player) for a spell, names a price, and remembers how it went.
//! Grudges come from what magic can see for itself (who hurt whom, who stole, whose miscast scared whom); ws-mind may also set them.
use super::{glyphs::Glyphs, tune, CasterKind, Hit, MagicState};
use serde::{Deserialize, Serialize};
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum DealState { #[default] Open, Done, Botched, Lapsed }
/// One request for a spell. Open ones are waiting for the cast; closed ones are what the client remembers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Deal {
    pub client: EntityId, pub client_name: String, pub magician: EntityId, pub magician_name: String,
    /** the tag asked for (`heal`, `curse`, `need:cold` ...) or, for a hired spell or a lesson, the spell's key */ pub want: Sym, pub target: EntityId, pub target_name: String,
    pub pay: Thing, pub price: u16, pub asked: u64, pub due: u64, pub state: DealState, /** what the client said */ pub words: String,
}
fn is(e: &EntityInfo, k: Kinds) -> bool { e.kind.0 & k.0 != 0 }
/// What villagers pay with: the first of these the world has.
fn coin(reg: &Registry) -> Thing { ["egg", "bread", "hullgrain", "honeycomb", "wool_tuft", "salt_pinch"].iter().map(|k| Thing::item(Sym::new(k))).find(|t| reg.exists(*t)).unwrap_or_default() }
fn price_words(reg: &Registry, d: &Deal) -> String { if d.price == 0 || d.pay.key.is_none() { "thanks".to_string() } else { super::count_words(d.price, reg.name(d.pay)) } }

impl MagicState {
    /// 0..=100: how much `a` holds against `b`.
    pub fn grudge(&self, a: EntityId, b: EntityId) -> u8 { self.grudges.iter().find(|g| g.0 == a.0 && g.1 == b.0).map_or(0, |g| g.2) }
    /// ws-mind knows grudges magic cannot see; it may set them here.
    pub fn set_grudge(&mut self, a: EntityId, b: EntityId, v: u8) { let now = self.grudge(a, b) as i16; self.bump(a, b, v.min(100) as i16 - now); }
    pub(super) fn bump(&mut self, a: EntityId, b: EntityId, by: i16) {
        if a == b || a.is_none() || b.is_none() { return; }
        match self.grudges.iter_mut().find(|g| g.0 == a.0 && g.1 == b.0) {
            Some(g) => g.2 = (g.2 as i16 + by).clamp(0, 100) as u8,
            None if by > 0 => { if self.grudges.len() >= 64 && let Some(i) = (0..self.grudges.len()).min_by_key(|i| self.grudges[*i].2) { self.grudges.remove(i); } self.grudges.push((a.0, b.0, by.min(100) as u8)); }
            None => {}
        }
    }
    /// Open requests first, then what was settled lately.
    pub fn deals(&self) -> &[Deal] { &self.deals }
    /// What `client` thinks of `magician` from past dealings: +1 a job done, -2 a job botched.
    pub fn standing(&self, client: EntityId, magician: EntityId) -> i8 { self.deals.iter().filter(|d| d.client == client && d.magician == magician).map(|d| match d.state { DealState::Done => 1, DealState::Botched => -2, _ => 0 }).sum::<i8>().clamp(-8, 8) }
    pub(super) fn open_deal(&self, magician: EntityId) -> Option<usize> { self.deals.iter().position(|d| d.state == DealState::Open && d.magician == magician) }
    fn push_deal(&mut self, d: Deal) { if self.deals.len() >= 24 && let Some(i) = self.deals.iter().position(|d| d.state != DealState::Open) { self.deals.remove(i); }
        if self.deals.len() < 24 { self.deals.push(d); }
    }
    /// A finished dealing that never waited (a lesson): remembered like any other.
    pub(super) fn close_deal(&mut self, w: &dyn WorldRead, client: EntityId, magician: EntityId, want: Sym, price: (Thing, u16), ok: bool) {
        let d = Deal { client, client_name: self.name_of(w, client), magician, magician_name: self.name_of(w, magician), want, pay: price.0, price: price.1, asked: w.tick(), due: w.tick(), state: if ok { DealState::Done } else { DealState::Botched }, ..Default::default() };
        self.push_deal(d); if ok { self.stats.deals += 1; }
    }

    /// The player hires a magician to cast one of their spells on something. Paid up front; a botched job is refunded.
    pub fn hire(&mut self, w: &dyn WorldRead, magician: EntityId, spell: Sym, target: EntityId, has: u16, ops: &mut Vec<Op>) -> Result<u16, String> {
        let (reg, who) = (w.registry(), self.name_of(w, magician));
        let m = self.casters.get(&magician.0).filter(|m| !matches!(m.kind, CasterKind::Player | CasterKind::Innate)).ok_or("They are no magician.")?;
        let s = m.book.iter().find(|s| s.key == spell).ok_or_else(|| format!("{who} does not know that spell."))?;
        if self.standing(EntityId::PLAYER, magician) < 0 { return Err(format!("{who} will not work for you again just yet.")); }
        if self.open_deal(magician).is_some() { return Err(format!("{who} already has a job on.")); }
        let (pay, price) = (coin(reg), (1 + Glyphs::of(s).cost() / 4).min(8));
        if has < price && !pay.key.is_none() { return Err(format!("{who} wants {} for {}. You have {has}.", super::count_words(price, reg.name(pay)), s.name)); }
        let d = Deal { client: EntityId::PLAYER, client_name: "You".into(), magician, magician_name: who.clone(), want: spell, target, target_name: w.entity(target).map_or(String::new(), |e| self.target_words_pub(w, &e)), pay, price, asked: w.tick(), due: w.tick() + tune::DEAL_WAIT, state: DealState::Open, words: format!("Cast {} for me.", s.name) };
        if !pay.key.is_none() { ops.push(Op::TakeItem { from: EntityId::PLAYER, thing: pay, count: price }); }
        ops.push(Op::Speech { who: magician, text: "Leave it with me.".into(), mood: Mood::Content, reply: true });
        self.note(w, format!("You hired {who} to cast {} for {}.", s.name, price_words(reg, &d))); self.push_deal(d); Ok(price)
    }

    /// Villagers near the player who need something look for someone to ask. Also lets stale requests lapse.
    pub(super) fn ask_around(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let (tick, reg) = (w.tick(), w.registry());
        for i in 0..self.deals.len() { if self.deals[i].state == DealState::Open && tick > self.deals[i].due {
            self.deals[i].state = DealState::Lapsed; let d = self.deals[i].clone();
            if d.client != EntityId::PLAYER { ops.push(Op::Speech { who: d.client, text: if d.magician == EntityId::PLAYER { "Never mind. I will ask someone else.".into() } else { "I could have walked to the next village by now.".into() }, mood: Mood::Sorrow, reply: false }); }
            else { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: d.pay, count: d.price }); }
            self.note(w, format!("{} waited for {} and gave up.", d.client_name, super::them(&d.magician_name)));
        } }
        if self.deals.iter().filter(|d| d.state == DealState::Open).count() >= tune::OPEN_DEALS { return; }
        let Some(p) = w.entity(EntityId::PLAYER) else { return };
        let mut v = std::mem::take(&mut self.scratch); v.clear(); w.near(p.pos, 48.0, 48, &mut v);
        let (night, snow, pay) = (w.time_of_day() >= 0.5, w.weather() == WeatherKind::Snow, coin(reg));
        let mut made: Option<(Deal, &'static str)> = None;
        for c in v.iter().filter(|e| is(e, Kinds::VILLAGER) && e.hp_pct > 0 && !self.casters.contains_key(&e.id.0)) {
            if self.deals.iter().any(|d| d.client == c.id && (d.state == DealState::Open || tick.saturating_sub(d.asked) < 2400)) { continue; }
            let enemy = v.iter().find(|x| x.id != c.id && self.grudge(c.id, x.id) >= tune::GRUDGE && x.pos.distance(c.pos) <= 32.0);
            let (want, target): (&'static str, EntityInfo) = if c.hp_pct < 60 { ("heal", *c) } else if let Some(x) = enemy { ("curse", *x) } else if snow { ("need:cold", *c) }
                else if Rng::new(w.seed(), tick, c.id.0 as u64, 0x4D30).below(30) == 0 { (if night { "need:dark" } else { "need:crops" }, *c) } else { continue };
            let has = |m: &super::Caster| m.book.iter().find(|s| s.tags.iter().any(|t| t.as_str() == want) && (s.form != SpellForm::Self_ || want == "need:dark")).map(|s| Glyphs::of(s).cost());
            // the nearest magician who can do it and has not botched a job for them; the player counts if close
            let mut best: Option<(f32, EntityId, u16)> = None;
            for m in v.iter().filter(|m| m.id != c.id && m.id != target.id) {
                let Some(k) = self.casters.get(&m.id.0).filter(|k| k.kind != CasterKind::Innate) else { continue }; let d = m.pos.distance(c.pos);
                if d > if m.id == EntityId::PLAYER { 10.0 } else { 24.0 } || self.standing(c.id, m.id) < 0 || self.open_deal(m.id).is_some() || (m.id == EntityId::PLAYER && want == "curse" && target.id == EntityId::PLAYER) { continue; }
                if let Some(cost) = has(k) && best.is_none_or(|b| d < b.0) { best = Some((d, m.id, cost)); }
            }
            let Some((_, magician, cost)) = best else { continue };
            let (cn, mn, tn) = (self.name_of(w, c.id), self.name_of(w, magician), if target.id == c.id { String::new() } else { self.target_words_pub(w, &target) });
            let mut d = Deal { client: c.id, client_name: cn, magician, magician_name: mn.clone(), want: Sym::new(want), target: target.id, target_name: tn.clone(), pay, price: (1 + cost / 4).min(6) + (self.standing(c.id, magician) >= 2) as u16, asked: tick, due: tick + tune::DEAL_WAIT, state: DealState::Open, words: String::new() };
            let (m, p) = (if magician == EntityId::PLAYER { "You there".to_string() } else { mn }, price_words(reg, &d));
            d.words = match want { "heal" => format!("{m}, it hurts. I can give you {p}."), "curse" => format!("{m}. {} has it coming. {p} if you see to it.", super::cap_first(&tn)), "need:cold" => format!("{m}, I cannot feel my hands. {p} for some warmth?"), "need:dark" => format!("{m}, it is too dark to work. {p} for a light?"), _ => format!("{m}, the rows are slow this year. {p} if you hurry them along.") };
            made = Some((d, want)); break;
        }
        self.scratch = v;
        let Some((d, want)) = made else { return };
        ops.push(Op::Speech { who: d.client, text: d.words.clone(), mood: if want == "curse" { Mood::Anger } else { Mood::Sorrow }, reply: d.magician == EntityId::PLAYER });
        if d.magician == EntityId::PLAYER { ops.push(Op::Toast { title: format!("{} asks a favour", d.client_name), text: d.words.clone(), icon: sym!("rune") }); }
        self.note(w, format!("{} to {}: \"{}\"", d.client_name, super::them(&d.magician_name), d.words)); self.push_deal(d);
    }

    /// The job is done or botched: pay, thank or complain, and remember.
    pub(super) fn settle(&mut self, w: &dyn WorldRead, i: usize, spell: &str, ok: bool, ops: &mut Vec<Op>) {
        let Some(d) = self.deals.get_mut(i) else { return }; d.state = if ok { DealState::Done } else { DealState::Botched }; let d = d.clone();
        let (reg, tick) = (w.registry(), w.tick()); let p = price_words(reg, &d); let player_client = d.client == EntityId::PLAYER;
        if ok {
            self.stats.deals += 1; if let Some(c) = self.casters.get_mut(&d.magician.0) { c.renown = (c.renown + 2).min(50); }
            if d.magician == EntityId::PLAYER && d.price > 0 && !d.pay.key.is_none() { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: d.pay, count: d.price }); }
            let say = ["As promised.", "Worth every bit. Do not tell the others what I paid.", "I will remember this."][rng::hash2(tick, d.client.0 as u64) as usize % 3];
            if !player_client { ops.push(Op::Speech { who: d.client, text: say.into(), mood: Mood::Joy, reply: false }); self.bump(d.client, d.magician, -30); }
            ops.push(Op::Emit(Box::new(Event { tick, pos: BlockPos::default(), actor: d.client, kind: EventKind::Traded { with: d.magician, thing: d.pay } })));
            self.note(w, if player_client { format!("{} did the job you paid {p} for: {spell}.", d.magician_name) } else { format!("{} paid {} {p} for {spell}. {}: \"{say}\"", d.client_name, super::them(&d.magician_name), d.client_name) });
        } else {
            self.stats.botched += 1; if let Some(c) = self.casters.get_mut(&d.magician.0) { c.renown = c.renown.saturating_sub(4); }
            let say = ["I asked for one thing. One.", "Keep it. And keep away from me.", "I am telling everyone."][rng::hash2(tick, d.client.0 as u64) as usize % 3];
            if !player_client { ops.push(Op::Speech { who: d.client, text: say.into(), mood: Mood::Anger, reply: false }); ops.push(Op::SetMood { who: d.client, mood: Mood::Anger, strength: 60 }); self.bump(d.client, d.magician, 30); }
            else if d.price > 0 && !d.pay.key.is_none() { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: d.pay, count: d.price }); }
            self.note(w, if player_client { format!("{} botched the job and gave your {p} back.", d.magician_name) } else { format!("{} will not pay {} for that {spell}. {}: \"{say}\"", d.client_name, super::them(&d.magician_name), d.client_name) });
        }
    }
    /// The player cast something: does it answer a request made of them?
    pub(super) fn player_deal(&mut self, w: &dyn WorldRead, spell: &SpellDef, target: EntityId, at: BlockPos, hits: &[Hit], ok: bool, bad: bool, ops: &mut Vec<Op>) {
        if !ok && !bad { return; }
        let Some(i) = self.deals.iter().position(|d| d.state == DealState::Open && d.magician == EntityId::PLAYER && spell.tags.contains(&d.want) && {
            let near = w.entity(d.client).is_some_and(|e| BlockPos::from_vec(e.pos).dist2(at) <= 12 * 12);
            d.target == target || hits.iter().any(|h| h.who == d.target) || (near && d.want.as_str().starts_with("need:") && (spell.form == SpellForm::Self_ || target.is_none()))
        }) else { return };
        self.settle(w, i, &spell.name, ok, ops);
    }
    pub(super) fn target_words_pub(&self, w: &dyn WorldRead, e: &EntityInfo) -> String { if e.id == EntityId::PLAYER { "you".into() } else if is(e, Kinds::VILLAGER) { self.name_of(w, e.id) } else { format!("the {}", w.registry().name(Thing::creature(e.species)).to_lowercase()) } }
}

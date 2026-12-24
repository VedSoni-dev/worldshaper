//! The miscast table. Rows are data (`content/miscasts/*.ron`); this file rolls severity and turns the lasting rows into laws.
use super::{glyphs::{self, Glyphs, Host}, tune, Bend, BendOrigin, MagicState, Rift};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum MiscastKind { #[default] Fizzle, Sputter, Drift, Swell, Backwash, Flip, WrongNoun, Echo, Stray, Graft, Stick, Habit, Tear }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct MiscastRow { pub lo: u8, pub hi: u8, pub kind: MiscastKind, /** adjective in the law's name */ pub word: String, pub lasting: bool, pub a: u16, pub b: u16, /** Tear only: how wide the stuck spell is, metres. 0 = as wide as the Stick row. */ pub r: u16, pub lines: Vec<String>, pub says: Vec<String> }

fn builtin() -> Vec<MiscastRow> {
    use MiscastKind::*;
    [(1, 30, Fizzle, "", 0, 0), (31, 45, Sputter, "", 0, 50), (46, 55, Drift, "", 8, 0), (56, 63, Swell, "", 2, 10), (64, 70, Backwash, "", 0, 0), (71, 76, Flip, "", 0, 0), (77, 81, WrongNoun, "", 0, 0),
        (82, 86, Echo, "Echoing", 1200, 5), (87, 90, Stray, "Stray", 64, 2400), (91, 94, Graft, "Grafted", 48, 50), (95, 97, Stick, "Stuck", 32, 50), (98, 99, Habit, "Habitual", 0, 25), (100, 255, Tear, "Torn", 900, 20)]
        .into_iter().map(|(lo, hi, kind, word, a, b)| MiscastRow { lo, hi, kind, word: word.into(), lasting: kind >= Echo, a, b, r: 0, lines: vec!["{Whose} {spell} goes wrong.".into()], says: vec![] }).collect()
}
/// The table in severity order. Broken or missing content falls back to the built-in numbers.
pub fn rows() -> &'static [MiscastRow] { &tables().0 }
/// Rows with `lo: 0`: other ways a kind of miscast can turn out, with their own word, numbers and lines. Picked inside the base row's band.
pub fn variants() -> &'static [MiscastRow] { &tables().1 }
fn tables() -> &'static (Vec<MiscastRow>, Vec<MiscastRow>) {
    static R: OnceLock<(Vec<MiscastRow>, Vec<MiscastRow>)> = OnceLock::new();
    R.get_or_init(|| {
        let mut e = Vec::new(); let all: Vec<MiscastRow> = ws_content::load_folder("miscasts", &mut e);
        let (mut v, mut extra): (Vec<_>, Vec<_>) = all.into_iter().partition(|r| r.lo >= 1);
        v.retain(|r| r.lo <= r.hi); v.sort_by_key(|r| r.lo); extra.retain(|r| r.hi == 0 && !r.lines.is_empty()); extra.truncate(64);
        for r in v.iter_mut().chain(&mut extra) { r.lasting = r.kind >= MiscastKind::Echo; r.a = r.a.min(6000); r.b = r.b.min(6000); r.r = r.r.min(64); r.word = text::clean(&r.word, 16); }
        extra.retain(|r| !r.lasting || !r.word.is_empty());
        let whole = !v.is_empty() && e.is_empty() && v[0].lo == 1 && v.windows(2).all(|w| w[0].hi as u16 + 1 == w[1].lo as u16) && v.last().is_some_and(|r| r.hi == 255);
        if whole { (v, extra) } else { (builtin(), Vec::new()) }
    })
}
/// The row for a severity, or one of its variants (same kind). `pick` is any roll; 0 always gives the base row, and every variant is as likely as the base.
pub fn variant(sev: u8, pick: u32) -> (u8, &'static MiscastRow) {
    let (i, base) = row(sev); let mut same = variants().iter().filter(|r| r.kind == base.kind); let n = same.clone().count() as u32;
    match pick % (n + 1) { 0 => (i, base), k => (i, same.nth(k as usize - 1).unwrap_or(base)) }
}
/// (row number, row) for a severity.
pub fn row(sev: u8) -> (u8, &'static MiscastRow) { let r = rows(); let i = r.iter().position(|x| sev >= x.lo && sev <= x.hi).unwrap_or(0); (i as u8, &r[i]) }
/// `d100` is 1..=100. Tears (100+) need strained air (60+), and a tame world (wildness under 75) never gets past Stray (90).
/// What would land above the cap folds back into the fading rows 82..=90, so the cap does not turn every bad roll into the worst allowed one.
pub fn severity(d100: u32, strain: u8, power: u8, deficit: u16, magic_pct: u32, wild_pct: u32) -> u8 {
    let s = d100 as i32 + strain as i32 / 2 + power as i32 / 4 + 2 * deficit as i32 + (magic_pct as i32 - 100) / 5;
    let cap = if wild_pct < 75 { 90 } else if strain < 60 { 99 } else { 255 };
    (if s > cap { 82 + (s - cap - 1) % 9 } else { s }).clamp(1, 255) as u8
}
/// Fill a row line. Unknown tokens stay as written.
pub fn fill(line: &str, pairs: &[(&str, &str)]) -> String { let mut s = line.to_string(); for (k, v) in pairs { if s.contains(k) { s = s.replace(k, v); } } s }

/// Everything a lasting miscast needs to know about the cast that caused it.
pub(super) struct Mishap<'a> { pub caster: EntityId, pub who: &'a str, pub rank: u8, pub spell: &'a SpellDef, pub g: Glyphs, pub power: u8, pub at: BlockPos, pub host: Host, pub kind_words: &'a str, pub target_words: &'a str, pub miss: u8, pub sev: u8, pub strain: u8, pub witnesses: u8 }

impl MagicState {
    /// Rows 82 and up: the mistake becomes a law with a cause, a scar and (through ws-law) a page in the History.
    /// Returns the law's name and its one-sentence text, or None when the world could not hold it.
    pub(super) fn lasting(&mut self, w: &dyn WorldRead, row: &MiscastRow, m: &Mishap, ops: &mut Vec<Op>) -> Option<(String, String)> {
        use MiscastKind::*;
        let tick = w.tick(); let whose = super::whose(m.who);
        let name = text::clean(&format!("{whose} {} {}", row.word, m.spell.name), limits::NAME_LEN);
        let scaled = |pct: u16| ((m.power as u32 * pct.clamp(1, 100) as u32) / 100).max(2) as u8;
        let mut b = Bend { key: self.next_key(), law: None, slot: 0, owner: m.caster, owner_name: m.who.to_string(), owner_rank: m.rank, spell: m.spell.clone(), hash: m.g.hash(), center: m.at, radius: 3, power: m.power, born: tick, proposed: tick,
            expires: u64::MAX, origin: BendOrigin::Miscast(row.kind), host: Host::Any, every: 40, scar: Some(self.scar_at(w, m.at)), locked: false, suspended: None, name, text: String::new(), cause: Cause::default() };
        let (mut rift, mut wandered) = (false, 0);
        match row.kind {
            Echo => { b.radius = m.g.radius().max(3); b.every = row.a.max(200); b.expires = tick + b.every as u64 * row.b.max(1) as u64; }
            Stray => { let mut r = Rng::new(w.seed(), tick, m.caster.0 as u64, 0x4D03); let d = row.a.max(8) as i32 * 7 / 10; let (dx, dz) = (r.range(-d, d), r.range(-d, d));
                let (x, z) = (m.at.x + dx, m.at.z + dz); b.center = BlockPos::new(x, w.surface_y(x, z).unwrap_or(m.at.y), z); b.radius = 4; b.expires = tick + row.b.max(200) as u64; b.scar = Some(b.center); wandered = ((dx * dx + dz * dz) as f32).sqrt() as i32; }
            Graft => { b.radius = row.a.max(8); b.power = scaled(row.b); b.host = m.host; }
            Stick => { b.radius = row.a.clamp(8, 64); b.power = scaled(row.b); }
            // a tear sticks like the Stick row unless its own row says how wide
            Tear => { let stick = rows().iter().find(|r| r.kind == Stick).map_or(32, |r| r.a); b.radius = (if row.r > 0 { row.r } else { stick }).clamp(8, 64); b.power = scaled(50); rift = true; }
            Habit => { b.radius = 0; b.power = scaled(row.b); b.host = match m.host { Host::Kinds(_) => Host::Any, h => h }; }
            _ => return None,
        }
        let effect = glyphs::effect_words(&m.g, b.power);
        b.text = match row.kind {
            Echo => format!("Within {} m of where it went wrong, every {} it happens again: {effect}. {} times, then it stops.", b.radius, super::span(b.every as u64), row.b.max(1)),
            Stray => format!("It wandered {wandered} m off and settled. Within 4 m of there: {effect}. It fades in {}.", super::span(row.b.max(200) as u64)),
            Graft => format!("{}: {effect}, for good.", super::within(m.kind_words, b.radius)),
            Stick => format!("Within {} m of where it went wrong: {effect}, for good.", b.radius),
            Habit => format!("Everywhere, {}: {effect}, for good.", if matches!(b.host, Host::Any) { "every creature" } else { m.kind_words }),
            _ => format!("Within {} m of the tear: {effect}, for good. A rift there casts one of {} spells every {}, {} times, then seals.", b.radius, if m.who == "You" { "your own".to_string() } else { super::whose(m.who) }, super::span(row.a.max(200) as u64), row.b.max(1)),
        };
        b.cause = Cause { kind: CauseKind::Magic, actor: m.who.to_string(), actor_id: m.caster, at: m.at, from: vec![], thing: Some(Thing::spell(m.spell.key)),
            line: format!("{} miscast {} on {}. The risk was {}%, the severity {} ({:?}). {} saw it.", m.who, m.spell.name, m.target_words, m.miss, m.sev, row.kind, match m.witnesses { 0 => "Nobody".to_string(), 1 => "One villager".to_string(), n => format!("{n} villagers") }),
            counts: vec![("risk %".into(), m.miss as u32), ("severity".into(), m.sev as u32), ("strain".into(), m.strain as u32), ("witnesses".into(), m.witnesses as u32)] };
        let (name, text, at) = (b.name.clone(), b.text.clone(), b.scar.unwrap_or(m.at));
        if !self.install(w, b, ops) { return None; }
        if rift && self.rifts.len() < tune::RIFTS { self.rifts.push(Rift { at: m.at, owner: m.caster, owner_name: m.who.to_string(), left: row.b.max(1), period: row.a.max(200), next: tick + row.a.max(200) as u64 }); }
        ops.push(Op::Ripple { at, color: glyphs::color(m.g.subject) });
        self.stats.lasting += 1;
        Some((name, text))
    }

    /// Open rifts cast something their maker knows, weakly, until they seal.
    pub(super) fn tick_rifts(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick(); let mut i = 0;
        while i < self.rifts.len() {
            if tick < self.rifts[i].next { i += 1; continue; }
            let r = self.rifts[i].clone();
            let spell = self.casters.get(&r.owner.0).and_then(|c| { let n = c.book.len() as u32; if n == 0 { None } else { c.book.get(Rng::new(w.seed(), tick, r.owner.0 as u64, 0x4D04).below(n) as usize).cloned() } });
            if let Some(mut spell) = spell && self.room_in(r.at) {
                spell.power = 25; let g = Glyphs::of(&spell);
                let b = Bend { key: self.next_key(), law: None, slot: 0, owner: r.owner, owner_name: r.owner_name.clone(), owner_rank: 0, hash: g.hash(), center: r.at, radius: 4, power: 25, born: tick, proposed: tick, expires: tick + r.period as u64, origin: BendOrigin::Rift,
                    host: Host::Any, every: 40, scar: None, locked: false, suspended: None, name: text::clean(&format!("Rift: {}", spell.name), limits::NAME_LEN), text: format!("The rift {} tore is casting. Within 4 m of it: {}. It fades in {}.", super::them(&r.owner_name), glyphs::effect_words(&g, 25), super::span(r.period as u64)),
                    cause: Cause { kind: CauseKind::Magic, actor: r.owner_name.clone(), actor_id: r.owner, at: r.at, line: format!("The rift {} tore cast {} by itself.", super::them(&r.owner_name), spell.name), from: vec![], counts: vec![("casts left".into(), (r.left as u32).saturating_sub(1))], thing: Some(Thing::spell(spell.key)) }, spell };
                let line = format!("The rift {} tore mutters {}: {}.", super::them(&r.owner_name), b.spell.name, glyphs::effect_words(&g, 25));
                if self.install(w, b, ops) { ops.push(Op::Fx { at: r.at, fx: glyphs::fx(g.subject), color: glyphs::color(g.subject), sound: sym!("miscast") }); self.note(w, line); }
            }
            let r = &mut self.rifts[i]; r.left = r.left.saturating_sub(1); r.next = tick + r.period as u64;
            if r.left == 0 { let at = r.at; let line = format!("The rift {} tore seals itself.", super::them(&r.owner_name)); self.rifts.remove(i); ops.push(Op::Ripple { at, color: 0x6FC7B5 }); self.note(w, line); } else { i += 1; }
        }
    }
    fn room_in(&self, at: BlockPos) -> bool { let c = super::cell_of(at); self.bends.iter().filter(|b| b.radius != 0 && super::cell_of(b.center) == c).count() < tune::BENDS_PER_REGION && self.bends.len() < tune::BENDS_WORLD + tune::MAGIC_LAWS }
}

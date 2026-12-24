//! Every fusion reaction, proven: finds two things that set it off (or a chain of fusions), then puts the result
//! through the gate. scripts/cargo-lock.sh run --release -p ws-sim --example proving_fusions -- [v] [only=id]
use std::{collections::BTreeMap, sync::Arc};
use ws_create::{make, promise::{Src, Verdict}};
use ws_sim::proving::Ground;
use ws_types::*;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let v = args.iter().any(|a| a == "v"); let only = args.iter().find_map(|a| a.strip_prefix("only="));
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]);
    let table = &make::reactions().0;
    let mut things: Vec<Thing> = reg.blocks.iter().skip(1).filter(|d| d.key.is_some()).map(|d| Thing::block(d.key)).chain(reg.items.iter().map(|d| Thing::item(d.key))).chain(reg.species.iter().map(|d| Thing::creature(d.key))).collect();
    let mut found: BTreeMap<String, Creation> = BTreeMap::new();
    let note = |c: &Creation, found: &mut BTreeMap<String, Creation>| for r in table { if tags(c).contains(&r.mark()) { let k = format!("{}|{}", r.id, c.thing().kind.label()); if !found.contains_key(&k) { found.insert(k, c.clone()); } } };
    for r in table.iter().filter(|r| r.secret) { let (a, b) = r.pair.unwrap(); let of = |k: Sym| things.iter().copied().find(|t| t.key == k); if let (Some(a), Some(b)) = (of(a), of(b)) && let Ok(m) = ws_create::fuse(a, b, None, &reg) { note(&m.creation, &mut found); } }
    // pairs in a fixed shuffled order until everything has fired, then results of those among themselves (chains)
    let mut rng = Rng::from_seed(7); rng.shuffle(&mut things); let n = things.len();
    for round in 0..4 {
        for c in found.values() { if !reg.exists(c.thing()) { reg.insert(c.clone(), true); } } reg.rebuild(&[]);
        let firsts: Vec<Thing> = if round == 0 { things.clone() } else { found.values().map(|c| c.thing()).collect() };
        let spells: Vec<Thing> = reg.spells.iter().take(4).map(|d| Thing::spell(d.key)).collect();
        let next = std::sync::atomic::AtomicUsize::new(0); let all = std::sync::Mutex::new(std::mem::take(&mut found));
        std::thread::scope(|s| for _ in 0..4 { s.spawn(|| { let mut mine: BTreeMap<String, Creation> = BTreeMap::new(); loop { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(a) = firsts.get(i) else { break };
            for b in things.iter().skip(if round == 0 { i } else { 0 }).chain(&spells) { if let Ok(m) = ws_create::fuse(*a, *b, None, &reg) { note(&m.creation, &mut mine); } } }
            let mut f = all.lock().unwrap(); for (k, v) in mine { let e = f.entry(k).or_insert_with(|| v.clone()); if v.name() < e.name() && !v.name().contains(' ') && !table.iter().any(|r| r.secret && k_id(&v, e, &r.mark())) { *e = v; } } }); });
        found = all.into_inner().unwrap(); println!("round {round}: {} of {} ({n} things)", table.iter().filter(|r| found.keys().any(|k| k.split('|').next() == Some(&r.id))).count(), table.len());
    }
    let mut base = ws_content::content().registry.clone(); base.rebuild(&[]); let mut g = Ground::new(Arc::new(base), vec![]);
    let (mut asked, mut k0, mut k1, mut good, mut refused) = (0, 0, 0, 0, 0); let mut ms = vec![];
    for r in table { if only.is_some_and(|o| o != r.id) { continue; } let Some(c) = found.iter().filter(|(k, _)| k.split('|').next() == Some(&r.id)).min_by_key(|(_, c)| (r.secret && c.name() != r.name, matches!(c, Creation::Species(_)), make::rules(c).len())).map(|x| x.1) else { println!("NEVER FIRES {}", r.id); continue };
        let o = g.gate_drafts(1, "", &[vec![c.clone()]], &[], None).unwrap(); ms.push(o.ms); let mut bad = vec![];
        for x in o.main.rows.iter().filter(|x| !matches!(x.verdict, Verdict::Untested)) { if x.promise.src == Src::Draft { asked += 1; k0 += x.first.kept() as u32; k1 += x.verdict.kept() as u32; } if let Verdict::Broken(w) = &x.verdict { bad.push(format!("{}: {w}", x.promise.text)); } }
        if o.main.refused.is_some() { refused += 1; println!("REFUSED {} {:?}", r.id, o.main.refused); }
        if bad.is_empty() { good += 1; } else { println!("{:<14} {} [{}]: {}", r.id, c.name(), c.thing().kind.label(), bad.join("; ")); }
        if v { println!("{:<14} {:<22} {} | {}", r.id, c.name(), r.note, o.main.repairs.join(", ")); }
    }
    ms.sort_by(f32::total_cmp); println!("{} results over {} reactions; {good} came through with everything kept, {refused} refused; promises {k0} -> {k1} of {asked}; median {:.0} ms", found.len(), table.len(), ms.get(ms.len() / 2).copied().unwrap_or(0.0));
}
/// Both carry a secret's mark: keep the first, which is the secret pair itself.
fn k_id(v: &Creation, e: &Creation, m: &Sym) -> bool { tags(v).contains(m) && tags(e).contains(m) }
fn tags(c: &Creation) -> &[Sym] { match c { Creation::Block(d) => &d.tags, Creation::Item(d) => &d.tags, Creation::Species(d) => &d.tags, Creation::Spell(d) => &d.tags, Creation::Building(d) => &d.tags } }

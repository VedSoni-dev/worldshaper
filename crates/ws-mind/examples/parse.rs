//! Show how the no-key parser reads sentences. Usage: `... --example parse -- "the moon is a god" "follow me"` (listener is Tam).
use ws_mind::{lex, mock::MockWorld};
use ws_types::*;
fn main() {
    let (mut w, mut m) = MockWorld::wrenfold();
    w.run(&mut m, 1);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdin_lines: Vec<String> = if args.is_empty() { std::io::stdin().lines().map_while(Result::ok).collect() } else { vec![] };
    let listener = Sym::new("tam");
    let v = m.person("tam").unwrap() as usize;
    let ties = m.people[v].rel.iter().filter(|r| r.tie.is_some() && (r.other as usize) < m.people.len()).map(|r| (r.tie, m.people[r.other as usize].key)).collect();
    let ctx = lex::Ctx { listener, last_ref: ws_mind::model::Term::NONE, ties };
    for line in args.iter().chain(stdin_lines.iter()) {
        let t = std::time::Instant::now();
        let p = lex::parse(m.lexicon(), line, &ctx);
        let us = t.elapsed().as_nanos() as f32 / 1000.0;
        let show = match p.intent { lex::Intent::Claim(c) => format!("Claim {} {}{:?} obj={} what={}{}", c.subj.key, if c.neg { "NOT " } else { "" }, c.pred, show_term(c.obj), show_term(c.what), if c.all { " ALL" } else { "" }).replace("Claim  ", &format!("Claim <{:?}> ", c.subj.kind)), other => format!("{other:?}") };
        println!("{line:<44} => {show}{}  [{us:.0} us]", p.word.map(|w| format!("  word={w}")).unwrap_or_default());
        if std::env::var("PARSE_DEBUG").is_ok() { for t in lex::debug_tokens(m.lexicon(), line, &ctx) { println!("      {t}"); } }
    }
}
fn show_term(t: ws_mind::model::Term) -> String { use ws_mind::model::TermKind::*; match t.kind { None => "-".into(), Player => "PLAYER".into(), Village => "VILLAGE".into(), _ => t.key.to_string() } }

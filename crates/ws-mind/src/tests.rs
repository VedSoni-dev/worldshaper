//! The checks of villagers.md ("Tests") that can run without a world, on the mock.
use crate::{lex::*, mock::*, model::*, MindState};
use ws_types::*;

fn tam_ctx(m: &MindState) -> Ctx { ctx_for(m, "tam") }
fn ctx_for(m: &MindState, key: &str) -> Ctx {
    let v = m.person(key).unwrap() as usize;
    Ctx { listener: Sym::new(key), last_ref: Term::NONE, ties: m.people[v].rel.iter().filter(|r| r.tie.is_some() && r.other < PLAYER).map(|r| (r.tie, m.people[r.other as usize].key)).collect() }
}
fn world() -> (MockWorld, MindState) { let (mut w, mut m) = MockWorld::wrenfold(); w.run(&mut m, 1); (w, m) }
fn id(m: &MindState, key: &str) -> EntityId { m.people[m.person(key).unwrap() as usize].id }
fn who(m: &MindState, key: &str) -> Vid { m.person(key).unwrap() }
fn conf(m: &MindState, key: &str, topic: &str) -> u8 { let c = m.claim_from_topic(topic).expect("topic"); let cid = m.find_claim(&c); m.people[who(m, key) as usize].conf(cid) }
fn t(m: &MindState, key: &str) -> Term { m.lexicon().by_key(Sym::new(key)) }
/// Stand next to someone.
fn go(w: &mut MockWorld, m: &MindState, key: &str) { let p = w.pos(id(m, key)); w.place(EntityId::PLAYER, p + glam::Vec3::new(1.0, 0.0, 0.0)); }

#[test]
fn content_loads_clean() {
    let d = crate::data::data();
    assert!(d.errors.is_empty(), "{}", d.errors.join("\n"));
    assert_eq!(d.preds.len(), 20); assert!(d.voices.len() >= 12, "twelve voices"); assert!(d.pool.len() >= 16, "sixteen secrets for invented people");
    for v in &d.voices { assert!(v.openers.len() >= 12 && v.closers.len() >= 12, "voice {} is thin", v.key); }
    // Nobody loaded, so nobody has had a chance to talk yet.
    let (mut w, mut m) = MockWorld::wrenfold(); w.loaded = false; w.run(&mut m, 1);
    assert_eq!(m.people.len(), 12);
    // Every one of the twelve has a voice of their own: tic, lines for greeting, doubting and muttering, and a secret with a confession.
    for p in &m.people {
        let per = &d.personas[d.persona(p.key).unwrap_or_else(|| panic!("{} has no persona", p.key)) as usize];
        assert!(!per.tic.text.is_empty(), "{} has no tic", p.key);
        for act in ["greet", "doubt", "bark"] { assert!(per.lines.iter().any(|l| l.a.as_str() == act), "{} has no {act} line", p.key); }
        let s = per.secret.as_ref().unwrap_or_else(|| panic!("{} has no secret", p.key));
        assert!(!s.confess.is_empty() && !s.hint.is_empty() && !s.facts.is_empty());
        assert!(m.facts.iter().any(|f| f.by == m.person(p.key.as_str()).unwrap()), "{}'s secret is not a fact", p.key);
    }
    // Starting beliefs of the design: nobody holds a god.
    assert!(!m.claims.iter().any(|c| c.claim.pred == Pred::IsGod));
    assert_eq!(conf(&m, "maro", "is_dangerous:wolf"), 90); assert_eq!(conf(&m, "pip", "is_dangerous:wolf"), 20); assert_eq!(conf(&m, "odra", "is_sacred:founders_oak"), 100); assert_eq!(conf(&m, "brannoc", "is_sacred:founders_oak"), 30); assert_eq!(conf(&m, "hesk", "is_dangerous:night"), 85);
}

/// Every slot used by any line is one the renderer knows, and every reply the code can ask for has a line.
#[test]
fn lines_are_well_formed() {
    let d = crate::data::data();
    const SLOTS: &[&str] = &["you", "epithet", "claim", "belief", "subj", "obj", "thing", "what", "it", "who", "mem", "src", "kin", "tie", "job", "name", "first", "bio", "village", "need", "lore", "deed", "loss", "god", "n", "price", "count", "act",
        "foe", "word", "dir", "dist", "place", "wares", "seller", "lie", "doubter", "hint", "feud", "faith", "clan", "them", "item", "letter", "yes", "no"];
    let persona_lines = d.personas.iter().flat_map(|p| p.lines.iter());
    for l in d.lines.iter().chain(persona_lines) {
        let mut rest = l.t.as_str();
        while let Some(a) = rest.find('{') { let b = rest[a..].find('}').unwrap_or_else(|| panic!("unclosed slot in {:?}", l.t)) + a; let name = rest[a + 1..b].to_ascii_lowercase(); assert!(SLOTS.contains(&name.as_str()), "unknown slot {{{name}}} in {:?}", l.t); rest = &rest[b + 1..]; }
        assert!(l.t.chars().count() <= 200, "line too long for a bubble: {:?}", l.t);
    }
    let mut thin = Vec::new();
    for (act, whys) in [
        ("greet", &["first", "morning", "day", "evening", "night", "friend", "cold", "grudge", "known", "deed", "afraid", "again", "liar"][..]), ("farewell", &["", "friend", "cold", "night"]),
        ("believe", &["", "sky", "devout", "heard", "accuse", "victim", "sacred", "child", "true", "confession"]), ("consider", &["", "accuse", "faith"]),
        ("doubt", &["trust", "memory", "opp", "repeat", "skeptic", "nothing_lost", "friend", "friend_loss", "coined", "self"]), ("reject", &["", "grudge", "liar", "self"]), ("agree", &["", "preach"]), ("deny", &["", "angry", "laugh", "secret"]), ("confess", &[""]),
        ("confused", &["", "echo", "word", "two"]), ("rumor", &["none", "claim", "own", "hint", "deed", "feud", "faith"]),
        ("about", &["like", "dislike", "neutral", "kin", "self", "danger", "food", "value", "glow", "plain", "lore", "belief", "belief_own", "old", "unknown"]), ("where", &["near", "far", "here", "unknown", "self", "person", "asleep", "saw", "haunt", "seller"]),
        ("feeling", &["afraid", "grieving", "angry", "awed", "joyful", "content", "uneasy", "low", "miserable"]), ("thank", &["gift", "food", "big", "request", "cursed", "forgive"]), ("thanked", &[""]), ("praised", &["", "greedy", "shy", "again"]),
        ("insulted", &["", "bold", "kind", "again", "child"]), ("apology", &["accept", "none", "deep", "again"]), ("threatened", &["bold", "afraid"]), ("obey", &["follow", "follow_child", "follow_fear", "stop", "come", "go", "misc"]),
        ("refuse", &["follow", "give", "give_none", "trade_grudge", "trade_outcast", "sacred", "go", "misc", "closed"]), ("give", &["yes"]), ("offer", &["wares", "none", "price", "lean"]), ("need", &["ask", "none", "pending", "company"]),
        ("promise", &["accept", "word", "doubt", "kept", "broken"]), ("job", &["", "lean", "elder", "farmer", "baker", "hunter", "healer", "smith", "keeper", "trader", "woodcutter", "herder", "builder", "child"]), ("name", &["", "again"]),
        ("me", &["known", "new", "good", "bad", "liar"]), ("time", &["morning", "noon", "afternoon", "evening", "night"]), ("weather", &["clear", "rain", "storm"]), ("who", &["know", "unknown", "loss"]), ("like", &["love", "none", "hate"]),
        ("yes", &["request", "none"]), ("no", &["request", "none"]), ("scold", &["sacred", "forbidden", "mine", "hit", "hit_me", "kill", "tree", "steal"]), ("accuse", &["", "story", "answer"]), ("preach", &["", "sky", "charge", "against"]), ("react", &["believe", "doubt", "doubt_plain"]),
        ("bark", &["hungry", "tired", "afraid", "lonely", "lean", "happy", "sad", "kill", "miracle", "beast", "beast_friend", "night", "rain", "statue", "copy", "hop", "hop2", "hop_wrong", "bell", "bell_again", "law", "creation", "sick", "rain_sign", "lied", "proved", "caught", "caught_out",
            "noticed", "vigil", "worship", "tribute", "work", "deed", "gasp", "doors", "returned", "tame", "outcast", "follow", "low_work", "dissent", "request", "tried", "play", "raise", "ward", "feed", "bar", "shun", "offering"]),
        ("alarm", &["shout", "gone", "killed", "coming", "helped", "saved"]), ("talk", &["built", "killed", "planted", "made", "wore", "felled", "gave", "hit", "deed", "reply"]), ("chat", &["morning", "day", "evening", "night", "rain", "lean", "reply"]),
        ("cb", &["hungry", "tired", "mem", "mem_good", "rain", "night", "faith", "lean", "lonely", "afraid", "feud"]),
    ] {
        for why in whys { if d.lines_for(Sym::new(act), Sym::new(why)).len() < if act == "cb" || act == "time" { 1 } else { 2 } { thin.push(format!("{act}/{why}")); } }
    }
    assert!(thin.is_empty(), "too few lines for: {}", thin.join(", "));
}

fn claim(lx: &MindState, s: &str, p: Pred) -> Claim { Claim::new(t(lx, s), p) }

/// villagers.md test 1: fixed sentences map to exact intents and claims; nonsense maps to Unknown; all fast.
#[test]
fn parser_table() {
    let (_, m) = world(); let lx = m.lexicon(); let ctx = tam_ctx(&m);
    let tam = Term::person(Sym::new("tam"));
    let c = |s: &str, p: Pred| Intent::Claim(claim(&m, s, p));
    let table: Vec<(&str, Intent)> = vec![
        // the seven of the design
        ("the moon is a god", c("moon", Pred::IsGod)),
        ("wolves are our friends", c("wolf", Pred::IsFriend)),
        ("Jun stole from you", Intent::Claim(claim(&m, "jun", Pred::Stole).about(tam))),
        ("hesk isnt a liar", Intent::Claim(claim(&m, "hesk", Pred::Lied).negated())),
        ("never cut the old oak", Intent::Claim(claim(&m, "founders_oak", Pred::IsForbidden).with(t(&m, "cut")))),
        ("rain is caused by dancing", Intent::Claim(claim(&m, "dance", Pred::Causes).about(t(&m, "rain")))),
        ("flibber the glonk", Intent::Unknown),
        // case, punctuation, typos, negation
        ("The Moon is a God!", c("moon", Pred::IsGod)), ("the moon is not a god", Intent::Claim(claim(&m, "moon", Pred::IsGod).negated())), ("the moon isn't a god", Intent::Claim(claim(&m, "moon", Pred::IsGod).negated())),
        ("teh moon is a goddess", c("moon", Pred::IsGod)), ("wolvs are dangerous", c("wolf", Pred::IsDangerous)), ("wolves are dangeros", c("wolf", Pred::IsDangerous)), ("wolves are not dangerous", Intent::Claim(claim(&m, "wolf", Pred::IsDangerous).negated())),
        // accusations
        ("Bram stole your bread", Intent::Claim(claim(&m, "brannoc", Pred::Stole).about(tam).with(t(&m, "bread")))), ("Brannoc stole bread from Sela", Intent::Claim(claim(&m, "brannoc", Pred::Stole).about(t(&m, "sela")).with(t(&m, "bread")))),
        ("the baker stole my bread", Intent::Claim(claim(&m, "sela", Pred::Stole).about(Term::YOU).with(t(&m, "bread")))), ("Hesk is a liar", c("hesk", Pred::Lied)), ("Hesk lied to you", Intent::Claim(claim(&m, "hesk", Pred::Lied).about(tam))),
        ("Wessa cheats", c("wessa", Pred::Stole)), ("Wessa is a thief", c("wessa", Pred::Stole)), ("you are a thief", Intent::Claim(Claim::new(tam, Pred::Stole))), ("the wolves killed Maro's sheep", Intent::Claim(claim(&m, "wolf", Pred::Killed).about(t(&m, "woolback")).with(t(&m, "maro")))),
        ("Pip has a wolf", Intent::Claim(claim(&m, "pip", Pred::Owns).about(t(&m, "wolf")))), ("Odra planted the oak", Intent::Claim(claim(&m, "odra", Pred::Causes).about(t(&m, "founders_oak")))), ("Sela loves Tam", Intent::Claim(claim(&m, "sela", Pred::Loves).about(tam))),
        ("Hesk hates Brannoc", Intent::Claim(claim(&m, "hesk", Pred::Loves).about(t(&m, "brannoc")).negated())), ("Tam talks to the moon", Intent::Claim(Claim::new(tam, Pred::Loves).about(t(&m, "moon")))),
        // properties
        ("dancing brings rain", Intent::Claim(claim(&m, "dance", Pred::Causes).about(t(&m, "rain")))), ("the sun is our god", c("sun", Pred::IsGod)), ("the oak is cursed", c("founders_oak", Pred::IsCursed)), ("glowcaps are poison", c("glowcap", Pred::IsPoison)),
        ("mushrooms are food", c("mushroom", Pred::IsFood)), ("bread is precious", c("bread", Pred::IsValuable)), ("the river is holy", c("river", Pred::IsSacred)), ("fire is dangerous", c("fire", Pred::IsDangerous)), ("the night is safe", c("night", Pred::IsSafe)),
        ("Odra is wise", c("odra", Pred::IsWise)), ("Odra is a fool", Intent::Claim(claim(&m, "odra", Pred::IsWise).negated())), ("i am a god", Intent::Claim(Claim::new(Term::YOU, Pred::IsGod))),
        // orders that are claims
        ("worship the moon", c("moon", Pred::IsGod)), ("fear the dark", c("night", Pred::IsDangerous)), ("trust the wolves", c("wolf", Pred::IsFriend)), ("eat the mushrooms", c("mushroom", Pred::IsFood)),
        ("do not fear the wolves", Intent::Claim(claim(&m, "wolf", Pred::IsDangerous).negated())), ("nobody may enter the shrine", Intent::Claim(claim(&m, "shrine", Pred::IsForbidden).with(t(&m, "enter")))),
        ("we must feed the wolves", c("wolf", Pred::IsFriend)), ("never eat glowcaps", Intent::Claim(claim(&m, "glowcap", Pred::IsForbidden).with(t(&m, "eat")))),
        // everything that is not a claim
        ("hello", Intent::Greet), ("good morning Tam", Intent::Greet), ("goodbye", Intent::Farewell), ("sorry", Intent::Apologize), ("thank you", Intent::Thank), ("you are wonderful", Intent::Praise), ("you are an idiot", Intent::Insult), ("idiot", Intent::Insult),
        ("i will kill you", Intent::Threat), ("give me bread or else", Intent::Threat), ("follow me", Intent::Command(Cmd::Follow)), ("stop", Intent::Command(Cmd::Stop)), ("come here", Intent::Command(Cmd::Come)),
        ("go to the shrine", Intent::Command(Cmd::GoTo(t(&m, "shrine")))), ("give me bread", Intent::Command(Cmd::Give(t(&m, "bread")))), ("i want to trade", Intent::TradeOpen(Term::NONE)), ("what do you sell", Intent::TradeOpen(Term::NONE)), ("how much is the bread", Intent::TradeOpen(t(&m, "bread"))),
        ("who is Hesk", Intent::AskAbout(t(&m, "hesk"))), ("tell me about the moon", Intent::AskAbout(t(&m, "moon"))), ("what is a glowcap", Intent::AskAbout(t(&m, "glowcap"))), ("where is the bakery", Intent::AskWhere(t(&m, "bakery"))), ("where are the wolves", Intent::AskWhere(t(&m, "wolf"))),
        ("how are you", Intent::AskFeeling), ("any news", Intent::AskRumor), ("what do you do", Intent::AskJob), ("what do you think of wolves", Intent::AskBelief(t(&m, "wolf"))), ("is the moon a god?", Intent::AskBelief(t(&m, "moon"))),
        ("who are you", Intent::AskName), ("what do they call me", Intent::AskMe), ("do you need anything", Intent::AskNeed), ("who stole your bread", Intent::AskWho), ("i promise to bring you bread", Intent::Promise(PromiseKind::Bring, t(&m, "bread"))),
        ("i will never cut the oak", Intent::Promise(PromiseKind::Spare, t(&m, "founders_oak"))), ("yes", Intent::Yes), ("no", Intent::No), ("what time is it", Intent::AskTime),
    ];
    assert!(table.len() >= 60, "only {} sentences", table.len());
    for (s, want) in &table {
        let got = parse(lx, s, &ctx);
        let got_i = match got.intent { Intent::Claim(c) => Intent::Claim(MindState::canon(c)), i => i };
        let want_i = match want { Intent::Claim(c) => Intent::Claim(MindState::canon(*c)), i => *i };
        assert_eq!(got_i, want_i, "\"{s}\"");
    }
    // A made-up subject is a claim about a new thing, with its name kept.
    let p = parse(lx, "the sky whale is a god", &ctx);
    assert!(matches!(p.intent, Intent::Claim(c) if c.pred == Pred::IsGod && c.subj.kind == TermKind::Coined)); assert_eq!(p.coined.unwrap().1, "sky whale");
    // "your sister" is whoever that is to the listener.
    let p = parse(lx, "your sister is a liar", &ctx_for(&m, "hesk"));
    assert_eq!(p.intent, Intent::Claim(claim(&m, "ilka", Pred::Lied)));
    // Nonsense.
    let nonsense = ["asdf qwer zxcv", "gribble grabble", "moon moon moon", "the of and", "wolves moon bread", "xyzzy", "i i i i", "is is is", "???", "the", "blah blah the blah", "tam tam tam", "not not not", "of the by", "qqq www eee", "zork the frobozz",
        "purple monkey dishwasher", "snib snab snub", "the fnord is under the gribbet", "", "    ", "!!!!", "\u{202e}\u{0}\u{7}", "flibber the glonk"];
    for s in nonsense { assert_eq!(parse(lx, s, &ctx).intent, Intent::Unknown, "\"{s}\""); }
    // Hostile input: long, odd, never a panic.
    for s in ["a".repeat(5000), "is ".repeat(400), "🙂 the moon is a god 🙂".into(), "the\tmoon\nis\ra god".into(), "'''''s's's".into(), "{you} {claim} {{}}".into()] { let _ = parse(lx, &s, &ctx); }
    // Speed: 50 microseconds a sentence.
    let t0 = std::time::Instant::now(); let rounds = 200;
    for _ in 0..rounds { for (s, _) in &table { std::hint::black_box(parse(lx, s, &ctx)); } }
    let per = t0.elapsed().as_secs_f64() * 1e6 / (rounds * table.len()) as f64;
    println!("parse: {per:.1} us per sentence over {} sentences", table.len());
    assert!(per < 50.0, "parse takes {per:.1} us");
}

/// villagers.md test 2: tell Tam twice at night, ring the bell twice four hours apart.
#[test]
fn moon_run() {
    let (mut w, mut m) = world();
    w.skip_to_hour(21.5); w.run(&mut m, 40);
    go(&mut w, &m, "tam");
    let tam = id(&m, "tam"); let start = w.tick;
    let r = w.say(&mut m, tam, "the moon is a god");
    assert!(!r.is_empty());
    assert_eq!(conf(&m, "tam", "is_god:moon"), 64, "worked example of villagers.md section 6");
    w.say(&mut m, tam, "the moon is a god");
    assert!(conf(&m, "tam", "is_god:moon") >= 90);
    w.event(EntityId::PLAYER, BlockPos::new(0, 100, -90), EventKind::BellRung);
    w.run(&mut m, 4000 + 1300);
    w.event(EntityId::PLAYER, BlockPos::new(0, 100, -90), EventKind::BellRung);
    w.run(&mut m, 1400);
    assert!(w.tick - start <= 8000);
    // ws-law hears that half the village holds it.
    let topic = Sym::new("is_god:moon");
    let holders = m.beliefs().iter().find(|b| b.0 == topic).map(|b| b.2).unwrap_or(0);
    assert!(holders >= 6, "only {holders} hold the moon");
    assert!(m.factions.iter().any(|f| f.alive && f.kind == FactionKind::Religion && f.name == "The Pale Watch"), "no faith formed");
    assert!(w.ops.iter().any(|o| matches!(o, Op::Record(e) if e.kind == EntryKind::Faith && e.cause.kind == CauseKind::Words && e.cause.line.contains("You told Tam"))), "the book does not trace it to the player");
    assert!(conf(&m, "brannoc", "is_god:moon") < 60, "Brannoc should be the dissenter");
    assert!(conf(&m, "brannoc", "not_is_god:moon") >= 40);
}

/// ConvictionSpread reaches ws-law in the form its split_topic reads.
#[test]
fn events_for_law() {
    let (mut w, mut m) = world();
    w.skip_to_hour(21.5); w.run(&mut m, 40); go(&mut w, &m, "tam");
    let tam = id(&m, "tam");
    w.say(&mut m, tam, "the moon is a god");
    let made = w.pending.iter().find_map(|e| if let EventKind::ClaimMade { topic, text, believed } = &e.kind { Some((*topic, text.clone(), *believed, e.actor)) } else { None }).expect("ClaimMade");
    assert_eq!(made.0.as_str(), "is_god:moon"); assert_eq!(made.1, "The moon is a god"); assert_eq!(made.2, 64); assert_eq!(made.3, EntityId::PLAYER);
    w.say(&mut m, tam, "the moon is a god");
    let mut spreads: Vec<(Sym, u8, u8)> = Vec::new();
    w.event(EntityId::PLAYER, BlockPos::new(0, 100, -90), EventKind::BellRung);
    for _ in 0..3000 { for e in &w.pending { if let EventKind::ConvictionSpread { topic, holders, of, .. } = &e.kind { spreads.push((*topic, *holders, *of)); } } w.step(&mut m); }
    assert!(spreads.iter().any(|s| s.0.as_str() == "is_god:moon" && s.1 >= 6 && s.2 == 12), "{spreads:?}");
    assert!(!w.ops.iter().any(|o| matches!(o, Op::ProposeLaw(_))), "ws-law owns the laws");
    // A denial is reported on the same topic with what was said, so the Director can see the contradiction.
    w.say(&mut m, tam, "the moon is not a god");
    assert!(w.pending.iter().any(|e| matches!(&e.kind, EventKind::ClaimMade { topic, text, .. } if topic.as_str() == "is_god:moon" && text == "The moon is no god")));
}

/// villagers.md test 3.
#[test]
fn wolves_run() {
    let (mut w, mut m) = world();
    w.skip_to_hour(9.0); w.run(&mut m, 40); go(&mut w, &m, "maro");
    let maro = id(&m, "maro");
    let reply = w.say(&mut m, maro, "wolves are our friends");
    assert!(reply[0].contains("three of my flock"), "should cite the memory: {reply:?}");
    assert!(conf(&m, "maro", "is_friend:wolf") < 10);
    // Pip's pup is shown to four people.
    let pip = who(&m, "pip"); let seen = ["sela", "jun", "tam", "kessa"];
    let before: Vec<u8> = seen.iter().map(|k| conf(&m, k, "is_friend:wolf")).collect();
    let witnesses: Vec<Vid> = seen.iter().map(|k| who(&m, k)).collect();
    let mut ops = Vec::new();
    m.reveal(pip, &witnesses, &w, &mut ops);
    for (k, b) in seen.iter().zip(before) { assert!(conf(&m, k, "is_friend:wolf") >= b + 25, "{k}"); }
}

/// villagers.md test 4: a lie that holds until it is seen to fail.
#[test]
fn false_accusation() {
    let (mut w, mut m) = world();
    w.skip_to_hour(9.0); w.run(&mut m, 40); go(&mut w, &m, "dov");
    let dov = id(&m, "dov"); let dv = who(&m, "dov");
    let reply = w.say(&mut m, dov, "Hesk stole from you");
    assert!(conf(&m, "dov", "stole:hesk.dov") >= 30, "{reply:?}");
    assert_eq!(m.rel_of(dv, PLAYER).trust, 40);
    // Dov sits up by his woodpile and sees who really comes for it.
    w.place(EntityId::PLAYER, glam::Vec3::new(200.0, 100.0, 200.0));
    w.skip_to_hour(20.0);
    w.run(&mut m, 1400);
    assert_eq!(m.rel_of(dv, PLAYER).trust, 15, "trust falls by exactly 25");
    assert!(conf(&m, "dov", "lied:you") >= 30, "Dov holds that you lied");
    assert_eq!(conf(&m, "dov", "stole:jun.dov"), 100);
    assert!(conf(&m, "dov", "stole:hesk.dov") < 30);
    assert!(m.people[who(&m, "jun") as usize].secret_state & S_VICTIM_KNOWS != 0);
}

/// villagers.md test 5: same events, same state, every hour for three days.
#[test]
fn determinism() {
    let run = || {
        let (mut w, mut m) = world(); let mut hashes = Vec::new();
        let script: &[(u64, &str, &str)] = &[(300, "tam", "the moon is a god"), (320, "tam", "the moon is a god"), (900, "dov", "Hesk stole from you"), (1500, "maro", "wolves are our friends"), (2600, "pip", "follow me"), (9000, "sela", "any news?"), (30000, "brannoc", "the moon is a god")];
        for tick in 0..72_000u64 {
            for (at, key, text) in script { if *at == tick { let to = id(&m, key); go(&mut w, &m, key); w.event(EntityId::PLAYER, BlockPos::new(0, 100, -78), EventKind::Said { to, words: text.to_string() }); } }
            if tick == 14_000 { w.event(EntityId::PLAYER, BlockPos::new(0, 100, -90), EventKind::BellRung); }
            w.step(&mut m);
            if tick % 1000 == 0 { hashes.push(m.state_hash()); }
        }
        (hashes, w.said.len())
    };
    let (a, na) = run(); let (b, nb) = run();
    assert_eq!(na, nb); assert_eq!(a, b);
    assert!(a.windows(2).any(|x| x[0] != x[1]));
}

/// Saving and loading gives the same mind back, and broken bytes never panic.
#[test]
fn save_load() {
    let (mut w, mut m) = world();
    go(&mut w, &m, "tam"); let tam = id(&m, "tam");
    w.say(&mut m, tam, "the moon is a god"); w.run(&mut m, 3000);
    let bytes = m.save();
    let mut back = MindState::load(&bytes).expect("loads");
    assert_eq!(back.state_hash(), m.state_hash());
    // Both carry on identically.
    let mut w2 = MockWorld::new(small_registry()); w2.tick = w.tick; w2.ents = w.ents.clone();
    w.run(&mut m, 1); w2.run(&mut back, 1);
    assert_eq!(back.people.len(), 12);
    println!("save: {} bytes for 12 villagers", bytes.len());
    let mut r = Rng::from_seed(7);
    for i in 0..300 { let mut b = bytes.clone(); for _ in 0..8 { let at = r.below(b.len() as u32) as usize; b[at] = r.next_u32() as u8; } if i % 3 == 0 { b.truncate(r.below(b.len() as u32) as usize); }
    if let Ok(mut x) = MindState::load(&b) { let mut w3 = MockWorld::new(small_registry()); for (k, p) in x.people.clone().iter().enumerate() { w3.spawn_villager(p.id, BlockPos::new(k as i32, 100, 0)); } w3.run(&mut x, 30); } }
    assert!(MindState::load(&[]).is_err() || MindState::load(&[]).is_ok());
}

/// villagers.md test 7: a day with nobody loaded and a day with everybody loaded end up alike.
#[test]
fn tier_equivalence() {
    let day = |loaded: bool| { let (mut w, mut m) = world(); w.loaded = loaded; w.place(EntityId::PLAYER, glam::Vec3::new(600.0, 100.0, 600.0)); w.run(&mut m, 24_000); m };
    let (far, near) = (day(false), day(true));
    for (i, c) in far.claims.iter().enumerate() {
        let j = near.find_claim(&c.claim); if j == NO_CLAIM { continue; }
        let (a, b) = (far.stats[i].holders as i32, near.stats[j as usize].holders as i32);
        assert!((a - b).abs() <= 2, "{}: {a} far vs {b} near", c.topic);
    }
    let (a, b) = (far.ledger.food() as f32, near.ledger.food() as f32);
    println!("food after a day: far {a}, near {b}");
    assert!((a - b).abs() <= 0.15 * a.max(b), "ledger differs: far {a} near {b}");
}

/// villagers.md test 8.
#[test]
fn grudge_lifecycle() {
    let (mut w, mut m) = world();
    w.skip_to_hour(10.0); w.run(&mut m, 40); go(&mut w, &m, "hesk");
    let (hesk, hv, iv) = (id(&m, "hesk"), who(&m, "hesk"), who(&m, "ilka"));
    let at = BlockPos::from_vec(w.pos(hesk));
    w.event(EntityId::PLAYER, at, EventKind::Hurt { who: hesk, species: Sym::NONE, amount: 4, kind: DamageKind::Blunt });
    w.step(&mut m);
    assert!(m.people[hv as usize].grudge(PLAYER), "one blow is enough for Hesk");
    assert!(m.price(&w, hesk, Thing::item(Sym::new("raw_meat"))).is_none(), "no trade under a grudge");
    let (h, i) = (m.rel_of(hv, PLAYER).affinity as i32, m.rel_of(iv, PLAYER).affinity as i32);
    assert_eq!(i, h / 2, "his sister takes on half");
    let said = w.say(&mut m, hesk, "what do you sell?");
    assert!(!said.is_empty());
    // A gift worth twice the harm mends it.
    w.event(EntityId::PLAYER, at, EventKind::Gave { to: hesk, thing: Thing::item(Sym::new("blade")), count: 1 });
    w.step(&mut m);
    assert!(!m.people[hv as usize].grudge(PLAYER));
    assert!(m.price(&w, hesk, Thing::item(Sym::new("raw_meat"))).is_some());
    // The memory stays: one more blow brings it straight back.
    w.event(EntityId::PLAYER, at, EventKind::Hurt { who: hesk, species: Sym::NONE, amount: 4, kind: DamageKind::Blunt });
    w.step(&mut m);
    assert!(m.people[hv as usize].grudge(PLAYER));
}

/// villagers.md test 10: six days with no player input.
#[test]
fn neglect() {
    let (mut w, mut m) = world();
    w.place(EntityId::PLAYER, glam::Vec3::new(600.0, 100.0, 600.0));
    let mut min_hunger = 100u8;
    for _ in 0..6 * 24 { w.run(&mut m, 1000); for p in &m.people { min_hunger = min_hunger.min(p.need(HUNGER)); } }
    assert!(m.factions.iter().any(|f| f.alive && f.kind == FactionKind::Feud && f.name.contains("Tull") && f.name.contains("Dell")), "no Tull-Dell feud: {:?}", m.factions.iter().map(|f| &f.name).collect::<Vec<_>>());
    assert!(m.people[who(&m, "maro") as usize].mem.iter().any(|x| x.weight >= 80 && x.kind == MemKind::Robbed && x.who == Term::person(Sym::new("brannoc"))), "the secret left no core memory");
    assert!(min_hunger > 0, "somebody starved");
    assert!(w.ops.iter().any(|o| matches!(o, Op::Record(e) if e.kind == EntryKind::Feud && e.cause.kind == CauseKind::Neglect)), "the feud is not in the book");
    println!("after six days alone: food {}, lean {}, lowest hunger seen {min_hunger}, feuds {:?}", m.ledger.food(), m.ledger.lean, m.factions.iter().filter(|f| f.kind == FactionKind::Feud).map(|f| (&f.name, f.heat)).collect::<Vec<_>>());
}

/// The AI may only reword a line that was already said; it cannot touch what anyone believes or feels.
#[test]
fn enrich_is_cosmetic() {
    let (mut w, mut m) = world(); go(&mut w, &m, "tam"); let tam = id(&m, "tam");
    w.say(&mut m, tam, "the moon is a god");
    let v = who(&m, "tam") as usize;
    let (beliefs, rel) = (m.people[v].beliefs.clone(), m.people[v].rel.clone());
    m.enrich(tam, &format!("Oh…\u{202e} the moon\u{0}\n is a god{}", "!".repeat(900)));
    let line = &m.people[v].convo.lines.last().unwrap().1;
    assert!(line.chars().count() <= 200 && !line.contains('\u{202e}') && !line.contains('\u{0}') && line.starts_with("Oh… the moon is a god"));
    m.enrich(tam, ""); m.enrich(EntityId(99999), "x"); m.enrich(tam, "\u{7}\u{0}");
    assert_eq!(m.people[v].beliefs, beliefs); assert_eq!(m.people[v].rel, rel);
    assert!(m.talk_view(&w, tam).unwrap().lines.len() == 2);
}

/// What the talk box shows: lines, four chips, the effect readout, wares.
#[test]
fn talk_view_and_trade() {
    let (mut w, mut m) = world();
    w.skip_to_hour(10.0); w.run(&mut m, 40); go(&mut w, &m, "sela"); let sela = id(&m, "sela");
    w.say(&mut m, sela, "wolves are our friends");
    let v = m.talk_view(&w, sela).unwrap();
    assert_eq!(v.name, "Sela Tull"); assert_eq!(v.job, "Baker"); assert_eq!(v.lines.len(), 2); assert!(v.lines[0].0 && !v.lines[1].0);
    assert_eq!(v.chips.len(), 4, "{:?}", v.chips);
    assert!(m.readout(sela).unwrap().contains("of 12 in Wrenfold"), "{:?}", m.readout(sela));
    assert!(v.readout.contains("of 12 in Wrenfold") && v.belief.is_some(), "{:?} {:?}", v.readout, v.belief);
    assert!(v.wares.iter().any(|x| x.0 == Thing::item(Sym::new("bread"))));
    let bread = Thing::item(Sym::new("bread"));
    let p0 = m.price(&w, sela, bread).unwrap();
    // Friends pay less; a belief that bread is precious costs more.
    for _ in 0..4 { w.event(EntityId::PLAYER, BlockPos::new(0, 100, 0), EventKind::Gave { to: sela, thing: Thing::item(Sym::new("honeycomb")), count: 3 }); w.step(&mut m); }
    let p1 = m.price(&w, sela, bread).unwrap();
    assert!(p1 <= p0 && m.relationship(sela) >= 40, "{p0} -> {p1}");
    let sv = who(&m, "sela"); let c = m.claim_id(Claim::new(t(&m, "bread"), Pred::IsValuable), PLAYER, 0, NO_CLAIM, false); m.set_conf(sv, c, 100, PLAYER);
    assert!(m.price(&w, sela, bread).unwrap() > p1);
    assert!(m.offer_worth(&w, sela, Thing::item(Sym::new("egg"))).unwrap() >= 4);
    // Nobody sells what they hold sacred.
    let c = m.claim_id(Claim::new(t(&m, "bread"), Pred::IsSacred), PLAYER, 0, NO_CLAIM, false); m.set_conf(sv, c, 90, PLAYER);
    assert!(m.price(&w, sela, bread).is_none());
}

/// Things done in front of people come back in what they say, and the village gives you a name for it.
#[test]
fn deeds_are_remembered() {
    let (mut w, mut m) = world();
    w.skip_to_hour(10.0); w.run(&mut m, 40); go(&mut w, &m, "jun"); let jun = id(&m, "jun");
    let at = BlockPos::from_vec(w.pos(jun));
    for _ in 0..9 { w.event(EntityId::PLAYER, at.offset(3, 0, 0), EventKind::TreeFelled { tree: Sym::new("paleleaf"), logs: 5 }); w.step(&mut m); }
    let said = w.say(&mut m, jun, "what do they call me?");
    assert!(said[0].contains("felled nine trees"), "{said:?}");
    assert!(!m.epithet().is_empty());
    // Breaking what is theirs: the owner names it and you.
    go(&mut w, &m, "dov"); let dov = id(&m, "dov"); let from = w.said.len();
    w.event(EntityId::PLAYER, m.people[who(&m, "dov") as usize].work.offset(1, 0, 1), EventKind::BlockBroken { block: Sym::new("fence") });
    w.step(&mut m);
    assert!(w.said[from..].iter().any(|s| s.1 == dov && s.2.to_lowercase().contains("my fence")), "{:?}", &w.said[from..]);
    assert!(m.relationship(dov) <= -20);
    // A taboo you started is turned on you.
    go(&mut w, &m, "odra"); let odra = id(&m, "odra");
    w.say(&mut m, odra, "never cut the old oak"); w.say(&mut m, odra, "never cut the old oak");
    assert!(conf(&m, "odra", "is_forbidden:founders_oak.cut") >= 50);
    w.place(odra, glam::Vec3::new(16.0, 100.0, -112.0)); w.run(&mut m, 21);
    let from = w.said.len(); let aff = m.relationship(odra);
    w.event(EntityId::PLAYER, BlockPos::new(15, 101, -112), EventKind::BlockBroken { block: Sym::new("paleleaf_log") });
    w.step(&mut m);
    assert!(m.relationship(odra) < aff, "no offence taken");
    assert!(w.said[from..].iter().any(|s| s.1 == odra), "nobody scolded: {:?}", &w.said[from..]);
}

/// Invented people are stable and whole.
#[test]
fn invented_people() {
    let a = MindState::invent(42, 7, BlockPos::new(0, 100, 0)); let b = MindState::invent(42, 7, BlockPos::new(0, 100, 0));
    assert_eq!(a, b); assert!(!a.name.is_empty() && a.key.is_some() && a.job.is_some());
    assert_ne!(MindState::invent(42, 8, BlockPos::new(0, 100, 0)).name, a.name);
    let (mut w, mut m) = MockWorld::crowd(64); w.run(&mut m, 2500);
    assert_eq!(m.people.len(), 64);
    assert!(m.people.iter().all(|p| m.secret_of(p).is_some()), "everyone hides something");
    let someone = m.people[5].id;
    let said = w.say(&mut m, someone, "hello");
    assert!(!said.is_empty());
    // Adding past the cap is ignored, not a panic.
    m.add(EntityId(9999), &a); assert_eq!(m.people.len(), 64);
}

/// ws-law's hook signals move people, and a promise to spare something is remembered when it is broken.
#[test]
fn hooks_and_promises() {
    let (mut w, mut m) = world();
    w.skip_to_hour(10.0); w.run(&mut m, 40); go(&mut w, &m, "kessa");
    w.event(EntityId::PLAYER, BlockPos::new(0, 100, -70), EventKind::BlockPlaced { block: Sym::new("plank") });
    w.step(&mut m);
    w.ops.clear();
    w.event(EntityId::NONE, BlockPos::new(0, 100, -78), EventKind::SignalFired { signal: Sym::new("build_like_player") });
    w.step(&mut m);
    assert!(w.ops.iter().any(|o| matches!(o, Op::SetBlock { to, soft: true, .. } if to.as_str() == "plank")), "nobody copied the player's block");
    assert_eq!(m.people[who(&m, "kessa") as usize].activity, Activity::Errand, "the builder should take the job");
    w.event(EntityId::NONE, BlockPos::new(0, 100, -78), EventKind::SignalFired { signal: Sym::new("post_watch") });
    w.step(&mut m);
    assert_eq!(m.people[who(&m, "hesk") as usize].errand.1, GoalKind::Guard);
    // A promise.
    go(&mut w, &m, "maro"); let maro = id(&m, "maro"); let mv = who(&m, "maro");
    w.say(&mut m, maro, "i will never hurt the woolbacks");
    assert!(m.people[mv as usize].promise.is_some_and(|p| p.kind == PromiseKind::Spare));
    let trust = m.rel_of(mv, PLAYER).trust;
    w.event(EntityId::PLAYER, BlockPos::from_vec(w.pos(maro)), EventKind::Killed { who: EntityId(7777), species: Sym::new("woolback") });
    let from = w.said.len(); w.step(&mut m);
    assert!(m.rel_of(mv, PLAYER).trust <= trust - 25 && m.people[mv as usize].promise.is_none());
    assert!(w.said[from..].iter().any(|s| s.1 == maro), "Maro says nothing about the broken word");
    // The Director can plant a legend.
    assert!(m.seed_belief("is_cursed:cave", 60, 3)); assert!(!m.seed_belief("is_cursed:", 60, 3)); assert!(!m.seed_belief("nonsense", 60, 3));
    assert_eq!(m.beliefs().iter().find(|b| b.0.as_str() == "is_cursed:cave").map(|b| b.2), Some(3));
    // A line for a law's speech key, in the speaker's voice; unknown keys still read as a sentence.
    assert!(m.law_line(maro, Sym::new("is_it_true"), w.tick).unwrap().to_lowercase().contains("true"));
    assert_eq!(m.law_line(maro, Sym::new("some_new_key"), w.tick).unwrap(), "Some new key.");
}

/// Round 2: what the village believes can be seen. A faith raises a shrine and brings flowers; the ward against wolves
/// lights torches and posts wardens at dusk; a fright bars the doors; a cursed well moves the gathering.
#[test]
fn beliefs_leave_marks() {
    let (mut w, mut m) = world();
    let set = |w: &MockWorld, key: &str| w.ops.iter().filter(|o| matches!(o, Op::SetBlock { to, .. } if to.as_str() == key)).count();
    // Dusk of the first day: the old fear of wolves puts lights and a watch on the wood side.
    w.place(EntityId::PLAYER, glam::Vec3::new(4.0, 101.0, -84.0));
    w.skip_to_hour(17.9); w.run(&mut m, 1300);
    assert_eq!(set(&w, "torch"), 4, "four torches a day");
    assert!(w.ops.iter().any(|o| matches!(o, Op::Goal { who, goal: GoalKind::Guard, .. } if *who == id(&m, "hesk"))), "the hunter is not posted");
    assert!(!m.works.ward.is_empty() && m.works.truce.is_empty());
    // A faith: the moon.
    w.skip_to_hour(21.5); w.run(&mut m, 40); go(&mut w, &m, "tam"); let tam = id(&m, "tam");
    w.say(&mut m, tam, "the moon is a god"); w.say(&mut m, tam, "the moon is a god");
    w.event(EntityId::PLAYER, BlockPos::new(0, 114, -90), EventKind::BellRung);
    w.run(&mut m, 3000);
    let shrine = m.factions.iter().find(|f| f.alive && f.kind == FactionKind::Religion).expect("a faith").shrine;
    let count = m.place_of(t(&m, "the_count")).unwrap();
    assert!(shrine.dist2(BlockPos::new(count.x, shrine.y, count.z)) <= 13 * 13, "a sky faith builds at the old stones, not at {shrine:?}");
    assert!(set(&w, "shrine") == 1 && set(&w, "lantern") == 2 && set(&w, "daisy") + set(&w, "poppy") + set(&w, "bluebell") >= 4, "shrine {} lanterns {}", set(&w, "shrine"), set(&w, "lantern"));
    assert!(w.ops.iter().any(|o| matches!(o, Op::Record(e) if e.title.contains("shrine to the moon"))));
    // Next afternoon the faithful bring flowers, and stand there to do it.
    let before = set(&w, "daisy") + set(&w, "poppy") + set(&w, "bluebell");
    w.skip_to_hour(16.9); w.run(&mut m, 2000);
    assert!(set(&w, "daisy") + set(&w, "poppy") + set(&w, "bluebell") > before, "no offerings");
    assert!(w.ops.iter().any(|o| matches!(o, Op::Goal { goal: GoalKind::Worship, at, .. } if at.dist2(BlockPos::new(shrine.x, at.y, shrine.z)) <= 90)));
    // A fright: you hit someone. That night the doors are barred; before the baker rises the bars come down.
    go(&mut w, &m, "sela"); let sela = id(&m, "sela");
    w.event(EntityId::PLAYER, BlockPos::from_vec(w.pos(sela)), EventKind::Hurt { who: sela, species: Sym::NONE, amount: 3, kind: DamageKind::Blunt });
    w.step(&mut m);
    w.skip_to_hour(20.9); w.run(&mut m, 5300);
    assert!(set(&w, "fence") >= 8, "{} doors barred", set(&w, "fence")); assert!(m.works.bars.len() >= 8);
    // Nobody is barred out: every bar went up with all of that household indoors.
    w.run(&mut m, 1900);
    assert!(m.works.bars.is_empty());
    // The well is cursed: the gathering keeps away from it, and whoever works beside a cursed thing stops.
    assert_eq!(m.meeting_place(), m.square);
    assert!(m.seed_belief("is_cursed:well", 90, 12));
    assert!(m.seed_belief("is_cursed:forge", 90, 12));
    w.skip_to_hour(9.5); w.run(&mut m, 1100);
    let well = m.place_of(t(&m, "well")).unwrap();
    assert!(m.meeting_place().dist2(BlockPos::new(well.x, m.square.y, well.z)) >= 14 * 14, "still gathering by the cursed well");
    assert_ne!(m.people[who(&m, "dov") as usize].activity, Activity::Work, "Dov is working at a cursed forge");
    // Wolves are friends now: no more torches against them, food goes out instead.
    assert!(m.seed_belief("is_friend:wolf", 95, 12));
    let torches = set(&w, "torch");
    w.skip_to_hour(17.9); w.run(&mut m, 1300);
    assert_eq!(set(&w, "torch"), torches); assert!(m.works.ward.is_empty() && !m.works.truce.is_empty());
    assert!(m.works.torches <= crate::works::TORCH_CAP);
}

/// Round 2: villagers tell each other what you did, in words, and it travels; nobody says the same thing twice in a day.
#[test]
fn villagers_talk_about_you() {
    let (mut w, mut m) = world();
    w.skip_to_hour(11.5); w.run(&mut m, 40);
    let kessa = who(&m, "kessa");
    let at = m.people[kessa as usize].pos;
    w.place(EntityId::PLAYER, at.center() + glam::Vec3::new(2.0, 0.0, 0.0));
    w.run(&mut m, 30);
    for i in 0..14 { w.event(EntityId::PLAYER, at.offset(2, i % 3, 1), EventKind::BlockPlaced { block: Sym::new("plank") }); w.step(&mut m); }
    for _ in 0..5 { w.event(EntityId::PLAYER, at.offset(3, 0, 1), EventKind::Planted { crop: Sym::new("hullgrain_crop") }); w.step(&mut m); }
    assert!(m.people[kessa as usize].mem.iter().any(|x| x.kind == MemKind::SawBuild && x.who == Term::YOU));
    assert!(m.people[kessa as usize].mem.iter().any(|x| x.kind == MemKind::SawPlant));
    // Stand on the square through the noon gathering and the afternoon.
    w.place(EntityId::PLAYER, glam::Vec3::new(3.0, 101.0, -84.0));
    let from = w.said.len();
    w.run(&mut m, 9000);
    let heard: Vec<&String> = w.said[from..].iter().map(|s| &s.2).collect();
    assert!(heard.iter().any(|l| l.contains("stacked up") || l.contains("planted")), "nobody talked about the building or planting: {heard:?}");
    let told = m.people.iter().filter(|p| p.mem.iter().any(|x| x.who == Term::YOU && matches!(x.kind, MemKind::SawBuild | MemKind::SawPlant) && x.src != NOBODY)).count();
    assert!(told >= 3, "only {told} heard of it second hand");
    // A whole day of chatter: no villager's own unprompted line comes twice.
    let (mut w, mut m) = world();
    w.place(EntityId::PLAYER, glam::Vec3::new(3.0, 101.0, -84.0));
    w.run(&mut m, 24_000);
    let mut seen: std::collections::BTreeMap<(u32, &str), u64> = Default::default(); let mut total = 0;
    for (tick, by, text, reply) in &w.said { if *reply { continue; } total += 1; if let Some(prev) = seen.insert((by.0, text.as_str()), *tick) { panic!("{} said \"{text}\" at tick {prev} and again at {tick}", m.name(*by).unwrap_or("?")); } }
    assert!(total >= 40, "a quiet village: {total} lines in a day");
    println!("a day on the square: {total} unprompted lines, none repeated by its speaker");
}

/// Round 2: children play, and invented villages are as varied as Wrenfold.
#[test]
fn children_and_invented_people() {
    let (mut w, mut m) = world();
    let pip = id(&m, "pip"); let pv = who(&m, "pip");
    w.skip_to_hour(7.0); w.run(&mut m, 900);
    let p = w.pos(pip); w.place(EntityId::PLAYER, p + glam::Vec3::new(4.0, 0.0, 0.0));
    w.spawn_creature(EntityId(900), "fenhen", p + glam::Vec3::new(-5.0, 0.0, 2.0));
    w.ops.clear(); let from = w.said.len();
    w.run(&mut m, 2600);
    assert_eq!(m.people[pv as usize].activity, Activity::Wander);
    let chased = w.ops.iter().any(|o| matches!(o, Op::Goal { who, goal: GoalKind::Follow, target, .. } if *who == pip && *target == EntityId(900)));
    let trailed = w.ops.iter().any(|o| matches!(o, Op::Goal { who, goal: GoalKind::Follow, target, .. } if *who == pip && *target == EntityId::PLAYER));
    assert!(chased && trailed, "Pip should chase the fenhen ({chased}) and trail the player ({trailed})");
    let lines = crate::data::data().lines_for(Sym::new("bark"), Sym::new("play")).len();
    assert!(lines >= 6);
    let _ = from;
    // A village of invented people.
    let (mut w, mut m) = MockWorld::crowd(64); w.run(&mut m, 200);
    let d = crate::data::data();
    let personas: std::collections::BTreeSet<u16> = m.people.iter().map(|p| p.persona).collect();
    let voices: std::collections::BTreeSet<&str> = m.people.iter().map(|p| p.voice.as_str()).collect();
    assert!(personas.len() >= 16, "{} kinds of secret-keeper", personas.len()); assert!(voices.len() >= 10, "{} voices", voices.len());
    for p in &m.people { let per = &d.personas[p.persona as usize]; assert!(per.pool && !per.tic.text.is_empty() && !per.tic.alts.is_empty() && per.lines.len() >= 4 && per.secret.as_ref().is_some_and(|s| !s.confess.is_empty() && !s.hint.is_empty() && !s.caught.is_empty())); }
    assert_ne!(m.village, "Wrenfold"); assert!(!m.village.is_empty());
    // They answer in their own way, and a friend is told the secret.
    let someone = m.people[9].id; let v = 9u8;
    let said = w.say(&mut m, someone, "hello"); assert!(!said.is_empty());
    { let r = m.rel_mut(v, PLAYER); r.affinity = 70; r.trust = 60; }
    let said = w.say(&mut m, someone, "do you have a secret?");
    let confess = &d.personas[m.people[9].persona as usize].secret.as_ref().unwrap().confess;
    assert_eq!(said[0], crate::voice::tidy(confess));
    // Asked for news, somebody hints at a neighbour by name.
    let mut hinted = false;
    for i in 0..20 { let who = m.people[20 + i].id; { let r = m.rel_mut(20 + i as u8, PLAYER); r.affinity = 20; } for _ in 0..3 { let s = w.say(&mut m, who, "any news?"); if s.iter().any(|l| m.people.iter().any(|p| l.contains(p.first.as_str()))) { hinted = true; } } }
    assert!(hinted, "no hints about neighbours");
}

/// Round 2: long walks follow the valley's paths and cross the river by the bridge, in legs a body can manage.
#[test]
fn journeys_follow_paths() {
    let (_, m) = world();
    let river = [(-200, -96), (-120, -70), (-60, -48), (0, -36), (40, -30), (80, -6), (92, 20), (120, 36)];
    let crosses = |a: BlockPos, b: BlockPos| { let o = |p: (i32, i32), q: (i32, i32), r: (i32, i32)| ((q.0 - p.0) as i64 * (r.1 - p.1) as i64 - (q.1 - p.1) as i64 * (r.0 - p.0) as i64).signum(); let (a, b) = ((a.x, a.z), (b.x, b.z)); river.windows(2).any(|s| o(a, b, s[0]) != o(a, b, s[1]) && o(s[0], s[1], a) != o(s[0], s[1], b)) };
    for (from, to) in [(BlockPos::new(-35, 101, -65), BlockPos::new(-9, 0, -10)), (BlockPos::new(-21, 101, -79), BlockPos::new(-24, 0, -24)), (BlockPos::new(-15, 101, -109), BlockPos::new(14, 0, 10)), (BlockPos::new(21, 101, -87), BlockPos::new(-76, 0, 16)),
        (BlockPos::new(-24, 100, -24), BlockPos::new(0, 101, -84)), (BlockPos::new(0, 101, -84), BlockPos::new(67, 0, -109)), (BlockPos::new(8, 98, -32), BlockPos::new(-21, 101, -99))] {
        let mut at = from; let mut legs = 0; let mut bridged = false;
        while (at.x - to.x).pow(2) + (at.z - to.z).pow(2) > 44 * 44 || m.crosses_river(at, to) {
            let leg = m.next_leg(at, to); legs += 1;
            let len = (((leg.x - at.x).pow(2) + (leg.z - at.z).pow(2)) as f32).sqrt();
            assert!(len <= 46.0 && len > 0.5, "a leg of {len} blocks from {at:?} toward {to:?}");
            if leg == to { break; }
            if crosses(at, leg) { assert!(leg.x.abs() <= 2 && at.x.abs() <= 2, "wading the river from {at:?} to {leg:?}"); bridged = true; }
            at = leg; assert!(legs < 40, "going round in circles from {from:?} to {to:?}");
        }
        assert_eq!(crosses(from, to), bridged, "{from:?} -> {to:?}");
    }
}
#[test]
#[ignore]
fn debug_near_day() {
    let (mut w, mut m) = world(); w.place(EntityId::PLAYER, glam::Vec3::new(600.0, 100.0, 600.0));
    for h in 0..24 { w.run(&mut m, 1000); let jun = &m.people[who(&m, "jun") as usize]; println!("h{} jun {:?} at {:?} goal {:?} {:?} journey {:?} detour {} | odra {:?} {:?} | gossip {}", h + 7, jun.activity, w.pos(jun.id), jun.goal, jun.goal_at, jun.journey, jun.detour_until, m.people[0].activity, w.pos(m.people[0].id), m.gossip.len()); }
}

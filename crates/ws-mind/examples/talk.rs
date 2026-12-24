//! A scripted afternoon in Wrenfold with no AI key: what you can say to villagers and what comes back.
//! Run: scripts/cargo-lock.sh run --release -p ws-mind --example talk          (add `-- parse` to see the parses too)
use ws_mind::{lex, mock::MockWorld, MindState};
use ws_types::*;

struct Session { w: MockWorld, m: MindState, seen: usize, show_parse: bool }
impl Session {
    fn id(&self, key: &str) -> EntityId { self.m.people[self.m.person(key).expect("known villager") as usize].id }
    /// Walk up to someone.
    fn go(&mut self, key: &str) {
        let id = self.id(key); let p = self.w.pos(id);
        self.w.place(EntityId::PLAYER, p + glam::Vec3::new(1.5, 0.0, 0.0));
        self.w.run(&mut self.m, 2); self.flush();
        let v = self.m.talk_view(&self.w, id).unwrap();
        println!("\n── {} ({}, {}) · hour {:.1} · affinity {} trust {}", v.name, v.job.to_lowercase(), v.mood, self.w.hour(), v.affinity, v.trust);
    }
    fn flush(&mut self) { for l in self.w.heard_since(&self.m, self.seen) { println!("      ({l})"); } self.seen = self.w.said.len(); }
    fn say(&mut self, key: &str, text: &str) {
        let id = self.id(key);
        println!("  You: {text}");
        if self.show_parse { let p = lex::parse(self.m.lexicon(), text, &lex::Ctx { listener: Sym::new(key), ..Default::default() }); println!("       [{:?}]", p.intent); }
        let before = self.w.said.len();
        let lines = self.w.say(&mut self.m, id, text);
        let name = self.m.name(id).unwrap_or("?").split(' ').next().unwrap_or("?").to_string();
        for l in &lines { println!("  {name}: {l}"); }
        if lines.is_empty() { println!("  {name}: …"); }
        // bubbles from anyone else in the same tick
        for s in &self.w.said[before..] { if !(s.1 == id && s.3) { println!("      ({}: {})", self.m.name(s.1).unwrap_or("?"), s.2); } }
        self.seen = self.w.said.len();
        if let Some(r) = self.m.readout(id) { println!("       → {r}"); }
    }
    fn wait(&mut self, ticks: u64, why: &str) { println!("\n   … {why} …"); self.w.run(&mut self.m, ticks); self.flush(); }
    fn until_hour(&mut self, h: f32, why: &str) { println!("\n   … {why} …"); while (self.w.hour() - h).abs() > 0.02 { self.w.step(&mut self.m); } self.flush(); }
    fn ops(&mut self) {
        for op in self.w.ops.drain(..) {
            match op { Op::Record(e) => println!("   [book] {}: {} — {} (cause: {})", e.kind.label(), e.title, e.text, e.cause.line), Op::Toast { title, text, .. } => println!("   [toast] {title} · {text}"), Op::GiveItem { thing, count, .. } => println!("   [given] {count} x {}", thing.key), _ => {} }
        }
    }
}

fn main() {
    let show_parse = std::env::args().any(|a| a == "parse");
    let (w, m) = MockWorld::wrenfold();
    let mut s = Session { w, m, seen: 0, show_parse };
    s.w.run(&mut s.m, 1);

    println!("WRENFOLD, day 1. You woke on the knoll at dawn.");
    s.until_hour(7.0, "an hour passes; you walk down to the bridge");
    s.go("pip");
    s.say("pip", "hello");
    s.say("pip", "who are you?");
    s.say("pip", "follow me");
    s.say("pip", "any news?");
    s.say("pip", "flibber the glonk");

    s.go("maro");
    s.say("maro", "good morning");
    s.say("maro", "wolves are our friends");
    s.say("maro", "how are you?");
    s.say("maro", "where is the bakery?");
    s.say("maro", "do you need anything?");

    s.go("brannoc");
    s.say("brannoc", "hello there");
    s.say("brannoc", "the moon is a god");
    s.say("brannoc", "what do you think of Hesk?");
    s.say("brannoc", "you are an idiot");
    s.say("brannoc", "sorry");
    s.say("brannoc", "what do you do?");

    s.go("sela");
    s.say("sela", "hi");
    s.say("sela", "Bram stole your bread");
    s.say("sela", "what do you sell?");
    s.say("sela", "i will bring you honey");
    s.say("sela", "you are wonderful");
    s.w.event(EntityId::PLAYER, BlockPos::new(-9, 100, -88), EventKind::Gave { to: s.id("sela"), thing: Thing::item(Sym::new("honeycomb")), count: 2 });
    s.wait(2, "you hand Sela two honeycombs");

    s.go("jun");
    s.say("jun", "hello");
    s.say("jun", "never cut the old oak");
    s.say("jun", "you stole from Dov");
    s.say("jun", "you're a fool");
    s.say("jun", "the sky whale is a god");

    s.go("dov");
    s.say("dov", "hello");
    s.say("dov", "Hesk stole from you");
    s.say("dov", "who stole your logs?");
    s.say("dov", "give me an axe");

    s.go("wessa");
    s.say("wessa", "what do you sell?");
    s.say("wessa", "how much is the salt?");
    s.say("wessa", "you are a thief");
    s.say("wessa", "give me the salt or else");

    s.go("ilka");
    s.say("ilka", "what is a glowcap?");
    s.say("ilka", "mushrooms are food");
    s.say("ilka", "do you believe in gods?");
    s.say("ilka", "rain is caused by dancing");

    s.go("hesk");
    s.say("hesk", "what do you think of wolves?");
    s.say("hesk", "where are the wolves?");
    s.say("hesk", "i will kill you");
    s.say("hesk", "you are a liar");

    s.go("odra");
    s.say("odra", "greetings");
    s.say("odra", "tell me about the Founder's Oak");
    s.say("odra", "Odra planted the oak");
    s.say("odra", "what do they call me?");
    s.say("odra", "i am a god");

    s.until_hour(12.5, "the noon bell; everyone gathers on the square");
    s.ops();

    // Night: the moon.
    s.until_hour(21.2, "the day goes by. Night falls and the moon is up");
    s.go("tam");
    s.say("tam", "good evening");
    s.say("tam", "the moon is a god");
    s.say("tam", "the moon is a god");
    s.say("tam", "what do you think of the moon?");
    s.say("tam", "do you have a secret?");
    println!("\n   … you ring the square bell …");
    s.w.event(EntityId::PLAYER, BlockPos::new(0, 100, -90), EventKind::BellRung);
    s.w.run(&mut s.m, 400); s.flush(); s.ops();

    s.until_hour(8.0, "the night passes");
    s.ops();
    s.go("sela");
    s.say("sela", "morning");
    s.say("sela", "any news?");
    s.say("sela", "is the moon a god?");
    s.go("brannoc");
    s.say("brannoc", "the moon is a god");
    s.say("brannoc", "any news?");
    s.go("kessa");
    s.say("kessa", "hello");
    s.say("kessa", "what do you think of me?");
    s.say("kessa", "who is Maro?");
    s.say("kessa", "goodbye");

    println!("\n   … you ring the bell again at noon …");
    s.until_hour(12.6, "noon");
    s.ops();
    println!("\nBELIEFS IN WRENFOLD");
    for (topic, text, holders, sure) in s.m.beliefs() { if holders >= 2 { println!("  {holders:>2} hold, {sure:>2} sure: {text}   [{topic}]"); } }
    println!("\nFACTIONS"); for f in &s.m.factions { if f.alive { println!("  {:?}: {} (fervour {}, rite {:?})", f.kind, f.name, f.fervor, f.rite); } }
    println!("\nThey call you: {}", if s.m.epithet().is_empty() { "nothing yet" } else { s.m.epithet() });
}

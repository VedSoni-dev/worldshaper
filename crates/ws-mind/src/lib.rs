//! Villager minds: needs, moods, memories, relations, beliefs, jobs, talk. Bodies live in ws-sim.
//! How it works and how to tune it: docs/build/mind.md.
pub mod belief; pub mod data; pub mod echo; mod events; pub mod lex; mod life; pub mod mock; pub mod remark; pub mod model; mod talk; mod trade; pub mod voice; pub mod works;
#[cfg(test)] mod tests;
use model::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use ws_types::rng::{hash2, mix};
use ws_types::*;

/// Ask the AI thread to reword replies (`Op::Ai`). The fallback line is always shown first.
pub(crate) const ASK_AI: bool = true;

#[derive(Clone, Default)]
struct Cache { lex: Arc<lex::Lexicon>, near: Vec<EntityInfo>, built: bool }

/// Everything the village knows, feels and believes. Serialised whole into the save; deterministic.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct MindState {
    pub seed: u64,
    pub people: Vec<Villager>,
    /// (body, person), sorted by body.
    ids: Vec<(EntityId, Vid)>,
    pub claims: Vec<ClaimRec>, pub stats: Vec<ClaimStat>,
    pub factions: Vec<Faction>, pub facts: Vec<Fact>,
    /// Who told whom what, newest overwriting oldest.
    pub gossip: Vec<GossipRec>, gossip_at: u32,
    pub ledger: Ledger, pub player: PlayerRec, pub coined: Vec<Coined>,
    pub village: String, pub square: BlockPos,
    now: u32, hticks: u32, hour: f32, day: u32, weather: WeatherKind,
    hour_mark: u32, gather_mark: u32, bell_until: u32, bell_at: BlockPos, bell_round: u32, bell_cd: u32,
    primed: bool, started: bool, bark_tick: u32, ai_id: u32, died_tick: u32,
    new_feud: Option<u8>, seen_near: ArrayVec<Term, 12>, poke: Option<Vid>, copy_job: Option<(Vid, BlockPos, Sym, u32)>, first_word: Option<(Vid, String, u32)>,
    hit_name: String, gift_name: String,
    /// Lines anyone said in the last minute: (hash, tick). Shared lines in here are passed over so the square does not echo.
    recent: ArrayVec<(u32, u32), 24>,
    /// Water the village has to walk around: the river as a line of points, and the bridges over it as (near end, far end).
    river: Vec<(i32, i32)>, bridges: Vec<((i32, i32), (i32, i32))>,
    /// Trodden paths as a small graph: points every twenty blocks or so, and which are joined.
    roads: Vec<(i32, i32)>, links: Vec<(u8, u8)>,
    /// Shrines, torches, bars and other marks the village's beliefs leave on the world.
    pub works: works::Works,
    pub echo: echo::Echo,
    /// Authored relations and beliefs waiting for everyone to exist.
    setup: Vec<(Vid, Vec<(Sym, i8, String)>, Vec<(Sym, u8)>)>,
    #[serde(skip)] cache: Cache,
}

fn pos3(p: (i32, i32, i32)) -> BlockPos { BlockPos::new(p.0, p.1, p.2) }

impl MindState {
    pub fn new(s: &WorldSettings) -> Self { MindState { seed: s.seed, village: "Wrenfold".into(), hticks: (s.ticks_per_day() / 24).max(1) as u32, ..Default::default() } }

    /// The sim created a villager body for this person.
    pub fn add(&mut self, id: EntityId, v: &AuthoredVillager) {
        if self.people.len() >= limits::VILLAGERS.min(PLAYER as usize - 1) || id.is_none() || self.ids.iter().any(|x| x.0 == id) { return; }
        let d = data::data(); let vid = self.people.len() as Vid;
        let name = ws_types::text::clean(&v.name, limits::NAME_LEN);
        let name = if name.is_empty() { "Somebody".to_string() } else { name };
        let mut parts = name.split(' ');
        let first = parts.next().unwrap_or("Somebody").to_string();
        let clan_name = parts.next_back().unwrap_or("").to_string();
        let key = if v.key.is_some() { v.key } else { Sym::slug(&format!("{first}_{}", id.0)) };
        let h = hash2(self.seed, key.stable_hash());
        // Invented people take a template in turn (from a seeded start) so a village of fifty still has sixteen different kinds of secret-keeper.
        let persona = d.persona(key).or_else(|| if d.pool.is_empty() { None } else { Some(d.pool[((hash2(self.seed, 0x706f) + vid as u64 * 5) % d.pool.len() as u64) as usize]) }).unwrap_or(u16::MAX);
        let victim = d.personas.get(persona as usize).and_then(|p| p.secret.as_ref()).and_then(|s| Sym::try_new(&s.victim)).unwrap_or(Sym::NONE);
        let mut needs = [80u16, 90, 90, 70, 70, 50];
        for (i, n) in needs.iter_mut().enumerate() { *n = (*n + ((h >> (i * 5)) % 10) as u16) * 256; }
        let home = pos3(v.home); let work = if v.work == (0, 0, 0) && v.home != (0, 0, 0) { home } else { pos3(v.work) };
        self.people.push(Villager {
            id, key, name, first, clan_name, age: v.age, job: if v.job.is_some() { v.job } else { Sym::new("villager") }, voice: if d.voices.iter().any(|x| x.key == v.voice) { v.voice } else { d.voices[(h % d.voices.len() as u64) as usize].key },
            look: v.look.clone(), home, work, bio: ws_types::text::clean(&v.bio, limits::LORE_LEN), secret_text: ws_types::text::clean(&v.secret, limits::LORE_LEN), traits: v.traits.map(|t| t.min(100)), needs,
            clan: 255, faith: 255, stock: [4; 4], tic_gap: 2, pos: home, eager: NO_CLAIM, watch: NOBODY, last_partner: NOBODY, persona, victim, convo: Convo { last_claim: NO_CLAIM, ..Default::default() }, ..Default::default()
        });
        let at = self.ids.partition_point(|x| x.0 < id); self.ids.insert(at, (id, vid));
        self.setup.push((vid, v.relations.clone(), v.beliefs.clone()));
        self.cache.built = false;
        if self.started { self.finish_setup(None); }
    }

    /// Make up a person (births, settlers, larger villages). Deterministic in (seed, n).
    pub fn invent(seed: u64, n: u32, home: BlockPos) -> AuthoredVillager {
        let d = data::data();
        let pick = |list: &str, salt: u64, i: u32| -> String { let l = d.list(list); if l.is_empty() { String::new() } else { l[(hash2(hash2(seed, salt), i as u64) % l.len() as u64) as usize].clone() } };
        let first = |i: u32| format!("{}{}", pick("name_a", 1, i), pick("name_b", 2, i));
        let surname = |i: u32| format!("{}{}", pick("surname_a", 3, i / 2), pick("surname_b", 4, i / 2));
        let key_of = |i: u32| Sym::slug(&format!("{}_{}", first(i), i));
        let mut r = Rng::new(seed, 0, n as u64, 0x696e76);
        let quota = d.list("job_quota");
        let job = if quota.is_empty() { "villager".to_string() } else { quota[n as usize % quota.len()].clone() };
        let child = job == "child";
        let mut traits = [0u8; 6]; for t in &mut traits { *t = r.below(101) as u8; }
        const SKIN: [u32; 6] = [0xC98E68, 0xE0B48E, 0x8D5B3C, 0xB07850, 0xE6C4A0, 0xD2A27A]; const HAIR: [u32; 6] = [0x3A2A22, 0x6A5236, 0x8A4A2E, 0x2A211C, 0xB89A6A, 0xD8D4CC]; const CLOTH: [u32; 8] = [0x54718A, 0x7A6A42, 0x6B4F6E, 0x4E5A3E, 0x9A6A3A, 0x7A3E4A, 0x5A6E66, 0x8A8E7A];
        let look = Appearance { height_pct: if child { 62 + r.below(10) as u8 } else { 92 + r.below(16) as u8 }, build_pct: 86 + r.below(34) as u8, skin: SKIN[r.below(6) as usize], hair: HAIR[r.below(6) as usize], eyes: 0x3E5C52, top: CLOTH[r.below(8) as usize], bottom: 0x4A4640, accent: CLOTH[r.below(8) as usize], shoes: 0x33291F, face: r.below(7) as u8, hair_style: r.below(10) as u8, beard: if child { 0 } else { r.below(4) as u8 }, outfit: r.below(9) as u8, hat: r.below(4) as u8, cloak: r.below(3) as u8 };
        let a = n as f32 * 2.4; let ring = 10.0 + (n % 5) as f32 * 4.0;
        let hx = home.x + (a.cos() * ring) as i32; let hz = home.z + (a.sin() * ring) as i32;
        let voice = d.voices[r.below(d.voices.len() as u32) as usize].key;
        let partner = n ^ 1;
        AuthoredVillager {
            key: key_of(n), name: format!("{} {}", first(n), surname(n)), age: if child { 7 + r.below(6) as u8 } else { 18 + r.below(50) as u8 }, job: Sym::new(&job), traits, look, voice,
            home: (hx, home.y, hz), work: (hx + r.range(-12, 12), home.y, hz + r.range(-12, 12)), bio: format!("{} of the valley.", ws_types::text::title_case(&job)), secret: String::new(),
            relations: vec![(key_of(partner), 40 + r.below(30) as i8, "kin".into())], beliefs: vec![(Sym::new("is_dangerous:wolf"), 60 + r.below(20) as u8), (Sym::new("is_dangerous:night"), 40 + r.below(20) as u8)],
        }
    }

    pub(crate) fn vid(&self, id: EntityId) -> Option<Vid> { self.ids.binary_search_by_key(&id, |x| x.0).ok().map(|i| self.ids[i].1) }
    /// Index of a person by content key ("tam").
    pub fn person(&self, key: &str) -> Option<Vid> { Sym::try_new(key).and_then(|k| self.vid_of_key(k)) }

    pub(crate) fn build_lexicon(&mut self, reg: &Registry) {
        let people: Vec<lex::PersonWords> = self.people.iter().map(|p| lex::PersonWords { key: p.key, name: &p.name, first: &p.first, job: p.job }).collect();
        self.cache.lex = Arc::new(lex::Lexicon::build(reg, &people, &self.coined)); self.cache.built = true;
    }
    fn ensure_lexicon(&mut self, reg: &Registry) {
        let stamp = (reg.blocks.len(), reg.items.len(), reg.species.len(), self.people.len(), self.coined.len());
        if !self.cache.built || self.cache.lex.stamp != stamp { self.build_lexicon(reg); }
    }
    /// The lexicon in use (rebuilt when definitions, people or coined names change).
    pub fn lexicon(&self) -> &lex::Lexicon { &self.cache.lex }

    /// Resolve authored relations, beliefs, memories and secrets once the people they name exist.
    fn finish_setup(&mut self, reg: Option<&Registry>) {
        if let Some(reg) = reg { self.build_lexicon(reg); } else if !self.cache.built { return; }
        let d = data::data(); let lx = self.cache.lex.clone();
        let setup = std::mem::take(&mut self.setup);
        for (v, rels, beliefs) in setup {
            if v as usize >= self.people.len() { continue; }
            for (other, aff, note) in rels.iter().take(15) {
                let Some(o) = self.vid_of_key(*other) else { continue; }; if o == v { continue; }
                let mut r = self.default_rel(v, o); r.affinity = (*aff).clamp(-100, 100); r.trust = (r.trust as i32 + *aff as i32 / 4).clamp(0, 100) as u8;
                let mut words = note.split_whitespace();
                while let Some(wd) = words.next() {
                    match wd {
                        "trust" => { if let Some(n) = words.next().and_then(|x| x.parse::<u8>().ok()) { r.trust = n.min(100); } }
                        "debt" => { if let Some(n) = words.next().and_then(|x| x.parse::<i16>().ok()) { r.debt = n; } }
                        tie => {
                            let t = Sym::slug(tie); if t.is_none() { continue; }
                            r.tie = t;
                            r.flags |= match lx.kin_category(t).as_str() { "spouse" => R_SPOUSE | R_KIN, "sibling" | "grandchild" | "grandparent" | "parent" | "child" | "kin" => R_KIN, "friend" => R_FRIEND, "rival" => R_RIVAL, "mentor" | "apprentice" => R_MENTOR, _ => 0 };
                        }
                    }
                }
                let p = &mut self.people[v as usize];
                if let Some(old) = p.rel.iter_mut().find(|x| x.other == o) { *old = r; } else { let _ = p.rel.try_push(r); }
            }
            for (topic, conf) in beliefs.iter().take(12) {
                let Some(c) = self.claim_from_topic(topic.as_str()) else { continue; };
                let id = self.claim_id(c, NOBODY, 0, NO_CLAIM, true);
                if id != NO_CLAIM { self.set_conf(v, id, (*conf).min(100), NOBODY); }
            }
            let key = self.people[v as usize].key;
            if let Some(pi) = d.persona(key) {
                for (i, m) in d.personas[pi as usize].memories.iter().enumerate().take(8) {
                    let mem = Memory { tick: 0, kind: m.kind, who: lx.by_key(m.who), what: lx.by_key(m.what), claim: NO_CLAIM, valence: m.valence, weight: m.weight.min(100), src: NOBODY, text: i as u8 + 1, shared: true, n: 0, mine: false };
                    let _ = self.people[v as usize].mem.try_push(mem);
                }
            } else if self.people[v as usize].victim.is_none() || self.vid_of_key(self.people[v as usize].victim).is_none() {
                // Invented people: the secret's other party is a neighbour.
                let n = self.people.len() as Vid; if n > 1 { self.people[v as usize].victim = self.people[((v + 1 + (v % 3)) % n) as usize].key; if self.people[v as usize].victim == key { self.people[v as usize].victim = self.people[((v + 1) % n) as usize].key; } }
            }
            self.assign_clan(v);
            self.refresh_facts(v);
            // A loss that began before the story did is already noticed.
            if self.secret_of(&self.people[v as usize]).is_some_and(|s| s.0.notice == 0) { self.people[v as usize].secret_state |= S_NOTICED; }
        }
    }

    fn start(&mut self, w: &dyn WorldRead) {
        self.started = true;
        if self.seed == 0 { self.seed = w.seed(); }
        if self.village.is_empty() { self.village = "Wrenfold".into(); }
        let d0 = data::data();
        // The Classic valley's river and its bridge, so long walks go over the bridge instead of into the water.
        if self.people.iter().any(|p| d0.persona(p.key).is_some_and(|i| !d0.personas[i as usize].pool)) {
            let nums = |s: &String| -> Vec<i32> { s.split(',').filter_map(|x| x.trim().parse().ok()).collect() };
            self.river = d0.list("river_wrenfold").iter().map(nums).filter(|v| v.len() == 2).map(|v| (v[0], v[1])).take(16).collect();
            self.bridges = d0.list("bridges_wrenfold").iter().map(nums).filter(|v| v.len() == 4).map(|v| ((v[0], v[1]), (v[2], v[3]))).take(4).collect();
            self.build_roads(d0.list("roads_wrenfold"));
        }
        // A place with none of the Classic twelve in it has its own name.
        if !self.people.iter().any(|p| d0.persona(p.key).is_some()) { let (a, b) = (d0.list("village_a"), d0.list("village_b")); if !a.is_empty() && !b.is_empty() { let h = hash2(self.seed, 0x76696c); self.village = format!("{}{}", a[(h % a.len() as u64) as usize], b[((h >> 24) % b.len() as u64) as usize]); } }
        self.finish_setup(Some(w.registry()));
        // The square is where the Elder walks; without one, the middle of the homes.
        let d = data::data();
        self.square = self.people.iter().find(|p| d.jobs[d.job(p.job) as usize].style == data::WorkStyle::Walk).map(|p| p.work).unwrap_or_else(|| {
            let n = self.people.len().max(1) as i32; let (mut x, mut y, mut z) = (0, 0, 0);
            for p in &self.people { x += p.home.x; y += p.home.y; z += p.home.z; }
            BlockPos::new(x / n, y / n, z / n)
        });
        // Three days of food in the larder.
        let pop = self.population();
        if self.ledger.stock.iter().all(|s| *s == 0) { self.ledger.stock[Good::Bread as usize] = pop * 40; self.ledger.stock[Good::Meat as usize] = pop * 20; self.ledger.stock[Good::Grain as usize] = pop * 40; self.ledger.stock[Good::Logs as usize] = pop * 40; self.ledger.stock[Good::Food as usize] = pop * 12; }
        self.bell_at = self.square;
        // Room for the whole gossip ring and the claim table up front, so telling never grows a vector mid-tick.
        self.gossip.reserve(GOSSIP_RING.saturating_sub(self.gossip.len())); self.claims.reserve(64); self.stats.reserve(64); self.facts.reserve(96usize.saturating_sub(self.facts.len()));
        self.hour_mark = self.now / self.hticks.max(1); self.day = self.now / (self.hticks.max(1) * 24);
        let mut ops = Vec::new();
        for v in 0..self.people.len() as Vid { self.think(v, w, &mut ops); }
        self.stage_check(w, &mut ops, false);
        self.bark_tick = 0;
    }

    /// Once per tick. Hears Event::Said etc., emits goals, speech, trades and belief events as ops.
    pub fn step(&mut self, w: &dyn WorldRead, events: &[Event], ops: &mut Vec<Op>) {
        if self.people.is_empty() { return; }
        let tick = w.tick();
        self.now = tick.min(u32::MAX as u64 - 1) as u32;
        self.hticks = (w.settings().ticks_per_day() / 24).max(1) as u32;
        let t = w.time_of_day(); self.hour = if t.is_finite() { (6.0 + 24.0 * t).rem_euclid(24.0) } else { 12.0 };
        self.weather = w.weather();
        if !self.started { self.start(w); } else { self.ensure_lexicon(w.registry()); }
        match w.entity(EntityId::PLAYER) {
            Some(p) => {
                self.player.pos = BlockPos::from_vec(p.pos); self.player.seen = true;
                // What you wear is noticed once a day by whoever is standing near.
                if self.now.is_multiple_of(100) && p.props.get(Prop::Armor) >= 10 && self.player.wear_day != self.day + 1 {
                    let mut ws = ArrayVec::new(); self.witnesses(self.player.pos, 20, &mut ws);
                    if !ws.is_empty() { self.player.wear_day = self.day + 1; let now = self.now; for &o in ws.iter().take(4) { self.remember(o, Memory { tick: now, kind: MemKind::SawWear, who: Term::YOU, what: Term::NONE, weight: 30, valence: -5, src: NOBODY, ..Default::default() }); } }
                }
            }
            None => self.player.seen = false,
        }
        for e in events { self.on_event(e, w, ops); }
        self.works_step(w, ops);
        // Thinking, a few people per tick: every 10 ticks near you, 20 in loaded land, 200 beyond it.
        let n = self.people.len() as u32;
        for v in 0..n {
            let p = &self.people[v as usize]; if p.dead { continue; }
            let period = if p.near_player { 10 } else if p.loaded { 20 } else { 200 };
            if (self.now.wrapping_add(v * 7)).is_multiple_of(period) { self.think(v as Vid, w, ops); }
        }
        if n > 0 && self.now.is_multiple_of(20) { let pos = self.player.pos; self.people.iter_mut().for_each(|p| if p.loaded && !p.near_player { p.near_player = (p.pos.x - pos.x).abs() <= 48 && (p.pos.z - pos.z).abs() <= 48 }); }
        // The bell: ten seconds to assemble, then one hearing.
        if self.bell_round != 0 && self.now >= self.bell_round {
            self.bell_round = 0;
            let at = self.bell_at;
            let present: Vec<Vid> = (0..n as Vid).filter(|v| { let p = &self.people[*v as usize]; !p.dead && p.activity == Activity::Gather && (!p.loaded || p.pos.dist2(at) <= 60 * 60) }).collect();
            self.gather_round(&present, w.registry(), ops, tick);
        }
        // Noon and evening gatherings.
        let slot = if (12.25..13.0).contains(&self.hour) { 1 } else if (18.25..19.0).contains(&self.hour) { 2 } else { 0 };
        if slot != 0 {
            let mark = (self.now / (self.hticks * 24)) * 4 + slot;
            if mark != self.gather_mark {
                self.gather_mark = mark;
                let present: Vec<Vid> = (0..n as Vid).filter(|v| { let p = &self.people[*v as usize]; !p.dead && p.activity == Activity::Gather }).collect();
                self.gather_round(&present, w.registry(), ops, tick);
                if slot == 2 { self.grudge_stories(&present, tick, ops); self.hold_trials(&present, tick, ops); }
            }
        }
        let hour_ix = self.now / self.hticks;
        if hour_ix != self.hour_mark {
            self.hour_mark = hour_ix;
            let day = self.now / (self.hticks * 24); let new_day = day != self.day; self.day = day;
            self.hourly(w, ops, new_day);
            self.works_hourly(w, ops);
            // Shelves fill while the stall is tended.
            for p in &mut self.people { if matches!(p.activity, Activity::Work | Activity::Trade) { for s in &mut p.stock { *s = (*s + 1).min(6); } } }
        }
        if let Some((v, at, block, due)) = self.copy_job && self.now >= due {
            self.copy_job = None;
            if (v as usize) < self.people.len() && self.people[v as usize].loaded {
                let extra = [("thing", w.registry().name(Thing::block(block)).to_lowercase())];
                let s = voice::Slots { extra: &extra, ..Default::default() };
                self.people[v as usize].bark_cd = 0;
                self.exclaim(v, "bark", "copy", &s, tick, ops);
                ops.push(Op::SetBlock { at: at.offset(1, 0, 0), to: block, soft: true });
            }
        }
        if let Some((v, word, due)) = self.first_word.clone() && self.now >= due {
            self.first_word = None;
            if (v as usize) < self.people.len() {
                let extra = [("word", word)];
                let s = voice::Slots { extra: &extra, to: NOBODY, ..Default::default() };
                self.people[v as usize].bark_cd = 0;
                self.exclaim(v, "bark", "hop", &s, tick, ops);
            }
        }
    }

    /// At the evening gathering everyone with a grudge against a neighbour tells it again.
    fn grudge_stories(&mut self, present: &[Vid], tick: u64, ops: &mut Vec<Op>) {
        let mut told = 0;
        for &v in present {
            let Some(r) = self.people[v as usize].rel.iter().find(|r| r.flags & R_GRUDGE != 0 && r.other < PLAYER).copied() else { continue; };
            let target = self.vid_term(r.other);
            let Some(m) = self.people[v as usize].mem.iter().filter(|m| m.who == target && m.kind.bad()).max_by_key(|m| m.weight).copied() else { continue; };
            for &l in present { if l != v && l != r.other { self.remember(l, Memory { weight: m.weight / 2, src: v, shared: true, valence: m.valence / 2, text: 0, ..m }); self.affect(l, r.other, -4, -3, 0); } }
            if told < 1 { let s = voice::Slots { who: target, mem: Some(m), to: NOBODY, ..Default::default() }; if self.exclaim(v, "accuse", "story", &s, tick, ops) { told += 1; } }
        }
    }

    pub fn talk_view(&self, w: &dyn WorldRead, id: EntityId) -> Option<TalkView> {
        let v = self.vid(id)?; let p = &self.people[v as usize];
        let r = self.rel_of(v, PLAYER);
        let mut beliefs: Vec<(String, u8)> = Vec::new();
        let mut held: Vec<&Belief> = p.beliefs.iter().filter(|b| b.held()).collect();
        held.sort_by(|a, b| b.conf.cmp(&a.conf).then(a.claim.cmp(&b.claim)));
        for b in held.into_iter().take(6) { if let Some(c) = self.claims.get(b.claim as usize) { beliefs.push((voice::cap(&self.claim_text(&c.claim, NOBODY, NOBODY)), b.conf)); } }
        Some(TalkView {
            who: id, name: p.name.clone(), job: self.job_of(v).name.clone(), mood: p.mood.word().into(), affinity: r.affinity, trust: r.trust,
            lines: p.convo.lines.clone(), chips: self.chips(v), beliefs, wares: self.wares(v, w), thinking: p.convo.ai_until > self.now,
            readout: p.convo.readout.clone(), belief: if p.convo.last_claim != NO_CLAIM && !p.convo.readout.is_empty() { Some(p.conf(p.convo.last_claim)) } else { None } })
    }
    /// Four things worth saying to this person right now.
    fn chips(&self, v: Vid) -> Vec<String> {
        let p = &self.people[v as usize]; let mut out = Vec::with_capacity(4);
        if p.convo.pending == Pending::Request { out.push("Yes, I will.".to_string()); }
        // Something in sight to make a claim about.
        let night = !(6.0..18.5).contains(&self.hour);
        let sky = self.cache.lex.by_key(Sym::new(if night { "moon" } else { "sun" }));
        let subject = self.seen_near.iter().copied().find(|t| t.kind == TermKind::Creature).unwrap_or(sky);
        let fears = self.hold(v, subject, &[Pred::IsDangerous, Pred::IsEnemy], 30).is_some();
        let c = if subject.kind == TermKind::Creature { Claim::new(subject, if fears { Pred::IsFriend } else { Pred::IsDangerous }) } else { Claim::new(subject, Pred::IsGod) };
        if self.hold(v, subject, &[c.pred], 70).is_none() { out.push(format!("{}.", voice::cap(&self.claim_text(&Self::canon(c), PLAYER, NOBODY)))); }
        // Their best rumour, as a question.
        let me = self.vid_term(v);
        if let Some(r) = p.beliefs.iter().filter(|b| b.held()).filter_map(|b| self.claims.get(b.claim as usize)).find(|r| !r.old && r.claim.subj != me) { out.push(format!("Is it true that {}?", self.claim_text(&r.claim, PLAYER, v))); } else { out.push("Any news?".to_string()); }
        if let Some(o) = p.rel.iter().filter(|r| r.other < PLAYER).max_by_key(|r| (r.affinity.unsigned_abs(), std::cmp::Reverse(r.other))) { out.push(format!("What do you think of {}?", self.first_name(o.other))); } else { out.push("How are you?".to_string()); }
        if !self.job_of(v).sells.is_empty() { out.push("What do you sell?".to_string()); } else { out.push("Do you need anything?".to_string()); }
        out.truncate(4); out
    }
    pub fn name(&self, id: EntityId) -> Option<&str> { self.vid(id).map(|v| self.people[v as usize].name.as_str()) }
    pub fn look(&self, id: EntityId) -> Option<&Appearance> { self.vid(id).map(|v| &self.people[v as usize].look) }
    /// Price in value units; None = will not trade. For a thing they sell it is what they ask for one; for anything else it is
    /// what they will credit for one (the sim asks for both sides of a barter through this one call). `asking` and
    /// `offer_worth` give the two meanings separately.
    pub fn price(&self, w: &dyn WorldRead, with: EntityId, t: Thing) -> Option<u16> { let v = self.vid(with)?; self.price_of(v, t, w).or_else(|| if self.job_of(v).sells.contains(&t) { None } else { self.offer_worth(w, with, t) }) }
    /// What they ask for one of a thing they sell; None when it is not theirs to sell or they will not deal with you.
    pub fn asking(&self, w: &dyn WorldRead, with: EntityId, t: Thing) -> Option<u16> { let v = self.vid(with)?; self.price_of(v, t, w) }
    /// (topic hash, percent of villagers holding it)
    pub fn adoption(&self) -> Vec<(u64, u8)> { self.adoption_list() }
    /// AI wrote a nicer line for a reply already given.
    pub fn enrich(&mut self, id: EntityId, line: &str) {
        let Some(v) = self.vid(id) else { return; };
        let line = ws_types::text::clean(line, 200); if line.is_empty() { return; }
        let p = &mut self.people[v as usize]; p.convo.ai_until = 0;
        if let Some(l) = p.convo.lines.iter_mut().rev().find(|l| !l.0) { l.1 = line; }
    }

    // ---------- additive API for ws-sim, ws-law, the Director, magic and the UI ----------
    /// "Tam believes this (64). 1 of 12 in Wrenfold." after the last claim told to this villager.
    pub fn readout(&self, id: EntityId) -> Option<&str> { self.vid(id).map(|v| self.people[v as usize].convo.readout.as_str()).filter(|s| !s.is_empty()) }
    /// What the village calls the player; "" until they have done something.
    pub fn epithet(&self) -> &str { &self.player.epithet }
    /// Affinity -100..=100 of a villager toward the player.
    pub fn relationship(&self, id: EntityId) -> i8 { self.vid(id).map(|v| self.rel_of(v, PLAYER).affinity).unwrap_or(0) }
    /// 0..=100 strength of a's grudge against b (either may be the player's body).
    pub fn grudge(&self, a: EntityId, b: EntityId) -> u8 {
        let (Some(a), o) = (self.vid(a), if b == EntityId::PLAYER { Some(PLAYER) } else { self.vid(b) }) else { return 0; };
        let Some(o) = o else { return 0; }; let r = self.rel_of(a, o);
        if r.flags & R_GRUDGE != 0 { (-(r.affinity as i32)).clamp(0, 100) as u8 } else { 0 }
    }
    /// How many villagers are convinced this body is powerful (a god, wise or sacred), for magic's credence.
    pub fn credence(&self, id: EntityId) -> u8 {
        let subj = if id == EntityId::PLAYER { Term::YOU } else { match self.vid(id) { Some(v) => self.vid_term(v), None => return 0 } };
        let n = (0..self.people.len() as Vid).filter(|v| self.hold(*v, subj, &[Pred::IsGod, Pred::IsWise, Pred::IsSacred], 70).is_some()).count();
        (2 * n).min(25) as u8
    }
    /// Every claim somebody holds: (wire topic, plain text, holders, convinced).
    pub fn beliefs(&self) -> Vec<(Sym, String, u8, u8)> { self.claims.iter().zip(&self.stats).filter(|(_, s)| s.holders > 0).map(|(c, s)| (Self::wire_topic(&c.claim), voice::cap(&self.claim_text(&c.claim, NOBODY, NOBODY)), s.holders, s.convinced)).collect() }
    /// Plant a belief in the village (Director legends, strange truths at world start). `topic` is "predicate:subject[.object]",
    /// optionally "not_" first; the `holders` most talkative villagers take it at `conf`. False when the topic names nothing known.
    pub fn seed_belief(&mut self, topic: &str, conf: u8, holders: u8) -> bool {
        let Some(c) = self.claim_from_topic(topic) else { return false; };
        let cid = self.claim_id(c, NOBODY, self.now, NO_CLAIM, false);
        if cid == NO_CLAIM { return false; }
        let mut order: Vec<Vid> = (0..self.people.len() as Vid).filter(|v| !self.people[*v as usize].dead && self.vid_term(*v) != c.subj).collect();
        order.sort_by_key(|v| (std::cmp::Reverse(self.people[*v as usize].traits[TALKATIVE]), *v));
        for v in order.into_iter().take(holders as usize) { self.set_conf(v, cid, conf.min(100), NOBODY); }
        self.recount(cid); true
    }
    /// A line for a law's `Effect::Say { line }` key spoken by this villager, in their voice.
    pub fn law_line(&mut self, who: EntityId, key: Sym, tick: u64) -> Option<String> {
        let v = self.vid(who)?;
        let s = voice::Slots::default();
        match self.say(v, "law", key.as_str(), &s, tick, key.stable_hash(), false) {
            Some(said) => { self.remember_line(v, &said); Some(said.text) }
            None => Some(voice::tidy(&format!("{}.", key.as_str().replace('_', " ")))),
        }
    }

    /// Postcard bytes of the whole mind, for the save.
    pub fn save(&self) -> Vec<u8> { postcard::to_allocvec(self).unwrap_or_default() }
    /// Rebuild from a save. Anything out of range is clamped or dropped; never panics on bad data.
    pub fn load(bytes: &[u8]) -> Result<MindState, String> {
        let mut m: MindState = postcard::from_bytes(bytes).map_err(|e| e.to_string())?;
        m.validate(); Ok(m)
    }
    /// Stable fingerprint of the state, for determinism checks.
    pub fn state_hash(&self) -> u64 { let b = self.save(); let mut h = 0xcbf2_9ce4_8422_2325u64; for x in b { h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3); } mix(h) }
    fn validate(&mut self) {
        self.people.truncate(limits::VILLAGERS); self.claims.truncate(MAX_CLAIMS); self.coined.truncate(MAX_COINED); self.gossip.truncate(GOSSIP_RING); self.facts.truncate(96); self.factions.truncate(32);
        self.stats.resize(self.claims.len(), ClaimStat::default());
        let (n, nc, nf) = (self.people.len() as Vid, self.claims.len() as u16, self.factions.len() as u8);
        if !self.hour.is_finite() { self.hour = 12.0; }
        self.hticks = self.hticks.max(1);
        self.village = ws_types::text::clean(&self.village, limits::NAME_LEN);
        self.player.epithet = ws_types::text::clean(&self.player.epithet, limits::NAME_LEN);
        let ok = |v: Vid| v < n || v == PLAYER || v == NOBODY;
        let personas = data::data().personas.len() as u16;
        for p in &mut self.people {
            p.name = ws_types::text::clean(&p.name, limits::NAME_LEN); p.first = ws_types::text::clean(&p.first, limits::NAME_LEN); p.bio = ws_types::text::clean(&p.bio, limits::LORE_LEN);
            p.beliefs.retain(|b| b.claim < nc && ok(b.src)); p.rel.retain(|r| r.other < n || r.other == PLAYER); p.mem.retain(|m| (m.claim < nc || m.claim == NO_CLAIM) && ok(m.src));
            for b in p.beliefs.iter_mut() { b.conf = b.conf.min(100); } for t in &mut p.traits { *t = (*t).min(100); } for x in &mut p.needs { *x = (*x).min(25_600); }
            if p.clan >= nf { p.clan = 255; }
            if p.faith >= nf { p.faith = 255; }
            if p.eager >= nc { p.eager = NO_CLAIM; }
            if !ok(p.watch) { p.watch = NOBODY; }
            if p.persona >= personas { p.persona = u16::MAX; }
            p.convo.lines.truncate(6); for l in &mut p.convo.lines { l.1 = ws_types::text::clean(&l.1, limits::SAY_LEN); }
            if p.convo.last_claim >= nc { p.convo.last_claim = NO_CLAIM; }
        }
        for c in &mut self.claims { if c.parent >= nc { c.parent = NO_CLAIM; } }
        for f in &mut self.factions { f.tenets.retain(|t| *t < nc); if f.founder >= n { f.founder = 0; }
        if f.sides.0 >= nf || f.sides.1 >= nf { f.sides = (0, 0); if f.kind == FactionKind::Feud { f.alive = false; } } f.name = ws_types::text::clean(&f.name, limits::NAME_LEN); }
        self.gossip.retain(|g| g.claim < nc && ok(g.from) && ok(g.to));
        self.ids = self.people.iter().enumerate().map(|(i, p)| (p.id, i as Vid)).collect(); self.ids.sort_unstable(); self.ids.dedup_by_key(|x| x.0);
        if self.poke.is_some_and(|v| v >= n) { self.poke = None; }
        if self.copy_job.is_some_and(|c| c.0 >= n) { self.copy_job = None; }
        if self.first_word.as_ref().is_some_and(|c| c.0 >= n) { self.first_word = None; }
        self.roads.truncate(250); let nr = self.roads.len(); self.links.retain(|l| (l.0 as usize) < nr && (l.1 as usize) < nr); self.links.truncate(1000); self.river.truncate(16); self.bridges.truncate(4);
        self.works.queue.truncate(works::QUEUE_CAP); self.works.torches = self.works.torches.min(works::TORCH_CAP); self.works.flowers = self.works.flowers.min(works::FLOWER_CAP);
        self.echo.validate(n);
        for p in &mut self.people { if !ok(p.grief.1) { p.grief = Default::default(); } p.green = p.green.min(90); }
        self.setup.clear(); self.cache = Cache::default();
    }
}

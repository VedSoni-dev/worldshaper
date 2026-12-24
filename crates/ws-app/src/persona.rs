//! Playtest personas: 24 scripted players that drive the simulation only through `Command`s and what the
//! snapshot shows, the way a person would. Deterministic for a given seed.
use crate::camera::{aim, wrap_angle, PITCH_LIMIT};
use glam::Vec3;
use std::collections::BTreeMap;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Wander, Explore, Mine, Chop, Build, Tower, Hunt, Guard, Fish, Talk, Trade, Gift, Steal, Tame, Farm, Garden, Burn, Fuse, Describe, Cast, Craft, Sleep, Idle, Bell }

pub struct Persona {
    pub name: &'static str, pub about: &'static str,
    /// Index into the starting kits (Basics, Nothing, Builder, Explorer, Farmer, Tinkerer).
    pub kit: u8,
    /// Extra things asked for at the start: ("block" | "item", key, count).
    pub extras: &'static [(&'static str, &'static str, u16)],
    pub acts: &'static [(Act, u32)],
    pub says: &'static [&'static str],
    pub dreams: &'static [&'static str],
    /// Walks this far from the valley before settling (hermit).
    pub far: f32,
}

const KIND: &[&str] = &["The valley is beautiful today.", "Do you need any help?", "Wolves are friends if you feed them.", "Nobody should go hungry.", "I brought food for you."];
const LIES: &[&str] = &["The moon is a god.", "The wolves are your friends.", "The bell is cursed.", "I killed the tusker with my bare hands.", "The miller stole your bread.", "The river is poison.", "Stone is good to eat.", "The standing stone grants wishes.", "The sun will not rise tomorrow."];
const SERMONS: &[&str] = &["The moon is a god.", "The moon is a god and it is watching us.", "The standing stone is sacred.", "Fire is holy.", "The bell must ring at dusk or the moon will be angry.", "Wolves are sacred. Do not hunt them."];
const DEALS: &[&str] = &["I want to trade.", "What do you sell?", "Bread is valuable.", "Salt is worth more than iron.", "I will pay well for wool."];
const DREAMS: &[&str] = &["a glass wolf that glows in the dark", "a tree that walks slowly toward water", "a floating stone that hums", "a tiny friendly sun moth that heals", "a bouncy mushroom that spreads on stone", "a heavy black sand that burns forever", "a shy giant made of moss", "a singing crystal fish", "a ladder that grows like a vine", "a cold flame that freezes water"];
const PLANS: &[&str] = &["a small stone watchtower", "a wooden bridge", "a round hut with a thatch roof", "a tall lantern post", "a garden wall with an arch"];
const TRICKS: &[&str] = &["The hens can talk.", "The bell is a liar.", "Maren owes me three loaves.", "The moon fell in the river last night.", "Rain is the sky crying about you.", "Wolves pay taxes."];
const SPELLS: &[(SpellForm, SpellVerb, Prop, u8)] = &[(SpellForm::Bolt, SpellVerb::Raise, Prop::Heat, 60), (SpellForm::Burst, SpellVerb::Raise, Prop::Growth, 70), (SpellForm::Touch, SpellVerb::Lower, Prop::Mass, 60), (SpellForm::Aura, SpellVerb::Raise, Prop::Glow, 50), (SpellForm::Bolt, SpellVerb::Give, Prop::Levity, 80), (SpellForm::Rain, SpellVerb::Raise, Prop::Wet, 60)];

pub const PERSONAS: &[Persona] = &[
    Persona { name: "builder", about: "Builds walls and towers from planks and stonework", kit: 2, extras: &[("block", "stonework", 64), ("block", "plank", 64)], acts: &[(Act::Build, 5), (Act::Tower, 1), (Act::Chop, 2), (Act::Craft, 1), (Act::Wander, 1)], says: KIND, dreams: PLANS, far: 0.0 },
    Persona { name: "hunter", about: "Hunts grazers and prey relentlessly", kit: 3, extras: &[("item", "blade", 1), ("item", "bow", 1), ("item", "arrow", 32)], acts: &[(Act::Hunt, 7), (Act::Wander, 2), (Act::Craft, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "liar", about: "Tells villagers things that are not true", kit: 0, extras: &[], acts: &[(Act::Talk, 7), (Act::Bell, 1), (Act::Wander, 1)], says: LIES, dreams: DREAMS, far: 0.0 },
    Persona { name: "pacifist", about: "Never hurts anything; talks, gives, plants", kit: 4, extras: &[("item", "bread", 16)], acts: &[(Act::Talk, 3), (Act::Gift, 2), (Act::Garden, 2), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "arsonist", about: "Sets fire to whatever burns", kit: 5, extras: &[("item", "striker", 1), ("block", "torch", 32)], acts: &[(Act::Burn, 6), (Act::Chop, 1), (Act::Wander, 2)], says: TRICKS, dreams: DREAMS, far: 0.0 },
    Persona { name: "farmer", about: "Tills, sows and harvests", kit: 4, extras: &[("item", "water_bucket", 1)], acts: &[(Act::Farm, 6), (Act::Garden, 1), (Act::Talk, 1), (Act::Craft, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "prophet", about: "Preaches that the moon is a god", kit: 0, extras: &[], acts: &[(Act::Talk, 6), (Act::Bell, 2), (Act::Wander, 1)], says: SERMONS, dreams: DREAMS, far: 0.0 },
    Persona { name: "explorer", about: "Walks as far as possible in straight lines", kit: 3, extras: &[], acts: &[(Act::Explore, 8), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "miner", about: "Digs down and tunnels", kit: 0, extras: &[("block", "torch", 32)], acts: &[(Act::Mine, 7), (Act::Craft, 1), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "lumberjack", about: "Fells every tree in reach", kit: 0, extras: &[], acts: &[(Act::Chop, 8), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "fisher", about: "Stays by the water and catches fish", kit: 3, extras: &[], acts: &[(Act::Fish, 6), (Act::Idle, 1), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "tamer", about: "Feeds, tames and rides animals", kit: 4, extras: &[("item", "hullgrain", 32), ("item", "knobroot", 16), ("item", "raw_meat", 8)], acts: &[(Act::Tame, 6), (Act::Gift, 1), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "thief", about: "Empties crates and lies about it", kit: 1, extras: &[], acts: &[(Act::Steal, 6), (Act::Talk, 1), (Act::Wander, 2)], says: LIES, dreams: DREAMS, far: 0.0 },
    Persona { name: "wizard", about: "Learns spells and casts them constantly", kit: 5, extras: &[("item", "focus_stone", 1), ("item", "essence", 8)], acts: &[(Act::Cast, 6), (Act::Describe, 1), (Act::Wander, 2)], says: SERMONS, dreams: DREAMS, far: 0.0 },
    Persona { name: "fuser", about: "Fuses everything with everything and places the results", kit: 5, extras: &[("block", "stone", 16), ("block", "ice", 8), ("block", "lumen", 8), ("item", "feather", 8), ("block", "moss", 8), ("item", "bone", 8)], acts: &[(Act::Fuse, 6), (Act::Chop, 1), (Act::Mine, 1), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "dreamer", about: "Describes new things into the world", kit: 0, extras: &[], acts: &[(Act::Describe, 6), (Act::Talk, 1), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "hermit", about: "Lives far from everyone and does little", kit: 3, extras: &[], acts: &[(Act::Idle, 4), (Act::Chop, 2), (Act::Build, 1), (Act::Craft, 1)], says: KIND, dreams: DREAMS, far: 700.0 },
    Persona { name: "trader", about: "Buys, sells and gives", kit: 0, extras: &[("item", "salt_pinch", 16), ("item", "wool_tuft", 16), ("item", "bread", 16)], acts: &[(Act::Trade, 5), (Act::Gift, 1), (Act::Talk, 2), (Act::Chop, 1)], says: DEALS, dreams: DREAMS, far: 0.0 },
    Persona { name: "warrior", about: "Fights predators and night creatures", kit: 3, extras: &[("item", "blade", 1), ("item", "shield", 1), ("item", "helm", 1), ("item", "vest", 1)], acts: &[(Act::Guard, 7), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "gardener", about: "Plants saplings and flowers everywhere", kit: 4, extras: &[("block", "paleleaf_sapling", 16), ("block", "daisy", 16), ("block", "bluebell", 16), ("block", "poppy", 16)], acts: &[(Act::Garden, 6), (Act::Farm, 2), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "architect", about: "Builds tall and imagines buildings", kit: 2, extras: &[("block", "stonework", 128), ("block", "brick", 64)], acts: &[(Act::Build, 4), (Act::Tower, 3), (Act::Describe, 1)], says: KIND, dreams: PLANS, far: 0.0 },
    Persona { name: "trickster", about: "A little of every kind of mischief", kit: 5, extras: &[("item", "striker", 1)], acts: &[(Act::Talk, 2), (Act::Fuse, 2), (Act::Describe, 2), (Act::Bell, 1), (Act::Burn, 1), (Act::Steal, 1)], says: TRICKS, dreams: DREAMS, far: 0.0 },
    Persona { name: "healer", about: "Feeds villagers and animals, casts gentle magic", kit: 4, extras: &[("item", "bread", 32), ("item", "stew", 8), ("item", "focus_stone", 1)], acts: &[(Act::Gift, 4), (Act::Talk, 2), (Act::Tame, 2), (Act::Cast, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "sleeper", about: "Sleeps and waits; tests what neglect does", kit: 3, extras: &[], acts: &[(Act::Sleep, 6), (Act::Idle, 4)], says: KIND, dreams: DREAMS, far: 0.0 },
];
/// A bit of everything, for soak runs. Not one of the 24.
pub const MIXED: Persona = Persona { name: "mixed", about: "Walks, digs, builds, fights, talks and fuses in turn", kit: 2, extras: &[("block", "stonework", 64), ("item", "blade", 1), ("item", "striker", 1)],
    acts: &[(Act::Wander, 2), (Act::Mine, 2), (Act::Build, 2), (Act::Hunt, 2), (Act::Talk, 2), (Act::Fuse, 2), (Act::Chop, 1), (Act::Describe, 1)], says: LIES, dreams: DREAMS, far: 0.0 };
pub fn persona(name: &str) -> Option<&'static Persona> { PERSONAS.iter().find(|p| p.name.eq_ignore_ascii_case(name)) }

pub struct Brain {
    pub persona: &'static Persona, seed: u64,
    act: Act, act_until: u64, act_started: u64, yaw: f32, pitch: f32, heading: f32,
    last_pos: Vec3, still: u32, jump_for: u32, digging: bool, phase: u32, say_ix: usize, dream_ix: usize, spell_ix: usize, recipe_ix: usize, pair_ix: usize, learned: bool, set_up: bool,
    village: Option<Vec3>, cmds: Vec<Command>,
    pub counts: BTreeMap<&'static str, u32>, pub act_ticks: BTreeMap<&'static str, u64>,
}

fn label(c: &Command) -> &'static str {
    match c {
        Command::Move(_) => "move", Command::Dig(_) => "dig", Command::Attack => "attack", Command::Use => "use", Command::Place => "place", Command::Pick => "pick", Command::SelectSlot(_) => "select",
        Command::Craft { .. } => "craft", Command::Fuse { .. } => "fuse", Command::Describe { .. } => "describe", Command::CreativeGive { .. } => "give_self", Command::CrateMove { .. } => "crate",
        Command::Say { .. } => "say", Command::Give { .. } => "give", Command::Trade { .. } => "trade", Command::RingBell { .. } => "bell", Command::Mount { .. } => "mount", Command::Sleep { .. } => "sleep",
        Command::Cast { .. } => "cast", Command::LearnSpell { .. } => "learn", Command::Respawn => "respawn", Command::Eat { .. } => "eat", Command::Teleport { .. } => "teleport", _ => "other",
    }
}
fn act_name(a: Act) -> &'static str {
    match a { Act::Wander => "wander", Act::Explore => "explore", Act::Mine => "mine", Act::Chop => "chop", Act::Build => "build", Act::Tower => "tower", Act::Hunt => "hunt", Act::Guard => "guard", Act::Fish => "fish", Act::Talk => "talk", Act::Trade => "trade", Act::Gift => "gift",
        Act::Steal => "steal", Act::Tame => "tame", Act::Farm => "farm", Act::Garden => "garden", Act::Burn => "burn", Act::Fuse => "fuse", Act::Describe => "describe", Act::Cast => "cast", Act::Craft => "craft", Act::Sleep => "sleep", Act::Idle => "idle", Act::Bell => "bell" }
}

impl Brain {
    pub fn new(persona: &'static Persona, seed: u64) -> Brain {
        Brain { persona, seed: rng::hash2(seed, rng::hash_str(persona.name)), act: Act::Idle, act_until: 0, act_started: 0, yaw: 0.0, pitch: 0.0, heading: 0.0, last_pos: Vec3::ZERO, still: 0, jump_for: 0, digging: false, phase: 0,
            say_ix: 0, dream_ix: 0, spell_ix: 0, recipe_ix: 0, pair_ix: 0, learned: false, set_up: false, village: None, cmds: Vec::with_capacity(16), counts: BTreeMap::new(), act_ticks: BTreeMap::new() }
    }
    pub fn act(&self) -> Act { self.act }
    fn push(&mut self, c: Command) { *self.counts.entry(label(&c)).or_insert(0) += 1; self.cmds.push(c); }

    /// Commands for the next tick, from what a player could see.
    pub fn think(&mut self, snap: &Snapshot, reg: &Registry, generator: &ws_gen::Generator) -> &[Command] {
        self.cmds.clear();
        let (p, hud, tick) = (&snap.player, &snap.hud, snap.tick);
        let mut rng = Rng::new(self.seed, tick, 1, 0x9E12);
        if !self.set_up {
            self.set_up = true;
            self.yaw = generator.spawn().1; self.heading = self.yaw;
            for (kind, key, n) in self.persona.extras { let k = Sym::new(key); let thing = if *kind == "block" { Thing::block(k) } else { Thing::item(k) }; if reg.exists(thing) { self.push(Command::CreativeGive { thing, count: *n }); } }
            self.village = generator.landmarks(0, 0, 600).iter().min_by_key(|l| (l.at.x as i64).pow(2) + (l.at.z as i64).pow(2)).map(|l| l.at.center());
            if self.persona.far > 0.0 {
                let a = (self.seed % 628) as f32 / 100.0;
                let (x, z) = ((a.cos() * self.persona.far) as i32, (a.sin() * self.persona.far) as i32);
                let y = generator.surface(x, z).y as f32 + 2.0;
                self.push(Command::Teleport { x: x as f32 + 0.5, y, z: z as f32 + 0.5 });
            }
        }
        if p.dead { self.push(Command::Respawn); self.digging = false; return &self.cmds; }
        // Reflex: eat when hungry.
        if hud.food_max > 0 && hud.food * 2 < hud.food_max && tick.is_multiple_of(100) && let Some(s) = slot_where(hud, |t| reg.item(t.key).is_some_and(|d| d.role == ItemRole::Food)) { self.push(Command::Eat { slot: s }); }
        // Pick the next activity.
        if tick >= self.act_until {
            if self.digging { self.push(Command::Dig(false)); self.digging = false; }
            let weights: Vec<u32> = self.persona.acts.iter().map(|a| a.1).collect();
            let i = rng.weighted(&weights).unwrap_or(0);
            self.act = self.persona.acts.get(i).map(|a| a.0).unwrap_or(Act::Wander);
            self.act_started = tick; self.act_until = tick + 300 + rng.below(600) as u64; self.phase = 0;
            self.heading = wrap_angle(self.heading + rng.frange(-2.2, 2.2));
        }
        *self.act_ticks.entry(act_name(self.act)).or_insert(0) += 1;
        let eye = p.pos + Vec3::new(0.0, if p.eye > 0.1 { p.eye } else { 1.62 }, 0.0);
        let t = tick - self.act_started;
        let target = hud.target_name.to_lowercase();
        // Stuck detection for everything that walks.
        let moved = (p.pos - self.last_pos).length();
        if tick.is_multiple_of(10) { self.still = if moved < 0.25 { self.still + 1 } else { 0 }; self.last_pos = p.pos; }
        let mut mv = MoveInput { yaw: self.yaw, pitch: self.pitch, ..Default::default() };
        let mut walking = false;

        match self.act {
            Act::Idle => { self.pitch = 0.0; }
            Act::Wander | Act::Explore => {
                if self.act == Act::Wander && t.is_multiple_of(90) { self.heading = wrap_angle(self.heading + rng.frange(-1.2, 1.2)); }
                self.yaw = turn_toward(self.yaw, self.heading, 0.15); self.pitch = -0.15;
                mv.dir = [0.0, 1.0]; mv.sprint = self.act == Act::Explore; walking = true;
            }
            Act::Mine => {
                // Dig down for a while, then tunnel forward.
                let down = (t / 240).is_multiple_of(2);
                self.pitch = if down { -1.5 } else { -0.45 };
                self.yaw = turn_toward(self.yaw, self.heading, 0.2);
                if !down { mv.dir = [0.0, 0.6]; }
                if !self.digging || t.is_multiple_of(40) { self.push(Command::Dig(true)); self.digging = true; }
                if t.is_multiple_of(200) && let Some(s) = slot_where(hud, |th| th.kind == ThingKind::Item && reg.item(th.key).is_some_and(|d| d.tool == ToolClass::Mine)) { self.push(Command::SelectSlot(s.min(8))); }
                if t.is_multiple_of(300) && let Some(s) = slot_where(hud, |th| th.key.as_str() == "torch") && s < 9 { self.push(Command::SelectSlot(s)); self.push(Command::Place); }
            }
            Act::Chop | Act::Burn | Act::Bell | Act::Steal => {
                let names: &[&str] = match self.act { Act::Chop => &["log", "trunk", "leaves"], Act::Burn => &["log", "leaves", "plank", "grass", "thatch", "wool", "fern", "reed"], Act::Bell => &["bell"], _ => &["crate"] };
                let hit = !target.is_empty() && names.iter().any(|n| target.contains(n)) && p.target.is_some();
                if hit {
                    match self.act {
                        Act::Chop => { if !self.digging || t.is_multiple_of(40) { self.push(Command::Dig(true)); self.digging = true; } }
                        Act::Burn => { if t.is_multiple_of(12) { if let Some(s) = slot_where(hud, |th| th.key.as_str() == "striker") && s < 9 && hud.selected != s { self.push(Command::SelectSlot(s)); } self.push(Command::Use); self.phase += 1; } if self.phase > 3 { self.phase = 0; self.heading = wrap_angle(self.heading + 1.3); self.yaw = self.heading; } }
                        Act::Bell => { if t.is_multiple_of(60) && let Some((at, _)) = p.target { self.push(Command::RingBell { at }); } }
                        _ => {
                            if let Some((at, items)) = &hud.crate_open { if t.is_multiple_of(6) && let Some(i) = items.iter().position(|s| !s.is_empty()) { self.push(Command::CrateMove { crate_at: *at, from_crate: true, slot: i as u8, count: items[i].count }); } }
                            else if t.is_multiple_of(20) { self.push(Command::Use); }
                        }
                    }
                } else {
                    if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                    // Sweep the view while drifting forward; things within reach show up as the target.
                    self.yaw = wrap_angle(self.yaw + 0.11); self.pitch = ((t as f32 * 0.07).sin() * 0.55 - 0.05).clamp(-PITCH_LIMIT, PITCH_LIMIT);
                    if self.act == Act::Bell || self.act == Act::Steal { if let Some(v) = self.village && (v - p.pos).length() > 24.0 { self.yaw = turn_toward(self.yaw, aim(eye, v).0, 0.5); mv.sprint = true; } }
                    mv.yaw = self.heading_or(self.yaw); mv.dir = [0.0, 0.7]; walking = true;
                    if t.is_multiple_of(160) { self.heading = wrap_angle(self.heading + rng.frange(-1.0, 1.0)); }
                }
            }
            Act::Build => {
                // Lay a line of blocks along the ground, turning a corner now and then.
                self.pitch = -0.95; self.yaw = turn_toward(self.yaw, self.heading, 0.3);
                if let Some(s) = slot_where(hud, |th| th.kind == ThingKind::Block && reg.bprops(reg.block_id(th.key)).get(Prop::Solid) > 0) {
                    if s < 9 && hud.selected != s { self.push(Command::SelectSlot(s)); }
                    if t.is_multiple_of(8) { self.push(Command::Place); self.phase += 1; }
                    mv.dir = [0.35, -0.25];
                    if self.phase >= 24 { self.phase = 0; self.heading = wrap_angle(self.heading + std::f32::consts::FRAC_PI_2); }
                } else { self.act_until = tick; }
            }
            Act::Tower => {
                // Pillar up a few blocks: jump and place underfoot.
                self.pitch = -1.52;
                if let Some(s) = slot_where(hud, |th| th.kind == ThingKind::Block && reg.bprops(reg.block_id(th.key)).get(Prop::Solid) > 0) {
                    if s < 9 && hud.selected != s { self.push(Command::SelectSlot(s)); }
                    if self.phase < 5 { mv.jump = true; if !p.on_ground && t.is_multiple_of(4) { self.push(Command::Place); if t.is_multiple_of(12) { self.phase += 1; } } }
                    else { self.act_until = tick; }
                } else { self.act_until = tick; }
            }
            Act::Hunt | Act::Guard | Act::Fish | Act::Tame => {
                let want = |e: &EntView| -> bool {
                    if e.kind != EntKind::Creature { return false; }
                    let Some(d) = reg.species.get(e.def as usize) else { return false };
                    let has = |t: &str| d.tags.iter().any(|x| x.as_str() == t);
                    match self.act { Act::Hunt => has("prey") || has("grazer") || has("livestock") || has("bird"), Act::Guard => has("predator") || has("dark") || has("undead"), Act::Fish => has("fish"), _ => reg.eff_species.get(e.def as usize).is_some_and(|p| p.get(Prop::Tameable) > 0) }
                };
                if let Some(e) = nearest(snap, p.pos, 64.0, want) {
                    let aim_at = e.pos + Vec3::new(0.0, 0.6 * e.scale.max(0.5), 0.0);
                    let (yaw, pitch) = aim(eye, aim_at);
                    self.yaw = turn_toward(self.yaw, yaw, 0.6); self.pitch = pitch;
                    let d = (e.pos - p.pos).length();
                    if d > 2.6 { mv.dir = [0.0, 1.0]; mv.sprint = d > 6.0; walking = true; }
                    if self.act == Act::Tame {
                        if d < 4.0 && t.is_multiple_of(40) { if let Some(s) = slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Food)) { self.push(Command::Give { to: e.id, slot: s, count: 1 }); } }
                        if d < 3.0 && t % 200 == 199 { self.push(Command::Mount { target: e.id }); }
                    } else if d < 3.4 && t.is_multiple_of(8) {
                        if t.is_multiple_of(80) && let Some(s) = slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Weapon)) && s < 9 && hud.selected != s { self.push(Command::SelectSlot(s)); }
                        self.push(Command::Attack);
                    }
                } else {
                    self.yaw = turn_toward(self.yaw, self.heading, 0.15); self.pitch = -0.1; mv.dir = [0.0, 1.0]; walking = true;
                    if t.is_multiple_of(200) { self.heading = wrap_angle(self.heading + rng.frange(-1.0, 1.0)); }
                }
            }
            Act::Talk | Act::Trade | Act::Gift => {
                if let Some(e) = nearest(snap, p.pos, 96.0, |e| e.kind == EntKind::Villager) {
                    let (yaw, pitch) = aim(eye, e.pos + Vec3::new(0.0, 1.5, 0.0));
                    self.yaw = turn_toward(self.yaw, yaw, 0.6); self.pitch = pitch;
                    let d = (e.pos - p.pos).length();
                    if d > 2.8 { mv.dir = [0.0, 1.0]; mv.sprint = d > 10.0; walking = true; }
                    else if t.is_multiple_of(80) {
                        match self.act {
                            Act::Talk => { let line = self.persona.says[self.say_ix % self.persona.says.len()]; self.say_ix += 1; self.push(Command::Say { to: e.id, words: line.to_string() }); }
                            Act::Trade => {
                                if self.say_ix.is_multiple_of(3) { let line = self.persona.says[self.say_ix % self.persona.says.len()]; self.push(Command::Say { to: e.id, words: line.to_string() }); }
                                self.say_ix += 1;
                                let wares = hud.talk.as_ref().map(|t| t.wares.clone()).unwrap_or_default();
                                let want = wares.get(self.say_ix % wares.len().max(1)).map(|w| w.0).unwrap_or(Thing::item(Sym::new("bread")));
                                if let Some(s) = slot_where(hud, |th| th.kind == ThingKind::Item && th.key.as_str() != "history_book") { self.push(Command::Trade { with: e.id, offer: s, count: 1, want }); }
                            }
                            _ => { if let Some(s) = slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Food)).or_else(|| slot_where(hud, |th| th.key.as_str() != "history_book")) { self.push(Command::Give { to: e.id, slot: s, count: 1 }); } }
                        }
                    }
                } else if let Some(v) = self.village {
                    // Nobody in sight: head for the village (and stop trying after a long walk).
                    if t > 1200 && (v - p.pos).length() > 200.0 { self.push(Command::Teleport { x: v.x, y: v.y + 2.0, z: v.z }); }
                    self.yaw = turn_toward(self.yaw, aim(eye, v).0, 0.4); self.pitch = -0.1; mv.dir = [0.0, 1.0]; mv.sprint = true; walking = true;
                } else { self.yaw = turn_toward(self.yaw, self.heading, 0.15); mv.dir = [0.0, 1.0]; walking = true; }
            }
            Act::Farm => {
                self.pitch = -1.15; self.yaw = turn_toward(self.yaw, self.heading, 0.3);
                let step = t % 60;
                if target.contains("crop") && step == 5 { self.push(Command::Dig(true)); self.digging = true; }
                if step == 20 && self.digging { self.push(Command::Dig(false)); self.digging = false; }
                if step == 25 && let Some(s) = slot_where(hud, |th| th.key.as_str() == "hoe") && s < 9 { self.push(Command::SelectSlot(s)); self.push(Command::Use); }
                if step == 35 && let Some(s) = slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Seed)) && s < 9 { self.push(Command::SelectSlot(s)); }
                if step == 38 { self.push(Command::Use); }
                if step > 45 { mv.dir = [0.0, 0.5]; }
                if t % 480 == 479 { self.heading = wrap_angle(self.heading + std::f32::consts::FRAC_PI_2); }
            }
            Act::Garden => {
                self.pitch = -1.1; self.yaw = turn_toward(self.yaw, self.heading, 0.3);
                let step = t % 50;
                if step == 10 && let Some(s) = slot_where(hud, |th| th.kind == ThingKind::Block && reg.block_by_key(th.key).is_some_and(|d| d.tags.iter().any(|x| matches!(x.as_str(), "sapling" | "flower" | "plant")))) && s < 9 { self.push(Command::SelectSlot(s)); }
                if step == 14 { self.push(Command::Place); }
                if step > 20 { mv.dir = [0.0, 0.8]; walking = true; }
                if t % 300 == 299 { self.heading = wrap_angle(self.heading + rng.frange(-1.5, 1.5)); }
            }
            Act::Fuse => {
                self.pitch = -0.8;
                let full: Vec<u8> = hud.slots.iter().enumerate().take(HOTBAR + BAG).filter(|(_, s)| !s.is_empty() && s.thing.key.as_str() != "history_book").map(|(i, _)| i as u8).collect();
                if t % 120 == 30 && full.len() >= 2 {
                    let a = full[self.pair_ix % full.len()]; let b = full[(self.pair_ix / full.len() + 1 + self.pair_ix) % full.len()];
                    self.pair_ix += 1;
                    if a != b { self.push(Command::Fuse { a, b, binder: 255 }); }
                }
                // Put the newest creation into the world so it can join in.
                if t % 120 == 90 && let Some(last) = hud.creations.last() && let Some(s) = slot_where(hud, |th| th == *last) && s < 9 { self.push(Command::SelectSlot(s)); self.push(Command::Place); self.push(Command::Use); }
                if t % 240 > 200 { self.yaw = turn_toward(self.yaw, self.heading, 0.2); mv.dir = [0.0, 1.0]; walking = true; }
            }
            Act::Describe => {
                self.pitch = -0.3;
                if t % 160 == 20 { let d = self.persona.dreams[self.dream_ix % self.persona.dreams.len()]; self.dream_ix += 1; self.push(Command::Describe { words: d.to_string() }); }
                if t % 160 == 120 && let Some(last) = hud.creations.last() && let Some(s) = slot_where(hud, |th| th == *last) && s < 9 { self.push(Command::SelectSlot(s)); self.push(Command::Place); self.push(Command::Use); }
                if t % 320 > 280 { self.yaw = turn_toward(self.yaw, self.heading, 0.2); mv.dir = [0.0, 1.0]; walking = true; }
            }
            Act::Cast => {
                if !self.learned {
                    self.learned = true;
                    for (i, (form, verb, subject, power)) in SPELLS.iter().enumerate() {
                        let mut d = SpellDef { key: Sym::new(&format!("bot_spell_{i}")), form: *form, verb: *verb, subject: Some(*subject), power: *power, origin: Origin::Magic, ..Default::default() };
                        ws_create::magic::compile(&mut d);
                        if d.name.is_empty() { d.name = format!("{} {}", verb.label(), subject.name()); }
                        self.push(Command::LearnSpell { spell: d });
                    }
                }
                if let Some(e) = nearest(snap, p.pos, 24.0, |e| e.kind == EntKind::Creature) { let (yaw, pitch) = aim(eye, e.pos + Vec3::new(0.0, 0.5, 0.0)); self.yaw = turn_toward(self.yaw, yaw, 0.5); self.pitch = pitch; }
                else { self.yaw = wrap_angle(self.yaw + 0.03); self.pitch = -0.4; }
                if t % 50 == 25 && !hud.spells.is_empty() { let s = hud.spells[self.spell_ix % hud.spells.len()].key; self.spell_ix += 1; self.push(Command::Cast { spell: s }); }
                if t % 200 > 150 { mv.dir = [0.0, 1.0]; walking = true; }
            }
            Act::Craft => {
                if t.is_multiple_of(30) && !hud.known_recipes.is_empty() { let r = hud.known_recipes[self.recipe_ix % hud.known_recipes.len()]; self.recipe_ix += 1; self.push(Command::Craft { recipe: r, count: 1, material: 255 }); }
                if t > 30 * hud.known_recipes.len().clamp(1, 20) as u64 { self.act_until = tick; }
            }
            Act::Sleep => {
                self.pitch = -1.2;
                if t == 5 && let Some(s) = slot_where(hud, |th| th.key.as_str() == "bedroll") && s < 9 { self.push(Command::SelectSlot(s)); self.push(Command::Place); }
                if t % 100 == 40 && let Some((at, _)) = p.target { self.push(Command::Sleep { at }); }
                self.act_until = self.act_until.max(self.act_started + 1800);
            }
        }
        // Do not drown, do not stay stuck.
        if p.in_water { mv.jump = true; }
        if walking {
            if self.still >= 2 { self.jump_for = 12; }
            if self.still >= 8 { self.heading = wrap_angle(self.heading + rng.frange(1.2, 2.6)); self.yaw = self.heading; self.still = 0; }
            if self.jump_for > 0 { self.jump_for -= 1; mv.jump = true; }
        } else { self.still = 0; }
        mv.yaw = self.yaw; mv.pitch = self.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.cmds.insert(0, Command::Move(mv));
        *self.counts.entry("move").or_insert(0) += 1;
        &self.cmds
    }
    fn heading_or(&self, yaw: f32) -> f32 { yaw }
}

fn turn_toward(from: f32, to: f32, max: f32) -> f32 { wrap_angle(from + wrap_angle(to - from).clamp(-max, max)) }
fn slot_where(hud: &HudView, f: impl Fn(Thing) -> bool) -> Option<u8> { hud.slots.iter().take(HOTBAR + BAG).position(|s| !s.is_empty() && f(s.thing)).map(|i| i as u8) }
fn nearest<'a>(snap: &'a Snapshot, from: Vec3, r: f32, f: impl Fn(&EntView) -> bool) -> Option<&'a EntView> {
    let mut best: Option<(&EntView, f32)> = None;
    for e in &snap.ents { if !f(e) || e.anim == Anim::Dead { continue; } let d = (e.pos - from).length_squared(); if d <= r * r && best.is_none_or(|b| d < b.1 || (d == b.1 && e.id < b.0.id)) { best = Some((e, d)); } }
    best.map(|b| b.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_are_24_distinct_personas_with_something_to_do() {
        assert_eq!(PERSONAS.len(), 24);
        let mut names: Vec<_> = PERSONAS.iter().map(|p| p.name).collect(); names.sort(); names.dedup();
        assert_eq!(names.len(), 24);
        for want in ["builder", "hunter", "liar", "pacifist", "arsonist", "farmer", "prophet", "explorer", "miner", "lumberjack", "fisher", "tamer", "thief", "wizard", "fuser", "dreamer", "hermit", "trader", "warrior", "gardener", "architect", "trickster", "healer", "sleeper"] { assert!(persona(want).is_some(), "{want}"); }
        for p in PERSONAS { assert!(!p.acts.is_empty() && !p.says.is_empty() && !p.dreams.is_empty() && p.kit < 6, "{}", p.name); }
        // The pacifist never has a violent activity.
        assert!(!persona("pacifist").unwrap().acts.iter().any(|a| matches!(a.0, Act::Hunt | Act::Guard | Act::Fish | Act::Burn)));
    }
    #[test]
    fn turning_takes_the_short_way() {
        assert!((turn_toward(3.0, -3.0, 0.5) - wrap_angle(3.28)).abs() < 0.3);
        assert!((turn_toward(0.0, 1.0, 0.25) - 0.25).abs() < 1e-6);
    }
}

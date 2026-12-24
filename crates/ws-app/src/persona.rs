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
    /// Index into the starting kits: 0 a little of everything, 1 nothing, 2 tools and a bedroll.
    pub kit: u8,
    /// What this person brings along: ("block" | "item", key, count). `headless` puts it in the pack; elsewhere it is asked for
    /// with `CreativeGive`, which only a Creative world grants.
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
    Persona { name: "builder", about: "Builds walls and towers from planks and stonework", kit: 2, extras: &[("block", "stonework", 64), ("block", "plank", 64), ("block", "plank", 64), ("item", "bread", 60)], acts: &[(Act::Build, 5), (Act::Tower, 1), (Act::Chop, 2), (Act::Craft, 1), (Act::Wander, 1)], says: KIND, dreams: PLANS, far: 0.0 },
    Persona { name: "hunter", about: "Hunts grazers and prey relentlessly", kit: 2, extras: &[("item", "blade", 1), ("item", "bow", 1), ("item", "arrow", 32), ("item", "bread", 60)], acts: &[(Act::Hunt, 7), (Act::Wander, 2), (Act::Craft, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "liar", about: "Tells villagers things that are not true", kit: 0, extras: &[("item", "bread", 60)], acts: &[(Act::Talk, 7), (Act::Bell, 1), (Act::Wander, 1)], says: LIES, dreams: DREAMS, far: 0.0 },
    Persona { name: "pacifist", about: "Never hurts anything; talks, gives, plants", kit: 2, extras: &[("item", "bread", 64), ("block", "daisy", 32), ("block", "paleleaf_sapling", 8)], acts: &[(Act::Talk, 3), (Act::Gift, 2), (Act::Garden, 2), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "arsonist", about: "Sets fire to whatever burns", kit: 2, extras: &[("item", "striker", 1), ("block", "torch", 32), ("item", "bread", 60)], acts: &[(Act::Burn, 6), (Act::Chop, 1), (Act::Wander, 2)], says: TRICKS, dreams: DREAMS, far: 0.0 },
    Persona { name: "farmer", about: "Tills, sows and harvests", kit: 2, extras: &[("item", "hand_plough", 1), ("item", "hullgrain_seed", 99), ("item", "knobroot_seed", 99), ("item", "gourd_seed", 99), ("item", "water_bucket", 1), ("item", "bread", 60)], acts: &[(Act::Farm, 6), (Act::Garden, 1), (Act::Talk, 1), (Act::Craft, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "prophet", about: "Preaches that the moon is a god", kit: 0, extras: &[("item", "bread", 60)], acts: &[(Act::Talk, 6), (Act::Bell, 2), (Act::Wander, 1)], says: SERMONS, dreams: DREAMS, far: 0.0 },
    Persona { name: "explorer", about: "Walks as far as possible in straight lines", kit: 2, extras: &[("item", "bread", 60)], acts: &[(Act::Explore, 8), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "miner", about: "Digs down and tunnels", kit: 2, extras: &[("block", "torch", 32), ("item", "bread", 60)], acts: &[(Act::Mine, 7), (Act::Craft, 1), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "lumberjack", about: "Fells every tree in reach", kit: 2, extras: &[("item", "bread", 60)], acts: &[(Act::Chop, 8), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "fisher", about: "Stays by the water and catches fish", kit: 2, extras: &[("item", "fish_gig", 1), ("item", "fishing_rod", 1), ("item", "bread", 60)], acts: &[(Act::Fish, 6), (Act::Idle, 1), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "tamer", about: "Feeds, tames and rides animals", kit: 2, extras: &[("item", "hullgrain", 64), ("item", "knobroot", 32), ("item", "raw_meat", 16), ("item", "bread", 60)], acts: &[(Act::Tame, 6), (Act::Gift, 1), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "thief", about: "Empties crates and lies about it", kit: 1, extras: &[("item", "bread", 60)], acts: &[(Act::Steal, 6), (Act::Talk, 1), (Act::Wander, 2)], says: LIES, dreams: DREAMS, far: 0.0 },
    Persona { name: "wizard", about: "Learns spells and casts them constantly", kit: 2, extras: &[("item", "focus_stone", 1), ("item", "essence", 16), ("item", "bread", 60)], acts: &[(Act::Cast, 6), (Act::Describe, 1), (Act::Wander, 2)], says: SERMONS, dreams: DREAMS, far: 0.0 },
    Persona { name: "fuser", about: "Fuses everything with everything and places the results", kit: 2, extras: &[("block", "stone", 16), ("block", "ice", 8), ("block", "lumen", 8), ("item", "feather", 8), ("block", "moss", 8), ("item", "bone", 8), ("item", "bread", 60)], acts: &[(Act::Fuse, 6), (Act::Chop, 1), (Act::Mine, 1), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "dreamer", about: "Describes new things into the world", kit: 0, extras: &[("item", "bread", 60)], acts: &[(Act::Describe, 6), (Act::Talk, 1), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "hermit", about: "Lives far from everyone and does little", kit: 2, extras: &[("item", "bread", 60)], acts: &[(Act::Idle, 4), (Act::Chop, 2), (Act::Build, 1), (Act::Craft, 1)], says: KIND, dreams: DREAMS, far: 700.0 },
    Persona { name: "trader", about: "Buys, sells and gives", kit: 0, extras: &[("item", "salt_pinch", 32), ("item", "wool_tuft", 32), ("item", "bread", 48)], acts: &[(Act::Trade, 5), (Act::Gift, 1), (Act::Talk, 2), (Act::Chop, 1)], says: DEALS, dreams: DREAMS, far: 0.0 },
    Persona { name: "warrior", about: "Fights predators and night creatures", kit: 2, extras: &[("item", "blade", 1), ("item", "shield", 1), ("item", "helm", 1), ("item", "vest", 1), ("item", "bread", 60)], acts: &[(Act::Guard, 7), (Act::Wander, 2)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "gardener", about: "Plants saplings and flowers everywhere", kit: 2, extras: &[("block", "paleleaf_sapling", 48), ("block", "daisy", 48), ("block", "bluebell", 48), ("block", "poppy", 48), ("item", "hand_plough", 1), ("item", "bread", 60)], acts: &[(Act::Garden, 6), (Act::Farm, 2), (Act::Wander, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "architect", about: "Builds tall and imagines buildings", kit: 2, extras: &[("block", "stonework", 64), ("block", "stonework", 64), ("block", "brick", 64), ("block", "plank", 64), ("item", "bread", 60)], acts: &[(Act::Build, 4), (Act::Tower, 3), (Act::Describe, 1)], says: KIND, dreams: PLANS, far: 0.0 },
    Persona { name: "trickster", about: "A little of every kind of mischief", kit: 2, extras: &[("item", "striker", 1), ("item", "bread", 60)], acts: &[(Act::Talk, 2), (Act::Fuse, 2), (Act::Describe, 2), (Act::Bell, 1), (Act::Burn, 1), (Act::Steal, 1)], says: TRICKS, dreams: DREAMS, far: 0.0 },
    Persona { name: "healer", about: "Feeds villagers and animals, casts gentle magic", kit: 2, extras: &[("item", "bread", 64), ("item", "stew", 1), ("item", "poultice", 48), ("item", "focus_stone", 1)], acts: &[(Act::Gift, 4), (Act::Talk, 2), (Act::Tame, 2), (Act::Cast, 1)], says: KIND, dreams: DREAMS, far: 0.0 },
    Persona { name: "sleeper", about: "Sleeps and waits; tests what neglect does", kit: 2, extras: &[("item", "bread", 60)], acts: &[(Act::Sleep, 6), (Act::Idle, 4)], says: KIND, dreams: DREAMS, far: 0.0 },
];
/// A bit of everything, for soak runs. Not one of the 24.
pub const MIXED: Persona = Persona { name: "mixed", about: "Walks, digs, builds, fights, talks and fuses in turn", kit: 2, extras: &[("block", "stonework", 64), ("item", "blade", 1), ("item", "striker", 1)],
    acts: &[(Act::Wander, 2), (Act::Mine, 2), (Act::Build, 2), (Act::Hunt, 2), (Act::Talk, 2), (Act::Fuse, 2), (Act::Chop, 1), (Act::Describe, 1)], says: LIES, dreams: DREAMS, far: 0.0 };
pub fn persona(name: &str) -> Option<&'static Persona> { PERSONAS.iter().find(|p| p.name.eq_ignore_ascii_case(name)) }

/// What a person standing there could see: the block in a cell (air where nothing is loaded).
pub type Eyes<'a> = &'a dyn Fn(BlockPos) -> BlockId;

pub struct Brain {
    pub persona: &'static Persona, seed: u64,
    act: Act, act_until: u64, act_started: u64, yaw: f32, pitch: f32, heading: f32,
    last_pos: Vec3, still: u32, jump_for: u32, digging: bool, phase: u32, say_ix: usize, dream_ix: usize, spell_ix: usize, recipe_ix: usize, pair_ix: usize, learned: bool, set_up: bool, has_kit: bool,
    /// The block this person is walking up to, since when, and the ones given up on or done with.
    goal: Option<BlockPos>, goal_since: u64, done: Vec<BlockPos>, look_again: u64, /** the way round, cell by cell, last first */ path: Vec<BlockPos>, path_for: Option<BlockPos>, /** walking away from something until this tick */ away_until: u64, /** mouth full until this tick */ eat_until: u64, dir4: usize,
    village: Option<Vec3>, cmds: Vec<Command>,
    pub counts: BTreeMap<&'static str, u32>, pub act_ticks: BTreeMap<&'static str, u64>,
}

fn label(c: &Command) -> &'static str {
    match c {
        Command::Move(_) => "move", Command::Dig(_) => "dig", Command::Attack => "attack", Command::Use => "use", Command::Place => "place", Command::Pick => "pick", Command::SelectSlot(_) => "select",
        Command::Craft { .. } => "craft", Command::Fuse { .. } => "fuse", Command::Describe { .. } => "describe", Command::CreativeGive { .. } => "give_self", Command::CrateMove { .. } => "crate",
        Command::Say { .. } => "say", Command::Give { .. } => "give", Command::Trade { .. } => "trade", Command::RingBell { .. } => "bell", Command::Mount { .. } => "mount", Command::Sleep { .. } => "sleep",
        Command::Cast { .. } => "cast", Command::LearnSpell { .. } => "learn", Command::Respawn => "respawn", Command::Eat { .. } => "eat", Command::Teleport { .. } => "teleport", Command::MoveStack { .. } => "sort", _ => "other",
    }
}
fn act_name(a: Act) -> &'static str {
    match a { Act::Wander => "wander", Act::Explore => "explore", Act::Mine => "mine", Act::Chop => "chop", Act::Build => "build", Act::Tower => "tower", Act::Hunt => "hunt", Act::Guard => "guard", Act::Fish => "fish", Act::Talk => "talk", Act::Trade => "trade", Act::Gift => "gift",
        Act::Steal => "steal", Act::Tame => "tame", Act::Farm => "farm", Act::Garden => "garden", Act::Burn => "burn", Act::Fuse => "fuse", Act::Describe => "describe", Act::Cast => "cast", Act::Craft => "craft", Act::Sleep => "sleep", Act::Idle => "idle", Act::Bell => "bell" }
}

impl Brain {
    pub fn new(persona: &'static Persona, seed: u64) -> Brain {
        Brain { persona, seed: rng::hash2(seed, rng::hash_str(persona.name)), act: Act::Idle, act_until: 0, act_started: 0, yaw: 0.0, pitch: 0.0, heading: 0.0, last_pos: Vec3::ZERO, still: 0, jump_for: 0, digging: false, phase: 0,
            say_ix: 0, dream_ix: 0, spell_ix: 0, recipe_ix: 0, pair_ix: 0, learned: false, set_up: false, has_kit: false, goal: None, goal_since: 0, done: Vec::new(), look_again: 0, path: Vec::new(), path_for: None, away_until: 0, eat_until: 0, dir4: 0, village: None, cmds: Vec::with_capacity(16), counts: BTreeMap::new(), act_ticks: BTreeMap::new() }
    }
    pub fn act(&self) -> Act { self.act }
    pub fn doing(&self) -> &'static str { act_name(self.act) }
    /// The things it brings along are in the pack already.
    pub fn packed(&mut self) { self.has_kit = true; }
    fn push(&mut self, c: Command) { *self.counts.entry(label(&c)).or_insert(0) += 1; self.cmds.push(c); }

    /// Take something into the hand. False while it is still on its way up from the bag.
    fn hold(&mut self, hud: &HudView, s: u8) -> bool {
        if (s as usize) < HOTBAR { if hud.selected != s { self.push(Command::SelectSlot(s)); } return true; }
        self.push(Command::MoveStack { from: s, to: 7, count: hud.slots[s as usize].count }); false
    }
    fn hold_where(&mut self, hud: &HudView, f: impl Fn(Thing) -> bool) -> bool { match slot_where(hud, f) { Some(s) => self.hold(hud, s), None => false } }
    fn give_up(&mut self) { self.path.clear(); self.path_for = None; if let Some(g) = self.goal.take() { if self.done.len() >= 48 { self.done.remove(0); } self.done.push(g); } }
    /// The nearest block of a kind, looked for now and then; `want` says how much further than its distance it feels.
    /// Remembers what was already dealt with.
    fn seek(&mut self, tick: u64, from: BlockPos, eyes: Eyes, reg: &Registry, r: i32, down: i32, up: i32, want: impl Fn(&BlockDef, BlockPos) -> Option<i64>) -> Option<BlockPos> {
        if let Some(g) = self.goal { let d = reg.block(eyes(g)); if want(d, g).is_some() { if tick - self.goal_since < 500 { return Some(g); } self.give_up(); } else { self.goal = None; } }
        if tick < self.look_again { return None; }
        let mut best: Option<(i64, BlockPos)> = None;
        for dy in -down..=up { for dx in -r..=r { for dz in -r..=r {
            let q = from.offset(dx, dy, dz); let b = eyes(q); if b.is_air() { continue; }
            let d2 = (dx * dx + dz * dz + dy * dy * 4) as i64; if best.is_some_and(|x| x.0 <= d2) { continue; }
            let Some(more) = want(reg.block(b), q) else { continue }; if best.is_some_and(|x| x.0 <= d2 + more) || self.done.contains(&q) { continue; }
            best = Some((d2 + more, q));
        } } }
        self.look_again = tick + if best.is_some() { 10 } else { 60 };
        self.goal = best.map(|b| b.1); self.goal_since = tick; self.goal
    }
    /// A way round the walls, through doors and up single steps, to somewhere `at` is in reach.
    fn find_way(&mut self, feet: BlockPos, at: BlockPos, eyes: Eyes, reg: &Registry) {
        self.path.clear(); self.path_for = Some(at);
        let free = |q: BlockPos| { let b = eyes(q); b.is_air() || reg.block(b).role == BlockRole::Door || (reg.bprops(b).get(Prop::Solid) < 50 && !reg.bprops(b).has(Prop::Fluid)) };
        let stand = |q: BlockPos| free(q) && free(q.up()) && !free(q.down());
        let mut from: BTreeMap<BlockPos, BlockPos> = BTreeMap::new(); let mut queue = std::collections::VecDeque::from([feet]); from.insert(feet, feet);
        while let Some(c) = queue.pop_front() {
            if (c.center() + Vec3::Y - at.center()).length() < 2.6 { let mut q = c; while q != feet { self.path.push(q); q = from[&q]; } return; }
            if from.len() > 3000 { return; }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { for dy in [0, 1, -1, -2, -3] {
                let q = c.offset(dx, dy, dz); if (dy == 1 && !free(c.offset(0, 2, 0))) || (dy < 0 && !(1..=-dy).all(|k| free(c.offset(dx, 1 - k, dz)) && free(c.offset(dx, 1, dz)))) { continue; }
                if stand(q) { if q.dist2(feet) < 40 * 40 && !from.contains_key(&q) { from.insert(q, c); queue.push_back(q); } break; }
            } }
        }
    }
    /// Walk to a block, round whatever stands in between. True when it is in reach.
    #[allow(clippy::too_many_arguments)]
    fn reach(&mut self, tick: u64, p: &PlayerView, eye: Vec3, g: BlockPos, at: Vec3, reach: f32, eyes: Eyes, reg: &Registry, mv: &mut MoveInput, walking: &mut bool) -> bool {
        let feet = BlockPos::from_vec(p.pos + Vec3::new(0.0, 0.05, 0.0));
        if (at - eye).length() <= reach && p.target.is_none_or(|t| t.0 == g || t.0.dist2(g) <= 2) { self.path.clear(); return self.approach(eye, at, reach, mv, walking); }
        let inside = matches!(self.act, Act::Steal | Act::Bell | Act::Sleep);
        if self.path_for != Some(g) && g.dist2(feet) < 34 * 34 && (inside || self.still >= 3 || (at - eye).length() <= reach) {
            self.still = 0; self.find_way(feet, g, eyes, reg);
            // no way in from here: another one, or the same one later from somewhere else
            if inside && self.path.is_empty() { self.give_up(); return false; }
        }
        while self.path.last().is_some_and(|q| q.x == feet.x && q.z == feet.z && (q.y - feet.y).abs() <= 1) { self.path.pop(); }
        if let Some(&q) = self.path.last() {
            if q.dist2(feet) > 9 { self.path_for = None; self.path.clear(); }
            else {
                let (yaw, _) = aim(eye, q.center()); self.yaw = yaw; self.pitch = -0.2; mv.dir = [0.0, 0.8]; *walking = true;
                // a shut door in the way is opened
                if tick.is_multiple_of(15) && let Some((t, _)) = p.target && self.still >= 1 && reg.block(eyes(t)).role == BlockRole::Door { self.push(Command::Use); }
                return false;
            }
        }
        self.approach(eye, at, reach, mv, walking)
    }
    /// Look at a cell and walk until it is in reach. True when it is.
    fn approach(&mut self, eye: Vec3, at: Vec3, reach: f32, mv: &mut MoveInput, walking: &mut bool) -> bool {
        let (yaw, pitch) = aim(eye, at); self.yaw = turn_toward(self.yaw, yaw, 0.7); self.pitch = pitch;
        let d = at - eye; let flat = (d.x * d.x + d.z * d.z).sqrt();
        if d.length() <= reach { return true; }
        mv.dir = [0.0, 1.0]; mv.sprint = flat > 8.0; *walking = true; false
    }

    /// Commands for the next tick, from what a player could see. Without eyes it feels its way by what is under the crosshair.
    pub fn think(&mut self, snap: &Snapshot, reg: &Registry, generator: &ws_gen::Generator) -> &[Command] { self.think_with(snap, reg, generator, &|_| BlockId::AIR) }
    pub fn think_with(&mut self, snap: &Snapshot, reg: &Registry, generator: &ws_gen::Generator, eyes: Eyes) -> &[Command] {
        self.cmds.clear();
        let (p, hud, tick) = (&snap.player, &snap.hud, snap.tick);
        let mut rng = Rng::new(self.seed, tick, 1, 0x9E12);
        if !self.set_up {
            self.set_up = true;
            self.yaw = generator.spawn().1; self.heading = self.yaw;
            if !self.has_kit { for (kind, key, n) in self.persona.extras { let k = Sym::new(key); let thing = if *kind == "block" { Thing::block(k) } else { Thing::item(k) }; if reg.exists(thing) { self.push(Command::CreativeGive { thing, count: *n }); } } }
            self.village = generator.landmarks(0, 0, 600).iter().min_by_key(|l| if l.key.as_str() == "village" { 0 } else { 1 + (l.at.x as i64).pow(2) + (l.at.z as i64).pow(2) }).map(|l| l.at.center());
            if self.persona.far > 0.0 {
                let a = (self.seed % 628) as f32 / 100.0;
                let (x, z) = ((a.cos() * self.persona.far) as i32, (a.sin() * self.persona.far) as i32);
                let y = generator.surface(x, z).y as f32 + 2.0;
                self.push(Command::Teleport { x: x as f32 + 0.5, y, z: z as f32 + 0.5 });
            }
        }
        if p.dead { self.push(Command::Respawn); self.digging = false; self.goal = None; self.eat_until = 0; return &self.cmds; }
        // Reflex: eat when hungry, and stand still for it. What heals is for when it hurts.
        if tick < self.eat_until { let mv = MoveInput { yaw: self.yaw, pitch: self.pitch, ..Default::default() }; self.cmds.insert(0, Command::Move(mv)); *self.counts.entry("move").or_insert(0) += 1; return &self.cmds; }
        let hurt = hud.hp_max > 0 && hud.hp * 2 < hud.hp_max;
        if tick.is_multiple_of(20) && ((hud.food_max > 0 && hud.food * 100 < hud.food_max * 65) || hurt) {
            let salve = |t: Thing| t.kind == ThingKind::Item && reg.props(t).get(Prop::Healing) > 0; let food = |t: Thing| t.kind == ThingKind::Item && reg.item(t.key).is_some_and(|d| d.role == ItemRole::Food) && reg.props(t).get(Prop::Toxic) == 0;
            if let Some(s) = if hurt { slot_where(hud, salve) } else { None }.or_else(|| if hud.food * 100 < hud.food_max * 90 { slot_where(hud, food) } else { None }) {
                if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                if self.hold(hud, s) { self.push(Command::Eat { slot: s }); self.eat_until = tick + 45; }
                let mv = MoveInput { yaw: self.yaw, pitch: self.pitch, ..Default::default() }; self.cmds.insert(0, Command::Move(mv)); return &self.cmds;
            }
        }
        // Pick the next activity.
        if tick >= self.act_until {
            if self.digging { self.push(Command::Dig(false)); self.digging = false; }
            let weights: Vec<u32> = self.persona.acts.iter().map(|a| a.1).collect();
            let i = rng.weighted(&weights).unwrap_or(0);
            self.act = self.persona.acts.get(i).map(|a| a.0).unwrap_or(Act::Wander);
            self.act_started = tick; self.act_until = tick + 300 + rng.below(600) as u64; self.phase = 0; self.goal = None; self.look_again = 0;
            self.heading = wrap_angle(self.heading + rng.frange(-2.2, 2.2));
        }
        *self.act_ticks.entry(act_name(self.act)).or_insert(0) += 1;
        let eye = p.pos + Vec3::new(0.0, if p.eye > 0.1 { p.eye } else { 1.62 }, 0.0);
        let t = tick - self.act_started;
        // Stuck detection for everything that walks.
        let moved = (p.pos - self.last_pos).length();
        if tick.is_multiple_of(10) { self.still = if moved < 0.25 { self.still + 1 } else { 0 }; self.last_pos = p.pos; }
        let mut mv = MoveInput { yaw: self.yaw, pitch: self.pitch, ..Default::default() };
        let mut walking = false;
        let feet = BlockPos::from_vec(p.pos + Vec3::new(0.0, 0.05, 0.0));
        let seeing = !eyes(feet.offset(0, -1, 0)).is_air() || !eyes(feet.offset(0, -2, 0)).is_air();
        // Something with teeth is close, and this person is hurt or not the fighting kind: away from it.
        let fights = self.persona.acts.iter().any(|a| matches!(a.0, Act::Hunt | Act::Guard));
        if tick.is_multiple_of(10) && (hurt || !fights) && let Some(e) = nearest(snap, p.pos, if hurt { 12.0 } else { 7.0 }, |e| e.kind == EntKind::Creature && reg.eff_species.get(e.def as usize).is_some_and(|d| d.get(Prop::Aggressive) >= 45)) {
            let (yaw, _) = aim(e.pos, p.pos); self.yaw = yaw; self.heading = yaw; self.away_until = tick + 60;
        }
        // Night is for walls and light: whoever has company nearby goes to them, as people do.

        match self.act {
            Act::Idle => { self.pitch = 0.0; }
            Act::Wander | Act::Explore => {
                if self.act == Act::Wander && t.is_multiple_of(90) { self.heading = wrap_angle(self.heading + rng.frange(-1.2, 1.2)); }
                self.yaw = turn_toward(self.yaw, self.heading, 0.15); self.pitch = -0.15;
                mv.dir = [0.0, 1.0]; mv.sprint = self.act == Act::Explore; walking = true;
            }
            _ if tick < self.away_until => { if self.digging { self.push(Command::Dig(false)); self.digging = false; } self.pitch = -0.1; mv.dir = [0.0, 1.0]; mv.sprint = true; walking = true; }
            Act::Mine if seeing => {
                // A stair down to the deep stone, then a gallery. Ore in sight is worth a detour.
                const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)]; let (dx, dz) = DIRS[self.dir4 % 4];
                let hard = |q: BlockPos| { let b = eyes(q); !b.is_air() && reg.bprops(b).get(Prop::Solid) >= 50 }; let wet = |q: BlockPos| reg.bprops(eyes(q)).has(Prop::Fluid);
                let down = p.pos.y > 52.0 && (t / 700) % 3 != 2; let next = feet.offset(dx, 0, dz);
                let ore = (-3..=3).flat_map(|x| (-1..=3).flat_map(move |y| (-3..=3).map(move |z| (x, y, z)))).map(|(x, y, z)| feet.offset(x, y, z)).filter(|q| reg.block(eyes(*q)).tags.iter().any(|t| matches!(t.as_str(), "ore" | "crystal"))).min_by_key(|q| (q.dist2(feet), *q));
                let cells = [next.offset(0, 1, 0), next, if down { next.offset(0, -1, 0) } else { next }, if down { next.offset(0, 2, 0) } else { next }];
                let dig = ore.filter(|q| (q.center() - eye).length() < 4.2).or_else(|| cells.iter().copied().find(|q| hard(*q)));
                if cells.iter().any(|q| wet(*q)) || (self.still >= 8 && dig.is_none()) { self.dir4 += 1; self.still = 0; }
                if let Some(q) = dig {
                    let (yaw, pitch) = aim(eye, q.center()); self.yaw = yaw; self.pitch = pitch;
                    let tool = reg.block(eyes(q)).tool; if t.is_multiple_of(15) { self.hold_where(hud, |th| th.kind == ThingKind::Item && reg.item(th.key).is_some_and(|d| d.tool == tool || (tool == ToolClass::None && d.tool == ToolClass::Mine))); }
                    if !self.digging || t.is_multiple_of(40) { self.push(Command::Dig(true)); self.digging = true; }
                    if self.goal != Some(q) { self.goal = Some(q); self.goal_since = tick; } else if tick - self.goal_since > 300 { self.dir4 += 1; self.goal = None; }
                } else {
                    if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                    if t % 200 < 2 { self.pitch = -0.9; if self.hold_where(hud, |th| th.key.as_str() == "torch") { self.push(Command::Place); } }
                    let (yaw, _) = aim(eye, next.center()); self.yaw = yaw; self.pitch = -0.4; mv.dir = [0.0, 0.8]; walking = true;
                }
            }
            Act::Mine => {
                // Dig down for a while, then tunnel forward.
                let down = (t / 240).is_multiple_of(2);
                self.pitch = if down { -1.5 } else { -0.45 };
                self.yaw = turn_toward(self.yaw, self.heading, 0.2);
                if !down { mv.dir = [0.0, 0.6]; }
                if !self.digging || t.is_multiple_of(40) { self.push(Command::Dig(true)); self.digging = true; }
            }
            Act::Chop | Act::Burn | Act::Bell | Act::Steal => {
                let act = self.act; let tag = |d: &BlockDef, x: &str| d.tags.iter().any(|t| t.as_str() == x);
                let want = move |d: &BlockDef, q: BlockPos| (match act { Act::Chop => tag(d, "trunk"), Act::Burn => d.props.get(Prop::Flammable) >= 25 && !tag(d, "sapling") && eyes(q.up()).is_air(), Act::Bell => d.role == BlockRole::Bell, _ => d.role == BlockRole::Crate }).then_some(0);
                let (r, down, up) = match act { Act::Chop => (22, 4, 6), Act::Burn => (14, 3, 4), _ => (24, 5, 6) };
                match self.seek(tick, feet, eyes, reg, r, down, up, want) {
                    Some(g) => {
                        let at = g.center() + if act == Act::Burn { Vec3::new(0.0, 0.3, 0.0) } else { Vec3::ZERO };
                        if self.reach(tick, p, eye, g, at, 4.0, eyes, reg, &mut mv, &mut walking) {
                            match act {
                                Act::Chop => {
                                    if t.is_multiple_of(15) { self.hold_where(hud, |th| th.kind == ThingKind::Item && reg.item(th.key).is_some_and(|d| d.tool == ToolClass::Chop)); }
                                    if !self.digging || t.is_multiple_of(40) { self.push(Command::Dig(true)); self.digging = true; }
                                }
                                Act::Burn => if t.is_multiple_of(12) && self.hold_where(hud, |th| th.key.as_str() == "striker") { self.push(Command::Use); self.phase += 1; if self.phase >= 3 { self.phase = 0; self.give_up(); self.heading = wrap_angle(self.yaw + std::f32::consts::PI + rng.frange(-0.8, 0.8)); self.yaw = self.heading; self.away_until = tick + 45; } },
                                Act::Bell => if t.is_multiple_of(60) { self.push(Command::RingBell { at: g }); self.goal_since = tick; },
                                _ => match &hud.crate_open {
                                    Some((at, items)) if *at == g => if t.is_multiple_of(6) { match items.iter().position(|s| !s.is_empty()) { Some(i) => self.push(Command::CrateMove { crate_at: *at, from_crate: true, slot: i as u8, count: items[i].count }), None => self.give_up() } },
                                    _ => if t.is_multiple_of(20) { self.push(Command::Use); },
                                },
                            }
                        } else if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                    }
                    None => {
                        if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                        // Nothing of the kind about: the village for bells and crates, otherwise on through the country.
                        let to = if matches!(act, Act::Bell | Act::Steal) { self.village.filter(|v| (*v - p.pos).length() > 24.0) } else { None };
                        self.yaw = turn_toward(self.yaw, to.map(|v| aim(eye, v).0).unwrap_or(self.heading), 0.3); self.pitch = -0.1; mv.dir = [0.0, 1.0]; mv.sprint = true; walking = true;
                        if t.is_multiple_of(160) { self.heading = wrap_angle(self.heading + rng.frange(-0.8, 0.8)); if matches!(act, Act::Bell | Act::Steal) { self.done.clear(); } }
                    }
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
                } else { self.restock(tick, hud, reg); }
            }
            Act::Tower => {
                // Pillar up a few blocks: jump and place underfoot.
                self.pitch = -1.52;
                if let Some(s) = slot_where(hud, |th| th.kind == ThingKind::Block && reg.bprops(reg.block_id(th.key)).get(Prop::Solid) > 0) {
                    if s < 9 && hud.selected != s { self.push(Command::SelectSlot(s)); }
                    if self.phase < 5 { mv.jump = true; if !p.on_ground && t.is_multiple_of(4) { self.push(Command::Place); if t.is_multiple_of(12) { self.phase += 1; } } }
                    else { self.act_until = tick; }
                } else { self.restock(tick, hud, reg); }
            }
            // A rod in the pack: find a bank, stand, and cast. Fish that come close get the gig.
            Act::Fish if slot_where(hud, |th| th.key.as_str() == "fishing_rod").is_some() && nearest(snap, p.pos, 6.0, |e| e.kind == EntKind::Creature && reg.species.get(e.def as usize).is_some_and(|d| d.tags.iter().any(|x| x.as_str() == "fish"))).is_none() => {
                match self.seek(tick, feet, eyes, reg, 24, 6, 2, |d, q| (d.key.as_str() == "water" && eyes(q.up()).is_air()).then_some(0)) {
                    Some(g) => if self.reach(tick, p, eye, g, g.center(), 3.4, eyes, reg, &mut mv, &mut walking) { self.goal_since = tick; if t.is_multiple_of(62) && self.hold_where(hud, |th| th.key.as_str() == "fishing_rod") { self.push(Command::Use); } },
                    None => { self.yaw = turn_toward(self.yaw, self.heading, 0.15); self.pitch = -0.1; mv.dir = [0.0, 1.0]; walking = true; if t.is_multiple_of(200) { self.heading = wrap_angle(self.heading + rng.frange(-1.0, 1.0)); } }
                }
            }
            Act::Hunt | Act::Guard | Act::Fish | Act::Tame => {
                let want = |e: &EntView| -> bool {
                    if e.kind != EntKind::Creature { return false; }
                    let Some(d) = reg.species.get(e.def as usize) else { return false };
                    let has = |t: &str| d.tags.iter().any(|x| x.as_str() == t);
                    match self.act { Act::Hunt => has("prey") || has("grazer") || has("livestock") || has("bird"), Act::Guard => d.props.get(Prop::Aggressive) >= 40 || has("predator") || has("dark") || has("undead"), Act::Fish => has("fish"), _ => reg.eff_species.get(e.def as usize).is_some_and(|p| p.get(Prop::Tameable) > 0) }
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
                        if t.is_multiple_of(80) && let Some(s) = slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Weapon)) { self.hold(hud, s); }
                        self.push(Command::Attack);
                    }
                } else if self.act == Act::Fish && let Some(g) = self.seek(tick, feet, eyes, reg, 24, 6, 2, |d, q| (d.key.as_str() == "water" && eyes(q.up()).is_air()).then_some(0)) {
                    // By the water: walk to it, then along it until something moves.
                    if self.approach(eye, g.center(), 3.0, &mut mv, &mut walking) && t.is_multiple_of(100) { self.give_up(); }
                } else {
                    self.yaw = turn_toward(self.yaw, self.heading, 0.15); self.pitch = -0.1; mv.dir = [0.0, 1.0]; walking = true;
                    if t.is_multiple_of(200) { self.heading = wrap_angle(self.heading + rng.frange(-1.0, 1.0)); }
                }
            }
            Act::Gift if slot_where(hud, |th| th.key.as_str() != "history_book" && !reg.item(th.key).is_some_and(|d| matches!(d.role, ItemRole::Tool | ItemRole::Focus))).is_none() => self.forage(tick, feet, eye, eyes, reg, &mut mv, &mut walking),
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
                                if self.say_ix.is_multiple_of(9) { let line = self.persona.says[self.say_ix % self.persona.says.len()]; self.push(Command::Say { to: e.id, words: line.to_string() }); }
                                self.say_ix += 1;
                                let wares = hud.talk.as_ref().map(|t| t.wares.clone()).unwrap_or_default();
                                let want = wares.get(self.say_ix % wares.len().max(1)).map(|w| w.0).unwrap_or(Thing::item(Sym::new("bread")));
                                let goods: Vec<u8> = hud.slots.iter().take(HOTBAR + BAG).enumerate().filter(|(_, s)| !s.is_empty() && s.thing.kind == ThingKind::Item && s.thing.key.as_str() != "history_book" && s.thing != want).map(|(i, _)| i as u8).collect();
                                if let Some(&s) = goods.get(self.say_ix % goods.len().max(1)) { self.push(Command::Trade { with: e.id, offer: s, count: 1, want }); }
                            }
                            _ => { if let Some(s) = (if t.is_multiple_of(160) { slot_where(hud, |th| th.kind == ThingKind::Item && reg.props(th).get(Prop::Healing) > 0) } else { None }).or_else(|| slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Food))).or_else(|| slot_where(hud, |th| th.key.as_str() != "history_book")) { self.push(Command::Give { to: e.id, slot: s, count: 1 }); } }
                        }
                    }
                } else if let Some(v) = self.village {
                    // Nobody in sight: head for the village (and stop trying after a long walk).
                    if t > 1200 && (v - p.pos).length() > 200.0 { self.push(Command::Teleport { x: v.x, y: v.y + 2.0, z: v.z }); }
                    self.yaw = turn_toward(self.yaw, aim(eye, v).0, 0.4); self.pitch = -0.1; mv.dir = [0.0, 1.0]; mv.sprint = true; walking = true;
                } else { self.yaw = turn_toward(self.yaw, self.heading, 0.15); mv.dir = [0.0, 1.0]; walking = true; }
            }
            Act::Farm => {
                // Ripe first, then bare soil, then new ground.
                let tag = |d: &BlockDef, x: &str| d.tags.iter().any(|t| t.as_str() == x);
                let seed = slot_where(hud, |th| reg.item(th.key).is_some_and(|d| d.role == ItemRole::Seed)); let plough = slot_where(hud, |th| matches!(th.key.as_str(), "hand_plough"));
                let open = |q: BlockPos| eyes(q.up()).is_air();
                let want = |d: &BlockDef, q: BlockPos| if tag(d, "ripe") { Some(0) } else if seed.is_none() || !open(q) { None } else { match d.key.as_str() { "tilled_soil" => Some(16), "meadow_turf" | "loam" => Some(90), _ => None } };
                let found = self.seek(tick, feet, eyes, reg, 12, 3, 3, want);
                if let Some(g) = found {
                    let key = reg.block(eyes(g)); let ripe = tag(key, "ripe"); let soil = key.key.as_str() == "tilled_soil"; let top = if ripe { g.center() } else { g.center() + Vec3::new(0.0, 0.45, 0.0) };
                    if self.approach(eye, top, 3.8, &mut mv, &mut walking) {
                        if ripe { if !self.digging || t.is_multiple_of(20) { self.push(Command::Dig(true)); self.digging = true; } }
                        else { if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                        if t.is_multiple_of(10) {
                            if !soil && plough.is_some() && self.phase < 6 { if self.hold(hud, plough.unwrap_or(0)) { self.push(Command::Use); self.phase += 1; } }
                            else if let Some(s) = seed { self.phase = self.phase.saturating_sub(1); if self.hold(hud, s) { self.push(Command::Use); } if tick - self.goal_since > 60 { self.give_up(); } }
                        } }
                    } else if self.digging { self.push(Command::Dig(false)); self.digging = false; }
                } else { if self.digging { self.push(Command::Dig(false)); self.digging = false; } self.yaw = turn_toward(self.yaw, self.heading, 0.3); self.pitch = -0.3; mv.dir = [0.0, 1.0]; walking = true; if t.is_multiple_of(200) { self.heading = wrap_angle(self.heading + rng.frange(-1.0, 1.0)); } }
            }
            Act::Garden => {
                let plant = |th: Thing| th.kind == ThingKind::Block && reg.block_by_key(th.key).is_some_and(|d| d.tags.iter().any(|x| matches!(x.as_str(), "sapling" | "flower")));
                // Kinds in turn, not all of one first.
                let kinds: Vec<u8> = hud.slots.iter().take(HOTBAR + BAG).enumerate().filter(|(_, s)| !s.is_empty() && plant(s.thing)).map(|(i, _)| i as u8).collect();
                if kinds.is_empty() { self.forage(tick, feet, eye, eyes, reg, &mut mv, &mut walking); }
                else {
                    self.pitch = -0.85; self.yaw = turn_toward(self.yaw, self.heading, 0.3); let step = t % 40;
                    if step == 8 { let s = kinds[self.pair_ix % kinds.len()]; self.pair_ix += 1; self.hold(hud, s); }
                    if step == 14 { self.push(Command::Place); }
                    if step > 18 { mv.dir = [0.0, 0.8]; walking = true; }
                    if t % 300 == 299 { self.heading = wrap_angle(self.heading + rng.frange(-1.5, 1.5)); }
                }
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
                if let Some(g) = self.seek(tick, feet, eyes, reg, 10, 3, 3, |d, _| (d.role == BlockRole::Bed).then_some(0)) { self.goal_since = tick; if self.reach(tick, p, eye, g, g.center(), 3.0, eyes, reg, &mut mv, &mut walking) && t % 100 == 40 { self.push(Command::Sleep { at: g }); } }
                else if t.is_multiple_of(40) { self.pitch = -0.9; if self.hold_where(hud, |th| th.key.as_str() == "bedroll") { self.push(Command::Place); } }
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
    /// Nothing left to give or plant: pick what grows.
    #[allow(clippy::too_many_arguments)]
    fn forage(&mut self, tick: u64, feet: BlockPos, eye: Vec3, eyes: Eyes, reg: &Registry, mv: &mut MoveInput, walking: &mut bool) {
        match self.seek(tick, feet, eyes, reg, 16, 3, 3, |d, _| d.tags.iter().any(|x| matches!(x.as_str(), "flower" | "ripe" | "sapling" | "fungus" | "fruit")).then_some(0)) {
            Some(g) => if self.approach(eye, g.center(), 3.8, mv, walking) { if !self.digging || tick.is_multiple_of(20) { self.push(Command::Dig(true)); self.digging = true; } } else if self.digging { self.push(Command::Dig(false)); self.digging = false; },
            None => { if self.digging { self.push(Command::Dig(false)); self.digging = false; } self.yaw = turn_toward(self.yaw, self.heading, 0.2); self.pitch = -0.2; mv.dir = [0.0, 1.0]; *walking = true; }
        }
    }
    /// Out of things to build with: saw what there is into planks, or go and cut some.
    fn restock(&mut self, tick: u64, hud: &HudView, _reg: &Registry) { if hud.known_recipes.iter().any(|r| r.as_str() == "plank") { self.push(Command::Craft { recipe: Sym::new("plank"), count: 4, material: 255 }); } self.act = Act::Chop; self.act_started = tick; self.act_until = tick + 700; self.goal = None; }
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

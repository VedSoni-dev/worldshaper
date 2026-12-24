//! The sound library: every key becomes a `Patch`, built fresh for each play from a variation number and a little jitter.
use crate::dsp::Xs;
use crate::patch::{Bus, Filt, Filt::*, Layer, Patch, Wave};
use ws_types::{BodyPlan, Mood};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mat { Grass, Soil, Stone, Wood, Sand, Snow, Water, Leaf, Metal, Glass, Cloth, Mud, Ice, Gravel, Crystal, Plant }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Act { Step, Dig, Break, Place, Hit, Land, Slide }
/// What a creature is saying.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Call { #[default] Idle, Alert, Hurt, Attack, Death, /** A cub or chick: higher and shorter. */ Young, /** Slow breath, a snore on big bodies. */ Sleep }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Snd {
    Impact(Act, Mat), Hit, Hurt, Eat, Splash, Bell, Howl, Bird, Chirp, Hum, Shiver, Ripple, FormingStart, FormingEnd, Law, Toast, Page, Click, Hover, Deny, Open, Close,
    Cast, Miscast, Thunder, Rain, Wind, Fire, Explode, Craft, Pickup, Levelup, Voice(u8), Growl, Squeak, Flap,
    Whisper, Omen, Drip, Land, Swim, Death, Heal, Pop, Ignite, Fizz, DoorOpen, DoorClose, Twang, Thunk, Equip, Drop, Heartbeat,
    Cry(BodyPlan, Call), Bleat, Cluck, Moo, Buzz, Hiss, Roar, Purr, Croak, Caw, Hoot, Blip,
    Swing, SwingHeavy, Throw, BowDraw, Armor, Chain, Coin, EatCrunch, EatSoft, EatMeat, Drink, CrateOpen, CrateClose, /** Crafting at a station, `StationKind as u8`. */ Station(u8),
    Dive, Surface, Breath, Gasp, Stomp, Rockfall, Echo, Gust, Leaves, MachineClick, MachineThunk, Lever, Gear, Piston, Spring, Spark, MachineHum,
    Hammer, Anvil, Saw, Sweep, Oven, Laughter, Song, Quill, Seal, SignCreak, Paper, BookOpen, BookClose, Gift, SleepIn, Wake,
    /// verb, element, stage (indices into `extra::VERBS`, `extra::ELEMS`; stage 0 cast, 1 travel, 2 impact)
    Spell(u8, u8, u8),
}

/// Every key with its own recipe. Material keys also accept any other suffix (`dig_deepstone`).
pub const KEYS: &[&str] = &[
    "step_grass", "step_soil", "step_stone", "step_wood", "step_sand", "step_snow", "step_water", "step_leaf", "step_metal", "step_glass", "step_cloth", "step_mud", "step_ice", "step_gravel", "step_crystal", "step_plant",
    "dig_grass", "dig_soil", "dig_stone", "dig_wood", "dig_sand", "dig_snow", "dig_water", "dig_leaf", "dig_metal", "dig_glass", "dig_cloth", "dig_mud", "dig_ice", "dig_gravel", "dig_crystal", "dig_plant",
    "break_grass", "break_soil", "break_stone", "break_wood", "break_sand", "break_snow", "break_water", "break_leaf", "break_metal", "break_glass", "break_cloth", "break_mud", "break_ice", "break_gravel", "break_crystal", "break_plant",
    "place_grass", "place_soil", "place_stone", "place_wood", "place_sand", "place_snow", "place_water", "place_leaf", "place_metal", "place_glass", "place_cloth", "place_mud", "place_ice", "place_gravel", "place_crystal", "place_plant",
    "hit", "hurt", "eat", "splash", "bell", "howl", "bird", "chirp", "hum", "shiver", "ripple", "forming_start", "forming_end", "law", "toast", "page", "click", "hover", "deny", "open", "close",
    "cast", "miscast", "thunder", "rain", "wind", "fire", "explode", "craft", "pickup", "levelup", "voice_low", "voice_mid", "voice_high", "growl", "squeak", "flap",
    "whisper", "omen", "drip", "land", "swim", "death", "heal", "pop", "ignite", "fizz", "door_open", "door_close", "twang", "thunk", "equip", "drop", "heartbeat",
    "bleat", "cluck", "moo", "buzz", "hiss", "roar", "purr", "croak", "caw", "hoot",
    "hit_grass", "hit_soil", "hit_stone", "hit_wood", "hit_sand", "hit_snow", "hit_water", "hit_leaf", "hit_metal", "hit_glass", "hit_cloth", "hit_mud", "hit_ice", "hit_gravel", "hit_crystal", "hit_plant",
    "land_grass", "land_soil", "land_stone", "land_wood", "land_sand", "land_snow", "land_water", "land_leaf", "land_metal", "land_glass", "land_cloth", "land_mud", "land_ice", "land_gravel", "land_crystal", "land_plant",
    "slide_grass", "slide_soil", "slide_stone", "slide_wood", "slide_sand", "slide_snow", "slide_water", "slide_leaf", "slide_metal", "slide_glass", "slide_cloth", "slide_mud", "slide_ice", "slide_gravel", "slide_crystal", "slide_plant",
    "swing", "swing_heavy", "throw", "bow_draw", "armor", "chain", "coin", "eat_crunch", "eat_soft", "eat_meat", "drink", "crate_open", "crate_close",
    "craft_hand", "craft_bench", "craft_hearth", "craft_kiln", "craft_forge", "craft_loom", "craft_resonator",
    "dive", "surface", "breath", "gasp", "stomp", "rockfall", "echo", "gust", "leaves", "machine_click", "machine_thunk", "lever", "gear", "piston", "spring", "spark", "machine_hum",
    "hammer", "anvil", "saw", "sweep", "oven", "laughter", "song", "quill", "seal", "sign_creak", "paper", "book_open", "book_close", "gift", "sleep", "wake",
    "spell_raise", "spell_lower", "spell_give", "spell_steal", "spell_swap", "spell_fix", "spell_call", "spell_send", "spell_turn", "spell_reveal", "spell_bind", "spell_unbind",
    "cry_quadruped", "cry_biped", "cry_bird", "cry_fish", "cry_serpent", "cry_bug", "cry_blob", "cry_ray", "cry_crab", "cry_giant", "cry_person", "cry_wisp",
];

fn mat_of(s: &str) -> Mat {
    const T: &[(&str, Mat)] = &[
        ("gravel", Mat::Gravel), ("rubble", Mat::Gravel), ("grass", Mat::Grass), ("turf", Mat::Grass), ("moss", Mat::Grass),
        ("mud", Mat::Mud), ("bog", Mat::Mud), ("slime", Mat::Mud), ("fung", Mat::Mud), ("mushroom", Mat::Mud), ("flesh", Mat::Mud),
        ("crystal", Mat::Crystal), ("lumen", Mat::Crystal), ("shard", Mat::Crystal), ("keening", Mat::Crystal), ("gem", Mat::Crystal),
        ("glass", Mat::Glass), ("pane", Mat::Glass), ("lantern", Mat::Glass), ("snow", Mat::Snow), ("ice", Mat::Ice), ("frost", Mat::Ice),
        ("sand", Mat::Sand), ("salt", Mat::Sand), ("silt", Mat::Sand), ("ash", Mat::Sand), ("water", Mat::Water), ("liquid", Mat::Water), ("wet", Mat::Water),
        ("metal", Mat::Metal), ("iron", Mat::Metal), ("bell", Mat::Metal), ("forge", Mat::Metal), ("cloth", Mat::Cloth), ("wool", Mat::Cloth), ("web", Mat::Cloth), ("carpet", Mat::Cloth), ("hide", Mat::Cloth),
        ("wood", Mat::Wood), ("plank", Mat::Wood), ("log", Mat::Wood), ("trunk", Mat::Wood), ("crate", Mat::Wood), ("door", Mat::Wood), ("bench", Mat::Wood),
        ("leaf", Mat::Leaf), ("leaves", Mat::Leaf), ("thatch", Mat::Leaf), ("bush", Mat::Leaf), ("plant", Mat::Plant), ("crop", Mat::Plant), ("flower", Mat::Plant), ("reed", Mat::Plant), ("fern", Mat::Plant), ("kelp", Mat::Plant),
        ("stone", Mat::Stone), ("rock", Mat::Stone), ("brick", Mat::Stone), ("chalk", Mat::Stone), ("ore", Mat::Stone), ("chert", Mat::Stone),
        ("soil", Mat::Soil), ("loam", Mat::Soil), ("dirt", Mat::Soil), ("peat", Mat::Soil), ("clay", Mat::Soil), ("earth", Mat::Soil), ("path", Mat::Soil),
    ];
    T.iter().find(|(k, _)| s.contains(k)).map(|x| x.1).unwrap_or(Mat::Soil)
}
fn body_of(s: &str) -> BodyPlan {
    match s { "biped" => BodyPlan::Biped, "bird" => BodyPlan::Bird, "fish" => BodyPlan::Fish, "serpent" => BodyPlan::Serpent, "bug" => BodyPlan::Bug, "blob" => BodyPlan::Blob, "ray" => BodyPlan::Ray,
        "crab" => BodyPlan::Crab, "giant" => BodyPlan::Giant, "person" => BodyPlan::Person, "wisp" => BodyPlan::Wisp, _ => BodyPlan::Quadruped }
}

/// Unknown keys fall back by prefix: `bell_small` is a bell, `dig_anything` digs soil, the rest is a soft blip.
pub fn parse(key: &str) -> Snd {
    for (p, a) in [("step_", Act::Step), ("dig_", Act::Dig), ("break_", Act::Break), ("place_", Act::Place), ("hit_", Act::Hit), ("land_", Act::Land), ("slide_", Act::Slide)] { if let Some(m) = key.strip_prefix(p) { return Snd::Impact(a, mat_of(m)); } }
    if let Some(b) = key.strip_prefix("cry_") {
        let (b, c) = match b.rsplit_once('_') { Some((b, "young")) => (b, Call::Young), Some((b, "sleep")) => (b, Call::Sleep), Some((b, "alert")) => (b, Call::Alert), Some((b, "hurt")) => (b, Call::Hurt), Some((b, "attack")) => (b, Call::Attack), Some((b, "death")) => (b, Call::Death), _ => (b, Call::Idle) };
        return Snd::Cry(body_of(b), c);
    }
    if let Some(rest) = key.strip_prefix("spell_") {
        let mut it = rest.split('_');
        let verb = it.next().unwrap_or("");
        if let Some(v) = crate::extra::VERBS.iter().position(|x| x.label().eq_ignore_ascii_case(verb)) {
            let (mut e, mut st) = (10u8, 0u8);
            for w in it {
                match w { "travel" => st = 1, "impact" => st = 2, "cast" => st = 0,
                    _ => if let Some(i) = ["fire", "frost", "water", "earth", "life", "mind", "light", "storm", "rot", "air", "arcane"].iter().position(|x| *x == w) { e = i as u8; } }
            }
            return Snd::Spell(v as u8, e, st);
        }
    }
    let mut k = key;
    loop {
        let s = match k {
            "step" => Snd::Impact(Act::Step, Mat::Soil), "dig" => Snd::Impact(Act::Dig, Mat::Soil), "break" => Snd::Impact(Act::Break, Mat::Soil), "place" => Snd::Impact(Act::Place, Mat::Soil),
            "hit" => Snd::Hit, "hurt" => Snd::Hurt, "eat" => Snd::Eat, "splash" => Snd::Splash, "bell" => Snd::Bell, "howl" => Snd::Howl, "bird" => Snd::Bird, "chirp" => Snd::Chirp, "hum" => Snd::Hum,
            "shiver" => Snd::Shiver, "ripple" => Snd::Ripple, "forming_start" | "forming" => Snd::FormingStart, "forming_end" => Snd::FormingEnd, "law" => Snd::Law, "toast" => Snd::Toast, "page" => Snd::Page,
            "click" | "press" => Snd::Click, "hover" | "focus" => Snd::Hover, "deny" => Snd::Deny, "open" => Snd::Open, "close" => Snd::Close, "cast" => Snd::Cast, "miscast" => Snd::Miscast,
            "thunder" => Snd::Thunder, "rain" => Snd::Rain, "wind" => Snd::Wind, "fire" => Snd::Fire, "explode" => Snd::Explode, "craft" => Snd::Craft, "pickup" => Snd::Pickup, "levelup" => Snd::Levelup,
            "voice_low" => Snd::Voice(0), "voice_mid" | "voice" => Snd::Voice(1), "voice_high" => Snd::Voice(2), "growl" => Snd::Growl, "squeak" => Snd::Squeak, "flap" => Snd::Flap,
            "whisper" => Snd::Whisper, "omen" => Snd::Omen, "drip" => Snd::Drip, "land" => Snd::Land, "swim" => Snd::Swim, "death" => Snd::Death, "heal" => Snd::Heal, "pop" => Snd::Pop, "ignite" => Snd::Ignite,
            "fizz" | "fizzle" => Snd::Fizz, "door_open" => Snd::DoorOpen, "door_close" => Snd::DoorClose, "twang" => Snd::Twang, "thunk" => Snd::Thunk, "equip" => Snd::Equip, "drop" => Snd::Drop, "heartbeat" => Snd::Heartbeat,
            "bleat" => Snd::Bleat, "cluck" => Snd::Cluck, "moo" => Snd::Moo, "buzz" => Snd::Buzz, "hiss" => Snd::Hiss, "roar" => Snd::Roar, "purr" => Snd::Purr, "croak" => Snd::Croak, "caw" => Snd::Caw, "hoot" => Snd::Hoot,
            "swing" | "whoosh" | "swoosh" | "slash" => Snd::Swing, "swing_heavy" | "cleave" => Snd::SwingHeavy, "thud" | "slam" => Snd::Land, "clang" => Snd::Anvil, "creak" => Snd::SignCreak, "crunch" => Snd::EatCrunch, "rumble" | "quake" => Snd::Rockfall, "roll" | "dodge" => Snd::Leaves, "throw" => Snd::Throw, "bow_draw" => Snd::BowDraw, "armor" | "armour" => Snd::Armor, "chain" => Snd::Chain, "coin" => Snd::Coin,
            "eat_crunch" => Snd::EatCrunch, "eat_soft" => Snd::EatSoft, "eat_meat" => Snd::EatMeat, "drink" => Snd::Drink, "crate_open" => Snd::CrateOpen, "crate_close" => Snd::CrateClose,
            "craft_hand" => Snd::Station(0), "craft_bench" => Snd::Station(1), "craft_hearth" => Snd::Station(2), "craft_kiln" => Snd::Station(3), "craft_forge" => Snd::Station(4), "craft_loom" => Snd::Station(5), "craft_resonator" => Snd::Station(6),
            "dive" => Snd::Dive, "surface" => Snd::Surface, "breath" => Snd::Breath, "gasp" => Snd::Gasp, "stomp" => Snd::Stomp, "rockfall" => Snd::Rockfall, "echo" => Snd::Echo, "gust" => Snd::Gust, "leaves" => Snd::Leaves,
            "machine_click" => Snd::MachineClick, "machine_thunk" | "machine" => Snd::MachineThunk, "lever" => Snd::Lever, "gear" => Snd::Gear, "piston" => Snd::Piston, "spring" => Snd::Spring, "spark" => Snd::Spark, "machine_hum" => Snd::MachineHum,
            "hammer" => Snd::Hammer, "anvil" => Snd::Anvil, "saw" => Snd::Saw, "sweep" => Snd::Sweep, "oven" => Snd::Oven, "laughter" | "laugh" => Snd::Laughter, "song" => Snd::Song,
            "quill" => Snd::Quill, "seal" => Snd::Seal, "sign_creak" | "sign" => Snd::SignCreak, "paper" | "scrap" => Snd::Paper, "book_open" => Snd::BookOpen, "book_close" => Snd::BookClose, "gift" => Snd::Gift, "sleep" => Snd::SleepIn, "wake" => Snd::Wake,
            _ => Snd::Blip,
        };
        if s != Snd::Blip { return s; }
        match k.rsplit_once('_') { Some((head, _)) => k = head, None => return Snd::Blip }
    }
}

/// Line for sound captions; "" = never captioned.
pub fn caption(s: Snd) -> &'static str {
    match s {
        Snd::Impact(Act::Hit, _) => "Tool strikes", Snd::Impact(Act::Land, _) | Snd::Stomp => "Heavy landing", Snd::Spell(_, _, 2) => "Spell lands", Snd::Spell(..) => "Spell cast",
        Snd::MachineClick | Snd::MachineThunk | Snd::Lever | Snd::Gear | Snd::Piston | Snd::Spring | Snd::Spark | Snd::MachineHum => "Machinery", Snd::Hammer | Snd::Anvil | Snd::Saw => "Someone at work", Snd::Laughter => "Laughter", Snd::Song => "Someone hums",
        Snd::Rockfall => "Rocks fall", Snd::Echo => "A distant echo", Snd::Gift => "A gift wakes", Snd::Dive | Snd::Surface => "Splash", Snd::CrateOpen | Snd::CrateClose => "Crate lid", Snd::BowDraw => "Bow drawn",
        Snd::Impact(Act::Step, _) => "Footsteps", Snd::Impact(Act::Dig, _) => "Digging", Snd::Impact(Act::Break, _) => "Something breaks", Snd::Impact(Act::Place, _) => "Block placed",
        Snd::Hit => "A blow lands", Snd::Hurt => "Cry of pain", Snd::Eat => "Eating", Snd::Splash | Snd::Swim => "Splash", Snd::Bell => "Bell tolls", Snd::Howl => "Howl", Snd::Bird | Snd::Chirp => "Birdsong", Snd::Hum | Snd::Buzz => "Humming",
        Snd::Shiver => "The air shivers", Snd::Ripple => "A ripple passes", Snd::FormingStart => "Something is forming", Snd::FormingEnd => "It has formed", Snd::Law => "A law settles", Snd::Cast => "Spell cast", Snd::Miscast => "Spell goes wrong",
        Snd::Thunder => "Thunder", Snd::Rain => "Rain", Snd::Wind => "Wind gusts", Snd::Fire | Snd::Ignite => "Fire crackles", Snd::Explode => "Explosion", Snd::Voice(_) | Snd::Cry(BodyPlan::Person, _) => "Someone speaks",
        Snd::Growl | Snd::Roar => "Growl", Snd::Squeak => "Squeak", Snd::Flap => "Wings flap", Snd::Whisper => "Whispering", Snd::Omen => "An omen", Snd::Drip => "Dripping", Snd::Land => "Heavy landing", Snd::Death => "Something dies",
        Snd::DoorOpen | Snd::DoorClose => "Door creaks", Snd::Twang => "Bowstring", Snd::Thunk => "Arrow strikes", Snd::Hiss => "Hissing", Snd::Croak => "Croak", Snd::Caw => "Caw", Snd::Hoot => "Hoot",
        Snd::Bleat | Snd::Cluck | Snd::Moo | Snd::Purr | Snd::Cry(..) => "Creature calls", Snd::Fizz => "Fizzing", Snd::Heartbeat => "Heartbeat",
        _ => "",
    }
}

const V4: [f32; 4] = [1.0, 0.92, 1.07, 1.16];
pub const VARIATIONS: u32 = 4;

struct MatSpec { thump: (f32, f32, f32, f32), nz: (Filt, f32, f32, f32, f32), grains: (u8, f32, f32), modes: [(f32, f32, f32); 3] }
fn mat(m: Mat) -> MatSpec {
    const NO: (f32, f32, f32) = (0.0, 0.0, 0.0);
    match m {
        Mat::Grass => MatSpec { thump: (105.0, 70.0, 0.04, 0.28), nz: (Bp, 2600.0, 0.7, 0.045, 1.0), grains: (3, 0.019, 0.5), modes: [NO; 3] },
        Mat::Soil => MatSpec { thump: (130.0, 75.0, 0.05, 0.7), nz: (Lp, 950.0, 0.7, 0.04, 0.8), grains: (2, 0.022, 0.4), modes: [NO; 3] },
        Mat::Stone => MatSpec { thump: (150.0, 105.0, 0.022, 0.4), nz: (Bp, 3300.0, 1.0, 0.011, 0.7), grains: (1, 0.02, 0.3), modes: [(1850.0, 0.028, 0.4), (2900.0, 0.02, 0.28), (4350.0, 0.012, 0.16)] },
        Mat::Wood => MatSpec { thump: (175.0, 140.0, 0.045, 0.55), nz: (Bp, 1250.0, 1.2, 0.014, 0.45), grains: (1, 0.02, 0.3), modes: [(420.0, 0.065, 0.55), (835.0, 0.042, 0.32), (1570.0, 0.028, 0.16)] },
        Mat::Sand => MatSpec { thump: (82.0, 58.0, 0.03, 0.14), nz: (Bp, 4300.0, 0.5, 0.06, 0.9), grains: (4, 0.013, 0.5), modes: [NO; 3] },
        Mat::Snow => MatSpec { thump: (95.0, 60.0, 0.04, 0.35), nz: (Bp, 1500.0, 1.6, 0.03, 1.2), grains: (6, 0.011, 0.6), modes: [NO; 3] },
        Mat::Water => MatSpec { thump: (110.0, 70.0, 0.05, 0.3), nz: (Bp, 1150.0, 0.8, 0.09, 1.0), grains: (2, 0.04, 0.6), modes: [NO; 3] },
        Mat::Leaf => MatSpec { thump: (0.0, 0.0, 0.0, 0.0), nz: (Hp, 3400.0, 0.7, 0.035, 0.6), grains: (5, 0.014, 0.7), modes: [NO; 3] },
        Mat::Metal => MatSpec { thump: (190.0, 150.0, 0.02, 0.25), nz: (Hp, 5000.0, 0.7, 0.006, 0.4), grains: (1, 0.02, 0.3), modes: [(523.0, 0.24, 0.42), (1385.0, 0.17, 0.36), (2740.0, 0.11, 0.26)] },
        Mat::Glass => MatSpec { thump: (0.0, 0.0, 0.0, 0.0), nz: (Hp, 6000.0, 0.7, 0.008, 0.35), grains: (1, 0.02, 0.3), modes: [(1900.0, 0.085, 0.42), (3350.0, 0.065, 0.3), (5200.0, 0.045, 0.24)] },
        Mat::Cloth => MatSpec { thump: (105.0, 80.0, 0.03, 0.3), nz: (Lp, 720.0, 0.7, 0.05, 1.0), grains: (1, 0.02, 0.3), modes: [NO; 3] },
        Mat::Mud => MatSpec { thump: (110.0, 60.0, 0.06, 0.65), nz: (Lp, 520.0, 1.2, 0.06, 0.9), grains: (2, 0.035, 0.5), modes: [NO; 3] },
        Mat::Ice => MatSpec { thump: (155.0, 120.0, 0.02, 0.25), nz: (Hp, 4200.0, 0.7, 0.009, 0.4), grains: (1, 0.02, 0.3), modes: [(2400.0, 0.05, 0.4), (3900.0, 0.038, 0.3), (6100.0, 0.028, 0.2)] },
        Mat::Gravel => MatSpec { thump: (110.0, 75.0, 0.035, 0.35), nz: (Bp, 2300.0, 0.8, 0.012, 1.1), grains: (6, 0.013, 0.8), modes: [(2550.0, 0.012, 0.2), NO, NO] },
        Mat::Crystal => MatSpec { thump: (0.0, 0.0, 0.0, 0.0), nz: (Hp, 7000.0, 0.7, 0.006, 0.25), grains: (1, 0.02, 0.3), modes: [(1320.0, 0.34, 0.4), (1985.0, 0.27, 0.32), (2970.0, 0.2, 0.22)] },
        Mat::Plant => MatSpec { thump: (0.0, 0.0, 0.0, 0.0), nz: (Bp, 1900.0, 0.8, 0.02, 0.8), grains: (2, 0.02, 0.6), modes: [(720.0, 0.012, 0.25), NO, NO] },
    }
}

fn impact(act: Act, m: Mat, var: u32, r: &mut Xs, pitch: f32) -> Patch {
    let ms = mat(m);
    // gain, length, pitch, thump weight
    let (ag, alen, ap, at) = match act { Act::Step => (0.25, 0.8, 1.0, 0.55), Act::Dig => (0.42, 1.0, 1.08, 0.6), Act::Break => (0.62, 1.7, 0.86, 1.0), Act::Place => (0.42, 0.85, 1.18, 0.9), Act::Hit => (0.36, 0.7, 1.3, 0.45), Act::Land => (0.5, 1.25, 0.8, 1.4), Act::Slide => (0.2, 1.0, 1.0, 0.0) };
    let v = var as usize % 4;
    let p = pitch * ap * V4[v] * r.jit(0.035);
    let ps = p.sqrt();
    let prio = match act { Act::Step => 80, Act::Dig | Act::Hit | Act::Land => 150, Act::Break => 170, Act::Place => 160, Act::Slide => 70 };
    let mut pa = Patch::new(Bus::World, prio, ag);
    pa.radius(match act { Act::Step => 16.0, Act::Break => 32.0, _ => 24.0 });
    let (t0, t1, td, tg) = ms.thump;
    if tg > 0.0 { pa.add(Layer::tone(t0 * ps, td * alen, tg * at).to(t1 * ps, td * 0.6).a(0.0012)); }
    let (nf, nc, nq, nd, ng) = ms.nz;
    let grains = match act { Act::Break => ms.grains.0 * 2 + 2, Act::Place => 1, Act::Step => ms.grains.0 + (v as u8 & 1), Act::Dig => ms.grains.0 + (v as u8 >> 1), Act::Hit | Act::Slide => 1, Act::Land => ms.grains.0 + 1 };
    pa.add(Layer::noise(nf, nc * p, nq, nd * alen, ng).reps(grains, ms.grains.1 * r.jit(0.15), ms.grains.2).rg(if act == Act::Break { 0.84 } else { 0.72 }).cj(0.25).gj(0.35));
    for (j, &(f, d, g)) in ms.modes.iter().enumerate() {
        if g > 0.0 { pa.add(Layer::tone(f * p * V4[(v + j) % 4] * r.jit(0.02), d * alen, g * if act == Act::Step { 0.6 } else { 1.0 }).a(0.0007)); }
    }
    if act == Act::Step && v % 2 == 1 { pa.add(Layer::noise(nf, nc * p * 1.25, nq, nd * 0.6, ng * 0.45).at(r.range(0.05, 0.075))); }
    if act == Act::Dig && matches!(m, Mat::Soil | Mat::Sand | Mat::Gravel | Mat::Snow | Mat::Mud | Mat::Grass) {
        // the spade drags through
        pa.add(Layer::noise(Bp, nc * 0.7 * p, 1.0, 0.05, ng * 0.5).env(0.03, 0.02, 0.035).sweep(nc * 1.6 * p, 0.05).at(0.02));
    }
    if act == Act::Slide { pa.add(Layer::noise(nf, nc * p, nq.max(1.0), 0.08, ng).env(0.05, 0.14, 0.08).sweep(nc * p * 0.7, 0.15).trem(23.0, 0.3)); }
    if act == Act::Land { pa.add(Layer::tone(92.0 * ps, 0.09, 0.9).to(46.0, 0.05).a(0.002)); }
    if act == Act::Break {
        pa.add(Layer::noise(nf, nc * 0.7 * p, nq, nd * 3.0, ng * 0.4).a(0.008).at(0.05).reps(4, 0.05, 0.8).rg(0.7).cj(0.4).gj(0.5));
        pa.add(Layer::tone(t0.max(120.0) * 1.5 * ps, 0.05, 0.5).to(t0.max(120.0) * 0.6 * ps, 0.03).a(0.001));
    }
    match (m, act) {
        (Mat::Water, _) => { pa.add(Layer::tone(430.0 * p, 0.03, 0.3).to(1000.0 * p, 0.03).reps(if act == Act::Break { 6 } else { 3 }, 0.05, 0.6).pj(0.35).at(0.03).gj(0.5)); }
        (Mat::Glass, Act::Break) | (Mat::Ice, Act::Break) => { pa.add(Layer::tone(4200.0 * p, 0.03, 0.35).reps(10, 0.035, 0.8).pj(0.4).rg(0.86).at(0.03).gj(0.5)); }
        (Mat::Crystal, Act::Break) => { pa.add(Layer::tone(2640.0 * p, 0.12, 0.3).reps(7, 0.05, 0.6).pj(0.3).rg(0.85).rp(1.06).at(0.04)); }
        (Mat::Mud, _) => { pa.add(Layer::tone(260.0 * p, 0.035, 0.45).to(680.0 * p, 0.04).at(0.035).a(0.01)); }
        (Mat::Snow, Act::Step | Act::Dig) => { pa.add(Layer::noise(Bp, 3100.0 * p, 6.0, 0.02, 0.35).env(0.012, 0.01, 0.02).sweep(3900.0 * p, 0.02).at(0.02)); }
        (Mat::Wood, Act::Break) => { pa.add(Layer::noise(Bp, 1900.0 * p, 2.0, 0.01, 0.6).reps(5, 0.028, 0.7).cj(0.5).gj(0.4)); }
        (Mat::Metal, Act::Break | Act::Place) => { pa.add(Layer::tone(4120.0 * p, 0.06, 0.18).a(0.0006)); }
        _ => {}
    }
    pa.gain = ag / pa.est_peak().max(0.25);
    pa
}

/// A villager utterance. `pitch` is the speaking pitch in Hz, `fs` scales the vocal tract (0.85 big .. 1.2 small).
pub fn babble(pitch: f32, fs: f32, syll: u8, mood: Mood, question: bool, loud: bool, r: &mut Xs) -> Patch {
    // pitch, speed, slope per syllable, pitch jitter, gain, tremor
    let (mp, sp, mut slope, jit, mg, trem): (f32, f32, f32, f32, f32, f32) = match mood {
        Mood::Content => (1.0, 1.0, 0.985, 0.10, 1.0, 0.012), Mood::Joy => (1.12, 1.15, 1.0, 0.17, 1.1, 0.015), Mood::Anger => (0.92, 1.2, 0.97, 0.08, 1.35, 0.01),
        Mood::Fear => (1.2, 1.3, 1.01, 0.14, 0.9, 0.045), Mood::Sorrow => (0.9, 0.74, 0.965, 0.05, 0.75, 0.02), Mood::Awe => (1.0, 0.7, 1.015, 0.08, 0.85, 0.012),
        Mood::Disgust => (0.88, 0.9, 0.98, 0.07, 1.0, 0.01), Mood::Curiosity => (1.05, 1.0, 1.02, 0.12, 1.0, 0.012),
    };
    if question { slope = slope.max(1.0) + 0.03; }
    let n = syll.clamp(1, 10);
    let f = pitch * mp * r.jit(0.03);
    let every = 0.175 / sp * r.jit(0.08);
    let (hold, dec) = (0.065 / sp, 0.035 / sp);
    let att = if mood == Mood::Anger { 0.008 } else { 0.02 };
    let fsd = if mood == Mood::Disgust { fs * 0.9 } else { fs };
    let mut pa = Patch::new(Bus::Voice, 140, 0.48 * mg * if loud { 1.25 } else { 1.0 });
    pa.radius(22.0);
    let src = |g: f32| Layer::osc(Wave::Saw, f * 1.07, dec, g).to(f, 0.07).env(att, hold, dec).vib(if trem > 0.03 { 9.0 } else { 5.2 }, trem).reps(n, every, 0.22).rp(slope).pj(jit).gj(0.25);
    pa.add(src(1.0).filt(Bp, 610.0 * fsd, 4.5).cj(0.42));
    pa.add(src(0.7).filt(Bp, 1480.0 * fsd, 6.0).cj(0.48));
    pa.add(src(0.2).filt(Lp, 330.0, 0.8));
    pa.add(src(0.16).filt(Bp, 2750.0 * fsd, 7.0).cj(0.15));
    let mut c = Layer::noise(Bp, 3100.0 * fsd, 1.6, 0.012, if mood == Mood::Anger { 0.34 } else { 0.22 }).reps(n, every, 0.22).cj(0.6);
    c.gain_jit = 0.95;
    pa.add(c);
    pa
}

/// Creature voice from its body plan and size (1 = the plan's normal size).
pub fn cry(body: BodyPlan, call: Call, size: f32, r: &mut Xs) -> Patch {
    if call == Call::Sleep { return crate::extra::sleep_breath(size, r); }
    if call == Call::Young {
        let mut p = cry(body, Call::Idle, size * 0.45, r);
        for l in &mut p.layers[..p.n as usize] { l.hold *= 0.6; l.decay *= 0.75; }
        p.pitch(1.1); p.gain *= 0.8;
        return p;
    }
    let s = size.clamp(0.15, 8.0);
    let pm = s.powf(-0.6).clamp(0.3, 3.2) * r.jit(0.05);
    let dm = s.powf(0.3).clamp(0.6, 2.0);
    let fm = s.powf(-0.3).clamp(0.5, 1.8);
    let mut pa = Patch::new(Bus::World, if call == Call::Idle { 110 } else { 130 }, 0.3);
    pa.radius(36.0 * dm);
    let voiced = |f: f32, f1: f32, a: f32, h: f32, d: f32, g: f32| Layer::osc(Wave::Saw, f, d, g).to(f1, 0.08 * dm).env(a, h, d);
    match body.base() {
        BodyPlan::Quadruped | BodyPlan::Biped => {
            let low = if body == BodyPlan::Biped { 0.8 } else { 1.0 };
            pa.gain = 0.55;
            let f = 215.0 * pm * low;
            let (f1, f2) = (680.0 * fm * low, 1550.0 * fm);
            match call {
                Call::Idle | Call::Young | Call::Sleep => {
                    // a bleat when small, a lowing groan when large
                    let v = voiced(f * 1.08, f, 0.05, 0.3 * dm, 0.1 * dm, 1.0).vib(6.5, 0.03).trem(if s < 1.3 { 11.0 } else { 0.0 }, if s < 1.3 { 0.45 } else { 0.0 }).bend(0.25 * dm, -0.35);
                    pa.add(v.filt(Bp, f1, 3.5)); pa.add(Layer { gain: 0.6, ..v }.filt(Bp, f2, 5.0)); pa.add(Layer { gain: 0.3, ..v }.filt(Lp, 300.0, 0.8));
                }
                Call::Alert => {
                    let v = voiced(f * 1.5, f * 1.05, 0.008, 0.03, 0.05, 1.0).reps(2, 0.19, 0.2).rg(0.85);
                    pa.add(v.filt(Bp, f1 * 1.1, 3.0)); pa.add(Layer { gain: 0.7, ..v }.filt(Bp, f2, 4.0)); pa.add(Layer::noise(Bp, 1800.0 * fm, 1.0, 0.03, 0.3).reps(2, 0.19, 0.2));
                }
                Call::Hurt => {
                    let v = voiced(f * 1.7, f * 2.3, 0.006, 0.05, 0.06, 1.0).bend(0.07, -5.0);
                    pa.add(v.filt(Bp, f1 * 1.3, 3.0)); pa.add(Layer { gain: 0.8, ..v }.filt(Bp, f2 * 1.2, 4.0));
                }
                Call::Attack => {
                    let v = voiced(f * 0.55, f * 0.5, 0.03, 0.28, 0.12, 1.0).trem(31.0, 0.75);
                    pa.add(v.filt(Bp, f1 * 0.8, 2.5)); pa.add(Layer { gain: 0.6, ..v }.filt(Bp, f2 * 0.8, 3.0)); pa.add(Layer::noise(Lp, 900.0 * fm, 0.8, 0.12, 0.3).env(0.03, 0.25, 0.12).trem(31.0, 0.7));
                    let b = voiced(f * 1.3, f * 0.9, 0.006, 0.04, 0.05, 0.9).at(0.42);
                    pa.add(b.filt(Bp, f1, 3.0));
                }
                Call::Death => {
                    let v = voiced(f * 1.1, f * 0.5, 0.04, 0.3 * dm, 0.3 * dm, 1.0).to(f * 0.5, 0.45 * dm).vib(5.0, 0.04);
                    pa.add(v.filt(Bp, f1, 3.0).sweep(f1 * 0.6, 0.4)); pa.add(Layer { gain: 0.5, ..v }.filt(Bp, f2, 4.0).sweep(f2 * 0.7, 0.4)); pa.add(Layer::noise(Bp, 1200.0, 0.8, 0.25, 0.12).a(0.2));
                }
            }
        }
        BodyPlan::Bird => {
            let f = 1500.0 * pm;
            match call {
                Call::Idle | Call::Young | Call::Sleep => { pa.add(Layer::tone(f * 1.25, 0.035, 1.0).to(f, 0.02).fm(2.0, 0.8, 0.03).a(0.006).reps(3, 0.12, 0.35).pj(0.14)); pa.add(Layer::noise(Bp, f * 1.6, 2.0, 0.01, 0.15).reps(3, 0.12, 0.35)); }
                Call::Alert => { pa.add(Layer::osc(Wave::Saw, f * 0.9, 0.03, 0.9).a(0.004).filt(Bp, f * 1.7, 2.5).reps(4, 0.085, 0.15).rg(0.92)); pa.add(Layer::noise(Bp, f * 2.0, 1.5, 0.02, 0.3).reps(4, 0.085, 0.15)); }
                Call::Hurt => { pa.add(Layer::osc(Wave::Saw, f * 0.8, 0.08, 1.0).to(f * 0.55, 0.08).env(0.005, 0.08, 0.06).trem(47.0, 0.6).filt(Bp, f * 1.5, 2.5)); }
                Call::Attack => { pa.add(Layer::osc(Wave::Saw, f * 0.75, 0.1, 1.0).env(0.01, 0.2, 0.08).trem(41.0, 0.7).filt(Bp, f * 1.6, 2.0)); pa.add(Layer::noise(Bp, f * 2.2, 1.2, 0.1, 0.3).env(0.01, 0.18, 0.08)); }
                Call::Death => { pa.add(Layer::tone(f * 1.3, 0.2, 1.0).to(f * 0.5, 0.25).fm(2.0, 1.0, 0.2).env(0.01, 0.1, 0.18)); }
            }
        }
        BodyPlan::Fish => {
            pa.gain = 0.22;
            pa.add(Layer::tone(240.0 * pm, 0.035, 1.0).to(560.0 * pm, 0.04).a(0.006).reps(if call == Call::Idle { 2 } else { 5 }, 0.07, 0.5).pj(0.3).gj(0.4));
            pa.add(Layer::noise(Lp, 500.0, 0.8, 0.06, 0.3));
        }
        BodyPlan::Serpent => {
            let long = if call == Call::Attack || call == Call::Death { 1.6 } else { 1.0 };
            pa.add(Layer::noise(Bp, 5200.0 * fm, 1.4, 0.15, 1.0).env(if call == Call::Alert { 0.01 } else { 0.07 }, 0.3 * long * dm, 0.16).trem(29.0, 0.25).sweep(3800.0 * fm, 0.5));
            pa.add(Layer::noise(Hp, 7000.0, 0.7, 0.1, 0.3).env(0.05, 0.25 * long, 0.12));
            if call != Call::Idle { pa.add(Layer::noise(Bp, 2600.0 * fm, 2.0, 0.008, 0.6).reps(14, 0.03, 0.3).gj(0.4)); }
        }
        BodyPlan::Bug => {
            if call == Call::Idle || call == Call::Death {
                pa.add(Layer::noise(Bp, 3600.0 * fm, 2.0, 0.007, 1.0).reps(if call == Call::Death { 12 } else { 7 }, 0.036, 0.3).cj(0.25).rg(if call == Call::Death { 0.85 } else { 1.0 }));
                pa.add(Layer::tone(2900.0 * pm, 0.006, 0.4).reps(7, 0.036, 0.3).pj(0.2));
            } else {
                let v = Layer::osc(Wave::Saw, 170.0 * pm, 0.08, 1.0).env(0.02, 0.3, 0.08).trem(83.0, 0.8).vib(7.0, 0.05);
                pa.add(v.filt(Bp, 1400.0 * fm, 1.5)); pa.add(Layer { gain: 0.5, ..v }.filt(Bp, 3300.0 * fm, 2.0));
            }
        }
        BodyPlan::Blob => {
            pa.add(Layer::tone(170.0 * pm, 0.07, 1.0).to(430.0 * pm, 0.07).a(0.012)); pa.add(Layer::tone(310.0 * pm, 0.08, 0.8).to(130.0 * pm, 0.06).a(0.012).at(0.13));
            pa.add(Layer::noise(Lp, 650.0, 1.5, 0.05, 0.35).reps(2, 0.13, 0.2));
            if call != Call::Idle { pa.add(Layer::tone(520.0 * pm, 0.04, 0.6).to(220.0 * pm, 0.05).reps(3, 0.09, 0.5).pj(0.3).at(0.24)); }
        }
        BodyPlan::Ray => {
            pa.radius(140.0).send(0.3); pa.gain = 0.2;
            let f = 190.0 * pm;
            let up = if call == Call::Hurt || call == Call::Alert { 1.9 } else { 1.38 };
            pa.add(Layer::tone(f, 0.7, 1.0).to(f * up, 0.7).fm(2.0, 0.5, 0.0).vib(3.2, 0.012).env(0.35, 1.2 * dm, 0.7).bend(1.2 * dm, if call == Call::Death { -0.9 } else { -0.45 }));
            pa.add(Layer::tone(f * 3.0, 0.5, 0.18).to(f * up * 3.0, 0.7).env(0.5, 1.0 * dm, 0.5).bend(1.2 * dm, -0.45));
            pa.add(Layer::noise(Bp, 900.0, 3.0, 0.5, 0.06).env(0.4, 1.0, 0.6));
        }
        BodyPlan::Crab => {
            pa.gain = 0.24;
            let n = match call { Call::Idle => 4, Call::Death => 2, _ => 9 };
            pa.add(Layer::noise(Hp, 3200.0, 0.7, 0.004, 1.0).reps(n, 0.065, 0.5).gj(0.4)); pa.add(Layer::tone(2250.0 * pm, 0.006, 0.6).a(0.0006).reps(n, 0.065, 0.5).pj(0.15));
        }
        BodyPlan::Giant => {
            pa.radius(170.0).send(0.25); pa.gain = 0.26;
            let f = 52.0 * pm.sqrt();
            let v = Layer::osc(Wave::Saw, f * 1.1, 0.6, 1.0).to(f, 0.4).env(if call == Call::Hurt { 0.03 } else { 0.22 }, 0.8 * dm, 0.35).trem(13.0, 0.55).bend(0.9, if call == Call::Death { -0.6 } else { -0.15 });
            pa.add(v.filt(Bp, 230.0 * fm, 2.0)); pa.add(Layer { gain: 0.6, ..v }.filt(Bp, 620.0 * fm, 2.5)); pa.add(Layer { gain: 0.25, ..v }.filt(Bp, 1500.0 * fm, 3.0));
            pa.add(Layer::tone(f * 0.75, 0.7, 0.7).env(0.2, 0.7, 0.35)); pa.add(Layer::noise(Lp, 300.0 * fm, 0.8, 0.5, 0.3).env(0.2, 0.8, 0.3).trem(13.0, 0.5));
            if call == Call::Attack { pa.add(Layer::noise(Bp, 900.0, 1.0, 0.3, 0.4).env(0.05, 0.5, 0.3).trem(26.0, 0.6)); }
        }
        BodyPlan::Person => { return babble(150.0 * pm, fm, if call == Call::Idle { 3 } else { 1 }, match call { Call::Hurt | Call::Death => Mood::Fear, Call::Attack => Mood::Anger, Call::Alert => Mood::Curiosity, _ => Mood::Content }, false, call != Call::Idle, r); }
        BodyPlan::Wisp => {
            pa.send(0.45); pa.gain = 0.17;
            let f = 1320.0 * pm;
            let (a, h) = if call == Call::Idle { (0.2, 0.25) } else { (0.03, 0.1) };
            let b = if call == Call::Death { -1.2 } else if call == Call::Hurt { 0.8 } else { 0.0 };
            pa.add(Layer::tone(f, 0.6, 0.8).fm(3.5, 0.5, 0.4).vib(4.2, 0.008).env(a, h, 0.35).bend(0.1, b)); pa.add(Layer::tone(f * 1.498, 0.5, 0.5).vib(4.6, 0.008).env(a * 1.3, h, 0.3).bend(0.1, b));
            pa.add(Layer::tone(f * 2.01, 0.35, 0.22).env(a, h, 0.35).bend(0.1, b)); pa.add(Layer::noise(Hp, 7000.0, 0.7, 0.3, 0.05).env(a, h, 0.3));
        }
        _ => {}
    }
    if body == BodyPlan::Giant || s > 2.8 {
        // felt more than heard
        pa.add(Layer::tone(33.0, 0.4, 0.7).env(0.06, 0.35 * dm, 0.4).trem(9.0, 0.35));
        pa.add(Layer::noise(Lp, 130.0, 0.8, 0.3, 0.6).env(0.03, 0.2, 0.3));
        pa.radius(pa.radius.max(120.0));
    }
    pa
}

/// A species' voice: its `voice` key colours calm and warning calls, the body decides the rest.
pub fn species_cry(body: BodyPlan, size: f32, voice: Snd, call: Call, var: u32, r: &mut Xs) -> Patch {
    let own = matches!(voice, Snd::Squeak | Snd::Growl | Snd::Howl | Snd::Bird | Snd::Chirp | Snd::Hum | Snd::Buzz | Snd::Croak | Snd::Caw | Snd::Hoot | Snd::Purr | Snd::Hiss | Snd::Flap | Snd::Bleat | Snd::Moo | Snd::Cluck | Snd::Roar);
    if own && matches!(call, Call::Idle | Call::Young | Call::Alert) && !(voice == Snd::Howl && call != Call::Idle) {
        let s = size.clamp(0.15, 8.0);
        let pitch = s.powf(-0.45) * match call { Call::Young => 1.5, Call::Alert => 1.15, _ => 1.0 };
        let mut p = build(voice, var, r, pitch.clamp(0.3, 3.0));
        if call == Call::Alert { p.gain *= 1.25; p.prio = 130; }
        if call == Call::Young { p.gain *= 0.75; }
        if s > 2.8 { p.add(Layer::tone(33.0, 0.4, 0.5).env(0.06, 0.3, 0.4).trem(9.0, 0.35)); p.radius(p.radius.max(120.0)); }
        return p;
    }
    cry(body, call, size, r)
}

/// Build the patch for a sound. `var` picks one of `VARIATIONS` shapes, `r` adds small jitter, `pitch` is the caller's multiplier.
pub fn build(s: Snd, var: u32, r: &mut Xs, pitch: f32) -> Patch {
    let v = var as usize % 4;
    let vp = V4[v];
    let ui = |g: f32| Patch::new(Bus::Ui, 250, g);
    let world = |prio: u8, g: f32| Patch::new(Bus::World, prio, g);
    let mut pa = match s {
        Snd::Impact(a, m) => return impact(a, m, var, r, pitch),
        Snd::Voice(k) => { let (f, fs) = [(108.0, 0.9), (158.0, 1.0), (232.0, 1.14)][k.min(2) as usize]; return babble(f * pitch * r.jit(0.04), fs, 3 + v as u8, Mood::Content, v == 3, false, r); }
        Snd::Cry(b, c) => return cry(b, c, 1.0 / pitch.clamp(0.2, 5.0).powf(1.6), r),
        Snd::Bleat => return cry(BodyPlan::Quadruped, Call::Idle, 0.8 / pitch.max(0.2), r),
        Snd::Moo => return cry(BodyPlan::Quadruped, Call::Idle, 2.6 / pitch.max(0.2), r),
        Snd::Cluck => return cry(BodyPlan::Bird, Call::Idle, 1.6 / pitch.max(0.2), r),
        Snd::Hiss => return cry(BodyPlan::Serpent, if v.is_multiple_of(2) { Call::Idle } else { Call::Alert }, 1.0 / pitch.max(0.2), r),
        Snd::Roar => return cry(BodyPlan::Giant, Call::Attack, 1.0 / pitch.max(0.2), r),
        Snd::Click => { let mut p = ui(0.2); p.add(Layer::tone(1750.0 * vp, 0.012, 0.6).to(1150.0 * vp, 0.01).a(0.0008)); p.add(Layer::tone(590.0 * vp, 0.022, 0.5).a(0.001)); p.add(Layer::noise(Hp, 4200.0, 0.7, 0.004, 0.3)); p }
        Snd::Hover => { let mut p = ui(0.085); p.add(Layer::tone(2350.0 * vp, 0.014, 1.0).a(0.0015)); p.add(Layer::tone(1180.0 * vp, 0.02, 0.4).a(0.002)); p }
        Snd::Deny => { let mut p = ui(0.22); p.add(Layer::osc(Wave::Tri, 222.0 * vp, 0.07, 1.0).a(0.004).reps(2, 0.105, 0.0).rg(0.85)); p.add(Layer::osc(Wave::Tri, 208.0 * vp, 0.07, 0.8).a(0.004).reps(2, 0.105, 0.0).rg(0.85)); p.add(Layer::noise(Lp, 400.0, 0.8, 0.02, 0.3).reps(2, 0.105, 0.0)); p }
        Snd::Open => { let mut p = ui(0.24); p.add(Layer::noise(Bp, 450.0, 1.5, 0.07, 0.8).env(0.03, 0.02, 0.07).sweep(1900.0 * vp, 0.06)); p.add(Layer::tone(520.0 * vp, 0.09, 0.6).to(784.0 * vp, 0.05).a(0.012)); p.add(Layer::tone(1568.0 * vp, 0.12, 0.15).a(0.02).at(0.05)); p }
        Snd::Close => { let mut p = ui(0.24); p.add(Layer::noise(Bp, 1900.0 * vp, 1.5, 0.06, 0.8).env(0.015, 0.02, 0.06).sweep(420.0, 0.05)); p.add(Layer::tone(784.0 * vp, 0.08, 0.6).to(500.0 * vp, 0.05).a(0.01)); p.add(Layer::tone(250.0 * vp, 0.04, 0.3).at(0.06)); p }
        Snd::Page => { let mut p = ui(0.2); p.add(Layer::noise(Bp, 2400.0 * vp, 0.9, 0.04, 0.9).env(0.025, 0.01, 0.035).sweep(5200.0, 0.04)); p.add(Layer::noise(Hp, 3000.0, 0.7, 0.02, 0.5).at(0.075 * r.jit(0.2)).reps(2, 0.03, 0.5).gj(0.4)); p.add(Layer::noise(Lp, 600.0, 0.8, 0.03, 0.35).at(0.09)); p }
        Snd::Toast => { let mut p = ui(0.17); let (a, b) = [(880.0, 1318.5), (784.0, 1174.7), (880.0, 1174.7), (987.8, 1318.5)][v]; p.add(Layer::tone(a, 0.3, 0.8).fm(1.0, 1.2, 0.06).a(0.004)); p.add(Layer::tone(b, 0.38, 0.7).fm(1.0, 1.2, 0.06).a(0.004).at(0.125)); p.add(Layer::tone(a * 2.0, 0.12, 0.12).a(0.004)); p.add(Layer::tone(b * 2.0, 0.14, 0.1).at(0.125)); p }
        Snd::Levelup => { let mut p = ui(0.17); let ch = [[587.3, 740.0, 880.0, 1174.7], [523.3, 659.3, 784.0, 1046.5], [587.3, 784.0, 987.8, 1174.7], [659.3, 830.6, 987.8, 1318.5]][v];
            for (i, f) in ch.iter().enumerate() { p.add(Layer::tone(*f, 0.4 + 0.1 * i as f32, 0.7).fm(1.0, 1.4, 0.07).a(0.004).at(0.085 * i as f32)); }
            p.add(Layer::tone(ch[3] * 2.0, 0.5, 0.18).at(0.3)); p.add(Layer::noise(Hp, 6500.0, 0.7, 0.25, 0.07).env(0.15, 0.05, 0.25).at(0.2)); p.add(Layer::tone(ch[0] * 0.5, 0.5, 0.35).a(0.02)); p }
        Snd::Craft => { let mut p = world(160, 0.3); p.add(Layer::tone(430.0 * vp, 0.05, 0.8).a(0.0008).reps(2, 0.115, 0.1).rg(1.1).pj(0.05)); p.add(Layer::tone(850.0 * vp, 0.035, 0.45).a(0.0008).reps(2, 0.115, 0.1)); p.add(Layer::noise(Bp, 1300.0, 1.2, 0.012, 0.5).reps(2, 0.115, 0.1));
            p.add(Layer::tone(1568.0, 0.28, 0.28).fm(1.0, 1.0, 0.05).at(0.24)); p.add(Layer::tone(2349.0, 0.2, 0.12).at(0.24)); p }
        Snd::Pickup => { let mut p = world(140, 0.18); p.add(Layer::tone(700.0 * vp, 0.05, 1.0).to(1500.0 * vp, 0.025).a(0.003)); p.add(Layer::tone(2100.0 * vp, 0.03, 0.2).at(0.02)); p }
        Snd::Pop => { let mut p = world(120, 0.2); p.add(Layer::tone(420.0 * vp, 0.03, 1.0).to(900.0 * vp, 0.02).a(0.002)); p.add(Layer::noise(Bp, 1500.0, 1.0, 0.008, 0.3)); p }
        Snd::Drop => { let mut p = world(100, 0.2); p.add(Layer::tone(500.0 * vp, 0.04, 1.0).to(260.0 * vp, 0.03).a(0.002)); p.add(Layer::noise(Lp, 800.0, 0.8, 0.02, 0.4).at(0.03)); p }
        Snd::Equip => { let mut p = world(140, 0.22); p.add(Layer::noise(Bp, 2600.0 * vp, 1.2, 0.03, 0.8).env(0.01, 0.01, 0.03).sweep(1200.0, 0.03)); p.add(Layer::tone(900.0 * vp, 0.05, 0.4).a(0.001).at(0.05)); p.add(Layer::tone(2300.0 * vp, 0.04, 0.25).at(0.05)); p.add(Layer::noise(Lp, 500.0, 0.8, 0.03, 0.5).at(0.05)); p }
        Snd::Eat => { let mut p = world(140, 0.3); let n = 3 + (v as u8 & 1); p.add(Layer::noise(Bp, 1450.0 * vp, 1.0, 0.03, 1.0).a(0.004).reps(n, 0.165, 0.2).cj(0.4).gj(0.3)); p.add(Layer::noise(Hp, 3800.0, 0.7, 0.008, 0.5).reps(n * 2, 0.0825, 0.5).gj(0.7)); p.add(Layer::tone(185.0, 0.03, 0.6).to(120.0, 0.02).reps(n, 0.165, 0.2)); p }
        Snd::Hit => { let mut p = world(175, 0.32); p.add(Layer::tone(150.0 * vp, 0.06, 0.8).to(70.0, 0.035).a(0.001)); p.add(Layer::noise(Bp, 900.0 * vp, 0.8, 0.03, 1.1)); p.add(Layer::noise(Hp, 2600.0, 0.7, 0.01, 0.5)); p.add(Layer::tone(310.0 * vp, 0.025, 0.5).a(0.0008)); p }
        Snd::Hurt => { let mut p = world(180, 0.42); let f = 185.0 * vp * pitch; let vv = Layer::osc(Wave::Saw, f * 1.15, 0.09, 1.0).to(f * 0.72, 0.1).env(0.008, 0.05, 0.08);
            p.add(vv.filt(Bp, 720.0, 3.0)); p.add(Layer { gain: 0.6, ..vv }.filt(Bp, 1250.0, 4.0)); p.add(Layer::tone(105.0, 0.05, 0.9).to(55.0, 0.03)); p.add(Layer::noise(Bp, 1100.0, 0.8, 0.02, 0.5)); return p; }
        Snd::Death => { let mut p = world(190, 0.4); let f = 170.0 * vp; let vv = Layer::osc(Wave::Saw, f, 0.3, 1.0).to(f * 0.45, 0.35).env(0.02, 0.2, 0.3).vib(5.0, 0.03);
            p.add(vv.filt(Bp, 650.0, 3.0).sweep(380.0, 0.3)); p.add(Layer { gain: 0.5, ..vv }.filt(Bp, 1200.0, 4.0).sweep(800.0, 0.3)); p.add(Layer::tone(90.0, 0.12, 0.9).to(40.0, 0.08).at(0.45)); p.add(Layer::noise(Lp, 500.0, 0.8, 0.06, 0.6).at(0.45)); p }
        Snd::Heal => { let mut p = world(150, 0.17); for (i, f) in [659.3, 830.6, 987.8].iter().enumerate() { p.add(Layer::tone(*f * vp, 0.35, 0.7).fm(2.0, 0.6, 0.1).a(0.03).at(0.07 * i as f32)); } p.add(Layer::noise(Hp, 6000.0, 0.7, 0.2, 0.06).env(0.1, 0.05, 0.2)); p }
        Snd::Land => { let mut p = world(150, 0.35); p.add(Layer::tone(120.0 * vp, 0.07, 1.0).to(55.0, 0.04).a(0.001)); p.add(Layer::noise(Lp, 700.0, 0.8, 0.05, 1.0)); p.add(Layer::noise(Bp, 2200.0, 0.8, 0.02, 0.25).at(0.02)); p }
        Snd::Splash | Snd::Swim => { let big: f32 = if s == Snd::Splash { 1.0 } else { 0.5 }; let mut p = world(120, 0.42 * big.max(0.6)); p.radius(40.0);
            p.add(Layer::noise(Bp, 950.0 * vp, 0.8, 0.2 * big, 1.0).a(0.004).sweep(320.0, 0.15)); p.add(Layer::noise(Hp, 3000.0, 0.7, 0.1 * big, 0.5).a(0.003)); p.add(Layer::tone(90.0, 0.06, 0.5 * big).to(50.0, 0.04));
            p.add(Layer::tone(420.0 * vp, 0.03, 0.3).to(1150.0, 0.035).a(0.005).reps(if s == Snd::Splash { 6 } else { 3 }, 0.05, 0.7).pj(0.4).gj(0.5).at(0.08)); p.add(Layer::noise(Bp, 2400.0, 1.0, 0.012, 0.25).reps(5, 0.06, 0.8).cj(0.5).gj(0.6).at(0.12)); p }
        Snd::Drip => { let mut p = world(40, 0.16); p.send(0.35); let f = 1500.0 * vp * r.jit(0.15); p.add(Layer::tone(f, 0.045, 1.0).to(f * 1.35, 0.03).a(0.0015)); p.add(Layer::tone(f * 2.4, 0.012, 0.2).a(0.0008)); p }
        Snd::Bell => { let mut p = world(220, 0.27); p.radius(300.0).send(0.2); let f = 196.0 * [1.0, 1.0, 0.998, 1.003][v];
            let st = [1.0, 0.8, 1.15, 0.9][v];
            p.add(Layer::tone(f * 0.5, 1.4, 0.26).a(0.01)); p.add(Layer::tone(f, 1.2, 0.42).a(0.003)); p.add(Layer::tone(f * 1.0035, 1.15, 0.2).a(0.003)); p.add(Layer::tone(f * 1.2, 0.85, 0.3 * st).a(0.002));
            p.add(Layer::tone(f * 1.5, 0.65, 0.18).a(0.002)); p.add(Layer::tone(f * 2.0, 0.5, 0.32 * st).a(0.0015)); p.add(Layer::tone(f * 2.62, 0.3, 0.13 * st).a(0.001)); p.add(Layer::noise(Bp, 2600.0, 1.2, 0.016, 0.3 * st)); p }
        Snd::Law => { let mut p = Patch::new(Bus::Ui, 255, 0.26); p.send(0.5); let f = 98.0;
            p.add(Layer::tone(f * 0.5, 3.2, 0.5).env(0.35, 0.3, 0.9)); p.add(Layer::tone(f, 1.3, 0.5).a(0.004)); p.add(Layer::tone(f * 1.2, 0.9, 0.3).a(0.003)); p.add(Layer::tone(f * 2.0, 0.7, 0.3).a(0.002)); p.add(Layer::tone(f * 3.0, 0.45, 0.14).a(0.002));
            p.add(Layer::noise(Bp, 700.0, 3.0, 1.0, 0.1).env(0.9, 0.2, 0.6).sweep(6000.0, 1.2)); p.add(Layer::tone(1174.7, 1.4, 0.1).fm(3.01, 1.0, 0.5).env(0.5, 0.1, 0.6).at(0.35).vib(5.0, 0.004)); p.add(Layer::tone(1760.0, 1.2, 0.07).env(0.6, 0.1, 0.5).at(0.6)); p }
        Snd::Ripple => { let mut p = world(200, 0.26); p.radius(120.0).send(0.3); p.add(Layer::noise(Bp, 600.0, 4.0, 0.5, 0.8).env(0.15, 0.1, 0.45).sweep(4200.0 * vp, 0.45)); p.add(Layer::tone(440.0 * vp, 0.45, 0.4).to(880.0 * vp, 0.5).vib(9.0, 0.02).env(0.1, 0.1, 0.45));
            p.add(Layer::tone(660.0 * vp, 0.4, 0.25).to(1320.0 * vp, 0.5).vib(8.0, 0.02).env(0.14, 0.1, 0.4)); p.add(Layer::tone(70.0, 0.3, 0.5).to(45.0, 0.2).a(0.03)); p }
        Snd::Shiver => { let mut p = world(190, 0.16); p.send(0.4); for (i, f) in [659.3, 698.5, 987.8].iter().enumerate() { p.add(Layer::tone(*f * vp, 0.45, 0.6).env(0.12 + 0.03 * i as f32, 0.15, 0.45).trem(11.0 + i as f32, 0.8)); }
            p.add(Layer::noise(Hp, 5200.0, 0.7, 0.35, 0.1).env(0.1, 0.1, 0.35).trem(13.0, 0.7)); p.add(Layer::noise(Bp, 900.0, 5.0, 0.3, 0.3).env(0.2, 0.1, 0.3).sweep(500.0, 0.4)); p }
        Snd::Whisper => { let mut p = world(190, 0.3); p.send(0.3); let n = 3 + v as u8; p.add(Layer::noise(Bp, 2200.0, 2.2, 0.05, 1.0).env(0.03, 0.03, 0.05).reps(n, 0.15, 0.4).cj(0.5).gj(0.4)); p.add(Layer::noise(Bp, 3900.0, 3.0, 0.04, 0.6).env(0.03, 0.02, 0.04).reps(n, 0.15, 0.4).cj(0.4).gj(0.5));
            p.add(Layer::noise(Hp, 6500.0, 0.7, 0.02, 0.25).reps(n, 0.15, 0.4).gj(0.9)); p }
        Snd::Omen => { let mut p = world(210, 0.22); p.send(0.5); p.radius(200.0); p.add(Layer::tone(73.4, 1.3, 0.8).env(0.5, 0.4, 0.5)); p.add(Layer::tone(110.0 * [1.0, 1.06, 0.944, 1.0][v], 1.1, 0.5).env(0.6, 0.3, 0.45).vib(0.7, 0.01));
            p.add(Layer::tone(587.3 * vp, 0.12, 0.25).fm(2.4, 1.2, 0.0).env(1.1, 0.0, 0.14)); p.add(Layer::noise(Bp, 400.0, 4.0, 0.6, 0.3).env(0.7, 0.2, 0.4).sweep(900.0, 0.8)); p }
        Snd::FormingStart => { let mut p = world(215, 0.26); p.radius(60.0).send(0.2);
            p.add(Layer::osc(Wave::Saw, 55.0, 0.6, 0.8).to(110.0, 1.6).env(0.6, 1.3, 0.55).filt(Lp, 280.0, 1.5).sweep(1300.0, 1.5)); p.add(Layer::tone(220.0, 0.5, 0.4).to(440.0, 1.6).vib(6.0, 0.01).env(0.7, 1.2, 0.5));
            p.add(Layer::tone(1500.0 * vp, 0.04, 0.22).a(0.004).reps(15, 0.15, 0.5).pj(0.4).rp(1.045).gj(0.5).at(0.2)); p.add(Layer::noise(Bp, 500.0, 2.5, 0.5, 0.25).env(1.5, 0.5, 0.45).sweep(3200.0, 1.4)); p.add(Layer::tone(82.4, 0.5, 0.4).env(0.8, 1.2, 0.5).trem(7.0, 0.3)); p }
        Snd::FormingEnd => { let mut p = world(220, 0.17); p.radius(80.0).send(0.4); let ch = [[587.3, 740.0, 880.0, 1318.5], [523.3, 659.3, 784.0, 1174.7], [587.3, 784.0, 880.0, 1174.7], [554.4, 659.3, 880.0, 1318.5]][v];
            for (i, f) in ch.iter().enumerate() { p.add(Layer::tone(*f, 0.5 - 0.05 * i as f32, 0.55).fm(3.0, 1.3, 0.25).a(0.003).at(0.028 * i as f32)); }
            p.add(Layer::tone(80.0, 0.22, 0.9).to(48.0, 0.1).a(0.002)); p.add(Layer::noise(Hp, 5000.0, 0.7, 0.18, 0.18).a(0.004)); p.add(Layer::tone(2637.0, 0.12, 0.16).reps(6, 0.07, 0.4).rp(0.9).rg(0.8).pj(0.1).at(0.12)); p }
        Snd::Cast => { let mut p = world(180, 0.28); p.radius(40.0).send(0.2); p.add(Layer::noise(Bp, 500.0, 2.0, 0.13, 0.8).env(0.07, 0.02, 0.13).sweep(3600.0 * vp, 0.12)); p.add(Layer::tone(1046.5 * vp * pitch, 0.45, 0.6).fm(3.01, 2.0, 0.12).a(0.004).at(0.07));
            p.add(Layer::tone(1568.0 * vp * pitch, 0.35, 0.35).fm(2.0, 1.0, 0.1).at(0.12)); p.add(Layer::tone(140.0, 0.1, 0.5).to(70.0, 0.06).at(0.07)); return p; }
        Snd::Miscast => { let mut p = world(185, 0.28); p.radius(40.0).send(0.2); p.add(Layer::tone(920.0 * vp, 0.35, 0.7).to(300.0, 0.25).fm(1.41, 4.0, 0.3).a(0.004)); p.add(Layer::tone(973.0 * vp, 0.3, 0.4).to(260.0, 0.3).fm(2.76, 2.0, 0.3));
            p.add(Layer::noise(Hp, 3000.0, 0.7, 0.018, 0.5).reps(9, 0.03, 0.7).gj(0.6).at(0.1)); p.add(Layer::osc(Wave::Saw, 71.0, 0.22, 0.7).filt(Lp, 420.0, 1.0).trem(37.0, 0.6).a(0.01)); p }
        Snd::Fizz => { let mut p = world(120, 0.2); p.add(Layer::noise(Hp, 3200.0, 0.7, 0.02, 0.8).reps(10, 0.03, 0.7).rg(0.88).gj(0.6)); p.add(Layer::noise(Bp, 5000.0, 2.0, 0.25, 0.4).env(0.01, 0.05, 0.2).sweep(2000.0, 0.2)); p }
        Snd::Thunder => { let mut p = world(230, 0.55); p.radius(4000.0).send(0.25); let far = v >= 2;
            p.add(Layer::noise(Hp, 1500.0, 0.7, 0.07, if far { 0.15 } else { 0.6 }).a(0.002).reps(3, 0.07, 0.6).rg(0.7).gj(0.4)); p.add(Layer::noise(Lp, 190.0, 0.8, 1.5, 1.0).env(0.04, 0.6, if far { 0.9 } else { 0.7 }).sweep(70.0, 1.2));
            p.add(Layer::noise(Lp, 120.0, 0.8, 2.0, 0.8).env(0.3, 0.5, 0.8).trem(3.1 * r.jit(0.2), 0.55).at(0.5)); p.add(Layer::tone(46.0, 1.4, 0.5).to(34.0, 0.8).env(0.03, 0.3, 0.6)); p.add(Layer::noise(Bp, 420.0, 0.8, 0.5, 0.3).env(0.01, 0.2, 0.5).reps(2, 0.45, 0.4).rg(0.6)); p }
        Snd::Explode => { let mut p = world(240, 0.32); p.radius(180.0).send(0.2); p.add(Layer::tone(72.0 * vp, 0.5, 1.0).to(28.0, 0.25).a(0.002)); p.add(Layer::noise(Lp, 2600.0, 0.8, 0.5, 0.9).a(0.002).sweep(180.0, 0.22)); p.add(Layer::noise(Hp, 2000.0, 0.7, 0.04, 0.5).a(0.001));
            p.add(Layer::noise(Bp, 1500.0, 1.0, 0.03, 0.25).reps(10, 0.07, 0.8).rg(0.85).cj(0.5).gj(0.5).at(0.2)); p.add(Layer::noise(Lp, 300.0, 0.8, 0.8, 0.5).env(0.1, 0.2, 0.8).trem(5.0, 0.4).at(0.1)); p }
        Snd::Rain => { let mut p = world(40, 0.2); p.add(Layer::noise(Hp, 3600.0, 0.7, 0.3, 0.5).env(0.2, 0.5, 0.3)); p.add(Layer::noise(Bp, 2500.0, 3.0, 0.008, 1.0).reps(22, 0.05, 0.9).cj(0.6).gj(0.7)); p.add(Layer::noise(Bp, 900.0, 2.0, 0.012, 0.5).reps(10, 0.11, 0.9).cj(0.5).gj(0.6)); p }
        Snd::Wind => { let mut p = world(40, 0.4); p.add(Layer::noise(Bp, 320.0, 1.4, 0.8, 1.0).env(0.7, 0.3, 0.8).sweep(760.0 * vp, 0.6)); p.add(Layer::noise(Bp, 1150.0 * vp, 9.0, 0.6, 0.25).env(0.9, 0.1, 0.6).sweep(1500.0 * vp, 0.8)); p.add(Layer::noise(Hp, 4500.0, 0.7, 0.5, 0.06).env(0.8, 0.2, 0.5)); p }
        Snd::Fire | Snd::Ignite => { let mut p = world(60, 0.36); let ig = s == Snd::Ignite;
            if ig { p.add(Layer::noise(Bp, 500.0, 1.0, 0.15, 1.0).env(0.03, 0.05, 0.18).sweep(2400.0, 0.12)); p.add(Layer::tone(110.0, 0.1, 0.5).to(60.0, 0.06)); }
            p.add(Layer::noise(Lp, 520.0, 0.8, 0.3, 0.6).env(0.1, if ig { 0.3 } else { 1.0 }, 0.3).trem(6.3, 0.4)); p.add(Layer::noise(Bp, 2100.0, 1.0, 0.006, 1.0).reps(if ig { 6 } else { 15 }, 0.095, 0.9).cj(0.6).gj(0.7).at(0.05));
            p.add(Layer::tone(320.0, 0.01, 0.6).a(0.0008).reps(5, 0.27, 0.8).pj(0.4).gj(0.5).at(0.1)); p.add(Layer::noise(Hp, 5000.0, 0.7, 0.004, 0.5).reps(9, 0.15, 0.9).gj(0.7)); p }
        Snd::Howl => { let mut p = world(200, 0.3); p.radius(260.0).send(0.3); let f = 300.0 * vp * pitch * r.jit(0.03); let top = f * [1.5, 1.42, 1.6, 1.34][v]; let len = [1.3, 1.0, 1.6, 1.15][v];
            let vv = Layer::tone(f, 0.5, 1.0).to(top, 0.32).fm(1.0, 1.5, 0.0).vib(5.6, 0.011).env(0.22, len, 0.3).bend(len + 0.1, -0.75);
            p.add(vv); p.add(Layer { gain: 0.5, wave: Wave::Saw, ..vv }.filt(Bp, 950.0, 2.5)); p.add(Layer { gain: 0.22, wave: Wave::Saw, ..vv }.filt(Bp, 1900.0, 3.5)); p.add(Layer::noise(Bp, 1300.0, 1.5, 0.4, 0.06).env(0.3, len, 0.4)); return p; }
        Snd::Growl | Snd::Purr => { let pu = s == Snd::Purr; let mut p = world(130, if pu { 0.16 } else { 0.32 }); let f = if pu { 46.0 } else { 78.0 } * vp * pitch; let rate = if pu { 24.0 } else { 29.0 * r.jit(0.1) };
            let vv = Layer::osc(Wave::Saw, f * 1.08, 0.2, 1.0).to(f, 0.2).env(0.07, if pu { 0.9 } else { 0.42 }, 0.2).trem(rate, 0.78);
            p.add(vv.filt(Bp, 480.0, 2.0)); p.add(Layer { gain: 0.55, ..vv }.filt(Bp, 1100.0, 2.5)); p.add(Layer { gain: 0.5, ..vv }.filt(Lp, 220.0, 0.8)); p.add(Layer::noise(Lp, 850.0, 0.8, 0.2, 0.25).env(0.07, 0.4, 0.2).trem(rate, 0.7)); return p; }
        Snd::Squeak => { let mut p = world(110, 0.17); let f = 1750.0 * vp * pitch; p.add(Layer::tone(f, 0.045, 1.0).to(f * 1.5, 0.018).fm(2.0, 0.7, 0.03).a(0.004).bend(0.045, -7.0).reps(1 + (v as u8 & 1), 0.11, 0.2).pj(0.08)); p.add(Layer::noise(Bp, f * 2.0, 2.0, 0.01, 0.12)); return p; }
        Snd::Flap => { let mut p = world(90, 0.5); let n = 3 + v as u8; p.add(Layer::noise(Lp, 750.0 * vp, 0.8, 0.045, 1.0).a(0.012).reps(n, 0.13, 0.15).rg(0.88).sweep(300.0, 0.04)); p.add(Layer::noise(Bp, 1900.0, 1.0, 0.02, 0.3).a(0.01).reps(n, 0.13, 0.15).rg(0.88).cj(0.3)); p }
        Snd::Bird => { let mut p = world(60, 0.17); p.radius(60.0).send(0.15); let f = [2900.0, 4300.0, 2300.0, 3500.0][v] * pitch * r.jit(0.08);
            match v {
                0 => { p.add(Layer::tone(f * 1.25, 0.035, 1.0).to(f, 0.02).a(0.008).reps(6, 0.13, 0.2).pj(0.22).gj(0.2)); p.add(Layer::tone(f * 2.5, 0.02, 0.12).to(f * 2.0, 0.02).reps(6, 0.13, 0.2).pj(0.22)); }
                1 => { p.add(Layer::tone(f, 0.02, 1.0).to(f * 0.8, 0.012).a(0.004).reps(13, 0.055, 0.1).rp(0.985).rg(0.97)); }
                2 => { p.add(Layer::tone(f, 0.09, 1.0).to(f * 1.12, 0.1).env(0.02, 0.1, 0.06).vib(28.0, 0.012).reps(2, 0.34, 0.1).rp(1.26)); p.add(Layer::tone(f * 1.5, 0.08, 0.8).to(f * 1.33, 0.1).env(0.02, 0.14, 0.07).at(0.7)); }
                _ => { p.add(Layer::tone(f, 0.03, 1.0).to(f * 1.3, 0.03).a(0.006).reps(4, 0.2, 0.1).rp(0.94)); p.add(Layer::tone(f * 0.8, 0.03, 0.9).to(f * 0.66, 0.03).a(0.006).reps(4, 0.2, 0.1).at(0.1).rp(0.94)); }
            }
            return p; }
        Snd::Chirp => { let mut p = world(50, 0.15); let f = 3300.0 * vp * pitch; p.add(Layer::tone(f, 0.025, 1.0).to(f * 1.3, 0.02).a(0.005).reps(1 + v as u8 % 3, 0.085, 0.2).pj(0.1)); return p; }
        Snd::Caw => { let mut p = world(110, 0.26); p.radius(70.0); let f = 520.0 * vp * pitch; let vv = Layer::osc(Wave::Saw, f * 1.1, 0.06, 1.0).to(f * 0.85, 0.12).env(0.012, 0.14, 0.06).trem(58.0, 0.6).reps(2 + (v as u8 & 1), 0.34, 0.1).rg(0.9);
            p.add(vv.filt(Bp, 1350.0, 2.5)); p.add(Layer { gain: 0.7, ..vv }.filt(Bp, 2500.0, 3.0)); p.add(Layer::noise(Bp, 2000.0, 1.0, 0.06, 0.2).env(0.01, 0.12, 0.06).reps(2 + (v as u8 & 1), 0.34, 0.1)); return p; }
        Snd::Hoot => { let mut p = world(100, 0.24); p.radius(90.0).send(0.3); let f = 395.0 * vp * pitch; p.add(Layer::tone(f, 0.09, 1.0).to(f * 0.95, 0.2).env(0.04, 0.17, 0.09).reps(3, [0.33, 0.5, 0.4, 0.33][v], 0.05).rg(0.95)); p.add(Layer::tone(f * 2.0, 0.07, 0.1).env(0.04, 0.15, 0.07).reps(3, [0.33, 0.5, 0.4, 0.33][v], 0.05)); p.add(Layer::noise(Bp, f * 1.2, 3.0, 0.08, 0.1).env(0.04, 0.15, 0.08).reps(3, [0.33, 0.5, 0.4, 0.33][v], 0.05)); return p; }
        Snd::Croak => { let mut p = world(90, 0.22); let f = 150.0 * vp * pitch; let vv = Layer::osc(Wave::Pulse, f, 0.05, 1.0).env(0.01, 0.2, 0.05).trem(23.0, 0.9).reps(1 + (v as u8 & 1), 0.38, 0.1);
            p.add(vv.filt(Bp, 780.0, 3.5)); p.add(Layer { gain: 0.5, ..vv }.filt(Bp, 1700.0, 4.0)); p.add(Layer { gain: 0.5, ..vv }.filt(Lp, 260.0, 0.8)); return p; }
        Snd::Hum | Snd::Buzz => { let bz = s == Snd::Buzz; let mut p = world(70, 0.14); let f = if bz { 235.0 } else { 188.0 } * vp * pitch;
            let vv = Layer::osc(Wave::Saw, f, 0.25, 1.0).env(0.15, if bz { 0.5 } else { 0.95 }, 0.25).vib(6.8, 0.03).trem(23.0, 0.3);
            p.add(vv.filt(Lp, 950.0, 1.0)); p.add(Layer { f0: f * 1.027, f1: f * 1.027, gain: 0.7, ..vv }.filt(Lp, 800.0, 1.0)); p.add(Layer { gain: 0.3, ..vv }.filt(Bp, 2400.0, 2.0)); return p; }
        Snd::DoorOpen | Snd::DoorClose => { let op = s == Snd::DoorOpen; let mut p = world(130, 0.26);
            let (a, b) = if op { (150.0, 260.0) } else { (250.0, 140.0) };
            p.add(Layer::osc(Wave::Saw, a * vp, 0.06, 0.6).to(b * vp, 0.12).env(0.03, 0.14, 0.06).trem(34.0 * r.jit(0.2), 0.8).filt(Bp, 1100.0, 3.0));
            let t = if op { 0.0 } else { 0.24 };
            p.add(Layer::tone(430.0 * vp, 0.05, 0.8).a(0.0008).at(t)); p.add(Layer::tone(170.0, 0.05, 0.7).to(120.0, 0.03).at(t)); p.add(Layer::noise(Bp, 1250.0, 1.2, 0.014, 0.5).at(t)); p }
        Snd::Twang => { let mut p = world(150, 0.26); let f = 196.0 * vp; p.add(Layer::tone(f * 1.2, 0.12, 1.0).to(f, 0.02).fm(2.0, 1.5, 0.04).a(0.001).vib(31.0, 0.02)); p.add(Layer::tone(f * 3.0, 0.05, 0.3).a(0.001)); p.add(Layer::noise(Bp, 3000.0, 1.0, 0.05, 0.35).env(0.004, 0.0, 0.05).sweep(900.0, 0.04)); p }
        Snd::Thunk => { let mut p = world(150, 0.36); p.add(Layer::tone(300.0 * vp, 0.04, 1.0).to(170.0, 0.02).a(0.0008)); p.add(Layer::tone(620.0 * vp, 0.03, 0.4).a(0.0008)); p.add(Layer::noise(Bp, 1400.0, 1.0, 0.012, 0.5)); p.add(Layer::tone(95.0, 0.09, 0.3).vib(38.0, 0.05).at(0.01)); p }
        Snd::Heartbeat => { let mut p = Patch::new(Bus::Ui, 200, 0.4); p.add(Layer::tone(80.0, 0.07, 1.0).to(45.0, 0.04).a(0.004)); p.add(Layer::tone(72.0, 0.06, 0.75).to(42.0, 0.04).a(0.004).at(0.27)); p.add(Layer::noise(Lp, 180.0, 0.8, 0.03, 0.4).reps(2, 0.27, 0.0)); p }
        Snd::Spell(vb, el, st) => return crate::extra::spell(crate::extra::VERBS[vb as usize % 12], ws_types::SpellForm::Bolt, crate::extra::ELEMS[el as usize % 11], [crate::extra::Stage::Cast, crate::extra::Stage::Travel, crate::extra::Stage::Impact][st as usize % 3], 0.5, var, r),
        Snd::Blip => { let mut p = world(60, 0.1); p.add(Layer::tone(660.0 * vp, 0.04, 1.0).a(0.004)); p.add(Layer::tone(1320.0 * vp, 0.02, 0.2).a(0.004)); p }
        other => return crate::extra::build(other, var, r, pitch),
    };
    pa.pitch(pitch);
    pa
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn keys_parse_to_their_own_recipe() {
        let mut seen = std::collections::HashSet::new();
        for k in KEYS { let s = parse(k); assert_ne!(s, Snd::Blip, "{k}"); assert!(seen.insert(s), "{k} shares a recipe"); }
    }
    #[test] fn unknown_keys_fall_back_by_prefix() {
        assert_eq!(parse("dig_deepstone"), Snd::Impact(Act::Dig, Mat::Stone));
        assert_eq!(parse("break_paleleaf_log"), Snd::Impact(Act::Break, Mat::Wood));
        assert_eq!(parse("step_whatever"), Snd::Impact(Act::Step, Mat::Soil));
        assert_eq!(parse("bell_small"), Snd::Bell);
        assert_eq!(parse("howl_far_away"), Snd::Howl);
        assert_eq!(parse("cry_giant_death"), Snd::Cry(BodyPlan::Giant, Call::Death));
        assert_eq!(parse("zzz"), Snd::Blip);
        assert_eq!(parse(""), Snd::Blip);
    }
    #[test] fn patches_are_bounded() {
        let mut r = Xs::new(5);
        for k in KEYS { for v in 0..VARIATIONS { let p = build(parse(k), v, &mut r, 1.0); assert!(p.n > 0 && p.dur() < 12.0 && p.gain > 0.0 && p.gain <= 1.0, "{k}"); } }
    }
}

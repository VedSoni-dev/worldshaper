//! A scripted player for headless runs, tests and benchmarks. A pure function of the world it is shown,
//! so the same world always gets the same commands.
use crate::world::World;
use ws_types::*;

/// Commands for the next tick: wander, sprint, jump over things, dig, build, craft, eat, talk, describe, fuse.
pub fn scripted(w: &World, out: &mut Vec<Command>) {
    out.clear();
    let t = w.tick + 1; let p = &w.player;
    if p.dead { if t.is_multiple_of(40) { out.push(Command::Respawn); } return; }
    let phase = (t / 240) % 10;
    let heading = (t / 240) as f32 * 0.83 + ((t % 240) as f32 / 240.0 - 0.5) * 0.5;
    let standing = matches!(phase, 3 | 7);
    let stuck = !standing && p.on_ground && p.vel.x.abs() + p.vel.z.abs() < 0.5;
    let pitch = if standing { -1.1 } else { -0.35 };
    out.push(Command::Move(MoveInput { dir: [0.0, if standing { 0.0 } else { 1.0 }], yaw: heading, pitch, jump: stuck || p.in_water || t.is_multiple_of(53), sprint: phase == 1 || phase == 5, crouch: false, rise: 0.0 }));
    match t % 240 { 5 if phase == 3 => { out.push(Command::SelectSlot(0)); out.push(Command::Dig(true)); } 200 if phase == 3 => out.push(Command::Dig(false)), _ => {} }
    if phase == 7 && t.is_multiple_of(12) { out.push(Command::SelectSlot(1)); out.push(Command::Place); }
    if phase == 2 && t % 60 == 30 { out.push(Command::Attack); }
    match t {
        150 => out.push(Command::Say { to: EntityId::NONE, words: "The moon is a god and it watches the valley.".into() }),
        400 => {
            // the first hand recipe the pack can pay for
            let r = w.inv.known.iter().filter_map(|k| w.reg.recipe(*k)).find(|r| r.station == StationKind::Hand && r.material_units == 0 && ws_create::craft_plan(r, 1, &w.inv.slots[..ARMOR_AT], None, &w.reg).is_some());
            if let Some(r) = r { out.push(Command::Craft { recipe: r.key, count: 1, material: 255 }); }
        }
        // creations need the maker to stay put while they form: these fall in standing phases
        730 => out.push(Command::Describe { words: "a glowing blue mushroom".into() }),
        1700 => out.push(Command::Fuse { a: 1, b: 2, binder: 255 }),
        1500 => { out.push(Command::SelectSlot(3)); out.push(Command::Eat { slot: 3 }); }
        2000 => out.push(Command::DropSlot { slot: 2, all: false }),
        2600 => out.push(Command::MoveStack { from: 1, to: 12, count: 4 }),
        3130 => out.push(Command::Describe { words: "a tiny angry woolback that glows".into() }),
        _ => {}
    }
    if t % 600 == 300 { out.push(Command::Use); }
}

/// What the long-run wanderer remembers between ticks.
#[derive(Clone, Debug, Default)]
pub struct Wanderer { pub heading: f32, stuck: u32, blocked: u32, pause_until: u64, pub deaths: u32, pub turns: u32, was_dead: bool, anchor: [f32; 2], dig_until: u64, tower_until: u64, /** metres between the three-second checks, summed */ pub walked: f32 }

/// A traveller for soak runs: keeps a heading for minutes at a time so that the world streams past, climbs,
/// swims and turns away from what it cannot pass, and now and then stops to dig, build, eat, talk, cast and make
/// things. Deterministic: its only inputs are the world and its own memory.
pub fn wander(w: &World, m: &mut Wanderer, out: &mut Vec<Command>) {
    out.clear();
    let t = w.tick + 1; let p = &w.player;
    if p.dead {
        if !m.was_dead { m.was_dead = true; m.deaths += 1; }
        if t.is_multiple_of(40) { out.push(Command::Respawn); }
        return;
    }
    m.was_dead = false;
    // a new leg every three minutes, mostly onward
    if t % 3600 == 1 { let mut r = Rng::new(w.seed, t, 0x77A2, 1); m.heading += r.frange(-0.9, 0.9); m.turns += 1; }
    let moving = t >= m.pause_until;
    let slow = p.vel.x.abs() + p.vel.z.abs() < 0.6;
    if moving && slow && !p.in_water { m.stuck += 1; } else { m.stuck = 0; }
    // every three seconds: have we got anywhere? If not go round; after four tries dig through
    if t.is_multiple_of(60) {
        let d = ((p.pos.x - m.anchor[0]).powi(2) + (p.pos.z - m.anchor[1]).powi(2)).sqrt();
        m.anchor = [p.pos.x, p.pos.z]; m.walked += d.min(20.0);
        if moving && d < 1.5 { m.blocked += 1; m.heading += if m.blocked.is_multiple_of(2) { 1.3 } else { -0.8 }; if m.blocked % 8 == 7 { m.tower_until = t + 120; } else if m.blocked % 4 == 3 { m.dig_until = t + 90; } } else if d > 6.0 { m.blocked = 0; }
    }
    let digging = t < m.dig_until;
    // in a pit: stack blocks under the feet until it is a pit no more
    let tower = t < m.tower_until;
    if t + 1 == m.dig_until { out.push(Command::Dig(false)); }
    let night = w.time.is_night();
    out.push(Command::Move(MoveInput { dir: [0.0, if moving && !tower { 1.0 } else { 0.0 }], yaw: m.heading, pitch: if tower { -1.5 } else if digging { -0.15 } else if moving { -0.3 } else { -0.7 }, jump: tower || (moving && !digging && (m.stuck > 2 || p.in_water || t.is_multiple_of(97))), sprint: moving && (t / 1200).is_multiple_of(3), crouch: false, rise: 0.0 }));
    if digging && t % 30 == 1 { out.push(Command::SelectSlot(0)); out.push(Command::Dig(true)); }
    if tower && t % 10 == 3 && let Some(slot) = (0..HOTBAR as u8).find(|s| w.inv.get(*s).is_some_and(|x| x.thing.kind == ThingKind::Block && w.reg.bprops(w.reg.block_id(x.thing.key)).get(Prop::Solid) >= 50)) { out.push(Command::SelectSlot(slot)); out.push(Command::Place); }
    // a stop every five minutes
    if t.is_multiple_of(6000) { m.pause_until = t + 260; }
    let since = t % 6000;
    match since {
        10 => { out.push(Command::SelectSlot(0)); out.push(Command::Dig(true)); }
        45 => out.push(Command::Dig(false)),
        160 => { if let Some(slot) = (0..HOTBAR as u8).find(|s| w.inv.get(*s).is_some_and(|x| x.thing.kind == ThingKind::Block)) { out.push(Command::SelectSlot(slot)); } }
        170 | 180 | 190 => out.push(Command::Place),
        200 => out.push(Command::Say { to: EntityId::NONE, words: if (t / 6000).is_multiple_of(2) { "Rain follows whoever sings to the river.".into() } else { "The stones on the hill are older than the valley.".into() } }),
        210 => { if let Some(s) = p.spells.get(((t / 6000) as usize) % p.spells.len().max(1)) { out.push(Command::Cast { spell: s.key }); } }
        _ => {}
    }
    // eat when hungry, whatever there is
    if p.food < 50_000 && t.is_multiple_of(50) && let Some(slot) = (0..ARMOR_AT as u8).find(|s| w.inv.get(*s).is_some_and(|x| w.reg.props(x.thing).get(Prop::Edible) > 0)) { out.push(Command::Eat { slot }); }
    // light the way at night if there is something to light it with
    if night && t % 1200 == 600 && let Some(slot) = (0..HOTBAR as u8).find(|s| w.inv.get(*s).is_some_and(|x| x.thing.kind == ThingKind::Block && w.reg.props(x.thing).get(Prop::Glow) >= 30)) { out.push(Command::SelectSlot(slot)); out.push(Command::Place); }
    // once an hour: make something while standing still
    match t % 72_000 { 6020 => out.push(Command::Describe { words: ["a glowing blue mushroom", "a stone that hums at night", "a tiny angry woolback that glows", "a sword made of ice", "a tree that grows gold apples"][((t / 72_000) % 5) as usize].into() }), 12_020 => out.push(Command::Fuse { a: 1, b: 2, binder: 255 }), _ => {} }
    if t % 2400 == 1200 { out.push(Command::Use); }
}

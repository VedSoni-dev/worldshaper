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

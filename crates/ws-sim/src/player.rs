//! The player: movement feel, digging, placing, using, fighting, vitals, death and cairns.
use crate::{inventory, physics::{self, Body}, rules::{self, Fire, Host}, world::{Chest, World}};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ws_types::*;

pub const HALF_W: f32 = 0.3;
pub const HEIGHT: f32 = 1.8;
pub const HEIGHT_CROUCH: f32 = 1.5;
pub const EYE: f32 = 1.62;
pub const EYE_CROUCH: f32 = 1.32;
pub const WALK: f32 = 4.3;
pub const SPRINT: f32 = 6.0;
pub const CROUCH: f32 = 1.5;
pub const SWIM: f32 = 2.5;
pub const FLY: f32 = 10.0;
pub const FLY_FAST: f32 = 25.0;
/// Clears 1.25 m under base gravity.
pub const JUMP_V: f32 = 8.4;
pub const REACH: f32 = 4.5;
pub const REACH_ENTITY: f32 = 3.0;
/// Vitals are milli-units: 100_000 = full.
pub const FULL: i32 = 100_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    /// Feet centre.
    pub pos: Vec3, pub prev: Vec3, pub vel: Vec3, pub yaw: f32, pub pitch: f32,
    pub on_ground: bool, pub in_water: bool, pub flying: bool, pub crouching: bool, pub sprinting: bool, pub climbing: bool,
    pub eye: f32, pub ground: BlockId,
    /// Body scale from the Size property: 1 = a person. Shrinking and growing spells change it.
    pub scale: f32,
    pub hp: i32, pub hp_max: i32, pub food: i32, pub stamina: i32, pub breath: i32,
    /// Personal properties: `base_props` plus what rules changed (the rule engine writes these and keeps the ledger).
    pub props: Props, pub flags: u8,
    /// What counts right now: `props` plus what is worn and held. Refreshed every tick; read this, not `props`.
    pub eff: Props,
    pub dead: bool, pub bed: Option<BlockPos>, pub spawn: Vec3, pub spawn_yaw: f32,
    pub invuln: u16, pub hurt_at: u64, pub hurt_flash: u8,
    pub input: MoveInput,
    pub coyote: u8, pub jump_buf: u8, pub jump_was: bool, pub air_peak: f32, pub still_ticks: u16, pub idle_ticks: u32, pub step_acc: f32,
    pub digging: bool, pub dig_at: Option<BlockPos>, pub dig_progress: u16, pub dig_need: u16, pub dig_idle: u8, pub swing: u8, pub attack_cd: u8, pub hold_ticks: u16, pub use_cd: u8,
    pub target: Option<(BlockPos, Face)>, pub target_entity: EntityId,
    pub selected: u8,
    /// (slot, ticks left)
    pub eating: Option<(u8, u8)>,
    pub sleeping: bool,
    pub winded: u16, pub queasy: u16, pub poison: u16,
    pub spells: Vec<SpellDef>, pub spell: u8, pub spell_cd: u16,
    pub cairns: Vec<BlockPos>,
    pub moved_cm: u32, pub biome: Sym, pub biome_wait: u8, pub landmarks: Vec<Sym>,
    pub talk: EntityId, pub crate_open: Option<BlockPos>, pub mounted: EntityId,
    /// The pack animal whose bags are open, and metres swum since the last swim event.
    pub pack_open: EntityId, pub swum_cm: u32,
    /// Tick of the last "not yet" toast, so that it is not repeated every click.
    pub refused_at: u64,
    pub hint: String, pub hint_until: u64,
    /// Logs still to topple, top first, then the leaves that have lost their tree.
    pub felling: Vec<BlockPos>,
    /// The spell being drawn in the air and the ticks until it is let go.
    /// Saved in a blob of its own ("hands"): this struct is written by position and old worlds must still open.
    #[serde(skip)] pub casting: Option<(Sym, u8)>,
    /// Blocks placed per 16 m cell: (count, sum of x, y, z) for base detection.
    pub placed: BTreeMap<(i32, i32), (u32, [i64; 3])>,
    /// Blocks ever placed, and that count when the bases were last worked out.
    pub placed_total: u32, pub bases_total: u32,
    /// Where landmarks were last looked up.
    pub marks_at: BlockPos,
    pub populated: bool,
}
impl Default for Player {
    fn default() -> Self {
        Player { pos: Vec3::new(0.5, 100.0, 0.5), prev: Vec3::new(0.5, 100.0, 0.5), vel: Vec3::ZERO, yaw: 0.0, pitch: 0.0, on_ground: false, in_water: false, flying: false, crouching: false, sprinting: false, climbing: false,
            eye: EYE, ground: BlockId::AIR, scale: 1.0, hp: FULL, hp_max: FULL, food: FULL, stamina: FULL, breath: 300, props: base_props(), flags: 0, eff: base_props(),
            dead: false, bed: None, spawn: Vec3::new(0.5, 100.0, 0.5), spawn_yaw: 0.0, invuln: 0, hurt_at: 0, hurt_flash: 0, input: MoveInput::default(),
            coyote: 0, jump_buf: 0, jump_was: false, air_peak: 0.0, still_ticks: 0, idle_ticks: 0, step_acc: 0.0, digging: false, dig_at: None, dig_progress: 0, dig_need: 0, dig_idle: 0, swing: 0, attack_cd: 0, hold_ticks: 0, use_cd: 0,
            target: None, target_entity: EntityId::NONE, selected: 0, eating: None, sleeping: false, winded: 0, queasy: 0, poison: 0, spells: Vec::new(), spell: 0, spell_cd: 0, cairns: Vec::new(),
            moved_cm: 0, biome: Sym::NONE, biome_wait: 0, landmarks: Vec::new(), talk: EntityId::NONE, crate_open: None, mounted: EntityId::NONE, pack_open: EntityId::NONE, swum_cm: 0, refused_at: 0, hint: String::new(), hint_until: 0, felling: Vec::new(), casting: None, placed: BTreeMap::new(), placed_total: 0, bases_total: 0, marks_at: BlockPos::new(WORLD_LIMIT - 1, 0, WORLD_LIMIT - 1), populated: false }
    }
}
/// What a person is before gear, food and magic: walks 4.3 m/s (Speed 54), jumps 1.25 m (Jump 31).
pub fn base_props() -> Props { Props::of(&[(Prop::Alive, 100), (Prop::Speed, 54), (Prop::Jump, 31), (Prop::Swimming, 40), (Prop::Mass, BASE_MASS), (Prop::Size, BASE_SIZE), (Prop::Flammable, 15), (Prop::Smart, 100), (Prop::Senses, 60)]) }
/// Size of a person 1.8 m tall (body scale = 0.25 + 3.75 x Size / 100 metres).
pub const BASE_SIZE: u8 = 41;
/// As heavy as a villager, so that pushes, kicks and gusts throw both alike.
pub const BASE_MASS: u8 = 30;
/// Properties of worn and held things that pass to the wearer as they are (the rest act through their rules).
const GEAR: [Prop; 14] = [Prop::Swimming, Prop::Buoyant, Prop::Mass, Prop::Charged, Prop::Glow, Prop::Charm, Prop::Stealth, Prop::Speed, Prop::Jump, Prop::Levity, Prop::Slick, Prop::Burrow, Prop::Flying, Prop::Dread];

/// `props` plus the passive properties of the four worn pieces and the selected item.
pub fn refresh_eff(w: &mut World) {
    let mut e = w.player.props;
    for slot in [w.player.selected as usize, ARMOR_AT, ARMOR_AT + 1, ARMOR_AT + 2, ARMOR_AT + 3] {
        let Some(st) = w.inv.slots.get(slot).filter(|s| !s.is_empty() && s.thing.kind == ThingKind::Item) else { continue };
        let Some(ix) = w.reg.item_ix.get(&st.thing.key) else { continue };
        let Some(ip) = w.reg.eff_items.get(*ix as usize) else { continue };
        for p in GEAR { let v = ip.get(p); if v > 0 { e.set(p, e.get(p).saturating_add(v)); } }
    }
    w.player.eff = e;
}

/// `Every` rules of what is worn and held (cloaks, staffs, lantern belts): the item is the host, you are Owner and Other.
fn gear_rules(w: &mut World) {
    let reg = w.reg.clone(); let tick = w.tick;
    let at = BlockPos::from_vec(w.player.pos);
    for slot in [w.player.selected as usize, ARMOR_AT, ARMOR_AT + 1, ARMOR_AT + 2, ARMOR_AT + 3] {
        let Some(key) = w.inv.slots.get(slot).filter(|s| !s.is_empty() && s.thing.kind == ThingKind::Item).map(|s| s.thing.key) else { continue };
        let Some(d) = reg.item(key) else { continue };
        for r in &d.rules {
            let Trigger::Every { ticks } = r.on else { continue };
            if !(tick + slot as u64).is_multiple_of(ticks.max(limits::MIN_EVERY) as u64) { continue; }
            let (te, tp) = (w.player.target_entity, w.player.target.map(|t| t.0).unwrap_or(at));
            rules::run(w, std::slice::from_ref(r), Fire::new(&r.on, Host::Item { holder: EntityId::PLAYER, item: key }, at).by(EntityId::PLAYER).aim(te, tp), 100);
        }
    }
}

impl Player {
    #[inline] pub fn height(&self) -> f32 { (if self.crouching { HEIGHT_CROUCH } else { HEIGHT }) * self.scale }
    #[inline] pub fn half_w(&self) -> f32 { (HALF_W * self.scale).min(1.4) }
    #[inline] pub fn eye_pos(&self) -> Vec3 { self.pos + Vec3::new(0.0, self.eye, 0.0) }
    #[inline] pub fn look(&self) -> Vec3 { physics::look_dir(self.yaw, self.pitch) }
}

/// Starting items per `PlayerProfile::kit`: (slot, key, is block, count, material).
const KITS: [&[(u8, &str, bool, u16, &str)]; 3] = [
    &[(1, "plank", true, 16, ""), (2, "torch", true, 4, ""), (3, "bread", false, 3, ""), (4, "paleleaf_sapling", true, 2, ""), (8, "history_book", false, 1, "")],
    &[(8, "history_book", false, 1, "")],
    &[(0, "pick", false, 1, "knapped_chert"), (1, "axe", false, 1, "knapped_chert"), (2, "torch", true, 8, ""), (3, "bread", false, 6, ""), (4, "bedroll", true, 1, ""), (5, "plank", true, 32, ""), (8, "history_book", false, 1, "")],
];

pub fn give_kit(w: &mut World) {
    let kit = KITS[(w.profile.kit as usize).min(KITS.len() - 1)];
    for &(slot, key, block, count, mat) in kit {
        let k = Sym::new(key); let t = if block { Thing::block(k) } else { Thing::item(k) };
        if !w.reg.exists(t) { continue; }
        let mut st = ItemStack::new(t, count); if !mat.is_empty() { st.material = Sym::new(mat); }
        w.inv.slots[slot as usize] = st;
    }
    w.inv.touch();
}

// ------------------------------------------------------------------ movement

pub fn step(w: &mut World) {
    if w.player.dead { w.player.prev = w.player.pos; w.player.vel = Vec3::ZERO; return; }
    let inp = w.player.input;
    let creative = w.settings.mode == GameMode::Creative;
    {
        let p = &mut w.player;
        p.prev = p.pos; p.yaw = inp.yaw; p.pitch = inp.pitch.clamp(-1.55, 1.55);
        if p.hurt_flash > 0 { p.hurt_flash -= 1; }
        if p.invuln > 0 { p.invuln -= 1; }
        if p.attack_cd > 0 { p.attack_cd -= 1; }
        if p.use_cd > 0 { p.use_cd -= 1; }
        if p.spell_cd > 0 { p.spell_cd -= 1; }
        if p.winded > 0 { p.winded -= 1; }
        if p.queasy > 0 { p.queasy -= 1; }
    }
    refresh_eff(w);
    gear_rules(w);
    let moving_input = inp.dir[0] != 0.0 || inp.dir[1] != 0.0 || inp.jump || inp.rise != 0.0;
    if w.player.sleeping { if moving_input { wake(w, false); } else { w.player.vel = Vec3::ZERO; sleep_tick(w); vitals(w, false); return; } }
    // riding: the mount carries the player
    if !w.player.mounted.is_none() {
        let id = w.player.mounted;
        match w.ents.get(id).map(|e| (e.pos, e.height)) {
            Some((mp, mh)) if !inp.crouch => {
                let fwd = physics::look_dir(inp.yaw, 0.0); let right = Vec3::new(-fwd.z, 0.0, fwd.x);
                let wish = right * inp.dir[0] + fwd * inp.dir[1];
                if wish.length_squared() > 0.01 { let to = BlockPos::from_vec(mp + wish.normalize() * 8.0); crate::creatures::set_goal(w, id, GoalKind::Seek, EntityId::NONE, to, 10, if inp.sprint { 160 } else { 100 }); }
                let p = &mut w.player; p.pos = mp + Vec3::new(0.0, mh * 0.8, 0.0); p.vel = Vec3::ZERO; p.on_ground = true; p.in_water = false;
                targeting(w); vitals(w, false); return;
            }
            _ => { w.player.mounted = EntityId::NONE; }
        }
    }
    // Size: grow only where there is room
    { let want = ((0.25 + 3.75 * w.player.eff.get(Prop::Size) as f32 / 100.0) / (0.25 + 3.75 * BASE_SIZE as f32 / 100.0)).clamp(0.3, 2.5);
      let cur = w.player.scale;
      if (want - cur).abs() > 0.005 { let next = cur + (want - cur).clamp(-0.05, 0.05); if next < cur || physics::box_free(w, w.player.pos, (HALF_W * next).min(1.4), HEIGHT * next) { w.player.scale = next; } } }
    let half_w = w.player.half_w();
    let k = physics::contact(w, w.player.pos, half_w, w.player.height());
    let g = physics::gravity(w);
    let reg = w.reg.clone();
    let gp = reg.bprops(w.player.ground);
    let eff = w.player.eff;
    let (slick, bouncy) = (gp.get(Prop::Slick).max(eff.get(Prop::Slick)) as f32 / 100.0, gp.get(Prop::Bouncy) as f32 / 100.0);
    // crouch: can only stand up when there is room
    let want_crouch = inp.crouch && !w.player.flying;
    if want_crouch != w.player.crouching && (want_crouch || physics::box_free(w, w.player.pos, half_w, HEIGHT * w.player.scale)) { w.player.crouching = want_crouch; }
    let height = w.player.height();
    let target_eye = (if w.player.crouching { EYE_CROUCH } else { EYE }) * w.player.scale;
    w.player.eye += (target_eye - w.player.eye) * 0.5;
    let light = if creative { 0 } else { crate::gifts::level(w, Gift::Lightness) };
    // true flight is a gift (or a thing worn): the gift alone spends breath for it
    if !creative && w.player.flying && eff.get(Prop::Flying) == 0 { if light >= 3 && w.player.stamina > 300 { w.player.stamina -= 300; } else { w.player.flying = false; } }

    let fwd = physics::look_dir(inp.yaw, 0.0); let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    let mut wish = right * inp.dir[0].clamp(-1.0, 1.0) + fwd * inp.dir[1].clamp(-1.0, 1.0);
    if wish.length_squared() > 1.0 { wish = wish.normalize(); }
    let jump_edge = inp.jump && !w.player.jump_was; w.player.jump_was = inp.jump;
    if jump_edge { w.player.jump_buf = 3; } else if w.player.jump_buf > 0 { w.player.jump_buf -= 1; }
    if w.player.on_ground { w.player.coyote = 3; } else if w.player.coyote > 0 { w.player.coyote -= 1; }

    let mut body = Body { pos: w.player.pos, vel: w.player.vel, half_w, height, on_ground: w.player.on_ground, ..Body::default() };
    let slow = (100 - k.slow_pct.min(90)) as f32 / 100.0 * (100 - k.sticky.min(90)) as f32 / 100.0 * (100.0 - k.cold as f32 / 2.0) / 100.0 * if w.player.eating.is_some() { 0.6 } else { 1.0 } * (eff.get(Prop::Speed) as f32 / 54.0).clamp(0.2, 1.85);
    let can_sprint = inp.sprint && inp.dir[1] > 0.1 && !w.player.crouching && w.player.winded == 0 && (creative || w.player.stamina > 0) && w.player.food > 6000 || (inp.sprint && w.player.flying);
    let swimming = k.fluid != BlockId::AIR && { let d = fluid_depth(w, w.player.pos, height); d > 0.45 };
    let mut step_up = 0.6; let mut vaulting = false;
    w.player.sprinting = false; w.player.climbing = false;
    if w.player.flying {
        let sp = if inp.sprint { FLY_FAST } else { FLY };
        let target = wish * sp + Vec3::Y * (inp.rise.clamp(-1.0, 1.0) + if inp.jump { 1.0 } else { 0.0 } - if inp.crouch { 1.0 } else { 0.0 }).clamp(-1.0, 1.0) * sp * 0.7;
        body.vel += (target - body.vel) * 0.3;
        step_up = 0.0;
    } else if swimming {
        let sp = SWIM * if can_sprint { 1.35 } else { 1.0 } * slow * (eff.get(Prop::Swimming) as f32 / 40.0).clamp(0.5, 2.5);
        let target = wish * sp;
        body.vel.x += (target.x - body.vel.x) * 0.2; body.vel.z += (target.z - body.vel.z) * 0.2;
        // Buoyant things carry you: 50 holds you up, more lifts
        let vy = if inp.jump { 3.4 } else if inp.crouch { -3.2 } else { -0.7 + eff.get(Prop::Buoyant) as f32 / 50.0 * 0.7 };
        body.vel.y += (vy - body.vel.y) * 0.25;
        w.player.sprinting = can_sprint && wish.length_squared() > 0.01;
    } else if climb_value(w, w.player.pos, height) > 0 && (!w.player.on_ground || inp.dir[1] > 0.0 || inp.jump) {
        let c = climb_value(w, w.player.pos, height) as f32;
        let target = wish * 2.0 * slow;
        body.vel.x += (target.x - body.vel.x) * 0.5; body.vel.z += (target.z - body.vel.z) * 0.5;
        body.vel.y = if inp.jump || inp.dir[1] > 0.1 { 3.0 * c / 100.0 } else if inp.crouch { 0.0 } else { -2.0 };
        w.player.climbing = true;
    } else {
        let sp = if w.player.crouching { CROUCH } else if can_sprint { SPRINT } else { WALK } * slow;
        let target = wish * sp;
        let a = if w.player.on_ground { 0.55 * (1.0 - 0.9 * slick) } else { 0.09 };
        body.vel.x += (target.x - body.vel.x) * a; body.vel.z += (target.z - body.vel.z) * a;
        let lev = eff.get(Prop::Levity) as f32;
        // Lightness 2: holding jump in the air turns a fall into a glide
        let glide = if light >= 2 && inp.jump && !w.player.on_ground && body.vel.y < 0.0 { 0.35 } else { 1.0 };
        body.vel.y = (body.vel.y - g * (1.0 - lev / 50.0) * glide * TICK_DT).max(-physics::TERMINAL * glide);
        w.player.sprinting = can_sprint && w.player.on_ground && wish.length_squared() > 0.01;
        // feet in shallow fluid: holding jump lifts you out onto the bank
        if k.fluid != BlockId::AIR && inp.jump { body.vel.y = body.vel.y.max(3.4); }
        if (w.player.jump_buf > 0 || (inp.jump && w.player.on_ground)) && (w.player.on_ground || w.player.coyote > 0) && k.sticky < 60 {
            body.vel.y = JUMP_V * (eff.get(Prop::Jump) as f32 / 31.0).clamp(0.3, 2.2).sqrt();
            if can_sprint { body.vel.x += wish.x * 0.6; body.vel.z += wish.z * 0.6; }
            w.player.jump_buf = 0; w.player.coyote = 0; body.on_ground = false;
            if !creative { w.player.food -= 20; }
        }
        // crouching never walks off an edge
        if w.player.crouching && w.player.on_ground {
            let d = body.vel * TICK_DT;
            if !has_floor(w, body.pos + Vec3::new(d.x, 0.0, 0.0)) { body.vel.x = 0.0; }
            if !has_floor(w, body.pos + Vec3::new(body.vel.x * TICK_DT, 0.0, d.z)) { body.vel.z = 0.0; }
        }
        // sprinting into a one-block ledge vaults it
        if w.player.sprinting && (creative || w.player.stamina >= 2000) { step_up = 1.05; vaulting = true; }
    }
    // how far the fall was is measured from the highest point since leaving the ground
    if w.player.on_ground || swimming || w.player.climbing || w.player.flying { w.player.air_peak = body.pos.y; } else { w.player.air_peak = w.player.air_peak.max(body.pos.y); }
    physics::move_body(w, &mut body, step_up);
    if vaulting && body.stepped > 0.7 && !creative { w.player.stamina -= 2000; }
    // landing
    if body.fall > 0.0 {
        let h = (w.player.air_peak - body.pos.y).max(0.0) * (g / physics::GRAVITY).clamp(0.1, 3.0);
        w.player.air_peak = body.pos.y;
        let gb = reg.bprops(body.ground);
        let b2 = gb.get(Prop::Bouncy) as f32 / 100.0;
        if h > 3.5 && !swimming && !w.player.flying && w.settings.rules.fall_damage {
            let dmg = (h - 3.5 - if light >= 1 { 4.0 } else { 0.0 }).max(0.0) * 8.0 * (1.0 - b2) * (1.0 + (eff.get(Prop::Mass) as f32 - BASE_MASS as f32) / 100.0).max(0.5) * if light >= 1 { 0.5 } else { 1.0 };
            if dmg >= 1.0 { hurt(w, dmg as u16, DamageKind::Fall, EntityId::NONE); }
        }
        if b2.max(bouncy) >= 0.3 && !inp.crouch && body.fall > 4.0 { body.vel.y = body.fall * b2.max(bouncy); body.on_ground = false; }
        if h > 0.4 { let s = reg.block(body.ground).sound; let at = body.pos; w.sound(at, if s.is_none() { sym!("step_stone") } else { s }, (0.3 + h * 0.1).min(1.0), 0.9); if h > 1.5 { w.fx(at, sym!("dust"), reg.block(body.ground).look.base, 6); } }
    }
    // footsteps and distance
    let moved = Vec3::new(body.pos.x - w.player.pos.x, 0.0, body.pos.z - w.player.pos.z).length();
    w.player.moved_cm += (moved * 100.0) as u32;
    if body.on_ground && !w.player.crouching { w.player.step_acc += moved; let stride = if w.player.sprinting { 2.6 } else { 2.2 }; if w.player.step_acc >= stride { w.player.step_acc = 0.0; let s = reg.block(body.ground).sound; let at = body.pos; w.sound(at, if s.is_none() { sym!("step_stone") } else { s }, 0.35, 1.0); } }
    if swimming { w.player.swum_cm += (moved * 100.0) as u32; if w.player.swum_cm >= 800 { w.player.swum_cm -= 800; let at = BlockPos::from_vec(body.pos); w.emit(at, EntityId::PLAYER, EventKind::Recorded { kind: sym!("swim") }); } }
    if swimming && !w.player.in_water { let at = body.pos; w.sound(at, sym!("splash"), 0.7, 1.0); w.fx(at + Vec3::Y * 0.6, sym!("splash"), 0xBFD8E8, 10); }
    {
        let p = &mut w.player;
        p.pos = body.pos; p.vel = body.vel; p.on_ground = body.on_ground; p.in_water = swimming; p.ground = body.ground;
        if p.flying && body.on_ground && !creative { p.flying = false; }
        // world edge and the void
        let lim = w.settings.size.half_extent() as f32 - 1.0;
        p.pos.x = p.pos.x.clamp(-lim, lim); p.pos.z = p.pos.z.clamp(-lim, lim);
        if p.pos.y < -32.0 { p.pos.y = -32.0; p.vel.y = 0.0; }
        if p.pos.y > 400.0 { p.pos.y = 400.0; }
        let still = moved < 0.002 && !moving_input;
        p.still_ticks = if still { p.still_ticks.saturating_add(1) } else { 0 };
        let acting = moving_input || p.digging || p.eating.is_some();
        p.idle_ticks = if acting { 0 } else { p.idle_ticks + 1 };
    }
    if w.player.pos.y <= -32.0 { hurt(w, 20, DamageKind::Fall, EntityId::NONE); }
    if w.player.idle_ticks > 0 && w.player.idle_ticks.is_multiple_of(200) { let (at, t) = (BlockPos::from_vec(w.player.pos), w.player.idle_ticks); w.emit(at, EntityId::PLAYER, EventKind::IdleFor { ticks: t }); }
    if w.tick.is_multiple_of(20) && w.player.moved_cm >= 100 { let m = (w.player.moved_cm / 100).min(u16::MAX as u32) as u16; w.player.moved_cm %= 100; let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::PLAYER, EventKind::Moved { meters: m }); }
    // touching the world
    if w.tick.is_multiple_of(4) && k.any { let feet = BlockPos::from_vec(w.player.pos + Vec3::new(0.0, 0.1, 0.0)); let at = if w.get_cell(feet).is_air() { feet.down() } else { feet }; if !w.get_cell(at).is_air() { rules::fire(w, Fire::new(&Trigger::Touched { by: Sel::default() }, Host::Cell(at), at).by(EntityId::PLAYER)); } }
    if w.tick.is_multiple_of(10) { touch_damage(w, &k, moved > 0.01); }
    targeting(w);
    acting(w);
    vitals(w, swimming);
    surroundings(w);
}

fn has_floor(w: &World, pos: Vec3) -> bool { !physics::box_free(w, Vec3::new(pos.x, pos.y - 0.55, pos.z), w.player.half_w(), 0.5) }
fn fluid_depth(w: &World, pos: Vec3, height: f32) -> f32 {
    let mut d = 0.0; let (y0, y1) = (pos.y.floor() as i32, (pos.y + height).floor() as i32);
    for y in y0..=y1 { let c = w.get_cell(BlockPos::new(pos.x.floor() as i32, y, pos.z.floor() as i32)); if !c.is_air() && w.reg.bprops(c.block()).has(Prop::Fluid) { d += ((y as f32 + 1.0).min(pos.y + height) - (y as f32).max(pos.y)).max(0.0); } }
    d / height
}
fn climb_value(w: &World, pos: Vec3, height: f32) -> u8 {
    let mut v = 0; let (y0, y1) = (pos.y.floor() as i32, (pos.y + height * 0.6).floor() as i32);
    for y in y0..=y1 { for (dx, dz) in [(0.0f32, 0.0f32), (0.36, 0.0), (-0.36, 0.0), (0.0, 0.36), (0.0, -0.36)] { let c = w.get_cell(BlockPos::new((pos.x + dx).floor() as i32, y, (pos.z + dz).floor() as i32)); if !c.is_air() { v = v.max(w.reg.bprops(c.block()).get(Prop::Climbable)); } } }
    v
}

/// Fair or Gentle: what grows and what lingers in the blood weakens you and leaves the rest to something with teeth.
fn easy(w: &World) -> bool { matches!(w.settings.difficulty, Difficulty::Gentle | Difficulty::Fair) }
fn touch_damage(w: &mut World, k: &physics::Contact, moving: bool) {
    if w.settings.mode == GameMode::Creative { return; }
    let fireproof = w.player.eff.get(Prop::Flammable) == 0;
    if k.burning && !fireproof { hurt(w, 2, DamageKind::Fire, EntityId::NONE); }
    else if k.heat >= 40 && !k.wet { hurt(w, (k.heat as u16 / 40).max(1), DamageKind::Fire, EntityId::NONE); }
    if k.sharp >= 10 && moving { hurt(w, (k.sharp as u16 / 20).max(1), DamageKind::Pierce, EntityId::NONE); }
    if k.corrosive >= 10 { hurt(w, (k.corrosive as u16 / 20).max(1), DamageKind::Poison, EntityId::NONE); }
    if k.charged >= 10 { hurt(w, (k.charged as u16 / 20).max(1), DamageKind::Shock, EntityId::NONE); }
    if k.toxic >= 10 { w.player.poison = w.player.poison.max(100); }
    if k.healing > 0 { heal(w, (k.healing as i32 * 50).max(500)); }
    if k.wet { w.player.flags &= !(Flag::Burning as u8); w.player.flags |= Flag::Wet as u8; } else if w.tick.is_multiple_of(200) { w.player.flags &= !(Flag::Wet as u8); }
}

/// What the crosshair is on.
fn targeting(w: &mut World) {
    let (eye, dir) = (w.player.eye_pos(), w.player.look());
    let reach = (if w.settings.mode == GameMode::Creative { 6.0 } else { REACH }) * w.player.scale.max(1.0);
    let hit = physics::raycast(w, eye, dir, reach, false);
    let held_reach = w.inv.get(w.player.selected).filter(|s| s.thing.kind == ThingKind::Item).and_then(|s| w.reg.item(s.thing.key)).map(|d| d.reach_dm as f32 / 10.0).unwrap_or(REACH_ENTITY).max(REACH_ENTITY);
    let ent = physics::ray_entity(w, eye, dir, held_reach.min(hit.map(|h| h.t).unwrap_or(f32::MAX)), w.player.mounted);
    let p = &mut w.player;
    p.target = hit.map(|h| (h.pos, h.face));
    p.target_entity = ent.map(|e| e.0).unwrap_or(EntityId::NONE);
}

// ------------------------------------------------------------------ digging, attacking

/// Ticks to break `block` with the held stack, and whether it drops. None = cannot be broken.
pub fn dig_ticks(w: &World, block: BlockId, held: Option<&ItemStack>) -> Option<(u16, bool)> {
    let def = w.reg.block(block); let hard = w.reg.bprops(block).get(Prop::Hard) as u32;
    if w.settings.mode == GameMode::Creative { return Some((2, false)); }
    if hard >= 100 { return None; }
    let empty = ItemStack::default(); let st = held.unwrap_or(&empty);
    let ts = ws_create::tool_stats(st, &w.reg);
    let class = if st.is_empty() || st.thing.kind != ThingKind::Item { ToolClass::None } else { w.reg.item(st.thing.key).map(|d| d.tool).unwrap_or(ToolClass::None) };
    let matches = class != ToolClass::None && class == def.tool;
    // `tool_stats` already knows about worn tools; Burrow on the digger (claws, miner's gear) bites harder by hand
    let eff = if matches { ts.speed as u32 } else { 0 };
    let bite = (if matches { (ts.bite as u32).max(30) } else { 30 }).max(w.player.eff.get(Prop::Burrow) as u32);
    let mut ticks = 3 + hard * 16 / (20 + eff); let mut drops = true;
    if hard > bite { ticks *= 4; drops = false; }
    Some((ticks.min(4000) as u16, drops))
}

fn wear_tool(w: &mut World, uses: u16) {
    if w.settings.mode == GameMode::Creative { return; }
    let sel = w.player.selected as usize;
    let reg = w.reg.clone();
    let Some(st) = w.inv.slots.get_mut(sel) else { return };
    if st.is_empty() || st.thing.kind != ThingKind::Item { return; }
    let Some(d) = reg.item(st.thing.key) else { return };
    if !matches!(d.role, ItemRole::Tool | ItemRole::Weapon | ItemRole::Bow) { return; }
    let max = ws_create::tool_stats(st, &reg).endurance;
    if max == 0 { return; }
    let before = st.wear; st.wear = (st.wear + uses).min(max);
    if before / (max / 8).max(1) != st.wear / (max / 8).max(1) { w.inv.touch(); }
}

/// Remove a block as the player would: events, rules, drops, sounds. `drops` false = nothing falls out.
pub fn break_block(w: &mut World, at: BlockPos, drops: bool, by: EntityId) { break_block_with(w, at, drops, by, ToolClass::None) }

/// `tool` is the class of the tool in the breaker's hand. A cutting tool (sickle) takes plants, leaves, vines and
/// fungi whole: the block itself instead of its drop list. Crops keep their drop list whatever cuts them.
pub fn break_block_with(w: &mut World, at: BlockPos, drops: bool, by: EntityId, tool: ToolClass) {
    let cell = w.get_cell(at); if cell.is_air() { return; }
    let reg = w.reg.clone(); let def = reg.block(cell.block());
    rules::fire(w, Fire::new(&Trigger::Broken { by: Sel::default() }, Host::Cell(at), at).by(by));
    if matches!(def.role, BlockRole::Crate | BlockRole::Cairn) { inventory::first_open(w, at); inventory::spill(w, at); }
    if w.player.bed == Some(at) { w.player.bed = None; }
    if def.role == BlockRole::Sign { w.signs.remove(&at); }
    w.set_cell_urgent(at, Cell::AIR);
    w.emit(at, by, EventKind::BlockBroken { block: def.key });
    if def.tags.contains(&sym!("crop")) && cell.level() >= 12 { w.emit(at, by, EventKind::Harvested { crop: def.key }); }
    let whole = tool == ToolClass::Cut && !def.tags.contains(&sym!("crop")) && [sym!("plant"), sym!("leaf"), sym!("vine"), sym!("fungus")].iter().any(|t| def.tags.contains(t));
    if whole && w.settings.mode != GameMode::Creative {
        w.drop_item(at.center(), ItemStack::new(Thing::block(def.key), 1), Vec3::new(0.0, 2.5, 0.0));
    } else if drops && !def.no_drop && w.settings.mode != GameMode::Creative {
        drop_from(w, at, def);
    }
    w.fx(at.center(), sym!("crumble"), def.look.base, 8);
    let s = def.sound.as_str(); let snd = if let Some(rest) = s.strip_prefix("step_") { Sym::new(&["break_", rest].concat()) } else { sym!("break_stone") };
    w.sound(at.center(), snd, 0.8, 1.0);
}

fn start_felling(w: &mut World, base: BlockPos, block: BlockId) {
    // connected trunk cells at or above the cut, 26-neighbourhood, at most 24
    let mut found: Vec<BlockPos> = Vec::new(); let mut open = vec![base];
    w.player.felling.clear();
    while let Some(p) = open.pop() {
        for dy in 0..=1 { for dz in -1..=1 { for dx in -1..=1 {
            let n = p.offset(dx, dy, dz);
            if n == base || n.y < base.y || found.len() >= 24 || found.contains(&n) { continue; }
            if w.block(n) == block { found.push(n); open.push(n); }
        } } }
    }
    found.sort_by(|a, b| b.y.cmp(&a.y).then(a.cmp(b)));
    let key = w.reg.block(block).key;
    w.emit(base, EntityId::PLAYER, EventKind::TreeFelled { tree: key, logs: found.len() as u16 + 1 });
    // what it looks like: the whole tree leans the way the player faces and comes down as one piece
    let crown = found.first().copied().unwrap_or(base); let mut leaf = Sym::NONE;
    'leaf: for r in 1..=2i32 { for dy in -r..=r { for dz in -r..=r { for dx in -r..=r { let id = w.block(crown.offset(dx, dy, dz)); let d = w.reg.block(id); if d.tags.contains(&sym!("leaf")) { leaf = d.key; break 'leaf; } } } } }
    let look = w.player.look(); let dir = Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::NEG_Z);
    w.render.push(RenderEvent::Topple { at: base.center() - Vec3::Y * 0.5, dir, height: (crown.y - base.y + 1).clamp(1, 40) as u8, trunk: key, leaf });
    let leaves = orphans(w, &found); found.extend(leaves);
    w.player.felling = found;
}

/// A log taken by hand, not felled: when it was the last of its tree, the crown has nothing left to hang on and comes down too.
/// The column the trunk stood in is searched as well, since its top logs may have been taken first.
fn loose_crown(w: &mut World, at: BlockPos) {
    let trunk = sym!("trunk");
    for dy in -1..=1 { for dz in -1..=1 { for dx in -1..=1 { if w.reg.block(w.block(at.offset(dx, dy, dz))).tags.contains(&trunk) { return; } } } }
    let mut seeds = vec![at]; for k in 1..=16 { let p = at.offset(0, k, 0); if !w.get_cell(p).is_air() { break; } seeds.push(p); }
    let leaves = orphans(w, &seeds); if leaves.is_empty() { return; }
    for p in leaves { if w.player.felling.len() >= 512 { break; } if !w.player.felling.contains(&p) { w.player.felling.push(p); } }
}

/// Leaves that hung on these logs and on no other tree, lowest last: they come down with the trunk instead of hanging
/// in the air until they rot.
fn orphans(w: &World, logs: &[BlockPos]) -> Vec<BlockPos> {
    const REACH: i32 = 5; const MAX: usize = 480;
    if logs.is_empty() { return Vec::new(); }
    let (leaf, trunk) = (sym!("leaf"), sym!("trunk"));
    let is = |p: BlockPos, t: Sym| w.reg.block(w.block(p)).tags.contains(&t);
    let mut seen: rustc_hash::FxHashSet<BlockPos> = rustc_hash::FxHashSet::default(); let mut out: Vec<(BlockPos, i32)> = logs.iter().map(|p| (*p, 0)).collect(); let mut i = 0;
    while i < out.len() && out.len() < MAX + logs.len() {
        let (p, d) = out[i]; i += 1; if d >= REACH { continue; }
        for f in Face::ALL { let n = p.step(f); if !logs.contains(&n) && is(n, leaf) && seen.insert(n) { out.push((n, d + 1)); } }
    }
    // what another trunk stands closer to stays with that tree
    let (lo, hi) = logs.iter().fold((logs[0], logs[0]), |(a, b), p| (BlockPos::new(a.x.min(p.x), a.y.min(p.y), a.z.min(p.z)), BlockPos::new(b.x.max(p.x), b.y.max(p.y), b.z.max(p.z))));
    let r = REACH + 4; let mut others: Vec<BlockPos> = Vec::new();
    for y in lo.y - 2..=hi.y + r { for z in lo.z - r..=hi.z + r { for x in lo.x - r..=hi.x + r { let p = BlockPos::new(x, y, z); if others.len() < 64 && !logs.contains(&p) && is(p, trunk) { others.push(p); } } } }
    let gap = |a: BlockPos, b: BlockPos| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs();
    let mut leaves: Vec<BlockPos> = out.into_iter().skip(logs.len()).filter(|(p, _)| { let mine = logs.iter().map(|l| gap(*l, *p)).min().unwrap_or(0); others.iter().all(|o| gap(*o, *p) > mine) }).map(|x| x.0).collect();
    leaves.sort_by(|a, b| b.y.cmp(&a.y).then(a.cmp(b)));
    leaves
}
/// One leaf block lets go: gone without the noise of a broken block, now and then leaving what it would have dropped.
fn shed(w: &mut World, at: BlockPos) {
    let c = w.get_cell(at); let reg = w.reg.clone(); let def = reg.block(c.block()); if !def.tags.contains(&sym!("leaf")) { return; }
    w.set_cell_urgent(at, Cell::AIR);
    if w.settings.mode != GameMode::Creative && !def.no_drop && !def.drops.is_empty() { drop_from(w, at, def); }
    if (at.x ^ at.y ^ at.z) & 3 == 0 { w.fx(at.center(), sym!("leaves"), def.look.base, 5); }
}
/// What the block's own drop list gives.
fn drop_from(w: &mut World, at: BlockPos, def: &BlockDef) {
    let reg = w.reg.clone();
    let mut r = w.rng(rng::hash_pos(0, at.x, at.y, at.z), 0xD20B);
    let rate = w.dial(Dial::DropRate);
    let out = |w: &mut World, t: Thing, n: u32, r: &mut Rng| { if n == 0 || !reg.exists(t) { return; } let v = Vec3::new(r.frange(-1.0, 1.0), 2.5, r.frange(-1.0, 1.0)); w.drop_item(at.center(), ItemStack::new(t, n.min(99) as u16), v); };
    if def.drops.is_empty() { out(w, Thing::block(def.key), 1, &mut r); }
    else { for d in &def.drops { if d.chance_pct < 100 && r.below(100) >= d.chance_pct as u32 { continue; } let base = r.range(d.min as i32, d.max.max(d.min) as i32) as u32; let scaled = base * rate; let n = scaled / 100 + if r.below(100) < scaled % 100 { 1 } else { 0 }; out(w, d.item, n, &mut r); } }
}

pub(crate) fn attack(w: &mut World, target: EntityId) {
    let sel = w.player.selected; let reg = w.reg.clone();
    let held = w.inv.get(sel).cloned().unwrap_or_default();
    let ts = ws_create::tool_stats(&held, &reg);
    let idef = if held.thing.kind == ThingKind::Item { reg.item(held.thing.key) } else { None };
    let mut raw = (ts.damage as u32).max(1);
    let creative = w.settings.mode == GameMode::Creative;
    if w.player.hold_ticks >= 12 && (creative || w.player.stamina >= 15_000) { raw = raw * 16 / 10; if !creative { w.player.stamina -= 15_000; } }
    let sharp = reg.props(held.thing).get(Prop::Sharp);
    let kind = if !held.is_empty() && sharp >= 30 { DamageKind::Pierce } else { DamageKind::Blunt };
    let at = w.pos_of(target).unwrap_or(w.player.pos);
    // moves agent hook: which blow of the weapon's string this is
    let raw = crate::moves_player::swing(w, target, raw, kind);
    w.hurt(target, raw.min(u16::MAX as u32) as u16, kind, EntityId::PLAYER);
    // what the tool is made of comes through in the blow
    let mp = if held.is_empty() { Props::EMPTY } else if held.material.is_some() && reg.item(held.material).is_some() { reg.props(Thing::item(held.material)) } else if held.material.is_some() { reg.props(Thing::block(held.material)) } else { reg.props(held.thing) };
    let quiet = mp.get(Prop::Stealth) >= 30;
    if !held.is_empty() && held.thing.kind == ThingKind::Item {
        if mp.get(Prop::Toxic) >= 10 { w.hurt(target, (mp.get(Prop::Toxic) / 10) as u16, DamageKind::Poison, EntityId::PLAYER); w.fx(at, sym!("poison"), 0x7FA04A, 4); }
        if mp.get(Prop::Magic) >= 10 { w.hurt(target, (mp.get(Prop::Magic) / 10) as u16, DamageKind::Magic, EntityId::PLAYER); }
        let mut fx: ArrayVec<Effect, 4> = ArrayVec::new();
        if mp.get(Prop::Cold) >= 20 { fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Speed, op: Math::Sub, v: mp.get(Prop::Cold) / 3, dur: 60 }); }
        if mp.get(Prop::Levity) >= 20 { fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Levity, op: Math::Add, v: mp.get(Prop::Levity) / 2, dur: 40 }); fx.push(Effect::Push { who: Who::Other, dir: PushDir::Up, force: mp.get(Prop::Levity) / 2 }); }
        if mp.get(Prop::Dread) >= 30 { fx.push(Effect::Goal { who: Who::Other, goal: GoalKind::Flee, toward: Who::Me, dur: 100 }); }
        if !fx.is_empty() {
            let on = Trigger::Strikes { what: Sel::default() };
            let rule = Rule { id: Sym::NONE, on: on.clone(), conds: ArrayVec::new(), effects: fx, chance: 10_000, cooldown: 0, budget: Budget::default() };
            rules::run(w, std::slice::from_ref(&rule), Fire::new(&on, Host::Item { holder: EntityId::PLAYER, item: held.thing.key }, BlockPos::from_vec(at)).by(target).aim(target, BlockPos::from_vec(at)), 100);
        }
        if mp.get(Prop::Brittle) >= 20 { wear_tool(w, (mp.get(Prop::Brittle) / 20) as u16); }
    }
    if !held.is_empty() && held.thing.kind == ThingKind::Item { rules::fire(w, Fire::new(&Trigger::Strikes { what: Sel::default() }, Host::Item { holder: EntityId::PLAYER, item: held.thing.key }, BlockPos::from_vec(at)).by(target).aim(target, BlockPos::from_vec(at))); }
    let p = &mut w.player;
    p.attack_cd = idef.map(|d| d.cooldown).unwrap_or(10).max(4); p.swing = p.swing.wrapping_add(1); p.hold_ticks = 0;
    if !creative { p.food -= 50; }
    wear_tool(w, if idef.is_some_and(|d| d.role == ItemRole::Weapon) { 1 } else { 2 });
    if !quiet { w.sound(at, sym!("hit"), 0.8, 1.0); }
}

/// Held dig/attack, toppling trees, eating in progress.
fn acting(w: &mut World) {
    // toppling: two logs a tick from the top, and the crown lets go around them within a second
    if !w.player.felling.is_empty() {
        let mut q = std::mem::take(&mut w.player.felling); let leaf = sym!("leaf");
        let logs = q.iter().position(|p| w.reg.block(w.block(*p)).tags.contains(&leaf)).unwrap_or(q.len());
        let (cut, crown) = (logs.min(2), (q.len() - logs).min(24));
        for p in q.splice(logs..logs + crown, []).collect::<Vec<_>>() { shed(w, p); }
        for p in q.drain(..cut).collect::<Vec<_>>() { if !w.get_cell(p).is_air() { break_block(w, p, true, EntityId::PLAYER); } }
        // anything else dug or burnt it first: nothing to do for it
        if cut == 0 && crown == 0 { q.clear(); }
        w.player.felling = q;
    }
    // a spell drawn in the air is let go when its sign is finished
    if let Some((key, left)) = w.player.casting { if w.player.dead { w.player.casting = None; } else if left <= 1 { w.player.casting = None; w.player.spell_cd = 0; crate::ops::release(w, key); } else { w.player.casting = Some((key, left - 1)); } }
    if let Some((slot, left)) = w.player.eating {
        if slot != w.player.selected && slot < HOTBAR as u8 || w.inv.get(slot).is_none() { w.player.eating = None; }
        else if left <= 1 { w.player.eating = None; finish_eating(w, slot); }
        else { w.player.eating = Some((slot, left - 1)); if left.is_multiple_of(6) { let at = w.player.eye_pos(); w.sound(at, sym!("eat"), 0.5, 1.0); } }
    }
    if !w.player.digging { let p = &mut w.player; p.hold_ticks = 0; if p.dig_at.is_some() { p.dig_idle += 1; if p.dig_idle >= 40 { p.dig_at = None; p.dig_progress = 0; p.dig_need = 0; } } return; }
    w.player.hold_ticks = w.player.hold_ticks.saturating_add(1);
    if !w.player.target_entity.is_none() { if w.player.attack_cd == 0 { let t = w.player.target_entity; attack(w, t); } return; }
    let Some((at, face)) = w.player.target else { return };
    let cell = w.get_cell(at); if cell.is_air() { return; }
    let held = w.inv.get(w.player.selected).cloned();
    let Some((need, drops)) = dig_ticks(w, cell.block(), held.as_ref()) else {
        if w.player.dig_at != Some(at) { w.player.dig_at = Some(at); w.player.dig_progress = 0; w.player.dig_need = 0; let c = at.center(); w.sound(c, sym!("deny"), 0.4, 0.7); }
        return;
    };
    if w.player.dig_at != Some(at) { w.player.dig_at = Some(at); w.player.dig_progress = 0; }
    w.player.dig_need = need; w.player.dig_idle = 0; w.player.dig_progress += 1;
    let prog = w.player.dig_progress;
    if prog % 4 == 1 {
        let reg = w.reg.clone(); let def = reg.block(cell.block());
        let stage = (prog as u32 * 5 / need.max(1) as u32).min(4) as f32;
        let fd = face.dir(); let c = at.center() + Vec3::new(fd.x as f32, fd.y as f32, fd.z as f32) * 0.5;
        w.fx(c, sym!("dust"), if drops { def.look.base } else { 0x8A8A8A }, 3);
        let s = def.sound.as_str(); let snd = if let Some(rest) = s.strip_prefix("step_") { Sym::new(&["dig_", rest].concat()) } else { sym!("dig_stone") };
        w.sound(c, snd, 0.5, 0.9 + stage * 0.06);
        w.player.swing = w.player.swing.wrapping_add(1);
        rules::fire(w, Fire::new(&Trigger::Hit { by: Sel::default() }, Host::Cell(at), at).by(EntityId::PLAYER));
    }
    if prog >= need {
        let reg = w.reg.clone(); let def = reg.block(cell.block());
        let class = held.as_ref().filter(|s| s.thing.kind == ThingKind::Item).and_then(|s| reg.item(s.thing.key)).map(|d| d.tool).unwrap_or(ToolClass::None);
        let trunk = def.tags.contains(&sym!("trunk"));
        break_block_with(w, at, drops, EntityId::PLAYER, class);
        if trunk { if class == ToolClass::Chop { start_felling(w, at, cell.block()); } else { if !w.reg.block(w.block(at.down())).tags.contains(&sym!("trunk")) { w.emit(at, EntityId::PLAYER, EventKind::TreeFelled { tree: def.key, logs: 1 }); } loose_crown(w, at); } }
        wear_tool(w, if class != ToolClass::None && class == def.tool { 1 } else { 2 });
        let p = &mut w.player; p.dig_at = None; p.dig_progress = 0; p.dig_need = 0;
        if w.settings.mode != GameMode::Creative { p.food -= 30; }
    }
}

// ------------------------------------------------------------------ placing and using

/// Put a block where the crosshair points. `block` overrides the held stack (seeds, buckets).
pub fn place(w: &mut World, block: Option<Sym>) -> bool {
    let Some((hit, face)) = w.player.target else { return false };
    let sel = w.player.selected;
    let key = match block { Some(k) => k, None => match w.inv.get(sel) { Some(s) if s.thing.kind == ThingKind::Block => s.thing.key, _ => return false } };
    let id = w.reg.block_id(key); if id.is_air() { return false; }
    let at = if w.replaceable(hit) && !w.get_cell(hit).is_air() && w.block(hit) != id { hit } else { hit.step(face) };
    if !at.in_height() || at.x.unsigned_abs() >= WORLD_LIMIT as u32 || at.z.unsigned_abs() >= WORLD_LIMIT as u32 || !w.is_loaded(at) || !w.replaceable(at) { return false; }
    let reg = w.reg.clone(); let def = reg.block(id);
    let solid = reg.bprops(id).get(Prop::Solid) >= 50;
    if solid {
        // never inside the player or any creature
        let (lo, hi) = (at.min(), at.min() + Vec3::ONE);
        let p = &w.player; let h = p.height();
        let over = |c: Vec3, hw: f32, hh: f32| c.x + hw > lo.x + 0.001 && c.x - hw < hi.x - 0.001 && c.z + hw > lo.z + 0.001 && c.z - hw < hi.z - 0.001 && c.y + hh > lo.y + 0.001 && c.y < hi.y - 0.001;
        let mut blocked = over(p.pos, p.half_w(), h);
        w.ents.for_near(at.center(), 4.0, |_, e| { if e.is_being() && over(e.pos, e.half_w, e.height) { blocked = true; } });
        if blocked { let c = at.center(); w.sound(c, sym!("deny"), 0.3, 1.2); return false; }
    }
    // plants and other unsupported shapes need something to stand on
    if matches!(def.shape, Shape::Cross | Shape::Crop | Shape::Tuft | Shape::Mushroom | Shape::Carpet) && !w.solid(at.down()) { return false; }
    if inventory::chest_at(w, at) || w.chests.contains_key(&at) { inventory::spill(w, at); }
    // orientation lives in the level nibble (docs/build/meshing.md)
    let look = w.player.look();
    let facing: u8 = if look.x.abs() > look.z.abs() { if look.x > 0.0 { 0 } else { 1 } } else if look.z > 0.0 { 2 } else { 3 };
    let level = match def.shape { Shape::Stairs | Shape::Ladder => facing, Shape::Door => [1, 0, 3, 2][facing as usize], Shape::Slab => (face == Face::NegY) as u8, _ => 0 };
    w.set_cell_urgent(at, Cell::with(id, level, 0));
    if def.role == BlockRole::Crate { w.chests.insert(at, Chest { slots: vec![ItemStack::default(); inventory::CRATE_SLOTS], cairn: false, made: w.tick }); }
    if block.is_none() && w.settings.mode != GameMode::Creative { w.inv.take_slot(sel, 1); }
    w.emit(at, EntityId::PLAYER, EventKind::BlockPlaced { block: key });
    if reg.bprops(id).get(Prop::Glow) >= 30 { w.emit(at, EntityId::PLAYER, EventKind::Recorded { kind: sym!("light") }); }
    if def.tags.contains(&sym!("crop")) || def.tags.contains(&sym!("sapling")) { w.emit(at, EntityId::PLAYER, EventKind::Planted { crop: key }); }
    rules::fire(w, Fire::new(&Trigger::Placed, Host::Cell(at), at).by(EntityId::PLAYER));
    let s = def.sound.as_str(); let snd = if let Some(rest) = s.strip_prefix("step_") { Sym::new(&["place_", rest].concat()) } else { sym!("place_stone") };
    w.sound(at.center(), snd, 0.7, 1.0);
    let e = w.player.placed.entry((at.x >> 4, at.z >> 4)).or_insert((0, [0; 3]));
    e.0 += 1; e.1[0] += at.x as i64; e.1[1] += at.y as i64; e.1[2] += at.z as i64;
    w.player.placed_total = w.player.placed_total.wrapping_add(1);
    w.player.swing = w.player.swing.wrapping_add(1);
    true
}

/// Command::Use (and the fall-through of right click): talk, open, sleep, toggle, eat, use the held thing, else place.
pub fn use_action(w: &mut World, may_place: bool) {
    if w.player.dead || w.player.use_cd > 0 { return; }
    w.player.use_cd = 4;
    let sel = w.player.selected; let reg = w.reg.clone();
    // 1. somebody
    let te = w.player.target_entity;
    if !te.is_none() && let Some(kind) = w.ents.get(te).map(|e| e.kind) {
        if kind == EntKind::Villager { w.player.talk = te; w.hud_dirty = true; return; }
        if kind == EntKind::Creature {
            let (def, at, own) = w.ents.get(te).map(|e| (e.def, e.block_pos(), e.owner == EntityId::PLAYER)).unwrap_or((0, BlockPos::default(), false));
            let held = w.inv.get(sel).map(|s| (s.thing, s.count));
            // crouching beside your own pack animal opens its bags
            if own && w.player.crouching && reg.species.get(def as usize).is_some_and(|d| d.tags.contains(&sym!("pack"))) { inventory::open_pack(w, te); return; }
            // something in hand that is not food: the animal's own Used rules decide (shears, a pail)
            let food = held.is_some_and(|h| reg.props(h.0).get(Prop::Edible) > 0);
            let wants = w.rules.wants_ent(Kinds::CREATURE, def, Trigger::Used.index());
            if wants { rules::fire(w, Fire::new(&Trigger::Used, Host::Entity(te), at).by(EntityId::PLAYER)); }
            if wants && held.is_some() && !food { w.player.swing = w.player.swing.wrapping_add(1); return; }
            if crate::creatures::use_on(w, te, sel) {
                // what left the hand was eaten: the food's own Eaten rules run with the animal as the eater
                if let Some((thing, n)) = held && thing.kind == ThingKind::Item && w.inv.get(sel).map(|s| s.count).unwrap_or(0) < n { rules::fire(w, Fire::new(&Trigger::Eaten, Host::Item { holder: te, item: thing.key }, at).by(te)); }
                return;
            }
        }
    }
    // 2. a block with a job
    if let Some((at, _)) = w.player.target {
        let cell = w.get_cell(at); let def = reg.block(cell.block());
        let handled = match def.role {
            BlockRole::Crate | BlockRole::Cairn => { inventory::first_open(w, at); w.player.crate_open = Some(at); w.player.pack_open = EntityId::NONE; w.hud_dirty = true; let c = at.center(); w.sound(c, sym!("open"), 0.6, 1.0); true }
            BlockRole::Bed => { sleep(w, at); true }
            BlockRole::Door => { let open = cell.level() & 4 == 0; w.set_cell_urgent(at, cell.set_level(cell.level() ^ 4)); let c = at.center(); w.sound(c, if open { sym!("open") } else { sym!("close") }, 0.7, 1.0); true }
            BlockRole::Bell => { ring_bell(w, at); true }
            BlockRole::Waystone | BlockRole::Shrine | BlockRole::Altar | BlockRole::Sign | BlockRole::Lamp => { rules::fire(w, Fire::new(&Trigger::Used, Host::Cell(at), at).by(EntityId::PLAYER)); true }
            _ => false,
        };
        if handled { return; }
        if !def.rules.is_empty() || w.player.crouching { rules::fire(w, Fire::new(&Trigger::Used, Host::Cell(at), at).by(EntityId::PLAYER)); }
    }
    // 3. the thing in hand
    let Some(held) = w.inv.get(sel).cloned() else { return };
    if held.thing.kind == ThingKind::Item && let Some(d) = reg.item(held.thing.key) {
        if d.role == ItemRole::Food || reg.props(held.thing).get(Prop::Edible) > 0 { if w.player.food < FULL - 500 || w.settings.mode == GameMode::Creative || reg.props(held.thing).get(Prop::Healing) > 0 { eat(w, sel); } return; }
        if d.role == ItemRole::Bucket { bucket(w, sel, d); return; }
        if d.role == ItemRole::Bow { shoot(w, &held); return; }
        if d.role == ItemRole::Weapon && d.reach_dm >= 40 { throw(w, sel, &held); return; }
        if d.places.is_some() { if place(w, Some(d.places)) && w.settings.mode != GameMode::Creative { w.inv.take_slot(sel, 1); } return; }
        let (tp, te2) = (w.player.target.map(|t| t.0).unwrap_or(BlockPos::from_vec(w.player.eye_pos() + w.player.look() * 2.0)), w.player.target_entity);
        rules::fire(w, Fire::new(&Trigger::Used, Host::Item { holder: EntityId::PLAYER, item: held.thing.key }, BlockPos::from_vec(w.player.pos)).by(EntityId::PLAYER).aim(te2, tp));
        w.player.swing = w.player.swing.wrapping_add(1);
        return;
    }
    if may_place && held.thing.kind == ThingKind::Block { place(w, None); }
}

/// Bows, slings and blowpipes loose the first Ammo-role stack in the pack.
fn shoot(w: &mut World, bow: &ItemStack) {
    if w.player.attack_cd > 0 { return; }
    let reg = w.reg.clone();
    let creative = w.settings.mode == GameMode::Creative;
    let Some(slot) = w.inv.slots[..ARMOR_AT].iter().position(|s| !s.is_empty() && s.thing.kind == ThingKind::Item && reg.item(s.thing.key).is_some_and(|d| d.role == ItemRole::Ammo)) else { inventory::deny(w, "Nothing to shoot."); return };
    let mut ammo = if creative { w.inv.slots[slot].clone() } else { w.inv.take_slot(slot as u8, 1) }; ammo.count = 1;
    let dmg = ws_create::tool_stats(bow, &reg).damage + ws_create::tool_stats(&ammo, &reg).damage;
    let (eye, dir) = (w.player.eye_pos(), w.player.look());
    crate::combat::shoot(w, EntityId::PLAYER, eye + dir * 0.4, dir * 42.0 + w.player.vel * 0.5, ammo, dmg);
    w.player.attack_cd = 16; w.player.use_cd = 16; w.player.swing = w.player.swing.wrapping_add(1);
    wear_tool(w, 1);
    w.sound(eye, sym!("flap"), 0.6, 1.4);
}

/// Long weapons (spears, harpoons) are thrown with Use and lie where they land.
fn throw(w: &mut World, sel: u8, held: &ItemStack) {
    if w.player.attack_cd > 0 { return; }
    let reg = w.reg.clone();
    let dmg = ws_create::tool_stats(held, &reg).damage * 9 / 10;
    let mut one = if w.settings.mode == GameMode::Creative { held.clone() } else { w.inv.take_slot(sel, 1) }; one.count = 1; one.wear = one.wear.saturating_add(1);
    let (eye, dir) = (w.player.eye_pos(), w.player.look());
    crate::combat::shoot(w, EntityId::PLAYER, eye + dir * 0.4, dir * 26.0 + w.player.vel * 0.5, one, dmg.max(1));
    w.player.attack_cd = 14; w.player.use_cd = 14; w.player.swing = w.player.swing.wrapping_add(1);
    if w.settings.mode != GameMode::Creative { w.player.stamina -= 4000; }
    w.sound(eye, sym!("flap"), 0.6, 0.9);
}

/// Buckets: an empty one scoops the fluid it points at, a full one pours its block.
fn bucket(w: &mut World, sel: u8, d: &ItemDef) {
    let reg = w.reg.clone();
    if d.places.is_some() {
        if place(w, Some(d.places)) && w.settings.mode != GameMode::Creative {
            // hand back the empty vessel: the bucket item that places nothing
            w.inv.take_slot(sel, 1);
            if let Some(empty) = reg.items.iter().find(|i| i.role == ItemRole::Bucket && i.places.is_none()) { w.give_stack(ItemStack::new(Thing::item(empty.key), 1)); }
        }
        return;
    }
    let (eye, dir) = (w.player.eye_pos(), w.player.look());
    let Some(hit) = physics::raycast(w, eye, dir, REACH, true) else { return };
    let cell = w.get_cell(hit.pos); let key = reg.block(cell.block()).key;
    if !reg.bprops(cell.block()).has(Prop::Fluid) { return; }
    let Some(full) = reg.items.iter().find(|i| i.role == ItemRole::Bucket && i.places == key) else { return };
    w.set_cell_urgent(hit.pos, Cell::AIR);
    if w.settings.mode != GameMode::Creative { w.inv.take_slot(sel, 1); w.give_stack(ItemStack::new(Thing::item(full.key), 1)); }
    let c = hit.pos.center(); w.sound(c, sym!("splash"), 0.6, 1.1);
}

pub fn eat(w: &mut World, slot: u8) {
    if w.player.eating.is_some() || w.player.dead { return; }
    let Some(st) = w.inv.get(slot) else { return };
    if w.reg.props(st.thing).get(Prop::Edible) == 0 && w.reg.props(st.thing).get(Prop::Healing) == 0 { return; }
    w.player.eating = Some((slot, 24));
}

fn finish_eating(w: &mut World, slot: u8) {
    let st = w.inv.take_slot(slot, 1); if st.is_empty() { return; }
    let pr = w.reg.props(st.thing);
    let p = &mut w.player;
    p.food = (p.food + pr.get(Prop::Edible) as i32 * 1000).min(FULL);
    if pr.get(Prop::Healing) > 0 { p.hp = (p.hp + pr.get(Prop::Healing) as i32 * 100).min(p.hp_max); }
    if pr.get(Prop::Toxic) > 0 { p.poison = p.poison.max(pr.get(Prop::Toxic) as u16); }
    let raw = w.reg.tags(st.thing).contains(&sym!("raw"));
    if raw { let mut r = w.rng(1, 0xEA7); if r.below(100) < 20 { w.player.queasy = 600; } }
    let at = BlockPos::from_vec(w.player.pos);
    w.emit(at, EntityId::PLAYER, EventKind::Ate { item: st.thing.key });
    if st.thing.kind == ThingKind::Item { rules::fire(w, Fire::new(&Trigger::Eaten, Host::Item { holder: EntityId::PLAYER, item: st.thing.key }, at).by(EntityId::PLAYER)); }
    let e = w.player.eye_pos(); w.sound(e, sym!("eat"), 0.7, 0.9);
}

pub fn ring_bell(w: &mut World, at: BlockPos) {
    if w.reg.block(w.block(at)).role != BlockRole::Bell || at.center().distance(w.player.eye_pos()) > 7.0 { return; }
    w.emit(at, EntityId::PLAYER, EventKind::BellRung);
    w.sound(at.center(), sym!("bell"), 1.0, 1.0);
    rules::fire(w, Fire::new(&Trigger::Used, Host::Cell(at), at).by(EntityId::PLAYER));
}

// ------------------------------------------------------------------ sleep

pub fn sleep(w: &mut World, at: BlockPos) {
    if w.reg.block(w.block(at)).role != BlockRole::Bed || at.center().distance(w.player.eye_pos()) > 6.0 { return; }
    w.player.bed = Some(at);
    if !w.time.is_night() && w.time.phase != Phase::Dusk { inventory::deny(w, "You can rest once the sun is down. You will wake here."); return; }
    let hostile_near = { let mut n = false; w.ents.for_near(w.player.pos, 10.0, |_, e| if e.goal == GoalKind::Attack && e.target == EntityId::PLAYER { n = true }); n };
    if hostile_near { inventory::deny(w, "Something is hunting you."); return; }
    w.player.sleeping = true; w.player.vel = Vec3::ZERO; w.player.digging = false;
    w.time.lapse = 60;
}
fn sleep_tick(w: &mut World) {
    if !w.time.is_night() && w.time.phase != Phase::Dusk { wake(w, true); }
}
fn wake(w: &mut World, rested: bool) {
    w.player.sleeping = false; w.time.lapse = 1;
    if rested {
        let p = &mut w.player; p.stamina = FULL; p.hp = (p.hp + 20_000).min(p.hp_max);
        let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::PLAYER, EventKind::Slept);
    }
}

// ------------------------------------------------------------------ vitals, damage, death

fn vitals(w: &mut World, swimming: bool) {
    let mode = w.settings.mode; let diff = w.settings.difficulty;
    if mode == GameMode::Creative { let p = &mut w.player; p.hp = p.hp_max; p.food = FULL; p.stamina = FULL; p.breath = 300; p.poison = 0; return; }
    let tick = w.tick;
    let hunger_dial = w.dial(Dial::HungerRate) as i32;
    let diff_pct = match diff { Difficulty::Gentle => 50, Difficulty::Fair => 100, Difficulty::Hard => 125, Difficulty::Brutal => 150 };
    let lapse = if w.player.sleeping { 4 } else { 1 };
    let eye = BlockPos::from_vec(w.player.eye_pos()); let eye_cell = w.get_cell(eye);
    let head_under = !eye_cell.is_air() && w.reg.bprops(eye_cell.block()).has(Prop::Fluid);
    let mut damage: Option<(u16, DamageKind)> = None;
    {
        let p = &mut w.player;
        let regen = p.food >= 60_000 && tick.saturating_sub(p.hurt_at) >= 100 && p.hp < p.hp_max;
        // fill
        if w.settings.rules.hunger {
            let mut drain = 4 + if p.sprinting { 6 } else { 0 } + if regen { 8 } else { 0 };
            drain = drain * hunger_dial / 100 * diff_pct / 100 * lapse;
            p.food = (p.food - drain).max(0);
            if mode == GameMode::Peaceful { p.food = p.food.max(60_000); }
        }
        if p.food <= 0 && tick.is_multiple_of(80) { let floor = if matches!(diff, Difficulty::Hard | Difficulty::Brutal) { 0 } else { 10_000 }; if p.hp > floor { damage = Some((1, DamageKind::Hunger)); } }
        // health
        if regen && tick.is_multiple_of(40) { p.hp = (p.hp + 1000).min(p.hp_max); }
        // stamina
        if p.sprinting { p.stamina -= 400; } else if swimming { p.stamina -= 200; }
        else if p.still_ticks >= 20 || !p.sprinting { let r = if p.still_ticks >= 20 { 1000 } else { 350 }; p.stamina += r / if p.food < 20_000 || p.queasy > 0 { 2 } else { 1 }; }
        if p.stamina <= 0 && p.winded == 0 && (p.sprinting || swimming) { p.winded = 40; }
        p.stamina = p.stamina.clamp(0, FULL);
        // breath
        if head_under && p.eff.get(Prop::Swimming) < 60 { p.breath = (p.breath - 1).max(0); if p.breath <= 0 && tick.is_multiple_of(20) { damage = Some((5, DamageKind::Drown)); } } else { p.breath = (p.breath + 10).min(300); }
        // poison
        if p.poison > 0 { p.poison -= 1; if tick.is_multiple_of(20) { damage = Some((1, DamageKind::Poison)); } }
        if p.flags & Flag::Burning as u8 != 0 { if p.eff.get(Prop::Flammable) == 0 { p.flags &= !(Flag::Burning as u8); } else if tick.is_multiple_of(20) { damage = Some((2, DamageKind::Fire)); } }
    }
    if let Some((d, k)) = damage { hurt_raw(w, d, k, EntityId::NONE); }
}

/// Guard of everything worn (`tool_stats` gives each piece its share), half a held shield, and your own Armor.
pub fn guard(w: &World) -> u32 {
    let mut g = w.player.props.get(Prop::Armor) as u32;
    for i in 0..4 { if let Some(st) = w.inv.slots.get(ARMOR_AT + i) && !st.is_empty() { g += ws_create::tool_stats(st, &w.reg).guard as u32; } }
    if let Some(st) = w.inv.get(w.player.selected) && st.thing.kind == ThingKind::Item && w.reg.item(st.thing.key).is_some_and(|d| d.role == ItemRole::Shield) { g += ws_create::tool_stats(st, &w.reg).guard as u32 / 2; }
    g
}

/// Damage to the player in health points (0..=100 scale), after armour and difficulty. Returns points dealt.
pub fn hurt(w: &mut World, amount: u16, kind: DamageKind, by: EntityId) -> u16 {
    if w.player.dead || amount == 0 || w.settings.mode == GameMode::Creative { return 0; }
    // moves agent hook: the dodge, the guard and the parry
    let amount = crate::moves_player::incoming(w, amount, kind, by); if amount == 0 { return 0; }
    if w.player.invuln > 0 && !matches!(kind, DamageKind::Hunger | DamageKind::Drown | DamageKind::Poison) { return 0; }
    let mut dmg = amount as u32;
    if !by.is_none() && by != EntityId::PLAYER { dmg = dmg * match w.settings.difficulty { Difficulty::Gentle => 50, Difficulty::Fair => 100, Difficulty::Hard => 150, Difficulty::Brutal => 200 } / 100;
        // the first two days are for learning what things do: they do it more softly (giants excepted)
        if easy(w) && !w.moves.mover(by).is_some_and(|m| m.has(crate::moves::flag::BOSS)) { dmg = (dmg * match w.time.day { 0 => 65, 1 => 80, _ => 100 } / 100).max(1); }
    }
    if matches!(kind, DamageKind::Blunt | DamageKind::Pierce | DamageKind::Fire | DamageKind::Cold | DamageKind::Shock | DamageKind::Magic) {
        let g = guard(w);
        dmg = (dmg * 60 / (60 + g)).max(1);
        // each worn piece takes a use
        for i in 0..4 { if let Some(st) = w.inv.slots.get_mut(ARMOR_AT + i) && !st.is_empty() { st.wear = st.wear.saturating_add(1); } }
    }
    hurt_raw(w, dmg.min(1000) as u16, kind, by)
}

fn hurt_raw(w: &mut World, dmg: u16, kind: DamageKind, by: EntityId) -> u16 {
    if w.player.dead { return 0; }
    let mut dmg = dmg;
    if easy(w) && by.is_none() && matches!(kind, DamageKind::Poison | DamageKind::Pierce) || kind == DamageKind::Poison && easy(w) { dmg = dmg.min(((w.player.hp - 5_000) / 1000).max(0) as u16); if dmg == 0 { return 0; } }
    let quiet = matches!(kind, DamageKind::Hunger | DamageKind::Poison);
    {
        let p = &mut w.player;
        p.hp -= dmg as i32 * 1000; p.hurt_at = w.tick; p.hurt_flash = 6;
        if !quiet { p.invuln = 10; }
        if p.sleeping { p.sleeping = false; }
    }
    if w.time.lapse != 1 && !w.player.sleeping { w.time.lapse = 1; }
    let at = BlockPos::from_vec(w.player.pos);
    w.emit(at, by, EventKind::Hurt { who: EntityId::PLAYER, species: Sym::NONE, amount: dmg, kind });
    let e = w.player.eye_pos();
    if !quiet { w.sound(e, sym!("hurt"), 0.8, 1.0); w.render.push(RenderEvent::Shake { at: e, power: (dmg as f32 / 30.0).clamp(0.1, 0.8) }); }
    // knock back from whoever hit
    if let Some(from) = w.pos_of(by).filter(|_| by != EntityId::PLAYER && !by.is_none()) {
        let d = (w.player.pos - from).with_y(0.0).normalize_or_zero(); let k = (1.0 + BASE_MASS as f32 / 25.0) / (1.0 + w.player.eff.get(Prop::Mass) as f32 / 25.0);
        w.player.vel += (d * 5.0 + Vec3::Y * 3.0) * k;
        // a charged wearer bites back
        let ch = w.player.eff.get(Prop::Charged); if ch >= 10 && !matches!(kind, DamageKind::Shock) { w.ops.push(Op::Hurt { who: by, amount: (ch / 10) as u16, kind: DamageKind::Shock, by: EntityId::PLAYER }); }
    }
    if w.player.hp <= 0 { die(w, kind, by, dmg); }
    dmg
}

pub fn heal(w: &mut World, milli: i32) { let p = &mut w.player; if !p.dead { p.hp = (p.hp + milli).min(p.hp_max); } }

/// What the page says about it: who or what, where, and the one thing that would have helped. Never more than two short sentences.
fn last_words(w: &World, kind: DamageKind, by: EntityId, dmg: u16) -> (String, String) {
    let p = &w.player; let at = BlockPos::from_vec(p.eye_pos()); let light = w.light_at(at); let under = !w.sees_sky(at) && w.light_raw(at) >> 4 < 4;
    let name = |id: EntityId| -> Option<String> {
        if by == EntityId::PLAYER || id.is_none() { return None; }
        if let Some(n) = w.mind.name(id) { return Some(n.to_string()); }
        let e = w.ents.get(id)?; if let Some(b) = crate::moves::lib().boss_of(e.species) { return Some(b.name.clone()); }
        let n = w.reg.species(e.species)?.name.to_lowercase(); let an = if n.starts_with("the ") { "" } else if n.starts_with(['a', 'e', 'i', 'o', 'u']) { "An " } else { "A " };
        let mut s = format!("{an}{n}"); if let Some(c) = s.get(0..1) { let c = c.to_uppercase(); s.replace_range(0..1, &c); } Some(s)
    };
    let who = name(by); let dark = light < 4;
    let place = if under { " underground" } else if w.time.is_night() { " in the night" } else { "" };
    let line = match (kind, &who) {
        (DamageKind::Fall, None) => format!("You fell {} blocks. Crouch near an edge and you will not step over it.", (dmg as f32 / 8.0 + 3.5).round() as u32),
        (DamageKind::Drown, _) => "You ran out of air under water. The bubbles by your belt count the breaths left.".into(),
        (DamageKind::Hunger, _) => "You starved. Berries, bread, anything: eat when the belly line runs short.".into(),
        (DamageKind::Poison, None) => "The poison finished what something else began. A salve or a full belly outlasts it.".into(),
        (DamageKind::Fire, None) => "You burned. Water puts it out, and so does getting off whatever is alight.".into(),
        (DamageKind::Cold, None) => "The cold got into you. A fire close by, or something woollen, keeps it out.".into(),
        (DamageKind::Shock, None) => "A spark went through you. Wet ground and copper both carry it.".into(),
        (DamageKind::Magic, None) => "Magic did it, and not on purpose. Stand further from a spell than you think.".into(),
        (_, None) if by == EntityId::PLAYER => "It was your own doing.".into(),
        (_, None) => {
            // what stands there and pricks: name it
            let f = BlockPos::from_vec(p.pos + Vec3::Y * 0.1); let mut worst = (0u8, Sym::NONE);
            for dy in -1..=2 { for dz in -1..=1 { for dx in -1..=1 { let b = w.block(f.offset(dx, dy, dz)); let s = w.reg.bprops(b).get(Prop::Sharp); if s > worst.0 { worst = (s, w.reg.block(b).key); } } } }
            if worst.0 >= 10 { format!("{} did it, a prick at a time. Stand still or go round; it only cuts who pushes through.", w.reg.name(Thing::block(worst.1))) } else { "Something sharp or heavy, and nobody behind it. Look up, and look where you step.".into() }
        }
        (_, Some(n)) => format!("{n} killed you{place}. {}", if dark { "It was dark, and you had no light by you." } else if p.stamina < 20_000 { "You were out of breath." } else if guard(w) == 0 { "You wore nothing against it." } else { "Step aside when it draws back; the blow comes after." }),
    };
    (who.unwrap_or_else(|| "nobody".into()), line)
}

fn die(w: &mut World, kind: DamageKind, by: EntityId, dmg: u16) {
    let at = BlockPos::from_vec(w.player.pos);
    if !w.pocket {
        let (who, line) = last_words(w, kind, by, dmg);
        w.law.record(HistoryEntry { tick: w.tick, kind: EntryKind::Death, title: "You died".into(), text: line.clone(), weight: 25, cause: Cause { kind: CauseKind::Deed, actor: who, actor_id: EntityId::PLAYER, at, line, ..Default::default() }, ..Default::default() });
        w.hud_dirty = true;
    }
    { let p = &mut w.player; p.hp = 0; p.dead = true; p.vel = Vec3::ZERO; p.digging = false; p.eating = None; p.sleeping = false; p.mounted = EntityId::NONE; p.talk = EntityId::NONE; p.crate_open = None; p.flags = 0; p.poison = 0; p.felling.clear(); p.casting = None; }
    w.time.lapse = 1;
    w.emit(at, by, EventKind::PlayerDied { kind });
    w.render.push(RenderEvent::Died);
    if w.settings.rules.keep_inventory { return; }
    // the bag goes into a cairn; hotbar and armour stay
    let bag: Vec<ItemStack> = w.inv.slots[HOTBAR..ARMOR_AT].to_vec();
    if bag.iter().all(|s| s.is_empty()) { return; }
    for s in &mut w.inv.slots[HOTBAR..ARMOR_AT] { *s = ItemStack::default(); }
    w.inv.touch();
    let cairn = w.ids.cairn;
    let mut spot = None;
    if !cairn.is_air() { let base = BlockPos::new(at.x, at.y.clamp(1, WORLD_HEIGHT - 2), at.z); for dy in 0..24 { let p = base.offset(0, dy, 0); if p.in_height() && w.is_loaded(p) && w.replaceable(p) && !w.chests.contains_key(&p) { spot = Some(p); break; } } }
    match spot {
        Some(p) => {
            w.set_cell_urgent(p, Cell::new(cairn));
            let mut slots = bag; slots.resize(inventory::CRATE_SLOTS.max(slots.len()), ItemStack::default());
            w.chests.insert(p, Chest { slots, cairn: true, made: w.tick });
            w.player.cairns.push(p);
            let max = if w.settings.difficulty == Difficulty::Brutal { 2 } else { 5 };
            while w.player.cairns.len() > max { let old = w.player.cairns.remove(0); inventory::spill(w, old); if w.block(old) == cairn { w.set_cell(old, Cell::AIR); } }
        }
        None => { for s in bag { if !s.is_empty() && let Some(id) = w.drop_item(w.player.pos + Vec3::Y, s, Vec3::ZERO) && let Some(e) = w.ents.get_mut(id) { e.persist = true; } } }
    }
}

pub fn respawn(w: &mut World) {
    if !w.player.dead { return; }
    let bed_ok = w.player.bed.filter(|b| w.is_loaded(*b) && w.reg.block(w.block(*b)).role == BlockRole::Bed);
    let (pos, yaw) = match bed_ok { Some(b) => (b.center() + Vec3::new(0.0, 0.6, 0.0), w.player.yaw), None => (w.player.spawn, w.player.spawn_yaw) };
    if bed_ok.is_none() && w.player.bed.is_some_and(|b| w.is_loaded(b)) { w.player.bed = None; }
    let p = &mut w.player;
    p.pos = pos; p.prev = pos; p.vel = Vec3::ZERO; p.yaw = yaw; p.input.yaw = yaw; p.pitch = 0.0; p.input.pitch = 0.0; p.input.dir = [0.0, 0.0];
    p.dead = false; p.hp = p.hp_max; p.food = 60_000; p.stamina = FULL; p.breath = 300; p.invuln = 60; p.dig_at = None; p.dig_progress = 0;
    let easy = easy(w);
    // nobody waits at the bedside: what hunted you has lost you, and what stands too close moves off
    for e in &mut w.ents.list {
        if !e.alive || e.kind != EntKind::Creature || e.owner == EntityId::PLAYER || e.pos.distance(pos) > 64.0 || w.moves.mover(e.id).is_some_and(|m| m.has(crate::moves::flag::BOSS)) { continue; }
        // on Fair the night gives a sleeper room
        if easy && !e.persist && e.brain.pack == 0 && w.creatures.kinds.get(e.def as usize).is_some_and(|k| k.cat == crate::entity::CAT_DARK) { e.alive = false; continue; }
        if e.target == EntityId::PLAYER || e.brain.foe == EntityId::PLAYER {
            e.target = EntityId::NONE; e.brain.foe = EntityId::NONE; e.brain.set(crate::entity::bit::FORCED, false); e.brain.go(crate::entity::State::Idle); e.goal = GoalKind::Idle; e.goal_ticks = 0;
        }
        if e.pos.distance(pos) < 20.0 && e.props.get(Prop::Aggressive) >= 40 { e.brain.go(crate::entity::State::Flee); let d = e.pos + (e.pos - pos).with_y(0.0).normalize_or(Vec3::X) * 24.0; e.brain.set_dest(d); }
        e.brain.cd = e.brain.cd.max(200);
    }
    for m in &mut w.moves.movers { m.set(crate::moves::flag::NOTICED, false); }
    let at = BlockPos::from_vec(pos); w.emit(at, EntityId::PLAYER, EventKind::Respawned);
}

// ------------------------------------------------------------------ where the player is

fn surroundings(w: &mut World) {
    let at = BlockPos::from_vec(w.player.pos);
    // biome changes after two steady seconds
    if w.tick.is_multiple_of(10) {
        let b = w.biome_at(at.x, at.z);
        if b.is_some() && b != w.player.biome { w.player.biome_wait += 1; if w.player.biome_wait >= 4 || w.player.biome.is_none() { w.player.biome = b; w.player.biome_wait = 0; w.emit(at, EntityId::PLAYER, EventKind::BiomeEntered { biome: b }); w.hud_dirty = true; } } else { w.player.biome_wait = 0; }
    }
    // landmarks are looked up only after the player has moved (no work, no allocation while standing still)
    if w.tick % 100 == 7 && w.player.marks_at.dist2(at) >= 64 {
        w.player.marks_at = at;
        let marks = if w.pocket { Vec::new() } else { w.generator.landmarks(at.x, at.z, 96) };
        for m in marks { if m.key.is_some() && m.at.dist2(at) <= (m.r as i64 + 6) * (m.r as i64 + 6) && let Err(i) = w.player.landmarks.binary_search(&m.key) { w.player.landmarks.insert(i, m.key); w.emit(m.at, EntityId::PLAYER, EventKind::Landmark { key: m.key }); } }
    }
    if w.tick % 200 == 13 && w.player.placed_total != w.player.bases_total { w.player.bases_total = w.player.placed_total; bases(w); }
    // closing things that are out of reach
    if w.tick % 10 == 3 {
        if let Some(c) = w.player.crate_open && !inventory::chest_at(w, c) { w.player.crate_open = None; w.hud_dirty = true; }
        inventory::packs_check(w);
        let t = w.player.talk; if !t.is_none() && w.ents.get(t).is_none_or(|e| e.pos.distance(w.player.pos) > 8.0) { w.player.talk = EntityId::NONE; w.hud_dirty = true; }
    }
}

/// Player-built areas from the placed-block tallies: neighbouring 16 m cells with enough blocks merge.
fn bases(w: &mut World) {
    let mut out: Vec<(BlockPos, u16, u32)> = Vec::new();
    let cells: Vec<((i32, i32), (u32, [i64; 3]))> = w.player.placed.iter().filter(|c| c.1.0 >= 4).map(|(k, v)| (*k, *v)).collect();
    let mut used = vec![false; cells.len()];
    for i in 0..cells.len() {
        if used[i] { continue; } used[i] = true;
        let (mut n, mut sum) = (cells[i].1.0, cells[i].1.1); let mut members = vec![cells[i].0]; let mut k = 0;
        while k < members.len() { let m = members[k]; k += 1; for j in 0..cells.len() { if !used[j] && (cells[j].0.0 - m.0).abs() <= 1 && (cells[j].0.1 - m.1).abs() <= 1 { used[j] = true; members.push(cells[j].0); n += cells[j].1.0; for a in 0..3 { sum[a] += cells[j].1.1[a]; } } } }
        if n >= 24 { let c = BlockPos::new((sum[0] / n as i64) as i32, (sum[1] / n as i64) as i32, (sum[2] / n as i64) as i32); let r = (8 + members.len() as u32 * 6 + (n as f32).sqrt() as u32).min(96) as u16; out.push((c, r, n)); }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0))); out.truncate(16);
    // a base is news the first time it appears and each time it quadruples
    for b in &out { let known = w.bases.iter().find(|o| o.0.dist2(b.0) <= 48 * 48).map(|o| o.2).unwrap_or(0); if known == 0 || b.2 >= known * 4 { w.emit(b.0, EntityId::PLAYER, EventKind::BaseFound { blocks: b.2.min(u16::MAX as u32) as u16 }); } }
    let old = std::mem::take(&mut w.bases);
    w.bases = out.into_iter().map(|b| { let known = old.iter().find(|o| o.0.dist2(b.0) <= 48 * 48).map(|o| o.2).unwrap_or(0); if known != 0 && b.2 < known * 4 { (b.0, b.1, known.max(1)) } else { b } }).collect();
}

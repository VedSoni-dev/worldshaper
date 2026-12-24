//! Filmstrips of the drawn effects: scripted fights, spells and world moments in the Classic valley, rendered through the real
//! `Renderer` frame by frame at 60 Hz and tiled into contact sheets, so that timing and single frames can be judged by eye.
//! `scripts/cargo-lock.sh run --release -p ws-render --example filmstrip -- [out_dir] [--only name] [--size 640x360] [--frames] [--bench]`
//! Sheets: blade, first_person, slam, death, telegraphs, spell_bolt, spell_burst, spell_legend, verbs, forms, atlas, topple, world, law, classes.
//! `--frames` also writes every captured frame on its own (for a close look); `--bench` measures a heavy fight.
use glam::Vec3;
use std::sync::Arc;
use std::time::Instant;
use ws_render::{impact, Camera, FrameInput, Renderer};
use ws_types::*;

#[path = "shared/world.rs"] mod world;

fn save(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba); enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("png header").write_image_data(rgba).expect("png data");
}
fn cam_at(eye: Vec3, look: Vec3, fov: f32) -> Camera { let d = (look - eye).normalize(); Camera { pos: eye, yaw: d.x.atan2(-d.z), pitch: d.y.asin(), fov_deg: fov, third_person: false } }
fn ent(id: u32, kind: EntKind, def: u16, look: u16, pos: Vec3, yaw: f32, anim: Anim) -> EntView {
    EntView { light: 0xF0, glow: 0, look_at: EntityId::NONE, id: EntityId(id), def, kind, prev: pos, pos, yaw_prev: yaw, yaw, head_pitch: 0.0, scale: 1.0, speed: 0.0, anim, mood: Mood::Content, mood_strength: 0, flags: 0, tint: 0, hurt: 255, look, thing: Thing::default() }
}
fn villagers() -> Vec<Appearance> {
    let skins = [0xF2D0B0, 0xE0AC84, 0xC98E68, 0xA86E4B, 0x7A4E36, 0x5A3A2A]; let hairs = [0x2A2220, 0x5A3A22, 0x8A5A2E, 0xC9A45A, 0xB5532E, 0xD8D4CC, 0x6E6A70];
    let tops = [0x54718A, 0x8A5A54, 0x6B8A5A, 0xB58A4A, 0x7A6A9A, 0x4A7A78, 0xA86A6A, 0x5A6470]; let bottoms = [0x4A4640, 0x5A4A3A, 0x3E4A5A, 0x6A5A48]; let accents = [0xD9A441, 0xC9584A, 0x6FB5A0, 0xE8D9B0, 0x8A6ABF, 0x4F8FBF];
    (0..12usize).map(|i| Appearance { height_pct: [100, 92, 108, 86, 104, 96, 112, 78, 100, 94, 106, 98][i], build_pct: [100, 118, 88, 100, 125, 92, 104, 96, 82, 112, 100, 90][i], skin: skins[(i * 5 + 1) % 6], hair: hairs[(i * 3 + 2) % 7], eyes: [0x3E5C52, 0x5A4632, 0x4A6A8A, 0x6A5A3A][i % 4],
        top: tops[i % 8], bottom: bottoms[i % 4], accent: accents[(i * 5) % 6], shoes: 0x33291F, face: (i % 8) as u8, hair_style: ((i * 5 + 1) % 9) as u8, beard: [0, 2, 0, 0, 3, 0, 1, 0, 4, 0, 0, 2][i], outfit: (i % 8) as u8, hat: [0, 1, 0, 3, 0, 2, 6, 0, 4, 5, 7, 8][i], cloak: [0, 0, 1, 0, 3, 0, 0, 2, 0, 0, 3, 1][i] }).collect()
}

/// A contact sheet being filled.
struct Sheet { name: String, w: u32, h: u32, cols: usize, frames: Vec<Vec<u8>>, each: bool, dir: std::path::PathBuf }
impl Sheet {
    fn push(&mut self, px: Vec<u8>) {
        if self.each { let d = self.dir.join(&self.name); let _ = std::fs::create_dir_all(&d); save(&d.join(format!("{:02}.png", self.frames.len())), self.w, self.h, &px); }
        self.frames.push(px);
    }
    fn finish(self) {
        if self.frames.is_empty() { return; }
        let gap = 4u32; let cols = self.cols.min(self.frames.len()) as u32; let rows = (self.frames.len() as u32).div_ceil(cols);
        let (sw, sh) = (cols * (self.w + gap) + gap, rows * (self.h + gap) + gap);
        let mut out = vec![0u8; (sw * sh * 4) as usize];
        for p in out.chunks_exact_mut(4) { p.copy_from_slice(&[24, 22, 30, 255]); }
        for (i, f) in self.frames.iter().enumerate() {
            let (cx, cy) = (gap + (i as u32 % cols) * (self.w + gap), gap + (i as u32 / cols) * (self.h + gap));
            for y in 0..self.h { let (s, d) = ((y * self.w * 4) as usize, (((cy + y) * sw + cx) * 4) as usize); out[d..d + (self.w * 4) as usize].copy_from_slice(&f[s..s + (self.w * 4) as usize]); }
        }
        let path = self.dir.join(format!("{}.png", self.name));
        save(&path, sw, sh, &out);
        println!("{}: {} frames -> {}", self.name, self.frames.len(), path.display());
    }
}

struct Stage { r: Renderer, snap: Snapshot, clock: f32, w: u32, h: u32, reg: Arc<Registry>, gen: ws_gen::Generator, origin: Vec3, each: bool, dir: std::path::PathBuf, only: Option<String> }
impl Stage {
    fn ground(&self, x: f32, z: f32) -> Vec3 { Vec3::new(x, self.gen.ground_y(x.floor() as i32, z.floor() as i32) as f32 + 1.0, z) }
    fn step(&mut self, cam: Camera) -> ws_render::FrameStats {
        self.clock += 1.0 / 60.0;
        let cam = impact::kicked(cam);
        let s = self.r.frame(&FrameInput { snap: &self.snap, alpha: 1.0, cam, time: self.clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: false });
        // the sim's "ticks since hurt" keeps counting
        for e in &mut self.snap.ents { e.hurt = e.hurt.saturating_add(1); e.prev = e.pos; }
        s
    }
    fn ev(&mut self, e: RenderEvent) { self.r.event(&e); }
    fn shot(&mut self) -> Vec<u8> { self.r.capture(self.w, self.h) }
    fn sheet(&self, name: &str, cols: usize) -> Option<Sheet> {
        if let Some(o) = &self.only { if !o.split(',').any(|k| k == name) { return None; } }
        Some(Sheet { name: name.into(), w: self.w, h: self.h, cols, frames: Vec::new(), each: self.each, dir: self.dir.clone() })
    }
    /// Let whatever is still in the air end, and empty the scene.
    fn rest(&mut self) { self.snap.ents.clear(); let cam = cam_at(self.origin + Vec3::new(0.0, 30.0, 0.0), self.origin + Vec3::new(0.0, 60.0, 1.0), 60.0); for _ in 0..720 { self.step(cam); } self.r.event(&RenderEvent::Title { text: String::new(), sub: String::new(), style: Sym::new("law") }); }
    fn species(&self, key: &str) -> u16 { self.reg.species.iter().position(|s| s.key.as_str() == key).unwrap_or(0) as u16 }
    fn hold(&mut self, key: &str) { let mut hud = HudView::default(); hud.slots = vec![ItemStack::default(); SLOTS]; hud.slots[0] = ItemStack::new(Thing::item(Sym::new(key)), 1); hud.selected = 0; self.snap.hud = Arc::new(hud); }
    fn spell(&self, form: Option<SpellForm>, verb: Option<SpellVerb>, nth: usize) -> Option<&SpellDef> { self.reg.spells.iter().filter(|s| form.map_or(true, |f| s.form == f) && verb.map_or(true, |v| s.verb == v)).nth(nth) }
}

/// Fire every stage of a spell at once, as a sim without a wind-up does, or spread over a short cast.
fn cast(st: &mut Stage, by: EntityId, d: &SpellDef, from: Vec3, to: Vec3, power: u8, stage: SpellStage) {
    st.ev(RenderEvent::Spell { by, spell: d.key, form: d.form, verb: d.verb, from, to, stage, power, color: d.color });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_dir = std::path::PathBuf::from("target/filmstrip");
    let (mut w, mut h, mut only, mut each, mut bench) = (640u32, 360u32, None::<String>, false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--size" => { i += 1; let (a, b) = args[i].split_once('x').expect("WxH"); w = a.parse().expect("w"); h = b.parse().expect("h"); }
            "--only" => { i += 1; only = Some(args[i].clone()); }
            "--frames" => each = true,
            "--bench" => bench = true,
            s => out_dir = s.into(),
        }
        i += 1;
    }
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let world::World { reg, generator, spawn, centre: _, meshes, tiles } = world::build(3);
    let mut r = Renderer::new(None, w, h, &AppSettings::default()).expect("renderer");
    r.registry(reg.clone());
    for m in meshes { r.mesh(m); }
    for t in tiles { r.lod(t); }
    r.people(Arc::new(villagers()));
    r.flush_uploads();
    let sp = Vec3::new(spawn.x as f32 + 0.5, spawn.y as f32, spawn.z as f32 + 0.5);
    let mut snap = Snapshot::default();
    snap.sky = SkyState { time: 0.2, cloud: 0.35, moon_phase: 0.42, wind: [0.9, 0.35], ..SkyState::default() };
    snap.player.pos = sp; snap.player.prev = sp; snap.player.eye = 1.62; snap.player.on_ground = true;
    let mut st = Stage { r, snap, clock: 100.0, w, h, reg: reg.clone(), gen: generator, origin: sp, each, dir: out_dir.clone(), only };
    // a level patch of ground near the spawn for the fights: least height spread over a 9 x 9 square
    let mut best = (f32::MAX, sp);
    for dz in (-40..40).step_by(4) { for dx in (-40..40).step_by(4) {
        let (cx, cz) = (sp.x + dx as f32, sp.z + dz as f32);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for z in -4..=4 { for x in -4..=4 { let g = st.gen.ground(cx as i32 + x, cz as i32 + z); let y = g.y as f32; lo = lo.min(y); hi = hi.max(y); if g.water > g.y { hi += 50.0; } } }
        let score = (hi - lo) + (dx * dx + dz * dz) as f32 * 0.0005;
        if score < best.0 { best = (score, st.ground(cx, cz)); }
    } }
    let arena = best.1;
    println!("arena at {arena:?} (height spread {:.1})", best.0);
    st.origin = arena;
    let metal = reg.items.iter().find(|d| d.key.as_str().contains("bellmetal") || d.key.as_str().contains("ingot")).map(|d| d.key).unwrap_or(Sym::new("blade"));
    let (wolf, giant) = (st.species("wolf"), st.species("stonehusk"));
    let blade = Thing::item(Sym::new("blade"));
    let t0 = Instant::now();

    // ---------- a villager with a blade against a wolf: the three-blow string, seen from the side ----------
    for (name, weapon) in [("blade", "blade"), ("maul", "maul"), ("spear", "spear")] {
        let Some(mut sheet) = st.sheet(name, 6) else { continue };
        let a = arena; let b = st.ground(arena.x + 2.1, arena.z);
        let mid = (a + b) * 0.5;
        let cam = cam_at(mid + Vec3::new(0.3, 1.5, -4.6), mid + Vec3::new(0.2, 0.85, 0.0), 55.0);
        st.snap.ents = vec![EntView { thing: Thing::item(Sym::new(weapon)), ..ent(10, EntKind::Villager, 0, 2, a, std::f32::consts::FRAC_PI_2, Anim::Idle) }, ent(11, EntKind::Creature, wolf, 0, b, -std::f32::consts::FRAC_PI_2, Anim::Idle)];
        for _ in 0..30 { st.step(cam); }
        let class = ws_render::vfx_swing::class_of(&reg, Sym::new(weapon), false);
        let s: Vec<_> = (0..3).map(|i| *ws_render::vfx_swing::swing(class, i)).collect();
        // start frames of the three blows and the frames they land on
        let starts = [20usize, 54, 90];
        let lands: Vec<usize> = (0..3).map(|i| starts[i] + (s[i].dur * s[i].hit * 60.0).round() as usize).collect();
        let powers = [38u8, 62, 97];
        let mut caps: Vec<usize> = Vec::new();
        for i in 0..3 { let wind = starts[i] + (s[i].dur * s[i].wind * 60.0) as usize; caps.extend([starts[i] + 3, wind, wind + 2, lands[i], lands[i] + 1, lands[i] + 3]); }
        caps.extend((lands[2] + 4..lands[2] + 10).step_by(1)); caps.extend([lands[2] + 13, lands[2] + 18, lands[2] + 26, lands[2] + 40, lands[2] + 60, lands[2] + 90]);
        for f in 0..lands[2] + 92 {
            for i in 0..3 {
                if f == starts[i] { st.ev(RenderEvent::Slash { by: EntityId(10), weapon: Sym::new(weapon), material: metal, step: i as u8 }); st.snap.ents[0].anim = Anim::Attack; }
                if f == lands[i] {
                    let at = st.snap.ents[1].pos + Vec3::new(-0.25, 0.55, 0.0);
                    st.ev(RenderEvent::Impact { at, dir: Vec3::X, power: powers[i], kind: if weapon == "maul" { DamageKind::Blunt } else { DamageKind::Pierce }, who: EntityId(11), by: EntityId(10), kill: i == 2 });
                    st.snap.ents[1].hurt = 0; st.snap.ents[1].pos.x += 0.35 + 0.3 * i as f32;
                    if i == 2 { st.snap.ents[1].anim = Anim::Dead; }
                }
            }
            st.step(cam);
            if caps.contains(&f) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- the same string in the first person ----------
    if let Some(mut sheet) = st.sheet("first_person", 6) {
        let a = arena; let b = st.ground(arena.x, arena.z - 2.0);
        st.snap.player.pos = a; st.snap.player.prev = a; st.hold("blade");
        let eye = a + Vec3::Y * 1.62;
        let cam = cam_at(eye, b + Vec3::Y * 0.7, 75.0);
        st.snap.ents = vec![ent(11, EntKind::Creature, wolf, 0, b, std::f32::consts::PI, Anim::Idle)];
        for _ in 0..30 { st.step(cam); }
        let s: Vec<_> = (0..3).map(|i| *ws_render::vfx_swing::swing(ws_render::vfx_swing::BLADE, i)).collect();
        let starts = [20usize, 54, 90];
        let lands: Vec<usize> = (0..3).map(|i| starts[i] + (s[i].dur * s[i].hit * 60.0).round() as usize).collect();
        let mut caps: Vec<usize> = Vec::new();
        for i in 0..3 { let wind = starts[i] + (s[i].dur * s[i].wind * 60.0) as usize; caps.extend([starts[i] + 4, wind, wind + 2, wind + 4, lands[i], lands[i] + 2]); }
        caps.extend([lands[2] + 4, lands[2] + 5, lands[2] + 6, lands[2] + 7, lands[2] + 9, lands[2] + 14]);
        for f in 0..lands[2] + 20 {
            for i in 0..3 {
                if f == starts[i] { st.snap.player.swing = st.snap.player.swing.wrapping_add(1); }
                if f == lands[i] { st.ev(RenderEvent::Impact { at: b + Vec3::new(0.0, 0.55, 0.3), dir: Vec3::NEG_Z, power: [38, 62, 97][i], kind: DamageKind::Pierce, who: EntityId(11), by: EntityId::PLAYER, kill: i == 2 }); st.snap.ents[0].hurt = 0; st.snap.ents[0].pos.z -= 0.3; if i == 2 { st.snap.ents[0].anim = Anim::Dead; } }
            }
            st.step(cam);
            if caps.contains(&f) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- every weapon class, the frame its second blow lands ----------
    if let Some(mut sheet) = st.sheet("classes", 4) {
        let a = arena;
        let cam = cam_at(a + Vec3::new(1.2, 1.7, -4.0), a + Vec3::new(0.6, 0.95, 0.0), 55.0);
        for (ci, weapon) in ["", "blade", "axe", "maul", "spear", "dagger", "pick", "crag_staff", "scythe", "claw", "bite", "blade"].iter().enumerate() {
            let who = if ci >= 9 && ci <= 10 { ent(10, EntKind::Creature, wolf, 0, a, std::f32::consts::FRAC_PI_2, Anim::Attack) } else { EntView { thing: if weapon.is_empty() { Thing::default() } else { Thing::item(Sym::new(weapon)) }, ..ent(10, EntKind::Villager, 0, ci as u16, a, std::f32::consts::FRAC_PI_2, Anim::Idle) } };
            st.snap.ents = vec![who];
            for _ in 0..12 { st.step(cam); }
            let class = if ci == 0 { ws_render::vfx_swing::FIST } else { ws_render::vfx_swing::class_of(&reg, Sym::new(weapon), ci >= 9 && ci <= 10) };
            let step = if ci == 11 { 2 } else { (ci % 3) as u8 };
            let s = *ws_render::vfx_swing::swing(class, step);
            st.ev(RenderEvent::Slash { by: EntityId(10), weapon: Sym::new(weapon), material: metal, step });
            let land = (s.dur * s.hit * 60.0).round() as usize;
            for f in 0..=land + 1 { st.step(cam); if f == land { sheet.push(st.shot()); } }
            for _ in 0..50 { st.step(cam); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- a giant's slam on someone standing in the open: telegraph, hit-stop, ink frames, aftermath ----------
    if let Some(mut sheet) = st.sheet("slam", 5) {
        let a = arena; let g = st.ground(arena.x + 3.4, arena.z);
        let cam = cam_at(a + Vec3::new(-1.6, 1.2, -5.2), a + Vec3::new(1.5, 1.5, 0.0), 62.0);
        st.snap.ents = vec![ent(10, EntKind::Villager, 0, 4, a, std::f32::consts::FRAC_PI_2, Anim::Idle), EntView { scale: 1.0, ..ent(12, EntKind::Creature, giant, 0, g, -std::f32::consts::FRAC_PI_2, Anim::Idle) }];
        for _ in 0..30 { st.step(cam); }
        let s = *ws_render::vfx_swing::swing(ws_render::vfx_swing::MAUL, 2);
        let land = 70usize; let start = land - (s.dur * s.hit * 60.0).round() as usize;
        let caps = [14usize, 30, 46, 58, 64, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 79, 82, 88, 100, 130];
        for f in 0..132 {
            if f == 10 { st.ev(RenderEvent::Telegraph { by: EntityId(12), mv: Sym::new("slam"), at: a, dir: Vec3::NEG_X, r: 2.4, len: 2.4, ticks: 20, color: 0 }); }
            if f == start { st.ev(RenderEvent::Slash { by: EntityId(12), weapon: Sym::new("slam"), material: Sym::default(), step: 2 }); st.snap.ents[1].anim = Anim::Attack; }
            if f == land { st.ev(RenderEvent::Impact { at: a + Vec3::Y * 0.9, dir: Vec3::new(-1.0, 0.2, 0.0), power: 100, kind: DamageKind::Blunt, who: EntityId(10), by: EntityId(12), kill: false }); st.ev(RenderEvent::Shake { at: a, power: 0.8 }); st.snap.ents[0].hurt = 0; st.snap.ents[0].pos.x -= 1.4; }
            st.step(cam);
            if caps.contains(&f) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- a killing blow close up, frame by frame ----------
    if let Some(mut sheet) = st.sheet("death", 6) {
        let a = arena; let b = st.ground(arena.x + 2.0, arena.z);
        let cam = cam_at(b + Vec3::new(-0.4, 1.0, -3.2), b + Vec3::new(0.3, 0.6, 0.0), 55.0);
        st.snap.ents = vec![EntView { thing: blade, ..ent(10, EntKind::Villager, 0, 6, a, std::f32::consts::FRAC_PI_2, Anim::Idle) }, ent(11, EntKind::Creature, wolf, 0, b, -std::f32::consts::FRAC_PI_2, Anim::Idle)];
        for _ in 0..30 { st.step(cam); }
        let s = *ws_render::vfx_swing::swing(ws_render::vfx_swing::BLADE, 2);
        let land = 10 + (s.dur * s.hit * 60.0).round() as usize;
        for f in 0..land + 80 {
            if f == 10 { st.ev(RenderEvent::Slash { by: EntityId(10), weapon: Sym::new("blade"), material: metal, step: 2 }); }
            if f == land { st.ev(RenderEvent::Impact { at: b + Vec3::new(-0.25, 0.55, 0.0), dir: Vec3::new(1.0, 0.15, 0.0), power: 97, kind: DamageKind::Pierce, who: EntityId(11), by: EntityId(10), kill: true }); st.snap.ents[1].anim = Anim::Dead; st.snap.ents[1].hurt = 0; }
            st.step(cam);
            if (f + 2 >= land && f < land + 12) || (f >= land + 12 && (f - land) % 6 == 0 && f < land + 78) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- telegraphs from above ----------
    if let Some(mut sheet) = st.sheet("telegraphs", 4) {
        let a = arena;
        let cam = cam_at(a + Vec3::new(0.0, 13.0, -11.0), a + Vec3::new(0.0, 0.0, 1.0), 60.0);
        for _ in 0..10 { st.step(cam); }
        let moves: [(&str, Vec3, f32, f32); 6] = [("charge", Vec3::new(-7.0, 0.0, -2.0), 1.0, 8.0), ("sweep", Vec3::new(-1.0, 0.0, 3.0), 3.0, 4.5), ("slam", Vec3::new(5.0, 0.0, 3.5), 2.2, 2.2), ("spin", Vec3::new(5.5, 0.0, -2.5), 2.4, 2.4), ("summon", Vec3::new(-5.5, 0.0, 4.5), 1.8, 1.8), ("shockwave", Vec3::new(0.5, 0.0, -3.0), 3.0, 3.0)];
        for f in 0..76 {
            if f == 2 { for (mv, o, r, len) in moves { let at = st.ground(a.x + o.x, a.z + o.z); st.ev(RenderEvent::Telegraph { by: EntityId::NONE, mv: Sym::new(mv), at, dir: Vec3::new(1.0, 0.0, 0.3), r, len, ticks: 20, color: 0 }); } }
            st.step(cam);
            if [8, 20, 34, 48, 56, 60, 63, 68].contains(&f) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- spells: three whole casts ----------
    let seqs: [(&str, Option<SpellForm>, Option<SpellVerb>, usize, u8, f32); 3] = [("spell_bolt", Some(SpellForm::Bolt), None, 0, 75, 11.0), ("spell_burst", Some(SpellForm::Burst), None, 0, 75, 0.0), ("spell_legend", Some(SpellForm::Rain), None, 0, 100, 9.0)];
    for (name, form, verb, nth, power, dist) in seqs {
        let Some(mut sheet) = st.sheet(name, 6) else { continue };
        let Some(d) = st.spell(form, verb, nth).cloned() else { println!("{name}: no such spell in the registry"); continue };
        println!("{name}: {} ({:?} {:?} {:?})", d.name, d.form, d.verb, d.subject);
        let a = arena; let b = st.ground(arena.x + dist, arena.z + 0.5);
        let mid = (a + b) * 0.5;
        let back = 6.0 + dist * 0.55;
        let cam = cam_at(mid + Vec3::new(-0.5, 2.6 + dist * 0.12, -back), mid + Vec3::new(0.0, if power >= 100 { 4.5 } else { 1.2 }, 0.0), 62.0);
        st.snap.ents = vec![ent(10, EntKind::Villager, 0, 9, a, std::f32::consts::FRAC_PI_2, Anim::Idle)];
        if dist > 0.0 { st.snap.ents.push(ent(11, EntKind::Creature, wolf, 0, b, -std::f32::consts::FRAC_PI_2, Anim::Idle)); }
        for _ in 0..20 { st.step(cam); }
        let (from, to) = (a + Vec3::new(0.3, 1.25, 0.0), if dist > 0.0 { b + Vec3::Y * 0.1 } else { a });
        let caps: Vec<usize> = if power >= 100 { vec![8, 20, 32, 38, 44, 50, 54, 56, 57, 58, 59, 60, 64, 70, 80, 95, 110, 130, 160, 200, 240, 280, 320, 360] } else { vec![8, 16, 24, 32, 36, 38, 40, 42, 44, 46, 48, 50, 53, 56, 60, 66, 74, 86] };
        for f in 0..*caps.last().unwrap() + 2 {
            if f == 4 { cast(&mut st, EntityId(10), &d, from, to, power, SpellStage::Charge); }
            if f == 36 { cast(&mut st, EntityId(10), &d, from, to, power, SpellStage::Release); if dist > 0.0 { cast(&mut st, EntityId(10), &d, from, to, power, SpellStage::Travel); } cast(&mut st, EntityId(10), &d, from, to, power, SpellStage::Impact); }
            st.step(cam);
            if caps.contains(&f) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- one tile per verb, per form, and for every spell in the registry: the landing, a sixth of a second in ----------
    let tile = |st: &mut Stage, d: &SpellDef, power: u8, wait: usize| -> Vec<u8> {
        let a = st.origin; let far = !matches!(d.form, SpellForm::Self_ | SpellForm::Burst);
        let b = if far { st.ground(a.x + 7.0, a.z + 0.5) } else { a };
        let mid = (a + b) * 0.5;
        let cam = cam_at(mid + Vec3::new(-0.6, 3.4, -8.5), mid + Vec3::new(0.0, 1.5, 0.0), 62.0);
        st.snap.ents = vec![ent(10, EntKind::Villager, 0, 9, a, std::f32::consts::FRAC_PI_2, Anim::Idle)];
        for _ in 0..3 { st.step(cam); }
        let (from, to) = (a + Vec3::new(0.3, 1.25, 0.0), if far { b + Vec3::Y * 0.1 } else { a });
        for s in [SpellStage::Release, SpellStage::Travel, SpellStage::Impact] { if s != SpellStage::Travel || far { cast(st, EntityId(10), d, from, to, power, s); } }
        for _ in 0..wait { st.step(cam); }
        let px = st.shot();
        // let it finish out of sight: move well away between tiles so marks on the ground do not pile up
        st.origin = st.ground(st.origin.x, st.origin.z + 0.0);
        for _ in 0..70 { st.step(cam); }
        px
    };
    if let Some(mut sheet) = st.sheet("verbs", 4) {
        for v in SpellVerb::ALL { let d = st.spell(None, Some(*v), 0).cloned().unwrap_or(SpellDef { key: Sym::new("made_up"), verb: *v, form: SpellForm::Bolt, power: 75, color: 0xD9BEF7, ..SpellDef::default() }); println!("verbs: {:?} -> {} ({:?} {:?})", v, d.name, d.form, d.subject); let px = tile(&mut st, &d, 75, 22); sheet.push(px); st.rest(); }
        sheet.finish();
    }
    if let Some(mut sheet) = st.sheet("forms", 4) {
        for fm in SpellForm::ALL { let d = st.spell(Some(*fm), None, 1).or(st.spell(Some(*fm), None, 0)).cloned().unwrap_or(SpellDef { key: Sym::new("made_up"), verb: SpellVerb::Raise, form: *fm, power: 75, color: 0xD9BEF7, ..SpellDef::default() }); println!("forms: {:?} -> {} ({:?} {:?})", fm, d.name, d.verb, d.subject); let px = tile(&mut st, &d, 75, 22); sheet.push(px); st.rest(); }
        sheet.finish();
    }
    if let Some(mut sheet) = st.sheet("atlas", 12) {
        let all: Vec<SpellDef> = st.reg.spells.to_vec();
        for d in &all { let px = tile(&mut st, d, d.power, 20); sheet.push(px); for _ in 0..200 { st.step(cam_at(st.origin + Vec3::Y * 40.0, st.origin + Vec3::Y * 80.0, 60.0)); } }
        println!("atlas: {} spells", all.len());
        sheet.finish(); st.rest();
    }

    // ---------- a tree comes down ----------
    if let Some(mut sheet) = st.sheet("topple", 6) {
        let a = st.ground(arena.x + 1.0, arena.z + 3.0);
        let cam = cam_at(a + Vec3::new(-3.0, 3.2, -12.0), a + Vec3::new(2.5, 3.4, 0.0), 60.0);
        for _ in 0..10 { st.step(cam); }
        let tree = reg.trees.first();
        let (trunk, leaf) = tree.map(|t| (t.trunk, t.leaf)).unwrap_or((Sym::new("log"), Sym::new("leaves")));
        for f in 0..230 {
            if f == 4 { st.ev(RenderEvent::Topple { at: a, dir: Vec3::new(1.0, 0.0, -0.15), height: 8, trunk, leaf }); }
            st.step(cam);
            if [6, 14, 24, 40, 60, 80, 96, 106, 114, 120, 124, 128, 132, 140, 150, 170, 190, 220].contains(&f) { sheet.push(st.shot()); }
        }
        sheet.finish(); st.rest();
    }

    // ---------- small pleasures: a block set down, one broken, a door, a chest, a pot, digging ----------
    if let Some(mut sheet) = st.sheet("world", 6) {
        let a = arena;
        let at = |dx: f32, dz: f32, up: f32| { let g = st.gen.ground_y((a.x + dx) as i32, (a.z + dz) as i32) as f32; Vec3::new((a.x + dx).floor() + 0.5, g + 1.0 + up, (a.z + dz).floor() + 0.5) };
        let spots = [at(-3.0, 0.0, 0.5), at(-1.0, 0.0, 0.5), at(1.0, 0.0, 0.5), at(3.0, 0.0, 0.5), at(5.0, 0.0, 0.5)];
        let cam = cam_at(a + Vec3::new(1.0, 2.6, -6.0), a + Vec3::new(1.0, 0.6, 0.0), 62.0);
        st.snap.player.pos = a + Vec3::new(1.0, 0.0, -6.0);
        for _ in 0..10 { st.step(cam); }
        let keys: [(&str, u32); 5] = [("place_stone", 0x9A9488), ("crumble", 0xA5573E), ("door", 0), ("crate", 0), ("cook", 0)];
        for f in 0..50 {
            if f == 2 { for (i, (k, c)) in keys.iter().enumerate() { st.ev(RenderEvent::Fx { at: spots[i], fx: Sym::new(k), color: *c, n: 8 }); } }
            st.step(cam);
            if [3, 5, 7, 10, 14, 19, 26, 34, 44].contains(&f) { sheet.push(st.shot()); }
        }
        // digging, first person: the cracks spread under the pick, each stroke lands on the beat
        let b = a; let bp = BlockPos::new(b.x.floor() as i32 + 1, st.gen.ground_y(b.x.floor() as i32 + 1, b.z.floor() as i32 - 1), b.z.floor() as i32 - 1);
        st.snap.player.pos = b; st.snap.player.prev = b; st.hold("pick");
        let eye = b + Vec3::Y * 1.62;
        let cam = cam_at(eye, Vec3::new(bp.x as f32 + 0.5, bp.y as f32 + 1.0, bp.z as f32 + 0.5), 75.0);
        st.snap.player.target = Some((bp, Face::PosY));
        for f in 0..120 { st.snap.player.dig = f as f32 / 120.0; st.step(cam); if [10, 38, 50, 52, 54, 75, 100, 104, 118].contains(&f) { sheet.push(st.shot()); } }
        st.snap.player.dig = 0.0; st.snap.player.target = None; st.snap.player.pos = st.origin;
        sheet.finish(); st.rest();
    }

    // ---------- a law is born: the ripple crosses the land, each thing answers in turn, the title is inked across the sky ----------
    if let Some(mut sheet) = st.sheet("law", 4) {
        let a = arena;
        let cam = cam_at(a + Vec3::new(-6.0, 7.0, -16.0), a + Vec3::new(6.0, 4.5, 14.0), 68.0);
        st.snap.ents.clear();
        let kinds = [st.species("woolback"), st.species("longear"), wolf, st.species("branchdeer")];
        for i in 0..14u32 { let (dx, dz) = (((i * 7919) % 37) as f32 - 12.0, 4.0 + i as f32 * 3.4); let p = st.ground(a.x + dx, a.z + dz); st.snap.ents.push(ent(20 + i, EntKind::Creature, kinds[i as usize % 4], 0, p, i as f32, Anim::Idle)); }
        for i in 0..4u32 { let p = st.ground(a.x + 2.0 + i as f32 * 1.6, a.z + 6.0 + i as f32); st.snap.ents.push(ent(60 + i, EntKind::Villager, 0, i as u16, p, 3.0 + i as f32, if i == 1 { Anim::Talk } else { Anim::Idle })); }
        for _ in 0..40 { st.step(cam); }
        for f in 0..330 {
            if f == 4 { st.ev(RenderEvent::Ripple { at: a + Vec3::new(0.0, 0.0, 2.0), color: 0xE8C56A }); st.ev(RenderEvent::Title { text: "Wolves Hunt Only at Night".into(), sub: "a law of Wrenfold, written this morning".into(), style: Sym::new("law") }); }
            st.step(cam);
            if [6, 10, 16, 24, 34, 46, 60, 80, 110, 150, 200, 320].contains(&f) { sheet.push(st.shot()); }
        }
        // a boss arrives at dusk
        st.snap.sky.time = 0.56;
        for _ in 0..30 { st.step(cam); }
        st.ev(RenderEvent::Title { text: "The Stonehusk".into(), sub: "it only minds when you take what it sleeps beside".into(), style: Sym::new("boss") });
        for f in 0..130 { st.step(cam); if [30, 60, 90, 128].contains(&f) { sheet.push(st.shot()); } }
        st.snap.sky.time = 0.2;
        sheet.finish(); st.rest();
    }
    println!("sheets in {:.1} s", t0.elapsed().as_secs_f32());

    // ---------- cost of a heavy fight ----------
    if bench {
        let a = arena;
        st.snap.ents.clear();
        for i in 0..40u32 { let p = st.ground(a.x + ((i * 13) % 11) as f32 * 1.5 - 8.0, a.z + (i / 6) as f32 * 1.8 - 2.0); st.snap.ents.push(ent(100 + i, EntKind::Creature, [wolf, giant][(i % 9 == 0) as usize], 0, p, i as f32, Anim::Attack)); }
        for i in 0..12u32 { let p = st.ground(a.x + i as f32 * 1.3 - 7.0, a.z - 4.0); st.snap.ents.push(EntView { thing: blade, ..ent(200 + i, EntKind::Villager, 0, i as u16, p, 0.0, Anim::Attack) }); }
        let cam = cam_at(a + Vec3::new(0.0, 6.0, -14.0), a + Vec3::new(0.0, 0.5, 2.0), 70.0);
        let spells: Vec<SpellDef> = st.reg.spells.iter().take(24).cloned().collect();
        let run = |st: &mut Stage, fight: bool, frames: usize| -> (f32, f32, f32, f32, usize) {
            let (mut cpu, mut hooks, mut vfx, mut gpu, mut n) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), 0usize);
            for f in 0..frames {
                if fight {
                    // per second: 30 blows landing, 30 weapon strokes, 6 telegraphs, 6 spells in every stage, a tree, blocks breaking
                    if f % 2 == 0 { let (i, j) = ((f / 2) % 52, (f / 2 * 7 + 3) % 52); let (wa, wb) = (st.snap.ents[i].id, st.snap.ents[j].id); let at = st.snap.ents[j].pos + Vec3::Y * 0.7;
                        st.ev(RenderEvent::Slash { by: wa, weapon: Sym::new(["blade", "claw", "maul", "bite", "spear"][f % 5]), material: Sym::default(), step: (f % 3) as u8 });
                        st.ev(RenderEvent::Impact { at, dir: Vec3::new((f as f32).cos(), 0.1, (f as f32).sin()), power: [30, 55, 75, 96][f / 2 % 4], kind: [DamageKind::Blunt, DamageKind::Pierce, DamageKind::Fire, DamageKind::Shock][f / 2 % 4], who: wb, by: wa, kill: f % 40 == 0 }); n += 2; }
                    if f % 10 == 0 { let d = &spells[(f / 10) % spells.len()]; let (from, to) = (st.snap.ents[f % 52].pos + Vec3::Y * 1.2, st.snap.ents[(f * 3 + 1) % 52].pos); for s in [SpellStage::Charge, SpellStage::Release, SpellStage::Travel, SpellStage::Impact] { cast(st, EntityId(100), d, from, to, if f % 120 == 0 { 100 } else { 75 }, s); n += 1; }
                        st.ev(RenderEvent::Telegraph { by: EntityId(100), mv: Sym::new(["slam", "charge", "sweep"][f / 10 % 3]), at: to, dir: Vec3::X, r: 2.0, len: 5.0, ticks: 16, color: 0 }); n += 1; }
                    if f % 60 == 0 { st.ev(RenderEvent::Topple { at: st.snap.ents[f % 52].pos, dir: Vec3::X, height: 8, trunk: Sym::new("paleleaf_log"), leaf: Sym::new("paleleaf_leaves") }); st.ev(RenderEvent::Fx { at: a + Vec3::Y, fx: Sym::new("crumble"), color: 0x9A9488, n: 8 }); n += 2; }
                }
                let s = st.step(cam);
                std::thread::sleep(std::time::Duration::from_millis(6));
                cpu.push(s.cpu_ms); hooks.push(st.r.cpu_split().hooks); vfx.push(ws_render::vfx::cpu_ms()); gpu.push(st.r.pass_stats().iter().find(|p| p.name.contains("translucent")).map(|p| p.ms).unwrap_or(0.0));
            }
            let med = |v: &mut Vec<f32>| { v.sort_by(|a, b| a.total_cmp(b)); v[v.len() / 2] };
            (med(&mut cpu), med(&mut hooks), med(&mut vfx), med(&mut gpu), n)
        };
        run(&mut st, false, 120);
        let quiet = run(&mut st, false, 300);
        let fight = run(&mut st, true, 600);
        let (strokes, marks) = ws_render::vfx::counts();
        println!("bench  quiet: frame {:.2} ms, hooks {:.3} ms, vfx {:.3} ms, translucent pass {:.3} ms GPU", quiet.0, quiet.1, quiet.2, quiet.3);
        println!("bench  fight: frame {:.2} ms, hooks {:.3} ms, vfx {:.3} ms, translucent pass {:.3} ms GPU  ({} events in 10 s; {} strokes, {} marks on the last frame)", fight.0, fight.1, fight.2, fight.3, fight.4, strokes, marks);
        println!("bench  the fight costs {:+.3} ms GPU in the translucent pass and {:+.3} ms CPU in the hooks", fight.3 - quiet.3, fight.1 - quiet.1);
        for p in st.r.pass_stats() { println!("  pass {:<18} {:.3} ms", p.name, p.ms); }
    }
}

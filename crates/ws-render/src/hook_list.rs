//! The list of extra passes. This file belongs to the entities/particles/icons/forming/ui agent: construct your passes here.
//! Order matters only within a stage: passes draw in the order they are returned.
//! One pass owns everything that is not terrain, sky or post, because the pieces feed each other:
//! forming sites spawn particles and tell creatures to assemble, bubbles follow entity heads, the UI samples the icon atlas.
use crate::entities::{self, Bubbles, Entities, EntityFrame, PartBatch, PartGpu, PartInst, PartView, SceneParams, MAX_BLOBS, MAX_PARTS};
use crate::forming::{Forming, FormingGpu};
use crate::particles::{ParticleGpu, Particles, MAX_PARTICLES};
use crate::ui_pass::UiPass;
use crate::{gpu::Gpu, hooks::*, FrameInput, DEPTH_FORMAT, SHADOW_FORMAT};
use glam::{Mat4, Vec3};
use std::sync::Arc;
use ws_types::{Appearance, Registry, RenderEvent};
use ws_ui::Draw;

pub(crate) fn install(gpu: &Gpu, shared: &Shared) -> Vec<Box<dyn Pass>> { vec![Box::new(Extras::new(gpu, shared))] }

struct Extras {
    reg: Arc<Registry>, people: Arc<Vec<Appearance>>,
    ents: Entities, parts: PartGpu, view: PartView, shadow_view: PartView, hand_view: PartView, batch: PartBatch, blob_batch: PartBatch, hand_batch: PartBatch, hand: Vec<PartInst>,
    particles: Particles, particle_gpu: ParticleGpu, forming: Forming, forming_gpu: FormingGpu,
    ui: UiPass, bubbles: Bubbles, scribe: ws_ui::Scribe, bubble_draws: Vec<Draw>,
    vfx: crate::vfx::Vfx, vfx_gpu: crate::vfx::VfxGpu, impact_gpu: crate::impact::ImpactGpu,
    shadows: bool, hi: bool, draws: u32,
}
impl Extras {
    fn new(gpu: &Gpu, shared: &Shared) -> Self {
        let (d, q) = (&gpu.device, &gpu.queue);
        let parts = PartGpu::with_shadows(d, q, gpu.hdr_format, DEPTH_FORMAT, SHADOW_FORMAT, 1, true, Some((&shared.shadow_view, &shared.shadow_sampler)));
        Extras { reg: Arc::new(Registry::default()), people: Arc::new(Vec::new()), ents: Entities::new(), view: parts.view(d), shadow_view: parts.view(d), hand_view: parts.view(d), batch: parts.batch(d, MAX_PARTS), blob_batch: parts.batch(d, MAX_BLOBS), hand_batch: parts.batch(d, 256), hand: Vec::with_capacity(256), parts,
            particles: Particles::new(), particle_gpu: ParticleGpu::new(d, gpu.hdr_format, Some(DEPTH_FORMAT), 1, true), forming: Forming::new(), forming_gpu: FormingGpu::new(d, gpu.hdr_format, Some(DEPTH_FORMAT), 1, true),
            ui: UiPass::new(d, q, gpu.out_format), bubbles: Bubbles::default(), scribe: ws_ui::Scribe::new(), bubble_draws: Vec::with_capacity(512), shadows: false, hi: true, draws: 0,
            vfx: crate::vfx::Vfx::new(), vfx_gpu: crate::vfx::VfxGpu::new(gpu), impact_gpu: crate::impact::ImpactGpu::new(gpu) }
    }
}
/// Scene uniform that matches what the terrain shaders see (docs/build/render-hooks.md).
fn scene_from(g: &GlobalsData, view_proj: Mat4, time: f32, h: f32) -> SceneParams {
    let k = g.key_dir[3]; let fc = g.fog_color; let hz = g.sky_horizon;
    SceneParams { view_proj: view_proj.to_cols_array_2d(), sun_dir: [g.key_dir[0], g.key_dir[1], g.key_dir[2], 0.0], sun_col: [g.key_color[0] * k, g.key_color[1] * k, g.key_color[2] * k, 1.0], sky_col: g.ambient_sky, bounce_col: g.ambient_ground,
        block_col: [g.block_light[0] * g.block_light[3], g.block_light[1] * g.block_light[3], g.block_light[2] * g.block_light[3], 1.0], fog_col: [hz[0] * fc[0], hz[1] * fc[1], hz[2] * fc[2], fc[3]],
        cam_right: [g.cam_right[0], g.cam_right[1], g.cam_right[2], time], cam_up: [g.cam_up[0], g.cam_up[1], g.cam_up[2], 0.0], misc: [g.ambient_ground[3], 1.0, h, 0.0], shadow_vp: g.shadow_vp, shadow: g.shadow }
}
impl Pass for Extras {
    fn name(&self) -> &'static str { "extras" }
    fn stages(&self) -> u32 { STAGE_OPAQUE | STAGE_TRANSLUCENT | STAGE_UI | if self.shadows { STAGE_SHADOW0 } else { 0 } }
    fn wants_ui_blur(&self) -> bool { self.ui.wants_blur() || self.impact_gpu.on() }
    fn registry(&mut self, _gpu: &Gpu, reg: &Arc<Registry>) { self.reg = reg.clone(); self.ui.icons.invalidate(); self.ents.registry_changed(); }
    fn people(&mut self, _gpu: &Gpu, people: &Arc<Vec<Appearance>>) { self.people = people.clone(); }
    fn event(&mut self, _gpu: &Gpu, e: &RenderEvent, now: f32) {
        match e {
            RenderEvent::Fx { at, fx, color, n } => { if fx.as_str() == "fizzle" && self.forming.fizzle(*at, now) { return; } self.particles.fx(*at, *fx, *color, *n); self.vfx.fx_key(*at, fx.as_str(), *color, *n, now, &mut self.ents, &mut self.particles); }
            RenderEvent::Forming { at, size, kind, ticks, color } => self.forming.start(*at, *size, *kind, *ticks, *color, now),
            RenderEvent::Ripple { at, color } => { self.forming.ripple(*at, *color, &mut self.particles); self.vfx.event(e, now, &self.reg, &mut self.ents, &mut self.particles); }
            RenderEvent::Bubble { who, text, mood } => self.bubbles.say(*who, text, *mood),
            RenderEvent::Telegraph { by, mv, ticks, .. } => { self.ents.telegraph(*by, mv.as_str(), *ticks, now); self.vfx.event(e, now, &self.reg, &mut self.ents, &mut self.particles); }
            // blows, weapon strokes, telegraphs, spells, titles, falling trees
            _ => self.vfx.event(e, now, &self.reg, &mut self.ents, &mut self.particles),
        }
    }
    fn image(&mut self, gpu: &Gpu, id: u64, w: u32, h: u32, rgba: &[u8]) { self.ui.image(&gpu.device, &gpu.queue, id, w, h, rgba); }
    fn clear_world(&mut self) { self.ents.reset(); self.particles.clear(); self.forming.clear(); self.bubbles.clear(); self.vfx.clear(); }
    fn resize(&mut self, gpu: &Gpu, shared: &Shared, t: &TargetViews) { self.ui.set_backdrop(&gpu.device, t.ui_blur); self.vfx_gpu.resize(gpu, t.depth); self.impact_gpu.resize(gpu, shared, t); }
    fn prepare(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, f: &FrameInput, ctx: &FrameCtx) {
        let q = &gpu.queue; let cam = ctx.cam.pos; let h = ctx.render_size.1 as f32;
        self.shadows = ctx.quality.shadows; self.hi = ctx.quality.step <= 2;
        let scene = scene_from(ctx.globals, ctx.view_proj, ctx.time, h);
        self.view.set(q, &scene);
        self.shadow_view.set(q, &SceneParams { view_proj: ctx.shadow_vp[0].to_cols_array_2d(), ..scene });
        // effects first: a creature that finishes forming this frame is assembled from its first frame
        self.particles.amount = ctx.quality.particles; self.particles.cap = ((MAX_PARTICLES as f32 * ctx.quality.particles.clamp(0.25, 1.0)) as usize).max(1024);
        self.forming.update(ctx.time, ctx.dt, cam, &mut self.particles, &mut self.ents);
        self.forming_gpu.upload(q, &self.forming.ghosts);
        // entities. Until the snapshot carries voxel light, sky light comes from how deep in a cave the camera is.
        let sky = (15.0 * (1.0 - 0.9 * ctx.sky.in_cave.clamp(0.0, 1.0))) as u8; let detail = ctx.quality.detail_distance;
        entities::set_darkness(1.0 - ctx.globals.ambient_sky[3]);
        let grid = entities::light_grid().lock();
        let light = |p: Vec3| grid.sample(p).unwrap_or((sky, 0u8));
        let visible = |p: Vec3, r: f32| ctx.sphere_visible(p, r) && ctx.section_visible(p);
        let ef = EntityFrame { snap: f.snap, alpha: f.alpha, cam, time: ctx.time, dt: ctx.dt, registry: &self.reg, people: &self.people, light: &light, visible: &visible, part_cap: if ctx.quality.step >= 4 { 6000 } else { MAX_PARTS }, detail };
        self.ents.build(&ef);
        let look = entities::player_look();
        let held = f.snap.hud.slots.get(f.snap.hud.selected as usize).filter(|s| s.count > 0).map(|s| s.thing).unwrap_or_default();
        if ctx.cam.third_person { self.ents.add_player(&ef, &look, held, ctx.cam.yaw, ctx.cam.pitch); self.hand.clear(); }
        else if f.hide_hand { self.hand.clear(); } else { self.ents.build_hand(&mut self.hand, &ef, &look, held, true); }
        // drawn effects: they take what the entities queued (struck-down bodies, the hand's blows), add their own solid parts
        // (pieces, falling trees, block pops) to the part list, and may spawn particles, so particles are advanced after them
        let t0 = std::time::Instant::now();
        self.vfx.frame(f, ctx, &self.reg, &mut self.ents, &mut self.particles);
        self.vfx.bits.build(&mut self.ents.parts, if ctx.quality.step >= 4 { 6000 } else { MAX_PARTS }, cam, ctx.time);
        self.vfx_gpu.upload(gpu, &self.vfx, ctx, ctx.shared);
        crate::vfx::note_stats(t0.elapsed().as_secs_f32() * 1000.0, self.vfx.strokes.len(), self.vfx.decals.len());
        self.impact_gpu.prepare(gpu, &self.vfx.impact, ctx);
        self.vfx.impact.shown(ctx.time);
        self.particles.update(ctx.dt, ctx.sky.wind); self.particles.build(cam);
        self.particle_gpu.upload(q, &self.particles.inst);
        self.batch.upload(q, &self.ents.parts); self.blob_batch.upload(q, &self.ents.blobs); self.hand_batch.upload(q, &self.hand);
        // the hand is modelled in view space, so its light directions are rotated into view space too
        let vr = Mat4::from_mat3(glam::Mat3::from_mat4(ctx.view)); let sd = vr.transform_vector3(Vec3::new(scene.sun_dir[0], scene.sun_dir[1], scene.sun_dir[2]));
        let aspect = ctx.render_size.0 as f32 / ctx.render_size.1.max(1) as f32;
        self.hand_view.set(q, &SceneParams { view_proj: entities::hand_proj(aspect).to_cols_array_2d(), sun_dir: [sd.x, sd.y, sd.z, 0.0], fog_col: [0.0; 4], cam_right: [1.0, 0.0, 0.0, ctx.time], cam_up: [0.0, 1.0, 0.0, 0.0], shadow: [0.0; 4], ..scene });
        // interface: speech bubbles go under the HUD
        self.ui.begin(ctx.time);
        let scale = f.ui.map(|l| l.scale).filter(|s| *s > 0.0).unwrap_or((ctx.out_size.1 as f32 / 720.0).clamp(1.0, 3.0));
        let canvas = [ctx.out_size.0 as f32 / scale, ctx.out_size.1 as f32 / scale];
        // speech is laid out by ws-ui's shared scrap function with the embedded fonts; its atlas is the pass's second glyph atlas
        self.scribe.begin(scale); self.bubble_draws.clear();
        self.bubbles.draw_scraps(ctx.dt, &self.ents, cam, ctx.view_proj, canvas, &mut self.scribe, &mut self.bubble_draws);
        let dirty = self.scribe.take_dirty(); self.ui.upload_atlas(q, 1, self.scribe.atlas(), dirty);
        // words across the sky are written with the same scribe, under the speech
        let day = ((ctx.sky.time * std::f32::consts::TAU).sin() * 3.0 + 0.5).clamp(0.0, 1.0) * (1.0 - 0.8 * ctx.sky.in_cave.clamp(0.0, 1.0));
        // the interface letters titles itself (ws-ui valley_story.rs); here only when there is none (captures, film strips)
        if f.ui.is_none() { self.vfx.title.draw(ctx.time, canvas, day, &mut self.scribe, &mut self.bubble_draws); }
        let dirty = self.scribe.take_dirty(); self.ui.upload_atlas(q, 1, self.scribe.atlas(), dirty);
        self.ui.add(&self.bubble_draws, scale, true);
        if let Some(list) = f.ui { self.ui.upload_atlas(q, 0, f.atlas, list.atlas_dirty); self.ui.add(&list.items, scale, false); }
        self.ui.finish(&gpu.device, q, ctx.out_size);
        self.ui.offscreen(q, enc, &self.reg);
        self.draws = 0;
    }
    fn draw(&mut self, stage: Stage, rp: &mut wgpu::RenderPass<'_>, _ctx: &FrameCtx) {
        match stage {
            Stage::Shadow(0) => { self.parts.draw_shadow(rp, &self.shadow_view, &self.batch, 0..self.batch.len); self.draws += 1; }
            Stage::Shadow(_) => {}
            Stage::Opaque => {
                self.parts.draw(rp, &self.view, &self.batch, 0..self.batch.len, self.hi);
                if !self.shadows { self.parts.draw_blobs(rp, &self.view, &self.blob_batch, 0..self.blob_batch.len); }
                self.parts.draw(rp, &self.hand_view, &self.hand_batch, 0..self.hand_batch.len, true);
                self.draws += 3;
            }
            Stage::Translucent => { self.draws += self.vfx_gpu.draw(rp); self.forming_gpu.draw(rp, &self.view); self.particle_gpu.draw(rp, &self.view); self.draws += 2; }
            Stage::Ui => { self.draws += self.impact_gpu.draw(rp); self.ui.draw(rp); self.draws += self.ui.stats.1; }
        }
    }
    fn counts(&self) -> PassCounts { PassCounts { draws: self.draws, ents: self.ents.drawn } }
    fn gpu_bytes(&self) -> u64 { ((MAX_PARTS + MAX_BLOBS + 256) * 64 + MAX_PARTICLES * 40) as u64 + self.ui.gpu_bytes() + self.vfx_gpu.gpu_bytes() }
}

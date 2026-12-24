//! HUD and in-game overlays: pack/craft/fuse/describe, talk, World History, map, world options, pause, death.
//! `GameUi` holds only interface state (which overlay is open, what is typed, which entry is selected).
//! Everything about the world comes in read-only through `Snapshot`; everything it wants goes out as `UiAction`.
use crate::controls::key_label;
use crate::draw::*;
use crate::icons::Icon;
use crate::text::TextStyle;
use crate::widgets::*;
use arrayvec::ArrayString;
use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::Arc;
use ws_types::*;
use ws_types::glam;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Overlay { #[default] None, Pause, Pack, Craft, Fuse, Describe, Spells, Talk, History, Map, Options, Settings, Death, Catalogue, Sky, WriteLaw }
impl Overlay {
    pub fn is_bench(self) -> bool { matches!(self, Overlay::Pack | Overlay::Craft | Overlay::Fuse | Overlay::Describe | Overlay::Spells | Overlay::Catalogue | Overlay::Sky | Overlay::WriteLaw) }
}

/// Pure layout: where everything on the HUD and each overlay sits for a canvas (ui.md sections 10 and 11).
pub mod layout {
    use crate::draw::Rect;
    #[derive(Clone, Copy, Debug)]
    pub struct HudRects { pub crosshair: Rect, pub target: Rect, pub prompt: Rect, pub hotbar: Rect, pub health: Rect, pub hunger: Rect, pub breath: Rect, pub world: Rect, pub forming: Rect, pub banner: Rect, pub whisper: Rect, pub captions: Rect, pub pinned: Rect, pub spell: Rect }
    pub fn hud(c: Rect) -> HudRects {
        let (cx, cy) = ((c.w * 0.5).round(), (c.h * 0.5).round()); let hx = ((c.w - 464.0) * 0.5).round();
        HudRects {
            crosshair: Rect::new(cx - 8.0, cy - 8.0, 16.0, 16.0), target: Rect::new(cx + 24.0, cy - 12.0, 240.0, 24.0), prompt: Rect::new(cx - 160.0, cy + 40.0, 320.0, 28.0),
            hotbar: Rect::new(hx, c.h - 64.0, 464.0, 48.0), health: Rect::new(hx, c.h - 80.0, 224.0, 8.0), hunger: Rect::new(hx + 240.0, c.h - 80.0, 224.0, 8.0), breath: Rect::new(((c.w - 224.0) * 0.5).round(), c.h - 96.0, 224.0, 8.0),
            world: Rect::new(24.0, 24.0, 168.0, 28.0), forming: Rect::new(c.w - 192.0, 24.0, 168.0, 28.0), banner: Rect::new(((c.w - 480.0) * 0.5).round(), 24.0, 480.0, 56.0),
            whisper: Rect::new(24.0, c.h - 56.0, 320.0f32.min(hx - 40.0), 32.0), captions: Rect::new(((c.w - 560.0) * 0.5).round(), c.h - 172.0, 560.0, 72.0), pinned: Rect::new(c.w - 240.0, cy - 40.0, 216.0, 80.0),
            spell: Rect::new(hx + 464.0 + 16.0, c.h - 64.0, 168.0, 48.0),
        }
    }
    pub fn workbench(c: Rect) -> Rect { Rect::new(((c.w - 760.0) * 0.5).round(), ((c.h - 480.0) * 0.5).round(), 760.0, 480.0) }
    pub fn talk(c: Rect) -> Rect { Rect::new(((c.w - 640.0) * 0.5).round(), c.h - 288.0, 640.0, 264.0) }
    pub fn book(c: Rect) -> Rect { Rect::new(((c.w - 880.0) * 0.5).round(), ((c.h - 520.0) * 0.5).round(), 880.0, 520.0) }
    pub fn pause(c: Rect) -> Rect { Rect::new(64.0, 160.0, 280.0, (c.h - 224.0).max(200.0)) }
}

/// What the world asks for a thing about to be made, from `ws_create`: its worth, what is offered so far, the wonder it takes,
/// and the lines the page shows (a refusal, a substitution: "You have never seen keening. The world guesses: glass.").
#[derive(Clone, Debug, Default, PartialEq)] pub struct Offer { pub worth: u32, pub offered: u32, pub wonder: u16, /** What the world says: a refusal, a substitution, what it would take. */ pub lines: Vec<String>, /** The real things it would take from the pack, laid on the page. */ pub things: Vec<(Thing, u16)> }
/// A making the player is considering, for whoever works out what it would cost.
#[derive(Clone, Debug, PartialEq)] pub enum Idea { Words(String), Fuse(Thing, Thing, Option<Thing>) }
pub(crate) struct Banner { pub title: String, pub line: String, pub kind: CauseKind, pub age: f32, pub hold: f32 }
pub(crate) struct Whisper { pub text: String, pub kind: Option<CauseKind>, pub age: f32 }
pub(crate) struct Caption { pub text: String, pub age: f32, /** radians from straight ahead; None = speech */ pub dir: Option<f32> }
pub(crate) struct FormingRow { pub label: String, pub left: f32 }
pub(crate) type Tmp = ArrayString<96>;
macro_rules! tmp { ($($a:tt)*) => {{ let mut s = $crate::game::Tmp::new(); let _ = write!(s, $($a)*); s }}; }
pub(crate) use tmp;
pub use crate::game_menus::changes as changed_options;
pub use crate::game_menus::{AiPage, AiRow};

pub struct GameUi {
    pub(crate) reg: Arc<Registry>, pub(crate) look: Appearance, pub(crate) overlay: Overlay, pub(crate) hud_hidden: bool, pub(crate) yaw: f32, pub(crate) eye: glam::Vec3,
    // hud
    pub(crate) banners: VecDeque<Banner>, title_next: Option<crate::valley_story::TitleCard>, pub(crate) whispers: Vec<Whisper>, pub(crate) captions: Vec<Caption>, pub(crate) forming: Vec<FormingRow>,
    sel_seen: u8, pub(crate) sel_age: f32, hp_seen: u16, pub(crate) hp_flash: f32, food_seen: u16, pub(crate) food_flash: f32, pub(crate) pinned: Option<LawId>, talk_seen: EntityId,
    // workbench
    pub(crate) held: Option<(u8, u16)>, pub(crate) inspect: u8, pub(crate) craft_search: String, pub(crate) craft_sel: Sym, pub(crate) craft_n: i32, pub(crate) craft_can: bool, pub(crate) craft_material: u8,
    pub(crate) fuse: [u8; 3], pub(crate) made_seen: usize, pub(crate) made: Option<Thing>, pub(crate) waiting: f32,
    pub(crate) describe: String, pub(crate) describe_kind: usize, pub(crate) describe_words: Vec<(String, bool)>, pub(crate) describe_for: String,
    pub(crate) spell_sel: usize, pub(crate) spell_tab: usize, pub(crate) comp: [usize; 3], pub(crate) comp_power: f32, pub(crate) comp_name: String,
    // talk
    pub(crate) say: String, pub(crate) talk_mode: usize,
    // book
    pub(crate) book_tab: usize, pub(crate) book_sel: EntryId, pub(crate) book_law: LawId, pub(crate) book_search: String, pub(crate) book_filter: u64, pub(crate) book_rows: Vec<(u32, u32)>, pub(crate) book_key: (usize, usize, u64, u64),
    pub(crate) confirm: Option<LawId>, pub(crate) also: u64, pub(crate) pressure_sel: usize,
    // map
    pub(crate) map_zoom: usize, pub(crate) map_image: Option<(u64, [f32; 2], f32)>,
    // options, settings
    pub(crate) opts: Option<Box<WorldSettings>>, pub(crate) opts_tab: usize, pub(crate) app_edit: Option<Box<AppSettings>>, pub(crate) set_tab: usize,
    pub(crate) death_line: String,
    // valley style and gifts
    pub(crate) book_page: usize, pub(crate) page_cool: f32, pub(crate) gifts_seen: [u8; 9], pub(crate) gifts_init: bool, pub(crate) bloom: Option<(Gift, u8, f32)>, pub(crate) wonder_seen: u16, pub(crate) wonder_age: f32,
    pub(crate) talk_sig: u32, pub(crate) talk_age: f32, pub(crate) talk_anchor: Option<[f32; 2]>, pub(crate) spell_turned: usize, /** the last finished making stays on the page after the sim has put it away */ pub(crate) made_page: Option<MakingView>, pub(crate) cat_search: String, pub(crate) cat_kind: usize, pub(crate) cat_page: usize, pub(crate) law_words: String, pub(crate) offer: Option<Offer>, pub(crate) title: Option<crate::valley_story::TitleCard>, pub(crate) thread_from: Sym, pub(crate) thread_try: (Sym, Sym, f32), pub(crate) clue_sel: Sym, pub(crate) quest_sel: Sym, pub(crate) met_sel: Option<Thing>, pub(crate) met_kind_sel: usize, pub(crate) tweak: String, pub(crate) tweaks: u8, pub(crate) making_seen: u64, /** what the AI is doing, for the AI tab of Settings (ws-app fills it) */ pub ai: crate::game_menus::AiPage,
    /** A smoothed frame counter, for the corner of play (set each frame in `tick`). */ pub(crate) fps: f32,
    /// The Craft page (craft_cards.rs): the group shown, its cards, and the material of the chosen one.
    pub(crate) craft_group: usize, pub(crate) craft_was: usize, pub(crate) craft_of: Thing, pub(crate) cards: Vec<crate::craft_cards::Card>, pub(crate) cards_sig: u64,
    /// Help for beginners: margin notes, "What can I do?", the recipe helper (guide.rs; docs/build/ui-api.md, "Guide").
    pub guide: crate::guide::Guide,
}
impl Default for GameUi { fn default() -> Self { Self::new() } }

impl GameUi {
    pub fn new() -> GameUi {
        GameUi {
            guide: crate::guide::Guide::new(),
            reg: Arc::new(ws_content::content().registry.clone()), look: Appearance::default(), overlay: Overlay::None, hud_hidden: false, yaw: 0.0, eye: glam::Vec3::ZERO,
            banners: VecDeque::new(), title_next: None, whispers: Vec::new(), captions: Vec::new(), forming: Vec::new(), sel_seen: 255, sel_age: 9.0, hp_seen: 0, hp_flash: 0.0, food_seen: 0, food_flash: 0.0, pinned: None, talk_seen: EntityId::NONE,
            held: None, inspect: 255, craft_search: String::new(), craft_sel: Sym::NONE, craft_n: 1, craft_can: false, craft_material: 255, fuse: [255; 3], made_seen: usize::MAX, made: None, waiting: 0.0,
            describe: String::new(), describe_kind: 0, describe_words: Vec::new(), describe_for: String::new(), spell_sel: 0, spell_tab: 0, comp: [0, 0, 0], comp_power: 40.0, comp_name: String::new(),
            say: String::new(), talk_mode: 0, book_tab: 0, book_sel: EntryId(0), book_law: LawId(0), book_search: String::new(), book_filter: 0, book_rows: Vec::new(), book_key: (usize::MAX, 0, 0, 0), confirm: None, also: 0, pressure_sel: 0,
            map_zoom: 0, map_image: None, opts: None, opts_tab: 0, app_edit: None, set_tab: 0, death_line: String::new(), book_page: 0, page_cool: 0.0, gifts_seen: [0; 9], gifts_init: false, bloom: None, wonder_seen: 0, wonder_age: 9.0, talk_sig: 0, talk_age: 0.0, talk_anchor: None, spell_turned: 0, made_page: None, cat_search: String::new(), cat_kind: 0, cat_page: 0, law_words: String::new(), offer: None, title: None, thread_from: Sym::NONE, thread_try: (Sym::NONE, Sym::NONE, 0.0), clue_sel: Sym::NONE, quest_sel: Sym::NONE, met_sel: None, met_kind_sel: 0, tweak: String::new(), tweaks: 0, making_seen: 0, ai: Default::default(), fps: 60.0, craft_group: 0, craft_was: 0, craft_of: Thing::default(), cards: Vec::new(), cards_sig: 0,
        }
    }
    /// Call on `RenderEvent::Registry`.
    pub fn set_registry(&mut self, r: Arc<Registry>) { self.reg = r; }
    /// Camera heading in radians: 0 = north (-z), clockwise positive. Drives the compass and caption arrows.
    pub fn set_view(&mut self, yaw: f32, _pitch: f32) { self.yaw = yaw; }
    /// The exact reading of the Describe text from `ws_create::describe` (`Made::words`), for word highlighting.
    /// Without it the interface marks the words it knows from the registry itself.
    pub fn set_describe_words(&mut self, text: &str, words: Vec<(String, bool)>) { self.describe_for.clear(); self.describe_for.push_str(text); self.describe_words = words; }
    /// Optional top-down picture for the map: image id (as `Draw::Image`), world x/z at its centre, metres across.
    /// Where the head of the villager being talked to is on the canvas (pt), so their words are held up beside it.
    pub fn set_talk_anchor(&mut self, mouth: Option<[f32; 2]>) { self.talk_anchor = mouth; }
    /// What the world asks for the thing on the making page (worth, offered, wonder, refusal or substitution lines).
    pub fn set_offer(&mut self, offer: Option<Offer>) { self.offer = offer; }
    /// The spell the Cast key would send; the sim does not know which one the player has turned to.
    pub fn set_spell(&mut self, i: usize) { self.spell_turned = i; }
    pub(crate) fn spell_now<'a>(&self, hud: &'a HudView) -> Option<&'a SpellDef> { hud.spells.get(self.spell_turned.min(hud.spells.len().saturating_sub(1))) }
    /// What is on the making page now (None when it is closed or empty).
    pub fn idea(&self, hud: &HudView) -> Option<Idea> {
        let at = |i: u8| hud.slots.get(i as usize).filter(|s| !s.is_empty()).map(|s| s.thing);
        match self.overlay { Overlay::Describe if self.describe.trim().chars().count() >= 3 => Some(Idea::Words(self.describe.clone())), Overlay::Fuse => Some(Idea::Fuse(at(self.fuse[0])?, at(self.fuse[1])?, at(self.fuse[2]))), _ => None }
    }
    pub fn set_map_image(&mut self, image: Option<(u64, [f32; 2], f32)>) { self.map_image = image; }
    pub fn overlay(&self) -> Overlay { self.overlay }
    pub fn open(&mut self, o: Overlay) { if self.overlay != o { self.held = None; } if self.overlay == Overlay::None { self.made_page = None; self.made = None; } self.overlay = o; }
    pub fn close(&mut self) { self.overlay = Overlay::None; self.held = None; }
    /// The pointer should be free (not steering the camera).
    pub fn wants_cursor(&self) -> bool { self.overlay != Overlay::None || self.guide.is_open() }
    /// Single player: the sim should hold still under this overlay. Talk, the workbench and the book keep the world alive.
    pub fn pauses_sim(&self) -> bool { matches!(self.overlay, Overlay::Pause | Overlay::Options | Overlay::Settings | Overlay::Map) }
    pub fn hud_hidden(&self) -> bool { self.hud_hidden }
    /// Play the gift-earned moment now (it also plays by itself when a gift's level rises in HudView).
    pub fn show_gift(&mut self, gift: Gift, level: u8) { self.bloom = Some((gift, level, 0.0)); }

    /// Discrete things from the sim: law banners and whispers, captions, forming jobs.
    pub fn event(&mut self, e: &RenderEvent) {
        if self.guide.event(e) { return; }
        match e {
            RenderEvent::Toast { title, text, icon, entry } => {
                let kind = cause_from_icon(*icon);
                if entry.0 != 0 { // the page of a law comes with its ripple: an act of the story steps back and is said again after
                    if let Some(mut t) = self.title.take_if(|t| t.style == 1) { t.age = 0.0; self.title_next = Some(t); }
                    if self.banners.len() < 8 { let lines = 1 + text.len() / 60; self.banners.push_back(Banner { title: ws_types::text::clean(title, 64), line: ws_types::text::clean(text, 160), kind: kind.unwrap_or(CauseKind::Director), age: 0.0, hold: 6.0 + 2.0 * (lines.saturating_sub(1)) as f32 }); } }
                else { let t = if text.is_empty() { title.clone() } else if title.is_empty() { text.clone() } else { format!("{title} \u{00B7} {text}") }; self.whisper(&t, kind); }
            }
            RenderEvent::Bubble { text, .. } => { if self.captions.len() >= 3 { self.captions.remove(0); } self.captions.push(Caption { text: ws_types::text::clean(text, 140), age: 0.0, dir: None }); }
            RenderEvent::Sound { at, sound, gain, .. } => {
                let k = sound.as_str(); let name = match k { "howl" => "A howl", "bell" => "A bell rings", "thunder" => "Thunder", "growl" => "Growling", "explode" => "An explosion", "law" => "The world shifts", "forming_start" => "Something is forming", _ => "" };
                if !name.is_empty() && *gain > 0.05 { let d = *at - self.eye; let ang = d.x.atan2(-d.z) - self.yaw; if self.captions.iter().all(|c| c.text != name) { if self.captions.len() >= 3 { self.captions.remove(0); } self.captions.push(Caption { text: name.to_owned(), age: 0.0, dir: Some(ang) }); } }
            }
            RenderEvent::Forming { kind, ticks, .. } => { if self.forming.len() < 3 { self.forming.push(FormingRow { label: format!("Forming: a new {}", kind.label().to_lowercase()), left: *ticks as f32 / TPS as f32 + 0.5 }); } }
            RenderEvent::Died => { self.open(Overlay::Death); }
            // One great moment at a time: an act of the story waits until the page of a new law has been read.
            RenderEvent::Title { text, sub, style } => { let t = crate::valley_story::TitleCard::new(text, sub, *style); if t.style == 1 && !self.banners.is_empty() { self.title_next = Some(t); } else { self.title = Some(t); } }
            RenderEvent::Impact { .. } | RenderEvent::Telegraph { .. } => if let Some(t) = &mut self.title { t.hurry(); },
            RenderEvent::Saved => self.whisper("World saved", None),
            RenderEvent::Registry(r) => self.reg = r.clone(),
            _ => {}
        }
    }
    pub(crate) fn whisper(&mut self, text: &str, kind: Option<CauseKind>) { if self.whispers.len() >= 4 { self.whispers.remove(0); } self.whispers.push(Whisper { text: brief(text), kind, age: 0.0 }); }

    pub fn frame(&mut self, ui: &mut Ui, snap: &Snapshot, app: &AppSettings) -> Vec<UiAction> {
        let hud = snap.hud.clone(); let dt = ui.dt();
        // The Plain style is a setting; switching swaps the whole atlas, so it happens before anything is drawn.
        let want = if app.plain_ui { crate::valley::UiStyle::Plain } else { crate::valley::UiStyle::Valley }; if ui.style() != want { ui.set_style(want); }
        self.eye = snap.player.pos + glam::Vec3::new(0.0, snap.player.eye, 0.0);
        if self.look != app.profile.look { self.look = app.profile.look.clone(); }
        self.tick(dt, &hud, snap);
        let talking = self.overlay == Overlay::Talk;
        self.keys(ui, &hud);
        if (!self.hud_hidden || self.overlay != Overlay::None) && !matches!(self.overlay, Overlay::Options | Overlay::Settings) { self.hud(ui, snap, &hud, app); }
        if ui.valley() { self.v_title(ui); } else if let Some(t) = self.title.take() { self.whisper(&if t.sub.is_empty() { t.text } else { format!("{} \u{00B7} {}", t.text, t.sub) }, None); }
        self.bench(ui, snap, &hud);
        self.talk(ui, &hud);
        self.book(ui, snap, &hud);
        self.map(ui, snap, &hud);
        self.options(ui, &hud);
        self.settings(ui, app);
        self.pause(ui, snap, &hud, app);
        self.death(ui, snap, &hud);
        // Closing the Talk panel (Esc, T, a click outside, another page) lets go of them; otherwise they stay held.
        if talking && self.overlay != Overlay::Talk && hud.talk.is_some() { ui.emit(UiAction::Command(Command::EndTalk)); }
        { let ctx = crate::guide::GuideCtx { overlay: self.overlay != Overlay::None, pack: self.overlay.is_bench(), book: self.overlay == Overlay::History, map: self.overlay == Overlay::Map, talk: self.overlay == Overlay::Talk, quiet: hud.boss.is_some() || (self.hud_hidden && self.overlay == Overlay::None) || matches!(self.overlay, Overlay::Pause | Overlay::Death | Overlay::Options | Overlay::Settings) };
            let reg = self.reg.clone(); if self.guide.frame(ui, snap, app, &reg, ctx) { self.close(); } }
        if ui.valley() { self.v_bloom(ui, &hud); } else if let Some((g, _, age)) = self.bloom && age < 0.02 { self.whisper(&format!("A gift: {}", g.label()), None); }
        ui.take_actions()
    }

    fn tick(&mut self, dt: f32, hud: &HudView, snap: &Snapshot) {
        if self.title.is_none() && let Some(b) = self.banners.front_mut() { b.age += dt; if b.age > b.hold + 0.75 { self.banners.pop_front(); } }
        if self.title.is_none() && self.banners.is_empty() { self.title = self.title_next.take(); }
        if hud.boss.is_none() { for w in &mut self.whispers { w.age += dt; } } self.whispers.retain(|w| w.age < crate::valley_hud::whisper_life(&w.text));
        for c in &mut self.captions { c.age += dt; } self.captions.retain(|c| c.age < 4.0 + c.text.len() as f32 * 0.04);
        for f in &mut self.forming { f.left -= dt; } self.forming.retain(|f| f.left > 0.0);
        if hud.selected != self.sel_seen { self.sel_seen = hud.selected; self.sel_age = 0.0; } else { self.sel_age += dt; }
        if hud.hp != self.hp_seen { if self.hp_seen != 0 { self.hp_flash = 1.0; } self.hp_seen = hud.hp; } self.hp_flash = (self.hp_flash - dt * 3.0).max(0.0);
        if hud.food != self.food_seen { if self.food_seen != 0 && hud.food < self.food_seen { self.food_flash = 1.0; } self.food_seen = hud.food; } self.food_flash = (self.food_flash - dt * 3.0).max(0.0);
        self.waiting = (self.waiting - dt).max(0.0);
        // The frame counter: a spring toward the real frame rate, so it settles rather than flickers.
        let inst = (1.0 / dt).clamp(1.0, 1000.0); let target = if self.fps <= 0.0 { inst } else { self.fps + (inst - self.fps) * 0.15 }; self.fps = target;
        // A conversation opened by the sim opens the panel; one that ended closes it.
        let who = hud.talk.as_ref().map(|t| t.who).unwrap_or(EntityId::NONE);
        if who != self.talk_seen { self.talk_seen = who; if !who.is_none() && self.overlay == Overlay::None { self.open(Overlay::Talk); }
        if who.is_none() && self.overlay == Overlay::Talk { self.close(); } }
        if self.overlay == Overlay::Talk && hud.talk.is_none() { self.close(); }
        // Something new was made in this world: show its card on the bench.
        if self.made_seen == usize::MAX { self.made_seen = hud.creations.len(); }
        // Wonder and gifts: notice the moment they change.
        if hud.wonder != self.wonder_seen { if self.gifts_init { self.wonder_age = 0.0; } self.wonder_seen = hud.wonder; } self.wonder_age += dt;
        for g in hud.gifts.iter() { let i = (g.gift as usize).min(8); if g.level > self.gifts_seen[i] { if self.gifts_init && self.bloom.is_none() { self.bloom = Some((g.gift, g.level, 0.0)); } self.gifts_seen[i] = g.level; } }
        if let Some(t) = &mut self.title { t.age += dt; if t.age > t.life() { self.title = None; } } if self.thread_try.0.is_some() { self.thread_try.2 += dt; }
        if let Some(m) = &hud.making { if !m.done { self.waiting = 0.0; self.made_page = None; } else if self.made_page.as_ref() != Some(m) { self.made_page = Some(m.clone()); } }
        self.gifts_init = true; if let Some(b) = &mut self.bloom { b.2 += dt; if b.2 > 6.0 { self.bloom = None; } }
        if hud.creations.len() > self.made_seen { self.made = hud.creations.last().copied(); self.waiting = 0.0; } self.made_seen = hud.creations.len();
        if snap.player.dead && !matches!(self.overlay, Overlay::Death | Overlay::History) { self.open(Overlay::Death); }
        if !snap.player.dead && self.overlay == Overlay::Death { self.close(); }
    }

    fn keys(&mut self, ui: &mut Ui, hud: &HudView) {
        if self.guide.keys(ui) { return; }
        if ui.typing() { return; }
        let toggle = |s: &mut GameUi, o: Overlay| { if s.overlay == o { s.close() } else if s.overlay == Overlay::None || (s.overlay.is_bench() && o.is_bench()) { s.open(o) } };
        if ui.key(UiKey::Action(Action::Inventory)) { if self.overlay.is_bench() { self.close() } else if self.overlay == Overlay::None { self.open(Overlay::Pack) } }
        if ui.key(UiKey::Action(Action::Fuse)) { toggle(self, Overlay::Fuse); }
        if ui.key(UiKey::Action(Action::Describe)) { toggle(self, Overlay::Describe); }
        if ui.key(UiKey::Action(Action::History)) { toggle(self, Overlay::History); }
        if ui.key(UiKey::Action(Action::Map)) { toggle(self, Overlay::Map); }
        if ui.key(UiKey::Action(Action::Talk)) && hud.talk.is_some() { toggle(self, Overlay::Talk); }
        if ui.key(UiKey::Action(Action::HideUi)) { self.hud_hidden = !self.hud_hidden; }
        if self.overlay == Overlay::None && (ui.key(UiKey::Action(Action::Pause)) | ui.key(UiKey::Escape)) { self.open(Overlay::Pause); ui.sound("open"); }
    }

    // ---------- HUD ----------
    fn hud(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView, app: &AppSettings) {
        if ui.valley() { return self.v_hud(ui, snap, hud, app); }
        let l = layout::hud(ui.canvas()); let th = ui.th; let quiet = self.overlay != Overlay::None;
        // Crosshair: a dot and four ticks that close in on something within reach.
        if !quiet {
            let c = l.crosshair.center(); let near = snap.player.target.is_some() || !snap.player.target_entity.is_none();
            let gap = ui.spring("xh", if near { 3.5 } else { 6.0 }, 0.16, 1.0); let dark = rgba(0x000000, 0.62);
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let (x, y) = (c[0] + dx * (gap + 1.5), c[1] + dy * (gap + 1.5)); let r = if dx != 0.0 { Rect::new(x - 1.5, y - 0.75, 3.0, 1.5) } else { Rect::new(x - 0.75, y - 1.5, 1.5, 3.0) };
                ui.fill(r.inset(-1.0), 1.75, dark); ui.fill(r, 0.75, th.ink1);
            }
            ui.fill(Rect::new(c[0] - 2.0, c[1] - 2.0, 4.0, 4.0), 2.0, dark); ui.fill(Rect::new(c[0] - 1.0, c[1] - 1.0, 2.0, 2.0), 1.0, th.ink1);
            if snap.player.dig > 0.0 { ui.meter(snap.player.dig, th.ink1, Rect::new(c[0] - 14.0, c[1] + 14.0, 28.0, 3.0)); }
            // Target chip.
            if !hud.target_name.is_empty() {
                let nw = ui.measure(&hud.target_name, TextStyle::CalloutEm); let tw = if hud.target_note.is_empty() { 0.0 } else { ui.measure(&hud.target_note, TextStyle::Callout) + 14.0 };
                let w = (nw + tw + 24.0).min(l.target.w); let r = Rect::new(l.target.x, l.target.y, w, l.target.h);
                ui.surface(r, 12.0, Material::Thin);
                ui.with_text_shadow(|ui| { let x = ui.text_max(r.x + 12.0, r.y + 3.0, &hud.target_name, TextStyle::CalloutEm, th.ink1, r.w - 24.0); if tw > 0.0 { ui.text_max(r.x + 12.0 + x, r.y + 3.0, " \u{00B7} ", TextStyle::Callout, th.ink3, 14.0); ui.text_max(r.x + 26.0 + x, r.y + 3.0, &hud.target_note, TextStyle::Callout, th.ink2, (r.w - 38.0 - x).max(0.0)); } });
            }
            // Prompt: key cap + verb.
            if !hud.hint.is_empty() {
                let (cap, rest) = split_hint(&hud.hint); let cw = if cap.is_empty() { 0.0 } else { ui.key_cap_w(cap) + 8.0 }; let tw = ui.measure(rest, TextStyle::Callout).min(280.0);
                let w = cw + tw + 24.0; let r = Rect::new((l.prompt.center()[0] - w * 0.5).round(), l.prompt.y, w, l.prompt.h);
                ui.surface(r, 14.0, Material::Thin); if !cap.is_empty() { ui.key_cap_at(Rect::new(r.x + 8.0, r.y + 4.0, cw - 8.0, 20.0), cap); }
                ui.with_text_shadow(|ui| ui.text_in(Rect::new(r.x + 12.0 + cw, r.y, tw + 2.0, r.h), rest, TextStyle::Callout, th.ink1, Align::Left));
            }
        }
        // World chip: time dial, day, season, weather, heading.
        {
            let r = l.world; ui.surface(r, 14.0, Material::Thin);
            let t = snap.sky.time.rem_euclid(1.0); let (cx, cy, rad) = (r.x + 18.0, r.y + 14.0, 7.0);
            ui.stroke(Rect::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, th.ink3, 1.25);
            let a = t * std::f32::consts::TAU; let (sx, sy) = (cx - a.cos() * rad, cy - a.sin() * rad); let day = t < 0.5;
            ui.fill(Rect::new(sx - 3.0, sy - 3.0, 6.0, 6.0), 3.0, if day { th.accent } else { th.ink1 });
            let s = tmp!("Day {}", snap.sky.day + 1);
            ui.with_text_shadow(|ui| { ui.text(r.x + 32.0, r.y + 5.0, &s, TextStyle::Callout, th.ink1); });
            let season = [(Icon::Leaf, 0x9CCB86), (Icon::Sun, 0xE9C46A), (Icon::Leaf, 0xD98A5F), (Icon::Snow, 0xBFD7EA)][(snap.sky.season % 4) as usize];
            let wx = match snap.sky.weather { WeatherKind::Clear => if day { Icon::Sun } else { Icon::Moon }, WeatherKind::Cloudy => Icon::Cloud, WeatherKind::Rain => Icon::Rain, WeatherKind::Storm => Icon::Storm, WeatherKind::Snow => Icon::Snow, WeatherKind::Fog | WeatherKind::Ash => Icon::Fog };
            ui.icon(Rect::new(r.right() - 82.0, r.y + 6.0, 16.0, 16.0), season.0, rgb(season.1)); ui.icon(Rect::new(r.right() - 60.0, r.y + 6.0, 16.0, 16.0), wx, th.ink2);
            let names = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]; let h = names[(((self.yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU) * 8.0 + 0.5) as usize) % 8];
            ui.with_text_shadow(|ui| ui.text_in(Rect::new(r.right() - 38.0, r.y, 28.0, r.h), h, TextStyle::CalloutEm, th.ink1, Align::Right));
            if hud.settings.rules.show_coordinates {
                let s = tmp!("{} {} {}  {}", hud.pos.x, hud.pos.y, hud.pos.z, hud.biome); let w = ui.measure(&s, TextStyle::NumSmall) + 20.0; let cr = Rect::new(r.x, r.bottom() + 6.0, w, 22.0);
                ui.surface(cr, 11.0, Material::Thin); ui.with_text_shadow(|ui| ui.text_in(cr.inset_xy(10.0, 0.0), &s, TextStyle::NumSmall, th.ink2, Align::Left));
            }
        }
        // Forming chips, one per job, at most 3; crafting in progress shows here too.
        {
            let mut y = l.forming.y;
            if let Some((what, p)) = hud.crafting { let name = self.reg.recipe(what).map(|r| self.reg.name(r.output.0)).unwrap_or("something"); let s = tmp!("Making {}", name.to_lowercase()); let r = Rect::new(l.forming.x, y, l.forming.w, 28.0); ui.surface(r, 14.0, Material::Thin); ui.with_text_shadow(|ui| ui.text_in(Rect::new(r.x + 12.0, r.y - 2.0, r.w - 24.0, r.h), &s, TextStyle::Callout, th.ink1, Align::Left)); ui.meter(p, th.accent, Rect::new(r.x + 12.0, r.bottom() - 6.0, r.w - 24.0, 2.0)); y += 34.0; }
            for f in self.forming.iter().take(3) {
                let tw = ui.measure(&f.label, TextStyle::Callout).min(220.0); let w = (tw + 52.0).max(l.forming.w); let r = Rect::new(l.forming.right() - w, y, w, 28.0); let a = (f.left / 0.4).min(1.0);
                ui.with_alpha(a, |ui| { ui.surface(r, 14.0, Material::Thin); ui.with_text_shadow(|ui| ui.text_in(Rect::new(r.x + 12.0, r.y, tw + 2.0, r.h), &f.label, TextStyle::Callout, th.ink1, Align::Left));
                    for i in 0..3 { let ph = if ui.a11y().reduce_motion { 0.6 } else { ((ui.time() * 1.4 - i as f32 * 0.22).rem_euclid(1.0) * std::f32::consts::PI).sin().max(0.0) * 0.7 + 0.3 }; ui.fill(Rect::new(r.right() - 30.0 + i as f32 * 7.0, r.y + 12.0, 4.0, 4.0), 2.0, fade(th.info, ph)); } });
                y += 34.0;
            }
        }
        // The law banner: what changed, and why.
        if let Some(b) = self.banners.front().filter(|b| b.age > 0.0) {
            let p = ui.presence("law-banner", b.age < b.hold); let drop = if ui.a11y().reduce_motion { 0.0 } else { ui.spring("law-drop", if b.age < b.hold { 0.0 } else { -12.0 }, 0.45, 0.85) };
            let lines = { let lw = l.banner.w - 76.0 - 84.0; (ui.measure_wrap(&b.line, TextStyle::Callout, lw) / ui.line_h(TextStyle::Callout)).round().clamp(1.0, 3.0) };
            let r = Rect::new(l.banner.x, l.banner.y + drop - (1.0 - p) * 24.0, l.banner.w, 38.0 + 18.0 * lines); let (icon, col) = th.cause(b.kind);
            ui.with_alpha(p, |ui| {
                ui.surface(r, 18.0, Material::Regular);
                ui.fill(Rect::new(r.x + 14.0, r.y + 12.0, 32.0, 32.0), 16.0, fade(col, 0.18)); ui.icon(Rect::new(r.x + 22.0, r.y + 20.0, 16.0, 16.0), icon, col);
                ui.text_max(r.x + 58.0, r.y + 8.0, &b.title, TextStyle::Headline, th.ink1, r.w - 58.0 - 92.0);
                ui.text_wrap(Rect::new(r.x + 58.0, r.y + 30.0, r.w - 76.0 - 84.0, 0.0), &b.line, TextStyle::Callout, th.ink2, 3);
                let k = key_label(Action::History); let kw = ui.key_cap_w(k); ui.key_cap_at(Rect::new(r.right() - 14.0 - kw - 50.0, r.y + 10.0, kw, 20.0), k); ui.text(r.right() - 58.0, r.y + 13.0, "History", TextStyle::Caption, th.ink2);
            });
        }
        // Whispers: small surprises and pickups, newest at the bottom.
        if !quiet || self.overlay.is_bench() {
            let n = self.whispers.len();
            for (i, w) in self.whispers.iter().enumerate() {
                let a = (w.age / 0.2).min(1.0) * ((4.3 - w.age) / 0.3).clamp(0.0, 1.0); let tw = ui.measure(&w.text, TextStyle::Callout).min(l.whisper.w - 46.0); let lead = if w.kind.is_some() { 30.0 } else { 14.0 };
                let r = Rect::new(l.whisper.x, l.whisper.y - (n - 1 - i) as f32 * 38.0, (tw + lead + 16.0).ceil(), 32.0);
                ui.with_alpha(a, |ui| { ui.surface(r, 16.0, Material::Thin); if let Some(k) = w.kind { let (icon, col) = th.cause(k); ui.icon(Rect::new(r.x + 10.0, r.y + 8.0, 16.0, 16.0), icon, col); }
                    ui.with_text_shadow(|ui| { ui.text_max(r.x + lead, r.y + 7.0, &w.text, TextStyle::Callout, th.ink1, tw + 1.0); }); });
            }
        }
        // Captions.
        if app.captions && !quiet {
            let mut y = l.captions.bottom() - if self.sel_age < 1.9 || hud.breath.is_some() { 32.0 } else { 0.0 };
            for c in self.captions.iter().rev() {
                let a = (c.age / 0.15).min(1.0); let lead = if c.dir.is_some() { 26.0 } else { 0.0 }; let tw = ui.measure(&c.text, TextStyle::Callout).min(l.captions.w - 28.0 - lead); let w = tw + 28.0 + lead; y -= 30.0;
                let r = Rect::new((l.captions.center()[0] - w * 0.5).round(), y, w, 26.0);
                ui.with_alpha(a, |ui| { ui.fill(r, 8.0, rgba(0x0B0C0E, 0.78));
                    if let Some(d) = c.dir { let d = d.rem_euclid(std::f32::consts::TAU); let icon = if !(0.6..=5.68).contains(&d) { Icon::ArrowUp } else if d < 2.54 { Icon::ChevronRight } else if d < 3.74 { Icon::ChevronDown } else { Icon::ChevronLeft }; ui.icon(Rect::new(r.x + 10.0, r.y + 5.0, 16.0, 16.0), icon, th.ink2); }
                    ui.text_max(r.x + 14.0 + lead, r.y + 4.0, &c.text, TextStyle::Callout, th.ink1, tw + 1.0); });
                y -= 4.0;
            }
        }
        // A law you chose to watch.
        if let Some(id) = self.pinned && !quiet && let Some(law) = hud.laws.iter().find(|x| x.id == id) {
            let r = l.pinned; ui.surface(r, 14.0, Material::Thin); let (icon, col) = th.cause(law.cause.kind);
            ui.icon(Rect::new(r.x + 12.0, r.y + 11.0, 16.0, 16.0), icon, col);
            ui.with_text_shadow(|ui| { ui.text_max(r.x + 34.0, r.y + 10.0, &law.name, TextStyle::CalloutEm, th.ink1, r.w - 46.0);
                if let Some((label, n)) = law.cause.counts.first() { let s = tmp!("{n}"); let w = ui.text(r.x + 12.0, r.y + 36.0, &s, TextStyle::Headline, th.ink1); ui.text_max(r.x + 18.0 + w, r.y + 39.0, label, TextStyle::Caption, th.ink2, r.w - 30.0 - w); }
                else { ui.text_wrap(Rect::new(r.x + 12.0, r.y + 34.0, r.w - 24.0, 0.0), &law.text, TextStyle::Caption, th.ink2, 2); } });
        }
        // Vitals: two quiet bars; they brighten once when they change.
        let survival = hud.mode == GameMode::Survival;
        if survival && !matches!(self.overlay, Overlay::Death | Overlay::Talk) {
            let bar = |ui: &mut Ui, r: Rect, v: f32, col: Color, flash: f32, right: bool| {
                ui.fill(r.inset(-1.0), 5.0, rgba(0x000000, 0.4)); let w = (r.w * v.clamp(0.0, 1.0)).max(if v > 0.0 { r.h } else { 0.0 });
                let c = mix(col, rgb(0xFFFFFF), flash * 0.7); ui.fill(if right { Rect::new(r.right() - w, r.y, w, r.h) } else { Rect::new(r.x, r.y, w, r.h) }, 4.0, c);
            };
            let hp = hud.hp as f32 / hud.hp_max.max(1) as f32;
            bar(ui, l.health, hp, if hp < 0.25 { th.bad } else { th.good }, self.hp_flash, false);
            if hud.settings.rules.hunger { bar(ui, l.hunger, hud.food as f32 / hud.food_max.max(1) as f32, th.warn, self.food_flash, true); }
            if let Some(b) = hud.breath { bar(ui, l.breath, b as f32 / 300.0, th.info, 0.0, false); }
        }
        // Hotbar. While the workbench is open it is drawn there, on the sheet layer, so it can be used.
        if !self.overlay.is_bench() && !matches!(self.overlay, Overlay::Death | Overlay::Talk) { self.hotbar(ui, hud, false); }
        // Spell chip.
        if !quiet && let Some(sp) = self.spell_now(hud) {
            let r = l.spell; ui.surface(r, 14.0, Material::Thin);
            ui.fill(Rect::new(r.x + 10.0, r.y + 10.0, 28.0, 28.0), 14.0, fade(rgb(if sp.color == 0 { 0x6FC7B5 } else { sp.color }), 0.22)); ui.icon(Rect::new(r.x + 16.0, r.y + 16.0, 16.0, 16.0), Icon::Rune, rgb(if sp.color == 0 { 0x6FC7B5 } else { sp.color }));
            ui.with_text_shadow(|ui| { ui.text_max(r.x + 46.0, r.y + 7.0, &sp.name, TextStyle::CalloutEm, th.ink1, r.w - 56.0); });
            ui.meter(hud.sway as f32 / hud.sway_max.max(1) as f32, rgb(0x6FC7B5), Rect::new(r.x + 46.0, r.y + 31.0, r.w - 58.0, 4.0));
        }
    }

    /// The nine hotbar slots. `live`: slots can be clicked (workbench open).
    pub(crate) fn hotbar(&mut self, ui: &mut Ui, hud: &HudView, live: bool) {
        if ui.valley() { return self.v_belt(ui, hud, live); }
        let l = layout::hud(ui.canvas()); let th = ui.th; let r = l.hotbar;
        ui.surface(r.inset(-6.0), 16.0, Material::Thin);
        for i in 0..HOTBAR {
            let sr = Rect::new(r.x + i as f32 * 52.0, r.y, 48.0, 48.0); let st = hud.slots.get(i);
            let view = self.slot_view(st, i as u8, hud.selected as usize == i, (i + 1) as u8);
            if live { self.slot_live(ui, hud, i as u8, sr, view); } else { self.slot_static(ui, sr, &view); }
        }
        // Name of the selected thing, fading after 1.5 s.
        if !live && self.overlay == Overlay::None && self.sel_age < 1.9 && let Some(s) = hud.slots.get(hud.selected as usize) && !s.is_empty() {
            let a = (self.sel_age / 0.12).min(1.0) * ((1.9 - self.sel_age) / 0.4).clamp(0.0, 1.0); let name = self.reg.name(s.thing);
            let w = ui.measure(name, TextStyle::Callout) + 24.0; let y = if hud.mode == GameMode::Survival { r.y - 62.0 } else { r.y - 40.0 }; let nr = Rect::new((r.center()[0] - w * 0.5).round(), y, w, 24.0);
            ui.with_alpha(a, |ui| { ui.surface(nr, 12.0, Material::Thin); ui.with_text_shadow(|ui| ui.text_in(nr, name, TextStyle::Callout, th.ink1, Align::Center)); });
        }
    }
    pub(crate) fn slot_view(&self, st: Option<&ItemStack>, index: u8, selected: bool, digit: u8) -> SlotView {
        let Some(s) = st else { return SlotView { selected, digit, ..Default::default() } };
        let mut v = SlotView { thing: s.thing, count: s.count, wear: None, selected, dim: false, digit, of: s.material };
        if s.wear > 0 && s.count > 0 { v.wear = Some((s.wear as f32 / 400.0).clamp(0.02, 1.0)); }
        if let Some((from, n)) = self.held && from == index { v.count = s.count.saturating_sub(n); v.dim = v.count == 0; if v.count == 0 { v.count = 1; } }
        v
    }
    /// A slot that only shows (HUD): no hover, no focus.
    pub(crate) fn slot_static(&self, ui: &mut Ui, r: Rect, v: &SlotView) {
        let th = ui.th; let hw = ui.hair(); ui.boxed(r, 10.0, th.well, th.hairline, hw);
        if v.selected { ui.stroke(r.inset(-1.0), 11.0, th.accent, 2.0); }
        if v.count > 0 && v.thing.key.is_some() {
            ui.thing(r.inset(7.0), v.thing, v.dim);
            if v.count > 1 { let s = tmp!("{}", v.count); ui.with_text_shadow(|ui| ui.text_in(Rect::new(r.x, r.bottom() - 17.0, r.w - 5.0, 14.0), &s, TextStyle::NumSmall, th.ink1, Align::Right)); }
            if let Some(w) = v.wear { let c = if w > 0.75 { th.bad } else if w > 0.5 { th.warn } else { th.good }; let br = Rect::new(r.x + 6.0, r.bottom() - 6.0, r.w - 12.0, 2.5); ui.fill(br, 1.25, rgba(0x000000, 0.5)); ui.fill(Rect::new(br.x, br.y, br.w * (1.0 - w).clamp(0.0, 1.0), br.h), 1.25, c); }
        }
    }
}

/// A passing line: whole sentences, as many as can be read in passing. The rest is in the book.
fn brief(s: &str) -> String {
    let t = ws_types::text::clean(s, 400); if t.chars().count() <= 190 { return t; }
    let cut = t.char_indices().take(190).filter(|(i, c)| matches!(c, '.' | '!' | '?') && t[i + 1..].starts_with([' ', '\'', '\u{2019}'])).map(|(i, _)| i + 1).last();
    match cut { Some(i) if i > 60 => t[..i].to_owned(), _ => { let end = t.char_indices().take(186).filter(|(_, c)| *c == ' ').map(|x| x.0).last().unwrap_or(0); format!("{}\u{2026}", &t[..end]) } }
}
pub(crate) fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
/// "E Talk to Maren" -> ("E", "Talk to Maren"). A hint without a leading key is shown whole.
pub(crate) fn split_hint(h: &str) -> (&str, &str) {
    match h.split_once(' ') { Some((k, rest)) if (k.len() <= 2 && k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())) || matches!(k, "Click" | "Space" | "Shift" | "Tab" | "Esc") => (k, rest), _ => ("", h) }
}
fn cause_from_icon(icon: Sym) -> Option<CauseKind> {
    let k = icon.as_str();
    [("deed", CauseKind::Deed), ("hand", CauseKind::Deed), ("word", CauseKind::Words), ("speech", CauseKind::Words), ("creation", CauseKind::Creation), ("spark", CauseKind::Creation), ("neglect", CauseKind::Neglect), ("belief", CauseKind::Belief), ("faith", CauseKind::Belief), ("magic", CauseKind::Magic), ("director", CauseKind::Director), ("fate", CauseKind::Director), ("omen", CauseKind::Director), ("setting", CauseKind::Setting), ("origin", CauseKind::Origin), ("law", CauseKind::Director)]
        .iter().find(|(n, _)| k.contains(n)).map(|x| x.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hud_layout_matches_the_tables_and_does_not_overlap() {
        let l = layout::hud(Rect::new(0.0, 0.0, 1280.0, 720.0));
        assert_eq!(l.crosshair, Rect::new(632.0, 352.0, 16.0, 16.0)); assert_eq!(l.target, Rect::new(664.0, 348.0, 240.0, 24.0)); assert_eq!(l.prompt.y, 400.0);
        assert_eq!(l.hotbar, Rect::new(408.0, 656.0, 464.0, 48.0)); assert_eq!(l.health, Rect::new(408.0, 640.0, 224.0, 8.0)); assert_eq!(l.hunger, Rect::new(648.0, 640.0, 224.0, 8.0)); assert_eq!(l.breath, Rect::new(528.0, 624.0, 224.0, 8.0));
        assert_eq!(l.world, Rect::new(24.0, 24.0, 168.0, 28.0)); assert_eq!(l.forming, Rect::new(1088.0, 24.0, 168.0, 28.0)); assert_eq!(l.banner, Rect::new(400.0, 24.0, 480.0, 56.0));
        assert_eq!(l.captions, Rect::new(360.0, 548.0, 560.0, 72.0)); assert_eq!(l.pinned, Rect::new(1040.0, 320.0, 216.0, 80.0)); assert_eq!(l.whisper.bottom(), 696.0);
        let b = layout::hud(Rect::new(0.0, 0.0, 1536.0, 864.0));
        assert_eq!(b.hotbar, Rect::new(536.0, 800.0, 464.0, 48.0)); assert_eq!(b.crosshair, Rect::new(760.0, 424.0, 16.0, 16.0)); assert_eq!(b.banner, Rect::new(528.0, 24.0, 480.0, 56.0)); assert_eq!(b.pinned, Rect::new(1296.0, 392.0, 216.0, 80.0)); assert_eq!(b.captions, Rect::new(488.0, 692.0, 560.0, 72.0));
        assert_eq!(layout::workbench(Rect::new(0.0, 0.0, 1280.0, 720.0)), Rect::new(260.0, 120.0, 760.0, 480.0)); assert_eq!(layout::workbench(Rect::new(0.0, 0.0, 1536.0, 864.0)), Rect::new(388.0, 192.0, 760.0, 480.0));
        assert_eq!(layout::talk(Rect::new(0.0, 0.0, 1280.0, 720.0)), Rect::new(320.0, 432.0, 640.0, 264.0)); assert_eq!(layout::book(Rect::new(0.0, 0.0, 1280.0, 720.0)), Rect::new(200.0, 100.0, 880.0, 520.0)); assert_eq!(layout::book(Rect::new(0.0, 0.0, 1536.0, 864.0)), Rect::new(328.0, 172.0, 880.0, 520.0));
        for c in [Rect::new(0.0, 0.0, 1280.0, 720.0), Rect::new(0.0, 0.0, 1536.0, 864.0), Rect::new(0.0, 0.0, 1024.0, 576.0)] {
            let l = layout::hud(c); let all = [l.crosshair, l.target, l.prompt, l.hotbar, l.health, l.hunger, l.breath, l.world, l.forming, l.banner, l.whisper, l.pinned, l.spell];
            for (i, a) in all.iter().enumerate() { assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= c.w && a.bottom() <= c.h, "{i} outside {c:?}: {a:?}"); for (j, b) in all.iter().enumerate() { if i < j { assert!(!a.overlaps(*b), "{i} and {j} overlap at {c:?}"); } } }
        }
    }
    #[test]
    fn hints_split_on_a_leading_key() { assert_eq!(split_hint("E Talk to Maren"), ("E", "Talk to Maren")); assert_eq!(split_hint("Talk to Maren"), ("", "Talk to Maren")); assert_eq!(split_hint("Click Dig"), ("Click", "Dig")); }
}

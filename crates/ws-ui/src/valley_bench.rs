//! The making pages in the valley style, each its own object: the pack is an opened canvas roll with stitched pockets,
//! crafting is the bench top with recipe cards pinned to it, fusing is a slab of slate with two hollows and a crack of light,
//! describing is an empty page and a quill, spells are carved stones set in a ring. In creative there is also a tray of
//! everything, the sky, and a page to write a law on. A gift not yet earned leaves its page there but quiet (docs/GIFTS.md).
use crate::draw::*;
use crate::game::{tmp, GameUi, Overlay};
use crate::game_bench::{knows_word, spell_line, KINDS};
use crate::icons::Icon;
use crate::scribe::Typeface;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

const NOTE_INK: u32 = 0x3A3350;

impl GameUi {
    /// Level 0..=3 of a gift for this player: creative and "given" worlds have them all.
    pub(crate) fn gift(&self, hud: &HudView, g: Gift) -> u8 { if hud.mode == GameMode::Creative || hud.settings.powers == Powers::Given { 3 } else if hud.settings.powers == Powers::None { 0 } else { hud.gifts.iter().find(|v| v.gift == g).map(|v| v.level).unwrap_or(0) } }
    fn gift_hint<'a>(&self, hud: &'a HudView, g: Gift, fallback: &'a str) -> &'a str { hud.gifts.iter().find(|v| v.gift == g).map(|v| v.hint.as_str()).filter(|s| !s.is_empty()).unwrap_or(fallback) }

    pub(crate) fn v_bench_body(&mut self, ui: &mut Ui, r: Rect, snap: &Snapshot, hud: &HudView) {
        let creative = hud.mode == GameMode::Creative; let law = creative || self.gift(hud, Gift::Lawspeaking) >= 3;
        let mut tabs: arrayvec::ArrayVec<(&str, Overlay), 8> = arrayvec::ArrayVec::new();
        tabs.push(("Pack", Overlay::Pack)); if creative { tabs.push(("Everything", Overlay::Catalogue)); } tabs.push(("Craft", Overlay::Craft));
        // The stranger pages turn up once they are any use: a gift earned, a spell known, or their own key pressed.
        if self.gift(hud, Gift::Joining) > 0 || self.overlay == Overlay::Fuse { tabs.push(("Fuse", Overlay::Fuse)); }
        if self.gift(hud, Gift::Imagining) > 0 || self.overlay == Overlay::Describe { tabs.push(("Describe", Overlay::Describe)); }
        if !hud.spells.is_empty() || hud.settings.magic_pct > 0 && self.gift(hud, Gift::Spellcraft) > 0 || self.overlay == Overlay::Spells { tabs.push(("Spells", Overlay::Spells)); }
        if creative { tabs.push(("Sky", Overlay::Sky)); }
        if law { tabs.push(("Law", Overlay::WriteLaw)); }
        let names: arrayvec::ArrayVec<&str, 8> = tabs.iter().map(|t| t.0).collect(); let mut t = tabs.iter().position(|x| x.1 == self.overlay).unwrap_or(0);
        let sw = (names.len() as f32 * 92.0).min(r.w); let strip = Rect::new(r.center()[0] - sw * 0.5, r.y - 36.0, sw, 40.0);
        ui.with_rot(-0.004, strip.center(), |ui| ui.stuff(strip, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(4.0).seed(71).draw());
        if ui.put(strip.inset_xy(8.0, 2.0)).segmented("", &mut t, &names).changed && self.overlay.is_bench() { self.overlay = tabs[t].1; self.held = None; ui.sound("page"); }
        let shown = if self.overlay.is_bench() { self.overlay } else { tabs[t].1 }; let b = Rect::new(r.x, r.y + 14.0, r.w, r.h - 14.0);
        match shown {
            Overlay::Craft => self.v_craft(ui, b, hud), Overlay::Fuse => self.v_fuse(ui, b, hud), Overlay::Describe => self.v_describe(ui, b, hud), Overlay::Spells => self.v_spells(ui, b, hud),
            Overlay::Catalogue => self.v_catalogue(ui, b, hud), Overlay::Sky => self.v_sky(ui, b, snap), Overlay::WriteLaw => self.v_law(ui, b, hud), _ => self.v_pack(ui, b, hud),
        }
        // Wonder sits beside the making pages in survival.
        if !creative && matches!(shown, Overlay::Fuse | Overlay::Describe | Overlay::Spells) { let jar = Rect::new(r.right() + 18.0, r.bottom() - 70.0, 36.0, 54.0); self.wonder_jar(ui, jar, hud.wonder, 1.0, false); ui.with_text_shadow(|ui| { ui.write(jar.x + 2.0, jar.y - 26.0, &tmp!("{}", hud.wonder), Typeface::Fell, 19.0, rgb(CREAM)); }); }
    }

    /// You, as a paper doll, and what you wear.
    fn v_doll(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        let cut = Rect::new(b.x + 4.0, b.y + 6.0, 172.0, b.h - 112.0);
        ui.with_rot(-0.03, cut.center(), |ui| { ui.stuff(cut, Stuff::Paper).edge(Edge::Deckle).radius(3.0).lift(5.0).curl(0.6).seed(14).draw(); let look = self.look.clone(); ui.viewport("me", cut.inset(8.0), &look); });
        let strip = Rect::new(b.x, b.bottom() - 96.0, 184.0, 62.0); ui.stuff(strip, Stuff::Canvas).edge(Edge::Stitched).radius(4.0).lift(4.0).thick(2.0).seed(16).draw();
        for i in 0..4u8 {
            let sr = Rect::new(strip.x + 8.0 + i as f32 * 43.0, strip.y + 10.0, 40.0, 42.0); let idx = ARMOR_AT as u8 + i; let st = hud.slots.get(idx as usize); let view = self.slot_view(st, idx, false, 0); let empty = st.is_none_or(|s| s.is_empty());
            let resp = ui.put(sr).slot(&tmp!("armor{i}"), &view);
            if empty { ui.write_in(sr, ["head", "chest", "legs", "feet"][i as usize], Typeface::TextItalic, 13.5, rgba(INK, 0.85), Align::Center); }
            if resp.hovered && !empty { self.inspect = idx; }
            if resp.clicked { if let Some((from, _)) = self.held.take() { ui.emit(UiAction::Command(Command::Equip { slot: from })); } else if !empty { ui.emit(UiAction::Command(Command::Equip { slot: idx })); } }
        }
        if hud.mode == GameMode::Survival { ui.with_text_shadow(|ui| { ui.hand(strip.x + 4.0, strip.bottom() + 6.0, &tmp!("health {}, food {}", hud.hp, hud.food), Typeface::Hand, 16.0, rgb(CREAM), 0.8, 2); }); }
    }
    /// The bag: thirty-six stitched pockets.
    fn v_pockets(&mut self, ui: &mut Ui, g: Rect, hud: &HudView) {
        for i in 0..BAG { let idx = (HOTBAR + i) as u8; let sr = Rect::new(g.x + (i % 9) as f32 * 52.0, g.y + (i / 9) as f32 * 52.0, 48.0, 48.0); let picked = self.overlay == Overlay::Fuse && self.fuse.contains(&idx); let view = self.slot_view(hud.slots.get(idx as usize), idx, picked, 0); self.slot_live(ui, hud, idx, sr, view);
            // What the pinned thing still wants is ringed in pencil, or ticked when there is enough of it.
            if let Some(st) = hud.slots.get(idx as usize).filter(|s| !s.is_empty()) && let Some((have, need)) = self.guide.wanted(st.thing) { if have >= need { ui.ink_tick([sr.x + 9.0, sr.y + 10.0], 11.0, 1.0, rgb(INK), i as u32); } else { ui.stroke_ellipse(&Pen::pencil(1.3).seed(i as u32).color(rgba(GRAPHITE, 0.9)), sr.inset(2.0)); } } }
    }

    fn v_pack(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        self.v_doll(ui, b, hud); let ink = rgb(INK);
        let roll = Rect::new(b.x + 196.0, b.y, b.w - 196.0, b.h); ui.stuff(roll, Stuff::Canvas).edge(Edge::Stitched).radius(6.0).lift(8.0).thick(4.0).seed(12).draw();
        // The rolled end and its ties.
        ui.stuff(Rect::new(roll.right() - 18.0, roll.y - 5.0, 30.0, roll.h + 10.0), Stuff::Canvas).radius(14.0).tint(rgb(0xD9CDB2)).lift(6.0).thick(3.0).seed(13).draw();
        for y in [roll.y + 70.0, roll.bottom() - 90.0] { ui.stuff(Rect::new(roll.right() - 26.0, y, 46.0, 9.0), Stuff::Leather).radius(3.0).lift(2.0).seed(y as u32).draw(); }
        self.v_pockets(ui, Rect::new(roll.x + 26.0, roll.bottom() - 222.0, 464.0, 204.0), hud);
        // A note pinned above the pockets: what the pointer is on.
        let note = Rect::new(roll.x + 26.0, roll.y + 20.0, 464.0, 196.0);
        if let Some((at, items)) = &hud.crate_open {
            ui.stuff(note, Stuff::Wood).radius(4.0).lift(3.0).thick(4.0).seed(19).draw(); ui.carve(note.x + 14.0, note.y + 6.0, "Crate", Typeface::Fell, 19.0, rgb(0x3A2A1C), rgba(0xFFF3D6, 0.5));
            for (i, st) in items.iter().enumerate().take(27) { let sr = Rect::new(note.x + 10.0 + (i % 9) as f32 * 50.0, note.y + 34.0 + (i / 9) as f32 * 52.0, 46.0, 46.0); let view = SlotView { thing: st.thing, count: st.count, ..Default::default() }; let resp = ui.put(sr).slot(&tmp!("crate{i}"), &view);
                if resp.clicked { match self.held.take() { Some((from, n)) => ui.emit(UiAction::Command(Command::CrateMove { crate_at: *at, from_crate: false, slot: from, count: n })), None => if !st.is_empty() { ui.emit(UiAction::Command(Command::CrateMove { crate_at: *at, from_crate: true, slot: i as u8, count: st.count })) } } } }
            return;
        }
        let idx = if self.inspect != 255 && hud.slots.get(self.inspect as usize).is_some_and(|s| !s.is_empty()) { self.inspect } else { hud.selected };
        ui.with_rot(0.008, note.center(), |ui| ui.stuff(note.inset_xy(0.0, 4.0), Stuff::Paper).edge(Edge::Deckle).lift(3.0).curl(0.5).seed(18).draw()); ui.vp_pin([note.center()[0], note.y + 12.0]);
        let Some(s) = hud.slots.get(idx as usize).filter(|s| !s.is_empty()) else { ui.hand(note.x + 22.0, note.y + 40.0, "Empty. Dig, pick or make something.", Typeface::Note, 22.0, rgba(NOTE_INK, 0.9), 1.0, 3); return; };
        let t = s.thing; let made = self.is_made(t); let reg = self.reg.clone();
        ui.thing(Rect::new(note.x + 18.0, note.y + 22.0, 56.0, 56.0), t, false);
        let w = ui.write_max(note.x + 88.0, note.y + 18.0, reg.name(t), Typeface::Fell, 22.0, ink, 220.0); if made { ui.icon(Rect::new(note.x + 94.0 + w, note.y + 24.0, 15.0, 15.0), Icon::Spark, rgb(RED_INK)); }
        let lore = self.lore(t); ui.write_wrap(Rect::new(note.x + 88.0, note.y + 46.0, 238.0, 0.0), if lore.is_empty() { t.kind.label() } else { lore }, Typeface::TextItalic, 15.0, 19.0, rgba(INK, 0.75), 2, 1.0);
        let props = reg.props(t).top(4); ui.area_gap(Rect::new(note.x + 18.0, note.y + 96.0, 300.0, 80.0), 0.0, |ui| ui.prop_bars(&props));
        let def = if t.kind == ThingKind::Item { reg.item(t.key) } else { None };
        ui.area_gap(Rect::new(note.right() - 136.0, note.y + 22.0, 120.0, 170.0), 4.0, |ui| {
            if def.is_some_and(|d| d.role == ItemRole::Food) && ui.width(120.0).button("Eat", ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::Eat { slot: idx })); }
            if def.is_some_and(|d| d.slot != ArmorSlot::None) && ui.width(120.0).button("Wear", ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::Equip { slot: idx })); }
            if ui.width(120.0).button("Drop", ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::DropSlot { slot: idx, all: true })); }
            if made && ui.width(120.0).button_icon("Keep", Icon::Star, ButtonKind::Quiet).clicked { ui.emit(UiAction::SaveCreation(t)); }
        });
    }

    // ---------- Craft: the bench top ----------
    fn v_craft(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        let ink = rgb(INK); let reg = self.reg.clone();
        ui.stuff(b, Stuff::Wood).radius(4.0).lift(9.0).thick(7.0).seed(3).draw();
        for y in [b.y + b.h * 0.34, b.y + b.h * 0.68] { ui.stroke_line(&Pen::new(InkKind::Carve, 1.0, rgba(0x3A2A1C, 0.55)).wobble(0.0).seed(y as u32), [b.x + 3.0, y], [b.right() - 3.0, y]); }
        let slip = Rect::new(b.x + 18.0, b.y + 10.0, 196.0, 34.0); ui.stuff(slip, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.0).seed(5).draw(); if ui.put(slip.inset_xy(6.0, 0.0)).search_field("craft-search", &mut self.craft_search, "Find a recipe").changed { self.cat_page = 0; }
        if ui.put(Rect::new(slip.right() + 12.0, slip.y + 3.0, 150.0, 28.0)).chip("Can make now", None, self.craft_can).clicked { self.craft_can = !self.craft_can; self.cat_page = 0; }
        for (i, g) in crate::craft_cards::GROUPS.iter().enumerate() {
            if ui.put(Rect::new(b.x + 20.0 + i as f32 * 69.0, b.y + 50.0, 65.0, 28.0)).chip(g, None, self.craft_group == i && self.craft_search.trim().is_empty()).clicked { self.craft_group = i; self.craft_search.clear(); self.cat_page = 0; ui.sound("page"); }
        }
        // The cards pinned to the bench: one for each thing.
        self.sort_cards(hud); self.keep_choice(hud);
        const PER: usize = 12; let pages = self.cards.len().div_ceil(PER).max(1); self.cat_page = self.cat_page.min(pages - 1);
        if self.cards.is_empty() { let line = if !self.craft_search.trim().is_empty() { "No recipe by that name." } else if self.craft_can { "Nothing here you can make yet." } else { "Pick things up: what they can become shows here." }; ui.carve(b.x + 24.0, b.y + 100.0, line, Typeface::TextItalic, 17.0, rgb(0x3A2A1C), rgba(0xFFF3D6, 0.4)); }
        let page: arrayvec::ArrayVec<crate::craft_cards::Card, PER> = self.cards.iter().skip(self.cat_page * PER).take(PER).copied().collect();
        for (k, card) in page.iter().enumerate() {
            let r = &reg.recipes[card.recipe]; let c = Rect::new(b.x + 22.0 + (k % 4) as f32 * 104.0, b.y + 88.0 + (k / 4) as f32 * 112.0, 94.0, 104.0); let id = ui.id(&tmp!("{}/{}", r.key.as_str(), card.of.key.as_str())); let resp = ui.interact_r(id, c, 3.0); let hv = ui.hover_t(id, resp.hovered); let on = self.chosen(card); let ready = card.ready();
            let seed = card.recipe as u32 * 7 + 1; let name = self.card_name(r, card.of);
            ui.stuff(c.offset(0.0, -2.0 * hv), Stuff::Paper).radius(2.0).lift(2.0 + 3.0 * hv + if on { 2.0 } else { 0.0 }).tint(if ready { rgb(0xFFFBF0) } else { rgb(0xE3D8BF) }).seed(seed).draw();
            ui.thing(Rect::new(c.x + 23.0, c.y + 10.0, 48.0, 48.0), r.output.0, false); self.chip(ui, Rect::new(c.x + 8.0, c.y + 8.0, 20.0, 20.0), card.of.key);
            ui.write_in(Rect::new(c.x + 3.0, c.y + 62.0, c.w - 6.0, 20.0), &name, Typeface::Fell, 15.0, if ready { ink } else { rgba(INK, 0.85) }, Align::Center);
            if ready { ui.write_in(Rect::new(c.x + 4.0, c.y + 80.0, c.w - 8.0, 18.0), "can make", Typeface::TextBold, 13.0, rgb(0x3F6B2E), Align::Center); }
            if on { ui.stroke_rect(&Pen::new(InkKind::Ink, 1.8, rgb(RED_INK)).seed(seed), c.inset(3.0).offset(0.0, -2.0 * hv)); }
            if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked { self.choose(card); ui.sound("page"); }
        }
        if pages > 1 { let y = b.bottom() - 34.0; ui.carve(b.x + 190.0, y + 4.0, &tmp!("{} of {}", self.cat_page + 1, pages), Typeface::TextItalic, 15.0, rgb(0x3A2A1C), rgba(0xFFF3D6, 0.4));
            ui.enabled_if(self.cat_page > 0, "", |ui| { if ui.put(Rect::new(b.x + 150.0, y, 28.0, 28.0)).icon_button(Icon::ChevronLeft, "Earlier cards").clicked { self.cat_page -= 1; } }); ui.enabled_if(self.cat_page + 1 < pages, "", |ui| { if ui.put(Rect::new(b.x + 250.0, y, 28.0, 28.0)).icon_button(Icon::ChevronRight, "More cards").clicked { self.cat_page += 1; } }); }
        // The card on the working side.
        let w = Rect::new(b.x + 448.0, b.y + 16.0, b.w - 466.0, b.h - 34.0); ui.with_rot(0.006, w.center(), |ui| ui.stuff(w, Stuff::Paper).edge(Edge::Deckle).lift(4.0).curl(0.5).seed(27).draw());
        let Some(r) = reg.recipe(self.craft_sel) else { ui.write_wrap(Rect::new(w.x + 18.0, w.y + 24.0, w.w - 36.0, 0.0), "Hold an ingredient and the things it can become are pinned here.", Typeface::TextItalic, 16.5, 21.0, rgba(INK, 0.72), 4, 1.0); return; };
        let at = reg.recipes.iter().position(|x| x.key == r.key).unwrap_or(0); let of = self.craft_of; let card = self.card(at, of, hud); let (known, n, station) = (card.known, card.n, card.station);
        if known { ui.thing(Rect::new(w.x + 16.0, w.y + 16.0, 48.0, 48.0), r.output.0, false); self.chip(ui, Rect::new(w.x + 10.0, w.y + 12.0, 20.0, 20.0), of.key); }
        let name = self.card_name(r, of); ui.write_max(w.x + 74.0, w.y + 14.0, if known { &name } else { "Something unknown" }, Typeface::Fell, 21.0, ink, w.w - 86.0);
        let sub = if r.station == StationKind::Hand { tmp!("makes {}, by hand", r.output.1) } else { tmp!("makes {}, next to a {}", r.output.1, r.station.label().to_lowercase()) }; ui.write_max(w.x + 74.0, w.y + 40.0, &sub, Typeface::TextItalic, 15.0, if station { rgba(INK, 0.72) } else { rgb(RED_INK) }, w.w - 86.0);
        let mut y = w.y + 78.0; ui.write(w.x + 18.0, y, "You need", Typeface::FellSc, 14.5, rgba(INK, 0.8)); y += 24.0;
        // The material first, then the rest; what is short is in red with how many you have.
        let rows = (of.key.is_some()).then_some((Ingredient::Exact(of), r.material_units)); let rounds = self.craft_n.max(1) as u32;
        for (i, (ing, need)) in rows.iter().chain(r.inputs.iter()).take(6).enumerate() {
            let have = if i == 0 && of.key.is_some() { self.stock(of, hud) } else { self.have(ing, hud) }; let want = *need as u32 * rounds; let ok = have >= want;
            let (name, pic) = match ing { Ingredient::Exact(t) if i == 0 && of.key.as_str() == "stone" => (tmp!("Stone, any kind"), *t), Ingredient::Exact(t) => (tmp!("{}", reg.name(*t)), *t), Ingredient::Tag(t) => (tmp!("{}", crate::craft_cards::any_of(t.as_str())), self.example(*t, hud)) };
            if pic.key.is_some() { ui.thing(Rect::new(w.x + 14.0, y - 2.0, 28.0, 28.0), pic, false); }
            ui.write_max(w.x + 50.0, y + 1.0, &name, Typeface::Text, 16.0, ink, w.w - 130.0); ui.write_in(Rect::new(w.right() - 84.0, y - 1.0, 68.0, 26.0), &tmp!("{} / {}", have.min(999), want), Typeface::TextBold, 16.0, if ok { rgb(0x3F6B2E) } else { rgb(RED_INK) }, Align::Right); y += 31.0;
        }
        if r.material_units > 0 && of.key.is_none() { ui.write(w.x + 18.0, y + 2.0, &tmp!("Made of {} of any one:", r.material_units), Typeface::Text, 15.0, rgba(INK, 0.8)); y += 24.0; let mut x = w.x + 16.0;
            for (i, s) in hud.slots.iter().enumerate().take(ARMOR_AT) { if s.is_empty() || !reg.makes(r, s.thing) || s.count < r.material_units as u16 { continue; } let sr = Rect::new(x, y, 40.0, 40.0); if sr.right() > w.right() - 8.0 { break; }
                if self.craft_material == 255 { self.craft_material = i as u8; } let v = SlotView { thing: s.thing, count: s.count, selected: self.craft_material == i as u8, ..Default::default() }; if ui.put(sr).slot(&tmp!("mat{i}"), &v).clicked { self.craft_material = i as u8; } ui.tooltip(reg.name(s.thing)); x += 44.0; }
            if x < w.x + 17.0 { ui.write_max(w.x + 18.0, y, "hide or metal; you have none yet", Typeface::TextItalic, 15.0, rgb(RED_INK), w.w - 36.0); } }
        let by = w.bottom() - 46.0; let max = (n as i32).clamp(1, 64); self.craft_n = self.craft_n.clamp(1, max);
        let ready = card.ready() && (r.material_units == 0 || self.craft_material != 255); let why = self.craft_block(r, &card);
        if !why.is_empty() { ui.write_max(w.x + 18.0, by - 30.0, &why, Typeface::TextItalic, 16.0, rgb(RED_INK), w.w - 36.0); }
        ui.push_id("qty", |ui| { ui.put(Rect::new(w.x + 12.0, by, 108.0, 36.0)).stepper("", &mut self.craft_n, 1..=max); });
        if let Some((what, p)) = hud.crafting && what == r.key { ui.stroke_line(&Pen::ink(2.2).progress(p.clamp(0.02, 1.0)), [w.x + 18.0, by - 8.0], [w.right() - 18.0, by - 8.0]); }
        ui.enabled_if(ready, &why, |ui| { if ui.put(Rect::new(w.x + 128.0, by, w.w - 144.0, 36.0)).button("Make", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::Craft { recipe: r.key, count: self.craft_n as u8, material: if r.material_units > 0 { self.craft_material } else { 255 } })); ui.sound("craft"); } });
    }

    /// What the world asks, and what it says: the things it would take, the price, a refusal, a substitution. Returns the height used.
    fn v_price(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, light: bool, room: f32) -> f32 {
        let (c, note) = if light { (rgb(CREAM), rgba(0xE9E2F4, 0.95)) } else { (rgb(INK), rgba(NOTE_INK, 0.95)) }; let mut h = 0.0;
        let Some(o) = self.offer.take() else { ui.write_wrap(Rect::new(x, y, w, 0.0), "It takes real things, and wonder. Nothing comes from nothing.", Typeface::TextItalic, 15.0, 19.0, fade(c, 0.75), 2, 1.0); return 38.0; };
        if !o.things.is_empty() && room > 110.0 {
            // The offering, laid out.
            let mut tx = x;
            for (i, (t, n)) in o.things.iter().take(6).enumerate() { if tx + 44.0 > x + w { break; } let tr = Rect::new(tx, y + h, 36.0, 36.0); ui.blot(Rect::new(tr.x + 3.0, tr.bottom() - 7.0, 32.0, 9.0), rgba(0x1A120A, if light { 0.5 } else { 0.22 }), 0.8, i as u32); ui.thing(tr, *t, false);
                if *n > 1 { ui.write(tr.right() - 4.0, tr.bottom() - 17.0, &tmp!("{n}"), Typeface::Note, 19.0, note); } tx += 58.0; }
            h += 44.0;
        }
        let enough = o.offered >= o.worth; let line = if o.wonder > 0 { tmp!("Worth {}. Offered {}, and {} wonder.", o.worth, o.offered, o.wonder) } else { tmp!("Worth {}. Offered {}.", o.worth, o.offered) };
        ui.write_max(x, y + h, &line, Typeface::Text, 16.0, if enough { c } else if light { rgb(0xFFB4A4) } else { rgb(RED_INK) }, w); h += 23.0;
        for line in o.lines.iter().take(3) { if h + 21.0 > room { break; } let left = ((room - h) / 21.0).floor().clamp(1.0, 2.0) as u32; h += ui.write_wrap(Rect::new(x, y + h, w, 0.0), line, Typeface::Note, 19.0, 21.0, note, left, 1.0); }
        self.offer = Some(o); h
    }
    /// A thing that was just made: its drawing, its name, what it carries.
    fn v_made(&mut self, ui: &mut Ui, c: Rect, t: Thing) {
        let ink = rgb(INK); let reg = self.reg.clone();
        ui.with_rot(-0.01, c.center(), |ui| ui.stuff(c, Stuff::Paper).edge(Edge::Deckle).lift(5.0).curl(0.6).seed(33).draw());
        let p = ui.presence(&tmp!("made{}", t.key.as_str()), true); ui.sketch(Rect::new(c.x + 14.0, c.y + 14.0, 84.0, 80.0), &Sketch::of_thing(t, &reg), &Pen::ink(1.3).seed(9).progress(p));
        ui.thing(Rect::new(c.right() - 62.0, c.y + 14.0, 48.0, 48.0), t, false);
        ui.write_max(c.x + 108.0, c.y + 16.0, reg.name(t), Typeface::Fell, 22.0, ink, c.w - 180.0); ui.write(c.x + 108.0, c.y + 44.0, &tmp!("a new {}, made by you", t.kind.label().to_lowercase()), Typeface::TextItalic, 15.0, rgba(INK, 0.72));
        let props = reg.props(t).top(3); ui.area_gap(Rect::new(c.x + 108.0, c.y + 70.0, c.w - 124.0, 60.0), 0.0, |ui| ui.prop_bars(&props));
        let lore = self.lore(t); if !lore.is_empty() && c.h > 190.0 { ui.write_wrap(Rect::new(c.x + 16.0, c.y + 132.0, c.w - 32.0, 0.0), lore, Typeface::TextItalic, 15.0, 19.0, rgba(INK, 0.75), 2, 1.0); }
        let by = c.bottom() - 42.0;
        if ui.put(Rect::new(c.x + 14.0, by, 96.0, 34.0)).button_icon("Keep", Icon::Star, ButtonKind::Normal).clicked { ui.emit(UiAction::SaveCreation(t)); ui.toast("Kept in your creations", ToastKind::Good); }
        if ui.put(Rect::new(c.x + 118.0, by, 84.0, 34.0)).button("Again", ButtonKind::Quiet).clicked { self.made = None; self.fuse = [255; 3]; }
    }
    /// A gift not yet earned: the page is there, but quiet. One pencilled hint, in the chronicler's hand.
    fn v_quiet(&mut self, ui: &mut Ui, at: [f32; 2], w: f32, hint: &str, light: bool) {
        let c = if light { rgba(0xE6E2DA, 0.7) } else { rgba(GRAPHITE, 0.85) };
        ui.with_rot(-0.02, [at[0] + w * 0.5, at[1] + 20.0], |ui| { ui.write_wrap(Rect::new(at[0], at[1], w, 0.0), hint, Typeface::Note, 24.0, 27.0, c, 4, 1.0); });
    }

    // ---------- Fuse: slate with two hollows ----------
    fn v_fuse(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        self.v_doll(ui, b, hud); let reg = self.reg.clone(); let cream = rgb(CREAM); let level = self.gift(hud, Gift::Joining);
        for k in 0..3 { if self.fuse[k] != 255 && hud.slots.get(self.fuse[k] as usize).is_none_or(|s| s.is_empty()) { self.fuse[k] = 255; } }
        let s = Rect::new(b.x + 196.0, b.y, b.w - 196.0, 214.0); ui.stuff(s, Stuff::Stone).edge(Edge::Chipped).radius(5.0).lift(9.0).thick(7.0).seed(9).draw();
        let cans = Rect::new(b.x + 196.0, b.y + 228.0, b.w - 196.0, b.h - 228.0); ui.stuff(cans, Stuff::Canvas).edge(Edge::Stitched).radius(5.0).lift(6.0).thick(3.0).seed(12).draw(); self.v_pockets(ui, Rect::new(cans.x + 50.0, cans.y + 14.0, 464.0, 204.0), hud);
        let centres = [[s.x + 96.0, s.y + 96.0], [s.x + 236.0, s.y + 96.0], [s.x + 166.0, s.y + 172.0]]; let radii = [42.0, 42.0, 24.0];
        let things: [Option<Thing>; 3] = [0, 1, 2].map(|k| if self.fuse[k] == 255 { None } else { hud.slots.get(self.fuse[k] as usize).map(|x| x.thing) });
        // The crack between them: the wider apart their natures, the brighter.
        if let (Some(a), Some(c)) = (things[0], things[1]) && self.made.is_none() {
            let unstable = (reg.props(a).distance(&reg.props(c)) as f32 / 900.0).clamp(0.15, 1.0); let m = [s.x + 166.0, s.y + 92.0]; let flick = if ui.a11y().reduce_motion { 1.0 } else { 0.85 + 0.15 * (ui.time() * 9.0).sin() };
            ui.light(Rect::new(m[0] - 20.0 - 30.0 * unstable, m[1] - 70.0, 40.0 + 60.0 * unstable, 140.0), rgba(0xFFD9A0, (0.25 + 0.5 * unstable) * flick), 0.98, 3);
            ui.stroke_poly(&Pen::new(InkKind::Gold, 1.2 + 1.6 * unstable, rgb(0xFFE9B8)).seed(4).wobble(0.0), &[[m[0] - 3.0, m[1] - 56.0], [m[0] + 5.0, m[1] - 30.0], [m[0] - 6.0, m[1] - 8.0], [m[0] + 4.0, m[1] + 16.0], [m[0] - 2.0, m[1] + 44.0]], false);
        }
        for k in 0..3usize {
            let (c, rad) = (centres[k], radii[k]); let hr = Rect::new(c[0] - rad, c[1] - rad, rad * 2.0, rad * 2.0);
            ui.blot(hr, rgba(0x1C2024, 0.9), 0.2, k as u32 + 3); ui.stroke_circle(&Pen::new(InkKind::Carve, 1.6, rgb(0x2A2E33)).seed(k as u32).wobble(0.4), c, rad + 1.0);
            let id = ui.id(&tmp!("hollow{k}")); let resp = ui.interact_r(id, hr, rad);
            if let Some(t) = things[k] { ui.thing(hr.inset(rad * 0.3), t, false); } else if k == 2 { ui.write_in(Rect::new(hr.x - 20.0, hr.bottom() + 1.0, hr.w + 40.0, 14.0), "binder", Typeface::TextItalic, 12.5, rgba(CREAM, 0.5), Align::Center); }
            if resp.clicked && level > 0 { match self.held.take() { Some((from, _)) => { if !self.fuse.contains(&from) { self.fuse[k] = from; self.made = None; } } None => self.fuse[k] = 255 } }
            if resp.hovered { ui.cursor = Cursor::Pointer; }
        }
        let rx = s.x + 300.0; let rw = s.right() - rx - 18.0;
        if level == 0 { let hint = self.gift_hint(hud, Gift::Joining, "The standing stones have an altar. It is asleep. So is this."); self.v_quiet(ui, [rx, s.y + 40.0], rw, hint, true); return; }
        if let Some(m) = self.making_shown(hud) { let c = Rect::new(rx - 8.0, s.y + 8.0, rw + 18.0, s.h - 18.0); ui.with_rot(-0.01, c.center(), |ui| ui.stuff(c, Stuff::Paper).edge(Edge::Deckle).lift(5.0).curl(0.6).seed(33).draw()); self.v_making(ui, c.inset_xy(14.0, 14.0), &m, true); return; }
        if let Some(t) = self.made { self.v_made(ui, Rect::new(rx - 6.0, s.y + 10.0, rw + 14.0, s.h - 22.0), t); return; }
        let (Some(a), Some(c)) = (things[0], things[1]) else { ui.write_wrap(Rect::new(rx, s.y + 26.0, rw, 0.0), "Lay two things in the hollows. Shift-click them in your pack. The same pair always joins the same way here.", Typeface::TextItalic, 16.0, 21.0, rgba(CREAM, 0.8), 5, 1.0); return; };
        ui.carve(rx, s.y + 16.0, &tmp!("{} and {}", reg.name(a), reg.name(c).to_lowercase()), Typeface::Fell, 20.0, rgb(0x23272B), rgba(0xE4EAEE, 0.55));
        let (pa, pb) = (reg.props(a), reg.props(c)); let mut v: arrayvec::ArrayVec<(Prop, u8, u8), 64> = Prop::ALL.iter().map(|p| (*p, pa.get(*p).min(pb.get(*p)), pa.get(*p).max(pb.get(*p)))).filter(|x| x.2 > 0).collect();
        v.sort_by(|x, y| (y.2 as u16 + y.1 as u16).cmp(&(x.2 as u16 + x.1 as u16)).then(x.0.cmp(&y.0)));
        let mut mix_line = crate::game::Tmp::new(); for (i, (p, lo, hi)) in v.iter().take(3).enumerate() { if i > 0 { let _ = mix_line.try_push_str(", "); } let _ = if lo == hi { write!(mix_line, "{} {}", p.name().to_lowercase(), hi) } else { write!(mix_line, "{} {} to {}", p.name().to_lowercase(), lo, hi) }; }
        let mh = ui.write_wrap(Rect::new(rx, s.y + 44.0, rw, 0.0), &mix_line, Typeface::TextItalic, 15.0, 19.0, rgba(CREAM, 0.82), 2, 1.0); let _ = cream;
        let py = s.y + 50.0 + mh; if hud.mode != GameMode::Creative { self.v_price(ui, rx, py, rw, true, s.bottom() - 10.0 - py); }
        if self.waiting > 0.0 { ui.write(s.x + 206.0, s.bottom() - 46.0, "Joining\u{2026}", Typeface::Note, 22.0, rgba(0xE9E2F4, 0.95)); return; }
        let full = hud.creations.len() >= limits::RUNTIME_BLOCKS; let same = a == c; let living = [a, c].iter().any(|t| t.kind == ThingKind::Creature) && level < 3; let items = [a, c].iter().any(|t| t.kind == ThingKind::Item) && level < 2;
        let reason = if full { "This world holds as many creations as it can" } else if same { "Two different things" } else if living { "Living essence is beyond you yet" } else { "Only blocks will join for you yet" };
        ui.enabled_if(!full && !same && !living && !items, reason, |ui| { if ui.put(Rect::new(s.x + 206.0, s.bottom() - 54.0, 84.0, 36.0)).button("Join", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::Fuse { a: self.fuse[0], b: self.fuse[1], binder: self.fuse[2] })); self.waiting = 3.0; ui.sound("forming_start"); } });
    }

    // ---------- Describe: an empty page and a quill ----------
    fn v_describe(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        let ink = rgb(INK); let reg = self.reg.clone(); let level = self.gift(hud, Gift::Imagining);
        let p = Rect::new(b.x + 50.0, b.y, b.w - 150.0, b.h);
        // Earlier versions of the thing being made lie underneath, older and a little askew.
        if self.making_shown(hud).is_some() { for k in (1..=self.tweaks.min(3) as u32).rev() { let o = k as f32; ui.with_rot(-0.007 + 0.016 * o * if k % 2 == 0 { -1.0 } else { 1.0 }, p.center(), |ui| ui.stuff(p.offset(5.0 * o, 4.0 * o), Stuff::Paper).edge(Edge::Deckle).lift(3.0).tint(rgb(0xE4D9C0)).seed(41 + k).draw()); } }
        ui.with_rot(-0.007, p.center(), |ui| ui.stuff(p, Stuff::Paper).edge(Edge::Deckle).lift(9.0).thick(3.0).curl(0.6).seed(41).draw());
        // The quill and its pot, to the right of the page.
        let q = [p.right() + 30.0, b.y + 70.0]; ui.blot(Rect::new(q[0] - 4.0, q[1] + 232.0, 60.0, 22.0), rgba(0x1A120A, 0.35), 0.9, 2); ui.stuff(Rect::new(q[0] + 4.0, q[1] + 200.0, 40.0, 42.0), Stuff::Stone).radius(9.0).tint(rgb(0x6A6F78)).lift(4.0).thick(3.0).seed(3).draw(); ui.blot(Rect::new(q[0] + 12.0, q[1] + 204.0, 24.0, 10.0), rgb(0x14161C), 0.2, 4);
        let quill = Pen::new(InkKind::Ink, 1.3, rgb(CREAM)).seed(6); ui.stroke_path(&quill, &[[q[0] + 22.0, q[1] + 206.0], [q[0] + 30.0, q[1] + 120.0], [q[0] + 52.0, q[1] + 10.0]]);
        ui.stroke_loop(&quill, &[[q[0] + 31.0, q[1] + 130.0], [q[0] + 14.0, q[1] + 80.0], [q[0] + 30.0, q[1] + 20.0], [q[0] + 54.0, q[1] + 2.0], [q[0] + 62.0, q[1] + 40.0], [q[0] + 48.0, q[1] + 100.0]]);
        for i in 0..6 { let t = i as f32 / 6.0; let a = [q[0] + 32.0 + 18.0 * t, q[1] + 110.0 - 86.0 * t]; ui.stroke_line(&Pen::new(InkKind::Ink, 0.8, rgba(CREAM, 0.7)).seed(i), a, [a[0] - 14.0 + 4.0 * t, a[1] - 14.0]); ui.stroke_line(&Pen::new(InkKind::Ink, 0.8, rgba(CREAM, 0.7)).seed(i + 9), a, [a[0] + 12.0 - 2.0 * t, a[1] - 4.0]); }
        let a = p.inset_xy(34.0, 26.0);
        if level == 0 { let hint = self.gift_hint(hud, Gift::Imagining, "Not yet. See more of the world first. Then sleep under the oldest tree."); self.v_quiet(ui, [a.x + 20.0, a.y + 120.0], a.w - 60.0, hint, false); ui.sketch(Rect::new(a.right() - 130.0, a.y + 230.0, 110.0, 100.0), &Sketch::Tree(TreeShape::Round), &Pen::pencil(1.1).progress(0.6).color(rgba(GRAPHITE, 0.5))); return; }
        if let Some(m) = self.making_shown(hud) { self.v_making(ui, a, &m, false); return; }
        if let Some(t) = self.made { self.v_made(ui, a.inset_xy(20.0, 30.0), t); return; }
        ui.write(a.x, a.y - 6.0, "Describe it", Typeface::Fell, 28.0, ink);
        let scope = match level { 1 => "A plant or a simple block, for now.", 2 => "Plants, blocks, items and tools.", _ => "Anything small enough to carry or tame." }; ui.hand(a.x + 150.0, a.y + 2.0, scope, Typeface::Note, 20.0, rgba(NOTE_INK, 0.9), 1.0, 5);
        ui.put(Rect::new(a.x - 6.0, a.y + 34.0, a.w - 130.0, 34.0)).segmented("", &mut self.describe_kind, &KINDS);
        // The words, written by hand; the ones the world knows turn from grey to ink.
        let field = Rect::new(a.x, a.y + 78.0, a.w - 140.0, 100.0); let old = ui.th; ui.th.ink1 = rgba(GRAPHITE, 0.6); ui.hand_text = true;
        // One sentence, not a letter: Return asks for it, as in every other field.
        let asked = ui.put(field).text_area("describe", &mut self.describe, "a glass wolf that glows at night and fears fire", 280, 4).submitted;
        let exact = self.describe_for == self.describe && !self.describe_words.is_empty(); let words = &self.describe_words; let mut known_n = 0usize; let mut all_n = 0usize;
        if !self.describe.trim().is_empty() { ui.text_marked(Rect::new(field.x + 12.0, field.y + 8.0, field.w - 24.0, 0.0), &self.describe, crate::text::TextStyle::Body, |w, i| { all_n += 1; let k = if exact { words.get(i).map(|x| x.1).unwrap_or_else(|| words.iter().any(|x| x.1 && x.0.eq_ignore_ascii_case(w))) } else { knows_word(&reg, w) }; if k { known_n += 1; (ink, None) } else { (CLEAR, None) } }); }
        ui.th = old; ui.hand_text = false;
        // The thing sketches itself as the description is understood.
        let grasp = if all_n == 0 { 0.0 } else { (known_n as f32 / all_n as f32 * 1.6).min(1.0) * (self.describe.len() as f32 / 30.0).min(1.0) }; let g = ui.spring("grasp", grasp, 0.5, 1.0);
        let subject = Sketch::of_words(&self.describe, &reg); if g > 0.02 { ui.sketch(Rect::new(a.right() - 126.0, a.y + 46.0, 120.0, 116.0), &subject, &Pen::ink(1.3).seed(12).progress(g)); } else { ui.sketch(Rect::new(a.right() - 126.0, a.y + 46.0, 120.0, 116.0), &Sketch::Unknown, &Pen::pencil(1.2).color(rgba(GRAPHITE, 0.4))); }
        let mut y = field.bottom() + 16.0;
        if self.describe.trim().is_empty() {
            ui.write(a.x, y, "Or begin from something you carry", Typeface::FellSc, 13.5, rgba(INK, 0.72)); y += 26.0;
            let names: arrayvec::ArrayVec<&str, 2> = hud.slots.iter().filter(|s| !s.is_empty()).map(|s| self.reg.name(s.thing)).take(2).collect();
            let ex = [format!("a {} that floats", names.first().copied().unwrap_or("stone").to_lowercase()), format!("a shy bird made of {}", names.get(1).copied().unwrap_or("glass").to_lowercase()), "a lantern that hums when wolves are near".to_owned()]; let mut pick = None;
            ui.area(Rect::new(a.x, y, a.w, 110.0), |ui| for e in &ex { if ui.chip(e, None, false).clicked { pick = Some(e.clone()); } }); if let Some(p) = pick { self.describe = p; }
        } else if hud.mode == GameMode::Creative { ui.hand(a.x, y, "Creative asks nothing for it.", Typeface::Note, 20.0, rgba(NOTE_INK, 0.85), 1.0, 9); } else { ui.write(a.x, y, "What it takes", Typeface::FellSc, 13.5, rgba(INK, 0.72)); y += 22.0; let room = a.bottom() - 46.0 - y; self.v_price(ui, a.x, y, a.w - 150.0, false, room); }
        let by = a.bottom() - 40.0; let full = hud.creations.len() >= limits::RUNTIME_BLOCKS;
        if self.waiting > 0.0 { ui.hand(a.right() - 130.0, by + 4.0, "Forming\u{2026}", Typeface::Note, 24.0, rgba(NOTE_INK, 0.95), 1.0, 7); return; }
        let empty = self.describe.trim().chars().count() < 3;
        ui.enabled_if(!empty && !full, if full { "This world holds as many creations as it can" } else { "Write a few words first" }, |ui| {
            if ui.put(Rect::new(a.right() - 128.0, by, 124.0, 36.0)).button("Make it", ButtonKind::Primary).clicked || asked { let words = if self.describe_kind == 0 { self.describe.trim().to_owned() } else { format!("{} {}", KINDS[self.describe_kind].to_lowercase(), self.describe.trim()) }; ui.emit(UiAction::Command(Command::Describe { words })); self.waiting = 4.0; ui.sound("forming_start"); }
        });
    }

    // ---------- Spells: carved stones in a ring ----------
    fn v_spells(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        let level = self.gift(hud, Gift::Spellcraft); let c = [b.center()[0], b.center()[1] + 8.0]; let cream = rgb(CREAM); let n = hud.spells.len().min(11); let can_compose = level >= 2;
        let count = n + can_compose as usize; let (rx, ry) = (296.0, 176.0);
        let place = |i: usize, of: usize| -> ([f32; 2], f32) { let a = -std::f32::consts::FRAC_PI_2 + (i as f32 + 0.5) / of.max(1) as f32 * std::f32::consts::TAU; ([c[0] + a.cos() * rx, c[1] + a.sin() * ry], a) };
        // Trodden ground: the ring sits in its own shade.
        for s in 0..2u32 { ui.blot(Rect::new(c[0] - rx - 110.0, c[1] - ry - 70.0, (rx + 110.0) * 2.0, (ry + 70.0) * 2.0), rgba(0x0F0B08, 0.6), 0.9, 40 + s); }
        ui.stroke_ellipse(&Pen::new(InkKind::Pencil, 1.2, rgba(CREAM, 0.16)).seed(3).wobble(0.8), Rect::new(c[0] - rx, c[1] - ry, rx * 2.0, ry * 2.0));
        if level == 0 || (n == 0 && !can_compose) {
            for i in 0..9 { let (p, _) = place(i, 9); let d = Rect::new(p[0] - 40.0, p[1] - 22.0, 80.0, 44.0); ui.blot(d, rgba(0x050403, 0.7), 0.3, i as u32 + 2); ui.stroke_ellipse(&Pen::new(InkKind::Pencil, 1.1, rgba(CREAM, 0.3)).seed(i as u32 + 2), d); }
            let hint = if level == 0 { self.gift_hint(hud, Gift::Spellcraft, "Nine places for stones. No stones. Somebody in the valley knows how.") } else { "No spells yet. A magician might teach one." }; self.v_quiet(ui, [c[0] - 170.0, c[1] - 44.0], 340.0, hint, true); return;
        }
        self.spell_sel = self.spell_sel.min(n.saturating_sub(1));
        for i in 0..count {
            let (p, a) = place(i, count); let st = Rect::new(p[0] - 46.0, p[1] - 28.0, 92.0, 56.0); let compose = i == n; let on = if compose { self.spell_tab == 1 } else { self.spell_tab == 0 && self.spell_sel == i };
            let id = ui.id(&tmp!("stone{i}")); let resp = ui.interact_r(id, st, 10.0); let hv = ui.hover_t(id, resp.hovered);
            if on { ui.light(Rect::new(p[0] - 70.0, p[1] - 50.0, 140.0, 100.0), rgba(0xBFE6DC, 0.35), 0.98, i as u32); }
            ui.with_rot(a.cos() * 0.08, p, |ui| {
                ui.stuff(st.offset(0.0, -2.0 * hv), Stuff::Stone).edge(Edge::Chipped).radius(14.0).lift(5.0 + 3.0 * hv).thick(5.0).seed(i as u32 * 5 + 3).tint(if on { rgb(0xFFFFFF) } else { rgb(0xD8DCE0) }).draw();
                if compose { ui.icon(st.centered(20.0, 20.0).offset(0.0, -2.0 * hv), Icon::Plus, rgba(0xE4EAEE, 0.8)); }
                else { let s = &hud.spells[i]; let name = &s.name; ui.face_lines(name, Typeface::Fell, 14.5, 80.0); let lines = ui.lines.len().min(2); for k in 0..lines { let (x0, x1) = ui.lines[k]; let seg = &name[x0 as usize..x1 as usize]; let seg = &seg[..seg.char_indices().nth(13).map(|c| c.0).unwrap_or(seg.len())]; let w = ui.face_measure(seg, Typeface::Fell, 14.5); ui.carve(p[0] - w * 0.5, st.y + 10.0 + k as f32 * 17.0 + if lines == 1 { 8.0 } else { 0.0 } - 2.0 * hv, seg, Typeface::Fell, 14.5, rgb(0x23272B), rgba(0xE4EAEE, 0.5)); } }
            });
            if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked { if compose { self.spell_tab = 1; } else { self.spell_tab = 0; self.spell_sel = i; } ui.sound("page"); }
        }
        if self.spell_tab == 1 && can_compose {
            // Carving a new one: a note in the middle of the ring.
            let note = Rect::new(c[0] - 170.0, c[1] - 122.0, 340.0, 250.0); ui.with_rot(0.008, note.center(), |ui| ui.stuff(note, Stuff::Paper).edge(Edge::Deckle).lift(6.0).curl(0.5).seed(61).draw());
            let forms: arrayvec::ArrayVec<&str, 16> = SpellForm::ALL.iter().map(|f| f.label()).collect(); let verbs: arrayvec::ArrayVec<&str, 16> = SpellVerb::ALL.iter().map(|f| f.label()).collect(); let props: arrayvec::ArrayVec<&str, 64> = Prop::ALL.iter().map(|p| p.name()).collect();
            let (form, verb, prop) = (SpellForm::ALL[self.comp[0].min(SpellForm::ALL.len() - 1)], SpellVerb::ALL[self.comp[1].min(SpellVerb::ALL.len() - 1)], Prop::ALL[self.comp[2].min(Prop::ALL.len() - 1)]);
            let sway = (8.0 + self.comp_power * 0.3 + match form { SpellForm::Touch | SpellForm::Self_ => 0.0, SpellForm::Bolt => 4.0, SpellForm::Burst | SpellForm::Wall => 10.0, SpellForm::Aura | SpellForm::Rain => 16.0, SpellForm::Kind => 28.0 }).round() as u8;
            ui.area_gap(note.inset_xy(18.0, 10.0), 0.0, |ui| { ui.dropdown("Form", &mut self.comp[0], &forms); ui.dropdown("Verb", &mut self.comp[1], &verbs); ui.dropdown("Bends", &mut self.comp[2], &props); ui.slider("Strength", &mut self.comp_power, 5.0..=100.0, 5.0, Fmt::Int); ui.setting_row("Name", |ui, r| { ui.put(r).text_field("spell-name", &mut self.comp_name, "name it", 24, false); }); });
            ui.write_max(note.x + 18.0, note.bottom() - 62.0, &tmp!("{}: {} {}, for {} sway", form.label(), verb.label().to_lowercase(), prop.name().to_lowercase(), sway), Typeface::TextItalic, 15.0, rgba(INK, 0.75), note.w - 36.0);
            let named = self.comp_name.trim().chars().count() >= 2; let full = hud.spells.len() >= limits::RUNTIME_SPELLS; let dup = hud.spells.iter().any(|s| s.key == Sym::slug(&self.comp_name));
            ui.enabled_if(named && !full && !dup, if dup { "You already know a spell by that name" } else if full { "No room for another stone" } else { "Give it a name" }, |ui| {
                if ui.put(Rect::new(note.right() - 134.0, note.bottom() - 42.0, 118.0, 34.0)).button("Carve it", ButtonKind::Primary).clicked { let name = ws_types::text::clean(&self.comp_name, 24);
                    let spell = SpellDef { key: Sym::slug(&name), name: name.clone(), form, verb, subject: Some(prop), power: self.comp_power as u8, sway, range: 16, radius: 3, cooldown: 40, color: crate::game_bench::prop_color(prop), origin: Origin::Player { parents: vec![], words: name }, ..Default::default() };
                    ui.emit(UiAction::Command(Command::LearnSpell { spell })); self.spell_tab = 0; self.comp_name.clear(); ui.sound("cast"); }
            });
            return;
        }
        if n == 0 { return; }
        // The chosen stone, read aloud in the middle.
        let s = &hud.spells[self.spell_sel];
        ui.with_text_shadow(|ui| { ui.write_in(Rect::new(c[0] - 180.0, c[1] - 84.0, 360.0, 34.0), &s.name, Typeface::Fell, 29.0, cream, Align::Center); ui.write_in(Rect::new(c[0] - 180.0, c[1] - 50.0, 360.0, 22.0), &spell_line(s), Typeface::TextItalic, 16.5, rgba(CREAM, 0.9), Align::Center);
            if !s.lore.is_empty() { ui.write_wrap(Rect::new(c[0] - 150.0, c[1] - 20.0, 300.0, 0.0), &s.lore, Typeface::Hand, 15.5, 19.0, rgba(CREAM, 0.92), 3, 1.0); }
            ui.write_in(Rect::new(c[0] - 180.0, c[1] + 44.0, 360.0, 20.0), &tmp!("power {}, {} sway, reach {} m", s.power, s.sway, s.range), Typeface::Text, 15.5, rgba(CREAM, 0.9), Align::Center);
            if hud.strain > 0 { ui.write_in(Rect::new(c[0] - 180.0, c[1] + 64.0, 360.0, 20.0), &tmp!("The air is strained here ({}%). It may go wrong.", hud.strain), Typeface::Note, 19.0, rgb(0xFFC9B0), Align::Center); } });
        let can = hud.sway >= s.sway as u16 || hud.mode == GameMode::Creative;
        ui.enabled_if(can, "Not enough sway", |ui| { if ui.put(Rect::new(c[0] - 56.0, c[1] + 90.0, 112.0, 36.0)).button("Cast", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::Cast { spell: s.key })); self.close(); } });
    }

    // ---------- Creative: everything, the sky, a law ----------
    fn v_catalogue(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        let reg = self.reg.clone(); ui.stuff(b, Stuff::Wood).radius(4.0).lift(9.0).thick(7.0).seed(23).draw();
        let slip = Rect::new(b.x + 18.0, b.y + 12.0, 190.0, 36.0); ui.stuff(slip, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.0).seed(5).draw(); let before = self.cat_search.len(); ui.put(slip.inset_xy(6.0, 0.0)).search_field("cat-search", &mut self.cat_search, "Find anything"); if before != self.cat_search.len() { self.cat_page = 0; }
        let kinds = ["All", "Blocks", "Items", "Creatures", "Spells", "Buildings", "Made here"]; let mut x = slip.right() + 10.0;
        for (i, k) in kinds.iter().enumerate() { let w = ui.face_measure(k, Typeface::Text, 15.5) + 22.0; if ui.put(Rect::new(x, b.y + 16.0, w, 28.0)).chip(k, None, self.cat_kind == i).clicked { self.cat_kind = i; self.cat_page = 0; } x += w + 6.0; }
        // Everything in this world's registry, this world's own creations included.
        let needle = self.cat_search.to_lowercase(); let kind = self.cat_kind; let mut list: Vec<Thing> = Vec::new();
        let mut add = |t: Thing, name: &str, made: bool| { if name.is_empty() { return; } let ok = match kind { 0 => true, 1 => t.kind == ThingKind::Block, 2 => t.kind == ThingKind::Item, 3 => t.kind == ThingKind::Creature, 4 => t.kind == ThingKind::Spell, 5 => t.kind == ThingKind::Building, _ => made }; if ok && (needle.is_empty() || name.to_lowercase().contains(&needle)) { list.push(t); } };
        for d in reg.blocks.iter().skip(1) { if d.key.is_some() { add(Thing::block(d.key), &d.name, d.origin != Origin::Core); } } for d in &reg.items { add(Thing::item(d.key), &d.name, d.origin != Origin::Core); } for d in &reg.species { add(Thing::creature(d.key), &d.name, d.origin != Origin::Core); }
        for d in &reg.spells { add(Thing::spell(d.key), &d.name, d.origin != Origin::Core); } for d in &reg.structures { add(Thing { kind: ThingKind::Building, key: d.key }, &d.name, d.origin != Origin::Core); }
        const COLS: usize = 13; const PER: usize = COLS * 6; let pages = list.len().div_ceil(PER).max(1); self.cat_page = self.cat_page.min(pages - 1); let mut hover: Option<(Thing, Rect)> = None;
        for (k, t) in list.iter().skip(self.cat_page * PER).take(PER).enumerate() {
            let c = Rect::new(b.x + 22.0 + (k % COLS) as f32 * 55.0, b.y + 62.0 + (k / COLS) as f32 * 58.0, 50.0, 52.0); let id = ui.id(&tmp!("cat{}{}", t.kind as u8, t.key.as_str())); let resp = ui.interact_r(id, c, 6.0); let hv = ui.hover_t(id, resp.hovered);
            ui.blot(c.inset(1.0), rgba(0x24160C, 0.55), 0.18, k as u32); ui.stroke_ellipse(&Pen::new(InkKind::Carve, 1.0, rgba(0x3A2A1C, 0.7)).seed(k as u32).wobble(0.2), c.inset(1.0));
            if matches!(t.kind, ThingKind::Spell | ThingKind::Building) { ui.sketch(c.inset(8.0).offset(0.0, -3.0 * hv), &Sketch::of_thing(*t, &reg), &Pen::new(InkKind::Ink, 1.2, rgb(CREAM)).seed(k as u32)); } else { ui.thing(c.inset(7.0).offset(0.0, -3.0 * hv), *t, false); }
            if resp.hovered { hover = Some((*t, c)); ui.cursor = Cursor::Pointer; }
            if resp.clicked { let many = ui.input().shift; match t.kind { ThingKind::Spell => { if let Some(d) = reg.spell(t.key) { ui.emit(UiAction::Command(Command::LearnSpell { spell: d.clone() })); } } _ => ui.emit(UiAction::Command(Command::CreativeGive { thing: *t, count: if many { 64 } else { 1 } })) } ui.sound("pickup"); }
        }
        if list.is_empty() { ui.carve(b.x + 26.0, b.y + 90.0, "Nothing by that name. Describe it and there will be.", Typeface::TextItalic, 17.0, rgb(0x3A2A1C), rgba(0xFFF3D6, 0.4)); }
        let y = b.bottom() - 36.0; ui.carve(b.center()[0] - 60.0, y + 4.0, &tmp!("{} things, tray {} of {}", list.len(), self.cat_page + 1, pages), Typeface::TextItalic, 15.0, rgb(0x3A2A1C), rgba(0xFFF3D6, 0.4));
        ui.enabled_if(self.cat_page > 0, "", |ui| { if ui.put(Rect::new(b.center()[0] - 110.0, y, 28.0, 28.0)).icon_button(Icon::ChevronLeft, "Earlier tray").clicked { self.cat_page -= 1; } }); ui.enabled_if(self.cat_page + 1 < pages, "", |ui| { if ui.put(Rect::new(b.center()[0] + 120.0, y, 28.0, 28.0)).icon_button(Icon::ChevronRight, "Next tray").clicked { self.cat_page += 1; } });
        ui.carve(b.x + 22.0, y + 4.0, "Click takes one, Shift takes a stack.", Typeface::TextItalic, 14.0, rgb(0x3A2A1C), rgba(0xFFF3D6, 0.35));
        if let Some((t, c)) = hover { let name = reg.name(t); let w = ui.face_measure(name, Typeface::Fell, 17.0) + 24.0; let tag = Rect::new((c.center()[0] - w * 0.5).clamp(b.x + 4.0, b.right() - w - 4.0), c.y - 26.0, w, 25.0); ui.layer(Layer::Tip, |ui| { ui.stuff(tag, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(3.0).seed(8).draw(); ui.write_in(tag, name, Typeface::Fell, 17.0, rgb(INK), Align::Center); }); }
        let _ = hud;
    }
    fn v_sky(&mut self, ui: &mut Ui, b: Rect, snap: &Snapshot) {
        let ink = rgb(INK); let p = Rect::new(b.x + 150.0, b.y + 30.0, b.w - 300.0, b.h - 90.0); ui.with_rot(0.006, p.center(), |ui| ui.stuff(p, Stuff::Paper).edge(Edge::Deckle).lift(8.0).thick(2.0).curl(0.5).seed(47).draw()); let a = p.inset_xy(34.0, 26.0);
        ui.write(a.x, a.y - 6.0, "The sky", Typeface::Fell, 28.0, ink); ui.hand(a.x + 120.0, a.y + 2.0, "Yours to move, in this world.", Typeface::Note, 20.0, rgba(NOTE_INK, 0.9), 1.0, 3);
        // The day as an arc: drag the sun along it.
        let arc = Rect::new(a.x + 20.0, a.y + 60.0, a.w - 40.0, 110.0); let t = snap.sky.time.rem_euclid(1.0); let mut pts = [[0.0f32; 2]; 13]; for (i, q) in pts.iter_mut().enumerate() { let u = i as f32 / 12.0; *q = [arc.x + arc.w * u, arc.bottom() - (u * std::f32::consts::PI).sin() * arc.h]; }
        ui.stroke_path(&Pen::ink(1.1).seed(2), &pts); ui.stroke_line(&Pen::ink(0.9).wobble(0.2), [arc.x - 14.0, arc.bottom()], [arc.right() + 14.0, arc.bottom()]);
        let day = t < 0.5; let u = if day { t * 2.0 } else { (t - 0.5) * 2.0 }; let sp = [arc.x + arc.w * u, arc.bottom() - (u * std::f32::consts::PI).sin() * arc.h];
        ui.sketch(Rect::new(sp[0] - 22.0, sp[1] - 22.0, 44.0, 44.0), &if day { Sketch::Sun } else { Sketch::Moon }, &Pen::ink(1.3).seed(4));
        let mut tv = t * 24.0; if ui.put(Rect::new(a.x, arc.bottom() + 20.0, a.w, 36.0)).slider("Hour after sunrise", &mut tv, 0.0..=23.5, 0.5, Fmt::Int).changed { let day_ticks = 24_000.0; ui.emit(UiAction::Command(Command::SetTime((tv / 24.0 * day_ticks) as u32))); }
        ui.write(a.x, arc.bottom() + 74.0, "Weather", Typeface::FellSc, 13.5, rgba(INK, 0.72));
        let kinds = [WeatherKind::Clear, WeatherKind::Cloudy, WeatherKind::Rain, WeatherKind::Storm, WeatherKind::Snow, WeatherKind::Fog]; let mut w = kinds.iter().position(|k| *k == snap.sky.weather).unwrap_or(0);
        if ui.put(Rect::new(a.x - 6.0, arc.bottom() + 94.0, a.w + 12.0, 36.0)).segmented("", &mut w, &["Clear", "Cloud", "Rain", "Storm", "Snow", "Fog"]).changed { ui.emit(UiAction::Command(Command::SetWeather(kinds[w]))); }
    }
    fn v_law(&mut self, ui: &mut Ui, b: Rect, hud: &HudView) {
        let ink = rgb(INK); let p = Rect::new(b.x + 110.0, b.y + 6.0, b.w - 220.0, b.h - 20.0); ui.with_rot(-0.006, p.center(), |ui| ui.stuff(p, Stuff::Paper).edge(Edge::Deckle).lift(9.0).thick(3.0).curl(0.6).seed(53).draw()); let a = p.inset_xy(38.0, 28.0);
        ui.write(a.x, a.y - 6.0, "Write a law", Typeface::Fell, 28.0, ink); ui.hand(a.x + 4.0, a.y + 32.0, "Plain words. The world will take you at them.", Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 5);
        ui.hand_text = true; ui.put(Rect::new(a.x, a.y + 72.0, a.w, 100.0)).text_area("law-words", &mut self.law_words, "nothing dies here", 200, 4); ui.hand_text = false;
        let mut pick = None; ui.write(a.x, a.y + 190.0, "Such as", Typeface::FellSc, 13.5, rgba(INK, 0.72));
        ui.area(Rect::new(a.x, a.y + 214.0, a.w, 110.0), |ui| ui.row(8.0, |ui| for e in ["Nothing dies here.", "Trees hate fire.", "Water climbs at night."] { if ui.chip(e, None, false).clicked { pick = Some(e); } })); if let Some(e) = pick { self.law_words = e.to_owned(); }
        let reg = self.reg.clone(); if !self.law_words.trim().is_empty() { ui.sketch(Rect::new(a.right() - 110.0, a.y + 250.0, 100.0, 96.0), &Sketch::of_words(&self.law_words, &reg), &Pen::ink(1.3).seed(3)); }
        ui.with_rot(-0.03, [a.x + 120.0, a.bottom() - 60.0], |ui| { ui.hand(a.x + 4.0, a.bottom() - 74.0, "Careful. I have to write this down.", Typeface::Note, 21.0, rgba(NOTE_INK, 0.85), 1.0, 9); });
        let empty = self.law_words.trim().chars().count() < 4; let full = hud.laws.iter().filter(|l| l.status != LawStatus::Reverted).count() >= limits::ACTIVE_LAWS;
        ui.enabled_if(!empty && !full, if full { "The world holds as many laws as it can" } else { "Write it first" }, |ui| { if ui.put(Rect::new(a.right() - 190.0, a.bottom() - 38.0, 186.0, 36.0)).button("Write it into the world", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::WriteLaw { words: ws_types::text::clean(&self.law_words, 200) })); self.law_words.clear(); ui.sound("law"); self.overlay = Overlay::History; self.book_tab = 1; } });
    }
}

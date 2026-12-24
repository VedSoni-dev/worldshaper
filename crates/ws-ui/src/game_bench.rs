//! The workbench: Pack, Craft, Fuse, Describe, Spells. One glass panel over the living world; the HUD hotbar stays usable under it.
use crate::draw::*;
use crate::game::{layout, tmp, GameUi, Overlay};
use crate::icons::Icon;
use crate::text::TextStyle;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

pub(crate) const KINDS: [&str; 6] = ["Auto", "Block", "Creature", "Item", "Spell", "Building"];
/// Words the built-in reading of a description always knows, besides every name, tag and property in the registry.
const VOCAB: &[&str] = &["glowing", "glows", "glow", "hot", "cold", "frozen", "burning", "fire", "ice", "fast", "slow", "giant", "huge", "tiny", "small", "big", "angry", "friendly", "gentle", "shy", "flying", "flies", "swims", "swimming", "explosive", "explodes", "sticky", "bouncy", "sharp", "heavy", "light", "wet", "dry", "glass", "stone", "wood", "night", "day", "sacred", "holy", "cursed", "toxic", "poison", "healing", "heals", "loud", "quiet", "magic", "magical", "hungry", "tame", "wild", "soft", "hard", "floating", "floats", "grows", "spreads", "eats", "fears", "loves", "hates", "block", "creature", "animal", "item", "tool", "spell", "building", "house", "tower", "plant", "tree", "flower", "bird", "fish", "beast", "water", "sun", "moon", "dark", "bright"];

impl GameUi {
    pub(crate) fn lore(&self, t: Thing) -> &str {
        match t.kind { ThingKind::Block => self.reg.block_by_key(t.key).map(|d| d.lore.as_str()), ThingKind::Item => self.reg.item(t.key).map(|d| d.lore.as_str()), ThingKind::Creature => self.reg.species(t.key).map(|d| d.lore.as_str()), ThingKind::Spell => self.reg.spell(t.key).map(|d| d.lore.as_str()), ThingKind::Building => None }.unwrap_or("")
    }
    pub(crate) fn origin(&self, t: Thing) -> Option<&Origin> {
        match t.kind { ThingKind::Block => self.reg.block_by_key(t.key).map(|d| &d.origin), ThingKind::Item => self.reg.item(t.key).map(|d| &d.origin), ThingKind::Creature => self.reg.species(t.key).map(|d| &d.origin), ThingKind::Spell => self.reg.spell(t.key).map(|d| &d.origin), ThingKind::Building => self.reg.structure(t.key).map(|d| &d.origin) }
    }
    pub(crate) fn is_made(&self, t: Thing) -> bool { self.origin(t).is_some_and(|o| *o != Origin::Core) }
    pub(crate) fn have(&self, ing: &Ingredient, hud: &HudView) -> u32 {
        hud.slots.iter().take(ARMOR_AT).filter(|s| !s.is_empty() && match ing { Ingredient::Exact(t) => s.thing == *t, Ingredient::Tag(tag) => self.reg.tags(s.thing).contains(tag) }).map(|s| s.count as u32).sum()
    }
    /// How many times the recipe can be made right now, and whether its station is near.
    pub(crate) fn can_make(&self, r: &RecipeDef, hud: &HudView) -> (u32, bool) {
        let n = r.inputs.iter().map(|(i, need)| self.have(i, hud) / (*need).max(1) as u32).min().unwrap_or(0);
        (n, r.station == StationKind::Hand || hud.stations.contains(&r.station))
    }
    pub(crate) fn knows(&self, r: &RecipeDef, hud: &HudView) -> bool { r.known || hud.known_recipes.contains(&r.key) }

    pub(crate) fn bench(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView) {
        let open = self.overlay.is_bench(); let mut r = layout::workbench(ui.canvas());
        let crate_rows = if self.overlay == Overlay::Pack { hud.crate_open.as_ref().map(|c| c.1.len().div_ceil(9).min(4)).unwrap_or(0) } else { 0 };
        if crate_rows > 2 { let grow = (crate_rows - 2) as f32 * 52.0; r.y -= grow * 0.5; r.h += grow; }
        let resp = if ui.valley() { let rr = Rect::new(r.x - 20.0, r.y - 40.0, r.w + 90.0, r.h + 46.0); ui.overlay("bench", rr, Material::None, open, 0.34, |ui, _| self.v_bench_body(ui, r, snap, hud)) } else { ui.overlay("bench", r, Material::Regular, open, 0.14, |ui, r| self.bench_body(ui, r, snap, hud)) };
        if !resp.visible { return; }
        if open {
            ui.layer(Layer::Sheet, |ui| self.hotbar(ui, hud, true));
            // The stack in hand follows the pointer with a little lag.
            if let Some((from, n)) = self.held && let Some(s) = hud.slots.get(from as usize) {
                let m = ui.mouse(); let (x, y) = (ui.spring("held-x", m[0], 0.18, 0.75), ui.spring("held-y", m[1], 0.18, 0.75)); let th = ui.th;
                ui.layer(Layer::Tip, |ui| { let hr = Rect::new(x - 20.0, y - 20.0, 40.0, 40.0); ui.shadow(hr.offset(0.0, 4.0), 12.0, 8.0, rgba(0x000000, 0.25)); ui.thing(hr, s.thing, false);
                    if n > 1 { let t = tmp!("{n}"); ui.with_text_shadow(|ui| ui.text_in(Rect::new(hr.x, hr.bottom() - 12.0, hr.w + 4.0, 14.0), &t, TextStyle::NumSmall, th.ink1, Align::Right)); } });
            }
            if !ui.typing() && ui.key(UiKey::Action(Action::Drop)) && self.inspect != 255 { ui.emit(UiAction::Command(Command::DropSlot { slot: self.inspect, all: ui.input().shift })); }
        }
        if resp.close {
            let outside_click = ui.input().pressed[0] && !layout::hud(ui.canvas()).hotbar.inset(-6.0).contains(ui.mouse());
            match self.held { Some((from, n)) if ui.input().pressed[0] => { if outside_click { let all = hud.slots.get(from as usize).is_some_and(|s| s.count <= n); ui.emit(UiAction::Command(Command::DropSlot { slot: from, all })); self.held = None; } }
                _ => if !ui.input().pressed[0] || outside_click { self.close(); } }
        }
    }

    fn bench_body(&mut self, ui: &mut Ui, r: Rect, snap: &Snapshot, hud: &HudView) {
        let th = ui.th; let inner = r.inset(24.0);
        // Left: you, and what you wear.
        let left = Rect::new(inner.x, inner.y, 208.0, inner.h);
        let look = self.look.clone(); ui.viewport("me", Rect::new(left.x, left.y, 208.0, left.h - 84.0), &look);
        for i in 0..4u8 {
            let sr = Rect::new(left.x + i as f32 * 53.33, left.bottom() - 76.0, 48.0, 48.0); let idx = ARMOR_AT as u8 + i; let st = hud.slots.get(idx as usize);
            let view = self.slot_view(st, idx, false, 0); let empty = st.is_none_or(|s| s.is_empty());
            let resp = ui.put(sr).slot(&tmp!("armor{i}"), &view);
            if empty { ui.text_in(sr, ["Head", "Chest", "Legs", "Feet"][i as usize], TextStyle::Caption, th.ink_off, Align::Center); }
            if resp.hovered && !empty { self.inspect = idx; }
            if resp.clicked { if let Some((from, _)) = self.held.take() { ui.emit(UiAction::Command(Command::Equip { slot: from })); } else if !empty { ui.emit(UiAction::Command(Command::Equip { slot: idx })); } }
            ui.tooltip(["Head", "Chest", "Legs", "Feet"][i as usize]);
        }
        let vit = if hud.mode == GameMode::Survival { tmp!("Health {} / {}  \u{00B7}  Food {} / {}", hud.hp, hud.hp_max, hud.food, hud.food_max) } else { tmp!("{}", hud.mode.label()) };
        ui.text_in(Rect::new(left.x, left.bottom() - 18.0, left.w, 18.0), &vit, TextStyle::Caption, th.ink2, Align::Center);
        // Right: tabs.
        let right = Rect::new(inner.x + 232.0, inner.y, 480.0, inner.h);
        let magic = !hud.spells.is_empty() || hud.settings.magic_pct > 0;
        let tabs: &[&str] = if magic { &["Pack", "Craft", "Fuse", "Describe", "Spells"] } else { &["Pack", "Craft", "Fuse", "Describe"] };
        let all = [Overlay::Pack, Overlay::Craft, Overlay::Fuse, Overlay::Describe, Overlay::Spells];
        let mut t = all.iter().position(|o| *o == self.overlay).unwrap_or(0).min(tabs.len() - 1);
        if ui.put(Rect::new(right.x, right.y - 4.0, right.w, 36.0)).segmented("", &mut t, tabs).changed && self.overlay.is_bench() { self.overlay = all[t]; }
        let body = Rect::new(right.x, right.y + 44.0, right.w, right.h - 44.0);
        let shown = if self.overlay.is_bench() { self.overlay } else { all[t] };
        let grid = Rect::new(body.x + 8.0, body.bottom() - 204.0, 464.0, 204.0);
        match shown {
            Overlay::Craft => self.craft(ui, body, hud),
            Overlay::Describe => self.describe_tab(ui, body, hud),
            Overlay::Spells => self.spells(ui, body, hud),
            Overlay::Fuse => { self.fuse_tab(ui, Rect::new(body.x, body.y, body.w, body.h - 216.0), hud); self.grid(ui, grid, hud); }
            _ => { self.pack(ui, Rect::new(body.x, body.y, body.w, body.h - 216.0), snap, hud); self.grid(ui, grid, hud); }
        }
    }

    /// The 9 x 4 bag.
    fn grid(&mut self, ui: &mut Ui, g: Rect, hud: &HudView) {
        let hovered_before = self.inspect; let mut any = false;
        for i in 0..BAG {
            let idx = (HOTBAR + i) as u8; let sr = Rect::new(g.x + (i % 9) as f32 * 52.0, g.y + (i / 9) as f32 * 52.0, 48.0, 48.0);
            let fused = self.overlay == Overlay::Fuse && self.fuse.contains(&idx); let mut view = self.slot_view(hud.slots.get(idx as usize), idx, fused, 0); view.dim |= fused && false;
            self.slot_live(ui, hud, idx, sr, view); any |= self.inspect == idx;
        }
        let _ = (hovered_before, any);
    }
    /// One clickable inventory slot: click picks up or puts down, right click splits or places one, shift click sends it where it belongs.
    pub(crate) fn slot_live(&mut self, ui: &mut Ui, hud: &HudView, i: u8, r: Rect, view: SlotView) {
        let resp = ui.put(r).slot(&tmp!("slot{i}"), &view); if resp.hovered && hud.slots.get(i as usize).is_some_and(|s| !s.is_empty()) { self.inspect = i; }
        self.slot_click(ui, hud, i, resp.clicked, resp.secondary);
    }
    /// What a click on inventory slot `i` does, however the slot was drawn.
    pub(crate) fn slot_click(&mut self, ui: &mut Ui, hud: &HudView, i: u8, clicked: bool, secondary: bool) {
        let stack = hud.slots.get(i as usize).filter(|s| !s.is_empty());
        let emit = |ui: &mut Ui, c: Command| ui.emit(UiAction::Command(c));
        if clicked {
            match self.held {
                Some((from, n)) => { if from != i { emit(ui, Command::MoveStack { from, to: i, count: n }); ui.sound("place_wood"); } self.held = None; }
                None => if let Some(s) = stack {
                    if ui.input().shift {
                        if self.overlay == Overlay::Fuse { if let Some(k) = self.fuse.iter().position(|x| *x == 255) && !self.fuse.contains(&i) { self.fuse[k] = i; self.made = None; } }
                        else if self.reg.item(s.thing.key).is_some_and(|d| s.thing.kind == ThingKind::Item && d.slot != ArmorSlot::None) { emit(ui, Command::Equip { slot: i }); }
                        else if let Some(to) = self.quick_target(hud, i, s) { emit(ui, Command::MoveStack { from: i, to, count: s.count }); }
                    } else { self.held = Some((i, s.count)); ui.sound("pickup"); }
                },
            }
        }
        if secondary {
            match self.held {
                Some((from, n)) => if from != i { emit(ui, Command::MoveStack { from, to: i, count: 1 }); self.held = if n > 1 { Some((from, n - 1)) } else { None }; },
                None => if let Some(s) = stack { self.held = Some((i, s.count.div_ceil(2))); },
            }
        }
    }
    /// Where a shift-click sends a stack: hotbar <-> bag, onto a matching stack first.
    fn quick_target(&self, hud: &HudView, from: u8, s: &ItemStack) -> Option<u8> {
        let range = if (from as usize) < HOTBAR { HOTBAR..ARMOR_AT } else { 0..HOTBAR };
        let max = self.reg.item(s.thing.key).filter(|_| s.thing.kind == ThingKind::Item).map(|d| d.stack).unwrap_or(64);
        range.clone().find(|i| hud.slots.get(*i).is_some_and(|o| !o.is_empty() && o.thing == s.thing && o.count < max)).or_else(|| range.clone().find(|i| hud.slots.get(*i).is_none_or(|o| o.is_empty()))).map(|i| i as u8)
    }

    // ---------- Pack ----------
    fn pack(&mut self, ui: &mut Ui, a: Rect, snap: &Snapshot, hud: &HudView) {
        let th = ui.th; let _ = snap;
        if let Some((at, items)) = &hud.crate_open {
            ui.text(a.x + 8.0, a.y, "Crate", TextStyle::Headline, th.ink1);
            for (i, st) in items.iter().enumerate().take(36) {
                let sr = Rect::new(a.x + 8.0 + (i % 9) as f32 * 52.0, a.y + 30.0 + (i / 9) as f32 * 52.0, 48.0, 48.0);
                let view = SlotView { thing: st.thing, count: st.count, ..Default::default() }; let resp = ui.put(sr).slot(&tmp!("crate{i}"), &view);
                if resp.clicked { match self.held.take() { Some((from, n)) => ui.emit(UiAction::Command(Command::CrateMove { crate_at: *at, from_crate: false, slot: from, count: n })), None => if !st.is_empty() { ui.emit(UiAction::Command(Command::CrateMove { crate_at: *at, from_crate: true, slot: i as u8, count: st.count })) } } }
            }
            return;
        }
        // What the pointer is on, or else what is in hand.
        let idx = if self.inspect != 255 && hud.slots.get(self.inspect as usize).is_some_and(|s| !s.is_empty()) { self.inspect } else { hud.selected };
        let Some(s) = hud.slots.get(idx as usize).filter(|s| !s.is_empty()) else {
            ui.text_wrap(Rect::new(a.x + 8.0, a.y + 8.0, a.w - 16.0, 0.0), "Your pack is empty. Dig, pick or craft something and it lands here.", TextStyle::Body, th.ink2, 3); return;
        };
        let t = s.thing; let made = self.is_made(t);
        ui.fill(Rect::new(a.x + 8.0, a.y + 4.0, 64.0, 64.0), 12.0, th.well); ui.thing(Rect::new(a.x + 14.0, a.y + 10.0, 52.0, 52.0), t, false);
        let x = a.x + 88.0; let w = ui.text_max(x, a.y + 2.0, self.reg.name(t), TextStyle::Headline, th.ink1, 220.0);
        if made { ui.icon(Rect::new(x + w + 6.0, a.y + 5.0, 16.0, 16.0), Icon::Spark, th.accent); }
        let lore = self.lore(t); let lh = ui.text_wrap(Rect::new(x, a.y + 26.0, 226.0, 0.0), if lore.is_empty() { t.kind.label() } else { lore }, TextStyle::Callout, th.ink2, 2);
        let props = self.reg.props(t).top(4);
        ui.area_gap(Rect::new(a.x + 8.0, a.y + (30.0 + lh).max(76.0) + 6.0, 300.0, 80.0), 0.0, |ui| ui.prop_bars(&props));
        // Actions on the right.
        let def = if t.kind == ThingKind::Item { self.reg.item(t.key) } else { None };
        ui.area(Rect::new(a.right() - 148.0, a.y + 2.0, 140.0, a.h), |ui| {
            if def.is_some_and(|d| d.role == ItemRole::Food) && ui.width(140.0).button("Eat", ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::Eat { slot: idx })); }
            if def.is_some_and(|d| d.slot != ArmorSlot::None) && ui.width(140.0).button("Wear", ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::Equip { slot: idx })); }
            if ui.width(140.0).button("Drop", ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::DropSlot { slot: idx, all: true })); }
            if made && ui.width(140.0).button_icon("Save", Icon::Star, ButtonKind::Quiet).clicked { ui.emit(UiAction::SaveCreation(t)); }
        });
    }

    // ---------- Craft ----------
    fn craft(&mut self, ui: &mut Ui, a: Rect, hud: &HudView) {
        let th = ui.th; let (list, detail) = (Rect::new(a.x, a.y, 228.0, a.h), Rect::new(a.x + 244.0, a.y, a.w - 244.0, a.h));
        ui.put(Rect::new(list.x, list.y, list.w, 36.0)).search_field("craft-search", &mut self.craft_search, "Search recipes");
        let mut can_only = self.craft_can;
        if ui.put(Rect::new(list.x, list.y + 44.0, 148.0, 28.0)).chip("Can make now", Some(Icon::Check), can_only).clicked { can_only = !can_only; } self.craft_can = can_only;
        let reg = self.reg.clone(); let needle = self.craft_search.to_lowercase(); let mut sel = self.craft_sel; let mut first = Sym::NONE; let mut shown = 0;
        ui.scroll("recipes", Rect::new(list.x, list.y + 82.0, list.w, list.h - 82.0), |ui| {
            for r in &reg.recipes {
                let known = self.knows(r, hud); let (n, station) = self.can_make(r, hud); let has_any = r.inputs.iter().any(|(i, _)| self.have(i, hud) > 0);
                if !known && !has_any { continue; }
                let name = if known { reg.name(r.output.0) } else { "?" };
                if !needle.is_empty() && !name.to_lowercase().contains(&needle) { continue; }
                if can_only && (n == 0 || !station || !known) { continue; }
                if first.is_none() { first = r.key; } shown += 1;
                let row = ui.alloc(0.0, 40.0); let id = ui.id(r.key.as_str()); let resp = ui.interact(id, row); let on = sel == r.key;
                ui.fill(row, 8.0, if on { th.fill_press } else if resp.hovered { th.fill0 } else { CLEAR });
                if known { ui.thing(Rect::new(row.x + 6.0, row.y + 4.0, 32.0, 32.0), r.output.0, n == 0 || !station); } else { ui.fill(Rect::new(row.x + 8.0, row.y + 6.0, 28.0, 28.0), 8.0, th.fill0); }
                let ready = n > 0 && station && known;
                ui.text_max(row.x + 46.0, row.y + 3.0, name, TextStyle::Callout, if ready { th.ink1 } else { th.ink3 }, row.w - 86.0);
                let from = match r.inputs.first() { Some((Ingredient::Exact(t), _)) => tmp!("from {}", reg.name(*t).to_lowercase()), Some((Ingredient::Tag(t), _)) => tmp!("from any {}", t.as_str()), None => tmp!("") };
                ui.text_max(row.x + 46.0, row.y + 20.0, &from, TextStyle::Caption, th.ink3, row.w - 86.0);
                if ready { let s = tmp!("{}", (n * r.output.1 as u32).min(999)); ui.text_in(Rect::new(row.right() - 44.0, row.y, 36.0, row.h), &s, TextStyle::NumSmall, th.ink3, Align::Right); }
                if resp.clicked { sel = r.key; self.craft_n = 1; self.craft_material = 255; }
                ui.space(-6.0);
            }
            if shown == 0 { ui.space(16.0); ui.paragraph(if can_only { "Nothing can be made from what you carry." } else { "No recipe by that name." }, TextStyle::Callout, th.ink3); }
        });
        if sel.is_none() || reg.recipe(sel).is_none() { sel = first; } self.craft_sel = sel;
        ui.vline(a.x + 236.0, a.y, a.h, th.hairline);
        let Some(r) = reg.recipe(sel) else { ui.text_wrap(Rect::new(detail.x, detail.y + 8.0, detail.w, 0.0), "Hold an ingredient and the things it can become appear here.", TextStyle::Body, th.ink2, 4); return; };
        let known = self.knows(r, hud); let (n, station) = self.can_make(r, hud);
        ui.fill(Rect::new(detail.x, detail.y, 56.0, 56.0), 12.0, th.well); if known { ui.thing(Rect::new(detail.x + 6.0, detail.y + 6.0, 44.0, 44.0), r.output.0, false); }
        ui.text_max(detail.x + 68.0, detail.y + 4.0, if known { reg.name(r.output.0) } else { "Something unknown" }, TextStyle::Headline, th.ink1, detail.w - 68.0);
        let sub = if r.station == StationKind::Hand { tmp!("Makes {} \u{00B7} by hand", r.output.1) } else { tmp!("Makes {} \u{00B7} at a {}", r.output.1, r.station.label().to_lowercase()) };
        ui.text_max(detail.x + 68.0, detail.y + 28.0, &sub, TextStyle::Callout, if station { th.ink2 } else { th.warn }, detail.w - 68.0);
        let mut y = detail.y + 72.0; ui.text(detail.x, y, "NEEDS", TextStyle::Caption, th.ink3); y += 20.0;
        for (ing, need) in r.inputs.iter().take(6) {
            let have = self.have(ing, hud); let ok = have >= *need as u32 * self.craft_n.max(1) as u32;
            let name = match ing { Ingredient::Exact(t) => tmp!("{}", reg.name(*t)), Ingredient::Tag(t) => tmp!("Any {}", t.as_str()) };
            if let Ingredient::Exact(t) = ing { ui.thing(Rect::new(detail.x, y + 2.0, 24.0, 24.0), *t, !ok); } else { ui.fill(Rect::new(detail.x + 2.0, y + 4.0, 20.0, 20.0), 6.0, th.fill0); }
            ui.text_in(Rect::new(detail.x + 32.0, y, detail.w - 110.0, 28.0), &name, TextStyle::Callout, th.ink1, Align::Left);
            let c = tmp!("{}/{}", have.min(9999), *need as u32 * self.craft_n.max(1) as u32); ui.text_in(Rect::new(detail.right() - 78.0, y, 78.0, 28.0), &c, TextStyle::Num, if ok { th.good } else { th.bad }, Align::Right);
            y += 30.0;
        }
        if r.material_units > 0 {
            ui.text(detail.x, y + 4.0, "MADE OF", TextStyle::Caption, th.ink3); y += 24.0; let mut x = detail.x;
            for (i, s) in hud.slots.iter().enumerate().take(ARMOR_AT) {
                if s.is_empty() || s.thing.kind != ThingKind::Item || !reg.item(s.thing.key).is_some_and(|d| d.workable) || s.count < r.material_units as u16 { continue; }
                let sr = Rect::new(x, y, 40.0, 40.0); if sr.right() > detail.right() { break; }
                if self.craft_material == 255 { self.craft_material = i as u8; }
                let v = SlotView { thing: s.thing, count: s.count, selected: self.craft_material == i as u8, ..Default::default() };
                if ui.put(sr).slot(&tmp!("mat{i}"), &v).clicked { self.craft_material = i as u8; } ui.tooltip(reg.name(s.thing)); x += 44.0;
            }
        }
        // Quantity and Make, pinned to the bottom.
        let by = detail.bottom() - 36.0; let max = (n as i32).clamp(1, 64); self.craft_n = self.craft_n.clamp(1, max);
        ui.push_id("qty", |ui| { ui.put(Rect::new(detail.x, by, 110.0, 36.0)).stepper("", &mut self.craft_n, 1..=max); });
        let ready = known && station && n > 0 && (r.material_units == 0 || self.craft_material != 255);
        if let Some((what, p)) = hud.crafting && what == r.key { ui.meter(p, th.accent, Rect::new(detail.x, by - 12.0, detail.w, 3.0)); }
        let reason = if !known { "You have not learned this yet" } else if !station { "The station it needs is not near" } else { "You are missing ingredients" };
        ui.enabled_if(ready, reason, |ui| { if ui.put(Rect::new(detail.x + 120.0, by, detail.w - 120.0, 36.0)).button("Make", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::Craft { recipe: r.key, count: self.craft_n as u8, material: if r.material_units > 0 { self.craft_material } else { 255 } })); ui.sound("craft"); } });
    }

    // ---------- Fuse ----------
    fn fuse_tab(&mut self, ui: &mut Ui, a: Rect, hud: &HudView) {
        let th = ui.th;
        // Forget sockets whose stack is gone.
        for k in 0..3 { if self.fuse[k] != 255 && hud.slots.get(self.fuse[k] as usize).is_none_or(|s| s.is_empty()) { self.fuse[k] = 255; } }
        let sx = a.x + 8.0;
        for k in 0..3usize {
            let sr = Rect::new(sx + k as f32 * 68.0, a.y + 4.0, 56.0, 56.0); let idx = self.fuse[k]; let st = if idx == 255 { None } else { hud.slots.get(idx as usize) };
            let view = st.map(|s| SlotView { thing: s.thing, count: 1, ..Default::default() }).unwrap_or_default();
            let resp = ui.put(sr).slot(&tmp!("fuse{k}"), &view);
            if st.is_none() { ui.icon(sr.centered(16.0, 16.0), Icon::Plus, th.ink_off); }
            ui.text_in(Rect::new(sr.x - 6.0, sr.bottom() + 4.0, sr.w + 12.0, 14.0), ["First", "Second", "Binder"][k], TextStyle::Caption, th.ink3, Align::Center);
            if resp.clicked { match self.held.take() { Some((from, _)) => { if !self.fuse.contains(&from) { self.fuse[k] = from; self.made = None; } } None => self.fuse[k] = 255 } }
            ui.tooltip(["First thing", "Second thing", "Binder (optional): steadies the result"][k]);
        }
        ui.text_wrap(Rect::new(sx, a.y + 88.0, 196.0, 0.0), "Shift-click two things in your pack. The same pair always makes the same thing here.", TextStyle::Caption, th.ink3, 4);
        let made_n = hud.creations.len(); let cap = limits::RUNTIME_BLOCKS;
        let cnt = tmp!("{made_n} of {cap} creations in this world"); ui.text(sx, a.bottom() - 18.0, &cnt, TextStyle::Caption, th.ink3);
        // Right: what it may become, or what it became.
        let card = Rect::new(a.x + 220.0, a.y, a.w - 220.0, a.h - 4.0); ui.fill(card, 12.0, th.fill0); let c = card.inset_xy(14.0, 10.0);
        if let Some(t) = self.made { self.made_card(ui, c, t, true); return; }
        let things: [Option<Thing>; 2] = [0, 1].map(|k| if self.fuse[k] == 255 { None } else { hud.slots.get(self.fuse[k] as usize).map(|s| s.thing) });
        let (Some(ta), Some(tb)) = (things[0], things[1]) else { ui.text_wrap(Rect::new(c.x, c.y + 4.0, c.w, 0.0), "A preview appears here: which properties the blend is likely to carry, as ranges.", TextStyle::Callout, th.ink2, 4); return; };
        let title = tmp!("{} + {}", self.reg.name(ta), self.reg.name(tb)); ui.text_max(c.x, c.y, &title, TextStyle::CalloutEm, th.ink1, c.w);
        let (pa, pb) = (self.reg.props(ta), self.reg.props(tb)); let mut v: Vec<(Prop, u8, u8)> = Prop::ALL.iter().map(|p| (*p, pa.get(*p).min(pb.get(*p)), pa.get(*p).max(pb.get(*p)))).filter(|x| x.2 > 0).collect();
        v.sort_by(|x, y| (y.2 as u16 + y.1 as u16).cmp(&(x.2 as u16 + x.1 as u16)).then(x.0.cmp(&y.0))); v.truncate(4);
        ui.area_gap(Rect::new(c.x, c.y + 24.0, c.w, 80.0), 0.0, |ui| ui.prop_ranges(&v));
        let full = made_n >= cap; let same = ta == tb;
        if self.waiting > 0.0 { ui.put(Rect::new(c.x, c.bottom() - 22.0, c.w, 20.0)).progress("", None); return; }
        ui.enabled_if(!full && !same, if full { "This world holds as many creations as it can" } else { "Pick two different things" }, |ui| {
            if ui.put(Rect::new(c.right() - 120.0, c.bottom() - 36.0, 120.0, 36.0)).button("Fuse", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::Fuse { a: self.fuse[0], b: self.fuse[1], binder: self.fuse[2] })); self.waiting = 3.0; ui.sound("forming_start"); }
        });
    }
    /// A thing that was just made: name, mark, what it carries, what it does, and what was held back.
    fn made_card(&mut self, ui: &mut Ui, c: Rect, t: Thing, compact: bool) {
        let th = ui.th; let name = self.reg.name(t);
        ui.thing(Rect::new(c.x, c.y, 40.0, 40.0), t, false);
        let w = ui.text_max(c.x + 50.0, c.y, name, TextStyle::Headline, th.ink1, c.w - 76.0); ui.icon(Rect::new(c.x + 54.0 + w, c.y + 3.0, 16.0, 16.0), Icon::Spark, th.accent);
        ui.text(c.x + 50.0, c.y + 22.0, &tmp!("New {} \u{00B7} made by you", t.kind.label().to_lowercase()), TextStyle::Caption, th.ink2);
        let props = self.reg.props(t).top(if compact { 3 } else { 6 }); let mut y = c.y + 48.0;
        ui.area_gap(Rect::new(c.x, y, c.w, 120.0), 0.0, |ui| ui.prop_bars(&props)); y += props.len() as f32 * 18.0 + 6.0;
        let lore = self.lore(t); if !lore.is_empty() && !compact { y += ui.text_wrap(Rect::new(c.x, y, c.w, 0.0), lore, TextStyle::Callout, th.ink2, 3) + 6.0; }
        // Limits the world put on it are part of the definition's lore after a line break, or are spoken by the toast; say the standing one here.
        if !compact { ui.icon(Rect::new(c.x, y + 1.0, 14.0, 14.0), Icon::Warn, th.warn); ui.text_wrap(Rect::new(c.x + 20.0, y, c.w - 20.0, 0.0), "Spreading and spawning are capped per region, like everything made here.", TextStyle::Caption, th.warn, 2); }
        let by = c.bottom() - 32.0;
        if ui.put(Rect::new(c.x, by, 112.0, 32.0)).button_icon("Save", Icon::Star, ButtonKind::Normal).clicked { ui.emit(UiAction::SaveCreation(t)); ui.toast("Saved to Creations", ToastKind::Good); }
        if ui.put(Rect::new(c.x + 120.0, by, 84.0, 32.0)).button("Again", ButtonKind::Quiet).clicked { self.made = None; self.fuse = [255; 3]; }
    }

    // ---------- Describe ----------
    fn describe_tab(&mut self, ui: &mut Ui, a: Rect, hud: &HudView) {
        let th = ui.th;
        if let Some(t) = self.made { ui.fill(a, 12.0, th.fill0); self.made_card(ui, a.inset_xy(16.0, 14.0), t, false); return; }
        ui.text(a.x, a.y, "Describe anything and the world will try to make it.", TextStyle::Callout, th.ink2);
        ui.put(Rect::new(a.x, a.y + 26.0, a.w, 28.0)).segmented("", &mut self.describe_kind, &KINDS);
        ui.put(Rect::new(a.x, a.y + 64.0, a.w, 96.0)).text_area("describe", &mut self.describe, "a glass wolf that glows at night and fears fire", 280, 4);
        let n = self.describe.chars().count(); ui.text_in(Rect::new(a.right() - 80.0, a.y + 166.0, 80.0, 14.0), &tmp!("{n}/280"), TextStyle::NumSmall, th.ink3, Align::Right);
        // What was understood, word by word.
        let mut y = a.y + 164.0;
        if !self.describe.trim().is_empty() {
            ui.text(a.x, y, "UNDERSTOOD", TextStyle::Caption, th.ink3); y += 20.0;
            let exact = self.describe_for == self.describe && !self.describe_words.is_empty(); let reg = self.reg.clone(); let words = &self.describe_words;
            let h = ui.text_marked(Rect::new(a.x + 3.0, y, a.w - 6.0, 0.0), &self.describe, TextStyle::Body, |w, i| {
                let known = if exact { words.get(i).map(|x| x.1).unwrap_or_else(|| words.iter().any(|x| x.1 && x.0.eq_ignore_ascii_case(w))) } else { knows_word(&reg, w) };
                if known { (th.accent, Some(fade(th.accent, 0.16))) } else { (th.ink3, None) }
            });
            y += h.min(66.0) + 8.0;
        } else {
            ui.text(a.x, y, "TRY", TextStyle::Caption, th.ink3); y += 20.0;
            // Examples built from things this world has.
            let names: Vec<&str> = hud.slots.iter().filter(|s| !s.is_empty()).map(|s| self.reg.name(s.thing)).take(2).collect();
            let ex = [format!("a {} that floats", names.first().copied().unwrap_or("stone").to_lowercase()), format!("a shy bird made of {}", names.get(1).copied().unwrap_or("glass").to_lowercase()), "a lantern that hums when wolves are near".to_owned()];
            let mut pick = None;
            ui.area(Rect::new(a.x, y, a.w, 100.0), |ui| for e in &ex { if ui.chip(e, None, false).clicked { pick = Some(e.clone()); } });
            if let Some(p) = pick { self.describe = p; }
            y += 108.0;
        }
        let _ = y;
        let by = a.bottom() - 36.0; let cap = limits::RUNTIME_BLOCKS; let full = hud.creations.len() >= cap;
        ui.text_in(Rect::new(a.x, by, 280.0, 36.0), &tmp!("{} of {cap} creations in this world", hud.creations.len()), TextStyle::Caption, th.ink3, Align::Left);
        if self.waiting > 0.0 { ui.put(Rect::new(a.right() - 200.0, by + 14.0, 200.0, 8.0)).progress("", None); ui.text_in(Rect::new(a.right() - 320.0, by, 110.0, 36.0), "Forming\u{2026}", TextStyle::Callout, th.info, Align::Right); return; }
        let empty = self.describe.trim().chars().count() < 3;
        ui.enabled_if(!empty && !full, if full { "This world holds as many creations as it can" } else { "Write a few words first" }, |ui| {
            if ui.put(Rect::new(a.right() - 120.0, by, 120.0, 36.0)).button("Make it", ButtonKind::Primary).clicked {
                let words = if self.describe_kind == 0 { self.describe.trim().to_owned() } else { format!("{} {}", KINDS[self.describe_kind].to_lowercase(), self.describe.trim()) };
                ui.emit(UiAction::Command(Command::Describe { words })); self.waiting = 4.0; ui.sound("forming_start");
            }
        });
    }

    // ---------- Spells ----------
    fn spells(&mut self, ui: &mut Ui, a: Rect, hud: &HudView) {
        let th = ui.th; let teal = rgb(0x6FC7B5);
        ui.put(Rect::new(a.x, a.y, 200.0, 36.0)).segmented("", &mut self.spell_tab, &["Spellbook", "Compose"]);
        ui.text_in(Rect::new(a.right() - 150.0, a.y, 60.0, 28.0), "Sway", TextStyle::Caption, th.ink2, Align::Right); ui.meter(hud.sway as f32 / hud.sway_max.max(1) as f32, teal, Rect::new(a.right() - 82.0, a.y + 12.0, 82.0, 4.0));
        let body = Rect::new(a.x, a.y + 44.0, a.w, a.h - 44.0);
        if self.spell_tab == 0 {
            if hud.spells.is_empty() { ui.text_wrap(Rect::new(body.x, body.y + 8.0, body.w, 0.0), "You know no spells yet. Compose one, or learn from a magician: a spell is a form, a verb and the property it bends.", TextStyle::Body, th.ink2, 4); return; }
            self.spell_sel = self.spell_sel.min(hud.spells.len() - 1); let mut sel = self.spell_sel;
            ui.scroll("spells", Rect::new(body.x, body.y, 220.0, body.h), |ui| { for (i, s) in hud.spells.iter().enumerate() { ui.push_id(i, |ui| { if ui.list_row_sel("spell", Some(Icon::Rune), &s.name, &spell_line(s), "", sel == i).clicked { sel = i; } }); ui.space(-4.0); } });
            self.spell_sel = sel; ui.vline(body.x + 232.0, body.y, body.h, th.hairline);
            let s = &hud.spells[sel]; let d = Rect::new(body.x + 248.0, body.y, body.w - 248.0, body.h); let col = rgb(if s.color == 0 { 0x6FC7B5 } else { s.color });
            ui.fill(Rect::new(d.x, d.y, 44.0, 44.0), 22.0, fade(col, 0.2)); ui.icon(Rect::new(d.x + 11.0, d.y + 11.0, 22.0, 22.0), Icon::Rune, col);
            ui.text_max(d.x + 56.0, d.y, &s.name, TextStyle::Headline, th.ink1, d.w - 56.0); ui.text_max(d.x + 56.0, d.y + 24.0, &spell_line(s), TextStyle::Callout, th.ink2, d.w - 56.0);
            let mut y = d.y + 60.0; if !s.lore.is_empty() { y += ui.text_wrap(Rect::new(d.x, y, d.w, 0.0), &s.lore, TextStyle::Callout, th.ink2, 4) + 10.0; }
            for (label, v) in [("Power", tmp!("{}", s.power)), ("Sway", tmp!("{}", s.sway)), ("Reach", tmp!("{} m", s.range)), ("Rest", tmp!("{:.1} s", s.cooldown as f32 / TPS as f32))] { ui.text(d.x, y, label, TextStyle::Callout, th.ink2); ui.text_in(Rect::new(d.x, y, d.w, 18.0), &v, TextStyle::Callout, th.ink1, Align::Right); y += 24.0; }
            if hud.strain > 0 { ui.icon(Rect::new(d.x, y + 3.0, 14.0, 14.0), Icon::Warn, th.warn); ui.text_wrap(Rect::new(d.x + 20.0, y + 2.0, d.w - 20.0, 0.0), &tmp!("The air here is strained ({}%). Spells may go wrong.", hud.strain), TextStyle::Caption, th.warn, 2); }
            let can = hud.sway >= s.sway as u16;
            ui.enabled_if(can, "Not enough sway", |ui| { if ui.put(Rect::new(d.x, d.bottom() - 36.0, d.w, 36.0)).button("Cast", ButtonKind::Primary).clicked { ui.emit(UiAction::Command(Command::Cast { spell: s.key })); self.close(); } });
            return;
        }
        // Compose: form, verb, the property it bends, strength.
        let forms: Vec<&str> = SpellForm::ALL.iter().map(|f| f.label()).collect(); let verbs: Vec<&str> = SpellVerb::ALL.iter().map(|f| f.label()).collect(); let props: Vec<&str> = Prop::ALL.iter().map(|p| p.name()).collect();
        let (form, verb, prop) = (SpellForm::ALL[self.comp[0].min(SpellForm::ALL.len() - 1)], SpellVerb::ALL[self.comp[1].min(SpellVerb::ALL.len() - 1)], Prop::ALL[self.comp[2].min(Prop::ALL.len() - 1)]);
        let sway = (8.0 + self.comp_power * 0.3 + match form { SpellForm::Touch | SpellForm::Self_ => 0.0, SpellForm::Bolt => 4.0, SpellForm::Burst | SpellForm::Wall => 10.0, SpellForm::Aura | SpellForm::Rain => 16.0, SpellForm::Kind => 28.0 }).round() as u8;
        ui.area(Rect::new(body.x, body.y, body.w, body.h - 100.0), |ui| {
            ui.dropdown("Form", &mut self.comp[0], &forms); ui.dropdown("Verb", &mut self.comp[1], &verbs); ui.dropdown("Bends", &mut self.comp[2], &props);
            ui.slider("Strength", &mut self.comp_power, 5.0..=100.0, 5.0, Fmt::Int);
            ui.setting_row("Name", |ui, r| { ui.put(r).text_field("spell-name", &mut self.comp_name, "Name it", 24, false); });
        });
        let line = tmp!("{} \u{00B7} {} {} \u{00B7} costs {} sway", form.label(), verb.label(), prop.name().to_lowercase(), sway);
        let card = Rect::new(body.x, body.bottom() - 92.0, body.w, 44.0); ui.fill(card, 10.0, th.fill0); ui.icon(Rect::new(card.x + 12.0, card.y + 13.0, 18.0, 18.0), Icon::Rune, teal); ui.text_in(Rect::new(card.x + 40.0, card.y, card.w - 52.0, card.h), &line, TextStyle::Callout, th.ink1, Align::Left);
        let named = self.comp_name.trim().chars().count() >= 2; let full = hud.spells.len() >= limits::RUNTIME_SPELLS; let dup = hud.spells.iter().any(|s| s.key == Sym::slug(&self.comp_name));
        ui.enabled_if(named && !full && !dup, if dup { "You already know a spell by that name" } else if full { "Your spellbook is full" } else { "Give it a name" }, |ui| {
            if ui.put(Rect::new(body.right() - 140.0, body.bottom() - 36.0, 140.0, 36.0)).button("Learn spell", ButtonKind::Primary).clicked {
                let name = ws_types::text::clean(&self.comp_name, 24);
                let spell = SpellDef { key: Sym::slug(&name), name: name.clone(), form, verb, subject: Some(prop), power: self.comp_power as u8, sway, range: 16, radius: 3, cooldown: 40, color: prop_color(prop), origin: Origin::Player { parents: vec![], words: name }, ..Default::default() };
                ui.emit(UiAction::Command(Command::LearnSpell { spell })); self.spell_tab = 0; self.comp_name.clear(); ui.sound("cast");
            }
        });
    }
}

pub(crate) fn spell_line(s: &SpellDef) -> crate::game::Tmp {
    match s.subject { Some(p) => tmp!("{} \u{00B7} {} {}", s.form.label(), s.verb.label(), p.name().to_lowercase()), None => tmp!("{} \u{00B7} {}", s.form.label(), s.verb.label()) }
}
pub(crate) fn prop_color(p: Prop) -> u32 { [0x6FC7B5, 0xE5654F, 0x7FB2D9, 0xF0B45C, 0xB79AD6, 0x7FBF8A, 0xD9C98F][(p as usize) % 7] }
/// Built-in reading used until the exact one arrives: is this a word the world has a meaning for?
pub(crate) fn knows_word(reg: &Registry, w: &str) -> bool {
    let w = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase(); if w.len() < 3 { return false; }
    let stem = w.trim_end_matches('s');
    if VOCAB.iter().any(|v| *v == w || *v == stem) || Prop::ALL.iter().any(|p| p.name().eq_ignore_ascii_case(&w)) { return true; }
    let hit = |name: &str, tags: &[Sym]| name.split(' ').any(|n| n.eq_ignore_ascii_case(&w) || n.eq_ignore_ascii_case(stem)) || tags.iter().any(|t| t.as_str() == w || t.as_str() == stem);
    reg.species.iter().any(|d| hit(&d.name, &d.tags)) || reg.items.iter().any(|d| hit(&d.name, &d.tags)) || reg.blocks.iter().any(|d| hit(&d.name, &d.tags))
}

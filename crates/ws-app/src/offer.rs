//! What a making would cost, worked out while the player is still thinking (the Describe and Fuse pages).
//! Reading a sentence can take milliseconds, so it happens on a short-lived thread, a moment after the last change;
//! the price shown is ws_create's own quote for what the player holds. The sim prices it again when it is really made.
use crate::platform::{self, now_s};
use crate::uihost::UiHost;
use crossbeam_channel::{bounded, Receiver};
use std::sync::Arc;
use ws_create::worth;
use ws_types::*;
use ws_ui::game::{Idea, Offer};

type Answer = (Idea, Option<Offer>, Vec<(String, bool)>);
#[derive(Default)]
pub struct Offers { idea: Option<Idea>, held: ItemStack, wonder: u16, due: f64, busy: Option<Receiver<Answer>> }

impl Offers {
    pub fn step(&mut self, ui: &mut UiHost, snap: &Snapshot, reg: &Arc<Registry>, _dt: f32) {
        let idea = ui.idea(snap);
        if idea.is_none() && self.idea.is_none() { return; }
        let hud = &snap.hud;
        let held = hud.slots.get(hud.selected as usize).cloned().unwrap_or_default();
        if idea != self.idea || held != self.held || hud.wonder != self.wonder {
            if idea.is_none() { ui.set_offer(None, None); }
            self.idea = idea; self.held = held.clone(); self.wonder = hud.wonder; self.due = now_s() + 0.2;
        }
        if let Some(rx) = &self.busy {
            let Ok((for_idea, offer, words)) = rx.try_recv() else { return };
            self.busy = None;
            if self.idea.as_ref() == Some(&for_idea) { let text = match &for_idea { Idea::Words(t) => Some((t.as_str(), words)), _ => None }; ui.set_offer(offer, text); }
        }
        if self.due > 0.0 && now_s() >= self.due && let Some(idea) = self.idea.clone() {
            self.due = 0.0;
            let (tx, rx) = bounded(1); self.busy = Some(rx);
            let (reg, wonder, creative) = (reg.clone(), hud.wonder, hud.mode == GameMode::Creative);
            platform::spawn("ws-offer", platform::Qos::Utility, move || { let (o, w) = quote(&idea, held, wonder, creative, &reg); let _ = tx.send((idea, o, w)); });
        }
    }
}

fn quote(idea: &Idea, held: ItemStack, wonder: u16, creative: bool, reg: &Registry) -> (Option<Offer>, Vec<(String, bool)>) {
    let made = match idea { Idea::Words(w) => ws_create::describe(w, reg), Idea::Fuse(a, b, c) => ws_create::fuse(*a, *b, *c, reg) };
    let made = match made { Ok(m) => m, Err(e) => return (Some(Offer { lines: vec![e], ..Default::default() }), Vec::new()) };
    if creative { return (None, made.words); }
    let fused = matches!(idea, Idea::Fuse(..));
    let things: Vec<(Thing, u16)> = match idea {
        Idea::Fuse(a, b, c) => [Some(*a), Some(*b), *c].into_iter().flatten().map(|t| (t, 1)).collect(),
        // The sim puts what is in hand on the table, never a tool or something worn.
        Idea::Words(_) => {
            let plain = !held.is_empty() && (held.thing.kind == ThingKind::Block || reg.item(held.thing.key).is_some_and(|d| !matches!(d.role, ItemRole::Tool | ItemRole::Weapon | ItemRole::Armor | ItemRole::Bow | ItemRole::Shield | ItemRole::Focus | ItemRole::Book | ItemRole::Bucket)));
            let (one, want) = (worth::of_thing(held.thing, reg), worth::of_creation(&made.creation, reg));
            if plain && one.total > 0 { vec![(held.thing, want.total.div_ceil(one.total).max(want.value.div_ceil(one.value.max(1))).clamp(1, held.count.max(1) as u32) as u16)] } else { Vec::new() }
        }
    };
    let o = worth::Offer { things: &things, wonder, fused, known: reg.exists(made.creation.thing()), max_count: if matches!(made.creation, Creation::Block(_)) { 4 } else { 1 } };
    let want = worth::of_creation(&made.creation, reg).total;
    let offer = match worth::quote(&made.creation, &o, reg) {
        Ok(q) => Offer { worth: q.need.total, offered: q.have.total, wonder: q.wonder, lines: q.notes, things },
        Err(e) => Offer { worth: want, offered: worth::of_pile(&things, reg).total, wonder: 0, lines: vec![e], things },
    };
    (Some(offer), made.words)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_idea_gets_the_same_price_the_world_would_ask() {
        let reg = &ws_content::content().registry;
        let (o, words) = quote(&Idea::Words("a small glowing stone".into()), ItemStack::default(), 0, false, reg);
        let o = o.expect("survival always answers with a price");
        assert!(!o.lines.is_empty(), "an empty jar is refused with a reason");
        assert!(words.iter().any(|w| w.1), "some words were understood: {words:?}");
        let b = reg.blocks.iter().find(|b| b.key.as_str() == "chalkstone").or(reg.blocks.get(3)).unwrap();
        let (o, _) = quote(&Idea::Words("a small glowing stone".into()), ItemStack::new(Thing::block(b.key), 64), 60, false, reg);
        let o = o.unwrap();
        assert!(o.wonder > 0 && !o.things.is_empty() && o.offered > 0, "{o:?}");
        assert!(quote(&Idea::Words("a small glowing stone".into()), ItemStack::default(), 0, true, reg).0.is_none(), "Creative asks nothing");
    }
}

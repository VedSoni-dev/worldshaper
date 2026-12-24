//! Barter: what a villager asks for a thing and what they will credit for one.
use crate::{model::*, MindState};
use ws_types::*;

impl MindState {
    fn belief_mult(&self, v: Vid, t: Term) -> Option<u32> {
        // percent; None = will not part with it
        let mut m = 100u32;
        for b in self.people[v as usize].beliefs.iter().filter(|b| b.held()) {
            let Some(r) = self.claims.get(b.claim as usize) else { continue; };
            if r.claim.subj != t || r.claim.neg { continue; }
            match r.claim.pred { Pred::IsSacred | Pred::IsGod if b.conf >= 60 => return None, Pred::IsValuable | Pred::IsLucky => m = m * (100 + b.conf as u32 * 2) / 100, Pred::IsPoison | Pred::IsCursed => m /= 10, _ => {} }
        }
        Some(m.max(5))
    }
    /// What `v` asks for one of `thing`, in value units. None = not for sale to you.
    pub(crate) fn price_of(&self, v: Vid, thing: Thing, w: &dyn WorldRead) -> Option<u16> {
        let p = &self.people[v as usize]; let job = self.job_of(v); let reg = w.registry();
        if p.dead || p.grudge(PLAYER) || !reg.exists(thing) { return None; }
        let ix = job.sells.iter().position(|t| *t == thing)?;
        if ix < 4 && p.stock[ix] == 0 { return None; }
        let rel = self.rel_of(v, PLAYER);
        if self.player.outcast && rel.affinity < 40 { return None; }
        let value = reg.props(thing).get(Prop::Value).max(1) as u32;
        let food = reg.props(thing).get(Prop::Edible) > 0;
        // Scarcity: 1.5 at an empty larder down to 0.5 at four days of food. Only food follows the larder.
        let days4 = if food { (self.ledger.food() * 100 / (self.population() * 2).max(1)).min(400) } else { 200 };
        let scarcity = (150 - days4 as i32 / 4).clamp(50, 150) as u32;
        let liking = (400 - rel.affinity as i32).max(200) as u32;
        let greed = 400 + p.traits[GREEDY] as u32;
        let belief = self.belief_mult(v, Term::of_thing(thing))?;
        // In hundredths of a value unit.
        let mut price = value as u64 * scarcity as u64 * liking as u64 * greed as u64 * belief as u64 / 16_000_000;
        // The TradePrice dial is applied by the sim on top of this.
        price = price * if job.dealer { 130 } else { 100 } / 100;
        if self.player.outcast { price *= 2; }
        Some(price.div_ceil(100).clamp(1, 9999) as u16)
    }
    /// What `v` credits for one of `thing` offered by the player. None = will not take it.
    pub fn offer_worth(&self, w: &dyn WorldRead, with: EntityId, thing: Thing) -> Option<u16> {
        let v = self.vid(with)?; let p = &self.people[v as usize]; let job = self.job_of(v); let reg = w.registry();
        if p.dead || p.grudge(PLAYER) || !reg.exists(thing) { return None; }
        let t = Term::of_thing(thing);
        if self.hold(v, t, &[Pred::IsCursed, Pred::IsForbidden, Pred::IsPoison], 50).is_some() { return None; }
        let value = reg.props(thing).get(Prop::Value).max(1) as u32;
        let mut pct = if job.buys.contains(&thing) { 110 } else if job.dealer { 60 } else if reg.props(thing).get(Prop::Edible) > 0 { 90 } else { 70 };
        if let Some(id) = self.hold(v, t, &[Pred::IsValuable, Pred::IsLucky, Pred::IsSacred], 30) { pct = pct * (100 + p.conf(id) as u32 * 2) / 100; }
        pct = pct * (400 + self.rel_of(v, PLAYER).affinity as i32).max(200) as u32 / 400;
        Some((value * pct / 100).clamp(1, 9999) as u16)
    }
    /// What this villager has to sell right now, with prices.
    pub fn wares(&self, v: Vid, w: &dyn WorldRead) -> Vec<(Thing, u16)> {
        self.job_of(v).sells.iter().filter_map(|t| self.price_of(v, *t, w).map(|p| (*t, p))).collect()
    }
}

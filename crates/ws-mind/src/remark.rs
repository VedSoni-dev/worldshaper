//! OWNER: story agent. What the rest of the game asks of minds beyond talk: a cry in somebody's own voice, who a person is
//! and whose, families for invented people, a life saved, a crime owned up to. Notes: docs/build/village.md.
use crate::{model::*, voice::*, MindState};
use ws_types::rng::hash2;
use ws_types::*;

/// Who somebody is, for texts and for the echo engine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About { pub key: Sym, pub name: String, pub job: Sym, pub age: u8, pub bold: u8, pub secret: String, /** (who, affinity, what they are to this person, owed to them) */ pub ties: Vec<(Sym, i8, Sym, i16)> }

impl MindState {
    /// An unprompted line from content/speech (`act`, `why`) over somebody's head, in their voice. False = they had nothing (new) to say.
    pub fn cry(&mut self, who: EntityId, act: &str, why: &str, extra: &[(&str, String)], tick: u64, ops: &mut Vec<Op>) -> bool {
        let Some(v) = self.vid(who) else { return false }; if self.people[v as usize].dead { return false; }
        self.people[v as usize].bark_cd = 0; self.exclaim(v, act, why, &Slots { extra, to: NOBODY, ..Default::default() }, tick, ops)
    }
    pub fn about(&self, id: EntityId) -> Option<About> {
        let p = &self.people[self.vid(id)? as usize];
        let secret = if !p.secret_text.is_empty() { p.secret_text.clone() } else { self.secret_of(p).map(|s| s.0.confess.split(['.', '?', '!']).next().unwrap_or("").trim().to_string()).unwrap_or_default() };
        let ties = p.rel.iter().filter(|r| r.other < PLAYER && (r.tie.is_some() || r.debt != 0 || r.affinity.unsigned_abs() >= 25)).filter_map(|r| Some((self.people.get(r.other as usize)?.key, r.affinity, r.tie, r.debt))).collect();
        Some(About { key: p.key, name: p.name.clone(), job: p.job, age: p.age, bold: p.traits[BOLD], secret, ties })
    }
    /// The player kept this one from dying.
    pub fn owes_life(&mut self, who: EntityId) {
        let Some(v) = self.vid(who) else { return }; let now = self.now;
        self.remember(v, Memory { tick: now, kind: MemKind::Helped, who: Term::YOU, what: Term::NONE, weight: 100, valence: 80, src: NOBODY, ..Default::default() });
        self.affect(v, PLAYER, 45, 40, -30);
        let kin: Vec<Vid> = self.people[v as usize].rel.iter().filter(|r| r.other < PLAYER && r.affinity >= 40).map(|r| r.other).collect();
        for o in kin { self.affect(o, PLAYER, 20, 15, -10); }
    }
    /// The player owned up, to this listener, to the newest death that was their doing. Clears whoever stood accused. Returns the dead one.
    pub fn confess(&mut self, listener: EntityId, tick: u64, ops: &mut Vec<Op>) -> Option<EntityId> {
        let v = self.vid(listener)?; let h = self.echo.holes.iter().rev().find(|h| h.by == PLAYER)?.clone();
        if self.rel_of(v, PLAYER).owned && self.echo.trials.iter().all(|t| t.victim != h.who || !matches!(t.state, crate::echo::TrialState::Called | crate::echo::TrialState::Guilty)) { return None; }
        self.owned_up(v, h.who, tick, ops);
        let c = Claim::new(Term::YOU, Pred::Killed).about(self.vid_term(h.who)); let now = self.now; let id = self.claim_id(c, v, now, NO_CLAIM, false);
        if id != NO_CLAIM { self.set_conf(v, id, 100, v); self.people[v as usize].eager = id; self.recount(id); }
        Some(self.people[h.who as usize].id)
    }
    /// Relations between people who all exist by now (settlers arrive one after another, so `add` cannot resolve them).
    pub fn tie(&mut self, rows: &[(EntityId, Vec<(Sym, i8, String)>)]) {
        for (id, rels) in rows {
            let Some(v) = self.vid(*id) else { continue };
            for (other, aff, note) in rels.iter().take(12) {
                let Some(o) = self.vid_of_key(*other).filter(|o| *o != v) else { continue };
                let mut words = note.split_whitespace(); let mut tie = Sym::NONE; let mut debt = 0i16;
                while let Some(x) = words.next() { if x == "debt" { debt = words.next().and_then(|n| n.parse().ok()).unwrap_or(0); } else { tie = Sym::slug(x); } }
                let flags = match tie.as_str() { "wife" | "husband" => R_SPOUSE | R_KIN, "sister" | "brother" | "mother" | "father" | "son" | "daughter" | "grandchild" | "grandmother" | "grandfather" => R_KIN, "friend" => R_FRIEND, "rival" => R_RIVAL, "mentor" | "apprentice" => R_MENTOR, _ => 0 };
                let r = self.rel_mut(v, o); r.affinity = (*aff).clamp(-100, 100); r.trust = (r.trust as i32 + *aff as i32 / 4).clamp(0, 100) as u8; r.tie = tie; r.debt = debt; r.flags |= flags;
            }
        }
    }
    /// Make households out of invented people: one surname and real ties under each roof, brothers and sisters across the
    /// square, a friend, a quarrel, a debt, somebody who taught somebody. `house[i]` = which house person i sleeps in.
    pub fn families(seed: u64, people: &mut [AuthoredVillager], house: &[u32]) {
        let n = people.len().min(house.len()); let h = |i: usize, salt: u64| hash2(hash2(seed, salt), i as u64);
        let woman: Vec<bool> = (0..n).map(|i| h(i, 0x67) & 1 == 0).collect();
        let mut rels: Vec<Vec<(usize, i8, &'static str)>> = vec![Vec::new(); n]; let aff = |i: usize, j: usize, base: i8| base + (h(i.min(j), j.max(i) as u64) % 25) as i8;
        let both = |rels: &mut Vec<Vec<(usize, i8, &'static str)>>, a: usize, b: usize, x: i8, is_b: &'static str, is_a: &'static str| { rels[a].push((b, x, is_b)); rels[b].push((a, x, is_a)); };
        let mut roofs: Vec<u32> = house[..n].to_vec(); roofs.sort(); roofs.dedup();
        let mut heads = Vec::new();
        for r in &roofs {
            let m: Vec<usize> = (0..n).filter(|i| house[*i] == *r).collect(); let head = m[0]; heads.push(head);
            let sur = people[head].name.split(' ').next_back().unwrap_or("").to_string();
            for &i in &m { let first = people[i].name.split(' ').next().unwrap_or("").to_string(); people[i].name = format!("{first} {sur}"); }
            let grown = |p: &AuthoredVillager| p.age.clamp(26, 60); people[head].age = grown(&people[head]);
            for (k, &i) in m.iter().enumerate().skip(1) {
                let age = people[head].age; let (mi, mh) = (woman[i], woman[head]);
                match k {
                    // the second is a partner, a brother or sister, or a parent grown old in the corner
                    1 if h(i, 1) % 5 < 3 => { people[i].age = (age as i32 + (h(i, 2) % 9) as i32 - 4).clamp(24, 66) as u8; both(&mut rels, head, i, aff(head, i, 55), if mi { "wife" } else { "husband" }, if mh { "wife" } else { "husband" }); }
                    1 if h(i, 1) % 5 == 3 => { people[i].age = (age as i32 + (h(i, 2) % 13) as i32 - 6).clamp(18, 66) as u8; both(&mut rels, head, i, aff(head, i, 45), if mi { "sister" } else { "brother" }, if mh { "sister" } else { "brother" }); }
                    1 => { people[i].age = (age as u32 + 24).min(82) as u8; both(&mut rels, head, i, aff(head, i, 50), if mi { "mother" } else { "father" }, if mh { "daughter" } else { "son" }); }
                    // then children: the first may be small
                    _ => {
                        let small = k == 2 || h(i, 3) & 1 == 0; people[i].age = if small { 7 + (h(i, 4) % 6) as u8 } else { (age - 20).max(14) };
                        if small && people[i].job.as_str() != "elder" { people[i].job = Sym::new("child"); people[i].look.height_pct = 62 + (h(i, 5) % 10) as u8; people[i].look.beard = 0; }
                        both(&mut rels, head, i, aff(head, i, 65), if mi { "daughter" } else { "son" }, if mh { "mother" } else { "father" });
                        let second = m[1]; if rels[head].iter().any(|r| r.0 == second && matches!(r.2, "wife" | "husband")) { let x = aff(second, i, 65); rels[second].push((i, x, if mi { "daughter" } else { "son" })); rels[i].push((second, x, if woman[second] { "mother" } else { "father" })); }
                        for &s in &m[2..k] { let x = aff(s, i, 40); rels[s].push((i, x, if mi { "sister" } else { "brother" })); rels[i].push((s, x, if woman[s] { "sister" } else { "brother" })); }
                    }
                }
            }
        }
        // across the square
        let known = |rels: &Vec<Vec<(usize, i8, &str)>>, a: usize, b: usize| a == b || rels[a].iter().any(|r| r.0 == b);
        for w in heads.windows(2) { let (a, b) = (w[0], w[1]); if h(a, 6) % 5 < 2 && !known(&rels, a, b) { let x = aff(a, b, 40); rels[a].push((b, x, if woman[b] { "sister" } else { "brother" })); rels[b].push((a, x, if woman[a] { "sister" } else { "brother" })); } }
        for i in 0..n {
            if people[i].job.as_str() == "child" { continue; }
            for (salt, base, a_is, b_is) in [(7u64, 30i8, "friend", "friend"), (8, -40, "rival", "rival")] {
                if salt == 8 && h(i, 9) % 5 >= 2 { continue; }
                let start = h(i, salt) as usize % n; let Some(j) = (0..n).map(|k| (start + k) % n).find(|j| !known(&rels, i, *j) && people[*j].job.as_str() != "child" && house[i] != house[*j]) else { continue };
                let x = aff(i, j, base); rels[i].push((j, x, a_is)); rels[j].push((i, x, b_is));
            }
            if h(i, 10) % 4 == 0 && let Some(j) = (0..n).find(|j| *j > i && !known(&rels, i, *j) && people[*j].job == people[i].job) { let old = people[i].age >= people[j].age; rels[i].push((j, 35, if old { "apprentice" } else { "mentor" })); rels[j].push((i, 35, if old { "mentor" } else { "apprentice" })); }
        }
        let keys: Vec<Sym> = people.iter().map(|p| p.key).collect();
        for (i, r) in rels.into_iter().enumerate() {
            people[i].relations = r.into_iter().take(9).map(|(j, a, t)| { let p = h(i.min(j), 12 + i.max(j) as u64); let owes = (p.is_multiple_of(3) && a < 60) as i32 * (5 + (p >> 8) as i32 % 40).abs(); (keys[j], a, if owes > 0 { format!("{t} debt {}", if i < j { owes } else { -owes }) } else { t.to_string() }) }).collect();
        }
    }
}

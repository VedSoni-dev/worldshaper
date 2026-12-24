//! Customs: the law a village makes of a belief that no shipped template is about. One built-in template per predicate, affirmed
//! and denied, keyed `custom.<predicate>`, so the law for "is_lucky:well" is `custom.is_lucky.well` (the key ws-mind uses to let it go).
//! A custom changes the thing itself when the thing exists in the world (property changes), and the village's mood about it otherwise
//! (one dial). Either way something real changes once half the village holds the belief.
use crate::deeds::Syms;
use crate::state::START_STRENGTH;
use ws_types::*;

struct Custom { pred: &'static str, name: &'static str, does: &'static str, icon: &'static str, group: LawGroup, mods: &'static [(Prop, Math, u8)], dial: (Dial, u32), /** how villagers act toward the thing: 0 nothing, 1 pray at dawn, 2 back away from it, 3 are glad to see it */ manner: u8 }

/// `{s}` is the subject as a noun phrase ("the moon", "wolves", "you", "jun"), `{claim}` the belief in the villagers' words, `{V}` the village.
const CUSTOMS: [Custom; 21] = [
    Custom { pred: "is_god", name: "The Worship of {s}", does: "They bow to it, build to it, and take harm to it as harm to themselves.", icon: "faith", group: LawGroup::Faith, mods: &[(Prop::Sacred, Math::Add, 40), (Prop::Charm, Math::Add, 10)], dial: (Dial::VillagerJoy, 110), manner: 1 },
    Custom { pred: "is_sacred", name: "{s} Kept Holy", does: "Nobody there will harm it, and they scold whoever does.", icon: "faith", group: LawGroup::Faith, mods: &[(Prop::Sacred, Math::Add, 30)], dial: (Dial::VillagerJoy, 106), manner: 1 },
    Custom { pred: "is_cursed", name: "The Shunning of {s}", does: "They walk around it and will not buy it.", icon: "taboo", group: LawGroup::Faith, mods: &[(Prop::Dread, Math::Add, 30)], dial: (Dial::VillagerJoy, 92), manner: 2 },
    Custom { pred: "is_lucky", name: "{s} for Luck", does: "They pay over the odds for it and keep it by the door.", icon: "faith", group: LawGroup::Faith, mods: &[(Prop::Charm, Math::Add, 30), (Prop::Value, Math::Add, 10)], dial: (Dial::VillagerJoy, 108), manner: 3 },
    Custom { pred: "is_friend", name: "The Truce with {s}", does: "Nobody there runs from it or raises a hand to it, and food is left out at dusk.", icon: "truce", group: LawGroup::Folk, mods: &[(Prop::Aggressive, Math::Sub, 15), (Prop::Tameable, Math::Add, 15)], dial: (Dial::VillagerJoy, 104), manner: 3 },
    Custom { pred: "is_enemy", name: "The Ward against {s}", does: "The bold ones keep watch at dusk and nobody turns their back on it.", icon: "ward", group: LawGroup::Folk, mods: &[(Prop::Dread, Math::Add, 20), (Prop::Fearful, Math::Sub, 10)], dial: (Dial::VillagerJoy, 94), manner: 2 },
    Custom { pred: "is_dangerous", name: "The Fear of {s}", does: "They run at the sight of it and warn each other.", icon: "ward", group: LawGroup::Folk, mods: &[(Prop::Dread, Math::Add, 25)], dial: (Dial::VillagerJoy, 94), manner: 2 },
    Custom { pred: "is_safe", name: "No Fear of {s}", does: "Nobody there runs from it any more.", icon: "truce", group: LawGroup::Folk, mods: &[(Prop::Dread, Math::Sub, 20)], dial: (Dial::VillagerJoy, 104), manner: 3 },
    Custom { pred: "is_food", name: "{s} on the Table", does: "It goes in the pot.", icon: "diet", group: LawGroup::Folk, mods: &[(Prop::Edible, Math::Add, 20)], dial: (Dial::HungerRate, 92), manner: 0 },
    Custom { pred: "is_poison", name: "{s} off the Table", does: "Nobody there will eat it or sell it for more than a laugh.", icon: "diet", group: LawGroup::Folk, mods: &[(Prop::Edible, Math::Sub, 20), (Prop::Dread, Math::Add, 10)], dial: (Dial::VillagerJoy, 98), manner: 2 },
    Custom { pred: "is_valuable", name: "{s} as Coin", does: "They take it in trade above its worth and the trader hoards it.", icon: "coin", group: LawGroup::Folk, mods: &[(Prop::Value, Math::Add, 30)], dial: (Dial::TradePrice, 110), manner: 0 },
    Custom { pred: "is_forbidden", name: "The Ban on {s}", does: "They refuse it, and think less of anyone seen at it.", icon: "ban", group: LawGroup::Faith, mods: &[(Prop::Sacred, Math::Add, 15), (Prop::Dread, Math::Add, 10)], dial: (Dial::VillagerJoy, 98), manner: 2 },
    Custom { pred: "is_wise", name: "The Word of {s}", does: "What that one says is taken as said.", icon: "speech", group: LawGroup::Folk, mods: &[], dial: (Dial::GossipSpeed, 120), manner: 0 },
    Custom { pred: "causes", name: "The Rite of {s}", does: "When they want the one, they do the other, all together, at the gathering.", icon: "ritual", group: LawGroup::Faith, mods: &[], dial: (Dial::VillagerJoy, 104), manner: 1 },
    Custom { pred: "stole", name: "{s} Cast Out", does: "No trade for that one, and no bed indoors.", icon: "outcast", group: LawGroup::Folk, mods: &[], dial: (Dial::TradePrice, 120), manner: 0 },
    Custom { pred: "killed", name: "{s} Cast Out", does: "No trade for that one, and no bed indoors.", icon: "outcast", group: LawGroup::Folk, mods: &[], dial: (Dial::TradePrice, 124), manner: 0 },
    Custom { pred: "lied", name: "{s} Not Believed", does: "That one's word buys nothing there.", icon: "outcast", group: LawGroup::Folk, mods: &[], dial: (Dial::GossipSpeed, 80), manner: 0 },
    Custom { pred: "helped", name: "Thanks to {s}", does: "That one eats free.", icon: "truce", group: LawGroup::Folk, mods: &[], dial: (Dial::VillagerJoy, 108), manner: 3 },
    Custom { pred: "owns", name: "{s} by Right", does: "Nobody there disputes it.", icon: "coin", group: LawGroup::Folk, mods: &[], dial: (Dial::VillagerJoy, 102), manner: 0 },
    Custom { pred: "loves", name: "{s} Spoken For", does: "Everybody knows and nobody says it to their face.", icon: "speech", group: LawGroup::Folk, mods: &[], dial: (Dial::GossipSpeed, 110), manner: 0 },
    // Any predicate this table does not know.
    Custom { pred: "any", name: "{V} Holds: {Q}", does: "It has been said so often that it has started to be slightly true.", icon: "speech", group: LawGroup::Faith, mods: &[], dial: (Dial::VillagerJoy, 102), manner: 0 },
];

pub fn templates(sy: &Syms) -> Vec<LawTemplate> {
    let villagers = Sel::kind(Kinds::VILLAGER);
    let it = Sel::key(sy.bind);
    let mut out = Vec::new();
    for c in &CUSTOMS {
        for neg in [false, true] {
            if neg && c.pred == "any" { continue; }
            let pred = if neg { format!("not_{}", c.pred) } else { c.pred.to_string() };
            let (Some(key), Some(pred)) = (Sym::try_new(&format!("custom.{pred}")), Sym::try_new(&pred)) else { continue };
            let (name, text) = if neg { ("No Such Thing: {Q}".to_string(), "{V} holds that {claim}, and has stopped behaving as if it were otherwise.".to_string()) } else { (c.name.to_string(), format!("{{V}} holds that {{claim}}. {}", c.does)) };
            let mods = if neg { vec![] } else { c.mods.iter().map(|&(prop, op, v)| PropMod { sel: it.clone(), prop, op, v }).collect() };
            let dials = vec![DialMod { dial: c.dial.0, v: validate::clamp_dial(c.dial.0, if neg { 200u32.saturating_sub(c.dial.1) } else { c.dial.1 }) }];
            let rule = |on: Trigger, effects: &[Effect], chance: u16, cooldown: u16| LawRule { host: villagers.clone(), rule: Rule { chance, cooldown, ..Rule::new(on, &[], effects) } };
            let rules = match if neg { 0 } else { c.manner } {
                1 => vec![rule(Trigger::DayPhase(Phase::Dawn), &[Effect::Goal { who: ws_types::Who::Me, goal: GoalKind::Worship, toward: ws_types::Who::Target, dur: 300 }, Effect::Feel { at: Where::Here, mood: Mood::Awe, delta: 5 }], 3000, 0)],
                2 => vec![rule(Trigger::Sees { what: it.clone() }, &[Effect::Goal { who: ws_types::Who::Me, goal: GoalKind::Flee, toward: ws_types::Who::Other, dur: 200 }, Effect::Feel { at: Where::Here, mood: Mood::Fear, delta: 5 }], 6000, 600)],
                3 => vec![rule(Trigger::Sees { what: it.clone() }, &[Effect::Feel { at: Where::Here, mood: Mood::Joy, delta: 4 }], 5000, 1200)],
                _ => vec![],
            };
            out.push(LawTemplate {
                law: Law { key, name, text, icon: Sym::new(c.icon), tags: vec![Sym::new("belief"), pred], rules, mods, dials, strength: START_STRENGTH, ..Law::default() },
                tier: Tier::Minor, wild: 1, group: c.group, aspect: sy.creed, feeds: vec![Feed { src: FeedSrc::Belief(pred), sel: Sel::default(), pts_pct: 100 }], gates: vec![],
                omen: "half of {V} now says that {q}, and has started acting like it".into(), omen_rules: vec![], murmur: "{Q}. Everybody says so, so I suppose it must be.".into(), next: Sym::NONE,
            });
        }
    }
    out
}

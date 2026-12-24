//! What a local would call it: a few words with an opinion, picked by what the thing does and what kind of thing it is.
//! Data: ws-content/content/naming/*.ron. Used for things described in words and for laws; fusions keep their compounds.
use crate::{acts::Act, naming};
use serde::Deserialize;
use std::sync::OnceLock;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum Of { #[default] Beast, Arm, Tool, Wear, Food, Trinket, Block, Spell, Law }
#[derive(Clone, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Wit { /** an act, or a property with "-" for little of it */ pub on: String, pub of: Of, pub n: String }
pub fn table() -> &'static (Vec<Wit>, Vec<String>) {
    static T: OnceLock<(Vec<Wit>, Vec<String>)> = OnceLock::new();
    T.get_or_init(|| { let mut e = Vec::new(); let v: Vec<Wit> = ws_content::load_folder("naming", &mut e);
        for w in &v { for n in w.n.split('|') { if n.len() < 3 || n.len() > 24 || !naming::clean_word(&n.to_lowercase()) || !n.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '\'' | '-' | '{' | '}' | '*')) { e.push(format!("name {n:?} for {} does not fit", w.on)); } } }
        (v, e) })
}
pub fn category(c: &Creation) -> Option<Of> {
    Some(match c { Creation::Species(_) => Of::Beast, Creation::Block(_) => Of::Block, Creation::Spell(_) => Of::Spell, Creation::Building(_) => return None,
        Creation::Item(d) => match d.role { ItemRole::Weapon | ItemRole::Bow | ItemRole::Ammo => Of::Arm, ItemRole::Tool => Of::Tool, ItemRole::Armor | ItemRole::Shield => Of::Wear, ItemRole::Food => Of::Food, _ => Of::Trinket } })
}
fn key(a: Act) -> String { match a { Act::Mod(p, v) => format!("{p:?}{}", if v < 0 { "-" } else { "" }), a => format!("{a:?}") } }
/// Names for the first thing on the list anyone has a word for, in an order the seed decides.
fn words(of: Of, on: &[Act], seed: u64) -> Vec<&'static str> {
    for a in on { let k = key(*a); if let Some(w) = table().0.iter().find(|w| w.of == of && w.on == k) { let v: Vec<&str> = w.n.split('|').collect(); let s = seed as usize % v.len(); return (0..v.len()).map(|i| v[(i + s) % v.len()]).collect(); } }
    Vec::new()
}
/// `noun` is the animal ("Lamb", "Glasswolf"); other things go by the name alone. None = nobody has a word for it.
pub fn name(of: Of, on: &[Act], noun: &str, seed: u64, taken: &dyn Fn(&str) -> bool) -> Option<String> {
    let fit = |w: &str| if of == Of::Beast { if let Some(x) = w.strip_suffix('*') { x.to_string() } else { format!("{w} {noun}") } } else { w.to_string() };
    let v: Vec<String> = words(of, on, seed).into_iter().map(fit).filter(|n| n.len() <= 26).collect();
    v.iter().find(|n| !taken(n)).cloned().or_else(|| v.first().map(|n| if of == Of::Beast { n.clone() } else { format!("{n} {noun}") }).filter(|n| n.len() <= 26))
}
/// A title for a law about `who` ("Wolves").
pub fn law(on: &[Act], who: &str, seed: u64) -> Option<String> { words(Of::Law, on, seed).into_iter().map(|w| w.replace("{n}", who)).find(|n| n.len() <= 40) }

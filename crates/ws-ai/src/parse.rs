//! Strict reading of model output into ws-types data. Nothing here panics on any input.
//! A field that fails its check is dropped and the draft's value kept; a reply that is not the expected object is refused whole.
//! The simulation validates the result again against its registry, like any import.
use crate::prompt::{world_base, PERSONA_LEN};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;
use ws_types::{limits as l, text::clean, *};

/// fusion.md 7: the reply object is at most 4 KB.
pub(crate) const REPLY_MAX: usize = 4096;
/// What an agent may say in total, object and chatter together.
const TEXT_MAX_AROUND: usize = 64 * 1024;
pub(crate) const PROPS_MAX: usize = 12;
pub(crate) const PROP_DRIFT: u8 = 20;
pub(crate) const NEW_RULES_MAX: usize = 2;
const RULE_JSON_MAX: usize = 1200;
const RULE_STRINGS_MAX: usize = 40;
pub(crate) const LORE_MAX: usize = 140;
pub(crate) const SAY_MAX: usize = 200;
pub(crate) const TITLE_MAX: usize = l::NAME_LEN;
pub(crate) const TEXT_MAX: usize = l::LORE_LEN;
pub(crate) const TRUTH_MAX: usize = 200;
const CHROMA_MAX: i32 = 190;

pub(crate) fn request_id(r: &AiRequest) -> u32 {
    match r { AiRequest::Enrich { id, .. } | AiRequest::Dialogue { id, .. } | AiRequest::Flavor { id, .. } | AiRequest::WorldFromWords { id, .. } => *id }
}

/// Agents and plain chat servers talk around their answer: a greeting, a code fence, thinking in tags. The first complete
/// JSON object in the text is taken and everything else is thrown away; the object itself gets no leniency at all.
pub(crate) fn first_object(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(start) = bytes[from..].iter().position(|b| *b == b'{').map(|i| i + from) {
        let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
        for (i, b) in bytes[start..].iter().enumerate() {
            if in_string { if escaped { escaped = false; } else if *b == b'\\' { escaped = true; } else if *b == b'"' { in_string = false; } continue; }
            match b { b'"' => in_string = true, b'{' => depth += 1, b'}' => { depth -= 1; if depth == 0 { return Some(&text[start..=start + i]); } } _ => {} }
        }
        from = start + 1;
    }
    None
}

pub(crate) fn parse(req: &AiRequest, text: &str) -> Option<AiReply> {
    if text.len() > TEXT_MAX_AROUND { return None; }
    let text = first_object(text)?;
    if text.len() > REPLY_MAX { return None; }
    match req {
        AiRequest::Enrich { id, draft, .. } => Some(AiReply::Enriched { id: *id, creation: enrich(text, draft)? }),
        AiRequest::Dialogue { id, villager, .. } => Some(AiReply::Dialogue { id: *id, villager: *villager, line: dialogue(text)? }),
        AiRequest::Flavor { id, entry, title, text: was } => { let (t, x) = flavor(text, title, was)?; Some(AiReply::Flavor { id: *id, entry: *entry, title: t, text: x }) }
        AiRequest::WorldFromWords { id, words } => { let s = world(text, &world_base(&clean(words, l::DESCRIBE_LEN)))?; Some(AiReply::World { id: *id, truth: s.strange_truth.clone(), settings: Box::new(s) }) }
    }
}

/// The reply must be one JSON object. (Serde alone would also accept an array as a struct.)
pub(crate) fn object<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    let v: Value = serde_json::from_str(text).ok()?;
    if !v.is_object() { return None; }
    serde_json::from_value(v).ok()
}

// ---------- text ----------

const BLOCKED: &[&str] = &["fuck", "shit", "cunt", "bitch", "nigg", "fagg", "rapist", "nazi", "hitler", "porn", "penis", "vagina", "whore", "slut", "retard"];
fn blocked(s: &str) -> bool {
    let flat: String = s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect();
    BLOCKED.iter().any(|w| flat.contains(w))
}
fn has_link(s: &str) -> bool { let s = s.to_ascii_lowercase(); s.contains("http:") || s.contains("https:") || s.contains("www.") || s.contains("://") }

/// One line of display text, or None. `strict` refuses any control character instead of treating line breaks as spaces.
pub(crate) fn line(raw: &str, max: usize, strict: bool) -> Option<String> {
    let raw = raw.trim();
    if raw.chars().any(|c| c.is_control() && (strict || !c.is_whitespace())) { return None; }
    let s = clean(raw, max + 1);
    if s.is_empty() || s.chars().count() > max || has_link(&s) || blocked(&s) { return None; }
    Some(s)
}

/// `^[A-Za-z][A-Za-z '-]{2,23}$`, no doubled or trailing separators.
pub(crate) fn name_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (3..=24).contains(&b.len()) && b[0].is_ascii_alphabetic() && b[b.len() - 1].is_ascii_alphabetic()
        && b.iter().all(|c| c.is_ascii_alphabetic() || matches!(c, b' ' | b'\'' | b'-'))
        && !b.windows(2).any(|w| !w[0].is_ascii_alphabetic() && !w[1].is_ascii_alphabetic())
        && !blocked(s)
}

fn numbers(s: &str) -> Vec<&str> { s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect() }

pub(crate) fn named<T: Copy + std::fmt::Debug>(all: &[T], label: fn(T) -> &'static str, s: &str) -> Option<T> {
    let s = s.trim();
    if s.is_empty() || s.len() > 32 { return None; }
    all.iter().copied().find(|v| format!("{v:?}").eq_ignore_ascii_case(s) || label(*v).eq_ignore_ascii_case(s))
}

// ---------- enrich ----------

#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct EnrichOut { #[serde(default = "one")] v: i64, name: String, lore: String, look: LookOut, props: Vec<PropOut>, #[serde(default)] rules: Vec<Value> }
fn one() -> i64 { 1 }
fn keep() -> i64 { -1 }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct LookOut { base: String, accent: String, #[serde(default)] pattern: String, #[serde(default = "keep")] contrast: i64 }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct PropOut { prop: String, value: i64 }

pub(crate) fn colour(s: &str) -> Option<u32> {
    let hex = s.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let v = u32::from_str_radix(hex, 16).ok()?;
    // Keep the brightest channel and lift the others, so nothing reads as neon in a gouache world.
    let ch = [(v >> 16) as i32 & 255, (v >> 8) as i32 & 255, v as i32 & 255];
    let (hi, lo) = (ch.iter().copied().max()?, ch.iter().copied().min()?);
    let spread = hi - lo;
    let fix = |c: i32| (if spread > CHROMA_MAX { hi - (hi - c) * CHROMA_MAX / spread } else { c }) as u32;
    Some(fix(ch[0]) << 16 | fix(ch[1]) << 8 | fix(ch[2]))
}

fn is_key(s: &str) -> bool { !s.is_empty() && s.len() <= sym::MAX_KEY_LEN && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'.')) }
fn strings(v: &Value, out: &mut Vec<String>) {
    match v { Value::String(s) => out.push(s.clone()), Value::Array(a) => a.iter().for_each(|x| strings(x, out)), Value::Object(o) => o.values().for_each(|x| strings(x, out)), _ => {} }
}
/// Every content key the draft already mentions. New rules may point at these and nothing else.
fn deps(draft: &Creation) -> HashSet<String> {
    let mut all = Vec::new();
    strings(&serde_json::to_value(draft).unwrap_or(Value::Null), &mut all);
    all.into_iter().filter(|s| is_key(s)).collect()
}

pub(crate) fn rule(v: &Value, deps: &HashSet<String>) -> Option<Rule> {
    // The model writes each rule as a JSON string; a plain object is accepted too.
    let parsed;
    let v = match v { Value::String(s) if s.len() <= RULE_JSON_MAX => { parsed = serde_json::from_str::<Value>(s).ok()?; &parsed } Value::Object(_) => v, _ => return None };
    if !v.is_object() || v.to_string().len() > RULE_JSON_MAX { return None; }
    // Interned keys are never freed, so the amount of text a rule may carry is bounded before it is read.
    let mut found = Vec::new();
    strings(v, &mut found);
    if found.len() > RULE_STRINGS_MAX { return None; }
    let mut r: Rule = serde_json::from_value(v.clone()).ok()?;
    if r.effects.is_empty() || r.effects.len() > 3 || r.conds.len() > 3 || r.chance == 0 { return None; }
    if matches!(r.on, Trigger::Counter { .. } | Trigger::Signal(_) | Trigger::Spoken { .. }) { return None; }
    if r.conds.iter().any(|c| matches!(c.c, Cond::Counter { .. })) { return None; }
    let known = |k: &Sym| deps.contains(k.as_str());
    for e in &mut r.effects {
        let ok = match e {
            Effect::SetBlock { to: BlockRef::Id(k), .. } => known(k),
            Effect::Spread { to, count, .. } => { *count = (*count).clamp(1, l::SPREAD_COUNT); match to { BlockRef::Id(k) => known(k), _ => true } }
            Effect::Spawn { what, count, r, .. } => { *count = (*count).clamp(1, l::SPAWN_COUNT); *r = (*r).clamp(1, l::EFFECT_RADIUS); match what { SpawnRef::Species(k) => known(k), SpawnRef::Same => true } }
            Effect::Transform { into, .. } => known(into),
            Effect::Drop { item, count } => { *count = (*count).clamp(1, l::DROP_COUNT); known(item) }
            Effect::Explode { r, power } => { *r = (*r).clamp(1, l::EFFECT_RADIUS); *power = (*power).min(100); true }
            Effect::Damage { amount, .. } | Effect::Heal { amount, .. } => { *amount = (*amount).min(60); true }
            Effect::Teach { .. } | Effect::Count { .. } | Effect::Weather { .. } | Effect::Emit { .. } | Effect::Record { .. } | Effect::Say { .. } | Effect::Remember { .. } => false,
            _ => true,
        };
        if !ok { return None; }
    }
    r.id = Sym::NONE;
    r.chance = r.chance.min(10_000);
    r.cooldown = r.cooldown.max(l::MIN_EVERY);
    r.budget = Budget::default();
    Some(r)
}

fn enrich(text: &str, draft: &Creation) -> Option<Creation> {
    let out: EnrichOut = object(text)?;
    if out.v != 1 { return None; }
    let mut c = draft.clone();
    let deps = deps(draft);
    let new_name = Some(out.name.trim()).filter(|n| name_ok(n)).map(str::to_owned);
    let new_lore = line(&out.lore, LORE_MAX, false);
    let base = colour(&out.look.base); let accent = colour(&out.look.accent);
    let pattern = named(Pattern::ALL, Pattern::label, &out.look.pattern);
    let contrast = u8::try_from(out.look.contrast).ok().filter(|v| *v <= 100);
    // More than twelve properties is not a nudge: the whole field is dropped.
    let nudges: Vec<(Prop, u8)> = if out.props.len() > PROPS_MAX { Vec::new() } else {
        out.props.iter().filter_map(|p| Some((Prop::from_name(p.prop.trim())?, u8::try_from(p.value).ok().filter(|v| *v <= 100)?))).collect() };
    let new_rules: Vec<Rule> = out.rules.iter().take(NEW_RULES_MAX).filter_map(|v| rule(v, &deps)).collect();

    let nudge = |props: &mut Props| for &(p, v) in &nudges { let was = props.get(p); props.set(p, v.clamp(was.saturating_sub(PROP_DRIFT), was.saturating_add(PROP_DRIFT).min(100))); };
    let add = |rules: &mut Vec<Rule>| for r in &new_rules { if rules.len() < l::RULES_PER_DEF && !rules.contains(r) { rules.push(r.clone()); } };
    let paint = |look: &mut Look| {
        look.base = base.unwrap_or(look.base);
        look.accent = accent.unwrap_or(look.accent);
        look.pattern = pattern.unwrap_or(look.pattern);
        look.contrast = contrast.unwrap_or(look.contrast);
    };
    let (name, lore) = match &mut c {
        Creation::Block(d) => { nudge(&mut d.props); add(&mut d.rules); paint(&mut d.look); (&mut d.name, Some(&mut d.lore)) }
        Creation::Item(d) => { nudge(&mut d.props); add(&mut d.rules); paint(&mut d.look); (&mut d.name, Some(&mut d.lore)) }
        Creation::Species(d) => { nudge(&mut d.props); add(&mut d.rules); paint(&mut d.look); (&mut d.name, Some(&mut d.lore)) }
        Creation::Spell(d) => { nudge(&mut d.props); add(&mut d.rules); if let Some(v) = base { d.color = v; } (&mut d.name, Some(&mut d.lore)) }
        Creation::Building(d) => (&mut d.name, None),
    };
    if let Some(n) = new_name { *name = n; }
    if let (Some(lore), Some(x)) = (lore, new_lore) { *lore = x; }
    Some(c)
}

// ---------- dialogue ----------

#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct SayOut { say: String }

fn dialogue(text: &str) -> Option<String> {
    let out: SayOut = object(text)?;
    if out.say.len() > PERSONA_LEN * 4 { return None; }
    let say = out.say.trim();
    // A line the model wrapped in quotes is still just the line.
    let say = say.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(say);
    line(say, SAY_MAX, true)
}

// ---------- flavor ----------

#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct FlavorOut { title: String, text: String }

/// The two lines of a history entry, each clean and within its length, with nothing else checked.
pub(crate) fn flavor_fields(reply: &str) -> Option<(String, String)> {
    let text = first_object(reply)?;
    let out: FlavorOut = object(text)?;
    Some((line(&out.title, TITLE_MAX, false)?, line(&out.text, TEXT_MAX, false)?))
}

fn flavor(reply: &str, title_was: &str, text_was: &str) -> Option<(String, String)> {
    let out: FlavorOut = object(reply)?;
    let title = line(&out.title, TITLE_MAX, false)?;
    let text = line(&out.text, TEXT_MAX, false)?;
    // The book states real numbers. A rewrite that loses one is not a rewrite of this entry.
    let kept = numbers(&text); let kept_title = numbers(&title);
    if !numbers(text_was).iter().all(|n| kept.contains(n)) { return None; }
    if !numbers(title_was).iter().all(|n| kept.contains(n) || kept_title.contains(n)) { return None; }
    Some((title, text))
}

// ---------- world ----------

#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct WorldOut {
    size: String, terrain: String, biomes: String, difficulty: String, weather: String, director: String,
    sea_level: i64, gravity_pct: i64, day_minutes: i64, seasons: bool, season_days: i64, creature_pct: i64, villager_count: i64,
    emotion_pct: i64, magic_pct: i64, change_speed_pct: i64, change_wildness_pct: i64, truth: String,
}

#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct TruthOut { truth: String }

fn world(text: &str, base: &WorldSettings) -> Option<WorldSettings> {
    let mut s = base.clone();
    // A small local model is only asked for the truth; the settings stay the game's own.
    if let Some(only) = object::<TruthOut>(text) {
        s.strange_truth = line(&only.truth, TRUTH_MAX, false)?;
        s.sanitize();
        return Some(s);
    }
    let out: WorldOut = object(text)?;
    if let Some(v) = named(WorldSize::ALL, WorldSize::label, &out.size) { s.size = v; }
    if let Some(v) = named(TerrainStyle::ALL, TerrainStyle::label, &out.terrain) { s.terrain = v; }
    if let Some(v) = named(BiomeMix::ALL, BiomeMix::label, &out.biomes) { s.biomes = v; }
    if let Some(v) = named(Difficulty::ALL, Difficulty::label, &out.difficulty) { s.difficulty = v; }
    if let Some(v) = named(WeatherMode::ALL, WeatherMode::label, &out.weather) { s.weather = v; }
    if let Some(v) = named(DirectorKind::ALL, DirectorKind::label, &out.director) { s.director = v; }
    // Out-of-range numbers keep the draft's value; in-range ones are still clamped by `sanitize`.
    let num = |v: i64, to: &mut u16| if let Ok(v) = u16::try_from(v) { *to = v; };
    if let Ok(v) = u8::try_from(out.sea_level) { s.sea_level = v; }
    num(out.gravity_pct, &mut s.gravity_pct); num(out.day_minutes, &mut s.day_minutes); num(out.season_days, &mut s.season_days);
    num(out.creature_pct, &mut s.creature_pct); num(out.villager_count, &mut s.villager_count); num(out.emotion_pct, &mut s.emotion_pct);
    num(out.magic_pct, &mut s.magic_pct); num(out.change_speed_pct, &mut s.change_speed_pct); num(out.change_wildness_pct, &mut s.change_wildness_pct);
    s.seasons = out.seasons;
    if let Some(t) = line(&out.truth, TRUTH_MAX, false) { s.strange_truth = t; }
    s.sanitize();
    Some(s)
}

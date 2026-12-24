//! Every sound source in the game, checked against the synth: content keys, the keys the code plays, all species in
//! seven moods, all spells in three stages. Run with `--nocapture` to print the table.
use std::collections::BTreeMap;
use ws_audio::{Call, Offline, SpellStage, family};
use ws_types::{BodyPlan, Sym};

fn root() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf() }
fn files(dir: &std::path::Path, ext: &str, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() { let p = e.path(); if p.is_dir() { files(&p, ext, out); } else if p.extension().is_some_and(|x| x == ext) { out.push(p); } }
}
/// Quoted lowercase keys that follow `marker` in `text`.
fn keys_after(text: &str, marker: &str, out: &mut Vec<String>) {
    let mut rest = text;
    while let Some(i) = rest.find(marker) {
        rest = &rest[i + marker.len()..];
        let t = rest.trim_start();
        if let Some(t) = t.strip_prefix('"') && let Some(end) = t.find('"') { out.push(t[..end].to_string()); }
    }
}
fn peak(x: &[f32]) -> f32 { x.iter().fold(0.0, |a, b| a.max(b.abs())) }
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
/// Share of the energy below about 70 Hz (one-pole twice).
fn sub_share(x: &[f32]) -> f32 {
    let (mut a, mut b) = (0f32, 0f32); let k = 0.009;
    let low: Vec<f32> = x.chunks(2).map(|c| { a += k * (0.5 * (c[0] + c[1]) - a); b += k * (a - b); b }).collect();
    rms(&low) / (rms(x) + 1e-9)
}

#[test] fn every_key_the_game_uses_has_a_fitting_sound() {
    let mut problems = Vec::new();
    let mut table: BTreeMap<String, (usize, &'static str, String)> = BTreeMap::new();
    let mut note = |key: &str, wher: &str, want: &[&str], problems: &mut Vec<String>| {
        if key.is_empty() { return; }
        let fam = family(key);
        let e = table.entry(key.to_string()).or_insert((0, fam, wher.to_string())); e.0 += 1;
        if fam == "fallback" { problems.push(format!("{wher}: `{key}` has no sound of its own")); }
        else if !want.is_empty() && !want.contains(&fam) { problems.push(format!("{wher}: `{key}` is a {fam} sound, wanted {want:?}")); }
    };
    // content: block surfaces, creature and villager voices, rule effects
    let mut ron = Vec::new(); files(&root().join("ws-content/content"), "ron", &mut ron);
    assert!(ron.len() > 20, "content not found");
    for f in &ron {
        let text = std::fs::read_to_string(f).unwrap();
        let folder = f.parent().unwrap().file_name().unwrap().to_string_lossy().to_string();
        let name = format!("content/{folder}/{}", f.file_name().unwrap().to_string_lossy());
        let (mut sounds, mut voices) = (Vec::new(), Vec::new());
        keys_after(&text, "sound:", &mut sounds); keys_after(&text, "voice:", &mut voices);
        for k in &sounds { note(k, &name, &[], &mut problems); }
        // any key is a voice for a person (each key is its own speaker); a creature's key may colour its call or leave it to the body
        for k in &voices { if folder == "creatures" { note(k, &name, &[], &mut problems); } }
        // the surface a block is made of must be a material
        if folder == "blocks" { for line in text.lines() { if line.contains("look:") { let mut ks = Vec::new(); if let Some(i) = line.rfind("), sound:") { keys_after(&line[i..], "sound:", &mut ks); } for k in ks { note(&k, &name, &["impact"], &mut problems); } } } }
    }
    // code: what the sim and the interface play by name
    let mut rs = Vec::new();
    for c in ["ws-sim", "ws-create", "ws-law", "ws-mind", "ws-ui", "ws-app"] { files(&root().join(c).join("src"), "rs", &mut rs); }
    let (mut sim_keys, mut ui_keys) = (0, 0);
    for f in &rs {
        let text = std::fs::read_to_string(f).unwrap();
        let name = f.strip_prefix(root()).unwrap().to_string_lossy().to_string();
        for line in text.lines() {
            if line.contains(".sound(") && !name.contains("ws-ui") { let mut ks = Vec::new(); for part in line.split(".sound(").skip(1) { let part = &part[..part.find(");").unwrap_or(part.len())]; keys_after(part, "sym!(", &mut ks); } for k in ks { sim_keys += 1; note(&k, &name, &[], &mut problems); } }
            if name.contains("ws-ui") { let mut ks = Vec::new(); keys_after(line, ".sound(", &mut ks); for k in ks { ui_keys += 1; note(&k, &name, &["interface", "spell"], &mut problems); } }
        }
    }
    assert!(sim_keys > 30 && ui_keys > 10, "source scan found {sim_keys} sim and {ui_keys} interface sounds");
    println!("== {} distinct keys in use ({} content files, {sim_keys} sim call sites, {ui_keys} interface call sites)", table.len(), ron.len());
    for (k, (n, fam, wher)) in &table { println!("{k:16} x{n:<4} {fam:10} first seen in {wher}"); }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

#[test] fn every_species_has_a_voice_for_every_mood() {
    let reg = &ws_content::content().registry;
    assert!(reg.species.len() >= 100, "only {} species loaded", reg.species.len());
    let calls = [Call::Idle, Call::Alert, Call::Hurt, Call::Attack, Call::Death, Call::Young, Call::Sleep];
    let (mut giants, mut shaking) = (0, 0);
    let mut by_body: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut distinct = std::collections::HashSet::new();
    for sp in &reg.species {
        let size = (sp.body.girth_pct as f32 / 100.0).clamp(0.2, 8.0) * if sp.body.plan == BodyPlan::Giant { 1.6 } else { 1.0 };
        *by_body.entry(sp.body.plan.label()).or_default() += 1;
        for call in calls {
            let mut o = Offline::dry(7);
            o.creature_voice(None, sp.body.plan, size, sp.voice, call, 1.0);
            let x = o.render(7.0);
            let p = peak(&x);
            assert!(x.iter().all(|v| v.is_finite()) && p > 0.012 && p < 0.9, "{} {call:?}: peak {p}", sp.key);
            assert!(peak(&x[x.len() - 9600..]) < 2e-3, "{} {call:?} never ends", sp.key);
            if call == Call::Idle { distinct.insert((p * 1e5) as i64 ^ ((rms(&x) * 1e7) as i64) << 20); }
            if call == Call::Attack && (sp.body.plan == BodyPlan::Giant || size > 2.8) { giants += 1; if sub_share(&x) > 0.12 { shaking += 1; } }
        }
    }
    println!("== {} species x 7 calls voiced; bodies: {by_body:?}; {} distinct idle voices; {giants} giants, {shaking} shake the ground", reg.species.len(), distinct.len());
    assert!(distinct.len() * 3 >= reg.species.len(), "voices are too alike: {} for {} species", distinct.len(), reg.species.len());
    assert!(giants > 0 && shaking == giants, "{shaking} of {giants} giants have a sub-bass rumble");
}

#[test] fn every_spell_sounds_in_three_stages() {
    let reg = &ws_content::content().registry;
    assert!(reg.spells.len() >= 60, "only {} spells loaded", reg.spells.len());
    let mut shapes = std::collections::HashSet::new();
    for s in &reg.spells {
        for stage in [SpellStage::Cast, SpellStage::Travel, SpellStage::Impact] {
            let mut o = Offline::dry(3);
            o.spell(None, s.verb, s.form, s.subject, stage, s.power as f32 / 100.0);
            let x = o.render(5.0); let p = peak(&x);
            assert!(x.iter().all(|v| v.is_finite()) && p > 0.02 && p < 0.9, "{} {stage:?}: peak {p}", s.key);
            assert!(peak(&x[x.len() - 9600..]) < 2e-3, "{} {stage:?} never ends", s.key);
            if stage == SpellStage::Cast { shapes.insert((s.verb.label(), format!("{:?}", s.subject.map(ws_audio::Elem::from)), s.form.label())); }
        }
    }
    println!("== {} spells x 3 stages; {} distinct verb/element/form combinations", reg.spells.len(), shapes.len());
    // twelve verbs must be twelve gestures
    let mut casts = Vec::new();
    for v in ws_types::SpellVerb::ALL { let mut o = Offline::dry(3); o.spell(None, *v, ws_types::SpellForm::Bolt, None, SpellStage::Cast, 0.5); casts.push(o.render(1.5)); }
    for i in 0..casts.len() { for j in 0..i { let diff = rms(&casts[i].iter().zip(&casts[j]).map(|(a, b)| a - b).collect::<Vec<_>>()); assert!(diff > 0.3 * rms(&casts[i]), "verbs {i} and {j} sound alike"); } }
    let _ = Sym::NONE;
}

//! Everything here runs inside a temp folder. `fsx::home()` cannot return the real folder in a test build.
use crate::{creations, fsx::{self, Uuid}, model::{self, MetaV1}, pc::{self, Lim}, region::{self, Key}, settings, share, store::{self, *}, wsfile::{self, *}, Notice, SaveError, SaveStatus, WorldParts};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};
use ws_types::*;
use ws_voxel::Section;

fn root(tag: &str) -> PathBuf {
    fsx::set_durable(false);
    let p = std::env::temp_dir().join(format!("worldshaper-test-{}-{tag}-{}", std::process::id(), Uuid::new()));
    fs::create_dir_all(&p).unwrap(); p
}
fn done(p: &Path) { let _ = fs::remove_dir_all(p); }
fn block_key(i: usize) -> Sym { ws_content::content().registry.blocks[i].key }
const RUNTIME_ID: u16 = FIRST_RUNTIME_BLOCK + 3;

fn test_block(key: &str) -> Creation {
    Creation::Block(BlockDef { key: Sym::new(key), name: "Glow moss".into(), lore: "Soft underfoot.".into(), tags: vec![Sym::new("plant")],
        props: Props::of(&[(Prop::Solid, 100), (Prop::Hard, 10), (Prop::Glow, 40)]), origin: Origin::Player { parents: vec![Thing::block(block_key(1))], words: "glowing moss".into() }, ..Default::default() })
}
fn test_law(id: u32) -> Law {
    Law { id: LawId(id), key: Sym::new(&format!("test_law_{id}")), name: "Softer ground".into(), text: "The ground is a little softer.".into(),
        mods: vec![PropMod { sel: Sel::key(block_key(1)), prop: Prop::Hard, op: Math::Sub, v: 5 }], strength: 100, born: 3,
        cause: Cause { kind: CauseKind::Deed, actor: "you".into(), line: "You dug 40 blocks.".into(), counts: vec![("blocks dug".into(), 40)], thing: Some(Thing::block(block_key(1))), ..Default::default() }, ..Default::default() }
}
fn entry(id: u32, tick: u64) -> HistoryEntry {
    HistoryEntry { id: EntryId(id), tick, kind: EntryKind::Deed, title: format!("Deed {id}"), text: "Something happened by the river.".into(), cause: Cause { kind: CauseKind::Deed, line: "You did it.".into(), ..Default::default() }, law: Some(LawId(1)), believed: Some("The moon did it.".into()), weight: (id % 100) as u8 }
}
fn test_parts(tick: u64, hist: u32) -> WorldParts {
    WorldParts { settings: WorldSettings { seed: 77, day_minutes: 10, strange_truth: "The moon is a god".into(), ..Default::default() }, tick, creations: vec![(RUNTIME_ID, test_block("test_glow_moss"))], laws: vec![test_law(1)],
        history: (0..hist).map(|i| entry(i, (i as u64).min(tick))).collect(), state: vec![("sim".into(), (0..2000u32).map(|i| (i.wrapping_mul(tick as u32 + 7) >> 3) as u8).collect()), ("mind".into(), vec![1, 2, 3])] }
}
/// What a load gives back for parts we wrote: the fixed point of validation.
fn norm(p: &WorldParts) -> WorldParts {
    let mut m = MetaV1 { gen_version: 1, ..Default::default() }; m.refresh(p);
    model::decode_world(&m.encode(), &model::enc_rules(&model::current_keys(), p), &model::enc_history(&p.history), &model::enc_state(p.tick, &p.state), true).unwrap().parts
}
fn same(a: &WorldParts, b: &WorldParts) -> bool { a.settings == b.settings && a.tick == b.tick && a.creations == b.creations && a.laws == b.laws && a.history == b.history && a.state == b.state }
/// A section whose content depends only on (seed): runs of shipped blocks plus the runtime block.
fn sec(seed: u64) -> Arc<Section> {
    let n = model::current_keys().len().min(40) as u32;
    let mut r = Rng::from_seed(seed); let mut cells = vec![Cell::AIR; SECTION_VOLUME]; let mut i = 0;
    while i < cells.len() {
        let id = match r.below(12) { 0 => RUNTIME_ID, 1 => 0, _ => r.below(n) as u16 };
        let c = Cell::with(BlockId(id), r.below(4) as u8, 0);
        let run = 1 + r.below(300) as usize;
        for x in cells.iter_mut().skip(i).take(run) { *x = c; }
        i += run;
    }
    Arc::new(Section::from_cells(&cells))
}
fn bytes_of(s: &Section) -> Vec<u8> { let mut v = Vec::new(); s.encode(&mut v); v }
fn eq(a: &Section, b: &Section) -> bool { bytes_of(a) == bytes_of(b) }
fn pos(k: Key) -> SectionPos { SectionPos::new(k.0, k.2 as i32, k.1) }
fn keys(n: usize) -> Vec<Key> { (0..n).map(|i| ((i as i32 % 7) * 9 - 20, (i as i32 / 7) * 5 - 6, (i % 8) as u8)).collect() }
fn world_count(root: &Path) -> usize { fs::read_dir(worlds_dir(root)).map(|d| d.count()).unwrap_or(0) }
fn imports_left(root: &Path) -> usize { fs::read_dir(root.join("imports")).map(|d| d.count()).unwrap_or(0) }
fn rss() -> u64 { let mut u: libc::rusage = unsafe { std::mem::zeroed() }; unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) }; u.ru_maxrss as u64 }

// ---------- decoder ----------
#[test]
fn decoder_agrees_with_postcard_on_all_shipped_content() {
    let big = Lim { seq: 1 << 20, text: 1 << 20, total: 1 << 24 };
    let reg = &ws_content::content().registry; let mut n = 0;
    let mut all: Vec<Creation> = reg.blocks.iter().cloned().map(Creation::Block).collect();
    all.extend(reg.items.iter().cloned().map(Creation::Item)); all.extend(reg.species.iter().cloned().map(Creation::Species));
    all.extend(reg.spells.iter().cloned().map(Creation::Spell)); all.extend(reg.structures.iter().cloned().map(Creation::Building));
    for c in &all { let b = postcard::to_stdvec(c).unwrap(); assert_eq!(&pc::from_bytes::<Creation>(&b, big).unwrap(), c); assert_eq!(&postcard::from_bytes::<Creation>(&b).unwrap(), c); n += 1; }
    for t in &ws_content::content().laws { let b = postcard::to_stdvec(&t.law).unwrap(); assert_eq!(pc::from_bytes::<Law>(&b, big).unwrap(), t.law); n += 1; }
    let p = test_parts(900, 5);
    for e in &p.history { let b = postcard::to_stdvec(e).unwrap(); assert_eq!(&pc::from_bytes::<HistoryEntry>(&b, big).unwrap(), e); }
    let b = postcard::to_stdvec(&p.settings).unwrap(); assert_eq!(pc::from_bytes::<WorldSettings>(&b, big).unwrap(), p.settings);
    let nums = (i64::MIN, u64::MAX, -1i16, 300u16, 'é', Some(-7i8), i128::MIN, u128::MAX, 1.5f32, -2.25f64);
    assert_eq!(pc::from_bytes::<(i64, u64, i16, u16, char, Option<i8>, i128, u128, f32, f64)>(&postcard::to_stdvec(&nums).unwrap(), big).unwrap(), nums);
    assert!(n > 100, "only {n} definitions checked");
}
#[test]
fn decoder_refuses_what_it_must() {
    let lim = Lim { seq: 64, text: 64, total: 256 };
    assert!(pc::from_bytes::<Vec<u8>>(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F], lim).is_err(), "2^32 elements");
    assert!(pc::from_bytes::<Vec<u8>>(&[65, 0, 0], lim).is_err(), "longer than its cap");
    assert!(pc::from_bytes::<String>(&[2, 0xFF, 0xFE], lim).is_err(), "not UTF-8");
    assert!(pc::from_bytes::<u8>(&[1, 2], lim).is_err(), "leftover bytes");
    assert!(pc::from_bytes::<GameMode>(&[9], lim).is_err(), "unknown choice");
    assert!(pc::from_bytes::<bool>(&[2], lim).is_err());
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] { assert!(pc::from_bytes::<f32>(&bad.to_le_bytes(), lim).is_err()); }
    assert_eq!(pc::from_bytes::<f32>(&(-0.0f32).to_le_bytes(), lim).unwrap().to_bits(), 0);
    assert!(pc::from_bytes::<MoveInput>(&postcard::to_stdvec(&MoveInput { yaw: f32::NAN, ..Default::default() }).unwrap(), lim).is_err());
    assert!(pc::from_bytes::<Vec<Vec<String>>>(&[40, 40, 0, 0], lim).is_err());
    // Many nested lists: the total cap stops it.
    let mut b = vec![60u8]; for _ in 0..60 { b.push(60); b.extend(std::iter::repeat_n(0u8, 60)); }
    assert!(pc::from_bytes::<Vec<Vec<String>>>(&b, lim).is_err());
    let mut r = Rng::from_seed(5);
    for i in 0..20_000 {
        let b: Vec<u8> = (0..r.below(200)).map(|_| if r.below(4) == 0 { r.below(4) as u8 } else { r.below(256) as u8 }).collect();
        match i % 4 { 0 => { let _ = pc::from_bytes::<(u16, Creation)>(&b, model::L_CREATION); } 1 => { let _ = pc::from_bytes::<Law>(&b, model::L_CREATION); } 2 => { let _ = pc::from_bytes::<HistoryEntry>(&b, model::L_CREATION); } _ => { let _ = pc::from_bytes::<MetaV1>(&b, model::L_CREATION); } }
    }
}
#[test]
fn text_is_cleaned() {
    let s = crate::sanitize;
    assert_eq!(s("  a\u{202E}b\n\tc\u{0}  ", 48, "x"), "ab c");
    assert_eq!(s("\u{0}\u{7}\u{200B}\u{202E}\u{FEFF}", 48, "Unnamed world"), "Unnamed world");
    let zalgo = format!("a{}b", "\u{0301}".repeat(500));
    assert_eq!(s(&zalgo, 48, "x"), "a\u{0301}\u{0301}b");
    let long = s(&"é".repeat(10_000), 48, "x"); assert_eq!(long.chars().count(), 48);
    let hostile = format!("Moon\u{202E}\u{0} Cult{}{}", "\u{0336}".repeat(500), "x".repeat(10_000));
    let out = s(&hostile, 48, "x"); assert!(out.chars().filter(|c| !('\u{0300}'..='\u{036F}').contains(c)).count() <= 48 && out.len() <= 192 && out.starts_with("Moon Cult"));
    assert_eq!(s("\u{0301}\u{0301}x", 48, "f"), "x");
    assert_eq!(s("a\u{E000}\u{FDD0}\u{FFFE}\u{10FFFF}\u{E0001}b", 48, "f"), "ab");
    assert_eq!(s("line one\u{2028}line two", 48, "f"), "line one line two");
}

// ---------- store ----------
#[test]
fn store_round_trip_list_rename_trash() {
    let r = root("store");
    let p0 = test_parts(0, 2);
    let s = create_in(&r, "  First\u{202E} Valley \n", &p0).unwrap();
    let id = s.id().to_string();
    assert_eq!(s.meta().name, "First Valley");
    assert!(matches!(open_in(&r, &id), Err(SaveError::AlreadyOpen)));
    let ks = keys(40); let p1 = test_parts(1200, 30);
    let mut dirty: Vec<_> = ks.iter().enumerate().map(|(i, k)| (pos(*k), sec(i as u64))).collect();
    // The largest section the game can make: every cell different, 16-bit indices, nothing to compress.
    let n = model::current_keys().len();
    let noisy = Section::from_cells(&(0..SECTION_VOLUME).map(|i| { let j = (i * 7919) % (n * 256); Cell::with(BlockId((j % n) as u16), (j / n % 16) as u8, (j / n / 16) as u8) }).collect::<Vec<_>>());
    assert!(bytes_of(&noisy).len() > 131_072, "{}", bytes_of(&noisy).len());
    dirty.push((SectionPos::new(-99, 3, 77), Arc::new(noisy)));
    let thumb: Vec<u8> = (0..THUMB_BYTES).map(|i| (i % 251) as u8).collect();
    assert!(s.save(p1.clone(), dirty.clone(), Some(thumb.clone())));
    for (p, sc) in &dirty { assert!(eq(&s.section(*p).unwrap(), sc), "read your own writes"); }
    s.flush();
    assert!(matches!(s.status(), SaveStatus::Saved { tick: 1200, .. }), "{:?}", s.status());
    assert_eq!(s.pending_sections(), 0);
    for (p, sc) in &dirty { assert!(eq(&s.section(*p).unwrap(), sc)); assert!(s.has_column(ColumnPos::new(p.x, p.z))); assert!(s.saved_mask(ColumnPos::new(p.x, p.z)) & (1 << p.y) != 0); }
    assert!(s.section(SectionPos::new(500, 0, 500)).is_none() && !s.has_column(ColumnPos::new(500, 500)));
    assert!(s.section(SectionPos::new(0, 9, 0)).is_none() && s.section(SectionPos::new(0, -1, 0)).is_none() && s.section(SectionPos::new(i32::MAX, 0, i32::MIN)).is_none());
    let m = s.meta(); assert_eq!((m.play_ticks, m.laws, m.day), (1200, 1, 0)); assert!(m.bytes > 0);
    // Listed and renamed while open.
    assert_eq!(share::list_in(&r).len(), 1);
    share::rename_in(&r, &id, "Second name").unwrap();
    assert_eq!(s.meta().name, "Second name");
    assert!(matches!(share::trash_in(&r, &id), Err(SaveError::AlreadyOpen)));
    drop(s);
    let (s, back) = open_in(&r, &id).unwrap();
    assert!(same(&back, &norm(&p1)));
    assert_eq!((back.creations.len(), back.laws.len(), back.history.len(), back.state.len()), (1, 1, 30, 2));
    assert!(s.take_notices().is_empty());
    for (p, sc) in &dirty { assert!(eq(&s.section(*p).unwrap(), sc)); }
    assert_eq!(s.meta().name, "Second name");
    drop(s);
    assert_eq!(share::thumb_in(&r, &id).unwrap(), thumb);
    let tp = worlds_dir(&r).join(&id).join("thumb.bin"); let mut tb = fs::read(&tp).unwrap(); let mid = tb.len() / 2; tb[mid] ^= 1; fs::write(&tp, &tb).unwrap();
    assert_eq!(share::thumb_in(&r, &id).unwrap(), model::gradient(77), "a damaged picture falls back to the seed gradient");
    let l = share::list_in(&r); assert_eq!((l.len(), l[0].name.as_str(), l[0].id.as_str()), (1, "Second name", id.as_str()));
    share::rename_in(&r, &id, "\u{0}\u{1}").unwrap();
    assert_eq!(share::list_in(&r)[0].name, "Unnamed world");
    // Ids are never paths.
    for evil in ["../../etc", "", ".", "worlds", &id.to_uppercase(), &format!("{id}/.."), "00000000-0000-0000-0000-00000000000g"] {
        assert!(matches!(open_in(&r, evil), Err(SaveError::NotFound))); assert!(share::trash_in(&r, evil).is_err()); assert!(share::thumb_in(&r, evil).is_none());
        assert!(share::rename_in(&r, evil, "x").is_err() && share::fork_in(&r, evil, "x").is_err() && share::export_in(&r, evil, &r.join("x.world")).is_err());
    }
    share::trash_in(&r, &id).unwrap();
    assert!(share::list_in(&r).is_empty() && fs::read_dir(r.join("trash")).unwrap().count() == 1);
    assert!(matches!(open_in(&r, &id), Err(SaveError::NotFound)));
    done(&r);
}

/// State after checkpoint `n` of the crash tests: every section's content is a function of (key, n).
fn crash_dirty(ks: &[Key], n: u64, pick: impl Fn(usize) -> bool) -> Vec<(SectionPos, Arc<Section>)> { ks.iter().enumerate().filter(|(i, _)| pick(*i)).map(|(i, k)| (pos(*k), sec(n * 1000 + i as u64))).collect() }

#[test]
fn kill_during_save_gives_checkpoint_n_or_n_minus_1_never_a_mix() {
    let r = root("kill"); let ks = keys(24); let mut runs = 0;
    for step in 1..=5u8 { for it in 0..100u64 {
        let mut rng = Rng::new(9, step as u64, it, 0);
        let s = create_in(&r, "Crash", &test_parts(0, 0)).unwrap(); let id = s.id().to_string();
        // Checkpoint A: everything. Checkpoint B (killed): a random part.
        let mut expect: BTreeMap<Key, Arc<Section>> = BTreeMap::new();
        let a = crash_dirty(&ks, 1, |_| true); for (p, sc) in &a { expect.insert(region::key_of(*p).unwrap(), sc.clone()); }
        assert!(s.save(test_parts(100, 3), a, None)); s.flush();
        if it % 3 == 0 { let warm = crash_dirty(&ks, 2, |i| i % 5 == 0); for (p, sc) in &warm { expect.insert(region::key_of(*p).unwrap(), sc.clone()); } assert!(s.save(test_parts(150, 3), warm, None)); s.flush(); }
        let before = expect.clone(); let before_tick = if it % 3 == 0 { 150 } else { 100 };
        let mask = rng.next_u32() | 1;
        let b = crash_dirty(&ks, 3, |i| mask >> (i % 32) & 1 == 1); for (p, sc) in &b { expect.insert(region::key_of(*p).unwrap(), sc.clone()); }
        s.inject_fault(step);
        assert!(s.save(test_parts(200, 4), b, None)); s.flush();
        assert!(matches!(s.status(), SaveStatus::Failed(_)));
        drop(s);
        let (s, parts) = open_in(&r, &id).unwrap();
        let (want, want_tick) = if step == 5 { (&expect, 200) } else { (&before, before_tick) };
        assert_eq!(parts.tick, want_tick, "step {step}");
        assert!(same(&parts, &norm(&test_parts(want_tick, if want_tick == 200 { 4 } else { 3 }))));
        for (k, sc) in want { assert!(eq(&s.section(pos(*k)).unwrap(), sc), "step {step} iteration {it}: section {k:?} is from another checkpoint"); }
        // Life goes on: the next checkpoint reuses the number of the lost one and must not revive its records.
        let mut now = want.clone();
        let mask = rng.next_u32();
        let c = crash_dirty(&ks, 4, |i| mask >> (i % 32) & 1 == 1); for (p, sc) in &c { now.insert(region::key_of(*p).unwrap(), sc.clone()); }
        assert!(s.save(test_parts(300, 5), c, None)); s.flush();
        assert!(matches!(s.status(), SaveStatus::Saved { .. }), "{:?}", s.status());
        if it % 2 == 0 { drop(s); let (s, parts) = open_in(&r, &id).unwrap(); assert_eq!(parts.tick, 300); for (k, sc) in &now { assert!(eq(&s.section(pos(*k)).unwrap(), sc), "step {step}: stale record came back for {k:?}"); } }
        else { for (k, sc) in &now { assert!(eq(&s.section(pos(*k)).unwrap(), sc)); } drop(s); }
        let _ = fs::remove_dir_all(worlds_dir(&r).join(&id)); runs += 1;
    } }
    assert_eq!(runs, 500); done(&r);
}

/// Child half of the real-kill test: checkpoints as fast as it can until the parent kills it.
#[test] #[ignore]
fn crash_child() {
    let (Ok(dir), Ok(id)) = (std::env::var("WS_CRASH_ROOT"), std::env::var("WS_CRASH_ID")) else { return };
    fsx::set_durable(false);
    let (s, parts) = open_in(Path::new(&dir), &id).unwrap();
    let ks = keys(30); let mut n = parts.tick;
    loop { n += 1; while !s.save(test_parts(n, 2), crash_dirty(&ks, n, |i| !(i as u64 + n).is_multiple_of(3)), None) { std::thread::yield_now(); } s.flush(); }
}
#[test]
fn sigkill_at_random_moments_never_tears_a_world() {
    let r = root("sigkill"); let ks = keys(30);
    let s = create_in(&r, "Killed", &test_parts(0, 0)).unwrap(); let id = s.id().to_string(); drop(s);
    let exe = std::env::current_exe().unwrap(); let mut rng = Rng::from_seed(3); let mut last = 0; let mut advanced = 0;
    for round in 0..30 {
        let mut child = std::process::Command::new(&exe).args(["tests::crash_child", "--exact", "--ignored", "--nocapture", "--test-threads=1"]).env("WS_CRASH_ROOT", &r).env("WS_CRASH_ID", &id)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(60 + rng.below(160) as u64));
        child.kill().unwrap(); child.wait().unwrap();
        let (s, parts) = open_in(&r, &id).unwrap();
        let n = parts.tick; assert!(n >= last, "went back in time"); if n > last { advanced += 1; }
        // The newest content of each section at checkpoint n is from the last checkpoint m <= n that included it.
        for (i, k) in ks.iter().enumerate() {
            let m = (1..=n).rev().find(|m| !(i as u64 + m).is_multiple_of(3));
            match (s.section(pos(*k)), m) { (Some(got), Some(m)) => assert!(eq(&got, &sec(m * 1000 + i as u64)), "round {round}: section {i} at checkpoint {n} is not from checkpoint {m}"), (None, None) => {} (g, m) => panic!("round {round}: section {i} present={} expected from {m:?}", g.is_some()) }
        }
        assert!(same(&parts, &norm(&test_parts(n, if n == 0 { 0 } else { 2 }))));
        last = n; drop(s);
    }
    assert!(advanced >= 10, "the child only got {advanced} rounds of work done; the test proved little");
    done(&r);
}

fn one_region_world(r: &Path) -> (String, Vec<(Key, Arc<Section>)>) {
    let s = create_in(r, "Small", &test_parts(0, 0)).unwrap(); let id = s.id().to_string();
    let ks: Vec<Key> = vec![(1, 1, 0), (2, 3, 1), (4, 4, 2), (5, 9, 3), (7, 2, 4)];
    let all: Vec<(Key, Arc<Section>)> = ks.iter().enumerate().map(|(i, k)| (*k, sec(50 + i as u64))).collect();
    for (i, (k, sc)) in all.iter().enumerate() { assert!(s.save(test_parts(10 + i as u64, 1), vec![(pos(*k), sc.clone())], None)); s.flush(); }
    drop(s); (id, all)
}
#[test]
fn torn_tail_at_every_byte_of_the_last_record() {
    let r = root("torn"); let (id, all) = one_region_world(&r);
    let path = region::region_path(&worlds_dir(&r).join(&id).join("regions"), (0, 0));
    let full = fs::read(&path).unwrap();
    let scan = region::scan(&fs::File::open(&path).unwrap(), (0, 0)).unwrap();
    let last = scan.recs.last().unwrap(); assert_eq!(scan.recs.len(), 5); assert_eq!(scan.end, full.len() as u64);
    for cut in last.off as usize..full.len() {
        fs::write(&path, &full[..cut]).unwrap();
        let (s, _) = open_in(&r, &id).unwrap();
        for (k, sc) in &all[..4] { assert!(eq(&s.section(pos(*k)).unwrap(), sc), "cut {cut}"); }
        assert!(s.section(pos(all[4].0)).is_none(), "cut {cut}: a torn record was served");
        // Writing after a torn tail must work and must not be hidden behind the garbage.
        if cut % 97 == 0 { assert!(s.save(test_parts(99, 1), vec![(pos(all[4].0), sec(777))], None)); s.flush(); drop(s); let (s, _) = open_in(&r, &id).unwrap(); assert!(eq(&s.section(pos(all[4].0)).unwrap(), &sec(777))); for (k, sc) in &all[..4] { assert!(eq(&s.section(pos(*k)).unwrap(), sc)); } }
    }
    done(&r);
}
#[test]
fn a_flipped_byte_in_a_region_file_costs_at_most_one_section() {
    let r = root("rot"); let (id, all) = one_region_world(&r);
    let path = region::region_path(&worlds_dir(&r).join(&id).join("regions"), (0, 0));
    let full = fs::read(&path).unwrap(); let mut lost_total = 0;
    for at in 0..full.len() {
        let mut b = full.clone(); b[at] ^= 0x40; fs::write(&path, &b).unwrap();
        let (s, _) = open_in(&r, &id).unwrap(); let mut lost = 0;
        for (k, sc) in &all { match s.section(pos(*k)) { Some(got) => assert!(eq(&got, sc), "byte {at}: wrong data served"), None => lost += 1 } }
        if at >= region::REG_HEAD as usize { assert!(lost <= 1, "byte {at}: {lost} sections lost"); }
        lost_total += lost;
    }
    assert!(lost_total >= full.len() - 16, "corruption went unnoticed");
    // Random garbage of every kind: never a panic, never wrong data.
    let mut rng = Rng::from_seed(11);
    for _ in 0..300 {
        let mut b = full.clone();
        match rng.below(4) { 0 => { let n = rng.below(b.len() as u32) as usize; b.truncate(n) } 1 => { for _ in 0..1 + rng.below(20) { let i = rng.below(b.len() as u32) as usize; b[i] = rng.below(256) as u8; } }
            2 => { let i = rng.below(b.len() as u32) as usize; let n = rng.below(400) as usize; b.splice(i..i, (0..n).map(|_| rng.below(256) as u8)); } _ => { let i = rng.below(b.len() as u32) as usize; let n = (rng.below(300) as usize).min(b.len() - i); b.drain(i..i + n); } }
        fs::write(&path, &b).unwrap();
        let (s, _) = open_in(&r, &id).unwrap();
        for (k, sc) in &all { if let Some(got) = s.section(pos(*k)) { assert!(eq(&got, sc)); } }
        assert!(s.save(test_parts(500, 1), vec![(pos(all[0].0), all[0].1.clone())], None)); s.flush(); assert!(matches!(s.status(), SaveStatus::Saved { .. }));
    }
    done(&r);
}
#[test]
fn a_damaged_state_file_falls_back_to_the_save_before() {
    let r = root("state"); let ks = keys(12);
    let s = create_in(&r, "Stateful", &test_parts(0, 0)).unwrap(); let id = s.id().to_string(); let dir = worlds_dir(&r).join(&id);
    let a = crash_dirty(&ks, 1, |_| true); assert!(s.save(test_parts(100, 3), a.clone(), None)); s.flush();
    let b = crash_dirty(&ks, 2, |i| i % 2 == 0); assert!(s.save(test_parts(200, 6), b.clone(), None)); s.flush();
    s.kill(); drop(s); // no clean stop: state.bin is checkpoint B, state.prev.bin is checkpoint A
    let keep: Vec<(PathBuf, Vec<u8>)> = fs::read_dir(dir.join("regions")).unwrap().flatten().map(|e| (e.path(), fs::read(e.path()).unwrap())).collect();
    let (good, prev) = (fs::read(state_path(&dir)).unwrap(), fs::read(prev_path(&dir)).unwrap());
    let restore = || { let _ = fs::remove_file(state_path(&dir)); let _ = fs::remove_file(prev_path(&dir)); fs::write(state_path(&dir), &good).unwrap(); fs::write(prev_path(&dir), &prev).unwrap(); for (p, b) in &keep { fs::write(p, b).unwrap(); } };
    let step = (good.len() / 6000).max(1);
    for at in (0..good.len()).step_by(step) {
        restore(); let mut x = good.clone(); x[at] ^= 1; fs::write(state_path(&dir), &x).unwrap();
        let (s, parts) = open_in(&r, &id).unwrap();
        assert_eq!(parts.tick, 100, "byte {at}"); assert!(s.take_notices().contains(&Notice::RestoredPreviousSave));
        for (p, sc) in &a { assert!(eq(&s.section(*p).unwrap(), sc), "byte {at}: a section of the lost checkpoint leaked in"); }
        drop(s);
        // The repair wrote a good state.bin again.
        assert_eq!(read_state(&state_path(&dir)).unwrap().parts.tick, 100);
    }
    for cut in [0, 1, 31, 32, 100, good.len() - 1] { restore(); fs::write(state_path(&dir), &good[..cut]).unwrap(); assert_eq!(open_in(&r, &id).unwrap().1.tick, 100); }
    // Untouched: checkpoint B, with B's sections.
    restore(); let (s, parts) = open_in(&r, &id).unwrap(); assert_eq!(parts.tick, 200); assert!(s.take_notices().is_empty());
    for (p, sc) in &b { assert!(eq(&s.section(*p).unwrap(), sc)); } drop(s);
    // Both gone: reported, listed as damaged, nothing panics, the folder is left alone.
    restore(); fs::write(state_path(&dir), b"junk").unwrap(); fs::write(prev_path(&dir), &prev[..prev.len() / 2]).unwrap();
    assert!(matches!(open_in(&r, &id), Err(SaveError::Bad(_))));
    assert_eq!(share::list_in(&r)[0].name, "Damaged world"); assert!(dir.join("regions").is_dir());
    assert!(share::export_in(&r, &id, &r.join("x.world")).is_err() && share::fork_in(&r, &id, "x").is_err());
    done(&r);
}
#[test]
fn a_failed_save_keeps_every_edit_and_retries() {
    let r = root("fail");
    let s = create_in(&r, "Full disk", &test_parts(0, 0)).unwrap(); let id = s.id().to_string(); let dir = worlds_dir(&r).join(&id);
    fs::write(dir.join("regions"), b"in the way").unwrap(); // makes every region write fail
    let d1 = crash_dirty(&keys(6), 1, |_| true);
    assert!(s.save(test_parts(10, 1), d1.clone(), None)); s.flush();
    assert!(matches!(s.status(), SaveStatus::Failed(_))); assert_eq!(s.pending_sections(), 6);
    for (p, sc) in &d1 { assert!(eq(&s.section(*p).unwrap(), sc), "edits must stay readable while the disk is refusing"); }
    // A newer save merges with the failed one.
    let d2 = crash_dirty(&keys(6), 2, |i| i < 2);
    assert!(s.save(test_parts(20, 2), d2.clone(), None)); s.flush();
    assert!(matches!(s.status(), SaveStatus::Failed(_)));
    assert!(!s.flush_timeout(Duration::from_millis(50)));
    fs::remove_file(dir.join("regions")).unwrap();
    assert!(s.flush_timeout(Duration::from_secs(20))); assert!(matches!(s.status(), SaveStatus::Saved { tick: 20, .. }), "{:?}", s.status());
    assert_eq!(s.pending_sections(), 0); drop(s);
    let (s, parts) = open_in(&r, &id).unwrap(); assert_eq!(parts.tick, 20);
    for (i, (p, sc)) in d1.iter().enumerate() { let want = if i < 2 { &d2[i].1 } else { sc }; assert!(eq(&s.section(*p).unwrap(), want)); }
    done(&r);
}
#[test]
fn compaction_bounds_the_files_and_keeps_both_checkpoints() {
    let r = root("compact");
    region::COMPACT_MIN.store(8 << 10, std::sync::atomic::Ordering::Relaxed);
    let s = create_in(&r, "Busy", &test_parts(0, 0)).unwrap(); let id = s.id().to_string(); let dir = worlds_dir(&r).join(&id);
    let ks: Vec<Key> = (0..16).map(|i| (i % 4, i / 4, 2u8)).collect();
    let path = region::region_path(&dir.join("regions"), (0, 0)); let (mut peak, mut first) = (0, 0);
    for n in 1..=40u64 {
        assert!(s.save(test_parts(n, 1), crash_dirty(&ks, n, |_| true), None)); s.flush();
        let len = fs::metadata(&path).unwrap().len(); if n == 1 { first = len; } peak = peak.max(len);
    }
    assert!(peak < first * 5, "region file grew to {peak} bytes for {first} bytes of live sections");
    s.kill(); drop(s);
    // Compaction must not have removed what the previous state file needs.
    let good = fs::read(state_path(&dir)).unwrap(); let mut x = good.clone(); x[40] ^= 1; fs::write(state_path(&dir), &x).unwrap();
    let (s, parts) = open_in(&r, &id).unwrap(); assert_eq!(parts.tick, 39);
    for (i, k) in ks.iter().enumerate() { assert!(eq(&s.section(pos(*k)).unwrap(), &sec(39 * 1000 + i as u64))); }
    done(&r);
}

// ---------- .world files ----------
fn sample_world(r: &Path, name: &str, n: usize) -> (String, WorldParts, Vec<(SectionPos, Arc<Section>)>) {
    let s = create_in(r, name, &test_parts(0, 0)).unwrap(); let id = s.id().to_string();
    let p = test_parts(36_000, 40);
    let mut dirty: Vec<(SectionPos, Arc<Section>)> = keys(n).iter().enumerate().map(|(i, k)| (pos(*k), sec(200 + i as u64))).collect();
    dirty.push((SectionPos::new(-300, 7, 411), Arc::new(Section::uniform(Cell::new(BlockId(1))))));
    // Old versions of some sections first, so the region files hold dead records too.
    assert!(s.save(test_parts(500, 1), dirty.iter().take(n / 2).map(|d| (d.0, sec(9000))).collect(), None)); s.flush();
    assert!(s.save(p.clone(), dirty.clone(), None)); s.flush(); drop(s);
    (id, p, dirty)
}
#[test]
fn export_is_deterministic_and_import_is_a_faithful_fork() {
    let r = root("share");
    settings::save_in(&r, &AppSettings { profile: PlayerProfile { name: "Mira".into(), ..Default::default() }, ..Default::default() }).unwrap();
    let (id, p, dirty) = sample_world(&r, "Moon Cult", 30);
    let (f1, f2) = (r.join("a.world"), r.join("b.world"));
    let n = share::export_in(&r, &id, &f1).unwrap(); share::export_in(&r, &id, &f2).unwrap();
    let bytes = fs::read(&f1).unwrap(); assert_eq!(bytes.len() as u64, n); assert_eq!(bytes, fs::read(&f2).unwrap(), "same checkpoint, different bytes");
    assert_eq!(fs::read_dir(&r).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".tmp-")).count(), 0);
    let pv = share::preview(&f1).unwrap();
    assert_eq!((pv.meta.name.as_str(), pv.author.as_str(), pv.meta.id.as_str(), pv.meta.day, pv.meta.laws, pv.thumb.len()), ("Moon Cult", "Mira", id.as_str(), 3, 1, THUMB_BYTES));
    assert_eq!(pv.headlines.len(), 3);
    settings::save_in(&r, &AppSettings { profile: PlayerProfile { name: "Jun".into(), ..Default::default() }, ..Default::default() }).unwrap();
    let m1 = share::import_in(&r, &f1).unwrap(); let m2 = share::import_in(&r, &f1).unwrap();
    assert!(m1.id != id && m2.id != id && m1.id != m2.id, "every import is its own world");
    assert_eq!(fs::read(&f1).unwrap(), bytes, "the file must not be touched"); assert_eq!(imports_left(&r), 0); assert_eq!(world_count(&r), 3);
    assert_eq!((m1.name.as_str(), m1.forked_from.as_deref(), m1.lineage.clone()), ("Moon Cult", Some("Moon Cult"), vec!["Moon Cult".to_string()]));
    let (s, got) = open_in(&r, &m1.id).unwrap();
    let mut want = norm(&p); want.history.push(model::fork_entry(&want.history, want.tick, 3, "Moon Cult"));
    assert!(same(&got, &norm(&want)), "imported state differs");
    assert!(got.history.last().unwrap().text.contains("split from Moon Cult on day 4"));
    for (pp, sc) in &dirty { assert!(eq(&s.section(*pp).unwrap(), sc)); }
    assert!(s.take_notices().is_empty()); drop(s);
    let card = read_card(&worlds_dir(&r).join(&m1.id)).unwrap();
    assert_eq!((card.author.as_str(), card.lineage.depth, card.lineage.ancestors.len()), ("Jun", 1, 1));
    assert_eq!((card.lineage.ancestors[0].author.as_str(), card.lineage.ancestors[0].world_id, card.lineage.ancestors[0].tick), ("Mira", Uuid::parse(&id).unwrap().0, 36_000));
    assert_eq!(card.lineage.ancestors[0].snapshot_hash[..], bytes[bytes.len() - 32..bytes.len() - 16]);
    // Export of the import, imported again: two ancestors, and still the same world.
    let f3 = r.join("c.world"); share::export_in(&r, &m1.id, &f3).unwrap();
    let m3 = share::import_in(&r, &f3).unwrap(); assert_eq!(m3.lineage, vec!["Moon Cult".to_string(), "Moon Cult".to_string()]);
    let (s, _) = open_in(&r, &m3.id).unwrap(); for (pp, sc) in &dirty { assert!(eq(&s.section(*pp).unwrap(), sc)); } drop(s);
    // Exporting while the world is open exports the checkpoint that was queued.
    let (s, _) = open_in(&r, &id).unwrap();
    assert!(s.save(test_parts(40_000, 41), vec![(SectionPos::new(0, 0, 0), sec(1))], None));
    let f4 = r.join("d.world"); share::export_in(&r, &id, &f4).unwrap(); assert_eq!(share::preview(&f4).unwrap().meta.play_ticks, 40_000); drop(s);
    done(&r);
}
#[test]
fn fork_copies_and_never_touches_the_parent() {
    let r = root("fork"); let (id, _, dirty) = sample_world(&r, "Classic valley", 20);
    let dir = worlds_dir(&r).join(&id);
    let snap = |d: &Path| { let mut v: Vec<(String, Vec<u8>)> = Vec::new(); for sub in [d.to_path_buf(), d.join("regions")] { for e in fs::read_dir(sub).unwrap().flatten() { if e.path().is_file() && e.file_name() != "world.lock" { v.push((e.path().strip_prefix(d).unwrap().to_string_lossy().into_owned(), fs::read(e.path()).unwrap())); } } } v.sort(); v };
    let before = snap(&dir);
    let m = share::fork_in(&r, &id, "").unwrap();
    assert_eq!(snap(&dir), before, "the parent changed");
    assert_eq!((m.name.as_str(), m.forked_from.as_deref(), m.play_ticks), ("Classic valley (fork)", Some("Classic valley"), 36_000)); assert!(m.id != id);
    let card = read_card(&worlds_dir(&r).join(&m.id)).unwrap(); let parent = fs::read(state_path(&dir)).unwrap();
    assert_eq!((card.lineage.depth, card.lineage.ancestors.len(), card.lineage.origin_id), (1, 1, Uuid::parse(&id).unwrap().0));
    assert_eq!(card.lineage.ancestors[0].snapshot_hash[..], parent[parent.len() - 32..parent.len() - 16]);
    let (s, parts) = open_in(&r, &m.id).unwrap();
    assert!(parts.history.last().unwrap().text.contains("split from Classic valley")); assert_eq!(parts.history.len(), 41);
    for (p, sc) in &dirty { assert!(eq(&s.section(*p).unwrap(), sc)); }
    // The fork is independent: change it, the parent stays.
    assert!(s.save(test_parts(50_000, 2), vec![(dirty[0].0, sec(4242))], None)); s.flush();
    let m2 = share::fork_in(&r, &m.id, "Third").unwrap(); drop(s);
    assert_eq!(m2.lineage, vec!["Classic valley".to_string(), "Classic valley (fork)".to_string()]);
    assert_eq!(read_card(&worlds_dir(&r).join(&m2.id)).unwrap().lineage.depth, 2);
    let (s, _) = open_in(&r, &id).unwrap(); assert!(eq(&s.section(dirty[0].0).unwrap(), &dirty[0].1)); drop(s);
    let (s, _) = open_in(&r, &m2.id).unwrap(); assert!(eq(&s.section(dirty[0].0).unwrap(), &sec(4242))); drop(s);
    assert_eq!(snap(&dir), before); assert_eq!(imports_left(&r), 0);
    // A long line of forks keeps the origin and the newest 31.
    let mut cur = m2.id.clone();
    for i in 0..34 { cur = share::fork_in(&r, &cur, &format!("Gen {i}")).unwrap().id; }
    let card = read_card(&worlds_dir(&r).join(&cur)).unwrap();
    assert_eq!((card.lineage.ancestors.len(), card.lineage.depth, card.lineage.ancestors[0].name.as_str()), (32, 36, "Classic valley"));
    done(&r);
}

/// Pieces of a `.world`, so tests can lie in exactly one place and seal the rest correctly.
struct Parts { meta: Vec<u8>, thumb: Vec<u8>, rules: Vec<u8>, hist: Vec<u8>, state: Vec<u8>, chunks: Vec<u8> }
fn chunk_bytes(recs: &[(Key, Vec<u8>)]) -> Vec<u8> { let mut o = Vec::new(); for (k, raw) in recs { region::push_record(&mut o, *k, 0, raw.len() as u32, &region::compress(raw).unwrap()); } o }
fn pieces(p: &WorldParts, name: &str, recs: &[(Key, Vec<u8>)]) -> Parts {
    let mut m = MetaV1 { world_id: [7; 16], name: name.into(), author: "Mira".into(), clean: true, ..Default::default() }; m.refresh(p);
    Parts { meta: m.encode(), thumb: model::gradient(1), rules: model::enc_rules(&model::current_keys(), p), hist: model::enc_history(&p.history), state: model::enc_state(p.tick, &p.state), chunks: chunk_bytes(recs) }
}
fn seal(x: &Parts) -> Vec<u8> { wsfile::build(F_WORLD, &[sec_raw(K_META, x.meta.clone()), sec_zstd(K_THUMB, &x.thumb, 3).unwrap(), sec_zstd(K_RULES, &x.rules, 3).unwrap(), sec_zstd(K_HISTORY, &x.hist, 3).unwrap(), sec_zstd(K_STATE, &x.state, 3).unwrap(), sec_raw(K_CHUNKS, x.chunks.clone())]) }
fn sample_recs(n: usize) -> Vec<(Key, Vec<u8>)> { let mut ks = keys(n); ks.sort(); ks.dedup(); ks.iter().enumerate().map(|(i, k)| (*k, bytes_of(&sec(300 + i as u64)))).collect() }
/// Recompute the table hash and the trailer after bytes of the header or table were edited by hand.
fn reseal(b: &mut [u8]) {
    let n = b[11] as usize; let end = HEAD + ENTRY * n;
    let mut h = blake3::Hasher::new(); h.update(&b[..24]); h.update(&b[HEAD..end]); let th = wsfile::first8(&h.finalize()); b[24..32].copy_from_slice(&th.to_le_bytes());
    let l = b.len() - 32; let t = wsfile::h256(&b[..l]); b[l..].copy_from_slice(&t);
}
/// A zstd frame of `mib` MiB of zeros, made without ever holding them.
fn zero_bomb(mib: usize) -> Vec<u8> { use std::io::Write; let mut e = zstd::stream::Encoder::new(Vec::new(), 3).unwrap(); let z = vec![0u8; 1 << 20]; for _ in 0..mib { e.write_all(&z).unwrap(); } e.finish().unwrap() }
fn try_import(r: &Path, name: &str, bytes: &[u8]) -> Result<crate::WorldMeta, SaveError> { let f = r.join(name); fs::write(&f, bytes).unwrap(); let _ = share::preview(&f); let out = share::import_in(r, &f); let _ = fs::remove_file(&f); out }

#[test]
fn every_single_damaged_byte_of_a_world_file_is_refused() {
    let r = root("flip"); let x = pieces(&test_parts(5000, 4), "Tiny", &sample_recs(3)); let good = seal(&x);
    assert!(try_import(&r, "ok.world", &good).is_ok()); assert_eq!(world_count(&r), 1);
    for at in 0..good.len() { let mut b = good.clone(); b[at] ^= if at % 2 == 0 { 0x01 } else { 0x80 }; assert!(try_import(&r, "f.world", &b).is_err(), "flip at byte {at} of {} was accepted", good.len()); }
    for cut in 0..good.len() { assert!(try_import(&r, "t.world", &good[..cut]).is_err(), "file cut at {cut} was accepted"); }
    let mut longer = good.clone(); longer.push(0); assert!(try_import(&r, "l.world", &longer).is_err());
    assert_eq!(world_count(&r), 1, "a refused file left a world behind"); assert_eq!(imports_left(&r), 0);
    done(&r);
}

#[test]
fn crafted_files_get_the_right_refusal_fast_and_leave_nothing() {
    let r = root("bomb"); let p = test_parts(5000, 4); let recs = sample_recs(6); let base = pieces(&p, "Bomb", &recs);
    let before = rss();
    let run = |name: &str, bytes: Vec<u8>| -> Result<crate::WorldMeta, SaveError> { let t = Instant::now(); let o = try_import(&r, "x.world", &bytes); assert!(t.elapsed() < Duration::from_secs(1), "{name} took {:?}", t.elapsed()); if o.is_err() { assert_eq!(world_count(&r), 0, "{name} left a world"); assert_eq!(imports_left(&r), 0, "{name} left staging files"); } o };
    let with = |f: &dyn Fn(&mut Vec<Sec>)| { let mut s = vec![sec_raw(K_META, base.meta.clone()), sec_zstd(K_THUMB, &base.thumb, 3).unwrap(), sec_zstd(K_RULES, &base.rules, 3).unwrap(), sec_zstd(K_HISTORY, &base.hist, 3).unwrap(), sec_zstd(K_STATE, &base.state, 3).unwrap(), sec_raw(K_CHUNKS, base.chunks.clone())]; f(&mut s); wsfile::build(F_WORLD, &s) };
    macro_rules! refused { ($name:literal, $bytes:expr) => { assert!(matches!(run($name, $bytes), Err(SaveError::Bad(_))), "{} was not refused as damaged", $name) }; }
    // Lies about the unpacked size, in both directions.
    refused!("raw_len too small", with(&|s| s[4].raw_len -= 1));
    refused!("raw_len too large", with(&|s| s[4].raw_len += 1));
    assert!(matches!(run("raw_len over the cap", with(&|s| s[4].raw_len = CAP_STATE + 1)), Err(SaveError::TooBig)));
    // A small frame that unpacks to far more than it claims: stopped at the claim, never unpacked in full.
    let zeros = zero_bomb(1024); assert!(zeros.len() < 256 << 10, "{}", zeros.len());
    refused!("zip bomb, small claim", with(&|s| s[2] = Sec { kind: K_RULES, codec: 1, raw_len: 1 << 20, stored_len: zeros.len() as u64, hash: wsfile::h64(&zeros), data: Some(zeros.clone()) }));
    refused!("zip bomb, claim at the cap", with(&|s| s[2] = Sec { kind: K_RULES, codec: 1, raw_len: CAP_RULES, stored_len: zeros.len() as u64, hash: wsfile::h64(&zeros), data: Some(zeros.clone()) }));
    // Two frames in one section, and bytes after the frame.
    let two = { let mut a = zstd::bulk::compress(&base.state[..base.state.len() / 2], 3).unwrap(); a.extend(zstd::bulk::compress(&base.state[base.state.len() / 2..], 3).unwrap()); a };
    refused!("two frames", with(&|s| s[4] = Sec { kind: K_STATE, codec: 1, raw_len: base.state.len() as u64, stored_len: two.len() as u64, hash: wsfile::h64(&two), data: Some(two.clone()) }));
    let junk = { let mut a = zstd::bulk::compress(&base.state, 3).unwrap(); a.extend_from_slice(b"extra"); a };
    refused!("bytes after the frame", with(&|s| s[4] = Sec { kind: K_STATE, codec: 1, raw_len: base.state.len() as u64, stored_len: junk.len() as u64, hash: wsfile::h64(&junk), data: Some(junk.clone()) }));
    // Table games: overlap, gap, order, duplicates, flags, versions.
    let good = seal(&base);
    let edit = |f: &dyn Fn(&mut Vec<u8>)| { let mut b = good.clone(); f(&mut b); reseal(&mut b); b };
    let ent = |i: usize| HEAD + ENTRY * i;
    refused!("overlapping sections", edit(&|b| { let o = u64::from_le_bytes(b[ent(3) + 8..ent(3) + 16].try_into().unwrap()) - 8; b[ent(3) + 8..ent(3) + 16].copy_from_slice(&o.to_le_bytes()); }));
    refused!("section past the end", edit(&|b| { let l = u64::MAX / 2; b[ent(5) + 16..ent(5) + 24].copy_from_slice(&l.to_le_bytes()); }));
    refused!("duplicate section", edit(&|b| { b[ent(3)] = K_RULES as u8; }));
    refused!("reserved flags", edit(&|b| { b[12] = 1; }));
    refused!("zero sections", edit(&|b| { b[11] = 0; }));
    refused!("wrong file kind", edit(&|b| { b[10] = F_CREATION; }));
    refused!("length field", edit(&|b| { b[16] ^= 1; }));
    refused!("card not first", with(&|s| s.swap(0, 1)));
    refused!("missing part", with(&|s| { s.remove(3); }));
    refused!("terrain compressed", with(&|s| { let z = zstd::bulk::compress(&base.chunks, 3).unwrap(); s[5] = Sec { kind: K_CHUNKS, codec: 1, raw_len: base.chunks.len() as u64, stored_len: z.len() as u64, hash: wsfile::h64(&z), data: Some(z) }; }));
    assert!(matches!(run("schema 999", edit(&|b| { b[ent(2) + 2..ent(2) + 4].copy_from_slice(&999u16.to_le_bytes()); })), Err(SaveError::Newer)));
    assert!(matches!(run("format 2", edit(&|b| { b[8] = 2; })), Err(SaveError::Newer)));
    assert!(matches!(run("unknown required section", with(&|s| s.push(sec_raw(30, vec![1, 2, 3])))), Err(SaveError::Newer)));
    assert!(matches!(run("17 sections", { let mut b = good.clone(); b[11] = 17; b }), Err(SaveError::Bad(_))));
    // An unknown section that says it may be skipped is skipped.
    let opt = { let mut b = with(&|s| s.push(sec_raw(30, vec![1, 2, 3]))); b[ent(6) + 5] = 1; reseal(&mut b); b };
    let ok = run("optional unknown section", opt).unwrap(); fs::remove_dir_all(worlds_dir(&r).join(ok.id)).unwrap();

    // Terrain records.
    let chunks = |f: &dyn Fn(&mut Vec<(Key, Vec<u8>)>)| { let mut v = recs.clone(); f(&mut v); let mut x = pieces(&p, "Bomb", &v); x.meta = base.meta.clone(); seal(&x) };
    refused!("unsorted records", chunks(&|v| v.swap(1, 2)));
    refused!("duplicate record", chunks(&|v| { let d = v[1].clone(); v.insert(1, d); }));
    let raw_chunks = |f: &dyn Fn(&mut Vec<u8>)| { let mut x = pieces(&p, "Bomb", &recs); f(&mut x.chunks); seal(&x) };
    refused!("record of a checkpoint", raw_chunks(&|c| { c[12] = 1; }));
    refused!("record hash", raw_chunks(&|c| { let l = c.len() - 1; c[l] ^= 1; }));
    refused!("record cut short", raw_chunks(&|c| { c.truncate(c.len() - 5); }));
    refused!("record y 8", raw_chunks(&|c| { c[3] = 8; }));
    refused!("record far outside any world", raw_chunks(&|c| { c[4..8].copy_from_slice(&(region::MAX_COORD + 1).to_le_bytes()); }));
    refused!("record size over the cap", raw_chunks(&|c| { c[16..20].copy_from_slice(&(region::RAW_CAP as u32 + 1).to_le_bytes()); }));
    assert!(matches!(run("record schema 9", raw_chunks(&|c| { c[1] = 9; })), Err(SaveError::Newer)));
    // A record that is intact but not a section, or a bomb, is dropped: that piece regrows from the seed.
    let bomb = zero_bomb(512); assert!(bomb.len() < region::STORED_CAP);
    let mut c = Vec::new(); region::push_record(&mut c, (0, 0, 0), 0, 1000, &bomb); region::push_record(&mut c, (0, 0, 1), 0, 3, &region::compress(&[1, 2, 3]).unwrap()); region::push_record(&mut c, (0, 0, 2), 0, recs[0].1.len() as u32, &region::compress(&recs[0].1).unwrap());
    let mut x = pieces(&p, "Bomb", &[]); x.chunks = c;
    let m = run("bomb and nonsense records", seal(&x)).unwrap();
    let (s, _) = open_in(&r, &m.id).unwrap(); assert!(s.section(SectionPos::new(0, 0, 0)).is_none() && s.section(SectionPos::new(0, 1, 0)).is_none()); assert!(eq(&s.section(SectionPos::new(0, 2, 0)).unwrap(), &Section::decode(&recs[0].1).unwrap())); drop(s);
    fs::remove_dir_all(worlds_dir(&r).join(m.id)).unwrap();
    // Block ids nobody defined (7000, an unused runtime id, a shipped id past the table) become stone; the rest stays.
    let stone = model::Remap::current(&[]).map(7000); assert!(stone != 0 && stone != 7000);
    let mut cells = vec![Cell::new(BlockId(1)); SECTION_VOLUME]; cells[0] = Cell::new(BlockId(7000)); cells[1] = Cell::with(BlockId(FIRST_RUNTIME_BLOCK + 900), 3, 2); cells[2] = Cell::new(BlockId(3000)); cells[3] = Cell::new(BlockId(RUNTIME_ID));
    let m = run("unknown block ids", seal(&pieces(&p, "Ids", &[((3, 3, 3), bytes_of(&Section::from_cells(&cells)))]))).unwrap();
    let (s, _) = open_in(&r, &m.id).unwrap(); let got = s.section(SectionPos::new(3, 3, 3)).unwrap();
    assert_eq!((got.get(0), got.get(1), got.get(2), got.get(3), got.get(4)), (Cell::new(BlockId(stone)), Cell::with(BlockId(stone), 3, 2), Cell::new(BlockId(stone)), Cell::new(BlockId(RUNTIME_ID)), Cell::new(BlockId(1)))); drop(s);
    fs::remove_dir_all(worlds_dir(&r).join(m.id)).unwrap();
    // Outside the world's size: dropped. (Small island = 512 blocks each way = columns -16..16.)
    let mut small = p.clone(); small.settings.size = WorldSize::Small;
    let m = run("outside a small world", seal(&pieces(&small, "Small", &[((-17, 0, 0), recs[0].1.clone()), ((0, 0, 0), recs[0].1.clone()), ((15, 15, 7), recs[0].1.clone()), ((16, 0, 0), recs[0].1.clone())]))).unwrap();
    let (s, _) = open_in(&r, &m.id).unwrap(); assert!(s.section(SectionPos::new(-17, 0, 0)).is_none() && s.section(SectionPos::new(16, 0, 0)).is_none() && s.section(SectionPos::new(0, 0, 0)).is_some() && s.section(SectionPos::new(15, 7, 15)).is_some()); drop(s);
    fs::remove_dir_all(worlds_dir(&r).join(m.id)).unwrap();

    // Rules and state.
    let rules = |f: &dyn Fn(&mut WorldParts)| { let mut q = p.clone(); f(&mut q); let mut x = pieces(&p, "Bomb", &recs); x.rules = model::enc_rules(&model::current_keys(), &q); seal(&x) };
    refused!("runtime block id 7000", rules(&|q| q.creations[0].0 = 7000));
    refused!("runtime block id below 4096", rules(&|q| q.creations[0].0 = 12));
    refused!("duplicate runtime id", rules(&|q| q.creations.push((RUNTIME_ID, test_block("test_other")))));
    refused!("duplicate key", rules(&|q| q.creations.push((RUNTIME_ID + 1, test_block("test_glow_moss")))));
    refused!("17 rules on one block", rules(&|q| if let Creation::Block(d) = &mut q.creations[0].1 { d.rules = vec![Rule::new(Trigger::Placed, &[], &[Effect::Consume]); 17]; }));
    refused!("33 rules in one law", rules(&|q| q.laws[0].rules = vec![LawRule { host: Sel::default(), rule: Rule::new(Trigger::Placed, &[], &[Effect::Consume]) }; 33]));
    let raw_rules = |f: &dyn Fn(&mut Vec<u8>)| { let mut x = pieces(&p, "Bomb", &recs); f(&mut x.rules); seal(&x) };
    let nk = model::current_keys().len(); let key_bytes: usize = 4 + model::current_keys().iter().map(|k| k.len() + 1).sum::<usize>();
    refused!("2^32 keys", raw_rules(&|b| b[..4].copy_from_slice(&u32::MAX.to_le_bytes())));
    refused!("4097 keys", raw_rules(&|b| { let mut o = 4097u32.to_le_bytes().to_vec(); for i in 0..4097 { let k = format!("k{i}"); o.push(k.len() as u8); o.extend_from_slice(k.as_bytes()); } o.extend_from_slice(&b[key_bytes..]); *b = o; }));
    refused!("key with a slash", raw_rules(&|b| { b[5] = b'/'; }));
    refused!("2^32 creations", raw_rules(&|b| b[key_bytes..key_bytes + 4].copy_from_slice(&u32::MAX.to_le_bytes())));
    refused!("creation frame longer than the section", raw_rules(&|b| b[key_bytes + 4..key_bytes + 8].copy_from_slice(&100_000u32.to_le_bytes())));
    refused!("2^32 tags inside a creation", raw_rules(&|b| {
        let mut c = postcard::to_stdvec(&p.creations[0]).unwrap();
        let at = c.windows(7).position(|w| w == [1, 5, b'p', b'l', b'a', b'n', b't']).unwrap(); c.splice(at..at + 1, [0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        b.truncate(key_bytes); b.extend_from_slice(&1u32.to_le_bytes()); b.extend_from_slice(&(c.len() as u32).to_le_bytes()); b.extend_from_slice(&c); b.extend_from_slice(&0u32.to_le_bytes());
    }));
    refused!("garbage after the laws", raw_rules(&|b| b.push(0)));
    assert!(nk > 10);
    let state = |f: &dyn Fn(&mut Vec<u8>)| { let mut x = pieces(&p, "Bomb", &recs); f(&mut x.state); seal(&x) };
    refused!("tick past 2^40", state(&|b| b[..8].copy_from_slice(&(model::MAX_TICK + 1).to_le_bytes())));
    refused!("33 state parts", state(&|b| b[8..12].copy_from_slice(&33u32.to_le_bytes())));
    refused!("state part with a path for a name", state(&|b| { b[13] = b'/'; }));
    refused!("state part longer than the file", state(&|b| { let at = 12 + 1 + 3; b[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes()); }));
    let named = |blobs: Vec<(String, Vec<u8>)>| { let mut x = pieces(&p, "Bomb", &recs); let mut o = p.tick.to_le_bytes().to_vec(); o.extend_from_slice(&(blobs.len() as u32).to_le_bytes()); for (n, d) in &blobs { o.push(n.len() as u8); o.extend_from_slice(n.as_bytes()); o.extend_from_slice(&(d.len() as u32).to_le_bytes()); o.extend_from_slice(d); } x.state = o; seal(&x) };
    refused!("two state parts with one name", named(vec![("sim".into(), vec![1]), ("sim".into(), vec![2])]));
    refused!("state part over 16 MiB", named(vec![("sim".into(), vec![0; model::CAP_BLOB + 1])]));
    // The card.
    let card = |f: &dyn Fn(&mut MetaV1)| { let mut m = MetaV1 { world_id: [7; 16], name: "Card".into(), author: "Mira".into(), ..Default::default() }; m.refresh(&p); f(&mut m); let mut x = pieces(&p, "Bomb", &recs); x.meta = m.encode(); seal(&x) };
    assert!(matches!(run("terrain version from the future", card(&|m| m.gen_version = 9)), Err(SaveError::Newer)));
    refused!("terrain version 0", card(&|m| m.gen_version = 0));
    refused!("33 ancestors", card(&|m| { m.lineage.ancestors = vec![Default::default(); 33]; m.lineage.depth = 40; }));
    refused!("depth below ancestors", card(&|m| { m.lineage.ancestors = vec![Default::default(); 3]; m.lineage.depth = 1; }));
    refused!("options that do not decode", card(&|m| m.settings = model::Blob(vec![0xFF; 40])));
    refused!("card with bytes left over", { let mut x = pieces(&p, "Bomb", &recs); x.meta.push(0); seal(&x) });
    // More new names than any world needs.
    let flood = { let mut q = p.clone(); q.history = (0..40_000u32).map(|i| { let mut e = entry(i, 1); e.cause.thing = Some(Thing::item(Sym::NONE)); e }).collect(); let mut x = pieces(&p, "Bomb", &recs);
        let one = postcard::to_stdvec(&q.history[0]).unwrap(); let at = one.windows(2).rposition(|w| w == [1, 0]).unwrap(); // Some(Thing { kind: Item(1), key: "" })
        let mut o = 40_000u32.to_le_bytes().to_vec(); for i in 0..40_000u32 { let mut e = one.clone(); let k = format!("flood_key_{i}"); e.splice(at + 1..at + 2, std::iter::once(k.len() as u8).chain(k.bytes())); o.extend_from_slice(&(e.len() as u32).to_le_bytes()); o.extend_from_slice(&e); } x.hist = o; seal(&x) };
    assert!(matches!(run("40,000 new keys", flood), Err(SaveError::TooBig)));
    // Hostile text is cleaned, not refused.
    let hostile = format!("Moon\u{202E}\u{0} Cult{}{}", "\u{0336}".repeat(500), "x".repeat(10_000));
    let m = run("hostile name", card(&|m| { m.name = hostile.clone(); m.author = "\u{0}\u{1}\u{2}".into(); m.headlines = vec!["a\u{202E}b".into(), "\u{7}".into(), "ok".into(), "four".into()]; })).unwrap();
    assert!(m.name.starts_with("Moon Cult") && m.name.chars().filter(|c| !('\u{0300}'..='\u{036F}').contains(c)).count() <= 48 && m.forked_from.as_deref() == Some(m.name.as_str()));
    assert_eq!(read_card(&worlds_dir(&r).join(&m.id)).unwrap().lineage.ancestors[0].author, "Someone");
    let m2 = run("blank name", card(&|m| m.name = "\u{0}\u{200B}\u{202E}".into())).unwrap(); assert_eq!(m2.name, "Unnamed world");
    // Out-of-range numbers are clamped.
    let mut wild = p.clone(); wild.settings.gravity_pct = 60_000; wild.settings.day_minutes = 0; wild.settings.villager_count = 9999; wild.laws[0].strength = 255; wild.history[0].weight = 255; wild.history[1].tick = u64::MAX / 2; wild.history[2].law = Some(LawId(999));
    if let Creation::Block(d) = &mut wild.creations[0].1 { d.props.0[Prop::Glow as usize] = 255; d.name = "Glow\u{202E} moss".into(); }
    let m3 = run("wild numbers", seal(&pieces(&wild, "Wild", &recs))).unwrap(); let (s, got) = open_in(&r, &m3.id).unwrap(); drop(s);
    assert_eq!((got.settings.gravity_pct, got.settings.day_minutes, got.settings.villager_count, got.laws[0].strength, got.history[0].weight, got.history[1].tick, got.history[2].law), (300, 2, 64, 100, 100, 5000, None));
    if let Creation::Block(d) = &got.creations[0].1 { assert_eq!((d.props.get(Prop::Glow), d.name.as_str()), (100, "Glow moss")); } else { panic!() }
    // A creation that takes the key of shipped content, or refers to nothing real, is dropped; the world still loads.
    let mut shadow = p.clone(); shadow.creations.push((RUNTIME_ID + 1, test_block(block_key(1).as_str()))); shadow.laws.push(Law { id: LawId(2), key: Sym::new("test_empty_law"), name: "Nothing".into(), ..Default::default() });
    let m4 = run("shadowing creation", seal(&pieces(&shadow, "Shadow", &recs))).unwrap(); let (s, got) = open_in(&r, &m4.id).unwrap(); drop(s);
    assert_eq!((got.creations.len(), got.laws.len()), (1, 1));
    let grown = rss().saturating_sub(before);
    println!("bomb corpus: peak RSS grew by {} MiB", grown >> 20);
    assert!(grown < 192 << 20, "peak memory grew by {} MiB", grown >> 20);
    done(&r);
}

#[test]
fn thousands_of_fuzzed_files_no_panic_bounded_memory() {
    let r = root("fuzz"); let p = test_parts(5000, 6); let recs = sample_recs(8); let base = pieces(&p, "Fuzz", &recs); let good = seal(&base);
    let before = rss(); let mut rng = Rng::from_seed(2026); let (mut ok, mut refused) = (0u32, 0u32); let t0 = Instant::now();
    let mutate = |b: &mut Vec<u8>, rng: &mut Rng| { if b.is_empty() { return; } for _ in 0..1 + rng.below(4) { if b.is_empty() { break; } let i = rng.below(b.len() as u32) as usize; match rng.below(7) {
        0 => b[i] ^= 1 << rng.below(8), 1 => b[i] = rng.below(256) as u8, 2 => b[i] = [0, 1, 0x7F, 0x80, 0xFF][rng.below(5) as usize],
        3 => { let n = rng.below(40) as usize; b.splice(i..i, (0..n).map(|_| rng.below(256) as u8)); } 4 => { let n = (rng.below(40) as usize).min(b.len() - i); b.drain(i..i + n); }
        5 => { let n = (4usize).min(b.len() - i); let v = [u32::MAX, 0, 1 << 31, 65_536][rng.below(4) as usize].to_le_bytes(); b[i..i + n].copy_from_slice(&v[..n]); } _ => b.truncate(i) } } };
    for i in 0..6000u32 {
        let bytes = match i % 6 {
            // Raw damage: almost always stopped by a hash.
            0 => { let mut b = good.clone(); mutate(&mut b, &mut rng); b }
            // Damage inside one unpacked section, sealed again with correct hashes.
            1 => { let mut x = pieces(&p, "Fuzz", &recs); mutate(&mut x.rules, &mut rng); seal(&x) }
            2 => { let mut x = pieces(&p, "Fuzz", &recs); mutate(if rng.below(2) == 0 { &mut x.hist } else { &mut x.state }, &mut rng); seal(&x) }
            3 => { let mut x = pieces(&p, "Fuzz", &recs); mutate(&mut x.meta, &mut rng); if rng.below(3) == 0 { mutate(&mut x.thumb, &mut rng); } seal(&x) }
            // Damage to the record stream, and to the voxel bytes inside correctly sealed records.
            4 => { let mut x = pieces(&p, "Fuzz", &recs); mutate(&mut x.chunks, &mut rng); seal(&x) }
            _ => { let mut v = recs.clone(); let j = rng.below(v.len() as u32) as usize; mutate(&mut v[j].1, &mut rng); if v[j].1.is_empty() { v[j].1.push(0); } seal(&pieces(&p, "Fuzz", &v)) }
        };
        match try_import(&r, "z.world", &bytes) {
            Ok(m) => { ok += 1; let (s, parts) = open_in(&r, &m.id).expect("an accepted world must open"); assert!(parts.tick <= model::MAX_TICK);
                for (k, _) in &recs { let _ = s.section(pos(*k)); } drop(s); let _ = fs::remove_dir_all(worlds_dir(&r).join(m.id)); }
            Err(_) => refused += 1,
        }
    }
    assert_eq!(world_count(&r), 0); assert_eq!(imports_left(&r), 0);
    let grown = rss().saturating_sub(before);
    println!("fuzz: 6000 files in {:?}, {ok} accepted, {refused} refused, peak RSS grew {} MiB", t0.elapsed(), grown >> 20);
    assert!(ok > 200 && refused > 3000, "the fuzzer is not reaching both outcomes: {ok} ok, {refused} refused");
    assert!(grown < 256 << 20, "peak memory grew by {} MiB", grown >> 20);
    // The local files get the same treatment: a store must open or refuse, never panic.
    let (id, _, _) = sample_world(&r, "Local", 12); let dir = worlds_dir(&r).join(&id);
    let files: Vec<(PathBuf, Vec<u8>)> = [state_path(&dir), prev_path(&dir)].into_iter().chain(fs::read_dir(dir.join("regions")).unwrap().flatten().map(|e| e.path())).map(|f| { let b = fs::read(&f).unwrap(); (f, b) }).collect();
    for _ in 0..600 {
        for (f, b) in &files { let _ = fs::remove_file(f); let mut x = b.clone(); if rng.below(3) == 0 { mutate(&mut x, &mut rng); } fs::write(f, &x).unwrap(); }
        if let Ok((s, _)) = open_in(&r, &id) { for k in keys(12) { let _ = s.section(pos(k)); } let _ = s.save(test_parts(1, 1), vec![(SectionPos::new(0, 0, 0), sec(1))], None); s.flush(); }
        let _ = share::list_in(&r); let _ = share::thumb_in(&r, &id);
    }
    done(&r);
}

#[test]
fn nothing_private_is_in_a_shared_file() {
    let r = root("secret"); let canary = "CANARY-9f3a-do-not-leak-0042";
    unsafe { std::env::set_var("GAME_AI_KEY", canary) };
    settings::save_in(&r, &AppSettings { profile: PlayerProfile { name: "Mira".into(), ..Default::default() }, ai_model: "claude-haiku-5-5".into(), ..Default::default() }).unwrap();
    let (id, _, _) = sample_world(&r, "Open book", 10); let f = r.join("s.world");
    share::export_in(&r, &id, &f).unwrap();
    let o = wsfile::open(&f, F_WORLD, MAX_WORLD_FILE).unwrap(); let mut all = fs::read(&f).unwrap();
    for k in [K_META, K_THUMB, K_RULES, K_HISTORY, K_STATE] { all.extend(o.raw(k).unwrap()); }
    let e = o.entry(K_CHUNKS).unwrap(); let chunks = o.stored(e).unwrap(); let mut at = 0;
    while at < chunks.len() { let h = region::parse_head(&chunks[at..at + 32]).unwrap(); all.extend(region::decompress(&chunks[at + 32..at + 32 + h.stored as usize], h.raw).unwrap()); at += 32 + h.stored as usize; }
    let mut needles = vec![canary.to_string(), r.to_string_lossy().into_owned(), "claude-haiku".into(), "settings".into()];
    for v in ["HOME", "USER", "LOGNAME"] { if let Ok(x) = std::env::var(v) && x.len() >= 3 { needles.push(x); } }
    let mut host = [0u8; 256]; if unsafe { libc::gethostname(host.as_mut_ptr().cast(), 255) } == 0 { let h = String::from_utf8_lossy(&host[..host.iter().position(|b| *b == 0).unwrap_or(0)]).into_owned(); if h.len() >= 3 { needles.push(h); } }
    for n in &needles { assert!(!all.windows(n.len()).any(|w| w == n.as_bytes()), "the shared file contains {n:?}"); }
    // If another system ever put the key into its state, the export is refused instead of leaking it.
    let (s, mut parts) = open_in(&r, &id).unwrap(); parts.state.push(("ai".into(), format!("key={canary}").into_bytes()));
    assert!(s.save(parts, vec![], None)); drop(s);
    assert!(matches!(share::export_in(&r, &id, &r.join("leak.world")), Err(SaveError::Bad(_)))); assert!(!r.join("leak.world").exists());
    done(&r);
}

#[test]
fn a_content_update_moves_block_ids_without_losing_the_world() {
    let r = root("migrate"); let cur = model::current_keys(); assert!(cur.len() > 6);
    let s = create_in(&r, "Old save", &test_parts(0, 0)).unwrap(); let id = s.id().to_string(); let dir = worlds_dir(&r).join(&id);
    // The section as an older build would have stored it: ids 2 and 3 swapped, id `n` a block that no longer exists.
    let n = cur.len() as u16;
    let mut cells = vec![Cell::new(BlockId(1)); SECTION_VOLUME]; cells[0] = Cell::new(BlockId(2)); cells[1] = Cell::with(BlockId(3), 5, 1); cells[2] = Cell::new(BlockId(n)); cells[3] = Cell::new(BlockId(RUNTIME_ID));
    let p = test_parts(700, 3);
    assert!(s.save(p.clone(), vec![(SectionPos::new(4, 2, -9), Arc::new(Section::from_cells(&cells))), (SectionPos::new(40, 1, 40), sec(1))], Some(model::gradient(3)))); s.flush(); drop(s);
    let mut old: Vec<String> = cur.to_vec(); old.swap(2, 3); old.push("block_from_the_past".into());
    let l = read_state(&state_path(&dir)).unwrap();
    let secs = [sec_raw(K_META, l.meta.encode()), sec_zstd(K_RULES, &model::enc_rules(&old, &l.parts), 3).unwrap(), sec_zstd(K_HISTORY, &model::enc_history(&l.parts.history), 3).unwrap(), sec_zstd(K_STATE, &model::enc_state(l.parts.tick, &l.parts.state), 3).unwrap()];
    commit_state(&dir, &wsfile::build(F_LOCAL, &secs), true).unwrap();
    assert!(!share::has_backup_in(&r, &id));
    let (s, parts) = open_in(&r, &id).unwrap();
    assert_eq!(s.take_notices(), vec![Notice::ContentUpdated]); assert!(same(&parts, &norm(&p)));
    let got = s.section(SectionPos::new(4, 2, -9)).unwrap(); let stone = model::Remap::current(&[]).map(60_000);
    assert_eq!((got.get(0), got.get(1), got.get(2), got.get(3), got.get(4)), (Cell::new(BlockId(3)), Cell::with(BlockId(2), 5, 1), Cell::new(BlockId(stone)), Cell::new(BlockId(RUNTIME_ID)), Cell::new(BlockId(1))));
    assert!(s.section(SectionPos::new(40, 1, 40)).is_some()); drop(s);
    assert!(share::has_backup_in(&r, &id)); assert_eq!(share::thumb_in(&r, &id).unwrap(), model::gradient(3)); assert_eq!(imports_left(&r), 0);
    // Second open: nothing to do.
    let (s, _) = open_in(&r, &id).unwrap(); assert!(s.take_notices().is_empty()); assert_eq!(s.section(SectionPos::new(4, 2, -9)).unwrap().get(0), Cell::new(BlockId(3))); drop(s);
    // A migration cut between its two renames leaves the world only in backups/: opening or listing puts it back.
    fs::remove_dir_all(&dir).unwrap(); assert_eq!(share::list_in(&r).len(), 1); assert!(dir.is_dir() && !share::has_backup_in(&r, &id));
    let (s, _) = open_in(&r, &id).unwrap(); assert_eq!(s.take_notices(), vec![Notice::ContentUpdated]); drop(s);
    share::restore_backup_in(&r, &id).unwrap(); assert!(!share::has_backup_in(&r, &id));
    done(&r);
}

// ---------- creations, settings ----------
#[test]
fn creation_files_and_library() {
    let r = root("lib"); let c = test_block("test_glow_moss");
    let building = Creation::Building(StructureDef { key: Sym::new("test_hut"), name: "Hut".into(), size: (2, 1, 2), palette: vec![Sym::NONE, block_key(1), Sym::new("test_glow_moss")], layers: vec![vec!["ab".into(), "b.".into()]], origin: Origin::Imported, ..Default::default() });
    creations::library_add_in(&r, std::slice::from_ref(&c)).unwrap(); creations::library_add_in(&r, std::slice::from_ref(&c)).unwrap();
    assert_eq!(fs::read_dir(r.join("creations")).unwrap().count(), 1, "the same creation twice must be one file");
    creations::library_add_in(&r, &[building.clone(), c.clone()]).unwrap();
    let lib = creations::library_in(&r); assert_eq!(lib.len(), 2); assert_eq!(lib[0].name(), "Glow moss"); assert_eq!(lib[1], building);
    let with_deps = creations::library_get_in(&r, building.thing()).unwrap(); assert_eq!(with_deps.len(), 2); assert_eq!(with_deps[1].thing(), c.thing());
    let f = r.join("moss.wscreation"); creations::export_in(&r, std::slice::from_ref(&c), &f).unwrap();
    let back = creations::import(&f).unwrap(); assert_eq!(back.len(), 1); assert_eq!(back[0].thing(), c.thing());
    let good = fs::read(&f).unwrap();
    for at in 0..good.len() { let mut b = good.clone(); b[at] ^= 0x10; fs::write(&f, &b).unwrap(); assert!(creations::import(&f).is_err(), "flip at {at}"); }
    for cut in 0..good.len() { fs::write(&f, &good[..cut]).unwrap(); assert!(creations::import(&f).is_err()); }
    // Sealed correctly but hostile inside.
    let seal_c = |defs: &[u8]| wsfile::build(F_CREATION, &[sec_raw(K_META, postcard::to_stdvec(&("n", "a", ThingKind::Block, [0u8; 16], 0u32, 1u8)).unwrap()), sec_zstd(K_DEFS, defs, 3).unwrap()]);
    let frame = |list: &[Creation]| { let mut o = (list.len() as u32).to_le_bytes().to_vec(); for c in list { let b = postcard::to_stdvec(c).unwrap(); o.extend_from_slice(&(b.len() as u32).to_le_bytes()); o.extend_from_slice(&b); } o };
    let imp = |bytes: Vec<u8>| { fs::write(&f, bytes).unwrap(); creations::import(&f) };
    assert_eq!(imp(seal_c(&frame(std::slice::from_ref(&c)))).unwrap()[0].thing(), c.thing());
    assert!(imp(seal_c(&frame(&[test_block(block_key(1).as_str())]))).is_err(), "must not replace shipped content");
    assert!(imp(seal_c(&frame(&vec![c.clone(); 2]))).is_err(), "duplicate keys");
    assert!(imp(seal_c(&frame(&(0..33).map(|i| test_block(&format!("test_b{i}"))).collect::<Vec<_>>()))).is_err(), "33 definitions");
    assert!(imp(seal_c(&0u32.to_le_bytes())).is_err() && imp(seal_c(&u32::MAX.to_le_bytes())).is_err() && imp(seal_c(&[])).is_err());
    assert!(imp(wsfile::build(F_WORLD, &[sec_raw(K_META, vec![])])).is_err());
    let mut nameless = test_block("test_nameless"); if let Creation::Block(d) = &mut nameless { d.name = "\u{0}".into(); } assert!(imp(seal_c(&frame(&[nameless]))).is_err());
    let mut rng = Rng::from_seed(8); let base = frame(&[building.clone(), c.clone()]);
    for _ in 0..2000 { let mut b = base.clone(); for _ in 0..1 + rng.below(3) { let i = rng.below(b.len() as u32) as usize; if rng.below(5) == 0 { b.truncate(i) } else if !b.is_empty() { let i = i.min(b.len() - 1); b[i] = rng.below(256) as u8 } } let _ = imp(seal_c(&b)); }
    // A damaged library file is skipped, not deleted and not fatal.
    let any = fs::read_dir(r.join("creations")).unwrap().flatten().next().unwrap().path(); let keep = fs::read(&any).unwrap(); fs::write(&any, &keep[..keep.len() / 2]).unwrap();
    assert_eq!(creations::library_in(&r).len(), 1); fs::write(&any, &keep).unwrap();
    fs::write(r.join("creations").join("../../evil.wscreation".replace('/', "_")), &keep).unwrap(); assert_eq!(creations::library_in(&r).len(), 2, "only hash-named files are library files");
    creations::library_remove_in(&r, c.thing()).unwrap();
    assert_eq!(creations::library_in(&r).len(), 1); assert_eq!(fs::read_dir(r.join("trash")).unwrap().count(), 1);
    done(&r);
}
#[test]
fn settings_and_presets() {
    let r = root("settings");
    assert_eq!(settings::load_in(&r), AppSettings::default());
    let mut s = AppSettings { view_chunks: 9, fps_cap: 120, vol_music: 33, invert_y: true, keys: vec![(Action::Jump, 49), (Action::Fuse, 3)], last_world: Uuid::new().to_string(), ai_model: "claude-haiku-5-5".into(), ..Default::default() };
    s.profile.name = "Mira".into(); s.profile.look.hair = 0x123456; s.color_vision = ColorVision::Tritan;
    settings::save_in(&r, &s).unwrap(); assert_eq!(settings::load_in(&r), s);
    let text = fs::read_to_string(r.join("settings.ron")).unwrap(); assert!(text.contains("version: 1") && !text.to_lowercase().contains("key:"), "{text}");
    // Out of range in the file: clamped. Unknown fields: ignored.
    fs::write(r.join("settings.ron"), "(version: 7, future_field: 3, settings: (view_chunks: 200, fps_cap: 5, fov: 255, vol_master: 250, ui_scale_pct: 3, mouse_sensitivity_pct: 0, last_world: \"../../x\", ai_model: \"a b\\n\", profile: (name: \"\\u{202e}\\u{0}\", look: (skin: 0xFFFFFFFF, height_pct: 1)), keys: [(Jump, 1), (Jump, 2)]))").unwrap();
    let c = settings::load_in(&r);
    assert_eq!((c.view_chunks, c.fps_cap, c.fov, c.vol_master, c.ui_scale_pct, c.mouse_sensitivity_pct, c.last_world.as_str(), c.ai_model.as_str(), c.profile.name.as_str(), c.profile.look.skin, c.profile.look.height_pct, c.keys.len()), (16, 30, 110, 100, 80, 10, "", "", "Wanderer", 0xFFFFFF, 50, 1));
    assert_eq!(c.vol_music, AppSettings::default().vol_music);
    fs::write(r.join("settings.ron"), "this is not (ron").unwrap();
    assert_eq!(settings::load_in(&r), AppSettings::default()); assert!(r.join("settings.bad.ron").exists() && !r.join("settings.ron").exists());
    fs::write(r.join("settings.ron"), vec![b'('; 300_000]).unwrap(); assert_eq!(settings::load_in(&r), AppSettings::default());
    // Presets.
    let w = WorldSettings { gravity_pct: 40, director: DirectorKind::Trickster, strange_truth: "Rivers flow uphill".into(), ..Default::default() };
    settings::save_preset_in(&r, "Low  gravity\u{202E}", &w).unwrap(); settings::save_preset_in(&r, "../../../etc/passwd", &WorldSettings { gravity_pct: 9999, ..Default::default() }).unwrap();
    let ps = settings::presets_in(&r); assert_eq!(ps.len(), 2); assert_eq!((ps[0].0.as_str(), ps[0].1.gravity_pct), ("../../../etc/passwd", 300)); assert_eq!(ps[1], ("Low gravity".to_string(), w));
    assert!(fs::read_dir(r.join("presets")).unwrap().flatten().all(|e| e.file_name().len() == 20), "preset file names are hashes");
    settings::delete_preset_in(&r, "Low gravity").unwrap(); settings::delete_preset_in(&r, "never existed").unwrap(); assert_eq!(settings::presets_in(&r).len(), 1);
    done(&r);
}
#[test]
fn public_api_uses_the_temp_home_and_debounces_settings() {
    fsx::set_durable(false);
    assert!(crate::home().starts_with(std::env::temp_dir()), "even with no variable set, a test build must not see the real folder");
    let dir = std::env::temp_dir().join(format!("worldshaper-home-{}-{}", std::process::id(), Uuid::new()));
    unsafe { std::env::set_var("WORLDSHAPER_HOME", &dir) };
    let h = crate::home(); assert_eq!(h, dir);
    assert!(!fsx::system_trash_allowed());
    let mut s = crate::load_settings(); s.vol_ui = 17; s.profile.name = "Public".into();
    crate::save_settings(&s); assert_eq!(crate::load_settings().vol_ui, 17, "a waiting change must already be visible");
    crate::flush_settings(); assert_eq!(settings::load_in(&h).vol_ui, 17);
    s.vol_ui = 18; crate::save_settings(&s); std::thread::sleep(Duration::from_millis(1200)); assert_eq!(settings::load_in(&h).vol_ui, 18, "the debounced write did not happen");
    let st = crate::Store::create("Through the front door", &test_parts(0, 1)).unwrap(); let id = st.id().to_string();
    assert!(st.save(test_parts(40, 2), vec![(SectionPos::new(1, 1, 1), sec(5))], None)); drop(st);
    assert!(crate::list().iter().any(|m| m.id == id && m.name == "Through the front door"));
    assert_eq!(crate::thumb(&id).unwrap().len(), THUMB_BYTES);
    let f = h.join("front.world"); assert!(crate::export(&id, &f).unwrap() > 0);
    assert_eq!(crate::import_preview(&f).unwrap().author, "Public");
    let m = crate::import(&f).unwrap(); let fk = crate::fork(&id, "Forked").unwrap(); crate::rename(&fk.id, "Renamed").unwrap();
    let (st, parts) = crate::Store::open(&m.id).unwrap(); assert_eq!(parts.tick, 40); assert!(eq(&st.section(SectionPos::new(1, 1, 1)).unwrap(), &sec(5))); drop(st);
    for w in [&id, &m.id, &fk.id] { crate::trash(w).unwrap(); }
    assert!(!crate::list().iter().any(|x| x.id == id || x.id == m.id || x.id == fk.id));
    crate::library_add(&test_block("test_public_moss")).unwrap(); assert!(crate::library().iter().any(|c| c.thing().key.as_str() == "test_public_moss"));
    let cf = h.join("c.wscreation"); crate::export_creation(&test_block("test_public_moss"), &cf).unwrap(); assert_eq!(crate::import_creation(&cf).unwrap().name(), "Glow moss");
    crate::library_remove(Thing::block(Sym::new("test_public_moss"))).unwrap(); assert!(crate::library().is_empty());
    let _ = fs::remove_dir_all(&h);
}
#[test]
fn stale_import_folders_are_removed_but_running_ones_are_not() {
    let r = root("stale");
    let live = TmpDir::new(&r).unwrap(); fs::create_dir_all(r.join("imports/tmp-dead")).unwrap(); fs::write(r.join("imports/tmp-dead/x"), b"x").unwrap(); fs::create_dir_all(r.join("imports/keep")).unwrap();
    store::cleanup(&r, Duration::from_secs(3600)); assert!(r.join("imports/tmp-dead").exists(), "too young to judge");
    store::cleanup(&r, Duration::ZERO);
    assert!(!r.join("imports/tmp-dead").exists() && live.path.exists() && r.join("imports/keep").exists());
    let p = live.path.clone(); drop(live); assert!(!p.exists());
    done(&r);
}

/// The byte layout of what worlds contain. If this fails, a shared type changed shape: old worlds would not
/// load. Bump `wsfile::SCHEMA`, keep a decoder for the old layout, then update the number below.
#[test]
fn saved_layout_is_frozen() {
    let p = test_parts(123, 2); let mut h = blake3::Hasher::new();
    for c in &p.creations { h.update(&postcard::to_stdvec(c).unwrap()); } for w in &p.laws { h.update(&postcard::to_stdvec(w).unwrap()); } for e in &p.history { h.update(&postcard::to_stdvec(e).unwrap()); }
    h.update(&postcard::to_stdvec(&p.settings).unwrap());
    h.update(&postcard::to_stdvec(&(ItemDef::default(), SpeciesDef::default(), SpellDef::default(), StructureDef::default(), Rule::new(Trigger::Every { ticks: 20 }, &[Cond::Light { cmp: Cmp::Le, v: 6 }], &[Effect::Damage { who: Who::Other, amount: 2, kind: DamageKind::Pierce }]))).unwrap());
    h.update(&MetaV1::default().encode());
    let got = wsfile::first8(&h.finalize());
    assert_eq!(got, LAYOUT, "saved layout changed: see the comment on this test (new value {got:#018x})");
}
const LAYOUT: u64 = 0x5548_b83e_efac_f834;

/// Measured numbers for the report. Run alone: `cargo test --release -p ws-save bench -- --ignored --nocapture --test-threads=1`.
#[test] #[ignore]
fn bench_numbers() {
    let r = root("bench"); fsx::set_durable(true);
    let s = create_in(&r, "Bench", &test_parts(0, 0)).unwrap(); let id = s.id().to_string();
    let variants: Vec<Arc<Section>> = (0..64).map(sec).collect();
    let big = |n: usize, salt: usize| -> Vec<(SectionPos, Arc<Section>)> { (0..n).map(|i| (SectionPos::new((i % 100) as i32 - 50, (i / 100 % 8) as i32, (i / 800) as i32 - 3), variants[(i + salt) % 64].clone())).collect() };
    let mut parts = test_parts(72_000, 5000); parts.state[0].1 = (0..2_400_000u32).map(|i| (i / 7) as u8).collect();
    for (n, label) in [(150usize, "150 dirty (typical 30 s)"), (5000, "5,000 dirty (worst case)"), (150, "150 dirty again")] {
        let d = big(n, n); let p = parts.clone();
        let t = Instant::now(); assert!(s.save(p, d, None)); let call = t.elapsed();
        assert!(!s.save(parts.clone(), vec![], None), "second save must be refused while busy, not block");
        let t = Instant::now(); s.flush(); let SaveStatus::Saved { ms, bytes, .. } = s.status() else { panic!("{:?}", s.status()) };
        println!("{label}: save() call {:.3} ms on the caller, checkpoint {ms:.1} ms on the save thread ({} KiB), flush waited {:?}", call.as_secs_f64() * 1000.0, bytes >> 10, t.elapsed());
    }
    let mut calls: Vec<f64> = (0..200).map(|i| { let d = big(5000, i); let p = parts.clone(); let t = Instant::now(); let ok = s.save(p, d, None); let e = t.elapsed().as_secs_f64() * 1000.0; assert!(ok); s.flush(); e }).collect();
    calls.sort_by(|a, b| a.total_cmp(b)); println!("save() with 5,000 dirty sections, 200 calls: p50 {:.3} ms, p99 {:.3} ms, max {:.3} ms", calls[100], calls[197], calls[199]);
    drop(s);
    let t = Instant::now(); let (s, _) = open_in(&r, &id).unwrap(); let open = t.elapsed();
    let t = Instant::now(); let mut n = 0; for (p, _) in big(5000, 0) { if s.section(p).is_some() { n += 1; } } let read = t.elapsed();
    println!("open {:?}; read {n} sections in {:?} ({:.1} us each); world folder {} KiB", open, read, read.as_secs_f64() * 1e6 / n as f64, s.meta().bytes >> 10); drop(s);
    let f = r.join("bench.world"); let t = Instant::now(); let size = share::export_in(&r, &id, &f).unwrap(); let ex = t.elapsed();
    let t = Instant::now(); share::preview(&f).unwrap(); let pv = t.elapsed();
    let t = Instant::now(); let m = share::import_in(&r, &f).unwrap(); let im = t.elapsed();
    let t = Instant::now(); share::fork_in(&r, &m.id, "").unwrap(); let fk = t.elapsed();
    println!("export {} KiB in {:?}; preview {:?}; import {:?}; fork {:?}", size >> 10, ex, pv, im, fk);
    fsx::set_durable(false); done(&r);
}

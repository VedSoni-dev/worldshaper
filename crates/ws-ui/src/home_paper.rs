//! The menus as things from the valley (docs/ART_UI.md): the signpost on Home, the traveller's journal for
//! New World and Settings, and the Player sheet beside the live person. Behaviour and data are the v1 ones.
use super::{craft::*, main::{pick_grid, player_tab, tile, HomeUi, NewWorld, Screen, Start}, model::*, options::*, settings};
use crate::*;
use ws_types::*;

/// Where the journal (and every other big object) sits: the v1 sheet rect, so sizes match the design table.
pub(super) fn object_rect(ui: &Ui) -> Rect { sheet_rects(ui.canvas(), false).outer }

// ------------------------------------------------------------------ Home: the signpost

/// One board of the signpost in canvas points. Pure, so the hero scene can keep the ground behind it calm
/// and tests can click it. Index 0 = Play, 1..=5 the sheets, 6 = Quit.
pub fn signpost_boards(canvas: Rect) -> [Rect; 7] {
    let y0 = (canvas.h * 0.215).round();
    // Hand-built: no two boards the same length or sticking out the same way.
    let b = |x: f32, y: f32, w: f32, h: f32| Rect::new(x, y0 + y, w, h);
    [b(60.0, 0.0, 388.0, 82.0), b(96.0, 104.0, 258.0, 46.0), b(70.0, 160.0, 246.0, 46.0), b(102.0, 216.0, 286.0, 46.0), b(78.0, 272.0, 232.0, 46.0), b(104.0, 328.0, 214.0, 46.0), b(88.0, 400.0, 142.0, 36.0)]
}
/// The post the boards hang on.
pub fn signpost_post(canvas: Rect) -> Rect { let y0 = (canvas.h * 0.215).round(); Rect::new(122.0, y0 - 34.0, 22.0, canvas.h - y0 + 40.0) }

pub(super) fn signpost(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings) {
    // One strong object at a time: the post steps back while a journal, shelf or board is up.
    let away = ui.presence("signpost_away", h.screen().is_some());
    if away >= 0.995 { return; }
    let mut inner = |ui: &mut Ui| signpost_body(h, ui, data, app);
    if away > 0.005 { ui.with_alpha(1.0 - away, inner) } else { inner(ui) }
}

fn signpost_body(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings) {
    let c = ui.canvas();
    let last = data.worlds.iter().find(|w| w.id == app.last_world).or_else(|| data.worlds.iter().max_by_key(|w| w.last_played));
    // The post: one squared timber, lit on its left face, running down out of the frame into the ground.
    let post = signpost_post(c);
    // (The wood's grain runs along a sheet's length, so the post is a long sheet stood on end.)
    let c0 = post.center();
    ui.stuff(Rect::new(c0[0] - post.h * 0.5, c0[1] - post.w * 0.5, post.h, post.w), Stuff::Wood).rot(std::f32::consts::FRAC_PI_2).radius(2.0).tint(rgb(0xB79A84)).lift(4.0).thick(4.0).seed(5).draw();
    ui.stuff(Rect::new(post.x - 4.0, post.y - 6.0, post.w + 8.0, 9.0), Stuff::Wood).radius(2.0).tint(rgb(0xA98A72)).lift(2.0).thick(2.0).seed(6).draw();

    let boards = signpost_boards(c);
    let labels = ["Play", "New World", "My Worlds", "Import World", "Creations", "Settings", "Quit"];
    let mut clicked = None;
    for (i, (r, label)) in boards.iter().zip(labels).enumerate() {
        ui.push_id(("board", i), |ui| {
            let id = ui.id("b");
            if i == 0 { ui.focus_default(id); }
            let resp = ui.interact_r(id, *r, 3.0);
            let hot = resp.hovered || (resp.focused && ui.input_kind() != InputKind::Mouse);
            // The board you point at swings out on its pegs: a loose spring, one small overshoot.
            let t = ui.spring("swing", if hot { 1.0 } else { 0.0 }, 0.34, 0.45);
            let press = ui.spring("press", if resp.held { 1.0 } else { 0.0 }, 0.12, 0.8);
            let r = r.offset(0.0, 1.5 * press);
            let seed = 31 + i as u32 * 17;
            // Nailed up by hand, so none hangs quite level; the pointed-at one turns on its pegs.
            let lean = (h01(seed, 7) - 0.5) * 0.035 + if i == 0 { -0.012 } else { 0.0 };
            let pivot = [signpost_post(c).x + 11.0, r.y + r.h * 0.5];
            ui.with_rot(lean - 0.045 * t, pivot, |ui| {
            let wood = match i { 0 => Wood::Painted, 6 => Wood::Old, _ if i % 2 == 0 => Wood::Fresh, _ => Wood::Dark };
            plank(ui, r, wood, seed);
            let peg_x = signpost_post(c).x + 11.0;
            peg(ui, peg_x, r.y + r.h * 0.28, 6.0); peg(ui, peg_x, r.y + r.h * 0.72, 6.0);
            if i == 0 {
                // Freshly painted: a band of red oxide at the end, dark green lettering, the world's name in a hand.
                ui.fill(Rect::new(r.right() - 17.0, r.y + 1.0, 11.0, r.h - 2.0), 0.0, rgba(RED_INK, 0.88));
                let tr = Rect::new(r.x + 96.0, r.y, r.w - 124.0, r.h);
                match last {
                    Some(w) => {
                        ui.text_in(Rect::new(tr.x, r.y + 11.0, tr.w, 34.0), "Play", TextStyle::BookTitle, rgb(PAINT_INK), Align::Left);
                        h.buf.clear(); use std::fmt::Write;
                        let _ = write!(h.buf, "{} \u{00B7} day {} \u{00B7} {} {}", safe(&w.name, 22), w.day.max(1), w.laws, if w.laws == 1 { "law" } else { "laws" });
                        hand_in(ui, Rect::new(tr.x, r.y + 46.0, tr.w, 24.0), &h.buf, rgba(PAINT_INK, 0.82), Align::Left);
                    }
                    None => {
                        ui.text_in(Rect::new(tr.x, r.y + 11.0, tr.w, 34.0), "Play", TextStyle::BookTitle, rgb(PAINT_INK), Align::Left);
                        hand_in(ui, Rect::new(tr.x, r.y + 46.0, tr.w, 24.0), "the valley, as everyone first finds it", rgba(PAINT_INK, 0.82), Align::Left);
                    }
                }
            } else {
                // Cut in and painted, so it reads from across the valley: cream on the dark and weathered boards, umber on the pale.
                // (On the pale boards the cut is the same umber, so the strokes read heavier.)
                let (paint, cut) = if wood == Wood::Fresh { (rgb(LETTER_UMBER), rgba(LETTER_UMBER, 0.85)) } else { (rgb(LETTER_CREAM), rgba(0x1A0F06, 0.75)) };
                let x = (signpost_post(c).right() + 16.0).max(r.x + 14.0);
                painted(ui, Rect::new(x, r.y, r.right() - x - 10.0, r.h), label, if i == 6 { TextStyle::BookEm } else { TextStyle::BookTitle }, paint, cut, Align::Left);
            }
            });
            if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked { clicked = Some(i); ui.sound("click"); }
        });
    }
    match clicked {
        Some(0) => match last { Some(w) if w.id != app.last_world => ui.emit(UiAction::OpenWorld(w.id.clone())), _ => ui.emit(UiAction::Play) },
        Some(6) => ui.emit(UiAction::QuitApp),
        Some(i) => { h.open([Screen::NewWorld, Screen::MyWorlds, Screen::Import, Screen::Creations, Screen::Settings][i - 1]); ui.sound("open"); }
        None => {}
    }
    // What is imagining, written small in a corner of the picture. A word, never a light alone.
    h.buf.clear();
    h.buf.push_str(data.ai_line());
    if !data.version.is_empty() { h.buf.push_str("  \u{00B7}  "); h.buf.push_str(&data.version); }
    let w = hand_w(ui, &h.buf);
    let buf = &h.buf;
    ui.with_text_shadow(|ui| hand_in(ui, Rect::new(c.w - 28.0 - w, c.h - 46.0, w, 24.0), buf, rgba(0xF6F1E4, 0.9), Align::Left));
}

// ------------------------------------------------------------------ First run: a name, a look, and in

/// The keys that matter, and the first day in order. The keys are the player's own.
fn how_to(ui: &mut Ui, r: Rect, app: &AppSettings) {
    use crate::guide::{runs, Set};
    let th = ui.th; let set = Set { face: Typeface::Text, size: 17.0, line: 25.0, color: th.ink1, plain: TextStyle::Body, hand: false, shadow: false };
    let mut y = r.y;
    for line in ["{Move} to walk, {Look} to look, {Jump} to jump.", "Hold {Dig} to break things.", "{Use} places what you hold, opens doors, and sleeps in beds.", "{Inventory} opens your pack. Crafting is in there.", "Stuck? Press {Help}."] {
        y += ui.rich(r.x, y, r.w, &runs(line), &set, app, usize::MAX, true).0 + 8.0;
    }
    y += 4.0; rule(ui, r.x, y, r.w); y += 12.0;
    ui.text(r.x, y, "Your first day", TextStyle::BookEm, th.ink1); y += 28.0;
    for (i, line) in ["Hit a tree for wood, and turn it into planks.", "Make a bench, then a wood pick.", "Dig stone, and make a stone pick.", "Make a bedroll from grass, and sleep when it gets dark."].iter().enumerate() {
        let n = ["1", "2", "3", "4"][i]; ui.write(r.x + 2.0, y, n, Typeface::Fell, 18.0, rgb(RED_INK)); ui.write_max(r.x + 24.0, y, line, Typeface::Text, 16.5, th.ink1, r.w - 24.0); y += 25.0;
    }
}

/// The very first launch: who are you, what do you look like, go. Everything else can wait for the signpost.
pub(super) fn first_run(h: &mut HomeUi, ui: &mut Ui, _data: &HomeData, app: &mut AppSettings) {
    let c = ui.canvas();
    if h.briefed {
        // Before the first step: how to play, on one sheet.
        let r = Rect::new(((c.w - 520.0) * 0.5).round(), ((c.h - 470.0) * 0.5).round(), 520.0, 470.0);
        ui.fill(c, 0.0, rgba(0x0B0D10, 0.35)); paper(ui, r, 92);
        on_paper(ui, |ui| {
            let b = r.inset_xy(38.0, 30.0); let ink = ui.th.ink1;
            ui.text(b.x, b.y, "How to play", TextStyle::BookTitle, ink);
            how_to(ui, Rect::new(b.x, b.y + 46.0, b.w, b.h - 100.0), app);
            if tag(ui, "Start playing", Rect::new(b.right() - 196.0, b.bottom() - 42.0, 196.0, 46.0), Tag::Stamp).clicked || ui.key(UiKey::Enter) { h.met = true; ui.emit(UiAction::Play); ui.sound("open"); }
            if tag(ui, "Back", Rect::new(b.x - 8.0, b.bottom() - 38.0, 90.0, 36.0), Tag::Quiet).clicked { h.briefed = false; }
        });
        return;
    }
    let p = &mut app.profile;
    // You, standing in the valley. Drag to turn. All of it keeps to the lower left: the word stands above and beside it.
    let stage = Rect::new((c.w * 0.03).round(), c.h - 404.0, 236.0, 392.0);
    let id = ui.id("first_turn");
    let resp = ui.interact_r(id, stage, 12.0);
    let mut yaw = ui.value(id, 0.5);
    let last_x = ui.value(Id(id.0 ^ 7), ui.mouse()[0]);
    if resp.held { yaw += (ui.mouse()[0] - last_x) * 0.012; }
    let mx = ui.mouse()[0];
    ui.set_value(Id(id.0 ^ 7), mx); ui.set_value(id, yaw);
    if resp.hovered { ui.cursor = Cursor::Grab; }
    ui.person(stage, &p.look, yaw);
    // One scrap of paper with one question.
    let note = Rect::new(stage.right() + 4.0, c.h - 326.0, 392.0, 296.0);
    ui.with_rot(0.012, note.center(), |ui| {
        paper(ui, note, 91);
        pin(ui, note.x + note.w * 0.5, note.y + 12.0);
        on_paper(ui, |ui| {
            let th = ui.th;
            let b = note.inset_xy(32.0, 34.0);
            ui.text(b.x, b.y, "Who goes there?", TextStyle::BookTitle, th.ink1);
            hand_in(ui, Rect::new(b.x, b.y + 40.0, b.w, 24.0), "A name the valley can call you by.", th.ink2, Align::Left);
            let f = ui.put(Rect::new(b.x, b.y + 74.0, b.w, 40.0)).text_field("first_name", &mut p.name, "Your name", 24, false);
            let dice = tag(ui, "Roll the dice", Rect::new(b.x, b.y + 132.0, 150.0, 36.0), Tag::Plain).clicked;
            if dice { h.player.rolls += 1; p.look = random_look(h.entropy ^ h.player.rolls.wrapping_mul(0x9E37)); }
            hand_in(ui, Rect::new(b.x + 162.0, b.y + 132.0, b.w - 162.0, 36.0), "until it looks like you", th.ink2, Align::Left);
            let go = tag(ui, "Into the valley", Rect::new(b.right() - 196.0, b.bottom() - 44.0, 196.0, 46.0), Tag::Stamp).clicked || f.submitted;
            let other = tag(ui, "Other roads", Rect::new(b.x - 8.0, b.bottom() - 40.0, 112.0, 36.0), Tag::Quiet).clicked;
            if other { h.met = true; }
            // Return goes on from anywhere on the card, unless it just pressed one of the other two.
            let go = go || (ui.key(UiKey::Enter) && !dice && !other);
            ui.tooltip("New worlds, settings and the rest: the signpost");
            if go {
                if ws_types::text::clean(&p.name, 24).is_empty() { p.name = PlayerProfile::default().name; }
                h.briefed = true; ui.sound("page");
            }
        });
    });
}

// ------------------------------------------------------------------ Loading: the world as a painting

/// What the loading card shows. ws-app fills it from the world's summary.
pub struct LoadingView<'a> { pub name: &'a str, /** `Draw::Image` id, 0 = none yet */ pub thumb: u64, /** the newest History title, "" for a new world */ pub line: &'a str, /** 0..1 */ pub progress: f32 }

/// The loading card: the world's last picture in a frame, its name on a scrap, and the chronicler's latest line.
/// A thread is drawn across as the land arrives. Call instead of drawing a card of your own.
pub fn loading(ui: &mut Ui, v: &LoadingView) {
    let c = ui.canvas();
    ui.fill(c, 0.0, rgba(0x0B0D10, 0.5));
    let (pw, ph) = (400.0, 225.0);
    let pic = Rect::new(((c.w - pw) * 0.5).round(), (c.h * 0.5 - ph * 0.5 - 56.0).round(), pw, ph);
    ui.with_rot(-0.014, [pic.x + pw * 0.5, pic.bottom()], |ui| {
        frame(ui, pic, 3, 0.4);
        if v.thumb != 0 { ui.image(pic, v.thumb, 0.0); }
        else { ui.stuff(pic, Stuff::Paper).seed(5).draw(); hand_in(ui, pic, "not painted yet", rgba(INK, 0.55), Align::Center); }
    });
    let name = safe(if v.name.is_empty() { "The valley" } else { v.name }, 32);
    let lw = (hand_w(ui, &name) + 30.0).min(pw);
    let lr = Rect::new(c.w * 0.5 - lw * 0.5, pic.bottom() + 22.0, lw, 28.0);
    ui.with_rot(0.02, lr.center(), |ui| { scrap(ui, lr, 9, 2.0); hand_in(ui, lr.inset_xy(8.0, 0.0), &name, rgb(INK), Align::Center); });
    // The chronicler, in the margin hand.
    let line = safe(if v.line.is_empty() { "Nothing written yet. That will not last." } else { v.line }, 96);
    ui.with_text_shadow(|ui| ui.write_in(Rect::new(c.w * 0.5 - 360.0, lr.bottom() + 18.0, 720.0, 34.0), &line, Typeface::Note, 27.0, rgba(0xF6F1E4, 0.96), Align::Center));
    // The land arriving: a thread pulled across.
    let (x0, x1, y) = (c.w * 0.5 - 150.0, c.w * 0.5 + 150.0, lr.bottom() + 74.0);
    ui.stroke_line(&Pen::pencil(1.2).color(rgba(0xF6F1E4, 0.35)).wobble(0.0), [x0, y], [x1, y]);
    let p = v.progress.clamp(0.0, 1.0);
    if p > 0.01 { ui.stroke_line(&Pen::new(InkKind::Thread, 3.0, rgb(0xE9DFC8)).wobble(0.0), [x0, y], [x0 + (x1 - x0) * p, y]); }
}

// ------------------------------------------------------------------ New World: the traveller's journal

const PAGES: [&str; 6] = ["Basics", "World", "Nature", "People", "Change", "Rules"];

pub(super) fn new_world(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings, open: bool) -> SheetResponse {
    let (mut go_player, mut create, mut cancel) = (false, false, false);
    let entropy = h.entropy;
    let (nw, biomes, summary_text, summary_for) = (&mut h.nw, &h.biomes, &mut h.summary, &mut h.summary_for);
    if summary_for.as_ref() != Some(&nw.settings) {
        summary(&nw.settings, biomes, summary_text);
        match summary_for { Some(s) => s.clone_from(&nw.settings), None => *summary_for = Some(nw.settings.clone()) }
    }
    let r = object_rect(ui);
    let resp = ui.overlay("journal_new", r, Material::Paper, open, 0.32, |ui, r| {
        let (lp, rp) = journal(ui, r);
        ribbon(ui, r.x + r.w * 0.5 + 60.0, r.y - 2.0, 34.0, RED_INK);
        let th = ui.th;
        if !nw.more {
            // The short way in: a name, how you want to play, go. Everything else is behind one button.
            ui.text(lp.x, lp.y, "New world", TextStyle::BookTitle, th.ink1);
            let row = Rect::new(lp.x, lp.y + 48.0, lp.w, 36.0); let (dice, field) = row.split_right(36.0);
            ui.put(Rect::new(field.x, field.y, field.w - 8.0, field.h)).text_field("world_name", &mut nw.name, "Name this world", 32, false);
            if ui.put(dice).icon_button(Icon::Dice, "Suggest another name").clicked { nw.names += 1; nw.name = world_name(entropy ^ nw.names); }
            const WAYS: [(GameMode, &str, &str); 3] = [
                (GameMode::Survival, "Survival", "Gather, craft, eat, and last the night."),
                (GameMode::Peaceful, "Peaceful", "The same, but nothing hunts you."),
                (GameMode::Creative, "Creative", "Every block is yours. Just build."),
            ];
            for (i, (mode, title, blurb)) in WAYS.iter().enumerate() {
                let tr = Rect::new(lp.x - 6.0, lp.y + 104.0 + i as f32 * 72.0, lp.w + 6.0, 62.0); let chosen = nw.settings.mode == *mode;
                let resp = tile(ui, title, tr, chosen, 12.0, |ui, r, _| {
                    ui.text(r.x + 16.0, r.y + 8.0, title, TextStyle::BookEm, th.ink1);
                    ui.write_max(r.x + 16.0, r.y + 32.0, blurb, Typeface::Text, 15.5, th.ink2, r.w - 28.0);
                });
                if resp.clicked && !chosen { nw.settings.mode = *mode; ui.sound("click"); }
            }
            if tag(ui, "More options", Rect::new(lp.x - 6.0, lp.bottom() - 40.0, 136.0, 36.0), Tag::Quiet).clicked { nw.more = true; ui.sound("page"); }
            ui.text(rp.x, rp.y, "How to play", TextStyle::BookTitle, th.ink1);
            how_to(ui, Rect::new(rp.x, rp.y + 44.0, rp.w, rp.h - 100.0), app);
            let fy = rp.bottom() - 40.0;
            create = tag(ui, "Create World", Rect::new(rp.right() - 176.0, fy - 4.0, 176.0, 44.0), Tag::Stamp).clicked;
            cancel = tag(ui, "Cancel", Rect::new(rp.right() - 276.0, fy, 88.0, 36.0), Tag::Quiet).clicked;
            return;
        }
        // Left page: how it begins, and what it all adds up to in the chronicler's words.
        ui.text(lp.x, lp.y, "A new world", TextStyle::BookTitle, th.ink1);
        ui.write(lp.x, lp.y + 36.0, "How does it begin?", Typeface::Hand, HAND_PT, th.ink2);
        const STARTS: [(Start, &str, &str); 3] = [
            (Start::Classic, "Classic", "The same valley everyone starts in."),
            (Start::Truth, "A strange truth", "The valley, with one thing true only here."),
            (Start::Describe, "In your own words", "Say the world you want."),
        ];
        for (i, (st, title, blurb)) in STARTS.iter().enumerate() {
            let tr = Rect::new(lp.x - 6.0, lp.y + 70.0 + i as f32 * 62.0, lp.w + 6.0, 54.0);
            let chosen = nw.start == *st && (*st != Start::Classic || nw.settings.classic_valley);
            let resp = tile(ui, title, tr, chosen, 12.0, |ui, r, _| {
                ui.text(r.x + 16.0, r.y + 5.0, title, TextStyle::BookEm, th.ink1);
                hand_in(ui, Rect::new(r.x + 16.0, r.y + 27.0, r.w - 28.0, 22.0), blurb, th.ink2, Align::Left);
            });
            if resp.clicked && !chosen { nw.set_start(*st); ui.sound("click"); }
        }
        let sy = lp.y + 70.0 + 3.0 * 62.0 + 10.0;
        rule(ui, lp.x, sy, lp.w);
        let foot_y = lp.bottom() - 40.0;
        let lh = ui.line_h(TextStyle::Book);
        let lines = ((foot_y - sy - 22.0) / lh).floor().max(1.0) as u32;
        ui.text_wrap(Rect::new(lp.x, sy + 12.0, lp.w, foot_y - sy - 22.0), summary_text, TextStyle::Book, th.ink1, lines);
        let who = if app.profile.name.is_empty() { "you" } else { &app.profile.name };
        let mut label = String::with_capacity(40);
        label.push_str("Traveller: "); label.push_str(&safe(who, 16));
        go_player = tag(ui, &label, Rect::new(lp.x, foot_y, 210.0, 36.0), Tag::Plain).clicked;
        ui.tooltip("Body, face, clothing and what you start with");

        // Right page: a page per topic.
        let mut page = if nw.editor.advanced { nw.editor.tab + 1 } else { 0 };
        if words_row(ui, "pages", Rect::new(rp.x - 8.0, rp.y, rp.w + 12.0, 28.0), &PAGES, &mut page, TextStyle::BookCaption) { nw.editor.advanced = page > 0; nw.editor.tab = page.saturating_sub(1); ui.sound("page"); }
        rule(ui, rp.x, rp.y + 36.0, rp.w);
        ui.scroll("journal_new_page", Rect::new(rp.x, rp.y + 44.0, rp.w, rp.bottom() - 60.0 - rp.y - 44.0), |ui| {
            let cx = EditorCtx { biomes, in_game: false, ai_line: data.ai_line() };
            if page == 0 {
                let (mut reroll, name) = (false, &mut nw.name);
                ui.setting_row("Name", |ui, r| {
                    let (dice, field) = r.split_right(36.0);
                    ui.put(Rect::new(field.x, field.y, field.w - 8.0, field.h)).text_field("world_name", name, "Name this world", 32, false);
                    reroll = ui.put(dice).icon_button(Icon::Dice, "Suggest another name").clicked;
                });
                if reroll { nw.names += 1; nw.name = world_name(entropy ^ nw.names); }
                match nw.start { Start::Classic => {} Start::Truth => truth_block(nw, ui), Start::Describe => describe_block(nw, ui, data) }
                // Presets: bundles of notes someone tied up earlier.
                ui.section("Bundles of notes");
                let now = preset_of(&nw.settings);
                let mine = if now.is_none() { saved_of(&nw.settings, &data.presets) } else { None };
                let built = PRESETS.len().min(8);
                let mut pick = now.map(|i| i as u8).or(mine.map(|j| (built + j) as u8)).unwrap_or(255);
                let mut names: [&str; 16] = [""; 16];
                for (i, p) in PRESETS.iter().enumerate().take(8) { names[i] = p.name; }
                let kept = data.presets.len().min(8);
                for (j, p) in data.presets.iter().take(8).enumerate() { names[built + j] = p.0.as_str(); }
                if pick_grid(ui, "preset", &mut pick, &names[..built + kept], 4) {
                    if (pick as usize) < built { apply_preset(&mut nw.settings, pick as usize); } else if let Some(p) = data.presets.get(pick as usize - built) { apply_saved(&mut nw.settings, &p.1); }
                }
                let r = ui.alloc(0.0, 24.0);
                hand_in(ui, Rect::new(r.x, r.y, r.w - 170.0, r.h), now.and_then(|i| PRESETS.get(i)).map_or(if mine.is_some() { "A bundle of your own." } else { "Your own mix." }, |p| p.blurb), th.ink2, Align::Left);
                // Only a mix that is not already a bundle can be tied up.
                if now.is_none() && mine.is_none() && kept < 8 && tag(ui, "Tie up as a bundle", Rect::new(r.right() - 168.0, r.y - 6.0, 168.0, 34.0), Tag::Quiet).clicked { nw.naming = true; nw.bundle_name.clear(); }
                ui.space(6.0);
                option_rows(ui, &mut nw.editor, &mut nw.settings, &cx, false, 0);
            } else {
                option_rows(ui, &mut nw.editor, &mut nw.settings, &cx, true, page - 1);
            }
            ui.space(12.0);
        });
        let fy = rp.bottom() - 40.0;
        create = tag(ui, "Create World", Rect::new(rp.right() - 176.0, fy - 4.0, 176.0, 44.0), Tag::Stamp).clicked;
        cancel = tag(ui, "Cancel", Rect::new(rp.right() - 176.0 - 100.0, fy, 88.0, 36.0), Tag::Quiet).clicked;
    });
    // Naming a bundle: one line on a slip.
    let nw = &mut h.nw;
    let (mut keep, mut no) = (false, false);
    let m = slip(ui, "name_bundle", "Tie these notes into a bundle", nw.naming && open, |ui| {
        let th = ui.th;
        ui.paragraph("It keeps the rules, not the land or the seed, and waits with the other bundles for your next world.", TextStyle::Book, th.ink2);
        let f = ui.text_field("bundle_name", &mut nw.bundle_name, "What is it called?", 24, false);
        ui.space(4.0);
        let r = ui.alloc(0.0, 44.0);
        let ready = !ws_types::text::clean(&nw.bundle_name, 24).is_empty();
        ui.enabled_if(ready, "Give it a name first", |ui| { keep = tag(ui, "Tie it up", Rect::new(r.right() - 150.0, r.y, 150.0, 42.0), Tag::Stamp).clicked; });
        keep = (keep || f.submitted) && ready;
        no = tag(ui, "Never mind", Rect::new(r.right() - 150.0 - 122.0, r.y + 3.0, 112.0, 36.0), Tag::Quiet).clicked;
    });
    if keep {
        let mut s = nw.settings.clone(); s.sanitize();
        ui.emit(UiAction::SavePreset(ws_types::text::clean(&nw.bundle_name, 24), Box::new(s)));
        ui.toast("Tied up. It is with your bundles now.", ToastKind::Good);
    }
    if keep || no || m.close { nw.naming = false; }
    let naming = h.nw.naming;
    if create { let a = h.nw.create(entropy); ui.emit(a); ui.sound("open"); h.close_all(); }
    if go_player { h.open(Screen::Player); }
    SheetResponse { visible: resp.visible, close: (resp.close && !naming) || cancel }
}

fn truth_block(nw: &mut NewWorld, ui: &mut Ui) {
    let th = ui.th;
    ui.section("One strange truth");
    let deal = deal_truths(nw.deal);
    let mut changed = false;
    for (i, t) in deal.iter().enumerate() {
        let r = ui.alloc(0.0, 34.0);
        let sel = nw.pick == Some(i) && nw.own_truth.is_empty();
        let text = TRUTHS[*t];
        if tile(ui, text, r, sel, 10.0, |ui, r, sel| { hand_in(ui, r.inset_xy(14.0, 0.0), text, if sel { th.ink1 } else { th.ink2 }, Align::Left); }).clicked { nw.pick = Some(i); nw.own_truth.clear(); changed = true; }
    }
    let r = ui.alloc(0.0, 36.0);
    let (sh, field) = r.split_right(92.0);
    if ui.put(Rect::new(field.x, field.y, field.w - 10.0, field.h)).text_field("own_truth", &mut nw.own_truth, "Or write your own", 120, false).changed { changed = true; }
    if tag(ui, "Shuffle", sh.inset_xy(0.0, 2.0), Tag::Plain).clicked { nw.deal = nw.deal.wrapping_add(1); nw.pick = None; changed = true; }
    ui.label("It becomes the first entry in this world's History. You can strike it out there.", TextStyle::BookCaption, th.ink2);
    if changed { nw.sync_truth(); }
}

fn describe_block(nw: &mut NewWorld, ui: &mut Ui, data: &HomeData) {
    let th = ui.th;
    ui.section("In your words");
    ui.text_area("describe_world", &mut nw.words, "a drowned world where villagers worship lighthouses", 400, 3);
    if nw.words != nw.read_words { nw.reread(); }
    if nw.chips.is_empty() {
        hand_label(ui, if nw.words.trim().is_empty() { "Land, weather, people, magic, danger. Add \u{201C}where \u{2026}\u{201D} for a truth." } else { "Nothing to change yet. Try islands, frozen, peaceful, storms, magic." }, th.ink2);
        return;
    }
    // What was understood, as notes in the margin: strike one out to leave it out.
    let a = ui.avail();
    let (lh, gap) = (26.0f32, 4.0f32);
    let width = |ui: &mut Ui, i: usize| (hand_w(ui, &nw.chips[i].text) + 18.0).min(a.w);
    let (mut x, mut rows) = (0.0f32, 1);
    for i in 0..nw.chips.len() { let w = width(ui, i); if x > 0.0 && x + w > a.w { x = 0.0; rows += 1; } x += w + gap; }
    let r = ui.alloc(0.0, rows as f32 * lh);
    let (mut x, mut y, mut hit) = (0.0f32, 0.0f32, None);
    for i in 0..nw.chips.len() {
        let w = width(ui, i);
        if x > 0.0 && x + w > a.w { x = 0.0; y += lh; }
        let cr = Rect::new(r.x + x, r.y + y, w, lh);
        ui.push_id(("note", i), |ui| {
            let id = ui.id("n");
            let resp = ui.interact_r(id, cr, 4.0);
            let c = &nw.chips[i];
            hand_in(ui, cr.inset_xy(6.0, 0.0), &c.text, if c.on { th.ink1 } else { th.ink3 }, Align::Left);
            if !c.on { ui.fill(Rect::new(cr.x + 4.0, cr.y + lh * 0.5, cr.w - 12.0, 1.2), 0.0, rgba(RED_INK, 0.8)); }
            else if resp.hovered { rule(ui, cr.x + 6.0, cr.bottom() - 4.0, cr.w - 16.0); }
            if resp.clicked { hit = Some(i); }
        });
        x += w + gap;
    }
    if let Some(i) = hit { nw.chips[i].on = !nw.chips[i].on; nw.rebuild_from_chips(); ui.sound("click"); }
    ui.paragraph(if data.ai_live() && nw.settings.ai_enabled { "Understood so far. Click a note to strike it out. The AI adds to this while the world forms." } else { "Understood so far. Click a note to strike it out." }, TextStyle::BookCaption, th.ink2);
}

// ------------------------------------------------------------------ Settings: the same journal, plain and quick

pub(super) fn settings(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &mut AppSettings, open: bool) -> SheetResponse {
    let ed = &mut h.set;
    ed.tab = ed.tab.min(settings::TABS.len() - 1);
    let (mut done, mut go_player) = (false, false);
    let r = object_rect(ui);
    let resp = ui.overlay("journal_settings", r, Material::Paper, open, 0.32, |ui, r| {
        let (lp, rp) = journal(ui, r);
        ribbon(ui, r.x + r.w * 0.5 + 60.0, r.y - 2.0, 34.0, 0x3E5C52);
        let th = ui.th;
        // Left page: the contents.
        ui.text(lp.x, lp.y, "Settings", TextStyle::BookTitle, th.ink1);
        ui.write(lp.x, lp.y + 36.0, "Changes take hold as you make them.", Typeface::Hand, HAND_PT, th.ink2);
        ui.push_id("contents", |ui| {
            for (i, (label, _)) in settings::TABS.iter().enumerate() {
                let w = (ui.measure(label, TextStyle::BookEm) + 30.0).ceil();
                if word(ui, label, Rect::new(lp.x - 10.0, lp.y + 78.0 + i as f32 * 38.0, w, 30.0), label, ed.tab == i, TextStyle::BookEm).clicked && ed.tab != i { ed.tab = i; ui.sound("page"); }
            }
        });
        if ed.tab < 6 {
            if tag(ui, "Put this page back", Rect::new(lp.x - 8.0, lp.bottom() - 40.0, 176.0, 36.0), Tag::Quiet).clicked { settings::reset_tab(app, ed.tab); ui.sound("click"); }
            ui.tooltip("Everything on this page returns to how it came");
        }
        // Right page: the rows of that topic.
        ui.text(rp.x, rp.y, settings::TABS[ed.tab].0, TextStyle::BookTitle, th.ink1);
        rule(ui, rp.x, rp.y + 36.0, rp.w);
        ui.scroll("journal_settings_page", Rect::new(rp.x, rp.y + 44.0, rp.w, rp.bottom() - 60.0 - rp.y - 44.0), |ui| {
            go_player = settings::tab_body(ui, ed, data, app);
            ui.space(12.0);
        });
        done = tag(ui, "Done", Rect::new(rp.right() - 120.0, rp.bottom() - 40.0, 120.0, 36.0), Tag::Plain).clicked;
    });
    if go_player { h.open(Screen::Player); }
    SheetResponse { visible: resp.visible, close: resp.close || done }
}

// ------------------------------------------------------------------ Player: you, and a sheet of notes about you

pub(super) fn player(h: &mut HomeUi, ui: &mut Ui, app: &mut AppSettings, open: bool) -> SheetResponse {
    let mut done = false;
    let (ed, entropy) = (&mut h.player, h.entropy);
    let p = &mut app.profile;
    let r = object_rect(ui);
    let resp = ui.overlay("player_sheet", r, Material::None, open, 0.42, |ui, r| {
        // Left: the traveller, standing free in the scene on a board. Drag to turn.
        let stage = Rect::new(r.x, r.y, 380.0, r.h);
        let id = ui.id("turn");
        let resp = ui.interact_r(id, stage, 12.0);
        let mut yaw = ui.value(id, 0.5);
        let last_x = ui.value(Id(id.0 ^ 7), ui.mouse()[0]);
        if resp.held { yaw += (ui.mouse()[0] - last_x) * 0.012; }
        else if resp.focused && ui.input_kind() != InputKind::Mouse {
            if ui.key(UiKey::Left) { yaw -= 0.3; }
            if ui.key(UiKey::Right) { yaw += 0.3; }
        }
        let mx = ui.mouse()[0];
        ui.set_value(Id(id.0 ^ 7), mx); ui.set_value(id, yaw);
        if resp.hovered { ui.cursor = Cursor::Grab; }
        plank(ui, Rect::new(stage.x + 60.0, stage.bottom() - 84.0, stage.w - 120.0, 16.0), Wood::Fresh, 77);
        ui.person(Rect::new(stage.x, stage.y + 10.0, stage.w, stage.h - 64.0), &p.look, yaw);
        let name = safe(&p.name, 24);
        ui.with_text_shadow(|ui| hand_in(ui, Rect::new(stage.x, stage.bottom() - 36.0, stage.w, 26.0), if name.is_empty() { "drag to turn" } else { &name }, rgba(0xF6F1E4, 0.95), Align::Center));

        // Right: one sheet of paper, pinned at the top.
        let sheet = Rect::new(r.x + 404.0, r.y, r.w - 404.0, r.h);
        paper(ui, sheet, 404);
        pin(ui, sheet.x + sheet.w * 0.5, sheet.y + 12.0);
        on_paper(ui, |ui| {
            let th = ui.th;
            let b = sheet.inset_xy(34.0, 30.0);
            ui.text(b.x, b.y, "The traveller", TextStyle::BookTitle, th.ink1);
            words_row(ui, "player_tabs", Rect::new(b.x - 8.0, b.y + 42.0, b.w + 8.0, 28.0), &["Body", "Face", "Clothing", "Colours", "Start"], &mut ed.tab, TextStyle::BookEm);
            rule(ui, b.x, b.y + 78.0, b.w);
            ui.scroll("player_page", Rect::new(b.x, b.y + 86.0, b.w, b.h - 86.0 - 50.0), |ui| { player_tab(ui, ed.tab, p); ui.space(12.0); });
            let fy = b.bottom() - 38.0;
            if tag(ui, "Roll the dice", Rect::new(b.x, fy, 140.0, 36.0), Tag::Plain).clicked { ed.rolls += 1; p.look = random_look(entropy ^ ed.rolls.wrapping_mul(0x9E37)); }
            if tag(ui, "Start over", Rect::new(b.x + 150.0, fy, 110.0, 36.0), Tag::Quiet).clicked { p.look = Appearance::default(); }
            done = tag(ui, "Done", Rect::new(b.right() - 120.0, fy, 120.0, 36.0), Tag::Plain).clicked;
        });
    });
    SheetResponse { visible: resp.visible, close: resp.close || done }
}

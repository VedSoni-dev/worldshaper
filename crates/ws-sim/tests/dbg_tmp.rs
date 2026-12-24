use ws_sim::World;
use ws_types::*;
#[test]
fn dbg() {
    let s = WorldSettings { villager_count: 0, creature_pct: 0, weather: WeatherMode::Off, ai_enabled: false, powers: Powers::Given, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default()); while !w.ready() { w.pump_sync(); } w.advance(&[]);
    ws_sim::gifts::refund(&mut w, 500);
    println!("wonder {} level {}", ws_sim::gifts::wonder(&w), ws_sim::gifts::level(&w, Gift::Imagining));
    let mut ren = Vec::new(); w.render_events(&mut ren); ren.clear();
    w.advance(&[Command::Describe { words: "a glowing blue mushroom".into() }]);
    w.render_events(&mut ren);
    for e in &ren { if let RenderEvent::Toast { title, text, .. } = e { println!("TOAST {title}: {text}"); } }
    println!("hint {:?} forming {} wonder {}", w.player.hint, w.forming.len(), ws_sim::gifts::wonder(&w));
    let m = ws_create::describe_parts("a glowing blue mushroom", w.registry()).map(|(m, p)| (m.creation.thing(), p.len(), m.notes));
    println!("describe_parts: {m:?}");
}

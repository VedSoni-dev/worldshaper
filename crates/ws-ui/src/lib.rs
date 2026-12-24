//! Immediate-mode UI. Produces a DrawList; knows nothing about wgpu. Design: docs/design/ui.md.
pub mod controls; mod craft_cards; mod controls_valley; #[doc(hidden)] pub mod demo; pub mod draw; pub mod game; mod game_bench; mod game_book; mod game_menus; pub mod guide; mod guide_page; pub mod guide_plan; #[cfg(feature = "home")] pub mod home; pub mod icons; pub mod scrap; pub mod scribe; pub mod sketch; pub mod sketch_items; pub mod soft; pub mod valley; mod valley_bench; mod valley_book; mod valley_hud; mod valley_menus; mod valley_spreads; mod valley_story; pub mod os; pub mod widgets;
// Text: CoreText on the Mac, fontdue everywhere else (Windows). The Mac also compiles the other one for its tests.
#[cfg(all(target_os = "macos", not(feature = "portable-text")))] pub mod text;
#[cfg(any(not(target_os = "macos"), feature = "portable-text"))] #[path = "text_portable.rs"] pub mod text;
#[cfg(all(test, target_os = "macos", not(feature = "portable-text")))] #[path = "text_portable.rs"] mod text_portable;
pub use draw::*; pub use icons::Icon; pub use text::{Fonts, Metrics, TextStyle}; pub use widgets::*; pub use controls::key_label; pub use scribe::{Scribe, Typeface}; pub use sketch::Sketch; pub use sketch_items::ItemInk; pub use scrap::{Scrap, ScrapKind}; pub use valley::{Pen, UiStyle}; pub use game::{GameUi, Offer, Overlay};

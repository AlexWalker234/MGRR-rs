//! The game's 2D UI: UID layouts played back with their curves and states,
//! MCD text drawn with the game's fonts, and the screens built from them
//! (player HUD, title screen, radio subtitles).
//!
//! ```text
//! UiLibrary (package.rs)   ui/ui_<name>_us.dat + .dtt: layouts, atlas, MCD, WTB textures
//!   │                      + core/coreui.dat MessCommon (shared fonts), ckmsg banks
//! LayoutInstance (layout.rs)  per-node clocks, states, overrides, locator sub-layouts
//!   │ evaluate → NodeEval (world matrix, colours, visibility)
//! draw.rs + text.rs        → mgrr_render::ui::UiDrawList (quads in 1280x720 layout space)
//! hud.rs / title.rs / subtitle.rs   screen controllers (what the game's cHud*/cTitle* do)
//! radio.rs                 the real-time radio window (hud0016: face + name)
//! damage.rs                the low-life redout screen (hud0005 / hud0018)
//! movie.rs                 the title logo movie (USM → RGBA frames via ffmpeg)
//! ```
//! See `docs/ui.md`, `docs/radio.md`.

pub mod chain;
pub mod checkpoint;
pub mod damage;
pub mod draw;
pub mod hud;
pub mod layout;
pub mod messwin;
pub mod movie;
pub mod package;
pub mod pause;
pub mod radio;
pub mod results;
pub mod strip;
pub mod subtitle;
pub mod text;
pub mod title;
pub mod tutorial;

pub use layout::{LayoutInstance, MessageSource, NodeOverride, Root};
pub use package::{PassSink, UiLibrary, UiPackage, UiTextureSink};

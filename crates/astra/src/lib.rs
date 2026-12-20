//! Astra: a performance-first, fully typed, native GUI library for Rust.
//!
//! This crate is the facade that applications depend on. It re-exports the layer crates
//! and will own the application runner that wires the platform, renderer and UI together.
//!
//! Foundation types from `astra-core` are re-exported at the crate root. Each other layer
//! is a module:
//!
//! | Module | Crate | Feature |
//! |---|---|---|
//! | [`reactive`] | `astra-reactive` | always |
//! | [`style`] | `astra-style` | always |
//! | [`layout`] | `astra-layout` | always |
//! | [`text`] | `astra-text` | always |
//! | [`render`] | `astra-render` | always |
//! | [`platform`] | `astra-platform` | always |
//! | [`ui`] | `astra-ui` | always |
//! | `widgets` | `astra-widgets` | `widgets` (default) |
//! | `canvas` | `astra-canvas` | `canvas` |
//! | `nodegraph` | `astra-nodegraph` | `nodegraph` |
//! | `viewport` | `astra-viewport` | `viewport` |
//!
//! # Status
//!
//! Milestone M1: [`run`] opens a window and paints a [`DisplayList`](render::DisplayList)
//! of rounded rectangles, borders, shadows and clips, on the GPU, only when the window
//! needs drawing. There is no text, layout or widget tree yet. See `PROJECT.md` in the
//! repository for the roadmap.
//!
//! ```no_run
//! use astra::{Color, Rect, app::AppOptions};
//!
//! astra::run(AppOptions::default(), |list, size| {
//!     let card = Rect::from_xywh(20.0, 20.0, size.width - 40.0, 120.0);
//!     list.fill_rounded_rect(card, 8.0, Color::from_hex(0x2B2B2B));
//! })
//! .expect("the window ran");
//! ```

pub mod app;

pub use app::{run, run_ui};
pub use astra_core::*;

#[cfg(feature = "canvas")]
pub use astra_canvas as canvas;
pub use astra_layout as layout;
#[cfg(feature = "nodegraph")]
pub use astra_nodegraph as nodegraph;
pub use astra_platform as platform;
pub use astra_reactive as reactive;
pub use astra_render as render;
pub use astra_style as style;
pub use astra_text as text;
pub use astra_ui as ui;
#[cfg(feature = "viewport")]
pub use astra_viewport as viewport;
#[cfg(feature = "widgets")]
pub use astra_widgets as widgets;

/// The version of the Astra crates, as set in the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

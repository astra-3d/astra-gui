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
//! The project is at the scaffold stage: the layers exist and compile, and nothing renders
//! yet. See `PROJECT.md` in the repository for the roadmap.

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

//! The UI core: the retained widget tree and everything that runs it.
//!
//! # Owns
//!
//! - The `Widget` trait and the tree of widget instances.
//! - The frame pipeline: reactive updates, then layout, then paint into display lists.
//! - Damage tracking, so that only changed subtrees are laid out and re-recorded.
//! - Event routing: hit-testing, pointer capture, keyboard focus and traversal, shortcuts.
//! - Layers for popups, menus, tooltips, drag previews and modal dialogs.
//! - The animation driver, which requests frames only while something is animating.
//! - The semantic (accessibility) description of each widget.
//!
//! # Does not own
//!
//! Any concrete widget. Buttons, sliders and panels live in `astra-widgets`; this crate
//! must stay usable by someone who wants to write a completely different widget set.
//!
//! # Model
//!
//! A [`Ui`] owns a tree of [`Widget`]s, built from [`Element`]s. Each frame
//! ([`Ui::frame`]) runs, in order: animation callbacks, measuring (children before
//! parents), arranging (parents before children), and painting. Each widget's drawing is
//! kept as its own display-list fragment and re-recorded only when the widget is marked
//! for paint; the frame's list is assembled from the fragments.
//!
//! Widgets do not declare what they depend on. Whatever signals a widget reads while
//! measuring or arranging relayout it when they change, and whatever it reads while
//! painting repaints it. Widgets whose signals did not change are not visited.
//!
//! ```
//! use astra_core::{Color, Size};
//! use astra_reactive::{Signal, signal};
//! use astra_text::FontSystem;
//! use astra_ui::{PaintCx, Ui, Widget};
//! use std::time::Duration;
//!
//! struct Swatch(Signal<Color>);
//!
//! impl Widget for Swatch {
//!     fn paint(&mut self, cx: &mut PaintCx<'_>) {
//!         let rect = cx.rect();
//!         let color = self.0.get();
//!         cx.list().fill_rect(rect, color);
//!     }
//! }
//!
//! let color = signal(Color::BLACK);
//! let mut ui = Ui::new(FontSystem::without_system_fonts(), Swatch(color));
//! ui.set_size(Size::new(100.0, 50.0));
//! assert_eq!(ui.frame(Duration::ZERO).1.painted, 1);
//! assert!(!ui.needs_frame());
//!
//! color.set(Color::WHITE);
//! assert!(ui.needs_frame());
//! assert_eq!(ui.frame(Duration::ZERO).1.painted, 1);
//! ```

mod access;
mod clipboard;
mod context;
mod event;
mod tween;
mod ui;
mod widget;

pub use astra_core::{AccessItem, AccessRange, AccessState, Role};
pub use clipboard::{Clipboard, MemoryClipboard};
pub use context::{ArrangeCx, EventCx, MeasureCx, PaintCx};
pub use event::{Event, InputEvent, KeyEvent, TimerId};
pub use tween::Tween;
pub use ui::{FrameStats, MULTI_CLICK_DISTANCE, MULTI_CLICK_TIME, SemanticNode, Ui, WidgetId};
pub use widget::{Element, Propagation, Widget};

//! The reactive runtime that drives Astra's retained widget tree.
//!
//! # Owns
//!
//! - Signals (readable, writable state), memos (cached derivations) and effects.
//! - Trackers, which report when anything a piece of code read has changed.
//! - Scopes that own reactive nodes and dispose of them when a subtree is removed.
//! - Dependency tracking and batched, glitch-free propagation.
//!
//! # Does not own
//!
//! Widgets, layout or painting. `astra-ui` subscribes to this runtime to learn which
//! widgets need layout or repaint; this crate knows nothing about what a widget is.
//!
//! The runtime is single-threaded by design: signals live on the UI thread, and their
//! handles are neither `Send` nor `Sync`. Work done on other threads reaches the UI thread
//! as messages delivered through the platform event loop.
//!
//! # Example
//!
//! ```
//! use astra_reactive::{batch, effect, memo, signal};
//! use std::{cell::Cell, rc::Rc};
//!
//! let width = signal(4.0_f32);
//! let height = signal(3.0_f32);
//! let area = memo(move || width.get() * height.get());
//!
//! let runs = Rc::new(Cell::new(0));
//! let seen = runs.clone();
//! effect(move || {
//!     let _ = area.get();
//!     seen.set(seen.get() + 1);
//! });
//! assert_eq!(runs.get(), 1);
//!
//! // Two writes in a batch update the effect once.
//! batch(|| {
//!     width.set(5.0);
//!     height.set(2.0);
//! });
//! assert_eq!(area.get(), 10.0);
//! assert_eq!(runs.get(), 2);
//! ```

mod handles;
mod runtime;

pub use handles::{Effect, Memo, Scope, Signal, Tracker, effect, memo, signal};
pub use runtime::{batch, live_nodes, untrack};

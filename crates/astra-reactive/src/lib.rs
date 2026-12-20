//! The reactive runtime that drives Astra's retained widget tree.
//!
//! # Owns
//!
//! - Signals (readable, writable state), memos (cached derivations) and effects.
//! - Scopes that own reactive nodes and dispose of them when a subtree is removed.
//! - Dependency tracking and batched, glitch-free propagation.
//!
//! # Does not own
//!
//! Widgets, layout or painting. `astra-ui` subscribes to this runtime to learn which
//! widgets need layout or repaint; this crate knows nothing about what a widget is.
//!
//! The runtime is single-threaded by design: signals live on the UI thread. Work done on
//! other threads reaches it as messages delivered through the platform event loop.

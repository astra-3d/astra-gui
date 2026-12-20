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

//! The operating system boundary for Windows, macOS and Linux (X11 and Wayland).
//!
//! # Owns
//!
//! - Windows, monitors and the event loop, including waking it from other threads.
//! - Input translated into Astra events: pointer, keyboard, scroll, touch, IME.
//! - Per-monitor scale factors, cursors, clipboard, drag and drop.
//! - Window chrome: frameless windows, caption and resize hit-testing, and deferring
//!   drag, snap and maximise to the OS so that native window management keeps working.
//!
//! # Does not own
//!
//! Widgets or rendering. This crate hands out raw window handles; `astra-render` turns
//! them into surfaces. Nothing above this crate may contain `cfg(target_os)` code.

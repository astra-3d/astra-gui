//! Application-driven GPU rendering embedded in the UI.
//!
//! # Owns
//!
//! - A widget that reserves a rectangle and lets the application render into it with the
//!   GPU device the UI already uses, so a 3D view is composited without copies or a second
//!   window.
//! - Redraw scheduling for that content, independent of UI damage.
//! - Forwarding pointer and keyboard input to the application's camera or tools.
//!
//! # Does not own
//!
//! Any 3D engine, scene graph or camera model. The application brings its own renderer.

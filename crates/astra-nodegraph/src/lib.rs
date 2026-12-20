//! A node graph editor built on `astra-canvas`.
//!
//! # Owns
//!
//! - Node, port, link, group and comment items and their interaction.
//! - Link routing and drawing, typed and colour-coded ports, connection dragging.
//! - The searchable node picker, the floating graph toolbar and compute-state feedback.
//!
//! # Does not own
//!
//! The graph model. The application owns its graph; this crate shows it and turns gestures
//! into edit requests (connect, disconnect, delete, move, duplicate) that the application
//! accepts or rejects. That keeps undo, validation and persistence in the application.

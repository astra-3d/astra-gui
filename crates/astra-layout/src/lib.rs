//! The layout solver.
//!
//! # Owns
//!
//! - Constraint-in, size-out layout over an abstract tree of layout nodes.
//! - Layout models: flex (row and column), grid, stack (overlay) and split (resizable panes).
//! - Caching, so that an unchanged subtree under unchanged constraints is not measured again.
//!
//! # Does not own
//!
//! Widgets, text measurement or scrolling. Leaves are measured through a callback supplied
//! by `astra-ui`, which keeps this crate free of text and rendering dependencies.

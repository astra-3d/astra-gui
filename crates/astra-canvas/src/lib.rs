//! An infinite, pannable, zoomable 2D scene hosted inside the widget tree.
//!
//! # Owns
//!
//! - The scene-to-view transform, with zoom limits, fit-to-content and animated navigation.
//! - Scene items with z-order, selection, dragging and rubber-band selection.
//! - A spatial index for hit-testing and for culling items outside the view.
//! - Level of detail: items are told the current zoom so they can drop expensive detail.
//!
//! # Does not own
//!
//! Any domain concept. Nodes, ports and links are `astra-nodegraph`; this crate must stay
//! usable for other scenes such as diagrams, timelines or map views.

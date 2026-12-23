//! The 2D renderer.
//!
//! # Owns
//!
//! - The display list ([`DisplayList`]): a backend-independent description of what to
//!   draw, in logical pixels. This is the only part of the crate that `astra-ui` and the
//!   widget crates use.
//! - The GPU backend ([`Renderer`]): instanced signed-distance primitives (rounded
//!   rectangles, borders, soft shadows) evaluated in one pipeline, with rounded clipping
//!   in the shader. Strokes, paths, images and glyphs come in later milestones.
//! - Window surfaces ([`WindowSurface`]) and the shared GPU device ([`GpuContext`]), which
//!   `astra-viewport` reuses for application rendering.
//! - Offscreen rendering to memory ([`Image`]) for tests, screenshots and benchmarks.
//!
//! # Does not own
//!
//! Windows, widgets, layout or the decision of what is dirty. It draws the display lists
//! it is given, onto surfaces created from window handles it is given.
//!
//! # Colour and blending
//!
//! Colours are sRGB-encoded with straight alpha at the API. The renderer premultiplies
//! them and blends in sRGB-encoded space into a non-sRGB target, matching how Qt, browsers
//! and design tools composite. See `astra_core::Color`.
//!
//! # wgpu in the public API
//!
//! `wgpu` is re-exported because applications that embed their own GPU rendering (see
//! `astra-viewport`) use the same device, and because a renderer is created for a
//! `wgpu::TextureFormat`. Upgrading wgpu is therefore a breaking change of this crate.

mod display_list;
mod glyph_cache;
mod gpu;
mod headless;
mod layer;
mod prepare;
mod renderer;
mod surface;

pub use display_list::{Border, BoxShadow, Command, DisplayList};
pub use gpu::{GpuContext, GpuRequest, RenderError};
pub use headless::Image;
pub use layer::{GpuFrame, GpuLayer};
pub use prepare::PrepareStats;
pub use renderer::{RenderStats, RenderTarget, Renderer};
pub use surface::{SurfaceFrame, WindowSurface};
pub use wgpu;

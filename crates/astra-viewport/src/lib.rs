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

use astra_core::Size;
use astra_layout::{Extent, SizeHint};
use astra_render::{Border, GpuFrame, GpuLayer};
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};
use std::sync::{Arc, Mutex};

type Input = Box<dyn FnMut(&mut EventCx<'_>, &Event) -> Propagation>;
type Draw<T> = Arc<Mutex<dyn FnMut(&T, GpuFrame<'_>) + Send>>;

/// A retained GPU view. Read application signals in the snapshot callback and
/// record GPU commands in the draw callback. Equal snapshots reuse the cached
/// texture across ordinary UI changes. A size change redraws at physical resolution.
///
/// Use [PaintCx::animate] in the snapshot callback for continuous motion, including
/// the animation time in the returned state. Static scenes need no timer.
pub struct Viewport<T> {
    label: String,
    size: Option<Size>,
    snapshot: Box<dyn FnMut(&mut PaintCx<'_>) -> T>,
    draw: Draw<T>,
    last: Option<(Arc<T>, GpuLayer)>,
    input: Option<Input>,
    enabled: Box<dyn Fn() -> bool>,
}

impl<T: PartialEq + Send + Sync + 'static> Viewport<T> {
    /// Create a view with application-owned scene state and GPU resources.
    /// Read UI state only in `snapshot`. The draw callback must clear or fully
    /// cover the target and recreate device-specific resources if the device changes.
    pub fn new(
        label: impl Into<String>,
        snapshot: impl FnMut(&mut PaintCx<'_>) -> T + 'static,
        draw: impl FnMut(&T, GpuFrame<'_>) + Send + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            size: None,
            snapshot: Box::new(snapshot),
            draw: Arc::new(Mutex::new(draw)),
            last: None,
            input: None,
            enabled: Box::new(|| true),
        }
    }
    /// Set the preferred logical size. The view expands and can collapse to zero.
    #[must_use]
    pub fn preferred_size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Accept keyboard focus and forward input. Handle a pointer press with
    /// [Propagation::Stop] to capture the pointer until release.
    #[must_use]
    pub fn on_event(
        mut self,
        input: impl FnMut(&mut EventCx<'_>, &Event) -> Propagation + 'static,
    ) -> Self {
        self.input = Some(Box::new(input));
        self
    }

    /// Gate input and focus traversal using application state. A focused
    /// view receives [Event::FocusOut] to cancel gestures when disabled.
    #[must_use]
    pub fn enabled(mut self, enabled: impl Fn() -> bool + 'static) -> Self {
        self.enabled = Box::new(enabled);
        self
    }
}
impl<T: PartialEq + Send + Sync + 'static> Widget for Viewport<T> {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let size = self.size.unwrap_or_default();
        SizeHint::new(
            Extent::expanding(0., size.width),
            Extent::expanding(0., size.height),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let enabled = (self.enabled)();
        if !enabled && cx.has_focus() {
            cx.request_animation();
        }
        let r = cx.rect();
        if r.is_empty() {
            return;
        }
        let state = (self.snapshot)(cx);
        let layer = match &self.last {
            Some((old, layer)) if **old == state => layer.clone(),
            _ => {
                let snapshot = Arc::new(state);
                let value = snapshot.clone();
                let draw = self.draw.clone();
                let layer = GpuLayer::new(move |frame| {
                    let mut render = draw.lock().unwrap_or_else(|e| e.into_inner());
                    render(&value, frame);
                });
                self.last = Some((snapshot, layer.clone()));
                layer
            }
        };
        let styles = cx.styles();
        let m = styles.theme.metrics;
        let focused = cx.shows_focus();
        let list = cx.list();
        list.push_rounded_clip(r, m.card_radius);
        list.layer(r, layer);
        if !enabled {
            list.fill_rect(
                r,
                astra_style::EditorStyle::resolve(&styles, Default::default()).dim,
            );
        }
        list.pop_clip();
        if enabled && focused {
            list.stroke_rounded_rect(
                r,
                m.card_radius,
                Border::new(m.focus_ring_width, styles.palette.anchors.accent),
            );
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if !(self.enabled)() && !matches!(event, Event::FocusOut | Event::WindowFocusLost) {
            cx.release_focus();
            return Propagation::Continue;
        }
        let result = self
            .input
            .as_mut()
            .map_or(Propagation::Continue, |handler| handler(cx, event));
        // A pan may start with a middle or secondary press. The UI only
        // grants focus automatically for a primary press.
        if result == Propagation::Stop && matches!(event, Event::PointerDown { .. }) {
            cx.request_focus();
        }
        result
    }
    fn accepts_focus(&self) -> bool {
        self.input.is_some() && (self.enabled)()
    }
    fn role(&self) -> Role {
        Role::Canvas
    }
    fn label(&self) -> Option<String> {
        Some(self.label.clone())
    }
}

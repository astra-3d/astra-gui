//! Painter: a widget drawn by an application closure.

use astra_core::Rect;
use astra_layout::SizeHint;
use astra_render::DisplayList;
use astra_ui::{MeasureCx, PaintCx, Widget};

/// The closure a [`Painter`] draws with.
type PaintFn = dyn FnMut(&mut DisplayList, Rect);

/// A widget whose drawing is an application closure, for custom content such as a
/// preview, a chart or a placeholder: the counterpart of overriding a paint method.
///
/// The closure records into the list it is given, for the widget's rectangle. It runs
/// again when the widget moves or resizes, when a signal it read changes, or when
/// [`Ui::request_paint`](astra_ui::Ui::request_paint) is called for the widget.
pub struct Painter {
    hint: SizeHint,
    paint: Box<PaintFn>,
}

impl Painter {
    /// A painter that asks for `hint` and draws with `paint`.
    pub fn new(hint: SizeHint, paint: impl FnMut(&mut DisplayList, Rect) + 'static) -> Self {
        Self {
            hint,
            paint: Box::new(paint),
        }
    }
}

impl std::fmt::Debug for Painter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter")
            .field("hint", &self.hint)
            .finish_non_exhaustive()
    }
}

impl Widget for Painter {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        self.hint
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect();
        (self.paint)(cx.list(), rect);
    }
}

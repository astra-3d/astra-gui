//! The widget trait, the element tree used to build a UI, and semantic roles.

use std::any::Any;

use astra_core::{AccessItem, AccessState, Point, Rect, Role};
use astra_layout::SizeHint;
use astra_style::Styles;

use crate::context::{ArrangeCx, EventCx, MeasureCx, PaintCx};
use crate::event::Event;

/// Whether an event should continue to the widget's ancestors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagation {
    /// Not handled here: offer it to the parent.
    Continue,
    /// Handled: stop. A widget that stops a pointer press receives the pointer's events
    /// until the button is released.
    Stop,
}

/// A node of the interface: draws itself, sizes and places its children, and responds to
/// input.
///
/// Every method has a default, so a widget implements only what it needs. All sizes are
/// logical pixels. Signals read in [`measure`](Self::measure) or
/// [`arrange`](Self::arrange) relayout the widget when they change; signals read in
/// [`paint`](Self::paint) repaint it. Nothing else needs to be declared.
pub trait Widget: Any {
    /// Called once when the widget enters the tree, inside the widget's reactive scope:
    /// signals and effects created here live as long as the widget.
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        let _ = cx;
    }

    /// The widget's size hint. `cx` gives its children's hints. The default stacks the
    /// children: large enough for the largest.
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        astra_layout::StackLayout::default().measure(cx.child_hints())
    }

    /// Places the children inside `cx.rect()`. The default gives each child the whole
    /// rectangle.
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let rect = cx.rect();
        for i in 0..cx.child_count() {
            cx.place_child(i, rect);
        }
    }

    /// Reveal a descendant within this viewport. Scroll containers return the
    /// target's new window coordinates so enclosing containers can follow it.
    fn reveal(&mut self, _viewport: Rect, target: Rect) -> Rect {
        target
    }

    /// Records how the widget looks into `cx`, below its children.
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let _ = cx;
    }

    /// Handles an event. Pointer and key events not handled go to the parent.
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let _ = (cx, event);
        Propagation::Continue
    }

    /// Whether `point` hits the widget, given its rectangle. The default is the whole
    /// rectangle.
    fn hit_test(&self, point: Point, rect: Rect) -> bool {
        rect.contains(point)
    }

    /// Whether the widget can take keyboard focus, by click or by Tab.
    fn accepts_focus(&self) -> bool {
        false
    }

    /// What the widget is.
    fn role(&self) -> Role {
        Role::Generic
    }

    /// A short text naming the widget, for assistive technology and tests.
    fn label(&self) -> Option<String> {
        None
    }

    /// The widget's current value as text, such as a slider's number or a check box's
    /// "checked", for assistive technology and tests.
    fn value(&self) -> Option<String> {
        None
    }

    /// The widget's condition, for assistive technology: disabled, on or off, open or
    /// shut, and the number it edits.
    fn access_state(&self) -> AccessState {
        AccessState::default()
    }

    /// Where assistive technology presses the widget, given its rectangle: the centre,
    /// unless only part of it responds.
    fn press_point(&self, rect: Rect) -> Point {
        rect.center()
    }

    /// The things the widget draws itself that the user would count as separate, such as
    /// the visible rows of a menu, for assistive technology. `rect` is the widget's
    /// rectangle. Pressing an item is delivered as a click at its centre.
    fn access_items(&self, rect: Rect, styles: &Styles) -> Vec<AccessItem> {
        let _ = (rect, styles);
        Vec::new()
    }
}

/// A widget and its children, before they are part of a [`Ui`](crate::Ui).
pub struct Element {
    pub(crate) widget: Box<dyn Widget>,
    pub(crate) children: Vec<Element>,
    pub(crate) clip: bool,
    pub(crate) name: Option<NameFn>,
}

/// Gives a name when asked.
pub(crate) type NameFn = Box<dyn Fn() -> String>;

impl Element {
    /// An element for `widget`, with no children.
    pub fn new(widget: impl Widget) -> Self {
        Self {
            widget: Box::new(widget),
            children: Vec::new(),
            clip: false,
            name: None,
        }
    }

    /// Names the widget for assistive technology if it has no label of its own: for
    /// containers that show the name beside it, such as a form.
    #[must_use]
    pub fn named_by(mut self, name: impl Fn() -> String + 'static) -> Self {
        self.name = Some(Box::new(name));
        self
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Adds several children.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = Element>) -> Self {
        self.children.extend(children);
        self
    }

    /// Clips the children to the widget's rectangle.
    #[must_use]
    pub fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }
}

impl<W: Widget> From<W> for Element {
    fn from(widget: W) -> Self {
        Element::new(widget)
    }
}

impl std::fmt::Debug for Element {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Element")
            .field("role", &self.widget.role())
            .field("children", &self.children)
            .finish()
    }
}

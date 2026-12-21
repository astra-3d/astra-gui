//! Containers: a row or column of children, a panel background, and a titled section
//! card.

use astra_core::{Insets, Rect};
use astra_layout::{Align, BoxLayout, SizeHint};
use astra_render::Border;
use astra_style::{CardStyle, PanelStyle};
use astra_ui::{ArrangeCx, Element, MeasureCx, PaintCx, Role, Widget};

use crate::common::{Prop, TextCache};

/// Children in a row or a column. Spacing and padding are layout choices made by the
/// application, so they are given here rather than taken from the theme.
#[derive(Debug, Clone, Copy)]
pub struct Flex {
    layout: BoxLayout,
}

impl Flex {
    /// Children left to right.
    #[must_use]
    pub fn row() -> Self {
        Self {
            layout: BoxLayout::row(),
        }
    }

    /// Children top to bottom.
    #[must_use]
    pub fn column() -> Self {
        Self {
            layout: BoxLayout::column(),
        }
    }

    /// Space between children.
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.layout.spacing = spacing;
        self
    }

    /// Space inside the edge.
    #[must_use]
    pub fn padding(mut self, padding: Insets) -> Self {
        self.layout.padding = padding;
        self
    }

    /// Placement of children across the axis.
    #[must_use]
    pub fn cross_align(mut self, align: Align) -> Self {
        self.layout.cross_align = align;
        self
    }

    /// Placement of the children as a group along the axis.
    #[must_use]
    pub fn main_align(mut self, align: Align) -> Self {
        self.layout.main_align = align;
        self
    }

    /// The container as an element holding `children`.
    pub fn with(self, children: impl IntoIterator<Item = Element>) -> Element {
        Element::new(self).children(children)
    }
}

impl Widget for Flex {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.layout.measure(cx.child_hints())
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        arrange_box(&self.layout, cx);
    }

    fn role(&self) -> Role {
        Role::Group
    }
}

fn arrange_box(layout: &BoxLayout, cx: &mut ArrangeCx<'_>) {
    let mut rects = Vec::with_capacity(cx.child_count());
    layout.arrange(cx.child_hints(), cx.rect(), &mut rects);
    for (i, r) in rects.into_iter().enumerate() {
        cx.place_child(i, r);
    }
}

/// Which background a [`Panel`] paints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PanelKind {
    /// The surface colour: panels, menus, the window.
    #[default]
    Surface,
    /// The deeper base beneath panels.
    Base,
}

/// A background filling its rectangle, with its children stacked on top.
#[derive(Debug, Clone, Copy, Default)]
pub struct Panel {
    kind: PanelKind,
}

impl Panel {
    /// A panel of `kind`.
    #[must_use]
    pub fn new(kind: PanelKind) -> Self {
        Self { kind }
    }
}

impl Widget for Panel {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let mut hint = astra_layout::StackLayout::default().measure(cx.child_hints());
        // A panel takes the room it is given.
        hint.width = hint.width.with_stretch(1.0);
        hint.height = hint.height.with_stretch(1.0);
        hint
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let styles = cx.styles();
        let style = match self.kind {
            PanelKind::Surface => PanelStyle::surface(&styles),
            PanelKind::Base => PanelStyle::base(&styles),
        };
        let rect = cx.rect();
        cx.list().fill_rect(rect, style.background);
    }
}

/// A titled section: a card with its title above or inside it, as the theme has it, and
/// the children in a column.
#[derive(Debug)]
pub struct Section {
    dialog: bool,
    title: Prop<String>,
    cache: TextCache,
}

impl Section {
    /// A section titled `title`.
    pub fn new(title: impl Into<Prop<String>>) -> Self {
        Self {
            title: title.into(),
            dialog: false,
            cache: TextCache::default(),
        }
    }

    pub(crate) fn dialog(title: &str) -> Self {
        Self {
            dialog: true,
            ..Self::new(title)
        }
    }

    fn style(&self, styles: &astra_style::Styles) -> CardStyle {
        if self.dialog {
            CardStyle::dialog(styles)
        } else {
            CardStyle::resolve(styles)
        }
    }

    /// The section as an element holding `children`.
    pub fn with(self, children: impl IntoIterator<Item = Element>) -> Element {
        Element::new(self).children(children)
    }

    fn layout(style: &CardStyle) -> BoxLayout {
        BoxLayout::column()
            .with_spacing(style.spacing)
            .with_padding(Insets {
                top: style.title_height + style.padding.top,
                ..style.padding
            })
    }

    fn card_rect(rect: Rect, style: &CardStyle) -> Rect {
        if style.title_inside {
            return rect;
        }
        Rect::new(
            rect.min.x,
            rect.min.y + style.title_height,
            rect.max.x,
            rect.max.y,
        )
    }
}

impl Widget for Section {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = self.style(&cx.styles());
        let mut hint = Self::layout(&style).measure(cx.child_hints());
        // Wide enough for the title.
        let title = self.title.get();
        let title_w = self
            .cache
            .get(cx.fonts(), &title, &style.title)
            .size()
            .width;
        let min_w = (style.title_inset + title_w).ceil();
        hint.width.preferred = hint.width.preferred.max(min_w);
        hint.width.max = hint.width.max.max(hint.width.preferred);
        hint.width = hint.width.with_stretch(1.0);
        hint
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let style = self.style(&cx.styles());
        arrange_box(&Self::layout(&style), cx);
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let style = self.style(&cx.styles());
        let rect = cx.rect();
        let card = Self::card_rect(rect, &style);
        if style.background.a > 0.0 {
            cx.list()
                .fill_rounded_rect(card, style.radius, style.background);
        }
        if style.border_width > 0.0 {
            cx.list().stroke_rounded_rect(
                card,
                style.radius,
                Border::new(style.border_width, style.border),
            );
        }
        let title = self.title.get();
        let layout = self.cache.get(cx.fonts(), &title, &style.title);
        let baseline = rect.min.y + style.title_height - style.title_baseline_gap;
        let origin = astra_core::Point::new(
            card.min.x + style.title_inset,
            (baseline - layout.first_baseline()).round(),
        );
        cx.list().text(origin, &layout, style.title_color);
    }

    fn role(&self) -> Role {
        Role::Group
    }

    fn label(&self) -> Option<String> {
        Some(self.title.get_untracked())
    }
}

/// A row-major grid. Matching columns and rows share size constraints.
#[derive(Debug, Clone, Copy)]
pub struct Grid(astra_layout::GridLayout);

impl Grid {
    /// Wrap after this many columns. Zero is treated as one.
    #[must_use]
    pub fn new(columns: usize) -> Self {
        Self(astra_layout::GridLayout::new(columns))
    }
    /// Horizontal and vertical cell gaps in logical pixels.
    #[must_use]
    pub fn spacing(mut self, horizontal: f32, vertical: f32) -> Self {
        self.0.column_gap = horizontal;
        self.0.row_gap = vertical;
        self
    }
    /// Outer padding.
    #[must_use]
    pub fn padding(mut self, padding: Insets) -> Self {
        self.0.padding = padding;
        self
    }
    /// Place children from left to right, then top to bottom.
    pub fn with(self, children: impl IntoIterator<Item = Element>) -> Element {
        Element::new(self).children(children)
    }
}
impl Widget for Grid {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.0.measure(cx.child_hints())
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let mut cells = Vec::with_capacity(cx.child_count());
        self.0.arrange(cx.child_hints(), cx.rect(), &mut cells);
        for (index, r) in cells.into_iter().enumerate() {
            cx.place_child(index, r);
        }
    }
    fn role(&self) -> Role {
        Role::Group
    }
}

/// A two-column grid of labels and controls with vertically centred labels.
#[derive(Debug, Clone, Copy)]
pub struct Form(Grid);
impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}
impl Form {
    /// An empty form. Use [Self::with] to supply label and control pairs.
    #[must_use]
    pub fn new() -> Self {
        Self(Grid(astra_layout::GridLayout::form()))
    }
    /// Gap between labels and fields, and between successive rows.
    #[must_use]
    pub fn spacing(self, horizontal: f32, vertical: f32) -> Self {
        Self(self.0.spacing(horizontal, vertical))
    }
    /// Outer padding.
    #[must_use]
    pub fn padding(self, padding: Insets) -> Self {
        Self(self.0.padding(padding))
    }
    /// Build the form in keyboard traversal order.
    pub fn with<T: Into<Prop<String>>>(
        self,
        rows: impl IntoIterator<Item = (T, Element)>,
    ) -> Element {
        self.0.with(rows.into_iter().flat_map(|(name, control)| {
            let name = name.into();
            let shown = name.clone();
            [
                crate::Label::new(shown).into(),
                control.named_by(move || name.get_untracked()),
            ]
        }))
    }
}

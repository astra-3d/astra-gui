//! Application commands and frame controls.
use crate::{Dropdown, Flex, Label, MenuEntry, NavItem, Prop, TextCache, common::text_origin};
use astra_core::{Insets, NamedKey, PointerButton, Rect};
use astra_layout::{Align, Extent, SizeHint};
use astra_reactive::{Signal, memo};
use astra_style::{PopupStyle, ShellStyle, TextRole};
use astra_ui::{
    AccessRange, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget,
};
use std::{rc::Rc, time::Duration};

/// A named list of commands. The handler receives the chosen index.
#[derive(Clone)]
pub struct Menu {
    name: String,
    build: Rc<dyn Fn() -> Dropdown>,
}
impl Menu {
    /// Build a menu. Options are read each time the popup opens.
    pub fn new(
        name: impl Into<String>,
        options: impl Into<Prop<Vec<String>>>,
        action: impl Fn(usize) + 'static,
    ) -> Self {
        let options = options.into();
        let action = Rc::new(action);
        Self::dropdown(name, move || {
            let entries = options
                .get_untracked()
                .into_iter()
                .enumerate()
                .map(|(index, title)| {
                    let action = action.clone();
                    MenuEntry::item(title, None, move |_| action(index))
                })
                .collect();
            Dropdown::new(entries)
        })
    }
    /// Rebuild a rich dropdown for a menu heading or context menu on each opening.
    pub fn dropdown(name: impl Into<String>, build: impl Fn() -> Dropdown + 'static) -> Self {
        Self {
            name: name.into(),
            build: Rc::new(build),
        }
    }
    /// Show next to the supplied anchor in window coordinates.
    pub fn open(&self, cx: &mut EventCx<'_>, anchor: Rect) {
        (self.build)().open_at(cx, anchor)
    }
    /// A clickable menu heading for use in any row.
    #[must_use]
    pub fn heading(self) -> NavItem {
        NavItem::with_context(self.name.clone(), move |cx| self.open(cx, cx.rect()))
    }
}

/// Opens commands on a secondary click or the context menu key.
pub struct ContextMenu(Menu);
impl ContextMenu {
    /// Wrap a child with a context menu.
    pub fn wrap(menu: Menu, child: impl Into<Element>) -> Element {
        Element::new(Self(menu)).child(child)
    }
}
impl Widget for ContextMenu {
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        let anchor = match e {
            Event::PointerDown {
                button: PointerButton::Secondary,
                position,
                ..
            } => Rect::from_xywh(position.x, position.y, 0., 0.),
            Event::Key(k)
                if k.pressed
                    && (k.key.is(NamedKey::ContextMenu)
                        || k.key.is(NamedKey::F10) && k.modifiers.shift) =>
            {
                cx.rect()
            }
            _ => return Propagation::Continue,
        };
        self.0.open(cx, anchor);
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn label(&self) -> Option<String> {
        Some(self.0.name.clone())
    }
}

/// A horizontal row of menu headings.
pub struct MenuBar;
impl MenuBar {
    /// Build a menu bar from named menus.
    pub fn with(menus: impl IntoIterator<Item = Menu>) -> Element {
        Element::new(Self).child(
            Flex::row()
                .cross_align(Align::Center)
                .with(menus.into_iter().map(|m| m.heading().into())),
        )
    }
}
impl Widget for MenuBar {
    fn role(&self) -> Role {
        Role::MenuBar
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(
            cx.child_hints().first().copied().unwrap_or_default().width,
            Extent::fixed(cx.styles().theme.metrics.menu_height),
        )
    }
}

/// A vertical strip for tool buttons.
pub struct ToolRail;
impl ToolRail {
    /// Place tools in order, from top to bottom.
    pub fn with(tools: impl IntoIterator<Item = Element>) -> Element {
        Element::new(Self).child(Flex::column().cross_align(Align::Center).with(tools))
    }
}
impl Widget for ToolRail {
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some("Tools".into())
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let m = cx.styles().theme.metrics;
        let inset = ShellStyle::resolve(&cx.styles()).rail_inset;
        SizeHint::new(
            Extent::fixed(m.icon_button_size + m.spacing),
            Extent::expanding(
                0.,
                cx.child_hints()
                    .first()
                    .copied()
                    .unwrap_or_default()
                    .height
                    .preferred
                    + 2. * inset,
            ),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let inset = ShellStyle::resolve(&cx.styles()).rail_inset;
        cx.place_child(0, cx.rect().inset(Insets::symmetric(0., inset)));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        strip(cx)
    }
}
/// A tool rail's or a status bar's own surface.
fn strip(cx: &mut PaintCx<'_>) {
    let s = ShellStyle::resolve(&cx.styles());
    let r = cx.rect();
    let border = astra_render::Border::new(s.border_width, s.border);
    cx.list()
        .rounded_rect(r, s.radius, s.background, (s.radius > 0.).then_some(border));
}
fn surface(cx: &mut PaintCx<'_>) {
    let r = cx.rect();
    let color = cx.styles().theme.anchors.surface;
    cx.list().fill_rect(r, color);
}

/// A bottom row for status text, indicators and other controls.
pub struct StatusBar;
impl StatusBar {
    /// Arrange children horizontally at the theme's status height.
    pub fn with(items: impl IntoIterator<Item = Element>) -> Element {
        Element::new(Self).child(Flex::row().cross_align(Align::Center).with(items))
    }
}
impl Widget for StatusBar {
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some("Status".into())
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(
            Extent::expanding(
                0.,
                cx.child_hints()
                    .first()
                    .copied()
                    .unwrap_or_default()
                    .width
                    .preferred,
            ),
            Extent::fixed(cx.styles().theme.metrics.status_bar_height),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        cx.place_child(
            0,
            cx.rect()
                .inset(Insets::symmetric(cx.styles().theme.metrics.spacing, 0.)),
        );
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        strip(cx)
    }
}

/// A tab strip. The application chooses the content using the selected index.
pub struct Tabs {
    selected: Signal<usize>,
    names: Vec<String>,
}
impl Tabs {
    /// A tab strip above its pages. Inactive pages retain their state and
    /// leave keyboard traversal until selected again.
    pub fn with_pages<const N: usize>(
        pages: [(&str, Element); N],
        selected: Signal<usize>,
    ) -> Element {
        let labels = pages.each_ref().map(|(name, _)| *name);
        Flex::column().with([
            Self::strip(labels, selected),
            Element::new(Pages(selected))
                .children(pages.into_iter().map(|(_, page)| page))
                .clip(true),
        ])
    }

    /// A set of named pages, switched by click or arrow keys.
    pub fn strip<const N: usize>(names: [&str; N], selected: Signal<usize>) -> Element {
        let items = names.into_iter().enumerate().map(|(i, name)| {
            let item = NavItem::new(name, move || selected.set(i))
                .selected(memo(move || selected.get() == i));
            Element::new(Tab(item))
        });
        Element::new(Self {
            selected,
            names: names.map(str::to_owned).into(),
        })
        .child(Flex::row().with(items))
    }
}
struct Pages(Signal<usize>);
impl Widget for Pages {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let gap = ShellStyle::resolve(&cx.styles()).tab_gap;
        let hint = cx
            .child_hints()
            .get(self.0.get())
            .copied()
            .unwrap_or_default();
        SizeHint::new(
            Extent::expanding(0., hint.width.preferred),
            Extent::expanding(0., gap + hint.height.preferred),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let page = self.0.get();
        let mut area = cx.rect();
        let gap = ShellStyle::resolve(&cx.styles()).tab_gap;
        area.min.y = (area.min.y + gap).min(area.max.y);
        for i in 0..cx.child_count() {
            cx.place_child(i, if i == page { area } else { Rect::ZERO });
        }
    }
}
struct Tab(NavItem);
impl Widget for Tab {
    fn access_state(&self) -> AccessState {
        self.0.access_state()
    }

    fn role(&self) -> Role {
        Role::Tab
    }
    fn label(&self) -> Option<String> {
        self.0.label()
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.0.measure(cx)
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.0.paint(cx)
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if matches!(e, Event::Key(_)) {
            Propagation::Continue
        } else {
            self.0.event(cx, e)
        }
    }
}
impl Widget for Tabs {
    fn role(&self) -> Role {
        Role::TabList
    }
    fn value(&self) -> Option<String> {
        self.names.get(self.selected.get_untracked()).cloned()
    }
    fn accepts_focus(&self) -> bool {
        !self.names.is_empty()
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if cx.shows_focus() {
            let r = cx.rect();
            let s = cx.styles();
            cx.list().stroke_rounded_rect(
                r,
                s.theme.metrics.control_radius,
                astra_render::Border::new(s.theme.metrics.border_width, s.theme.anchors.accent),
            );
        }
    }
    fn event(&mut self, _: &mut EventCx<'_>, e: &Event) -> Propagation {
        if let Event::Key(k) = e
            && k.pressed
            && !self.names.is_empty()
        {
            let last = self.names.len() - 1;
            let cur = self.selected.get_untracked().min(last);
            self.selected.set(if k.key.is(NamedKey::ArrowLeft) {
                cur.saturating_sub(1)
            } else if k.key.is(NamedKey::ArrowRight) {
                (cur + 1).min(last)
            } else if k.key.is(NamedKey::Home) {
                0
            } else if k.key.is(NamedKey::End) {
                last
            } else {
                return Propagation::Continue;
            });
            return Propagation::Stop;
        }
        Propagation::Continue
    }
}

/// Determinate progress, expressed as a fraction in 0..=1.
pub struct ProgressBar(Prop<f32>);
impl ProgressBar {
    /// Follow a signal or computed fraction.
    pub fn new(value: impl Into<Prop<f32>>) -> Self {
        Self(value.into())
    }
}
impl From<f32> for Prop<f32> {
    fn from(value: f32) -> Self {
        Self::Fixed(value)
    }
}
impl Widget for ProgressBar {
    fn access_state(&self) -> AccessState {
        AccessState {
            range: Some(AccessRange {
                value: f64::from(self.0.get_untracked().clamp(0., 1.)) * 100.,
                min: 0.,
                max: 100.,
                step: 0.,
            }),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::ProgressBar
    }
    fn value(&self) -> Option<String> {
        Some(format!(
            "{:.0}%",
            self.0.get_untracked().clamp(0., 1.) * 100.
        ))
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let m = cx.styles().theme.metrics;
        SizeHint::new(
            Extent::expanding(0., m.control_height * 4.),
            Extent::fixed(m.row_spacing),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let mut r = cx.rect();
        let s = cx.styles();
        let radius = s.theme.metrics.fill_radius;
        cx.list().fill_rounded_rect(r, radius, s.palette.separator);
        r.max.x = r.x() + r.width() * self.0.get().clamp(0., 1.);
        if r.width() > 0. {
            cx.list()
                .fill_rounded_rect(r, radius, s.theme.anchors.accent);
        }
    }
}

/// A short notice that does not take focus or intercept input.
pub struct Toast {
    text: String,
    duration: Duration,
    cache: TextCache,
}
impl Toast {
    /// Show until the timeout or next user action.
    pub fn show(cx: &mut EventCx<'_>, text: impl Into<String>, duration: Duration) {
        cx.open_transient_layer(Self {
            text: text.into(),
            duration,
            cache: TextCache::default(),
        });
    }
}
impl Widget for Toast {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.start_timer(self.duration);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if matches!(event, Event::Timer(_)) {
            cx.close_own_layer()
        }
        Propagation::Continue
    }
    fn label(&self) -> Option<String> {
        Some(self.text.clone())
    }
    fn role(&self) -> Role {
        Role::Status
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let s = PopupStyle::resolve(&cx.styles());
        let label = self.cache.get_elided(
            cx.fonts(),
            &self.text,
            &s.text,
            r.width() - 4. * s.item_inset,
        );
        let w = label.size().width + 2. * s.item_inset;
        let area = Rect::from_xywh(
            r.center().x - w / 2.,
            r.max.y - s.item_height - s.item_inset,
            w,
            s.item_height,
        );
        cx.list().rounded_rect(
            area,
            s.radius,
            s.background,
            Some(astra_render::Border::new(s.border_width, s.border)),
        );
        cx.list().text(
            text_origin(area, &label, area.x() + s.item_inset),
            &label,
            s.text_color,
        );
    }
}

/// An application startup view with a title and determinate progress.
pub struct SplashScreen;
impl SplashScreen {
    /// Use as a root or layer while loading.
    pub fn view(title: impl Into<Prop<String>>, progress: impl Into<Prop<f32>>) -> Element {
        Element::new(Self).child(Flex::column().main_align(Align::Center).spacing(8.).with([
            Label::new(title).role(TextRole::Title).into(),
            ProgressBar::new(progress).into(),
        ]))
    }
}
impl Widget for SplashScreen {
    fn role(&self) -> Role {
        Role::Group
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        surface(cx)
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let w = (cx.styles().theme.metrics.control_height * 9.).min(r.width());
        cx.place_child(
            0,
            Rect::from_xywh(r.center().x - w / 2., r.y(), w, r.height()),
        );
    }
}

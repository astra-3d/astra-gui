//! A searchable settings dialog with application-owned, live controls.
use crate::{
    Dialog, Flex, Icon, IconButton, Label, NavItem, ScrollArea, TextCache, TextField,
    common::text_origin, dialog::dismiss,
};
use astra_core::{Insets, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::{Memo, Scope, Signal, effect, memo, signal};
use astra_render::Border;
use astra_style::{SettingsStyle, TextRole};
use astra_ui::{ArrangeCx, Element, EventCx, MeasureCx, PaintCx, Role, Widget, WidgetId};

/// A modal with a searchable list of sections, optional sidebar content and footer.
/// Search and navigation state live until dismissal. Controls bind to application
/// signals directly, so closing the sheet preserves changes.
#[derive(Default)]
pub struct SettingsDialog {
    sections: Vec<(String, String, Element)>,
    sidebar: Vec<Element>,
    footer: Option<Element>,
}

impl SettingsDialog {
    /// Build the controls in the dialog's reactive scope. The overview shows all
    /// sections. A category or search narrows the view without rebuilding controls.
    pub fn open(
        cx: &mut EventCx<'_>,
        description: impl Into<String>,
        build: impl FnOnce(&mut Self),
    ) {
        let scope = Scope::new();
        let content = scope.run(|| {
            let mut dialog = Self::default();
            build(&mut dialog);
            dialog.view(
                cx.id(),
                description.into(),
                &SettingsStyle::resolve(&cx.styles()),
            )
        });
        Dialog::settings_sheet(cx, scope, content)
    }

    /// Add a named section. Search matches words in the title and keywords.
    pub fn section(
        &mut self,
        title: impl Into<String>,
        keywords: &str,
        content: impl Into<Element>,
    ) {
        let name = title.into();
        let terms = format!("{name} {keywords}").to_lowercase();
        self.sections.push((name, terms, content.into()));
    }

    /// Append an application-specific entry below the category list.
    pub fn sidebar(&mut self, item: impl Into<Element>) {
        self.sidebar.push(item.into());
    }

    /// Pin additional information to the bottom of the sidebar.
    pub fn footer(&mut self, content: impl Into<Element>) {
        self.footer = Some(content.into());
    }

    fn view(self, owner: WidgetId, description: String, s: &SettingsStyle) -> Element {
        let query = signal(String::new());
        let tab = signal(0usize);
        let filter = memo(move || query.with(|q| q.trim().to_lowercase()));
        let offset = signal(0.);
        effect(move || {
            filter.with(|_| ());
            let _ = tab.get();
            offset.set_if_changed(0.);
        });
        let mut names = vec!["General".to_owned()];
        let mut terms = Vec::new();
        let mut sections = Vec::new();
        for (title, keywords, content) in self.sections {
            names.push(title);
            terms.push(keywords);
            sections.push(content);
        }
        let mut nav = vec![inset_label("Settings", s)];
        for (i, name) in names.iter().enumerate() {
            nav.push(
                NavItem::new(name.clone(), move || {
                    tab.set(i);
                    query.set(String::new());
                })
                .selected(memo(move || {
                    tab.get() == i && filter.with(String::is_empty)
                }))
                .into(),
            );
        }
        nav.extend(self.sidebar);
        let mut side = vec![
            Element::new(Search).child(
                TextField::new(query)
                    .frameless()
                    .text_role(TextRole::Small)
                    .placeholder("Search settings")
                    .autofocus(),
            ),
            ScrollArea::new()
                .auto_hide()
                .with(Flex::column().spacing(s.label_gap).with(nav)),
        ];
        if let Some(footer) = self.footer {
            side.push(footer);
        }
        let heading = memo(move || {
            if filter.with(String::is_empty) {
                names[tab.get()].clone()
            } else {
                "Search results".to_owned()
            }
        });
        let groups = Element::new(Sections {
            tab,
            filter,
            terms,
            visible: vec![],
        })
        .children(sections)
        .child(Label::new("No matching settings").role(TextRole::Muted));
        let content = Flex::column()
            .padding(Insets {
                top: s.gap,
                bottom: s.gap,
                ..Default::default()
            })
            .spacing(s.gap)
            .with([
                Flex::column().with([
                    Heading(heading, Default::default()).into(),
                    Label::new(description).role(TextRole::Muted).into(),
                ]),
                groups,
            ]);
        Element::new(Sheet)
            .child(Flex::column().spacing(s.padding / 2.).with(side))
            .child(ScrollArea::new().auto_hide().offset(offset).with(content))
            .child(IconButton::with_context(
                Icon::CLOSE,
                "Close settings",
                move |cx| dismiss(cx, owner),
            ))
    }
}

fn inset_label(name: &str, style: &SettingsStyle) -> Element {
    Flex::column()
        .padding(Insets {
            left: style.padding,
            ..Default::default()
        })
        .with([Label::new(name).role(TextRole::Muted).into()])
}

struct Sheet;
impl Sheet {
    fn rail(r: Rect, s: &SettingsStyle) -> Rect {
        let width = (r.width() / 4.)
            .max(s.sidebar * 0.65)
            .min(s.sidebar)
            .min(r.width() * 0.4);
        Rect::from_xywh(r.x(), r.y(), width.round(), r.height())
    }
}

impl Widget for Sheet {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let s = SettingsStyle::resolve(&cx.styles());
        let rail = Self::rail(r, &s);
        let pad = (s.padding * 2. / 3.).min(rail.width() / 4.);
        let remaining = (r.max.x - rail.max.x).max(0.);
        let inset = ((remaining - s.column) / 2.).max(s.inset.min(remaining / 12.));
        let close = cx.child_hints()[2]
            .width
            .preferred
            .min(remaining)
            .min(r.height());
        let x = (r.max.x - pad - close).max(rail.max.x);
        cx.place_child(
            0,
            rail.inset(Insets {
                left: pad,
                right: pad,
                top: s.padding.min(r.height() / 4.),
                bottom: s.padding.min(r.height() / 4.),
            }),
        );
        cx.place_child(
            1,
            Rect::new(
                rail.max.x + inset,
                r.y(),
                (r.max.x - inset).min(x).max(rail.max.x + inset),
                r.max.y,
            ),
        );
        cx.place_child(
            2,
            Rect::from_xywh(x, (r.y() + s.padding).min(r.max.y - close), close, close),
        );
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = SettingsStyle::resolve(&cx.styles());
        let r = cx.rect();
        let l = cx.list();
        l.fill_rounded_rect(r, s.radius, s.background);
        l.push_rounded_clip(r, s.radius);
        l.fill_rect(Self::rail(r, &s), s.rail);
        l.pop_clip();
        l.stroke_rounded_rect(r, s.radius, Border::new(s.stroke, s.edge));
    }
}

struct Search;
impl Widget for Search {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let m = cx.styles().theme.metrics;
        cx.place_child(
            0,
            r.inset(Insets {
                left: (m.icon_size + m.row_spacing).min(r.width()),
                ..Default::default()
            }),
        );
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let styles = cx.styles();
        let s = SettingsStyle::resolve(&styles);
        let t = &styles.theme;
        let icon = t.typography.small.size.min(r.height()).min(r.width());
        let edge = if cx.is_hovered() {
            t.anchors.text_muted
        } else {
            s.edge
        };
        cx.list().rounded_rect(
            r,
            r.height() / 2.,
            s.search,
            Some(Border::new(s.stroke, edge)),
        );
        let area = Rect::from_xywh(
            r.x() + (r.height() - icon) / 2.,
            r.center().y - icon / 2.,
            icon,
            icon,
        );
        Icon::SEARCH.paint(cx.list(), area.intersect(r), t.anchors.text_muted);
    }
}

struct Heading(Memo<String>, TextCache);
impl Widget for Heading {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = SettingsStyle::resolve(&cx.styles());
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(s.inset))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let styles = cx.styles();
        let s = SettingsStyle::resolve(&styles);
        let r = cx.rect();
        let text = self.1.get_elided(
            cx.fonts(),
            &self.0.get(),
            &s.heading,
            (r.width() - s.gap).max(0.),
        );
        cx.list().text(
            text_origin(r, &text, r.x()),
            &text,
            styles.theme.anchors.text,
        );
    }
    fn role(&self) -> Role {
        Role::Label
    }
    fn label(&self) -> Option<String> {
        Some(self.0.get_untracked())
    }
}

struct Sections {
    tab: Signal<usize>,
    filter: Memo<String>,
    terms: Vec<String>,
    visible: Vec<usize>,
}
impl Widget for Sections {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let query = self.filter.get();
        let tab = self.tab.get();
        self.visible.clear();
        for (i, text) in self.terms.iter().enumerate() {
            let show = if query.is_empty() {
                tab == 0 || tab == i + 1
            } else {
                query.split_whitespace().all(|word| text.contains(word))
            };
            if show {
                self.visible.push(i);
            }
        }
        if self.visible.is_empty() {
            self.visible.push(self.terms.len());
        }
        let gap = SettingsStyle::resolve(&cx.styles()).gap;
        let height = self
            .visible
            .iter()
            .map(|&i| cx.child_hints()[i].height.preferred)
            .sum::<f32>()
            + gap * self.visible.len().saturating_sub(1) as f32;
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(height))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let gap = SettingsStyle::resolve(&cx.styles()).gap;
        let mut y = r.y();
        for &i in &self.visible {
            let h = cx.child_hints()[i].height.preferred;
            cx.place_child(i, Rect::from_xywh(r.x(), y, r.width(), h));
            y += h + gap;
        }
    }
}

/// A titled group of labelled settings. Rows reserve the natural width of the
/// control first, then elide the label and description to fit the remaining space.
pub struct SettingsGroup {
    title: String,
    rows: Vec<Element>,
}

impl SettingsGroup {
    /// Start a group of related settings.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            rows: Vec::new(),
        }
    }
    /// Append a setting with a label, explanation and live control.
    #[must_use]
    pub fn row(mut self, name: &str, detail: &str, control: impl Into<Element>) -> Self {
        self.rows.push(
            Element::new(Row(name.to_owned()))
                .child(Label::new(name))
                .child(Label::new(detail).role(TextRole::Muted))
                .child(control),
        );
        self
    }
}
impl From<SettingsGroup> for Element {
    fn from(group: SettingsGroup) -> Self {
        Element::new(Group::default())
            .child(Label::new(group.title).role(TextRole::Title))
            .children(group.rows)
    }
}

#[derive(Default)]
struct Group {
    edges: Vec<f32>,
}
impl Widget for Group {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = SettingsStyle::resolve(&cx.styles());
        let h = cx
            .child_hints()
            .iter()
            .map(|v| v.height.preferred)
            .sum::<f32>();
        SizeHint::new(
            Extent::expanding(0., s.column),
            Extent::fixed(h + s.padding),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let s = SettingsStyle::resolve(&cx.styles());
        let mut y = r.y();
        self.edges.clear();
        for i in 0..cx.child_count() {
            if i > 0 {
                self.edges.push(y);
            }
            let h = cx.child_hints()[i].height.preferred;
            cx.place_child(i, Rect::from_xywh(r.x(), y, r.width(), h));
            y += h;
            if i == 0 {
                y += s.padding;
            }
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let Some((&top, dividers)) = self.edges.split_first() else {
            return;
        };
        let s = SettingsStyle::resolve(&cx.styles());
        let mut r = cx.rect();
        r.min.y = top;
        cx.list().rounded_rect(
            r,
            s.group_radius,
            s.background,
            Some(Border::new(s.stroke, s.edge)),
        );
        for &y in dividers {
            cx.list()
                .fill_rect(Rect::from_xywh(r.x(), y, r.width(), s.stroke), s.edge);
        }
    }
}

struct Row(String);
impl Widget for Row {
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some(self.0.clone())
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = SettingsStyle::resolve(&cx.styles());
        let hints = cx.child_hints();
        let text = hints[0].height.preferred + s.label_gap + hints[1].height.preferred;
        let height = text.max(hints[2].height.preferred) + s.padding;
        SizeHint::new(
            Extent::expanding(0., s.column),
            Extent::fixed(height.max(s.row_height)),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let s = SettingsStyle::resolve(&cx.styles());
        let r = cx.rect();
        let pad = s.padding.min(r.width() / 4.);
        let [title, description, control] = std::array::from_fn(|i| cx.child_hints()[i]);
        let w = control
            .width
            .preferred
            .min((r.width() - 2. * pad) * 0.55)
            .max(control.width.min)
            .min(r.width() - 2. * pad);
        let h = control.height.preferred;
        let x = r.max.x - pad - w;
        let t = title.height.preferred;
        let d = description.height.preferred;
        let y = (r.center().y - (t + d + s.label_gap) / 2.).round();
        let label_width = (x - r.x() - 2. * pad).max(0.);
        cx.place_child(0, Rect::from_xywh(r.x() + pad, y, label_width, t));
        cx.place_child(
            1,
            Rect::from_xywh(r.x() + pad, y + t + s.label_gap, label_width, d),
        );
        cx.place_child(2, Rect::from_xywh(x, (r.center().y - h / 2.).round(), w, h));
    }
}

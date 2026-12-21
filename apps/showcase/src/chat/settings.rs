//! The settings sheet edits the same signals as the composer pickers.
use super::*;
use astra::reactive::Scope;
use astra::ui::{Role, WidgetId};
use astra::widgets::TextField;

struct Sheet {
    owner: WidgetId,
    scope: Scope,
    area: Rect,
    left: f32,
}
impl Drop for Sheet {
    fn drop(&mut self) {
        self.scope.dispose()
    }
}
fn close(cx: &mut EventCx<'_>, owner: WidgetId) {
    cx.close_own_layer();
    cx.set_focus(Some(owner))
}
impl Widget for Sheet {
    fn role(&self) -> Role {
        Role::Dialog
    }
    fn label(&self) -> Option<String> {
        Some("Settings".into())
    }
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_focus()
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let w = (r.width() - 48.).clamp(0., 1024.);
        let h = (r.height() * 0.8).round();
        let a = Rect::from_xywh(
            (r.center().x - w / 2.).round(),
            (r.center().y - h / 2.).round(),
            w,
            h,
        );
        self.area = a;
        self.left = (w * 0.26).min(200.);
        let x = a.x() + self.left;
        let padding = ((a.max.x - x - 624.) / 2.).max(28.);
        cx.place_child(0, Rect::new(a.x() + 8., a.y() + 12., x - 8., a.max.y - 20.));
        cx.place_child(
            1,
            Rect::new(x + padding, a.y() + 8., a.max.x - padding, a.max.y - 8.),
        );
        cx.place_child(2, square(Point::new(a.max.x - 24., a.y() + 28.), 26.));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let a = cx.styles().theme.anchors;
        let r = cx.rect();
        let l = cx.list();
        l.fill_rect(r, Color::BLACK.with_alpha(0.30));
        l.fill_rounded_rect(self.area, 23., a.canvas);
        l.push_rounded_clip(self.area, 23.);
        l.fill_rect(
            Rect::from_xywh(self.area.x(), self.area.y(), self.left, self.area.height()),
            a.background,
        );
        l.pop_clip();
        l.rounded_rect(
            self.area,
            23.,
            Color::BLACK.with_alpha(0.),
            Some(Border::new(1., a.border)),
        );
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        match e {
            Event::PointerDown { position, .. } if !self.area.contains(*position) => {
                close(cx, self.owner)
            }
            Event::Key(k) if k.pressed && k.key.is(astra::NamedKey::Escape) => {
                close(cx, self.owner)
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}
struct Heading(&'static str, TextCache);
impl Widget for Heading {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(28.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let t = &cx.styles().theme;
        line(
            cx,
            &mut self.1,
            cx.rect(),
            self.0,
            &t.typography.title.clone().with_size(type_scale::XL),
            t.anchors.text,
        )
    }
}
struct Pill(bool);
impl Widget for Pill {
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let a = cx.styles().theme.anchors;
        cx.list().rounded_rect(
            r,
            r.height() / 2.,
            a.text.with_alpha(0.055),
            Some(Border::new(1., a.border)),
        );
        if self.0 {
            Icon::SEARCH.paint(
                cx.list(),
                square(Point::new(r.x() + 16., r.center().y), 13.),
                a.text_muted,
            )
        }
    }
}
struct Block;
impl Widget for Block {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(
            Extent::expanding(0., 0.),
            Extent::fixed(58. * cx.child_hints().len() as f32),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        for i in 0..cx.child_count() {
            cx.place_child(
                i,
                Rect::from_xywh(r.x() + 12., r.y() + 58. * i as f32, r.width() - 24., 58.),
            );
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let a = cx.styles().theme.anchors;
        cx.list()
            .rounded_rect(r, 14., a.canvas, Some(Border::new(1., a.border)));
        let mut y = r.y() + 58.;
        while y < r.max.y {
            cx.list()
                .fill_rect(Rect::from_xywh(r.x(), y, r.width(), 1.), a.border);
            y += 58.;
        }
    }
}
fn row(title: &str, desc: &str, control: impl Into<Element>) -> Element {
    Flex::row().spacing(10.).cross_align(Align::Center).with([
        Flex::column().spacing(2.).with([
            Label::new(title).into(),
            Label::new(desc).role(TextRole::Muted).into(),
        ]),
        Spacer.into(),
        control.into(),
    ])
}
fn segments(flag: Signal<bool>, names: [&str; 2]) -> Element {
    let items = names.into_iter().enumerate().map(|(i, name)| {
        Action::new(Kind::Option, name, None, move |_, _| flag.set(i == 1))
            .selected(memo(move || flag.get() == (i == 1)))
            .into()
    });
    Element::new(Pill(false)).child(Flex::row().padding(Insets::symmetric(3., 3.)).with(items))
}

const SECTIONS: [(&str, &str); 3] = [
    (
        "Responses",
        "model code concise thinking effort speed normal turbo",
    ),
    ("Input Box", "send message enter shortcut keyboard"),
    ("Appearance", "snow welcome screen particles"),
];
struct Sections {
    tab: Signal<usize>,
    query: Signal<String>,
    visible: Vec<usize>,
    empty: TextCache,
}
impl Widget for Sections {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let query = self.query.get().trim().to_lowercase();
        let tab = self.tab.get();
        self.visible = SECTIONS
            .iter()
            .enumerate()
            .filter_map(|(i, (title, terms))| {
                let show = if query.is_empty() {
                    tab == 0 || tab == i + 1
                } else {
                    title.to_lowercase().contains(&query) || terms.contains(&query)
                };
                show.then_some(i)
            })
            .collect();
        let height = self
            .visible
            .iter()
            .map(|&i| cx.child_hints()[i].height.preferred + 24.)
            .sum::<f32>();
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(height.max(48.)))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let mut y = r.y();
        for &i in &self.visible {
            let h = cx.child_hints()[i].height.preferred;
            cx.place_child(i, Rect::from_xywh(r.x(), y, r.width(), h));
            y += h + 24.;
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.visible.is_empty() {
            let t = &cx.styles().theme;
            line(
                cx,
                &mut self.empty,
                cx.rect(),
                "No matching settings",
                &t.typography.body,
                t.anchors.text_muted,
            )
        }
    }
}
pub fn show(cx: &mut EventCx<'_>, s: Session) {
    let scope = Scope::new();
    let owner = cx.id();
    let sheet = scope.run(|| {
        let query = signal(String::new());
        let tab = signal(0usize);
        let search = Element::new(Pill(true)).child(
            Flex::column()
                .padding(Insets {
                    left: 20.,
                    right: 5.,
                    ..Default::default()
                })
                .with([TextField::new(query)
                    .frameless()
                    .text_role(TextRole::Small)
                    .placeholder("Search settings")
                    .into()]),
        );
        let mut nav = vec![
            search,
            Label::new("  Settings").role(TextRole::Muted).into(),
        ];
        for (i, name) in std::iter::once("General")
            .chain(SECTIONS.iter().map(|s| s.0))
            .enumerate()
        {
            nav.push(
                Action::new(Kind::Navigation, name, None, move |_, _| {
                    tab.set(i);
                    query.set(String::new())
                })
                .selected(memo(move || tab.get() == i && query.with(String::is_empty)))
                .into(),
            );
        }
        nav.push(
            Flex::column()
                .padding(Insets {
                    top: 16.,
                    left: 10.,
                    ..Default::default()
                })
                .with([Label::new("Projects").role(TextRole::Muted).into()]),
        );
        for p in composer::projects() {
            nav.push(
                Action::new(Kind::Project, p, Some(FOLDER), move |cx, _| {
                    composer::change_project(s, p);
                    close(cx, owner)
                })
                .selected(memo(move || s.project.get() == p))
                .into(),
            );
        }
        let sidebar = Flex::column().spacing(6.).with([
            ScrollArea::new()
                .auto_hide()
                .with(Flex::column().spacing(2.).with(nav)),
            Flex::column()
                .padding(Insets {
                    left: 10.,
                    ..Default::default()
                })
                .with([
                    Label::new("Astra Chat").into(),
                    Label::new("Local session").role(TextRole::Muted).into(),
                ]),
        ]);
        let card = |code: bool, title: &str, icon: Icon, desc: &'static str| {
            Action::new(Kind::Card(desc), title, Some(icon), move |_, _| {
                s.code.set(code)
            })
            .selected(memo(move || s.code.get() == code))
            .into()
        };
        let responses = Flex::column().spacing(12.).with([
            Label::new("Response style").role(TextRole::Title).into(),
            Flex::row().spacing(12.).with([
                card(false, "Concise", Icon::CHAT, "Short answers in plain text."),
                card(
                    true,
                    "Software Engineering",
                    Icon::PEAKS,
                    "Code samples and implementation tips.",
                ),
            ]),
            Label::new("Model").role(TextRole::Title).into(),
            Element::new(Block)
                .child(row(
                    "Local model",
                    "Choose a reply preset and thinking effort.",
                    composer::model(s, Kind::Choice),
                ))
                .child(row(
                    "Response speed",
                    "Set the pace of streamed replies.",
                    composer::speed(s, Kind::Choice),
                )),
        ]);
        let section = |title: &str, option: Element| {
            Flex::column().spacing(10.).with([
                Label::new(title).role(TextRole::Title).into(),
                Element::new(Block).child(option),
            ])
        };
        let input = section(
            "Input Box",
            row(
                "Send message",
                "Choose the shortcut for sending a message.",
                segments(
                    s.command,
                    [
                        "Enter",
                        if cfg!(target_os = "macos") {
                            "Cmd+Enter"
                        } else {
                            "Ctrl+Enter"
                        },
                    ],
                ),
            ),
        );
        let appearance = section(
            "Appearance",
            row(
                "Snow",
                "Show snow on the welcome screen.",
                segments(s.snow, ["Hide", "Show"]),
            ),
        );
        let content = Flex::column()
            .padding(Insets {
                top: 16.,
                ..Default::default()
            })
            .with([
                Heading("General", Default::default()).into(),
                Label::new("Configure local responses, message shortcuts and appearance.")
                    .role(TextRole::Muted)
                    .into(),
                Flex::column()
                    .padding(Insets {
                        top: 24.,
                        ..Default::default()
                    })
                    .with([Element::new(Sections {
                        tab,
                        query,
                        visible: vec![],
                        empty: Default::default(),
                    })
                    .children([responses, input, appearance])]),
            ]);
        Element::new(Sheet {
            owner,
            scope,
            area: Rect::ZERO,
            left: 0.,
        })
        .child(sidebar)
        .child(ScrollArea::new().auto_hide().with(content))
        .child(Action::icon("Close settings", Icon::CLOSE, move |cx, _| {
            close(cx, owner)
        }))
    });
    cx.open_layer(sheet);
}

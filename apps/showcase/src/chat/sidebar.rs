//! A project reveals its own actions while the pointer is over any of its chats.
use super::*;
use astra::reactive::Memo;
struct Group(Signal<bool>);
impl Widget for Group {
    fn event(&mut self, _: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerEnter => self.0.set(true),
            Event::PointerLeave => self.0.set(false),
            _ => {}
        }
        Propagation::Continue
    }
}
struct Visible(Memo<bool>);
impl Widget for Visible {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        if self.0.get() {
            cx.child_hints()[0]
        } else {
            SizeHint::fixed(astra::Size::new(0., 0.))
        }
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        if self.0.get() {
            cx.place_child(0, cx.rect())
        }
    }
}
fn thread(s: Session, i: usize, collapsed: Signal<bool>) -> Element {
    let name = s.names.with(|names| names[i]);
    let title = memo(move || {
        let value = name.get();
        if value.trim().is_empty() {
            EXAMPLES[i].1.to_owned()
        } else {
            value
        }
    });
    let archived = signal(false);
    let unread = signal(matches!(i, 1 | 4 | 9 | 13));
    let mut row = Action::new(Kind::Thread, title, None, move |_, _| {
        unread.set(false);
        s.select(i + 1)
    })
    .selected(memo(move || s.active.get() == i + 1));
    row.note = Some((EXAMPLES[i].2, unread));
    let archive = move || {
        archived.update(|b| *b = !*b);
        if s.active.get_untracked() == i + 1 {
            s.select(0)
        }
    };
    let tools = row.tools(
        signal(false),
        Action::new(
            Kind::Icon,
            memo(move || if archived.get() { "Restore" } else { "Archive" }.to_owned()),
            Some(ARCHIVE),
            move |_, _| archive(),
        ),
        Action::icon("Conversation menu", MORE, move |cx, open| {
            Dropdown::new(vec![
                Entry::item("Rename", EDIT, move |cx| {
                    Dialog::input(cx, "Rename conversation", name)
                }),
                Entry::item("Copy title", COPY, move |cx| {
                    cx.set_clipboard_text(&title.get_untracked())
                }),
                Entry::item(
                    if unread.get_untracked() {
                        "Mark as read"
                    } else {
                        "Mark as unread"
                    },
                    Icon::CHAT,
                    move |_| unread.update(|b| *b = !*b),
                ),
                Entry::separator(),
                Entry::item(
                    if archived.get_untracked() {
                        "Restore"
                    } else {
                        "Archive"
                    },
                    ARCHIVE,
                    move |_| archive(),
                ),
            ])
            .width(208.)
            .open_signal(open)
            .open(cx)
        }),
    );
    Element::new(Visible(memo(move || {
        !collapsed.get() && s.archived.get() == archived.get()
    })))
    .child(tools)
}
fn group(s: Session, project: &'static str) -> Element {
    let over = signal(false);
    let collapsed = signal(false);
    let toggle = move || collapsed.update(|b| *b = !*b);
    let new = move || {
        s.select(0);
        composer::change_project(s, project);
        collapsed.set(false)
    };
    let header = Action::new(Kind::Project, project, Some(FOLDER), move |_, _| toggle()).tools(
        over,
        Action::icon("Project menu", MORE, move |cx, open| {
            Dropdown::new(vec![
                Entry::item("New conversation", Icon::PLUS, move |_| new()),
                Entry::item("Copy project name", COPY, move |cx| {
                    cx.set_clipboard_text(project)
                }),
                Entry::separator(),
                Entry::item(
                    if collapsed.get_untracked() {
                        "Expand project"
                    } else {
                        "Collapse project"
                    },
                    Icon::PANEL_LEFT,
                    move |_| toggle(),
                ),
            ])
            .width(216.)
            .open_signal(open)
            .open(cx)
        }),
        Action::icon("New conversation in project", Icon::PLUS, move |_, _| new()),
    );
    let threads = EXAMPLES
        .iter()
        .enumerate()
        .filter(|(_, e)| e.0 == project)
        .map(|(i, _)| thread(s, i, collapsed));
    Element::new(Group(over)).child(
        Flex::column().with([
            header,
            Flex::column()
                .padding(Insets {
                    left: 20.,
                    ..Default::default()
                })
                .with(threads),
        ]),
    )
}
pub fn build(s: Session) -> Element {
    let recent = memo(move || {
        s.titles.with(|v| {
            if v.len() > EXAMPLES.len() + 1 {
                v.last().unwrap().clone()
            } else {
                "Recent conversations".to_owned()
            }
        })
    });
    let rows = composer::projects().map(|p| group(s, p));
    let header = Flex::row()
        .cross_align(Align::Center)
        .padding(Insets {
            top: 24.,
            left: 8.,
            bottom: 3.,
            ..Default::default()
        })
        .with([
            Label::new(memo(move || {
                if s.archived.get() {
                    "Archived"
                } else {
                    "Projects"
                }
                .to_owned()
            }))
            .role(TextRole::Muted)
            .into(),
            Spacer.into(),
            Action::icon("Filter conversations", Icon::SLIDERS, move |cx, open| {
                Dropdown::new(vec![
                    Entry::item("Active conversations", Icon::CHAT, move |_| {
                        s.archived.set(false)
                    })
                    .selected(!s.archived.get_untracked()),
                    Entry::item("Archived", ARCHIVE, move |_| s.archived.set(true))
                        .selected(s.archived.get_untracked()),
                ])
                .width(220.)
                .open_signal(open)
                .open(cx)
            })
            .into(),
        ]);
    Flex::column()
        .padding(Insets {
            left: 8.,
            right: 3.,
            bottom: 8.,
            top: 0.,
        })
        .with([
            Flex::column().spacing(4.).with([
                Action::new(
                    Kind::Navigation,
                    "New Conversation",
                    Some(Icon::PLUS),
                    move |_, _| s.select(0),
                )
                .selected(memo(move || s.active.get() == 0))
                .into(),
                Action::new(Kind::Navigation, recent, Some(Icon::CLOCK), move |cx, _| {
                    let last = s.titles.with(|v| v.len() - 1);
                    if last > EXAMPLES.len() {
                        s.select(last)
                    } else {
                        s.search(cx)
                    }
                })
                .selected(memo(move || {
                    s.active.get() > EXAMPLES.len()
                        && s.titles.with(|v| v.len() == s.active.get() + 1)
                }))
                .into(),
                Action::new(
                    Kind::Navigation,
                    "Archived conversations",
                    Some(ARCHIVE),
                    move |_, _| s.archived.update(|v| *v = !*v),
                )
                .selected(s.archived)
                .into(),
            ]),
            header,
            ScrollArea::new()
                .auto_hide()
                .with(Flex::column().spacing(5.).with(rows)),
            Action::new(Kind::Navigation, "Settings", Some(GEAR), move |cx, _| {
                settings::show(cx, s)
            })
            .into(),
        ])
}

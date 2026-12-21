//! Local response presets and project context for the composer.
use super::*;

const EFFORT: [&str; 4] = ["Low", "Medium", "High", "Extra High"];

pub fn model(s: Session, kind: Kind) -> Action {
    let name = memo(move || {
        if s.code.get() {
            format!("Astra Code  {}", EFFORT[s.effort.get()])
        } else {
            "Astra Concise".to_owned()
        }
    });
    Action::new(kind, name, Some(Icon::PEAKS), move |cx, open| {
        let mut effort = vec![Entry::heading("Thinking effort")];
        for (i, label) in EFFORT.iter().enumerate() {
            effort.push(
                Entry::item(*label, Icon::GRAPH, move |_| {
                    s.effort.set(i);
                    s.code.set(true)
                })
                .selected(i == s.effort.get_untracked()),
            );
        }
        let code = s.code.get_untracked();
        let mut items = vec![
            Entry::heading("Model"),
            Entry::item("Astra Concise", Icon::CHAT, move |_| s.code.set(false)).selected(!code),
            Entry::submenu(
                format!("Astra Code  {}", EFFORT[s.effort.get_untracked()]),
                Icon::PEAKS,
                effort,
            )
            .selected(code),
        ];
        if kind == Kind::Compact {
            items.extend([
                Entry::separator(),
                Entry::heading("Local examples"),
                Entry::item("Markdown and code", EDIT, move |_| s.select(2))
                    .detail("Open a formatted sample reply"),
                Entry::item("Keyboard shortcuts", Icon::PANEL_BOTTOM, move |_| {
                    s.select(3)
                })
                .detail("Explore the input controls"),
                Entry::separator(),
                Entry::item("Response settings", GEAR, move |cx| settings::show(cx, s)),
            ]);
        }
        Dropdown::new(items).width(296.).open_signal(open).open(cx)
    })
}
pub fn speed(s: Session, kind: Kind) -> Action {
    Action::new(
        kind,
        memo(move || if s.fast.get() { "Turbo" } else { "Normal" }.to_owned()),
        (kind == Kind::Compact).then_some(SHIELD),
        move |cx, open| {
            let fast = s.fast.get_untracked();
            Dropdown::new(vec![
                Entry::heading("Response speed"),
                Entry::item("Normal", Icon::CLOCK, move |_| s.fast.set(false))
                    .detail("Stream a few characters at a time")
                    .selected(!fast),
                Entry::item("Turbo", Icon::GRAPH, move |_| s.fast.set(true))
                    .detail("Stream larger chunks of text")
                    .selected(fast),
            ])
            .width(268.)
            .open_signal(open)
            .open(cx)
        },
    )
}
pub fn insert(s: Session) -> Action {
    Action::icon("Insert", Icon::PLUS, move |cx, open| {
        let entries = [
            ("Code block", "\n```rust\n\n```"),
            ("Checklist", "\n- [ ] "),
            ("Heading", "\n## "),
        ]
        .map(|(title, text)| {
            Entry::item(title, EDIT, move |_| s.draft.update(|d| d.push_str(text)))
        });
        Dropdown::new(entries.into())
            .width(190.)
            .open_signal(open)
            .open(cx)
    })
}
pub fn computer() -> Action {
    let info = |cx: &mut EventCx<'_>| {
        Dialog::message(
            cx,
            "Offline demo",
            "Astra uses local sample replies. This demo never connects to a remote host.",
        )
    };
    Action::new(
        Kind::Chip,
        "This Computer",
        Some(COMPUTER),
        move |cx, open| {
            Dropdown::new(vec![
                Entry::item("This Computer", COMPUTER, |_| {})
                    .detail("Runs on this machine")
                    .selected(true),
                Entry::item("Remote", Icon::GRAPH, info).detail("Cloud environment · Preview"),
                Entry::separator(),
                Entry::submenu(
                    "SSH Host",
                    Icon::PANEL_BOTTOM,
                    vec![
                        Entry::heading("No hosts configured"),
                        Entry::item("About SSH", SHIELD, info),
                    ],
                ),
            ])
            .width(246.)
            .open_signal(open)
            .open(cx)
        },
    )
}
pub fn projects() -> impl Iterator<Item = &'static str> {
    EXAMPLES
        .iter()
        .enumerate()
        .filter(|(i, e)| *i == 0 || EXAMPLES[*i - 1].0 != e.0)
        .map(|(_, e)| e.0)
}
pub fn change_project(s: Session, project: &'static str) {
    s.project.set(project);
    s.projects.update(|v| v[s.active.get_untracked()] = project);
}
pub fn project(s: Session) -> Action {
    Action::new(
        Kind::Chip,
        memo(move || s.project.get().to_owned()),
        Some(Icon::FOLDER),
        move |cx, open| {
            let items = projects()
                .map(|project| {
                    Entry::item(project, FOLDER, move |_| change_project(s, project))
                        .selected(project == s.project.get_untracked())
                })
                .collect();
            Dropdown::new(items)
                .width(240.)
                .open_signal(open)
                .searchable("Search Projects", "No projects found")
                .open(cx)
        },
    )
}
pub fn checkout(s: Session) -> Action {
    Action::new(
        Kind::Chip,
        "Local Checkout",
        Some(Icon::PANEL_BOTTOM),
        move |cx, open| {
            Dropdown::new(vec![
                Entry::item("Local Checkout", Icon::PANEL_BOTTOM, |_| {})
                    .detail("Use in-memory project examples")
                    .selected(true),
                Entry::separator(),
                Entry::item("Search conversations", Icon::SEARCH, move |cx| s.search(cx)),
            ])
            .width(276.)
            .open_signal(open)
            .open(cx)
        },
    )
}

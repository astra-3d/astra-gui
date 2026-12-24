use super::*;
use astra_canvas::Camera;
use astra_core::{Key, NamedKey, PointerButton, Size};
use astra_reactive::{Signal, signal};
use astra_style::{GraphStyle, Styles};
use astra_text::FontSystem;
use astra_ui::{InputEvent, Ui};
use std::{rc::Rc, time::Duration};

fn nodes() -> Vec<Node> {
    (0..3)
        .map(|id| Node {
            id,
            rect: Rect::from_xywh(20. + id as f32 * 200., 50., 120., 100.),
            title: format!("Node {id}"),
            category: "Land".into(),
            inputs: vec![Port::new("Height")],
            outputs: vec![Port::new("Height")],
            folded: false,
        })
        .collect()
}
fn link(source: u64, target: u64) -> Link {
    Link {
        from: Socket {
            node: source,
            port: 0,
        },
        to: Socket {
            node: target,
            port: 0,
        },
    }
}
fn ui() -> (Ui, Signal<Vec<Edit>>, Signal<Rc<Graph>>) {
    editor_ui(None)
}
fn editor_ui(types: Option<Vec<NodeType>>) -> (Ui, Signal<Vec<Edit>>, Signal<Rc<Graph>>) {
    let graph = signal(Rc::new(Graph::new(nodes(), vec![link(1, 2)]).unwrap()));
    let edits = signal(vec![]);
    let editor = GraphEditor::new(
        graph,
        signal(Some(Camera::new(Point::new(300., 150.), 1.))),
        signal(Selection::new()),
        |_, _, _| {},
        move |edit| edits.update(|v| v.push(edit)),
    )
    .picker(vec![
        ("Terrain".into(), "Hills".into()),
        ("Mix".into(), "Blend".into()),
    ]);
    let editor = if let Some(types) = types {
        editor.node_types(types)
    } else {
        editor
    };
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/NotoSans-Regular.ttf"
        ))
        .unwrap(),
    );
    let mut u = Ui::new(fonts, editor);
    u.set_size(Size::new(600., 300.));
    u.frame(Duration::ZERO);
    (u, edits, graph)
}
fn button(u: &mut Ui, button: PointerButton, pressed: bool) {
    u.handle_input(InputEvent::PointerButton { button, pressed });
}
fn point(u: &mut Ui, x: f32, y: f32) {
    u.handle_input(InputEvent::PointerMove(Point::new(x, y)));
}
fn key(u: &mut Ui, key: NamedKey) {
    u.handle_input(InputEvent::Key {
        key: Key::Named(key),
        pressed: true,
        repeat: false,
        text: None,
    });
}

#[test]
fn links_are_typed_and_an_input_has_only_one_source() {
    let mut data = nodes();
    assert_eq!(
        Graph::new(data.clone(), vec![link(0, 2), link(1, 2)]).unwrap_err(),
        GraphError::Occupied
    );
    for bad in [
        link(1, 1),
        link(1, 9),
        Link {
            from: Socket { node: 0, port: 1 },
            ..link(0, 2)
        },
    ] {
        assert_eq!(
            Graph::new(data.clone(), vec![bad]).unwrap_err(),
            GraphError::InvalidLink
        );
    }
    data[0].outputs[0] = Port::new("Colour");
    assert_eq!(
        Graph::new(data.clone(), vec![link(0, 2)]).unwrap_err(),
        GraphError::InvalidLink
    );
    data[0].id = 2;
    assert_eq!(
        Graph::new(data, vec![]).unwrap_err(),
        GraphError::InvalidNode
    );
}
#[test]
fn replacing_a_wire_is_only_a_request_and_cancellation_keeps_it() {
    let (mut u, edits, graph) = ui();
    for (a, b) in [(140., 420.), (420., 140.)] {
        point(&mut u, a, 115.);
        button(&mut u, PointerButton::Primary, true);
        point(&mut u, b, 115.);
        u.frame(Duration::ZERO);
        button(&mut u, PointerButton::Primary, false);
    }
    assert_eq!(edits.get(), vec![Edit::Connect(link(0, 2)); 2]);
    assert_eq!(graph.get().links(), &[link(1, 2)]);
    point(&mut u, 140., 115.);
    button(&mut u, PointerButton::Primary, true);
    point(&mut u, 420., 115.);
    key(&mut u, NamedKey::Escape);
    button(&mut u, PointerButton::Primary, false);
    assert_eq!(edits.get().len(), 2);
    button(&mut u, PointerButton::Secondary, true);
    button(&mut u, PointerButton::Secondary, false);
    assert_eq!(edits.get().last(), Some(&Edit::Disconnect(link(1, 2))));
}
#[test]
fn a_double_click_bends_a_wire_and_its_point_can_be_dragged_and_removed() {
    let (mut u, edits, graph) = ui();
    let wire = link(1, 2);
    let click = |u: &mut Ui| {
        button(u, PointerButton::Primary, true);
        button(u, PointerButton::Primary, false);
    };
    point(&mut u, 380., 115.);
    click(&mut u);
    assert!(edits.get().is_empty(), "one click only selects");
    click(&mut u);
    let bent = |x, y| Route {
        link: wire,
        points: vec![Point::new(x, y)],
    };
    assert_eq!(edits.get(), vec![Edit::Route(bent(380., 115.))]);
    graph.set(Rc::new(
        Graph::new(nodes(), vec![wire])
            .unwrap()
            .routed(vec![bent(380., 115.)]),
    ));
    u.frame(Duration::ZERO);
    u.frame(Duration::from_secs(2));
    // Escape leaves the point where it was, a release asks for the new place.
    for last in [NamedKey::Escape, NamedKey::Shift] {
        point(&mut u, 381., 116.);
        button(&mut u, PointerButton::Primary, true);
        point(&mut u, 380., 215.);
        u.frame(Duration::ZERO);
        key(&mut u, last);
        button(&mut u, PointerButton::Primary, false);
    }
    assert_eq!(edits.get().len(), 2);
    assert_eq!(edits.get()[1], Edit::Route(bent(380., 215.)));
    point(&mut u, 380., 115.);
    button(&mut u, PointerButton::Secondary, true);
    button(&mut u, PointerButton::Secondary, false);
    let direct = Route {
        link: wire,
        points: vec![],
    };
    assert_eq!(edits.get().last(), Some(&Edit::Route(direct)));
}
#[test]
fn routes_belong_to_wires_and_follow_their_nodes() {
    let route = |link, y| Route {
        link,
        points: vec![Point::new(380., y)],
    };
    let far = route(link(1, 2), 900.);
    let graph = Graph::new(nodes(), vec![link(1, 2)]).unwrap();
    assert_eq!(astra_canvas::Scene::bounds(&graph).max.y, 150.);
    let unusable = route(link(1, 2), f32::NAN);
    let graph = graph.routed(vec![unusable, far.clone(), route(link(0, 1), 80.)]);
    let kept = graph.routes();
    assert_eq!(kept.len(), 1, "there is no wire from 0 to 1");
    assert_eq!(kept[0], far);
    assert_eq!(astra_canvas::Scene::bounds(&graph).max.y, 900.);
    let down = Vec2::new(0., 10.);
    assert_eq!(
        graph.routes_moved(&Selection::from([1, 2]), down),
        [route(link(1, 2), 910.)]
    );
    assert_eq!(graph.routes_moved(&Selection::from([1]), down), [far]);
    let all = graph.fragment(&Selection::from([0, 1, 2]));
    let read = Fragment::from_clipboard(&all.clipboard_text().unwrap()).unwrap();
    assert_eq!(read, all);
    let copy = read.placed(10, down).unwrap();
    assert_eq!(copy.routes, [route(link(11, 12), 910.)]);
}
/// The frame of a group that is far from the origin does not reach back to it.
#[test]
fn a_group_adds_only_its_frame_to_the_bounds() {
    let group = Group {
        title: "Far".into(),
        members: Selection::from([1, 2]),
    };
    let graph = Graph::annotated(nodes()[1..].to_vec(), vec![], vec![group], vec![]).unwrap();
    let bounds = astra_canvas::Scene::bounds(&graph);
    assert!(bounds.x() > 200. && bounds.y() > 0., "{bounds:?}");
}
/// An editor in the editor look with nodes that are large enough for its cards.
fn split_ui(build: impl FnOnce(GraphEditor) -> GraphEditor) -> (Ui, Signal<Vec<Edit>>) {
    let mut all = nodes();
    for n in &mut all {
        n.rect = Rect::from_xywh(20. + n.id as f32 * 200., 60., 160., 120.);
    }
    let group = Group {
        title: "Terrain".into(),
        members: Selection::from([0, 1]),
    };
    let graph = Graph::annotated(all, vec![link(1, 2)], vec![group], vec![]).unwrap();
    let edits = signal(vec![]);
    let editor = GraphEditor::new(
        signal(Rc::new(graph)),
        signal(Some(Camera::new(Point::new(300., 150.), 1.))),
        signal(Selection::new()),
        |_, _, _| {},
        move |edit| edits.update(|v| v.push(edit)),
    );
    let theme = astra_style::Theme::editor_dark();
    let mut u = Ui::with_theme(FontSystem::without_system_fonts(), theme, build(editor));
    u.set_size(Size::new(600., 300.));
    u.frame(Duration::ZERO);
    (u, edits)
}
#[test]
fn the_arrow_of_a_card_folds_it_and_the_dots_of_a_group_open_its_menu() {
    let (mut u, edits) = split_ui(|e| e);
    let styles = astra_style::Styles::new(astra_style::Theme::editor_dark());
    let s = astra_style::GraphStyle::resolve(&styles);
    let cards = s.split.as_ref().unwrap();
    let card = Rect::from_xywh(20., 60., 160., 120.);
    let arrow = cards.arrow(card, s.header, 1.);
    click(&mut u, arrow.x, arrow.y);
    assert_eq!(edits.get(), [Edit::Fold(0)]);
    // Beside the arrow a press belongs to the card.
    click(&mut u, 80., arrow.y);
    assert_eq!(edits.get().len(), 1);
    let frame = s.frame(card.union(Rect::from_xywh(220., 60., 160., 120.)));
    let dots = cards.dots(frame, 1.);
    click(&mut u, dots.x, dots.y);
    assert_eq!(u.layers().len(), 1);
    for k in [NamedKey::ArrowDown, NamedKey::ArrowDown, NamedKey::Enter] {
        key(&mut u, k);
        u.frame(Duration::ZERO);
    }
    let members = Selection::from([0, 1]);
    assert_eq!(edits.get().last(), Some(&Edit::Ungroup(members)));
}
#[test]
fn the_hand_moves_the_view_and_leaves_the_nodes() {
    let hand = signal(true);
    let view = signal(None);
    let (mut u, edits) = split_ui(|e| e.hand(hand).view(view));
    let drag = |u: &mut Ui| {
        point(u, 80., 120.);
        button(u, PointerButton::Primary, true);
        point(u, 110., 130.);
        u.frame(Duration::ZERO);
        button(u, PointerButton::Primary, false);
        u.frame(Duration::ZERO);
    };
    let center = || view.get().unwrap().1.center;
    drag(&mut u);
    assert_eq!(center(), Point::new(270., 140.));
    assert!(edits.get().is_empty());
    hand.set(false);
    drag(&mut u);
    assert_eq!(center(), Point::new(270., 140.));
    assert!(matches!(edits.get()[..], [Edit::Move(..)]));
}
#[test]
fn an_application_can_draw_cards_in_another_style() {
    // In a window with the usual look, whose cards have neither an arrow nor split sides.
    let look = |_: &Styles| GraphStyle::resolve(&Styles::new(astra_style::Theme::editor_dark()));
    let edits = signal(vec![]);
    let graph = Graph::new(
        vec![Node {
            rect: Rect::from_xywh(0., 0., 160., 120.),
            ..nodes().remove(0)
        }],
        vec![],
    );
    let editor = GraphEditor::new(
        signal(Rc::new(graph.unwrap())),
        signal(Some(Camera::new(Point::new(300., 150.), 1.))),
        signal(Selection::new()),
        |_, _, _| {},
        move |edit| edits.update(|v| v.push(edit)),
    );
    let mut u = Ui::new(FontSystem::without_system_fonts(), editor.style(look));
    u.set_size(Size::new(600., 300.));
    u.frame(Duration::ZERO);
    let s = look(&Styles::new(astra_style::Theme::dark()));
    let arrow =
        (s.split.as_ref().unwrap()).arrow(Rect::from_xywh(0., 0., 160., 120.), s.header, 1.);
    click(&mut u, arrow.x, arrow.y);
    assert_eq!(edits.get(), [Edit::Fold(0)]);
}
#[test]
fn an_application_can_ask_for_texts_itself() {
    let (mut u, edits) = split_ui(|e| {
        e.without_dialogs().style(|styles| {
            let mut s = GraphStyle::resolve(styles);
            s.split.as_mut().unwrap().icons[1] = 0.;
            s
        })
    });
    u.set_focus(Some(u.root()));
    u.handle_input(InputEvent::Key {
        key: Key::Character("c".into()),
        pressed: true,
        repeat: false,
        text: None,
    });
    assert!(matches!(&edits.get()[..], [Edit::Comment(_, text)] if text.is_empty()));
    // There is no arrow, so a press there belongs to the card.
    let s = GraphStyle::resolve(&Styles::new(astra_style::Theme::editor_dark()));
    let cards = s.split.as_ref().unwrap();
    let arrow = cards.arrow(Rect::from_xywh(20., 60., 160., 120.), s.header, 1.);
    click(&mut u, arrow.x, arrow.y);
    assert_eq!(edits.get().len(), 1);
    assert_eq!(u.layers().len(), 0);
}
#[test]
fn an_application_can_bring_its_own_picker() {
    let offers = signal(vec![]);
    let types = |title: &str, input: &str| NodeType {
        category: "Land".into(),
        title: title.into(),
        inputs: vec![Port::new(input)],
        outputs: vec![],
    };
    let (mut u, _) = split_ui(|e| {
        e.node_types(vec![types("Hills", "Height"), types("Paint", "Colour")])
            .custom_picker(move |_, found| offers.set(found))
    });
    u.set_focus(Some(u.root()));
    key(&mut u, NamedKey::Insert);
    let kinds: Vec<usize> = offers.get().iter().map(|o| o.0).collect();
    assert_eq!(kinds, [0, 1]);
    // A link dropped on nothing is offered only what it fits.
    let styles = astra_style::Styles::new(astra_style::Theme::editor_dark());
    let s = astra_style::GraphStyle::resolve(&styles);
    point(&mut u, 580., 60. + s.split.as_ref().unwrap().ports[0]);
    button(&mut u, PointerButton::Primary, true);
    point(&mut u, 590., 280.);
    button(&mut u, PointerButton::Primary, false);
    let found = offers.get();
    assert_eq!(found.len(), 1);
    assert!(matches!(
        found[0],
        (
            0,
            Edit::AddConnected {
                kind: 0,
                port: 0,
                ..
            }
        )
    ));
}
#[test]
fn move_delete_and_picker_send_one_command_each() {
    let (mut u, edits, _) = ui();
    assert_eq!(u.frame(Duration::ZERO).1.painted, 0);
    point(&mut u, 60., 85.);
    button(&mut u, PointerButton::Primary, true);
    point(&mut u, 85., 90.);
    assert!(edits.get().is_empty());
    button(&mut u, PointerButton::Primary, false);
    key(&mut u, NamedKey::Delete);
    key(&mut u, NamedKey::Insert);
    u.frame(Duration::ZERO);
    assert_eq!(u.layers().len(), 1);
    key(&mut u, NamedKey::ArrowDown);
    key(&mut u, NamedKey::Enter);
    assert!(u.layers().is_empty());
    assert_eq!(u.focus(), Some(u.root()));
    assert_eq!(
        edits.get(),
        vec![
            Edit::Move(Selection::from([0]), Vec2::new(25., 5.)),
            Edit::Delete(Selection::from([0])),
            Edit::Add(1, Point::new(300., 150.))
        ]
    );
}

#[test]
fn group_header_drag_moves_all_members_and_comments_have_independent_hit_targets() {
    let (mut u, edits, graph) = ui();
    let members = Selection::from([0, 1]);
    let group = Group {
        title: "Terrain".into(),
        members: members.clone(),
    };
    let note = Comment {
        id: 4,
        text: "Use the left source".into(),
        rect: Rect::from_xywh(5., 195., 175., 65.),
    };
    assert_eq!(
        Graph::annotated(nodes(), vec![], vec![group.clone(), group.clone()], vec![]).unwrap_err(),
        GraphError::InvalidGroup
    );
    graph.set(Rc::new(
        Graph::annotated(nodes(), vec![], vec![group], vec![note]).unwrap(),
    ));
    u.frame(Duration::ZERO);
    for (x, y) in [(50., 22.), (25., 210.)] {
        point(&mut u, x, y);
        button(&mut u, PointerButton::Primary, true);
        point(&mut u, x + 15., y + 12.);
        u.frame(Duration::ZERO);
        button(&mut u, PointerButton::Primary, false);
    }
    let delta = Vec2::new(15., 12.);
    assert_eq!(
        edits.get(),
        vec![
            Edit::Move(members, delta),
            Edit::Move(Selection::from([4]), delta)
        ]
    );
}

#[test]
fn comment_dialog_commits_only_on_confirmation() {
    let (mut u, edits, _) = ui();
    u.set_focus(Some(u.root()));
    for action in [NamedKey::Escape, NamedKey::Enter] {
        for text in ["c", "source"] {
            u.handle_input(InputEvent::Key {
                key: Key::Character(text.into()),
                pressed: true,
                repeat: false,
                text: Some(text.into()),
            });
            u.frame(Duration::ZERO);
        }
        assert!(edits.get().is_empty());
        key(&mut u, action);
        u.frame(Duration::ZERO);
        assert!(u.layers().is_empty());
    }
    assert_eq!(
        edits.get(),
        vec![Edit::Comment(Point::new(300., 150.), "source".into())]
    );
}

fn character(u: &mut Ui, c: &str) {
    u.handle_input(InputEvent::Key {
        key: Key::Character(c.into()),
        pressed: true,
        repeat: false,
        text: Some(c.into()),
    });
}
fn click(u: &mut Ui, x: f32, y: f32) {
    point(u, x, y);
    button(u, PointerButton::Primary, true);
    button(u, PointerButton::Primary, false);
}
#[test]
fn clipboard_preserves_only_internal_structure_and_remaps_ids() {
    let graph = Graph::annotated(
        nodes(),
        vec![link(0, 1), link(1, 2)],
        vec![Group {
            title: "Grup".into(),
            members: Selection::from([0, 1]),
        }],
        vec![Comment {
            id: 3,
            text: "🗻\nölçü".into(),
            rect: Rect::from_xywh(0., 0., 40., 30.),
        }],
    )
    .unwrap();
    let part = graph.fragment(&Selection::from([0, 1, 3]));
    let data = part.clipboard_text().unwrap();
    assert_eq!(Fragment::from_clipboard(&data).unwrap(), part);
    assert!(graph.fragment(&Selection::new()).clipboard_text().is_none());
    assert!(graph.fragment(&Selection::from([1, 2])).groups.is_empty());
    assert!(part.clone().placed(u64::MAX, Vec2::ZERO).is_none());
    let copy = part.clone().placed(10, Vec2::new(8., 15.)).unwrap();
    assert_eq!(copy.links, vec![link(10, 11)]);
    assert_eq!(copy.groups[0].members, Selection::from([10, 11]));
    assert_eq!(copy.comments[0].id, 12);
    assert_eq!(copy.comments[0].rect.min, Point::new(8., 15.));
    assert!(Fragment::from_clipboard("foreign text").is_none());
    assert!(
        Fragment::from_clipboard(&data.replace("astra-nodegraph/1", "astra-nodegraph/2")).is_none()
    );
    let mut broken = part;
    broken.links.push(link(1, 2));
    assert!(Fragment::from_clipboard(&broken.clipboard_text().unwrap()).is_none());
    broken.links.clear();
    broken.nodes[0].rect.max.x = f32::MAX;
    assert!(Fragment::from_clipboard(&broken.clipboard_text().unwrap()).is_none());
}

#[test]
fn paste_shortcut_uses_pointer_and_empty_copy_keeps_previous_clipboard() {
    let (mut u, edits, graph) = ui();
    click(&mut u, 70., 95.);
    let command = astra_core::Modifiers {
        ctrl: true,
        logo: true,
        ..Default::default()
    };
    u.handle_input(InputEvent::Modifiers(command));
    character(&mut u, "c");
    click(&mut u, 310., 250.);
    character(&mut u, "c");
    character(&mut u, "v");
    let fragment = graph.get().fragment(&Selection::from([0]));
    assert_eq!(
        edits.get(),
        vec![Edit::Paste(fragment, Point::new(310., 250.))]
    );
    assert!(u.layers().is_empty());
}

#[test]
fn select_and_remove_a_link_in_either_style() {
    let (mut u, edits, graph) = ui();
    let mut data = nodes();
    data[2].rect = data[2].rect.translate(Vec2::new(0., 100.));
    graph.set(Rc::new(Graph::new(data, vec![link(1, 2)]).unwrap()));
    u.frame(Duration::ZERO);
    // Near t=0.2, the curve passes through (360,125), the line through (360,140).
    click(&mut u, 360., 125.);
    key(&mut u, NamedKey::Delete);
    character(&mut u, "l");
    u.frame(Duration::ZERO);
    click(&mut u, 360., 140.);
    key(&mut u, NamedKey::Backspace);
    button(&mut u, PointerButton::Secondary, true);
    button(&mut u, PointerButton::Secondary, false);
    assert_eq!(edits.get(), vec![Edit::Disconnect(link(1, 2)); 3]);
}

#[test]
fn persistent_source_can_feed_two_inputs_until_escape() {
    let (mut u, edits, _) = ui();
    u.handle_input(InputEvent::Modifiers(astra_core::Modifiers {
        shift: true,
        ..Default::default()
    }));
    click(&mut u, 140., 115.);
    u.handle_input(InputEvent::Modifiers(Default::default()));
    click(&mut u, 220., 115.);
    click(&mut u, 420., 115.);
    key(&mut u, NamedKey::Escape);
    click(&mut u, 220., 115.);
    assert_eq!(
        edits.get(),
        vec![Edit::Connect(link(0, 1)), Edit::Connect(link(0, 2))]
    );
}

#[test]
fn drop_filters_by_direction_and_type_and_keeps_original_indices() {
    let types = vec![
        NodeType {
            title: "Source".into(),
            category: "Terrain/Generators".into(),
            inputs: vec![],
            outputs: vec![Port::new("Height")],
        },
        NodeType {
            title: "Colour".into(),
            category: "Other".into(),
            inputs: vec![Port::new("Colour")],
            outputs: vec![],
        },
        NodeType {
            title: "Blend".into(),
            category: "Terrain/Mix".into(),
            inputs: vec![Port::new("Colour"), Port::new("Height")],
            outputs: vec![],
        },
    ];
    let (mut u, edits, graph) = editor_ui(Some(types));
    for (x, input, kind, port) in [(140., false, 2, 1), (420., true, 0, 0)] {
        point(&mut u, x, 115.);
        button(&mut u, PointerButton::Primary, true);
        point(&mut u, 300., 240.);
        button(&mut u, PointerButton::Primary, false);
        u.frame(Duration::ZERO);
        assert_eq!(u.layers().len(), 1);
        for k in [
            NamedKey::ArrowRight,
            NamedKey::Enter,
            NamedKey::Backspace,
            NamedKey::ArrowLeft,
            NamedKey::Enter,
            NamedKey::Enter,
            NamedKey::Enter,
        ] {
            key(&mut u, k);
            u.frame(Duration::ZERO);
        }
        assert!(u.layers().is_empty());
        assert_eq!(
            edits.get().last(),
            Some(&Edit::AddConnected {
                kind,
                port,
                input,
                socket: Socket {
                    node: if input { 2 } else { 0 },
                    port: 0
                },
                at: Point::new(300., 240.)
            })
        );
    }
    assert_eq!(edits.get().len(), 2);
    assert_eq!(graph.get().links(), &[link(1, 2)]);
}

#[test]
fn nested_picker_searches_every_category_and_escape_returns_to_parent() {
    let types = ["Terrain/Sources", "Terrain/Filters", "Outputs"]
        .into_iter()
        .zip(["Hills", "Blend", "Contour map"])
        .map(|(category, title)| NodeType {
            title: title.into(),
            category: category.into(),
            inputs: vec![],
            outputs: vec![],
        })
        .collect();
    let (mut u, edits, _) = editor_ui(Some(types));
    u.set_focus(Some(u.root()));
    for action in [
        NamedKey::Insert,
        NamedKey::Enter,
        NamedKey::Enter,
        NamedKey::Escape,
    ] {
        key(&mut u, action);
        u.frame(Duration::ZERO);
        assert_eq!(u.layers().len(), 1);
    }
    for c in ["c", "t", "m"] {
        character(&mut u, c);
        u.frame(Duration::ZERO);
    }
    key(&mut u, NamedKey::Enter);
    assert_eq!(edits.get(), vec![Edit::Add(2, Point::new(300., 150.))]);
    assert!(u.layers().is_empty());
}

/// In the reference look a card has a row per port: inputs first, then outputs.
#[test]
fn listed_ports_connect_on_their_own_rows() {
    let theme = astra_style::Theme::reference_dark();
    let style = astra_style::GraphStyle::resolve(&astra_style::Styles::new(theme.clone()));
    let rows = style.rows.clone().unwrap();
    let size = rows.size(style.header, 3, true);
    let node = |id: u64, x: f32| Node {
        id,
        rect: Rect::from_xywh(x, 40., size.width, size.height),
        title: format!("Node {id}"),
        category: "Land".into(),
        inputs: vec![
            Port::named("Height", "input"),
            Port::named("Height", "mask"),
        ],
        outputs: vec![Port::named("Height", "output")],
        folded: false,
    };
    let graph = signal(Rc::new(
        Graph::new(vec![node(0, 20.), node(1, 300.)], vec![]).unwrap(),
    ));
    let edits = signal(vec![]);
    let view = signal(None);
    let painted = signal(0);
    let editor = GraphEditor::new(
        graph,
        signal(Some(Camera::new(Point::new(300., 150.), 1.))),
        signal(Selection::new()),
        move |_, _, r| {
            assert!((r.width() - r.height()).abs() < 0.01, "a square picture");
            painted.update(|n| *n += 1);
        },
        move |edit| edits.update(|v| v.push(edit)),
    )
    .colors(|name| (name == "Height").then_some(astra_core::Color::WHITE))
    .pinned(signal(Some(1)))
    .view(view);
    let mut u = Ui::with_theme(FontSystem::without_system_fonts(), theme, editor);
    u.set_size(Size::new(600., 300.));
    u.frame(Duration::ZERO);
    assert!(painted.get() >= 2);
    let (rect, camera) = view.get().unwrap();
    assert_eq!(camera.world(rect, Point::new(300., 150.)), camera.center);

    let y = |row: f32| 40. + style.header + rows.first + row * rows.pitch;
    point(&mut u, 20. + size.width, y(2.));
    button(&mut u, PointerButton::Primary, true);
    point(&mut u, 300., y(1.));
    u.frame(Duration::ZERO);
    button(&mut u, PointerButton::Primary, false);
    let expected = Link {
        from: Socket { node: 0, port: 0 },
        to: Socket { node: 1, port: 1 },
    };
    assert_eq!(edits.get(), [Edit::Connect(expected)]);
}

#[test]
fn reserved_sides_stay_clear_when_the_view_fits_the_content() {
    let left = |reserved: f32| {
        let view = signal(None);
        let editor = GraphEditor::new(
            signal(Rc::new(Graph::new(nodes(), vec![]).unwrap())),
            signal(None),
            signal(Selection::new()),
            |_, _, _| {},
            |_| {},
        )
        .view(view)
        .reserve_sides(reserved);
        let mut u = Ui::new(FontSystem::without_system_fonts(), editor);
        u.set_size(Size::new(400., 300.));
        u.frame(Duration::ZERO);
        let (rect, camera): (Rect, Camera) = view.get().unwrap();
        camera.project(rect, nodes()[0].rect.min).x
    };
    assert!(left(100.) >= 100. && left(100.) > left(0.));
}

//! The terrain document owns validation, history and evaluation. The editor only
//! sees the current snapshot and submits requests.
use crate::terrain::Grid;

use super::{
    Document, Element, Flex, Ink, Insets, MARGIN, Point, Rect, SUMMIT, Shape, Signal, memo, signal,
};
use astra::{
    Vec2,
    canvas::{Camera, Selection},
    nodegraph::{Comment, Edit, Graph, GraphEditor, Group, Link, Node, NodeType, Port, Socket},
};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    rc::Rc,
};

const TYPES: [(&str, &str, usize); 5] = [
    ("Sources", "Hills", 0),
    ("Sources", "Ridges", 0),
    ("Mix", "Blend", 2),
    ("Filters", "Roughen", 1),
    ("Outputs", "Contour map", 1),
];
const OUTPUT: usize = 4;

fn node(id: u64, kind: usize, at: Point) -> Node {
    let (category, title, inputs) = TYPES[kind];
    Node {
        id,
        title: title.into(),
        category: category.into(),
        rect: Rect::from_xywh(at.x, at.y, 148., 106.),
        inputs: vec![Port::new("Height"); inputs],
        outputs: vec![Port::new("Height"); usize::from(kind != OUTPUT)],
        folded: false,
    }
}
fn link(from: u64, to: u64, port: usize) -> Link {
    Link {
        from: Socket {
            node: from,
            port: 0,
        },
        to: Socket { node: to, port },
    }
}

#[derive(Clone)]
struct Revision {
    graph: Rc<Graph>,
    selected: Selection,
}
impl Default for Revision {
    fn default() -> Self {
        let nodes = [(0., 0.), (0., 130.), (215., 65.), (430., 65.), (645., 65.)]
            .into_iter()
            .enumerate()
            .map(|(i, (x, y))| node(i as u64, i, Point::new(x, y)))
            .collect();
        let graph = Graph::new(
            nodes,
            vec![link(0, 2, 0), link(1, 2, 1), link(2, 3, 0), link(3, 4, 0)],
        )
        .unwrap();
        Self {
            graph: Rc::new(graph),
            selected: Selection::from([4]),
        }
    }
}
#[derive(Default)]
struct History {
    past: VecDeque<Revision>,
    future: Vec<Revision>,
}
#[derive(Default)]
pub(super) struct Session {
    revision: Revision,
    camera: Option<Camera>,
    history: History,
}
#[derive(Clone, Copy)]
pub(super) struct State {
    graph: Signal<Rc<Graph>>,
    selection: Signal<Selection>,
    camera: Signal<Option<Camera>>,
    history: Signal<History>,
}
impl State {
    pub(super) fn new() -> Self {
        let revision = Revision::default();
        Self {
            graph: signal(revision.graph),
            selection: signal(revision.selected),
            camera: signal(None),
            history: signal(History::default()),
        }
    }
    fn current(self) -> Revision {
        Revision {
            graph: self.graph.get_untracked(),
            selected: self.selection.get_untracked(),
        }
    }
    fn show(self, revision: Revision) {
        self.graph.set(revision.graph);
        self.selection.set_if_changed(revision.selected);
    }
    pub(super) fn switch(self, session: Session) -> Session {
        let mut saved = Session {
            revision: self.current(),
            camera: self.camera.get_untracked(),
            history: session.history,
        };
        self.history
            .update(|h| std::mem::swap(h, &mut saved.history));
        self.camera.set(session.camera);
        self.show(session.revision);
        saved
    }
    // The picker opens at the cursor or view centre. If occupied, use the
    // nearest clear row and fit the updated graph so the new item stays visible.
    fn place(rect: Rect, nodes: &[Node], comments: &[Comment]) -> Rect {
        let mut candidate = rect;
        loop {
            let next = nodes
                .iter()
                .map(|n| n.rect)
                .chain(comments.iter().map(|c| c.rect))
                .filter(|r| r.inflate(12., 12.).overlaps(candidate))
                .map(|r| r.max.y + 20.)
                .max_by(f32::total_cmp);
            let Some(y) = next else { return candidate };
            if y <= candidate.y() {
                return candidate;
            }
            candidate = Rect::from_xywh(rect.x(), y, rect.width(), rect.height());
        }
    }
    fn apply(self, edit: Edit) {
        let current = self.current();
        let connecting = matches!(
            edit,
            Edit::Connect(_) | Edit::AddConnected { .. } | Edit::Paste(..)
        );
        let mut fit = false;
        let mut next = None;
        if matches!(edit, Edit::Undo | Edit::Redo) {
            self.history.update(|history| {
                if edit == Edit::Undo {
                    if let Some(last) = history.past.pop_back() {
                        history.future.push(current);
                        next = Some(last);
                    }
                } else if let Some(future) = history.future.pop() {
                    history.past.push_back(current);
                    next = Some(future);
                }
            });
            if let Some(revision) = next {
                self.show(revision);
            }
            return;
        }
        let mut nodes = current.graph.nodes().to_vec();
        let mut links = current.graph.links().to_vec();
        let mut selection = current.selected.clone();
        let mut comments = current.graph.comments().to_vec();
        let mut groups = current.graph.groups().to_vec();
        let mut routes = current.graph.routes();
        let id = nodes
            .iter()
            .map(|n| n.id)
            .chain(comments.iter().map(|c| c.id))
            .max()
            .unwrap_or(0)
            + 1;
        match edit {
            Edit::Move(ids, delta) => {
                routes = current.graph.routes_moved(&ids, delta);
                for c in comments.iter_mut().filter(|c| ids.contains(&c.id)) {
                    c.rect = c.rect.translate(delta);
                }
                for n in nodes.iter_mut().filter(|n| ids.contains(&n.id)) {
                    n.rect = n.rect.translate(delta);
                }
            }
            Edit::Connect(l) => {
                if !current.graph.compatible(l) || links.contains(&l) {
                    return;
                }
                links.retain(|wire| wire.to != l.to);
                links.push(l);
            }
            Edit::Disconnect(l) => links.retain(|wire| *wire != l),
            Edit::Route(route) => {
                routes.retain(|r| r.link != route.link);
                routes.push(route);
            }
            Edit::Delete(ids) => {
                nodes.retain(|n| !ids.contains(&n.id));
                comments.retain(|c| !ids.contains(&c.id));
                groups.retain_mut(|group| {
                    group.members.retain(|id| !ids.contains(id));
                    group.members.len() >= 2
                });
                links.retain(|l| !ids.contains(&l.from.node) && !ids.contains(&l.to.node));
                selection.retain(|i| !ids.contains(i));
            }
            Edit::Duplicate(_) | Edit::Paste(..) => {
                let (fragment, delta) = match edit {
                    Edit::Duplicate(ids) => (current.graph.fragment(&ids), Vec2::new(24., 24.)),
                    Edit::Paste(mut fragment, at) => {
                        // Only accept node schemas supported by this terrain evaluator.
                        for n in &mut fragment.nodes {
                            let Some(kind) = TYPES.iter().position(|t| t.1 == n.title) else {
                                return;
                            };
                            let canonical = node(n.id, kind, n.rect.min);
                            if n.category != canonical.category
                                || n.inputs != canonical.inputs
                                || n.outputs != canonical.outputs
                            {
                                return;
                            }
                            *n = canonical;
                        }
                        for c in &mut fragment.comments {
                            c.rect = Rect::from_xywh(c.rect.x(), c.rect.y(), 184., 70.);
                        }
                        let Some(bounds) = fragment.bounds() else {
                            return;
                        };
                        let target = bounds.translate(at - bounds.center());
                        let placed = Self::place(target, &nodes, &comments);
                        fit = placed != target;
                        (fragment, placed.min - bounds.min)
                    }
                    _ => unreachable!(),
                };
                let Some(copy) = fragment.placed(id, delta) else {
                    return;
                };
                selection = copy
                    .nodes
                    .iter()
                    .map(|n| n.id)
                    .chain(copy.comments.iter().map(|c| c.id))
                    .collect();
                nodes.extend(copy.nodes);
                comments.extend(copy.comments);
                groups.extend(copy.groups);
                links.extend(copy.links);
                routes.extend(copy.routes);
            }
            Edit::Group(mut members, title) => {
                members.retain(|&id| current.graph.node(id).is_some());
                if members.len() < 2 {
                    return;
                }
                groups.retain(|g| g.members.is_disjoint(&members));
                groups.push(Group { title, members });
                fit = true;
            }
            Edit::Ungroup(ids) => groups.retain(|g| g.members.is_disjoint(&ids)),
            Edit::Comment(at, text) => {
                let rect = Rect::from_xywh(at.x - 92., at.y - 35., 184., 70.);
                let placed = Self::place(rect, &nodes, &comments);
                fit = placed != rect;
                let rect = placed;
                comments.push(Comment { id, text, rect });
                selection = Selection::from([id]);
            }
            Edit::SetComment(id, text) => {
                if let Some(note) = comments.iter_mut().find(|c| c.id == id) {
                    note.text = text;
                }
            }
            Edit::Add(kind, at) | Edit::AddConnected { kind, at, .. } if kind < TYPES.len() => {
                if let Edit::AddConnected {
                    socket,
                    input,
                    port,
                    ..
                } = edit
                {
                    let new = Socket { node: id, port };
                    let (from, to) = if input { (new, socket) } else { (socket, new) };
                    links.retain(|l| l.to != to);
                    links.push(Link { from, to });
                }
                let mut n = node(id, kind, Point::ZERO);
                let rect = n.rect.translate(at - n.rect.center());
                n.rect = Self::place(rect, &nodes, &comments);
                fit = n.rect != rect;
                nodes.push(n);
                selection = Selection::from([id]);
            }
            _ => return,
        }
        if nodes == current.graph.nodes()
            && links == current.graph.links()
            && groups == current.graph.groups()
            && comments == current.graph.comments()
            && routes == current.graph.routes()
        {
            return;
        }
        let Ok(graph) = Graph::annotated(nodes, links, groups, comments) else {
            return;
        };
        let graph = graph.routed(routes);
        if connecting && order(&graph).is_none() {
            return;
        }
        if fit {
            self.camera.set_if_changed(None);
        }
        self.history.update(|history| {
            history.future.clear();
            if history.past.len() >= 100 {
                history.past.pop_front();
            }
            history.past.push_back(current);
        });
        self.show(Revision {
            graph: Rc::new(graph),
            selected: selection,
        });
    }
}

/// Kahn's algorithm also catches cycles involving disconnected components.
fn order(graph: &Graph) -> Option<Vec<u64>> {
    let mut pending: HashMap<u64, usize> = graph.nodes().iter().map(|n| (n.id, 0)).collect();
    let mut adjacent: HashMap<u64, Vec<u64>> = HashMap::new();
    for l in graph.links() {
        *pending.get_mut(&l.to.node)? += 1;
        adjacent.entry(l.from.node).or_default().push(l.to.node);
    }
    let mut ready: Vec<_> = pending
        .iter()
        .filter(|&(_, n)| *n == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut result = Vec::with_capacity(pending.len());
    while let Some(id) = ready.pop() {
        result.push(id);
        if let Some(items) = adjacent.get(&id) {
            for target in items {
                let n = pending.get_mut(target)?;
                *n -= 1;
                if *n == 0 {
                    ready.push(*target);
                }
            }
        }
    }
    (result.len() == pending.len()).then_some(result)
}

/// Evaluate only complete branches. A disconnected input clears its downstream previews.
fn evaluate(graph: &Graph, base: Shape) -> BTreeMap<u64, Shape> {
    let wires: HashMap<_, _> = graph.links().iter().map(|l| (l.to, l.from.node)).collect();
    let mut values = BTreeMap::new();
    for id in order(graph).unwrap_or_default() {
        let input =
            |port| -> Option<Shape> { values.get(wires.get(&Socket { node: id, port })?).copied() };
        let value = match graph.node(id).unwrap().title.as_str() {
            "Hills" => Some(Shape {
                roughness: 0.,
                ridges: 0.,
                ..base
            }),
            "Ridges" => Some(Shape {
                roughness: 0.,
                ridges: 1.,
                ..base
            }),
            "Blend" => input(0).zip(input(1)).map(|(a, b)| {
                let mix = |x: f32, y: f32| x + (y - x) * base.ridges;
                Shape {
                    ridges: mix(a.ridges, b.ridges),
                    roughness: mix(a.roughness, b.roughness),
                    ..base
                }
            }),
            "Roughen" => input(0).map(|s| Shape {
                roughness: base.roughness,
                ..s
            }),
            _ => input(0),
        };
        if let Some(value) = value {
            values.insert(id, value);
        }
    }
    values
}

pub(super) fn output(d: Document) -> Option<Shape> {
    let graph = d.graph.graph.get();
    let sink = graph.nodes().iter().rev().find(|n| n.outputs.is_empty())?;
    evaluate(&graph, d.shape()).get(&sink.id).copied()
}

pub(super) fn editor(d: Document, ink: Ink) -> Element {
    let state = d.graph;
    let previews = memo(move || evaluate(&state.graph.get(), d.shape()));
    // Reproject cached contour segments during pointer motion instead of
    // resampling noise on every frame.
    let mut cache = VecDeque::new();
    let graph = GraphEditor::new(
        state.graph,
        state.camera,
        state.selection,
        move |list, n, r| {
            let Some(shape) = previews.with(|values| values.get(&n.id).copied()) else {
                return;
            };
            let index = cache
                .iter()
                .position(|(key, _)| *key == shape)
                .unwrap_or_else(|| {
                    let mut segments = Vec::new();
                    Grid::sample(&shape, 132., 68., 3.).contours(240., |level, a, b| {
                        let color = ink.elevation((level as f32 * 240. - 600.) / (SUMMIT - 1000.));
                        segments.push((a, b, color));
                    });
                    if cache.len() >= 32 {
                        cache.pop_front();
                    }
                    cache.push_back((shape, segments));
                    cache.len() - 1
                });
            let project = |p: Point| {
                Point::new(
                    r.x() + p.x * r.width() / 132.,
                    r.y() + p.y * r.height() / 68.,
                )
            };
            for &(a, b, color) in &cache[index].1 {
                list.line(project(a), project(b), 1., color);
            }
        },
        move |e| state.apply(e),
    )
    .node_types(
        TYPES
            .iter()
            .enumerate()
            .map(|(kind, &(group, _, _))| {
                let n = node(0, kind, Point::ZERO);
                NodeType {
                    category: if kind == OUTPUT {
                        group.into()
                    } else {
                        format!("Terrain/{group}")
                    },
                    title: n.title,
                    inputs: n.inputs,
                    outputs: n.outputs,
                }
            })
            .collect(),
    )
    .history(
        memo(move || state.history.with(|h| !h.past.is_empty())),
        memo(move || state.history.with(|h| !h.future.is_empty())),
    )
    .with_toolbar();
    Flex::column()
        .padding(Insets {
            top: MARGIN,
            ..Insets::ZERO
        })
        .with([graph])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{LIBRARY, Library};

    #[test]
    fn toolbar_picker_and_history_follow_the_active_document() {
        use astra::{
            Key, NamedKey, PointerButton, Size,
            style::Theme,
            text::FontSystem,
            ui::{InputEvent, Ui},
        };
        use std::time::Duration;
        let d = Document::new(LIBRARY[0]);
        let mut fonts = FontSystem::without_system_fonts();
        fonts.register_font(
            std::fs::read(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/fonts/NotoSans-Regular.ttf"
            ))
            .unwrap(),
        );
        let mut u = Ui::new(fonts, editor(d, Ink::new(&Theme::dark())));
        u.set_size(Size::new(844., 290.));
        u.frame(Duration::ZERO);
        let click = |u: &mut Ui, name: &str| {
            let r = u
                .semantics()
                .into_iter()
                .find(|s| s.label.as_deref() == Some(name))
                .unwrap()
                .rect;
            u.handle_input(InputEvent::PointerMove(r.center()));
            for pressed in [true, false] {
                u.handle_input(InputEvent::PointerButton {
                    button: PointerButton::Primary,
                    pressed,
                });
            }
            u.frame(Duration::ZERO);
        };
        let enter = |u: &mut Ui| {
            u.handle_input(InputEvent::Key {
                key: Key::Named(NamedKey::Enter),
                pressed: true,
                repeat: false,
                text: None,
            });
            u.frame(Duration::ZERO);
        };
        click(&mut u, "Add node");
        enter(&mut u); // Terrain
        enter(&mut u); // Sources
        enter(&mut u);
        assert_eq!(d.graph.graph.get().nodes().len(), 6);
        click(&mut u, "Undo graph edit");
        assert_eq!(d.graph.graph.get().nodes().len(), 5);
        click(&mut u, "Redo graph edit");
        assert_eq!(d.graph.graph.get().nodes().len(), 6);
        d.graph.selection.set(Selection::from([0, 1]));
        u.frame(Duration::ZERO);
        click(&mut u, "Group selected nodes");
        enter(&mut u);
        assert_eq!(d.graph.graph.get().groups().len(), 1);
    }
    #[test]
    fn paste_validates_types_and_cycles_before_recording_one_revision() {
        let state = State::new();
        let original = state.graph.get();
        let fragment = original.fragment(&Selection::from([0, 2, 3]));
        let mut foreign = fragment.clone();
        foreign.nodes[0].title = "Other".into();
        let mut cyclic = fragment.clone();
        cyclic.links[0] = link(3, 2, 0);
        let camera = Some(Camera::new(Point::ZERO, 1.));
        state.camera.set(camera);
        for bad in [cyclic, foreign] {
            state.apply(Edit::Paste(bad, Point::new(250., 50.)));
            assert!(Rc::ptr_eq(&original, &state.graph.get()));
            assert_eq!(state.camera.get(), camera);
            assert!(state.history.with(|h| h.past.is_empty()));
        }
        for start in [5, 8] {
            state.apply(Edit::Paste(fragment.clone(), Point::new(250., 50.)));
            let graph = state.graph.get();
            assert!(graph.links().contains(&link(start, start + 1, 0)));
            assert!(graph.links().contains(&link(start + 1, start + 2, 0)));
            assert_eq!(
                state.selection.get(),
                Selection::from([start, start + 1, start + 2])
            );
            let n = graph.node(start).unwrap();
            assert!(
                graph
                    .nodes()
                    .iter()
                    .filter(|x| x.id < start)
                    .all(|x| !x.rect.overlaps(n.rect))
            );
        }
        state.apply(Edit::Undo);
        assert_eq!(state.graph.get().nodes().len(), 8);
        state.apply(Edit::Undo);
        assert!(Rc::ptr_eq(&original, &state.graph.get()));
    }
    #[test]
    fn connected_creation_replaces_only_after_a_valid_choice() {
        let state = State::new();
        let original = state.graph.get();
        let add = |kind| {
            state.apply(Edit::AddConnected {
                kind,
                at: Point::ZERO,
                socket: Socket { node: 2, port: 0 },
                input: true,
                port: 0,
            })
        };
        add(OUTPUT);
        assert!(Rc::ptr_eq(&original, &state.graph.get()));
        add(1);
        assert!(state.graph.get().links().contains(&link(5, 2, 0)));
        assert!(!state.graph.get().links().contains(&link(0, 2, 0)));
        state.apply(Edit::Undo);
        assert!(Rc::ptr_eq(&original, &state.graph.get()));
        assert!(state.history.with(|h| h.past.is_empty()));
    }
    #[test]
    fn annotations_survive_undo_and_never_change_the_terrain() {
        let d = Document::new(LIBRARY[0]);
        let state = d.graph;
        let members = Selection::from([0, 1]);
        state.apply(Edit::Group(members.clone(), "Terrain".into()));
        state.apply(Edit::Comment(Point::new(75., 50.), "Check scale".into()));
        let graph = state.graph.get();
        let note = &graph.comments()[0];
        assert!(!graph.nodes().iter().any(|n| n.rect.overlaps(note.rect)));
        assert_eq!(output(d), Some(d.shape()));
        state.apply(Edit::SetComment(note.id, "Final".into()));
        assert_eq!(state.graph.get().comments()[0].text, "Final");
        state.apply(Edit::Delete(Selection::from([0, note.id])));
        assert!(state.graph.get().comments().is_empty());
        assert!(state.graph.get().groups().is_empty());
        state.apply(Edit::Undo);
        assert_eq!(state.graph.get().groups()[0].members, members);
        assert_eq!(state.graph.get().comments()[0].text, "Final");
        state.apply(Edit::Ungroup(members));
        assert!(state.graph.get().groups().is_empty());
        assert_eq!(output(d), Some(d.shape()));
    }
    #[test]
    fn rejecting_a_cycle_keeps_the_previous_input_and_history() {
        let d = Document::new(LIBRARY[0]);
        let graph = d.graph;
        assert_eq!(output(d), Some(d.shape()));
        let initial = graph.graph.get();
        graph.apply(Edit::Connect(link(3, 2, 0)));
        assert!(Rc::ptr_eq(&initial, &graph.graph.get()));
        assert!(graph.history.with(|h| h.past.is_empty()));
        graph.apply(Edit::Connect(link(0, 4, 0)));
        assert_eq!(output(d).unwrap().roughness, 0.);
        graph.apply(Edit::Undo);
        assert_eq!(output(d), Some(d.shape()));
        graph.apply(Edit::Redo);
        assert_eq!(output(d).unwrap().ridges, 0.);
        graph.apply(Edit::Disconnect(link(0, 4, 0)));
        assert!(output(d).is_none());
    }
    #[test]
    fn map_switch_preserves_edits_and_history_without_crossing_documents() {
        let d = Document::new(LIBRARY[0]);
        let library = Library::new();
        let graph = d.graph;
        graph.apply(Edit::Duplicate(Selection::from([0, 2])));
        assert_eq!(graph.graph.get().nodes().len(), 7);
        assert_eq!(graph.graph.get().links().len(), 5);
        graph.apply(Edit::Delete(Selection::from([2, 3])));
        assert_eq!(graph.graph.get().links().len(), 1);
        assert!(output(d).is_none());
        library.show(d, 1);
        assert_eq!(graph.graph.get().nodes().len(), 5);
        graph.apply(Edit::Undo);
        assert_eq!(output(d), Some(d.shape()));
        library.show(d, 0);
        assert!(output(d).is_none());
        graph.apply(Edit::Undo);
        assert_eq!(graph.graph.get().nodes().len(), 7);
        assert_eq!(output(d), Some(d.shape()));
        graph.apply(Edit::Add(0, Point::ZERO));
        graph.apply(Edit::Redo);
        assert_eq!(graph.graph.get().nodes().len(), 8);
    }
}

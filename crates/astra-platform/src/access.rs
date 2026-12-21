//! Translates between Astra's [`AccessTree`] and AccessKit, which speaks to VoiceOver,
//! Narrator, Orca and other assistive technology.

use accesskit::{Action, Live, Node, NodeId, Role as R, Toggled, TreeId, TreeInfo, TreeUpdate};
use astra_core::{AccessAction, AccessNode, AccessRequest, AccessTree, Role};

/// The window itself, above everything in the tree.
const WINDOW: NodeId = NodeId(u64::MAX);

/// The tree for a window called `title`, with `scale` physical pixels per logical pixel.
pub(crate) fn update(tree: &AccessTree, title: &str, scale: f32) -> TreeUpdate {
    let mut window = Node::new(R::Window);
    window.set_label(title);
    window.set_children(tree.roots.iter().copied().map(NodeId).collect::<Vec<_>>());
    let mut nodes = Vec::with_capacity(tree.nodes.len() + 1);
    nodes.push((WINDOW, window));
    nodes.extend(tree.nodes.iter().map(|n| (NodeId(n.id), node(n, scale))));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(WINDOW)),
        tree_id: TreeId::ROOT,
        focus: tree.focus.map_or(WINDOW, NodeId),
    }
}

fn node(n: &AccessNode, scale: f32) -> Node {
    let mut out = Node::new(role(n.role));
    let px = |v: f32| f64::from(v * scale);
    out.set_bounds(accesskit::Rect {
        x0: px(n.rect.min.x),
        y0: px(n.rect.min.y),
        x1: px(n.rect.max.x),
        y1: px(n.rect.max.y),
    });
    if n.role == Role::Label || n.role == Role::Status {
        // Text is its own content, not a name for something else.
        if let Some(text) = n.value.as_ref().or(n.label.as_ref()) {
            out.set_value(text.as_str());
        }
    } else {
        if let Some(label) = &n.label {
            out.set_label(label.as_str());
        }
        if let Some(value) = &n.value {
            out.set_value(value.as_str());
        }
    }
    out.set_children(n.children.iter().copied().map(NodeId).collect::<Vec<_>>());
    if let Some(child) = n.active_child {
        out.set_active_descendant(NodeId(child));
    }
    if n.clips {
        out.set_clips_children();
    }
    match n.role {
        Role::Status => out.set_live(Live::Polite),
        Role::Dialog => out.set_modal(),
        _ => {}
    }

    let state = &n.state;
    if state.disabled {
        out.set_disabled();
    }
    if state.busy {
        out.set_busy();
    }
    if let Some(on) = state.toggled {
        out.set_toggled(if on { Toggled::True } else { Toggled::False });
    }
    if let Some(selected) = state.selected {
        out.set_selected(selected);
    }
    if let Some(expanded) = state.expanded {
        out.set_expanded(expanded);
    }
    if let Some(range) = state.range {
        out.set_numeric_value(range.value);
        out.set_min_numeric_value(range.min);
        out.set_max_numeric_value(range.max);
        if range.step > 0.0 {
            out.set_numeric_value_step(range.step);
        }
    }

    if !state.disabled {
        if n.focusable {
            out.add_action(Action::Focus);
        }
        for &action in actions(n.role) {
            out.add_action(action);
        }
        out.add_action(Action::ScrollIntoView);
    }
    out
}

/// What can be asked of a widget besides taking focus.
fn actions(role: Role) -> &'static [Action] {
    match role {
        Role::Button
        | Role::CheckBox
        | Role::Switch
        | Role::RadioButton
        | Role::ComboBox
        | Role::MenuItem
        | Role::Tab
        | Role::ListItem => &[Action::Click],
        Role::Slider | Role::SpinBox => &[Action::Increment, Action::Decrement, Action::SetValue],
        Role::Splitter => &[Action::Increment, Action::Decrement],
        Role::TextInput | Role::TextArea | Role::PasswordInput => &[Action::SetValue],
        _ => &[],
    }
}

fn role(role: Role) -> R {
    match role {
        Role::Group => R::Group,
        Role::Label => R::Label,
        Role::Button => R::Button,
        Role::CheckBox => R::CheckBox,
        Role::Switch => R::Switch,
        Role::RadioButton => R::RadioButton,
        Role::Slider => R::Slider,
        Role::SpinBox => R::SpinButton,
        Role::ComboBox => R::ComboBox,
        Role::TextInput => R::TextInput,
        Role::TextArea => R::MultilineTextInput,
        Role::PasswordInput => R::PasswordInput,
        Role::MenuBar => R::MenuBar,
        Role::Menu => R::Menu,
        Role::MenuItem => R::MenuItem,
        Role::TabList => R::TabList,
        Role::Tab => R::Tab,
        Role::List => R::List,
        Role::ListItem => R::ListItem,
        Role::Image => R::Image,
        Role::Canvas => R::Canvas,
        Role::Splitter => R::Splitter,
        Role::ScrollArea => R::ScrollView,
        Role::ScrollBar => R::ScrollBar,
        Role::Dialog => R::Dialog,
        Role::ToolTip => R::Tooltip,
        Role::ProgressBar => R::ProgressIndicator,
        Role::Status => R::Status,
        // Holds other things and means nothing itself; AccessKit passes over it.
        _ => R::GenericContainer,
    }
}

/// What was asked, or `None` for what Astra does not offer.
pub(crate) fn request(request: &accesskit::ActionRequest) -> Option<AccessRequest> {
    use accesskit::ActionData;
    let action = match (request.action, &request.data) {
        (Action::Click, _) => AccessAction::Press,
        (Action::Focus, _) => AccessAction::Focus,
        (Action::Increment, _) => AccessAction::Increment,
        (Action::Decrement, _) => AccessAction::Decrement,
        (Action::ScrollIntoView, _) => AccessAction::ScrollIntoView,
        (Action::SetValue, Some(ActionData::Value(text))) => {
            AccessAction::SetValue(text.to_string())
        }
        (Action::SetValue, Some(ActionData::NumericValue(v))) => {
            AccessAction::SetValue(v.to_string())
        }
        _ => return None,
    };
    (request.target_node != WINDOW).then_some(AccessRequest {
        target: request.target_node.0,
        action,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_core::{AccessRange, AccessState, Rect};

    fn slider() -> AccessNode {
        AccessNode {
            id: 7,
            role: Role::Slider,
            label: Some("Relief".into()),
            value: Some("0.86".into()),
            state: AccessState {
                range: Some(AccessRange {
                    value: 0.86,
                    min: 0.0,
                    max: 1.0,
                    step: 0.0,
                }),
                ..AccessState::default()
            },
            rect: Rect::new(10.0, 20.0, 110.0, 52.0),
            focusable: true,
            ..AccessNode::default()
        }
    }

    #[test]
    fn the_window_holds_the_tree_and_bounds_are_physical() {
        let tree = AccessTree {
            nodes: vec![slider()],
            roots: vec![7],
            focus: Some(7),
        };
        let update = update(&tree, "Studio", 2.0);
        assert_eq!(update.focus, NodeId(7));
        assert_eq!(update.tree.as_ref().map(|t| t.root), Some(WINDOW));
        let (_, window) = &update.nodes[0];
        assert_eq!(window.label(), Some("Studio"));
        assert_eq!(window.children(), [NodeId(7)]);
        let (_, node) = &update.nodes[1];
        assert_eq!(node.bounds().map(|b| (b.x0, b.y1)), Some((20.0, 104.0)));
        assert_eq!(node.numeric_value(), Some(0.86));
        assert!(node.supports_action(Action::Increment));
    }

    #[test]
    fn a_disabled_widget_offers_nothing() {
        let mut n = slider();
        n.state.disabled = true;
        let node = node(&n, 1.0);
        assert!(node.is_disabled());
        assert!(!node.supports_action(Action::Increment));
        assert!(!node.supports_action(Action::Focus));
    }

    #[test]
    fn without_focus_the_window_has_it() {
        let update = update(&AccessTree::default(), "Empty", 1.0);
        assert_eq!(update.focus, WINDOW);
    }
}

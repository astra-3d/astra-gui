//! The widget tree as assistive technology sees it, and what it asks of widgets.

use astra_core::{
    AccessAction, AccessNode, AccessRequest, AccessTree, Key, Modifiers, NamedKey, Point,
    PointerButton, Role,
};

use crate::event::{Event, KeyEvent};
use crate::ui::{Ui, WidgetId};

// An entry's number holds the widget's slot, how often the slot was reused, and which of
// the widget's own items it is: 0 is the widget, items count from 1.
const ITEM_BITS: u32 = 20;
const SLOT_BITS: u32 = 22;

const fn mask(bits: u32) -> u64 {
    (1 << bits) - 1
}

fn entry(id: WidgetId, item: usize) -> u64 {
    ((u64::from(id.generation) & mask(64 - ITEM_BITS - SLOT_BITS)) << (ITEM_BITS + SLOT_BITS))
        | ((u64::from(id.index) & mask(SLOT_BITS)) << ITEM_BITS)
        | item as u64
}

/// Whether the state says all there is to say, so that repeating it as text would make a
/// screen reader say it twice.
fn state_tells_value(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::Switch
            | Role::RadioButton
            | Role::Tab
            | Role::ListItem
            | Role::MenuItem
    )
}

impl Ui {
    /// The interface as assistive technology sees it: what is on screen, in tree order.
    /// Widgets with no area, such as the pages behind the open tab, are left out.
    #[must_use]
    pub fn access_tree(&self) -> AccessTree {
        let mut tree = AccessTree {
            focus: self.focus().map(|id| entry(id, 0)),
            ..AccessTree::default()
        };
        for top in self.tops() {
            if self.access_walk(top, &mut tree.nodes) {
                tree.roots.push(entry(top, 0));
            }
        }
        // Focus must name an entry of the tree.
        if !tree.nodes.iter().any(|n| Some(n.id) == tree.focus) {
            tree.focus = None;
        }
        tree
    }

    /// Adds `id` and what is under it; returns whether it was added.
    fn access_walk(&self, id: WidgetId, out: &mut Vec<AccessNode>) -> bool {
        let Some(node) = self.node(id) else {
            return false;
        };
        let Some(widget) = node.widget.as_ref().filter(|_| !node.rect.is_empty()) else {
            return false;
        };
        let role = widget.role();
        let at = out.len();
        out.push(AccessNode {
            id: entry(id, 0),
            role,
            label: node.label().filter(|l| !l.is_empty()),
            value: widget.value().filter(|_| !state_tells_value(role)),
            state: widget.access_state(),
            rect: node.rect,
            clips: node.clip,
            focusable: widget.accepts_focus(),
            active_child: None,
            children: Vec::new(),
        });
        let mut children = Vec::new();
        let items = widget.access_items(node.rect, &self.styles());
        for (i, item) in items.into_iter().enumerate().take(mask(ITEM_BITS) as usize) {
            let id = entry(id, i + 1);
            if item.active {
                out[at].active_child = Some(id);
            }
            children.push(id);
            out.push(AccessNode {
                id,
                role: item.role,
                label: Some(item.label).filter(|l| !l.is_empty()),
                value: item.value,
                state: item.state,
                rect: item.rect,
                ..AccessNode::default()
            });
        }
        for &child in &node.children {
            if self.access_walk(child, out) {
                children.push(entry(child, 0));
            }
        }
        out[at].children = children;
        true
    }

    /// Does what assistive technology asked. Like the pointer, it cannot reach below an
    /// open dialog or menu. Returns whether the entry exists and can be reached; a
    /// disabled widget still does nothing. Call [`Ui::needs_frame`] afterwards.
    pub fn access(&mut self, request: AccessRequest) -> bool {
        let Some((id, point)) = self.access_target(request.target) else {
            return false;
        };
        if self.layer_of(id).unwrap_or(self.root) != self.active_top() {
            return false;
        }
        let accepts_focus = self
            .node(id)
            .and_then(|n| n.widget.as_ref())
            .is_some_and(|w| w.accepts_focus());
        match request.action {
            AccessAction::Press => {
                if accepts_focus {
                    self.pending_focus = Some(Some(id));
                }
                self.press_at(id, point);
            }
            AccessAction::Focus => {
                if accepts_focus {
                    self.pending_focus = Some(Some(id));
                    // Whoever moves focus this way needs to see where it went.
                    self.keyboard_led = true;
                }
            }
            AccessAction::Increment => self.key_to(id, NamedKey::ArrowUp),
            AccessAction::Decrement => self.key_to(id, NamedKey::ArrowDown),
            AccessAction::SetValue(value) => {
                self.dispatch_to(id, &Event::SetValue(value));
            }
            AccessAction::ScrollIntoView => self.scroll_into_view(id),
        }
        self.settle();
        true
    }

    /// The widget an entry stands for or belongs to, and where to press it.
    fn access_target(&self, target: u64) -> Option<(WidgetId, Point)> {
        let slot = ((target >> ITEM_BITS) & mask(SLOT_BITS)) as usize;
        let id = self.id_in_slot(slot)?;
        let item = (target & mask(ITEM_BITS)) as usize;
        if entry(id, item) != target {
            return None;
        }
        let node = self.node(id)?;
        let widget = node.widget.as_ref()?;
        let point = match item.checked_sub(1) {
            None => widget.press_point(node.rect),
            Some(i) => {
                let items = widget.access_items(node.rect, &self.styles());
                items.get(i)?.rect.center()
            }
        };
        Some((id, point))
    }

    /// A click delivered to `id`, whatever lies above it.
    fn press_at(&mut self, id: WidgetId, position: Point) {
        let button = PointerButton::Primary;
        self.dispatch_to(id, &Event::PointerMove { position });
        let down = Event::PointerDown {
            position,
            button,
            clicks: 1,
        };
        let held = self.capture;
        if let Some(handler) = self.bubble(id, &down) {
            self.capture = Some(handler);
            self.dispatch_to(handler, &Event::PointerUp { position, button });
            self.mark_paint(handler);
        }
        self.capture = held;
    }

    fn key_to(&mut self, id: WidgetId, key: NamedKey) {
        for pressed in [true, false] {
            self.dispatch_to(
                id,
                &Event::Key(KeyEvent {
                    key: Key::Named(key),
                    pressed,
                    repeat: false,
                    text: None,
                    modifiers: Modifiers::NONE,
                }),
            );
        }
    }
}

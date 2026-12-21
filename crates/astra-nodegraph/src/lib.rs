//! A node graph editor built on `astra-canvas`.
//!
//! # Owns
//!
//! - Nodes, ports, links, groups and comments and their interaction.
//! - Link routing and drawing, typed and colour-coded ports, connection dragging.
//! - Searchable node creation, a floating toolbar and custom preview drawing.
//!
//! # Does not own
//!
//! The graph model. The application owns its graph; this crate shows it and turns gestures
//! into edit requests (connect, disconnect, delete, move, duplicate) that the application
//! accepts or rejects. That keeps undo, validation and persistence in the application.

mod clipboard;
mod editor;
pub use clipboard::Fragment;
pub use editor::GraphEditor;

use astra_canvas::{Scene, Selection, SpatialIndex};
use astra_core::{Point, Rect, Vec2};
use std::collections::{HashMap, HashSet};

/// A socket's payload type. Ports with equal kinds can connect.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Port {
    /// Application-defined type name, also used to derive a stable colour.
    pub kind: String,
    /// Name shown beside the port by cards that list their ports.
    #[serde(default)]
    pub label: String,
}
impl Port {
    /// A socket carrying the given type.
    pub fn new(kind: impl Into<String>) -> Self {
        Self::named(kind, "")
    }
    /// A named socket.
    pub fn named(kind: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            label: label.into(),
        }
    }
}

/// Picker metadata for adding nodes from an empty canvas or a dangling link.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeType {
    /// Slash-separated category path.
    pub category: String,
    /// Display name.
    pub title: String,
    /// Input sockets in application order.
    pub inputs: Vec<Port>,
    /// Output sockets in application order.
    pub outputs: Vec<Port>,
}

/// One visual node in application paint order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    /// Stable identity across edits.
    pub id: u64,
    /// Scene rectangle, in logical pixels at 100%.
    #[serde(with = "clipboard::rect")]
    pub rect: Rect,
    /// Header text.
    pub title: String,
    /// Category used to derive the header dot colour.
    pub category: String,
    /// Left sockets from top to bottom.
    pub inputs: Vec<Port>,
    /// Right sockets from top to bottom.
    pub outputs: Vec<Port>,
}

/// A socket address. Direction follows from the side of a [Link].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Socket {
    /// Stable node ID.
    pub node: u64,
    /// Zero-based index in the corresponding list of ports.
    pub port: usize,
}

/// An output-to-input connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Link {
    /// Output socket.
    pub from: Socket,
    /// Input socket. A single source may feed each input.
    pub to: Socket,
}

/// A named, non-overlapping set of node IDs. Its frame follows the members.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Group {
    /// Visible caption.
    pub title: String,
    /// Member nodes. A node belongs to at most one group.
    pub members: Selection,
}

/// A selectable, independent note sharing the node ID namespace.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Comment {
    /// Stable identity.
    pub id: u64,
    /// Contents edited with a double click.
    pub text: String,
    /// Position and size in scene units.
    #[serde(with = "clipboard::rect")]
    pub rect: Rect,
}

/// Invalid graph description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// Duplicate node ID or unusable geometry.
    InvalidNode,
    /// Missing, repeated or empty group membership.
    InvalidGroup,
    /// Missing socket, self-link or incompatible port type.
    InvalidLink,
    /// Two links target the same input.
    Occupied,
}

/// Immutable, spatially indexed application snapshot. Replace the signal on an
/// accepted edit. The application decides policies such as whether cycles are legal.
#[derive(Debug)]
pub struct Graph {
    nodes: Vec<Node>,
    links: Vec<Link>,
    groups: Vec<Group>,
    comments: Vec<Comment>,
    bounds: Rect,
    ids: HashMap<u64, usize>,
    index: SpatialIndex,
    wires: SpatialIndex,
    incident: HashMap<u64, Vec<usize>>,
}
impl Scene for Graph {
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn index(&self) -> &SpatialIndex {
        &self.index
    }
}
impl Graph {
    /// Validate and index a new snapshot.
    pub fn new(nodes: Vec<Node>, links: Vec<Link>) -> Result<Self, GraphError> {
        Self::annotated(nodes, links, vec![], vec![])
    }
    /// Build a graph with group frames and movable notes.
    pub fn annotated(
        nodes: Vec<Node>,
        links: Vec<Link>,
        groups: Vec<Group>,
        comments: Vec<Comment>,
    ) -> Result<Self, GraphError> {
        let mut ids = HashMap::with_capacity(nodes.len());
        for (i, node) in nodes.iter().enumerate() {
            let r = node.rect;
            if r.is_empty()
                || ![r.x(), r.y(), r.max.x, r.max.y]
                    .iter()
                    .all(|v| v.is_finite())
                || ids.insert(node.id, i).is_some()
            {
                return Err(GraphError::InvalidNode);
            }
        }
        let mut seen = HashSet::new();
        for c in &comments {
            let r = c.rect;
            if r.is_empty()
                || ![r.x(), r.y(), r.max.x, r.max.y]
                    .iter()
                    .all(|v| v.is_finite())
                || ids.contains_key(&c.id)
                || !seen.insert(c.id)
            {
                return Err(GraphError::InvalidNode);
            }
        }
        let index = SpatialIndex::new(
            nodes
                .iter()
                .map(|n| (n.id, n.rect))
                .chain(comments.iter().map(|c| (c.id, c.rect))),
        );
        let mut bounds = index.bounds();
        for group in &groups {
            let mut rect = Rect::ZERO;
            for id in &group.members {
                let i = *ids.get(id).ok_or(GraphError::InvalidGroup)?;
                if !seen.insert(*id) {
                    return Err(GraphError::InvalidGroup);
                }
                rect = rect.union(nodes[i].rect);
            }
            if rect.is_empty() {
                return Err(GraphError::InvalidGroup);
            }
            bounds = bounds.union(astra_style::GraphStyle::group_frame(rect));
        }
        let mut graph = Self {
            nodes,
            links,
            groups,
            comments,
            bounds,
            ids,
            index,
            wires: SpatialIndex::default(),
            incident: HashMap::new(),
        };
        let mut occupied = HashSet::new();
        let mut boxes = Vec::with_capacity(graph.links.len());
        for (i, &link) in graph.links.iter().enumerate() {
            if !graph.compatible(link) {
                return Err(GraphError::InvalidLink);
            }
            if !occupied.insert(link.to) {
                return Err(GraphError::Occupied);
            }
            let a = graph.node(link.from.node).unwrap().rect;
            let b = graph.node(link.to.node).unwrap().rect;
            // Control points can extend in the opposite direction for a return wire.
            let reach = (a.max.x - b.x()).max(0.) * 0.5;
            boxes.push((i as u64, a.union(b).inflate(reach, 0.)));
            for id in [link.from.node, link.to.node] {
                graph.incident.entry(id).or_default().push(i);
            }
        }
        graph.wires = SpatialIndex::new(boxes);
        Ok(graph)
    }
    /// Nodes in stable paint order.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    /// Group frames behind the wires.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }
    /// Notes above the nodes.
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }
    /// Wires in paint order.
    pub fn links(&self) -> &[Link] {
        &self.links
    }
    /// Find a node by application ID.
    pub fn node(&self, id: u64) -> Option<&Node> {
        self.ids.get(&id).map(|&i| &self.nodes[i])
    }
    /// Check socket types and identities before asking for a connection.
    pub fn compatible(&self, link: Link) -> bool {
        let from = self
            .node(link.from.node)
            .and_then(|n| n.outputs.get(link.from.port));
        let to = self
            .node(link.to.node)
            .and_then(|n| n.inputs.get(link.to.port));
        link.from.node != link.to.node
            && from.zip(to).is_some_and(|(from, to)| from.kind == to.kind)
    }
}

/// One request per completed command. Ignoring it leaves the snapshot unchanged.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Move the selection by a displacement in world coordinates.
    Move(Selection, Vec2),
    /// Add a connection, replacing any previous connection to that input atomically.
    Connect(Link),
    /// Remove this wire.
    Disconnect(Link),
    /// Remove nodes and incident links as one edit.
    Delete(Selection),
    /// Duplicate a subgraph, including its internal wires.
    Duplicate(Selection),
    /// Paste a validated graph fragment centred at this scene point.
    Paste(Fragment, Point),
    /// Create a node and attach it in a single transaction.
    AddConnected {
        /// Original picker index.
        kind: usize,
        /// Desired centre.
        at: Point,
        /// Existing socket.
        socket: Socket,
        /// Whether the existing socket is an input.
        input: bool,
        /// Compatible socket on the opposite side of the new node.
        port: usize,
    },
    /// Add a node by picker index, centred at this scene point.
    Add(usize, Point),
    /// Group selected nodes under a caption.
    Group(Selection, String),
    /// Remove frames containing any of these nodes.
    Ungroup(Selection),
    /// Add a note centred at a scene point.
    Comment(Point, String),
    /// Replace the text of an existing note.
    SetComment(u64, String),
    /// Undo one edit in the current document.
    Undo,
    /// Redo one edit in the current document.
    Redo,
}

#[cfg(test)]
mod tests;

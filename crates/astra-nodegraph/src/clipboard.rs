use super::{Comment, Graph, Group, HashMap, Link, Node, Point, Rect, Route, Selection, Vec2};
use serde::{Deserialize, Serialize};

const PREFIX: &str = "astra-nodegraph/1\n";
const MAX_BYTES: usize = 4 * 1024 * 1024;

pub(super) mod rect {
    use super::*;
    pub fn serialize<S: serde::Serializer>(r: &Rect, s: S) -> Result<S::Ok, S::Error> {
        [r.x(), r.y(), r.max.x, r.max.y].serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Rect, D::Error> {
        let [x, y, right, bottom] = <[f32; 4]>::deserialize(d)?;
        if [x, y, right, bottom]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 10_000_000.)
        {
            return Err(serde::de::Error::custom("invalid graph coordinates"));
        }
        Ok(Rect::new(x, y, right, bottom))
    }
}

pub(super) mod points {
    use super::*;
    pub fn serialize<S: serde::Serializer>(points: &[Point], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(points.iter().map(|p| [p.x, p.y]))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Point>, D::Error> {
        let points = Vec::<[f32; 2]>::deserialize(d)?;
        Ok(points.into_iter().map(|[x, y]| Point::new(x, y)).collect())
    }
}

/// A self-contained selection. IDs belong to the source graph until remapped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fragment {
    /// Nodes in paint order.
    pub nodes: Vec<Node>,
    /// Only links whose endpoints were both selected.
    pub links: Vec<Link>,
    /// Only fully selected groups.
    pub groups: Vec<Group>,
    /// Selected notes.
    pub comments: Vec<Comment>,
    /// Points on the way of the links.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
}

impl Graph {
    /// Extract a selection for copy or duplication.
    pub fn fragment(&self, ids: &Selection) -> Fragment {
        Fragment {
            nodes: self
                .nodes
                .iter()
                .filter(|n| ids.contains(&n.id))
                .cloned()
                .collect(),
            links: self
                .links
                .iter()
                .filter(|l| ids.contains(&l.from.node) && ids.contains(&l.to.node))
                .copied()
                .collect(),
            groups: self
                .groups
                .iter()
                .filter(|g| g.members.is_subset(ids))
                .cloned()
                .collect(),
            comments: self
                .comments
                .iter()
                .filter(|c| ids.contains(&c.id))
                .cloned()
                .collect(),
            routes: {
                let mut routes = self.routes();
                routes.retain(|r| ids.contains(&r.link.from.node) && ids.contains(&r.link.to.node));
                routes
            },
        }
    }
}
impl Fragment {
    /// Bounding box of the copied cards.
    pub fn bounds(&self) -> Option<Rect> {
        self.nodes
            .iter()
            .map(|n| n.rect)
            .chain(self.comments.iter().map(|c| c.rect))
            .reduce(Rect::union)
    }
    /// Versioned text for the system clipboard. Leave the clipboard alone on empty selections.
    pub fn clipboard_text(&self) -> Option<String> {
        self.bounds()?;
        let data = serde_json::to_string(self).ok()?;
        (data.len() <= MAX_BYTES).then(|| format!("{PREFIX}{data}"))
    }
    /// Reject foreign text, broken references and oversized clipboard payloads.
    /// The host still decides which node types and cycles to accept.
    pub fn from_clipboard(text: &str) -> Option<Self> {
        let data = text.strip_prefix(PREFIX)?;
        if data.len() > MAX_BYTES {
            return None;
        }
        let Self {
            nodes,
            links,
            groups,
            comments,
            routes,
        } = serde_json::from_str(data).ok()?;
        if nodes.is_empty() && comments.is_empty() {
            return None;
        }
        let g = Graph::annotated(nodes, links, groups, comments)
            .ok()?
            .routed(routes);
        Some(Self {
            routes: g.routes(),
            nodes: g.nodes,
            links: g.links,
            groups: g.groups,
            comments: g.comments,
        })
    }
    /// Allocate consecutive IDs, preserving relative layout.
    pub fn placed(mut self, first: u64, delta: Vec2) -> Option<Self> {
        let mut remap = HashMap::with_capacity(self.nodes.len());
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let id = first.checked_add(i as u64)?;
            remap.insert(n.id, id);
            n.id = id;
            n.rect = n.rect.translate(delta);
        }
        for (i, c) in self.comments.iter_mut().enumerate() {
            c.id = first.checked_add((self.nodes.len() + i) as u64)?;
            c.rect = c.rect.translate(delta);
        }
        for l in &mut self.links {
            l.from.node = *remap.get(&l.from.node)?;
            l.to.node = *remap.get(&l.to.node)?;
        }
        for route in &mut self.routes {
            route.link.from.node = *remap.get(&route.link.from.node)?;
            route.link.to.node = *remap.get(&route.link.to.node)?;
            for p in &mut route.points {
                *p = *p + delta;
            }
        }
        for group in &mut self.groups {
            group.members = group
                .members
                .iter()
                .map(|id| remap.get(id).copied())
                .collect::<Option<_>>()?;
        }
        Some(self)
    }
}

use crate::core::mesh::{stroke_hit, width_at};
use emath::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub type ItemId = u64;
pub const CANVAS_VERSION: u32 = 1;
/// The least a card can be: enough for one line of text.
pub const MIN_CARD: Vec2 = vec2(120.0, 48.0);
/// The least the longer side of a picture can be pulled to.
pub const MIN_PICTURE: f32 = 64.0;

/// The size a picture card of `size` has at this width, in the same shape. `None` if no file could
/// hold the result.
pub fn scaled(size: Vec2, width: f32) -> Option<Vec2> {
    if !width.is_finite() {
        return None;
    }
    let width = width.max(MIN_PICTURE * size.x / size.max_elem());
    let new = vec2(width, width * size.y / size.x);
    (new.is_finite() && new.min_elem() > 0.0).then_some(new)
}

/// Pen ink color stored by name in `.board` files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    #[default]
    White,
    Red,
    Yellow,
    Green,
    Blue,
}

/// Content payload of a canvas card node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum NodeContent {
    Text { text: String },
    File { file: String },
}

/// A card placed on a canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: ItemId,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(flatten)]
    pub content: NodeContent,
}

impl Node {
    /// Returns the card bounding rectangle in canvas coordinates.
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), vec2(self.width, self.height))
    }
}

/// Directed arrow connecting two cards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: ItemId,
    pub from: ItemId,
    pub to: ItemId,
}

/// Freehand stroke whose `[x, y, pressure]` points are shared across history snapshots via `Arc`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub id: ItemId,
    pub ink: Ink,
    pub width: f32,
    pub points: Vec<[f32; 3]>,
}

/// Both arrow ends: where the line between card centers crosses the card edges.
pub fn arrow_ends(from: Rect, to: Rect) -> Option<[Pos2; 2]> {
    if from.intersects(to) {
        return None;
    }
    let edge = |r: Rect, toward: Pos2| {
        let d = toward - r.center();
        let tx = if d.x == 0.0 { f32::INFINITY } else { r.width() / 2.0 / d.x.abs() };
        let ty = if d.y == 0.0 { f32::INFINITY } else { r.height() / 2.0 / d.y.abs() };
        r.center() + d * tx.min(ty)
    };
    Some([edge(from, to.center()), edge(to, from.center())])
}

/// Error returned when parsing a `.board` JSON file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanvasError {
    Broken(String),
    NewerVersion(u32),
}

/// Serialized and in-memory representation of a `.board` canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Canvas {
    pub version: u32,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub strokes: Vec<Arc<Stroke>>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self { version: CANVAS_VERSION, nodes: Vec::new(), edges: Vec::new(), strokes: Vec::new() }
    }
}

#[derive(Deserialize)]
struct VersionHeader {
    version: u32,
}

impl Canvas {
    /// Parses a `.board` JSON string, rejecting broken files and versions newer than `CANVAS_VERSION`.
    pub fn parse(json: &str) -> Result<Self, CanvasError> {
        if json.trim().is_empty() {
            return Ok(Self::default());
        }
        // Check only the version first so unknown fields from newer versions report NewerVersion.
        let header: VersionHeader =
            serde_json::from_str(json).map_err(|e| CanvasError::Broken(e.to_string()))?;
        if header.version > CANVAS_VERSION {
            return Err(CanvasError::NewerVersion(header.version));
        }
        if header.version == 0 {
            return Err(CanvasError::Broken("unsupported canvas version 0".into()));
        }
        serde_json::from_str(json).map_err(|e| CanvasError::Broken(e.to_string()))
    }

    /// Serializes the canvas into compact JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("serializing Canvas to JSON cannot fail")
    }

    /// Returns the next unique item id across nodes, edges, and strokes.
    pub fn next_id(&self) -> ItemId {
        let max_node = self.nodes.iter().map(|n| n.id).max().unwrap_or(0);
        let max_edge = self.edges.iter().map(|e| e.id).max().unwrap_or(0);
        let max_stroke = self.strokes.iter().map(|s| s.id).max().unwrap_or(0);
        max_node.max(max_edge).max(max_stroke) + 1
    }

    /// Appends a stroke and returns its new id.
    pub fn add_stroke(&mut self, ink: Ink, width: f32, points: Vec<[f32; 3]>) -> ItemId {
        let id = self.next_id();
        self.strokes.push(Arc::new(Stroke { id, ink, width, points }));
        id
    }

    /// Appends a card node and returns its new id.
    pub fn add_node(&mut self, pos: Pos2, size: Vec2, content: NodeContent) -> ItemId {
        let id = self.next_id();
        self.nodes.push(Node { id, x: pos.x, y: pos.y, width: size.x, height: size.y, content });
        id
    }

    /// Where a new card of `size` goes: around `center`, or below the cards that are already
    /// there. Returns its top left corner.
    pub fn free_spot(&self, center: Pos2, size: Vec2) -> Pos2 {
        let mut pos = center - size * 0.5;
        // Every step goes further down, so no card is in the way twice.
        for _ in 0..self.nodes.len() {
            let wanted = Rect::from_min_size(pos, size).expand(12.0);
            let Some(hit) = self.nodes.iter().find(|n| wanted.intersects(n.rect())) else { break };
            pos.y = hit.rect().bottom() + 24.0;
        }
        pos
    }

    /// Finds a node by id.
    pub fn node(&self, id: ItemId) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Finds a mutable node by id.
    pub fn node_mut(&mut self, id: ItemId) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    /// Resizes a card around its upper left corner, never below `MIN_CARD`.
    pub fn resize(&mut self, id: ItemId, size: Vec2) {
        if let Some(node) = self.node_mut(id) {
            // `max` also turns a NaN, which no file could hold, into the least size.
            let size = size.max(MIN_CARD);
            (node.width, node.height) = (size.x, size.y);
        }
    }

    /// Brings a card to this width and keeps its shape, as a picture needs it.
    pub fn scale(&mut self, id: ItemId, width: f32) {
        if let Some(node) = self.node_mut(id)
            && let Some(size) = scaled(vec2(node.width, node.height), width)
        {
            (node.width, node.height) = (size.x, size.y);
        }
    }

    /// Connects two distinct existing nodes if that directed edge does not already exist.
    pub fn connect(&mut self, from: ItemId, to: ItemId) -> Option<ItemId> {
        if from == to || self.node(from).is_none() || self.node(to).is_none() {
            return None;
        }
        if self.edges.iter().any(|e| e.from == from && e.to == to) {
            return None;
        }
        let id = self.next_id();
        self.edges.push(Edge { id, from, to });
        Some(id)
    }

    /// Returns the ids of the strokes within `radius` of `pos`, in drawing order.
    pub fn strokes_at(&self, pos: Pos2, radius: f32) -> Vec<ItemId> {
        self.strokes
            .iter()
            .filter(|s| stroke_hit(&s.points, s.width, pos, radius))
            .map(|s| s.id)
            .collect()
    }

    /// Returns the topmost card at `pos`. Strokes do not count: arrows only join cards.
    pub fn node_at(&self, pos: Pos2) -> Option<ItemId> {
        self.nodes.iter().rev().find(|n| n.rect().contains(pos)).map(|n| n.id)
    }

    /// Returns the topmost item at `pos`: cards cover strokes, later items cover earlier ones.
    pub fn item_at(&self, pos: Pos2, radius: f32) -> Option<ItemId> {
        self.node_at(pos).or_else(|| {
            let mut strokes = self.strokes.iter().rev();
            strokes.find(|s| stroke_hit(&s.points, s.width, pos, radius)).map(|s| s.id)
        })
    }

    /// Returns the cards and strokes lying entirely inside `rect`, pen width included.
    pub fn items_in(&self, rect: Rect) -> HashSet<ItemId> {
        let nodes = self.nodes.iter().filter(|n| rect.contains_rect(n.rect())).map(|n| n.id);
        let strokes = self.strokes.iter().filter(|s| {
            // `all` is true for no points at all: a stroke nobody sees must not be selected.
            !s.points.is_empty()
                && s.points.iter().all(|&[x, y, pressure]| {
                    rect.shrink(width_at(s.width, pressure) / 2.0).contains(pos2(x, y))
                })
        });
        nodes.chain(strokes.map(|s| s.id)).collect()
    }

    /// Returns every arrow that has a visible line, with its two ends.
    pub fn arrows(&self) -> Vec<(ItemId, [Pos2; 2])> {
        if self.edges.is_empty() {
            return Vec::new();
        }
        // Built once: looking up both cards of every arrow in the list would be quadratic.
        let rects: HashMap<ItemId, Rect> = self.nodes.iter().map(|n| (n.id, n.rect())).collect();
        self.edges
            .iter()
            .filter_map(|e| Some((e.id, arrow_ends(*rects.get(&e.from)?, *rects.get(&e.to)?)?)))
            .collect()
    }

    /// Removes the given items, along with any edges attached to removed cards.
    pub fn remove(&mut self, ids: &HashSet<ItemId>) {
        if ids.is_empty() {
            return;
        }
        self.nodes.retain(|n| !ids.contains(&n.id));
        self.edges
            .retain(|e| !ids.contains(&e.id) && !ids.contains(&e.from) && !ids.contains(&e.to));
        self.strokes.retain(|s| !ids.contains(&s.id));
    }

    /// Translates the selected nodes and strokes by `delta`, cloning shared stroke data on demand.
    pub fn translate(&mut self, ids: &HashSet<ItemId>, delta: Vec2) {
        if ids.is_empty() || delta == Vec2::ZERO {
            return;
        }
        for node in &mut self.nodes {
            if ids.contains(&node.id) {
                node.x += delta.x;
                node.y += delta.y;
            }
        }
        for stroke in &mut self.strokes {
            if ids.contains(&stroke.id) {
                let s = Arc::make_mut(stroke);
                for point in &mut s.points {
                    point[0] += delta.x;
                    point[1] += delta.y;
                }
            }
        }
    }

    /// Updates file-card references from `old_rel` to `new_rel`, returning whether any changed.
    pub fn rename_file(&mut self, old_rel: &str, new_rel: &str) -> bool {
        let mut changed = false;
        for node in &mut self.nodes {
            if let NodeContent::File { file } = &mut node.content
                && file == old_rel
            {
                *file = new_rel.to_owned();
                changed = true;
            }
        }
        changed
    }

    /// Concatenates the contents of all text cards, each terminated with `'\n'`.
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for node in &self.nodes {
            if let NodeContent::Text { text } = &node.content {
                out.push_str(text);
                out.push('\n');
            }
        }
        out
    }
}

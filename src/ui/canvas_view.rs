use crate::core::camera::{Camera, MAX_ZOOM, MIN_ZOOM};
use crate::core::canvas::{
    Canvas, CanvasError, Ink, ItemId, MIN_CARD, Node, NodeContent, Stroke, arrow_ends, scaled,
};
use crate::core::doc::{AutoSave, SyncOutcome, TextDoc};
use crate::core::history::History;
use crate::core::index::Index;
use crate::core::lang::t;
use crate::core::mesh::{StrokeMesh, stroke_hit, stroke_mesh};
use crate::core::pen::{PenPhase, StrokeBuilder};
use crate::core::picture::is_picture;
use crate::core::vault::Vault;
use crate::ui::app::Action;
use crate::ui::cards::{self, FONT, HANDLE, HANDLE_REACH, PAD, TEXT_CARD_HEIGHT, font_size};
use crate::ui::note_view::forget_undo;
use crate::ui::pen_events::{Contact, pen_inputs};
use crate::ui::pictures::Pictures;
use crate::ui::theme;
use eframe::egui::{
    self, Event, FontId, Id, Key, KeyboardShortcut, Mesh, Modifiers, PointerButton, Pos2, Rect,
    Stroke as EgStroke, StrokeKind, UiBuilder, Vec2, vec2,
};
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::Arc;

/// Active tool on the canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Pen,
    Eraser,
    Text,
    Select,
    Arrow,
}

#[derive(Default)]
enum Gesture {
    #[default]
    None,
    Pan,
    /// `recorded`: this gesture already has its undo step. `last`: screen position so far.
    Erase {
        recorded: bool,
        last: Pos2,
    },
    /// An arrow being dragged from this card.
    Connect(ItemId),
    /// `recorded`: history. `last`: canvas position so far.
    Move {
        recorded: bool,
        last: Pos2,
    },
    /// A card being pulled by its handle. `recorded`: history. `grab`: from the pressed point to
    /// the corner, in canvas coordinates, so the corner does not jump to the pointer.
    Resize {
        id: ItemId,
        recorded: bool,
        grab: Vec2,
    },
    /// Selection rectangle being dragged from this canvas point.
    Marquee(Pos2),
    /// The text tool came down at this canvas point.
    Write(Pos2),
}

struct CachedMesh {
    stroke: Arc<Stroke>,
    mesh: StrokeMesh,
}

/// Eraser reach in screen pixels.
const HIT: f32 = 6.0;
pub const CARD_SIZE: Vec2 = vec2(240.0, 120.0);
/// How far apart the two taps of a pen may land, in screen pixels.
const DOUBLE_CLICK: f32 = 16.0;
/// Canvas units below which two card sizes are the same.
const SAME_SIZE: f32 = 0.01;

/// Interactive infinite-canvas document view with camera persistence, drawing, and autosave.
pub struct CanvasView {
    pub doc: TextDoc,
    pub canvas: Canvas,
    pub camera: Camera,
    pub autosave: AutoSave,
    pub tool: Tool,
    pub ink: Ink,
    pub width: f32,
    /// The text card being typed in.
    pub editing: Option<ItemId>,
    /// The text card typed in last, until the canvas is pressed again.
    just_written: Option<ItemId>,
    /// Cards and strokes picked with the select tool.
    pub selection: HashSet<ItemId>,
    /// The canvas as it was before this edit.
    edit_before: Option<Canvas>,
    /// First frame of the edit.
    edit_fresh: bool,
    /// Time and screen position of the click that a second one would complete.
    last_click: Option<(f64, Pos2)>,
    changed: bool,
    gesture: Gesture,
    /// The button now held was pressed for something that is over.
    spent_press: bool,
    builder: StrokeBuilder,
    contact: Option<Contact>,
    history: History,
    meshes: HashMap<ItemId, CachedMesh>,
}

impl CanvasView {
    /// Loads and validates a `.board` file, returning an error without opening broken or newer versions.
    pub fn open(vault: &Vault, rel: &str, camera: Option<Camera>) -> io::Result<Self> {
        let doc = TextDoc::load(vault, rel)?;
        let canvas = parse_canvas(&doc.text)?;
        Ok(Self {
            doc,
            canvas,
            camera: camera.unwrap_or_default(),
            autosave: AutoSave::default(),
            tool: Tool::default(),
            ink: Ink::default(),
            width: 4.0,
            editing: None,
            just_written: None,
            selection: HashSet::new(),
            edit_before: None,
            edit_fresh: false,
            last_click: None,
            changed: false,
            gesture: Gesture::None,
            spent_press: false,
            builder: StrokeBuilder::default(),
            contact: None,
            history: History::default(),
            meshes: HashMap::new(),
        })
    }

    /// Serializes pending edits and syncs with disk, reloading the canvas on external updates.
    pub fn sync(&mut self, vault: &Vault) -> io::Result<SyncOutcome> {
        if self.changed {
            self.doc.text = self.canvas.to_json();
        }
        let outcome = self.doc.sync(vault)?;
        self.changed = false;
        let copy = match &outcome {
            SyncOutcome::Reloaded => None,
            SyncOutcome::Conflict { copy } => Some(copy.clone()),
            _ => return Ok(outcome),
        };
        match parse_canvas(&self.doc.text) {
            Ok(canvas) => {
                self.canvas = canvas;
                self.meshes.clear();
                // Undo must not bring back the state from before the outside change.
                self.history = History::default();
                self.editing = None;
                self.edit_before = None;
                self.just_written = None;
                self.selection.clear();
                // Ids in the new file may name other items: a held arrow or eraser must end.
                self.gesture = Gesture::None;
                // A stroke in progress goes on: without its `Up` it would run into the next one.
                self.spent_press = !self.builder.is_active();
                Ok(outcome)
            }
            Err(e) => Ok(SyncOutcome::Unreadable { reason: e.to_string(), copy }),
        }
    }

    /// Records the current state in undo history, applies `f`, and marks the canvas dirty.
    pub fn edit(&mut self, now: f64, f: impl FnOnce(&mut Canvas)) {
        self.history.record(self.canvas.clone());
        f(&mut self.canvas);
        self.touch(now);
    }

    /// Restores the state before the last change, if there is one.
    pub fn undo(&mut self, now: f64) {
        self.finish_editing(now);
        self.finish_stroke(now);
        if self.history.undo(&mut self.canvas) {
            self.after_history_step(now);
        }
    }

    /// Reapplies the last undone change, if there is one.
    pub fn redo(&mut self, now: f64) {
        self.finish_editing(now);
        self.finish_stroke(now);
        if self.history.redo(&mut self.canvas) {
            self.after_history_step(now);
        }
    }

    fn after_history_step(&mut self, now: f64) {
        self.meshes.clear();
        self.selection.clear();
        self.just_written = None;
        self.touch(now);
        // A held press ends here, or it would at once erase what has just come back.
        self.gesture = Gesture::None;
        self.spent_press = true;
    }

    /// Keeps the stroke in progress when its `Up` sample can no longer be expected.
    pub fn finish_stroke(&mut self, now: f64) {
        if let Some(points) = self.builder.finish(&self.camera) {
            self.add_stroke(now, points);
        }
    }

    fn add_stroke(&mut self, now: f64, points: Vec<[f32; 3]>) {
        let (ink, width) = (self.ink, self.width);
        self.edit(now, |c| {
            c.add_stroke(ink, width, points);
        });
    }

    fn touch(&mut self, now: f64) {
        self.changed = true;
        self.autosave.changed(now);
    }

    /// egui counts clicks by time only: two quick clicks at different places are a double click to it.
    fn double_click(&mut self, r: &egui::Response, now: f64) -> bool {
        let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked()) else { return false };
        let twice = self
            .last_click
            .take()
            .is_some_and(|(t, q)| now - t < 0.5 && p.distance(q) < DOUBLE_CLICK);
        if !twice {
            self.last_click = Some((now, p));
        }
        twice
    }

    /// Double click with the select tool. Strokes count as empty space.
    fn open_card(&mut self, at: Pos2, view: Rect, now: f64, actions: &mut Vec<Action>) {
        self.finish_editing(now);
        self.selection.clear();
        let before = self.canvas.clone();
        let hit = self.canvas.item_at(at, HIT / self.camera.zoom);
        match hit.and_then(|id| self.canvas.node(id)).cloned() {
            Some(ref node @ Node { content: NodeContent::File { ref file }, .. })
                if is_picture(file) =>
            {
                self.look_at(node.rect(), view);
            }
            Some(Node { content: NodeContent::File { file }, .. }) => {
                actions.push(Action::Open(file))
            }
            Some(Node { id, .. }) => self.start_editing(id, before),
            None => {
                let size = vec2(CARD_SIZE.x, TEXT_CARD_HEIGHT);
                let id = self.canvas.add_node(at, size, NodeContent::Text { text: String::new() });
                self.start_editing(id, before);
            }
        }
    }

    /// Opens the text card at this point, or a new one whose first letter lands there.
    fn write_at(&mut self, at: Pos2, now: f64) {
        self.finish_editing(now);
        let before = self.canvas.clone();
        match self.canvas.node_at(at).and_then(|id| self.canvas.node(id)) {
            Some(Node { id, content: NodeContent::Text { .. }, .. }) => {
                self.start_editing(*id, before);
            }
            // The text of a note is written in the note.
            Some(_) => {}
            None => {
                let size = vec2(CARD_SIZE.x, TEXT_CARD_HEIGHT);
                let pos = at - vec2(PAD, TEXT_CARD_HEIGHT * 0.5);
                let id = self.canvas.add_node(pos, size, NodeContent::Text { text: String::new() });
                self.start_editing(id, before);
            }
        }
    }

    /// One tap is enough, however far the pen slips: the card opens where it came down.
    fn text_input(&mut self, ui: &egui::Ui, r: &egui::Response, view: Rect, now: f64) {
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        let (pressed, released, pos) = ui.input(|i| {
            let p = &i.pointer;
            (p.primary_pressed(), p.primary_released(), p.press_origin().or(p.interact_pos()))
        });
        // A quick tap comes and goes in one frame: then only `clicked` is set.
        if pressed
            && (r.is_pointer_button_down_on() || r.clicked())
            && let Some(p) = pos
        {
            self.gesture = Gesture::Write(self.camera.to_world(p, view));
        }
        if released && let Gesture::Write(at) = std::mem::take(&mut self.gesture) {
            self.write_at(at, now);
        }
    }

    /// The text cards that become notes: the selected ones or the one written last. Never both:
    /// a selection leaves no written one.
    pub fn written_cards(&self) -> Vec<ItemId> {
        // With another tool in hand the user has moved on, and the offer would only be in the way.
        let writes = matches!(self.tool, Tool::Text | Tool::Select);
        let last = self.editing.or(self.just_written).filter(|_| writes);
        let picked = |id| self.selection.contains(&id) || last == Some(id);
        let written = |n: &&Node| {
            picked(n.id)
                && matches!(&n.content, NodeContent::Text { text } if !text.trim().is_empty())
        };
        self.canvas.nodes.iter().filter(written).map(|n| n.id).collect()
    }

    /// Where on the screen the items lie that have buttons of their own, if they can be seen.
    pub fn items_with_actions(&self, view: Rect) -> Option<Rect> {
        // The buttons would be in the way of what the pointer is doing.
        if !matches!(self.gesture, Gesture::None) || self.builder.is_active() {
            return None;
        }
        let written: HashSet<ItemId> = self.written_cards().into_iter().collect();
        let picked = |id| self.selection.contains(&id) || written.contains(&id);
        let cards = self.canvas.nodes.iter().filter(|n| picked(n.id)).map(Node::rect);
        let strokes = self.selection.iter().filter_map(|id| self.meshes.get(id));
        let all = cards.chain(strokes.map(|s| s.mesh.bounds)).reduce(Rect::union)?;
        let all = self.camera.rect_to_screen(all, view);
        view.intersects(all).then_some(all)
    }

    /// Takes the selected items off the map. One undo step brings them back.
    pub fn delete_selection(&mut self, now: f64) {
        if !self.selection.is_empty() {
            let ids = std::mem::take(&mut self.selection);
            self.edit(now, |c| c.remove(&ids));
        }
        self.end_held_gesture();
    }

    /// Whether the file holds everything that is on the map.
    pub fn is_saved(&self) -> bool {
        !self.changed && !self.doc.is_dirty()
    }

    /// A card being written and a stroke being drawn become a step when undo is asked for.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || self.editing.is_some() || self.builder.is_active()
    }

    /// Whether there is an undone step to bring back.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The cards show these notes from now on. One undo step brings the texts back.
    pub fn show_notes(&mut self, notes: Vec<(ItemId, String)>) {
        if notes.is_empty() {
            return;
        }
        // As if changed long ago: the map is saved in this very frame.
        self.edit(f64::NEG_INFINITY, |c| {
            for (id, file) in notes {
                if let Some(node) = c.node_mut(id) {
                    node.content = NodeContent::File { file };
                }
            }
        });
    }

    /// Puts a card for this note where the map is being looked at. One undo step takes it away.
    pub fn add_note(&mut self, rel: &str) {
        // Otherwise the undo step of an open edit would also swallow the new card.
        self.finish_editing(f64::NEG_INFINITY);
        self.just_written = None;
        let pos = self.canvas.free_spot(self.camera.center, CARD_SIZE);
        let content = NodeContent::File { file: rel.to_owned() };
        // As if changed long ago: the map is saved in this very frame.
        self.edit(f64::NEG_INFINITY, |c| {
            c.add_node(pos, CARD_SIZE, content);
        });
    }

    /// Puts a card for a picture with this many points around `at`, or else where the map is
    /// being looked at. One undo step takes it away.
    pub fn add_picture(&mut self, rel: &str, points: (u32, u32), at: Option<Pos2>) {
        // Each of these writes its own undo step, which must not swallow the new card.
        self.finish_editing(f64::NEG_INFINITY);
        self.finish_stroke(f64::NEG_INFINITY);
        self.end_held_gesture();
        self.just_written = None;
        let size = cards::picture_size(points);
        let pos = at
            .map_or_else(|| self.canvas.free_spot(self.camera.center, size), |at| at - size * 0.5);
        let content = NodeContent::File { file: rel.to_owned() };
        let mut id = 0;
        // As if changed long ago: the map is saved in this very frame.
        self.edit(f64::NEG_INFINITY, |c| id = c.add_node(pos, size, content));
        self.tool = Tool::Select;
        self.selection = HashSet::from([id]);
    }

    /// Brings the camera so close that `card` fills the view.
    fn look_at(&mut self, card: Rect, view: Rect) {
        // The tools and the buttons of the card float above and below.
        let room = view.shrink2(vec2(24.0, 100.0)).size().max(Vec2::splat(1.0));
        self.camera.zoom = (room / card.size()).min_elem().clamp(MIN_ZOOM, MAX_ZOOM);
        self.camera.center = card.center();
    }

    fn start_editing(&mut self, id: ItemId, before: Canvas) {
        self.editing = Some(id);
        self.edit_before = Some(before);
        self.edit_fresh = true;
    }

    /// Ends typing. One whole edit is one undo step, and an untouched card leaves no trace.
    pub fn finish_editing(&mut self, now: f64) {
        let Some(id) = self.editing.take() else { return };
        let empty = self.canvas.node(id).is_some_and(
            |n| matches!(&n.content, NodeContent::Text { text } if text.trim().is_empty()),
        );
        if empty {
            self.canvas.remove(&HashSet::from([id]));
            // The next new item gets this id again.
            self.selection.remove(&id);
            // An autosave may have written the empty card. Otherwise the file is already right.
            if parse_canvas(&self.doc.text).ok().as_ref() != Some(&self.canvas) {
                self.touch(now);
            }
        }
        if let Some(before) = self.edit_before.take()
            && before != self.canvas
        {
            self.history.record(before);
        }
    }

    fn edit_card(&mut self, ui: &mut egui::Ui, view: Rect, now: f64) {
        let Some(id) = self.editing else { return };
        // Card ids start from 1 in every canvas, so the file name is part of the id.
        let edit_id = Id::new(("card", &self.doc.rel, id));
        let cam = self.camera;
        let fresh = std::mem::take(&mut self.edit_fresh);
        let Some(node) = self.canvas.node_mut(id) else {
            self.finish_editing(now);
            return;
        };
        let (rect, width) =
            (cam.rect_to_screen(node.rect(), view).shrink(PAD * cam.zoom), node.width);
        let NodeContent::Text { text } = &mut node.content else {
            self.finish_editing(now);
            return;
        };
        if fresh {
            forget_undo(ui.ctx(), edit_id);
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        // The usual selection color is the color of the card itself.
        child.visuals_mut().selection.bg_fill = theme::PRESSED;
        // A card at the edge must not paint over the toolbar or the sidebar.
        child.shrink_clip_rect(view);
        let out = egui::TextEdit::multiline(text)
            .id(edit_id)
            .frame(false)
            .margin(Vec2::ZERO)
            .font(FontId::proportional(font_size(FONT, cam.zoom)))
            .text_color(theme::ON_ACCENT_BG)
            .desired_width(rect.width())
            .desired_rows(1)
            .show(&mut child);
        if fresh {
            out.response.request_focus();
        }
        if out.response.changed() {
            node.height = cards::text_height(ui.ctx(), text, width);
            self.touch(now);
        }
        if !fresh && out.response.lost_focus() {
            self.finish_editing(now);
            // A click that ended the writing by picking something else is about that.
            self.just_written = self.selection.is_empty().then_some(id);
        }
    }

    /// Centers a note dragged from the sidebar on the point where it was let go.
    fn drop_file(&mut self, ui: &egui::Ui, r: &egui::Response, view: Rect, now: f64) {
        let Some(file) = r.dnd_release_payload::<String>() else { return };
        let Some(at) = ui.input(|i| i.pointer.interact_pos()) else { return };
        if *file == self.doc.rel {
            return;
        }
        // Otherwise the undo step of the open edit would also swallow the new card.
        self.finish_editing(now);
        // The new card may get the id of an emptied one, and the user has moved on.
        self.just_written = None;
        let pos = self.camera.to_world(at, view) - CARD_SIZE * 0.5;
        let content = NodeContent::File { file: file.as_str().to_owned() };
        self.edit(now, |c| {
            c.add_node(pos, CARD_SIZE, content);
        });
    }

    /// Renders the canvas background grid, strokes, and handles navigation and active tool input.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        index: &Index,
        pictures: &mut Pictures,
        actions: &mut Vec<Action>,
    ) {
        let now = ui.input(|i| i.time);
        let tool_before = self.tool;
        self.handle_shortcuts(ui, now, actions);
        // The highest id is reused after a removal, so a kept selection could name a new item.
        if self.tool != Tool::Select {
            self.selection.clear();
        }
        if self.builder.is_active() && (!ui.input(|i| i.focused) || self.tool != Tool::Pen) {
            self.finish_stroke(now);
        }
        let (focused, held) = ui.input(|i| {
            let p = &i.pointer;
            // The frame of the release still belongs to the same press.
            (i.focused, (p.primary_down() || p.primary_released()) && !p.primary_pressed())
        });
        if self.tool != tool_before || !focused {
            // The press belongs to the old tool: it must not erase what it has just drawn.
            self.gesture = Gesture::None;
            self.spent_press = held;
        } else {
            self.spent_press &= held;
        }
        let r = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
        let view = r.rect;
        // Ids are reused, and a press means the user has moved on from the written card.
        if r.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) {
            self.just_written = None;
        }
        self.navigate(ui, &r, view);
        self.drop_file(ui, &r, view, now);
        if !self.spent_press && !matches!(self.gesture, Gesture::Pan) {
            match self.tool {
                Tool::Pen => self.draw_input(ui, &r, view, now),
                Tool::Eraser => self.erase_input(ui, &r, view, now),
                Tool::Text => self.text_input(ui, &r, view, now),
                Tool::Select => self.select_input(ui, &r, view, now, actions),
                Tool::Arrow => self.arrow_input(ui, &r, view, now),
            }
        }
        let painter = ui.painter_at(view);
        draw_grid(&painter, &self.camera, view);
        // Before the cards, so an arrow never hides what a card says.
        self.draw_arrows(ui, &painter, view);
        self.draw_cards(&painter, index, pictures, view);
        // Between cards and strokes, so strokes stay on top of the box too.
        self.edit_card(ui, view, now);
        self.draw_strokes(&painter, view);
        // Last, so nothing hides what is selected.
        self.draw_selection(ui, &painter, view);
        self.set_resize_cursor(ui, &r, view);
    }

    fn handle_shortcuts(&mut self, ui: &egui::Ui, now: f64, actions: &mut Vec<Action>) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        let hit = |m, k| ui.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        // Shift variant first, otherwise Ctrl+Z catches Ctrl+Shift+Z too.
        if hit(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z) || hit(Modifiers::COMMAND, Key::Y)
        {
            self.redo(now);
        } else if hit(Modifiers::COMMAND, Key::Z) {
            self.undo(now);
        }
        ui.input(|i| {
            // Ctrl+A and friends belong to other commands, not to these single keys.
            if !(i.modifiers.command || i.modifiers.alt) {
                if i.key_pressed(Key::P) {
                    self.tool = Tool::Pen;
                } else if i.key_pressed(Key::E) {
                    self.tool = Tool::Eraser;
                } else if i.key_pressed(Key::T) {
                    self.tool = Tool::Text;
                } else if i.key_pressed(Key::N) {
                    let cards = self.written_cards();
                    // An action ends the stroke in progress: none is sent for nothing.
                    if !cards.is_empty() {
                        actions.push(Action::CardsToNotes(cards));
                    }
                } else if i.key_pressed(Key::V) {
                    self.tool = Tool::Select;
                } else if i.key_pressed(Key::A) {
                    self.tool = Tool::Arrow;
                } else if i.key_pressed(Key::Num1) {
                    self.ink = Ink::White;
                } else if i.key_pressed(Key::Num2) {
                    self.ink = Ink::Red;
                } else if i.key_pressed(Key::Num3) {
                    self.ink = Ink::Yellow;
                } else if i.key_pressed(Key::Num4) {
                    self.ink = Ink::Green;
                } else if i.key_pressed(Key::Num5) {
                    self.ink = Ink::Blue;
                } else if i.key_pressed(Key::Delete) {
                    self.delete_selection(now);
                } else if i.key_pressed(Key::Escape) {
                    self.selection.clear();
                    self.end_held_gesture();
                }
            }
        });
    }

    /// What is held down stays without effect until it is pressed again.
    pub fn end_held_gesture(&mut self) {
        self.gesture = Gesture::None;
        // A stroke in progress goes on: without its `Up` it would run into the next one.
        self.spent_press = !self.builder.is_active();
    }

    fn navigate(&mut self, ui: &egui::Ui, r: &egui::Response, view: Rect) {
        let space = !ui.ctx().wants_keyboard_input() && ui.input(|i| i.key_down(Key::Space));
        let pan =
            r.dragged_by(PointerButton::Middle) || (space && r.dragged_by(PointerButton::Primary));
        if pan && !self.builder.is_active() {
            self.camera.pan(r.drag_delta());
            self.gesture = Gesture::Pan;
        } else if matches!(self.gesture, Gesture::Pan) {
            self.gesture = Gesture::None;
        }
        if space && !pan && !self.builder.is_active() {
            // The pen must not start drawing while Space is held.
            self.gesture = Gesture::Pan;
        }
        // Moving the camera under a stroke in progress would distort it.
        if r.contains_pointer() && !self.builder.is_active() {
            let (zoom, scroll, pos) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if zoom != 1.0
                && let Some(p) = pos
            {
                self.camera.zoom_at(p, zoom, view);
            } else if scroll != Vec2::ZERO {
                self.camera.pan(scroll);
            }
        }
    }

    fn draw_input(&mut self, ui: &egui::Ui, r: &egui::Response, view: Rect, now: f64) {
        // Without this a contact whose `End` never arrives would lock the pen for good.
        if !self.builder.is_active() {
            self.contact = None;
        }
        let inputs = ui.input(|i| pen_inputs(&i.events, &mut self.contact));
        for input in inputs {
            if input.phase == PenPhase::Down
                && !(view.contains(input.screen)
                    && ui.ctx().layer_id_at(input.screen) == Some(r.layer_id))
            {
                continue;
            }
            if let Some(points) = self.builder.handle(input, &self.camera, view) {
                self.add_stroke(now, points);
            }
        }
    }

    fn erase_input(&mut self, ui: &egui::Ui, r: &egui::Response, view: Rect, now: f64) {
        let (mut recorded, mut path) = match self.gesture {
            Gesture::Erase { recorded, last } => (recorded, vec![last]),
            _ => (false, vec![]),
        };
        let erasing = !path.is_empty();
        // Raw events hold every pen sample. `pointer.delta()` is zero in the frame a pen is lifted.
        let down = ui.input(|i| {
            for e in &i.events {
                match e {
                    Event::PointerMoved(p) => path.push(*p),
                    Event::PointerButton {
                        pos, button: PointerButton::Primary, pressed, ..
                    } => {
                        if !pressed {
                            break;
                        }
                        path = vec![*pos];
                    }
                    _ => {}
                }
            }
            if path.is_empty() {
                path.extend(i.pointer.interact_pos());
            }
            i.pointer.primary_down()
        });
        let active = erasing || r.clicked() || (down && r.is_pointer_button_down_on());
        let Some(&last) = path.last().filter(|_| active) else {
            self.gesture = Gesture::None;
            return;
        };
        let arrows = self.canvas.arrows();
        // A fast swipe jumps many pixels between samples: test the whole way.
        let mut hit: HashSet<ItemId> = HashSet::new();
        let mut from = path[0];
        for &to in &path {
            let steps = (from.distance(to) / HIT).ceil().max(1.0) as usize;
            for k in 1..=steps {
                let at = self.camera.to_world(from.lerp(to, k as f32 / steps as f32), view);
                let reach = HIT / self.camera.zoom;
                hit.extend(self.canvas.strokes_at(at, reach));
                // An arrow under a card cannot be seen there, so it must not be erased there.
                if self.canvas.node_at(at).is_none() {
                    let near = |[a, b]: [Pos2; 2]| {
                        stroke_hit(&[[a.x, a.y, 0.5], [b.x, b.y, 0.5]], 2.0, at, reach)
                    };
                    hit.extend(arrows.iter().filter(|(_, ends)| near(*ends)).map(|(id, _)| *id));
                }
            }
            from = to;
        }
        if !hit.is_empty() {
            // One eraser gesture is one undo step.
            if !recorded {
                self.history.record(self.canvas.clone());
                recorded = true;
            }
            self.canvas.remove(&hit);
            self.touch(now);
        }
        self.gesture = if down { Gesture::Erase { recorded, last } } else { Gesture::None };
    }

    fn select_input(
        &mut self,
        ui: &egui::Ui,
        r: &egui::Response,
        view: Rect,
        now: f64,
        actions: &mut Vec<Action>,
    ) {
        let (down, shift, origin) =
            ui.input(|i| (i.pointer.primary_down(), i.modifiers.shift, i.pointer.press_origin()));
        let Some(p) = r.interact_pointer_pos() else {
            // While the button is held, the pointer has only left the window for a moment.
            if !down {
                self.gesture = Gesture::None;
            }
            return;
        };
        let at = self.camera.to_world(p, view);
        let radius = HIT / self.camera.zoom;
        let handle = self.handle(view);
        let on_handle = |p: Pos2| handle.filter(|(_, corner)| p.distance(*corner) <= HANDLE_REACH);
        // The outer half of the handle lies on empty map: a tap there must not drop the selection.
        if r.clicked() && on_handle(p).is_some() {
            self.last_click = None;
            return;
        }
        if self.double_click(r, now) {
            self.open_card(at, view, now, actions);
            return;
        }
        if r.clicked() {
            if !shift {
                self.selection.clear();
            }
            if let Some(id) = self.canvas.item_at(at, radius)
                && !self.selection.remove(&id)
            {
                self.selection.insert(id);
            }
        }
        if r.drag_started_by(PointerButton::Primary) {
            // An edit that is still open must write its undo step before the move does.
            self.finish_editing(now);
            // Because of the drag threshold, the pressed point is `press_origin`.
            let pressed = origin.unwrap_or(p);
            let start = self.camera.to_world(pressed, view);
            // The handle comes first: it lies above whatever card is under it.
            self.gesture = match (on_handle(pressed), self.canvas.item_at(start, radius)) {
                (Some((id, corner)), _) => {
                    let grab = self.camera.to_world(corner, view) - start;
                    Gesture::Resize { id, recorded: false, grab }
                }
                (None, Some(id)) => {
                    if !self.selection.contains(&id) {
                        if !shift {
                            self.selection.clear();
                        }
                        self.selection.insert(id);
                    }
                    Gesture::Move { recorded: false, last: start }
                }
                (None, None) => Gesture::Marquee(start),
            };
        }
        match self.gesture {
            // Follows the position, not `drag_delta()`: that one is zero in the frame a pen is lifted.
            Gesture::Move { recorded, last } if at != last => {
                if !recorded {
                    self.history.record(self.canvas.clone());
                }
                self.move_selection(at - last);
                self.gesture = Gesture::Move { recorded: true, last: at };
                self.touch(now);
            }
            Gesture::Resize { id, recorded, grab } => {
                self.resize_card(ui.ctx(), id, at + grab, recorded, grab, now);
            }
            Gesture::Marquee(start) => {
                self.selection = self.canvas.items_in(Rect::from_two_pos(start, at));
            }
            _ => {}
        }
        if r.drag_stopped() {
            self.gesture = Gesture::None;
        }
    }

    /// Where the selected card can be pulled to resize it: its lower right corner on the screen.
    fn handle(&self, view: Rect) -> Option<(ItemId, Pos2)> {
        if self.tool != Tool::Select || self.editing.is_some() || self.selection.len() != 1 {
            return None;
        }
        let node = self.canvas.node(*self.selection.iter().next()?)?;
        let rect = self.camera.rect_to_screen(node.rect(), view);
        // On a smaller card the handle would leave nothing to move it by.
        let room = rect.width() >= 4.0 * HANDLE_REACH && rect.height() >= 2.0 * HANDLE_REACH;
        room.then(|| (node.id, rect.right_bottom()))
    }

    /// Pulls the lower right corner of a card to `corner`. A text card takes only the width from
    /// it: its height is that of its text.
    fn resize_card(
        &mut self,
        ctx: &egui::Context,
        id: ItemId,
        corner: Pos2,
        recorded: bool,
        grab: Vec2,
        now: f64,
    ) {
        let Some(node) = self.canvas.node(id) else { return };
        let (old, pulled) = (node.rect().size(), corner - node.rect().min);
        let mut size = pulled.max(MIN_CARD);
        let mut picture = false;
        if let NodeContent::File { file } = &node.content
            && is_picture(file)
        {
            // The shape stays, so the direction that is pulled furthest counts.
            let width = pulled.x.max(pulled.y * old.x / old.y);
            let Some(new) = scaled(old, width) else { return };
            (size, picture) = (new, true);
        } else if let NodeContent::Text { text } = &node.content {
            // Up and down alone must not measure again: the saved height may be another one.
            size.y = if (size.x - old.x).abs() < SAME_SIZE {
                old.y
            } else {
                cards::text_height(ctx, text, size.x)
            };
        }
        // Rounding in the camera must not count as a change.
        if (size - old).abs().max_elem() < SAME_SIZE {
            return;
        }
        // One pull is one undo step.
        if !recorded {
            self.history.record(self.canvas.clone());
        }
        if picture {
            self.canvas.scale(id, size.x);
        } else {
            self.canvas.resize(id, size);
        }
        self.gesture = Gesture::Resize { id, recorded: true, grab };
        self.touch(now);
    }

    /// Moves the selected items and shifts their cached meshes. Building the meshes again in every
    /// frame of a drag is too slow for a large selection.
    fn move_selection(&mut self, delta: Vec2) {
        // Out of the cache first: `translate` copies every stroke that is still shared.
        let mut meshes: HashMap<ItemId, StrokeMesh> = self
            .selection
            .iter()
            .filter_map(|id| Some((*id, self.meshes.remove(id)?.mesh)))
            .collect();
        self.canvas.translate(&self.selection, delta);
        for stroke in &self.canvas.strokes {
            if let Some(mut mesh) = meshes.remove(&stroke.id) {
                mesh.vertices.iter_mut().for_each(|v| *v += delta);
                mesh.bounds = mesh.bounds.translate(delta);
                self.meshes.insert(stroke.id, CachedMesh { stroke: Arc::clone(stroke), mesh });
            }
        }
    }

    /// Outlines of the selected items and the rectangle that is selecting them.
    fn draw_selection(&self, ui: &egui::Ui, painter: &egui::Painter, view: Rect) {
        let zoom = self.camera.zoom;
        let thin = EgStroke::new(1.0, theme::ACCENT);
        let border = EgStroke::new(2.0, theme::ACCENT);
        for node in self.canvas.nodes.iter().filter(|n| self.selection.contains(&n.id)) {
            let rect = self.camera.rect_to_screen(node.rect(), view);
            painter.rect_stroke(rect, cards::RADIUS * zoom, border, StrokeKind::Inside);
        }
        for id in &self.selection {
            // Only strokes have a mesh, and `draw_strokes` has just built all of them.
            if let Some(cached) = self.meshes.get(id) {
                let rect = self.camera.rect_to_screen(cached.mesh.bounds, view).expand(3.0);
                painter.rect_stroke(rect, 0.0, thin, StrokeKind::Outside);
            }
        }
        if let Gesture::Marquee(start) = self.gesture
            && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
        {
            let rect = Rect::from_two_pos(self.camera.to_screen(start, view), pointer);
            painter.rect_stroke(rect, 0.0, thin, StrokeKind::Inside);
        }
        // Above everything, and as large at every zoom.
        if let Some((_, corner)) = self.handle(view) {
            painter.circle(corner, HANDLE, theme::ACCENT, EgStroke::new(2.0, theme::BG));
        }
    }

    /// The resize cursor over the handle, and for as long as the card is pulled.
    fn set_resize_cursor(&self, ui: &egui::Ui, r: &egui::Response, view: Rect) {
        let pulled = match self.gesture {
            Gesture::Resize { id, .. } => Some(id),
            _ => self.handle(view).and_then(|(id, corner)| {
                r.hover_pos().filter(|p| p.distance(corner) <= HANDLE_REACH).map(|_| id)
            }),
        };
        let Some(node) = pulled.and_then(|id| self.canvas.node(id)) else { return };
        ui.ctx().set_cursor_icon(match node.content {
            NodeContent::Text { .. } => egui::CursorIcon::ResizeHorizontal,
            NodeContent::File { .. } => egui::CursorIcon::ResizeNwSe,
        });
    }

    /// Drag from one card to another. Uses the raw press and release, so a quick flick counts too.
    fn arrow_input(&mut self, ui: &egui::Ui, r: &egui::Response, view: Rect, now: f64) {
        let (pressed, released, pos) = ui.input(|i| {
            let p = &i.pointer;
            (p.primary_pressed(), p.primary_released(), p.interact_pos())
        });
        // A card out of the canvas, or under what floats over it, is not a target.
        let card = pos
            .filter(|p| view.contains(*p) && ui.ctx().layer_id_at(*p) == Some(r.layer_id))
            .and_then(|p| self.canvas.node_at(self.camera.to_world(p, view)));
        if pressed {
            let from = card.filter(|_| r.is_pointer_button_down_on());
            self.gesture = from.map_or(Gesture::None, Gesture::Connect);
        }
        if released
            && let Gesture::Connect(from) = std::mem::take(&mut self.gesture)
            && let Some(to) = card
        {
            let before = self.canvas.clone();
            if self.canvas.connect(from, to).is_some() {
                self.history.record(before);
                self.touch(now);
            }
        }
    }

    /// Arrows are not stored as lines: they follow their cards because they are derived each frame.
    fn draw_arrows(&self, ui: &egui::Ui, painter: &egui::Painter, view: Rect) {
        for (_, ends) in self.canvas.arrows() {
            let [a, b] = ends.map(|p| self.camera.to_screen(p, view));
            paint_arrow(painter, a, b, self.camera.zoom, view);
        }
        let Gesture::Connect(from) = self.gesture else { return };
        let Some(from) = self.canvas.node(from) else { return };
        let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) else { return };
        let target = Some(pointer)
            .filter(|p| view.contains(*p) && ui.ctx().layer_id_at(*p) == Some(ui.layer_id()))
            .and_then(|p| self.canvas.node_at(self.camera.to_world(p, view)))
            .filter(|id| *id != from.id)
            .and_then(|id| self.canvas.node(id));
        let ends = match target {
            // Overlapping cards get no arrow after the release either.
            Some(to) => arrow_ends(from.rect(), to.rect())
                .map(|ends| ends.map(|p| self.camera.to_screen(p, view))),
            None => Some([self.camera.to_screen(from.rect().center(), view), pointer]),
        };
        if let Some([a, b]) = ends {
            paint_arrow(painter, a, b, self.camera.zoom, view);
        }
    }

    fn draw_cards(
        &self,
        painter: &egui::Painter,
        index: &Index,
        pictures: &mut Pictures,
        view: Rect,
    ) {
        let zoom = self.camera.zoom;
        for node in &self.canvas.nodes {
            let rect = self.camera.rect_to_screen(node.rect(), view);
            if rect.intersects(view) {
                match &node.content {
                    NodeContent::File { file } if is_picture(file) => {
                        cards::paint_picture(painter, file, rect, zoom, pictures);
                    }
                    _ => {
                        let written = self.editing == Some(node.id);
                        cards::paint(painter, node, rect, zoom, written, index);
                    }
                }
            }
        }
    }

    fn draw_strokes(&mut self, painter: &egui::Painter, view: Rect) {
        let world_view = Rect::from_min_max(
            self.camera.to_world(view.min, view),
            self.camera.to_world(view.max, view),
        );
        // Looked up once: scanning the list per mesh made large canvases quadratic.
        let current: HashMap<ItemId, &Arc<Stroke>> =
            self.canvas.strokes.iter().map(|s| (s.id, s)).collect();
        self.meshes
            .retain(|id, cached| current.get(id).is_some_and(|s| Arc::ptr_eq(s, &cached.stroke)));
        for stroke in &self.canvas.strokes {
            let entry = self.meshes.entry(stroke.id).or_insert_with(|| CachedMesh {
                stroke: Arc::clone(stroke),
                mesh: stroke_mesh(&stroke.points, stroke.width),
            });
            if entry.mesh.bounds.intersects(world_view) {
                paint_mesh(painter, &entry.mesh, theme::ink_color(stroke.ink), &self.camera, view);
            }
        }
        let active = self.builder.points();
        if !active.is_empty() {
            let mesh = stroke_mesh(active, self.width);
            paint_mesh(painter, &mesh, theme::ink_color(self.ink), &self.camera, view);
        }
    }
}

fn paint_mesh(
    painter: &egui::Painter,
    src: &StrokeMesh,
    color: egui::Color32,
    camera: &Camera,
    view: Rect,
) {
    if src.indices.is_empty() {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(src.vertices.len());
    for v in &src.vertices {
        mesh.colored_vertex(camera.to_screen(*v, view), color);
    }
    mesh.indices.extend_from_slice(&src.indices);
    painter.add(mesh);
}

/// A line from `a` with a filled head whose tip is at `b`, both in screen coordinates.
fn paint_arrow(painter: &egui::Painter, a: Pos2, b: Pos2, zoom: f32, view: Rect) {
    let head = 12.0 * zoom;
    if !Rect::from_two_pos(a, b).expand(head).intersects(view) {
        return;
    }
    let dir = (b - a).normalized();
    let base = b - dir * head;
    let side = dir.rot90() * (head * 0.5);
    // The line stops at the head, or its square end would blunt the tip.
    if a.distance(b) > head {
        let width = (2.0 * zoom).max(1.0);
        painter.line_segment([a, base], EgStroke::new(width, theme::FAINT));
    }
    let points = vec![b, base - side, base + side];
    painter.add(egui::Shape::convex_polygon(points, theme::FAINT, EgStroke::NONE));
}

fn parse_canvas(raw: &str) -> io::Result<Canvas> {
    Canvas::parse(raw).map_err(|err| {
        let msg = match err {
            CanvasError::Broken(detail) => format!("{}: {detail}", t().board_broken),
            CanvasError::NewerVersion(v) => format!("{} ({v})", t().board_newer),
        };
        io::Error::new(io::ErrorKind::InvalidData, msg)
    })
}

fn draw_grid(painter: &egui::Painter, camera: &Camera, view: Rect) {
    if view.width() <= 0.0 || view.height() <= 0.0 {
        return;
    }
    let mut step = 40.0_f32;
    while step * camera.zoom < 24.0 {
        step *= 2.0;
    }
    let top_left = camera.to_world(view.min, view);
    let bottom_right = camera.to_world(view.max, view);
    let x0 = (top_left.x / step).floor() as i32;
    let x1 = (bottom_right.x / step).ceil() as i32;
    let y0 = (top_left.y / step).floor() as i32;
    let y1 = (bottom_right.y / step).ceil() as i32;
    for ix in x0..=x1 {
        let wx = ix as f32 * step;
        for iy in y0..=y1 {
            let wy = iy as f32 * step;
            let sp = camera.to_screen(emath::pos2(wx, wy), view);
            if view.contains(sp) {
                painter.circle_filled(sp, 1.0, theme::CARD);
            }
        }
    }
}

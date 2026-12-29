use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::{Canvas, Ink, NodeContent};
use dungeon::core::markdown::plain_preview;
use dungeon::ui::app::{Action, OpenDoc};
use dungeon::ui::canvas_view::Tool;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable as _;
use std::time::{Duration, Instant};

/// A screen point inside the only card of `text_board`.
const ON_CARD: (f32, f32) = (710.0, 400.0);

fn text_board(text: &str, height: f32) -> String {
    let mut c = Canvas::default();
    let content = NodeContent::Text { text: text.into() };
    c.add_node(Pos2::new(-120.0, -60.0), vec2(240.0, height), content);
    c.to_json()
}

fn open_with_select(d: &mut TestApp, rel: &str) {
    d.h.state_mut().apply(Action::Open(rel.into()));
    d.h.run_steps(3);
    d.press(Modifiers::NONE, Key::V);
}

/// Double clicks and proves that a card really opened.
fn start_typing(d: &mut TestApp, at: (f32, f32)) {
    d.double_click(at);
    assert!(d.canvas_view().editing.is_some(), "no card opened at {at:?}");
}

fn card_text(d: &TestApp) -> &str {
    match &d.canvas_view().canvas.nodes[0].content {
        NodeContent::Text { text } => text,
        NodeContent::File { .. } => panic!("not a text card"),
    }
}

fn nodes(d: &TestApp) -> usize {
    d.canvas_view().canvas.nodes.len()
}

fn strokes(d: &TestApp) -> usize {
    d.canvas_view().canvas.strokes.len()
}

fn draw_a_stroke(d: &mut TestApp) {
    d.press(Modifiers::NONE, Key::P);
    d.pen(&[(500.0, 700.0, 0.5), (600.0, 700.0, 0.5)]);
    d.press(Modifiers::NONE, Key::V);
}

fn canvas_with_select(files: &[(&str, &str)]) -> TestApp {
    let mut d = TestApp::with_files(files);
    d.press(CTRL_SHIFT, Key::N);
    d.press(Modifiers::NONE, Key::V);
    d
}

#[test]
fn double_click_opens_text_card() {
    let mut d = canvas_with_select(&[]);
    start_typing(&mut d, (600.0, 300.0));
    // The letter P must be text, not a shortcut.
    d.h.key_press(Key::P);
    d.type_text("Compass");
    d.press(Modifiers::NONE, Key::Escape);
    let v = d.canvas_view();
    assert_eq!(v.canvas.nodes.len(), 1);
    assert_eq!(v.canvas.nodes[0].content, NodeContent::Text { text: "Compass".into() });
    assert_eq!(v.editing, None);
    assert_eq!(v.tool, dungeon::ui::canvas_view::Tool::Select);
    d.wait_autosave();
    assert!(d.read_file("Untitled map.board").contains("Compass"));
}

#[test]
fn empty_card_is_removed() {
    let mut d = canvas_with_select(&[]);
    start_typing(&mut d, (600.0, 300.0));
    d.press(Modifiers::NONE, Key::Escape);
    d.h.run_steps(2);
    assert!(d.canvas_view().canvas.nodes.is_empty());
}

#[test]
fn note_drags_from_sidebar_to_canvas() {
    let mut d = canvas_with_select(&[("Main.md", "# Idea")]);
    let p = d.h.get_by_label("Main").rect().center();
    d.drag((p.x, p.y), (700.0, 400.0));
    let nodes = &d.canvas_view().canvas.nodes;
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].content, NodeContent::File { file: "Main.md".into() });
}

#[test]
fn double_click_on_note_card_opens_note() {
    let mut c = Canvas::default();
    let file = NodeContent::File { file: "Main.md".into() };
    c.add_node(Pos2::new(-120.0, -60.0), vec2(240.0, 120.0), file);
    let mut d = TestApp::with_files(&[("Main.md", ""), ("h.board", &c.to_json())]);
    d.h.get_by_label("h").click();
    d.h.run_steps(3);
    d.press(Modifiers::NONE, Key::V);
    d.double_click((710.0, 420.0));
    assert_eq!(d.app().open_rel_name(), Some("Main.md"));
}

#[test]
fn item_at_prefers_the_latest_card_then_strokes() {
    let mut c = Canvas::default();
    let text = || NodeContent::Text { text: "x".into() };
    let stroke = c.add_stroke(Ink::White, 2.0, vec![[0.0, 0.0, 0.5], [300.0, 0.0, 0.5]]);
    let below = c.add_node(Pos2::new(0.0, -10.0), vec2(100.0, 50.0), text());
    let above = c.add_node(Pos2::new(50.0, -10.0), vec2(100.0, 50.0), text());
    assert_eq!(c.item_at(Pos2::new(70.0, 0.0), 6.0), Some(above));
    assert_eq!(c.item_at(Pos2::new(20.0, 0.0), 6.0), Some(below));
    assert_eq!(c.item_at(Pos2::new(200.0, 0.0), 6.0), Some(stroke));
    assert_eq!(c.item_at(Pos2::new(200.0, 100.0), 6.0), None);
}

#[test]
fn undo_in_a_card_does_not_reach_another_canvas() {
    let (a, b) = (text_board("A", 100.0), text_board("B", 100.0));
    let mut d = TestApp::with_files(&[("a.board", &a), ("b.board", &b)]);
    open_with_select(&mut d, "a.board");
    start_typing(&mut d, ON_CARD);
    d.type_text("HIDDEN");
    d.press(Modifiers::NONE, Key::Escape);
    // Both cards have the same id.
    open_with_select(&mut d, "b.board");
    start_typing(&mut d, ON_CARD);
    d.press(CTRL, Key::Z);
    d.press(Modifiers::NONE, Key::Escape);
    assert_eq!(card_text(&d), "B");
}

#[test]
fn canvas_switched_while_typing_leaves_the_next_card_usable() {
    let mut d = canvas_with_select(&[]);
    start_typing(&mut d, (600.0, 300.0));
    d.type_text("one");
    d.press(CTRL_SHIFT, Key::N);
    assert!(d.read_file("Untitled map.board").contains("one"));
    d.press(Modifiers::NONE, Key::V);
    start_typing(&mut d, (600.0, 300.0));
    d.type_text("two");
    d.press(Modifiers::NONE, Key::Escape);
    assert_eq!(card_text(&d), "two");
    assert_eq!(d.canvas_view().editing, None);
}

#[test]
fn leaving_with_an_empty_card_open_saves_no_card() {
    let mut d = canvas_with_select(&[]);
    draw_a_stroke(&mut d);
    start_typing(&mut d, (600.0, 300.0));
    // The autosave of the stroke runs while the empty card is open.
    d.wait_autosave();
    d.press(CTRL, Key::N);
    assert_eq!(d.app().open_rel_name(), Some("Untitled.md"));
    let on_disk = Canvas::parse(&d.read_file("Untitled map.board")).unwrap();
    assert_eq!((on_disk.nodes.len(), on_disk.strokes.len()), (0, 1));
}

#[test]
fn opening_a_card_without_typing_changes_nothing() {
    let raw = text_board("Short", 100.0);
    let mut d = TestApp::with_files(&[("a.board", &raw)]);
    open_with_select(&mut d, "a.board");
    start_typing(&mut d, ON_CARD);
    d.press(Modifiers::NONE, Key::Escape);
    d.wait_autosave();
    assert_eq!(d.read_file("a.board"), raw);
    // No undo step either: Ctrl+Z goes straight to the stroke.
    draw_a_stroke(&mut d);
    start_typing(&mut d, ON_CARD);
    d.press(Modifiers::NONE, Key::Escape);
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 0);
}

#[test]
fn empty_card_is_not_an_undo_step() {
    let mut d = canvas_with_select(&[]);
    draw_a_stroke(&mut d);
    start_typing(&mut d, (600.0, 300.0));
    d.press(Modifiers::NONE, Key::Escape);
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 0);
    d.press(CTRL, Key::Y);
    assert_eq!((strokes(&d), nodes(&d)), (1, 0));
}

#[test]
fn one_edit_is_one_undo_step() {
    let raw = text_board("A", 100.0);
    let mut d = TestApp::with_files(&[("a.board", &raw)]);
    open_with_select(&mut d, "a.board");
    start_typing(&mut d, ON_CARD);
    d.type_text(" one");
    d.type_text(" two");
    d.press(Modifiers::NONE, Key::Escape);
    assert_eq!(card_text(&d), "A one two");
    d.press(CTRL, Key::Z);
    assert_eq!(card_text(&d), "A");
    d.press(CTRL, Key::Y);
    assert_eq!(card_text(&d), "A one two");
}

#[test]
fn emptied_card_comes_back_with_undo() {
    let raw = text_board("Important", 100.0);
    let mut d = TestApp::with_files(&[("a.board", &raw)]);
    open_with_select(&mut d, "a.board");
    start_typing(&mut d, ON_CARD);
    d.press(CTRL, Key::A);
    d.press(Modifiers::NONE, Key::Backspace);
    d.press(Modifiers::NONE, Key::Escape);
    assert_eq!(nodes(&d), 0);
    d.press(CTRL, Key::Z);
    assert_eq!(card_text(&d), "Important");
}

#[test]
fn card_height_does_not_depend_on_zoom() {
    let mut heights = vec![];
    for zoom in [1.0, 0.3, 1.7] {
        let mut d = canvas_with_select(&[]);
        if let OpenDoc::Canvas(v) = &mut d.h.state_mut().open {
            v.camera.zoom = zoom;
        }
        start_typing(&mut d, (600.0, 300.0));
        d.type_text(&"one more long line ".repeat(20));
        d.press(Modifiers::NONE, Key::Escape);
        heights.push(d.canvas_view().canvas.nodes[0].height);
    }
    assert!(heights[0] > 100.0, "{heights:?}");
    assert!(heights.iter().all(|h| *h == heights[0]), "{heights:?}");
}

#[test]
fn click_elsewhere_ends_typing() {
    let mut d = canvas_with_select(&[]);
    start_typing(&mut d, (600.0, 300.0));
    d.type_text("x");
    d.click_at((1000.0, 650.0));
    d.h.run_steps(2);
    assert_eq!(d.canvas_view().editing, None);
    assert_eq!(nodes(&d), 1);
}

#[test]
fn stroke_under_the_double_click_counts_as_empty_space() {
    let mut d = canvas_with_select(&[]);
    draw_a_stroke(&mut d);
    start_typing(&mut d, (550.0, 700.0));
    d.type_text("tag");
    d.press(Modifiers::NONE, Key::Escape);
    assert_eq!(card_text(&d), "tag");
}

#[test]
fn outside_change_while_typing_ends_editing_and_keeps_both_texts() {
    let mut d = TestApp::with_files(&[("a.board", &text_board("A", 100.0))]);
    open_with_select(&mut d, "a.board");
    start_typing(&mut d, ON_CARD);
    d.type_text("MINE");
    std::fs::write(d.dir.path().join("a.board"), text_board("THEIRS", 100.0)).unwrap();
    assert!(d.h.state_mut().save_open());
    d.h.run_steps(3);
    assert_eq!(d.canvas_view().editing, None);
    assert_eq!(card_text(&d), "THEIRS");
    assert!(d.read_file("a (conflict).board").contains("MINE"));
    start_typing(&mut d, ON_CARD);
    d.press(CTRL, Key::Z);
    d.press(Modifiers::NONE, Key::Escape);
    assert_eq!(card_text(&d), "THEIRS");
}

#[test]
fn note_dropped_with_a_pen_lift_is_centered_and_draws_nothing() {
    let mut d = TestApp::with_files(&[("Main.md", "# Idea")]);
    d.press(CTRL_SHIFT, Key::N);
    let from = d.h.get_by_label("Main").rect().center();
    let to = Pos2::new(700.0, 400.0);
    d.h.event(Event::PointerMoved(from));
    d.pointer_button(from, true);
    d.h.event(Event::PointerMoved(from.lerp(to, 0.5)));
    d.h.event(Event::PointerMoved(to));
    d.h.run_steps(1);
    // A real pen sends PointerGone in the frame of the release.
    let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
    let release = Event::PointerButton { pos: to, button, pressed: false, modifiers };
    d.h.input_mut().events.extend([release, Event::PointerGone]);
    d.h.run_steps(2);
    assert_eq!((nodes(&d), strokes(&d)), (1, 0));
    assert_eq!(d.canvas_view().tool, Tool::Pen);
    let center = d.canvas_view().canvas.nodes[0].rect().center();
    assert!(center.x.abs() < 45.0 && center.y.abs() < 45.0, "{center:?}");
    d.press(CTRL, Key::Z);
    assert_eq!(nodes(&d), 0);
}

#[test]
fn canvas_cannot_be_dropped_on_itself() {
    let mut d = canvas_with_select(&[]);
    let p = d.h.get_by_label("Untitled map").rect().center();
    d.drag((p.x, p.y), (700.0, 400.0));
    assert_eq!(nodes(&d), 0);
}

#[test]
fn preview_of_a_huge_note_is_cheap() {
    // Every visible note card asks for its preview in every frame.
    let text = "word **bold** ".repeat(1_500_000);
    let start = Instant::now();
    let preview = plain_preview(&text, 200);
    assert!(start.elapsed() < Duration::from_millis(200), "{:?}", start.elapsed());
    assert_eq!(preview.chars().count(), 200);
}

#[test]
fn quick_clicks_at_two_places_are_not_a_double_click() {
    // egui counts clicks by time only, wherever they were.
    let mut d = canvas_with_select(&[]);
    d.click_at((600.0, 300.0));
    d.click_at((1000.0, 650.0));
    d.h.run_steps(2);
    assert_eq!((d.canvas_view().editing, nodes(&d)), (None, 0));
    // Two slow clicks at one place are not a double click either.
    d.h.run_steps(60);
    d.click_at((600.0, 300.0));
    d.h.run_steps(60);
    d.click_at((600.0, 300.0));
    assert_eq!(d.canvas_view().editing, None);
}

#[test]
fn abandoned_new_card_does_not_rewrite_the_file() {
    let raw = "{ \"version\": 1 }\n";
    let mut d = TestApp::with_files(&[("a.board", raw)]);
    open_with_select(&mut d, "a.board");
    start_typing(&mut d, (600.0, 300.0));
    d.press(Modifiers::NONE, Key::Escape);
    d.wait_autosave();
    assert_eq!(nodes(&d), 0);
    assert_eq!(d.read_file("a.board"), raw);
}

use crate::common::{CTRL, TestApp};
use dungeon::core::canvas::{Canvas, MIN_CARD, NodeContent};
use dungeon::ui::app::{Action, OpenDoc};
use dungeon::ui::canvas_view::Tool;
use dungeon::ui::theme;
use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, Shape, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable as _;

const NONE: Modifiers = Modifiers::NONE;
const MAP: Rect = Rect::from_min_max(pos2(260.0, 56.0), pos2(1200.0, 800.0));
const LONG: &str = "What happens when the café opens? Who has the key of the smith, why is the wizard \
    silent, where does the light under the town come from?";

fn note() -> NodeContent {
    NodeContent::File { file: "Home.md".into() }
}

fn text(s: &str) -> NodeContent {
    NodeContent::Text { text: s.into() }
}

/// A map with these cards, the select tool in hand and the first card selected.
fn map(contents: &[(f32, f32, f32, f32, NodeContent)]) -> TestApp {
    let mut c = Canvas::default();
    for (x, y, w, h, content) in contents {
        c.add_node(pos2(*x, *y), vec2(*w, *h), content.clone());
    }
    let mut d = TestApp::with_files(&[("Home.md", "home"), ("h.board", &c.to_json())]);
    d.h.state_mut().apply(Action::Open("h.board".into()));
    d.h.run_steps(5);
    d.press(NONE, Key::V);
    select(&mut d, &[0]);
    d
}

fn select(d: &mut TestApp, cards: &[usize]) {
    let OpenDoc::Canvas(v) = &mut d.h.state_mut().open else { panic!("no map") };
    v.selection = cards.iter().map(|i| v.canvas.nodes[*i].id).collect();
    d.h.run_steps(2);
}

fn zoom(d: &mut TestApp, zoom: f32) {
    let OpenDoc::Canvas(v) = &mut d.h.state_mut().open else { panic!("no map") };
    v.camera.zoom = zoom;
    d.h.run_steps(2);
}

/// Position and size of a card on the map.
fn card(d: &TestApp, i: usize) -> Rect {
    d.canvas_view().canvas.nodes[i].rect()
}

fn corner(d: &TestApp, i: usize) -> Pos2 {
    d.canvas_view().camera.rect_to_screen(card(d, i), MAP).right_bottom()
}

fn pull(d: &mut TestApp, by: Vec2) {
    let from = corner(d, 0);
    let to = from + by;
    d.drag((from.x, from.y), (to.x, to.y));
}

fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).abs().max_elem() < 0.6
}

/// The handle is the only circle in the accent color on the map.
fn handle(d: &TestApp) -> Option<Pos2> {
    let mut circles = d.h.output().shapes.iter().filter_map(|s| match &s.shape {
        Shape::Circle(c) if c.fill == theme::ACCENT => Some(c.center),
        _ => None,
    });
    circles.next()
}

#[test]
fn core_keeps_the_corner_and_a_least_size() {
    let mut c = Canvas::default();
    let id = c.add_node(pos2(10.0, 20.0), vec2(240.0, 100.0), note());
    c.resize(id, vec2(300.0, 90.0));
    assert_eq!(c.nodes[0].rect(), Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 90.0)));
    for size in [vec2(-50.0, -50.0), Vec2::ZERO, vec2(f32::NAN, 10.0)] {
        c.resize(id, size);
        assert_eq!(c.nodes[0].rect(), Rect::from_min_size(pos2(10.0, 20.0), MIN_CARD), "{size:?}");
    }
    // An id that is gone changes nothing.
    c.resize(99, vec2(500.0, 500.0));
    assert_eq!(c.nodes.len(), 1);
}

#[test]
fn note_card_follows_its_corner() {
    let mut d = map(&[(-200.0, -200.0, 240.0, 100.0, note())]);
    pull(&mut d, vec2(60.0, 40.0));
    let r = card(&d, 0);
    assert!(near(r.size(), vec2(300.0, 140.0)), "{r:?}");
    assert_eq!(r.min, pos2(-200.0, -200.0));
    pull(&mut d, vec2(-100.0, 20.0));
    assert!(near(card(&d, 0).size(), vec2(200.0, 160.0)), "{:?}", card(&d, 0));
    assert_eq!(d.canvas_view().selection.len(), 1);
    d.wait_autosave();
    let saved = Canvas::parse(&d.read_file("h.board")).unwrap();
    assert_eq!(saved.nodes[0].rect(), card(&d, 0));
    // Each pull is one step back.
    d.press(CTRL, Key::Z);
    assert!(near(card(&d, 0).size(), vec2(300.0, 140.0)));
    d.press(CTRL, Key::Z);
    assert_eq!(card(&d, 0).size(), vec2(240.0, 100.0));
    d.press(CTRL, Key::Y);
    assert!(near(card(&d, 0).size(), vec2(300.0, 140.0)));
}

/// Pressed a little beside the corner, the card must not jump there first.
#[test]
fn corner_does_not_jump_to_the_pointer() {
    let mut d = map(&[(-200.0, -200.0, 240.0, 100.0, note())]);
    for off in [vec2(9.0, 5.0), vec2(-9.0, -5.0)] {
        let before = card(&d, 0).size();
        let from = corner(&d, 0) + off;
        d.drag((from.x, from.y), (from.x + 40.0, from.y));
        assert!(near(card(&d, 0).size(), before + vec2(40.0, 0.0)), "{off:?} {:?}", card(&d, 0));
    }
}

#[test]
fn text_card_is_as_high_as_its_text() {
    let mut d = map(&[(-200.0, -300.0, 240.0, 120.0, text(LONG))]);
    pull(&mut d, vec2(-100.0, 0.0));
    let narrow = card(&d, 0);
    assert!((narrow.width() - 140.0).abs() < 0.6 && narrow.height() > 150.0, "{narrow:?}");
    // Up and down is not for the hand to choose.
    pull(&mut d, vec2(0.0, 150.0));
    assert_eq!(card(&d, 0).height(), narrow.height());
    pull(&mut d, vec2(360.0, -60.0));
    let wide = card(&d, 0);
    assert!((wide.width() - 500.0).abs() < 0.6 && wide.height() < 90.0, "{wide:?}");
    // Typing measures the same way, so the card does not jump.
    let at = d.canvas_view().camera.rect_to_screen(wide, MAP).center();
    d.double_click((at.x, at.y));
    d.type_text("x");
    d.press(NONE, Key::Backspace);
    assert_eq!(card(&d, 0).height(), wide.height());
    d.press(NONE, Key::Escape);
}

#[test]
fn a_short_text_and_a_far_pull_stop_at_the_least_size() {
    let mut d = map(&[(-200.0, -200.0, 240.0, 48.0, text("Café"))]);
    pull(&mut d, vec2(-230.0, -200.0));
    assert_eq!(card(&d, 0), Rect::from_min_size(pos2(-200.0, -200.0), MIN_CARD));
    let mut d = map(&[(-200.0, -200.0, 240.0, 100.0, note())]);
    // Past the opposite corner.
    pull(&mut d, vec2(-400.0, -250.0));
    assert_eq!(card(&d, 0), Rect::from_min_size(pos2(-200.0, -200.0), MIN_CARD));
}

#[test]
fn zoom_changes_how_far_a_pull_goes_but_not_the_handle() {
    let mut d = map(&[(-100.0, -100.0, 200.0, 100.0, note())]);
    for (z, want) in [(2.0, vec2(230.0, 120.0)), (0.5, vec2(350.0, 200.0))] {
        zoom(&mut d, z);
        assert_eq!(handle(&d), Some(corner(&d, 0)));
        pull(&mut d, vec2(60.0, 40.0));
        assert!(near(card(&d, 0).size(), want), "{z}: {:?}", card(&d, 0));
    }
}

#[test]
fn handle_is_there_for_one_card_only() {
    let mut d =
        map(&[(-300.0, -200.0, 240.0, 100.0, note()), (0.0, -200.0, 240.0, 100.0, text("two"))]);
    assert_eq!(handle(&d), Some(corner(&d, 0)));
    select(&mut d, &[0, 1]);
    assert_eq!(handle(&d), None);
    // The corner now belongs to the card, which moves with the other one.
    let before = card(&d, 0);
    let from = corner(&d, 0) - vec2(4.0, 4.0);
    d.drag((from.x, from.y), (from.x + 50.0, from.y));
    assert_eq!(card(&d, 0).size(), before.size());
    assert!((card(&d, 0).min.x - before.min.x - 50.0).abs() < 0.6);
    select(&mut d, &[]);
    assert_eq!(handle(&d), None);
    // Too small on the screen to have both a handle and something to hold it by.
    select(&mut d, &[0]);
    zoom(&mut d, 0.2);
    assert_eq!(handle(&d), None);
    zoom(&mut d, 1.0);
    assert!(handle(&d).is_some());
    d.press(NONE, Key::P);
    assert_eq!(handle(&d), None);
}

#[test]
fn handle_wins_over_a_card_that_lies_there() {
    let mut d =
        map(&[(-200.0, -200.0, 240.0, 100.0, note()), (30.0, -110.0, 240.0, 100.0, text("top"))]);
    let other = card(&d, 1);
    pull(&mut d, vec2(30.0, 30.0));
    assert!(near(card(&d, 0).size(), vec2(270.0, 130.0)), "{:?}", card(&d, 0));
    assert_eq!(card(&d, 1), other);
}

#[test]
fn a_click_on_the_handle_changes_nothing() {
    let mut d = map(&[(-200.0, -200.0, 240.0, 100.0, note())]);
    let before = d.canvas_view().canvas.clone();
    for off in [vec2(6.0, 6.0), vec2(-5.0, -5.0), vec2(6.0, 6.0)] {
        let at = corner(&d, 0) + off;
        d.click_at((at.x, at.y));
        assert_eq!(d.canvas_view().selection.len(), 1, "{off:?}");
    }
    // A pull that comes back to where it began is no step either.
    let from = corner(&d, 0);
    d.h.event(Event::PointerMoved(from));
    d.pointer_button(from, true);
    d.h.run_steps(1);
    d.h.event(Event::PointerMoved(from + vec2(1.0, 0.0)));
    d.h.run_steps(1);
    d.pointer_button(from, false);
    d.h.run_steps(2);
    assert_eq!(d.canvas_view().canvas, before);
    assert!(!d.canvas_view().can_undo());
}

#[test]
fn a_pen_can_pull_it() {
    let mut d = map(&[(-200.0, -200.0, 240.0, 100.0, note())]);
    let c = corner(&d, 0);
    let path: Vec<(f32, f32, f32)> =
        (0..=8).map(|i| (c.x + i as f32 * 10.0, c.y + i as f32 * 5.0, 0.5)).collect();
    d.pen(&path);
    assert!(near(card(&d, 0).size(), vec2(320.0, 140.0)), "{:?}", card(&d, 0));
    assert!(d.canvas_view().canvas.strokes.is_empty());
}

#[test]
fn a_pull_that_is_broken_off_keeps_what_it_did() {
    for key in [Key::Escape, Key::P] {
        let mut d = map(&[(-200.0, -200.0, 240.0, 100.0, note())]);
        let from = corner(&d, 0);
        d.h.event(Event::PointerMoved(from));
        d.pointer_button(from, true);
        d.h.run_steps(1);
        d.h.event(Event::PointerMoved(from + vec2(50.0, 0.0)));
        d.h.run_steps(2);
        assert!(near(card(&d, 0).size(), vec2(290.0, 100.0)), "{:?}", card(&d, 0));
        // The buttons of the card stay away as long as it is pulled.
        assert!(d.h.query_by_label("Delete").is_none());
        d.press(NONE, key);
        d.h.event(Event::PointerMoved(from + vec2(120.0, 60.0)));
        d.h.run_steps(2);
        d.pointer_button(from + vec2(120.0, 60.0), false);
        d.h.run_steps(2);
        assert!(near(card(&d, 0).size(), vec2(290.0, 100.0)), "{key:?} {:?}", card(&d, 0));
        assert!(d.canvas_view().canvas.strokes.is_empty(), "{key:?}");
        d.press(CTRL, Key::Z);
        assert_eq!(card(&d, 0).size(), vec2(240.0, 100.0), "{key:?}");
    }
}

#[test]
fn no_handle_while_the_text_is_written() {
    let mut d = map(&[(-200.0, -200.0, 240.0, 48.0, text("Café"))]);
    let at = d.canvas_view().camera.rect_to_screen(card(&d, 0), MAP).center();
    d.double_click((at.x, at.y));
    assert!(d.canvas_view().editing.is_some());
    select(&mut d, &[0]);
    assert_eq!(handle(&d), None);
    assert_eq!(d.canvas_view().tool, Tool::Select);
}

//! Strokes must survive a second contact, lost focus, tool keys and document switches.
use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::{Canvas, Ink};
use dungeon::ui::canvas_view::Tool;
use eframe::egui::containers::panel::PanelState;
use eframe::egui::{Event, Id, Key, Modifiers, Pos2, TouchDeviceId, TouchId, TouchPhase};

const BOARD: &str = "Untitled map.board";

fn new_canvas() -> TestApp {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d
}

fn strokes(d: &TestApp) -> usize {
    d.canvas_view().canvas.strokes.len()
}

fn touch(d: &mut TestApp, id: u64, phase: TouchPhase, (x, y): (f32, f32)) {
    let (device_id, id, pos) = (TouchDeviceId(1), TouchId(id), Pos2::new(x, y));
    let force = (phase != TouchPhase::End).then_some(0.5);
    d.h.event(Event::Touch { device_id, id, phase, pos, force });
    d.h.run_steps(1);
}

fn mouse_down_and_move(d: &mut TestApp) {
    d.h.event(Event::PointerMoved(Pos2::new(500.0, 300.0)));
    d.h.run_steps(1);
    d.pointer_button(Pos2::new(500.0, 300.0), true);
    d.h.run_steps(1);
    d.h.event(Event::PointerMoved(Pos2::new(600.0, 300.0)));
    d.h.run_steps(1);
}

fn sidebar_width(d: &TestApp) -> f32 {
    PanelState::load(&d.h.ctx, Id::new("sidebar")).unwrap().rect.width()
}

#[test]
fn second_contact_does_not_touch_the_stroke_or_the_camera() {
    let mut d = new_canvas();
    let camera = d.canvas_view().camera;
    touch(&mut d, 1, TouchPhase::Start, (500.0, 300.0));
    touch(&mut d, 1, TouchPhase::Move, (520.0, 300.0));
    touch(&mut d, 2, TouchPhase::Start, (900.0, 700.0));
    touch(&mut d, 2, TouchPhase::Move, (960.0, 760.0));
    touch(&mut d, 2, TouchPhase::End, (960.0, 760.0));
    assert_eq!(strokes(&d), 0, "the palm must not end the stroke");
    touch(&mut d, 1, TouchPhase::Move, (560.0, 300.0));
    touch(&mut d, 1, TouchPhase::End, (560.0, 300.0));
    assert_eq!(strokes(&d), 1);
    let y: Vec<f32> = d.canvas_view().canvas.strokes[0].points.iter().map(|p| p[1]).collect();
    assert!(y.iter().all(|v| (v - y[0]).abs() < 0.01), "{y:?}");
    assert_eq!(d.canvas_view().camera, camera);
    // A new contact gets a new id and must be able to draw.
    touch(&mut d, 3, TouchPhase::Start, (500.0, 400.0));
    touch(&mut d, 3, TouchPhase::Move, (560.0, 400.0));
    touch(&mut d, 3, TouchPhase::End, (560.0, 400.0));
    assert_eq!(strokes(&d), 2);
}

#[test]
fn losing_focus_finishes_the_stroke() {
    let mut d = new_canvas();
    touch(&mut d, 1, TouchPhase::Start, (500.0, 300.0));
    touch(&mut d, 1, TouchPhase::Move, (600.0, 300.0));
    d.h.input_mut().focused = false;
    d.h.run_steps(2);
    assert_eq!(strokes(&d), 1);
    d.h.input_mut().focused = true;
    d.h.run_steps(2);
    // The End event of contact 1 never came. Drawing must still work.
    d.pen(&[(500.0, 500.0, 0.5), (600.0, 500.0, 0.5)]);
    assert_eq!(strokes(&d), 2);
    d.wait_autosave();
    assert_eq!(Canvas::parse(&d.read_file(BOARD)).unwrap().strokes.len(), 2);
}

#[test]
fn tool_key_while_drawing_finishes_the_stroke() {
    let mut d = new_canvas();
    mouse_down_and_move(&mut d);
    d.press(Modifiers::NONE, Key::E);
    assert_eq!(strokes(&d), 1);
    d.pointer_button(Pos2::new(600.0, 300.0), false);
    d.h.run_steps(1);
    d.press(Modifiers::NONE, Key::P);
    d.pen(&[(500.0, 500.0, 0.5), (600.0, 500.0, 0.5)]);
    assert_eq!(strokes(&d), 2);
}

#[test]
fn switching_document_while_drawing_keeps_the_stroke() {
    let mut d = new_canvas();
    mouse_down_and_move(&mut d);
    d.press(CTRL, Key::N);
    assert_eq!(d.app().open_rel_name(), Some("Untitled.md"));
    assert_eq!(Canvas::parse(&d.read_file(BOARD)).unwrap().strokes.len(), 1);
}

#[test]
fn autosave_does_not_split_the_active_stroke() {
    let mut d = new_canvas();
    d.pen(&[(500.0, 500.0, 0.5), (600.0, 500.0, 0.5)]);
    mouse_down_and_move(&mut d);
    d.wait_autosave();
    assert_eq!(strokes(&d), 1);
    d.h.event(Event::PointerMoved(Pos2::new(700.0, 300.0)));
    d.h.run_steps(1);
    d.pointer_button(Pos2::new(700.0, 300.0), false);
    d.h.run_steps(1);
    assert_eq!(strokes(&d), 2);
}

#[test]
fn ctrl_with_a_letter_or_digit_is_not_a_canvas_shortcut() {
    let mut d = new_canvas();
    d.press(CTRL, Key::A);
    d.press(CTRL, Key::Num2);
    assert_eq!(d.canvas_view().tool, Tool::Pen);
    assert_eq!(d.canvas_view().ink, Ink::White);
}

#[test]
fn sidebar_starts_wide_and_can_be_resized() {
    let mut d = TestApp::with_files(&[("a.md", "x")]);
    d.h.run_steps(20);
    let before = sidebar_width(&d);
    assert!(before >= 210.0, "{before}");
    d.drag((before - 1.0, 500.0), (before + 79.0, 500.0));
    d.h.run_steps(10);
    assert!(sidebar_width(&d) >= before + 60.0, "{}", sidebar_width(&d));
}

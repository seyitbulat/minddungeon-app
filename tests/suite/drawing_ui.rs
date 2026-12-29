use crate::common::{CTRL_SHIFT, TestApp};
use dungeon::core::canvas::{Canvas, Ink};
use eframe::egui::{Key, Modifiers};

fn new_canvas() -> TestApp {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d
}

#[test]
fn pen_draws_one_stroke_with_pressure_and_saves() {
    let mut d = new_canvas();
    d.pen(&[(500.0, 300.0, 0.2), (560.0, 340.0, 0.6), (620.0, 300.0, 0.9)]);
    let c = &d.canvas_view().canvas;
    assert_eq!(c.strokes.len(), 1);
    let pressure: Vec<f32> = c.strokes[0].points.iter().map(|p| p[2]).collect();
    assert_eq!(pressure, [0.2, 0.6, 0.9]);
    d.wait_autosave();
    let on_disk = Canvas::parse(&d.read_file("Untitled map.board")).unwrap();
    assert_eq!(on_disk.strokes.len(), 1);
}

#[test]
fn mouse_draws_too() {
    let mut d = new_canvas();
    d.drag((500.0, 300.0), (700.0, 300.0));
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
}

#[test]
fn gesture_from_sidebar_does_not_draw() {
    let mut d = new_canvas();
    d.pen(&[(60.0, 300.0, 0.5), (600.0, 300.0, 0.5)]);
    assert!(d.canvas_view().canvas.strokes.is_empty());
}

#[test]
fn color_shortcut_applies_to_new_stroke() {
    let mut d = new_canvas();
    d.press(Modifiers::NONE, Key::Num2);
    d.pen(&[(500.0, 300.0, 0.5), (600.0, 300.0, 0.5)]);
    assert_eq!(d.canvas_view().canvas.strokes[0].ink, Ink::Red);
}

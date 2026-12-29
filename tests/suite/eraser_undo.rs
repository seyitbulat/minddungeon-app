use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::Canvas;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};

fn strokes(d: &TestApp) -> usize {
    d.canvas_view().canvas.strokes.len()
}

fn move_to(d: &mut TestApp, x: f32, y: f32) {
    d.h.event(Event::PointerMoved(Pos2::new(x, y)));
    d.h.run_steps(1);
}

fn button(d: &mut TestApp, x: f32, y: f32, pressed: bool) {
    d.pointer_button(Pos2::new(x, y), pressed);
    d.h.run_steps(1);
}

/// The harness runs one frame per queued event, so events that share a frame go in directly.
fn same_frame(d: &mut TestApp, events: &[Event]) {
    d.h.input_mut().events.extend_from_slice(events);
    d.h.step();
}

fn primary(x: f32, y: f32, pressed: bool) -> Event {
    let (pos, button) = (Pos2::new(x, y), PointerButton::Primary);
    Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
}

/// Vertical strokes at x = 500 and x = 600.
fn two_strokes() -> TestApp {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d.pen(&[(500.0, 300.0, 0.5), (500.0, 500.0, 0.5)]);
    d.pen(&[(600.0, 300.0, 0.5), (600.0, 500.0, 0.5)]);
    d
}

#[test]
fn ctrl_z_and_ctrl_y() {
    let mut d = two_strokes();
    d.press(CTRL, Key::Z);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
    d.press(CTRL, Key::Z);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 0);
    d.press(CTRL, Key::Y);
    d.press(CTRL_SHIFT, Key::Z);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 2);
}

#[test]
fn one_eraser_gesture_undoes_in_one_step() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    d.drag((450.0, 400.0), (650.0, 400.0));
    assert_eq!(d.canvas_view().canvas.strokes.len(), 0);
    d.press(CTRL, Key::Z);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 2);
}

#[test]
fn eraser_works_with_pen_and_ignores_empty_space() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    d.pen(&[(800.0, 300.0, 0.5), (800.0, 500.0, 0.5)]);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 2);
    d.pen(&[(490.0, 400.0, 0.5), (500.0, 400.0, 0.5), (510.0, 400.0, 0.5)]);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
}

#[test]
fn undo_does_not_bring_back_strokes_from_before_an_outside_change() {
    let mut d = two_strokes();
    d.wait_autosave();
    let theirs = r#"{"version":1}"#;
    std::fs::write(d.dir.path().join("Untitled map.board"), theirs).unwrap();
    assert!(d.h.state_mut().save_open());
    d.h.run_steps(2);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 0);
    d.press(CTRL, Key::Z);
    d.wait_autosave();
    assert_eq!(d.canvas_view().canvas.strokes.len(), 0);
    assert_eq!(d.read_file("Untitled map.board"), theirs);
}

#[test]
fn fast_swipe_erases_what_lies_between_two_frames() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 450.0, 400.0);
    button(&mut d, 450.0, 400.0, true);
    move_to(&mut d, 550.0, 400.0);
    assert_eq!(strokes(&d), 1);
    // The last move and the release arrive in the same frame.
    let end = Event::PointerMoved(Pos2::new(650.0, 400.0));
    same_frame(&mut d, &[end, primary(650.0, 400.0, false)]);
    assert_eq!(strokes(&d), 0);
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 2);
}

#[test]
fn tap_within_one_frame_erases() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 500.0, 400.0);
    same_frame(&mut d, &[primary(500.0, 400.0, true), primary(500.0, 400.0, false)]);
    assert_eq!(strokes(&d), 1);
}

#[test]
fn undo_while_erasing_ends_the_gesture() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 490.0, 400.0);
    button(&mut d, 490.0, 400.0, true);
    move_to(&mut d, 500.0, 400.0);
    assert_eq!(strokes(&d), 1);
    // The eraser rests on the stroke that comes back: it must stay.
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 2);
    move_to(&mut d, 600.0, 400.0);
    button(&mut d, 600.0, 400.0, false);
    assert_eq!(strokes(&d), 2);
    // A new press erases again, as a step of its own.
    d.drag((590.0, 400.0), (610.0, 400.0));
    assert_eq!(strokes(&d), 1);
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 2);
}

#[test]
fn leaving_the_eraser_mid_gesture_does_not_erase_on_return() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 800.0, 400.0);
    button(&mut d, 800.0, 400.0, true);
    move_to(&mut d, 810.0, 400.0);
    d.press(Modifiers::NONE, Key::V);
    button(&mut d, 810.0, 400.0, false);
    move_to(&mut d, 500.0, 400.0);
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 600.0, 400.0);
    assert_eq!(strokes(&d), 2);
}

#[test]
fn eraser_gesture_from_the_sidebar_erases_nothing() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    d.drag((60.0, 400.0), (700.0, 400.0));
    assert_eq!(strokes(&d), 2);
}

#[test]
fn gesture_that_erases_nothing_is_not_an_undo_step() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    d.drag((800.0, 300.0), (900.0, 500.0));
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 1);
}

#[test]
fn undo_and_redo_are_saved() {
    let mut d = two_strokes();
    d.wait_autosave();
    let on_disk =
        |d: &TestApp| Canvas::parse(&d.read_file("Untitled map.board")).unwrap().strokes.len();
    d.press(CTRL, Key::Z);
    d.wait_autosave();
    assert_eq!(on_disk(&d), 1);
    d.press(CTRL, Key::Y);
    d.wait_autosave();
    assert_eq!(on_disk(&d), 2);
}

#[test]
fn lifting_the_pen_quickly_still_erases_the_last_bit() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 450.0, 400.0);
    button(&mut d, 450.0, 400.0, true);
    // A real pen sends PointerGone together with the release.
    let end = Event::PointerMoved(Pos2::new(650.0, 400.0));
    same_frame(&mut d, &[end, primary(650.0, 400.0, false), Event::PointerGone]);
    assert_eq!(strokes(&d), 0);
}

#[test]
fn every_pen_sample_of_a_frame_counts() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 450.0, 400.0);
    button(&mut d, 450.0, 400.0, true);
    // Over the first stroke and back again within one frame.
    let there = Event::PointerMoved(Pos2::new(510.0, 400.0));
    let back = Event::PointerMoved(Pos2::new(450.0, 400.0));
    same_frame(&mut d, &[there, back]);
    assert_eq!(strokes(&d), 1);
}

#[test]
fn press_that_was_drawing_does_not_erase() {
    let mut d = two_strokes();
    move_to(&mut d, 700.0, 400.0);
    button(&mut d, 700.0, 400.0, true);
    move_to(&mut d, 800.0, 400.0);
    d.press(Modifiers::NONE, Key::E);
    assert_eq!(strokes(&d), 3);
    move_to(&mut d, 450.0, 400.0);
    button(&mut d, 450.0, 400.0, false);
    assert_eq!(strokes(&d), 3);
    d.drag((450.0, 400.0), (550.0, 400.0));
    assert_eq!(strokes(&d), 2);
}

#[test]
fn eraser_press_lost_with_the_focus_does_not_erase_on_return() {
    let mut d = two_strokes();
    d.press(Modifiers::NONE, Key::E);
    move_to(&mut d, 800.0, 400.0);
    button(&mut d, 800.0, 400.0, true);
    d.h.input_mut().focused = false;
    d.h.run_steps(2);
    d.h.input_mut().focused = true;
    d.h.run_steps(1);
    move_to(&mut d, 450.0, 400.0);
    assert_eq!(strokes(&d), 2);
}

#[test]
fn undo_while_drawing_takes_back_only_the_active_stroke() {
    let mut d = two_strokes();
    move_to(&mut d, 700.0, 400.0);
    button(&mut d, 700.0, 400.0, true);
    move_to(&mut d, 800.0, 400.0);
    d.press(CTRL, Key::Z);
    assert_eq!(strokes(&d), 2);
    move_to(&mut d, 850.0, 400.0);
    button(&mut d, 850.0, 400.0, false);
    assert_eq!(strokes(&d), 2);
    d.press(CTRL, Key::Y);
    assert_eq!(strokes(&d), 3);
}

#[test]
fn short_press_that_drew_does_not_erase_on_release() {
    let mut d = two_strokes();
    move_to(&mut d, 700.0, 400.0);
    button(&mut d, 700.0, 400.0, true);
    d.press(Modifiers::NONE, Key::E);
    assert_eq!(strokes(&d), 3);
    button(&mut d, 700.0, 400.0, false);
    assert_eq!(strokes(&d), 3);
    d.click_at((700.0, 400.0));
    assert_eq!(strokes(&d), 2);
}

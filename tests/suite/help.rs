use crate::common::{CTRL, CTRL_SHIFT, TestApp, launch};
use dungeon::ui::app::Action;
use dungeon::ui::settings::Settings;
use eframe::egui::{Key, Modifiers, Pos2};
use egui_kittest::kittest::Queryable as _;

const NONE: Modifiers = Modifiers::NONE;
const HINT: &str = "Ctrl+N new note   ·   Ctrl+Shift+N new map   ·   F1 shortcuts";

fn files(d: &TestApp) -> usize {
    std::fs::read_dir(d.dir.path()).unwrap().count()
}

#[test]
fn f1_shows_the_shortcuts_and_hides_them_again() {
    let mut d = TestApp::with_files(&[("a.md", "")]);
    d.press(NONE, Key::F1);
    assert!(d.app().help);
    for text in [
        "Shortcuts",
        "General",
        "Note",
        "Map",
        "Search in notes",
        "Right click on the left",
        "Drag a note from the left",
    ] {
        d.h.get_by_label(text);
    }
    d.press(NONE, Key::F1);
    assert!(!d.app().help);
    d.press(NONE, Key::F1);
    d.press(NONE, Key::Escape);
    assert!(!d.app().help);
    assert!(d.h.query_by_label("Shortcuts").is_none());
}

#[test]
fn it_works_before_a_folder_is_chosen() {
    let mut h = launch(Settings::default());
    h.key_press(Key::F1);
    h.run_steps(2);
    h.get_by_label("Shortcuts");
}

#[test]
fn other_shortcuts_wait_and_the_cursor_comes_back() {
    let mut d = TestApp::with_files(&[("a.md", "")]);
    d.h.state_mut().apply(Action::Open("a.md".into()));
    d.h.run_steps(3);
    d.type_text("one ");
    d.press(NONE, Key::F1);
    d.press(CTRL, Key::N);
    d.press(CTRL, Key::P);
    d.press(NONE, Key::F2);
    assert!(d.app().help && d.app().palette.is_none() && d.app().dialog.is_none());
    assert_eq!(files(&d), 1);
    d.press(NONE, Key::Escape);
    d.h.run_steps(2);
    d.type_text("two");
    d.wait_autosave();
    assert_eq!(d.read_file("a.md"), "one two");
}

#[test]
fn it_does_not_open_over_another_dialog() {
    let mut d = TestApp::with_files(&[("a.md", "")]);
    d.press(CTRL, Key::P);
    d.press(NONE, Key::F1);
    assert!(!d.app().help && d.app().palette.is_some());
}

#[test]
fn drawing_and_selection_are_safe_behind_it() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d.pointer_button(Pos2::new(500.0, 300.0), false);
    d.h.event(eframe::egui::Event::PointerMoved(Pos2::new(500.0, 300.0)));
    d.pointer_button(Pos2::new(500.0, 300.0), true);
    d.h.event(eframe::egui::Event::PointerMoved(Pos2::new(600.0, 300.0)));
    d.h.run_steps(1);
    d.press(NONE, Key::F1);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
    d.pointer_button(Pos2::new(600.0, 300.0), false);
    d.h.run_steps(1);
    d.press(NONE, Key::F1);
    d.press(NONE, Key::V);
    d.click_at((550.0, 300.0));
    assert_eq!(d.canvas_view().selection.len(), 1);
    d.press(NONE, Key::F1);
    d.press(NONE, Key::Delete);
    d.press(NONE, Key::E);
    d.press(NONE, Key::Escape);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
    assert_eq!(d.canvas_view().selection.len(), 1);
}

#[test]
fn eraser_held_down_stops_when_it_opens() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d.pen(&[(600.0, 300.0, 0.5), (600.0, 500.0, 0.5)]);
    d.press(NONE, Key::E);
    let at = |x: f32| Pos2::new(x, 400.0);
    d.h.event(eframe::egui::Event::PointerMoved(at(500.0)));
    d.pointer_button(at(500.0), true);
    d.h.event(eframe::egui::Event::PointerMoved(at(520.0)));
    d.h.run_steps(1);
    d.press(NONE, Key::F1);
    d.h.event(eframe::egui::Event::PointerMoved(at(700.0)));
    d.pointer_button(at(700.0), false);
    d.h.run_steps(2);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
}

#[test]
fn hint_is_shown_only_while_nothing_is_open() {
    let mut d = TestApp::with_files(&[]);
    d.h.get_by_label(HINT);
    d.press(CTRL, Key::N);
    d.h.run_steps(2);
    assert!(d.h.query_by_label(HINT).is_none());
}

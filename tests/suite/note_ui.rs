use crate::common::{CTRL, TestApp, launch};
use dungeon::ui::app::OpenDoc;
use eframe::egui::Key;
use egui_kittest::kittest::Queryable as _;

#[test]
fn ctrl_n_opens_ready_note_and_autosaves() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL, Key::N);
    d.type_text("Éclair eaten");
    assert_eq!(d.read_file("Untitled.md"), "");
    d.wait_autosave();
    assert_eq!(d.read_file("Untitled.md"), "Éclair eaten");
}

#[test]
fn switching_notes_saves_immediately() {
    let mut d = TestApp::with_files(&[("Café.md", "old")]);
    d.press(CTRL, Key::N);
    d.type_text("new");
    d.h.get_by_label("Café").click();
    d.h.run_steps(3);
    assert_eq!(d.read_file("Untitled.md"), "new");
    assert_eq!(d.app().open_rel_name(), Some("Café.md"));
}

#[test]
fn last_open_note_is_restored() {
    let mut d = TestApp::with_files(&[("a.md", "A"), ("b.md", "B")]);
    d.h.get_by_label("b").click();
    d.h.run_steps(3);
    let h = launch(d.app().settings.clone());
    assert_eq!(h.state().open_rel_name(), Some("b.md"));
}

#[test]
fn unreadable_file_keeps_current_doc_open() {
    let mut d = TestApp::with_files(&[("a.md", "A")]);
    std::fs::write(d.dir.path().join("broken.md"), [0xFE, 0xFF]).unwrap();
    d.h.get_by_label("a").click();
    d.h.run_steps(3);
    d.press(CTRL, Key::N);
    d.h.get_by_label("broken").click();
    d.h.run_steps(3);
    assert_eq!(d.app().open_rel_name(), Some("Untitled.md"));
    assert!(matches!(d.app().open, OpenDoc::Note(_)));
    assert!(d.app().status.is_some());
}

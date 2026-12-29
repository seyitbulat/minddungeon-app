//! Text must survive failed saves, broken files and outside changes.
use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::Canvas;
use dungeon::core::index::Index;
use dungeon::core::vault::Vault;
use dungeon::ui::app::{Action, OpenDoc};
use eframe::egui::{Key, ViewportCommand, ViewportEvent, ViewportId};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;

const BOARD: &str = "Untitled map.board";

fn open(d: &mut TestApp, rel: &str) {
    d.h.state_mut().apply(Action::Open(rel.into()));
    d.h.run_steps(3);
}

fn note_text(d: &TestApp) -> &str {
    match &d.app().open {
        OpenDoc::Note(n) => &n.doc.text,
        _ => panic!("the open doc is not a note"),
    }
}

fn status(d: &TestApp) -> &str {
    d.app().status.as_deref().unwrap_or("")
}

fn canvas_with_one_saved_stroke() -> TestApp {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d.pen(&[(500.0, 300.0, 0.5), (600.0, 300.0, 0.5)]);
    d.wait_autosave();
    d
}

/// A folder in place of the temp file makes every write of `a.md` fail.
fn block_saving(d: &TestApp) {
    fs::create_dir(d.dir.path().join(".a.md.tmp")).unwrap();
}

/// Presses the window's X. Returns whether the app refused to close.
fn close_is_refused(d: &mut TestApp) -> bool {
    let root = d.h.input_mut().viewports.get_mut(&ViewportId::ROOT).unwrap();
    root.events.push(ViewportEvent::Close);
    d.h.step();
    d.h.output().viewport_output[&ViewportId::ROOT].commands.contains(&ViewportCommand::CancelClose)
}

#[test]
fn board_broken_outside_while_drawing_is_not_overwritten() {
    let mut d = canvas_with_one_saved_stroke();
    d.pen(&[(500.0, 400.0, 0.5), (600.0, 400.0, 0.5)]);
    fs::write(d.dir.path().join(BOARD), "<<<<<<< HEAD").unwrap();
    d.h.run_steps(300);
    assert_eq!(d.read_file(BOARD), "<<<<<<< HEAD");
    let mine = Canvas::parse(&d.read_file("Untitled map (conflict).board")).unwrap();
    assert_eq!(mine.strokes.len(), 2);
    assert!(matches!(d.app().open, OpenDoc::None));
    assert!(status(&d).contains("Untitled map (conflict).board"), "{}", status(&d));
}

#[test]
fn board_from_newer_version_is_closed_and_untouched() {
    let mut d = canvas_with_one_saved_stroke();
    let newer = r#"{"version":2}"#;
    fs::write(d.dir.path().join(BOARD), newer).unwrap();
    assert!(d.h.state_mut().save_open());
    d.h.run_steps(2);
    assert!(matches!(d.app().open, OpenDoc::None));
    assert!(status(&d).contains("newer version"), "{}", status(&d));
    d.pen(&[(500.0, 400.0, 0.5), (600.0, 400.0, 0.5)]);
    d.wait_autosave();
    assert_eq!(d.read_file(BOARD), newer);
    assert_eq!(fs::read_dir(d.dir.path()).unwrap().count(), 1);
}

#[test]
fn failed_save_refuses_the_first_close_only() {
    let mut d = TestApp::with_files(&[("a.md", "old")]);
    open(&mut d, "a.md");
    d.type_text("NEW");
    block_saving(&d);
    assert!(close_is_refused(&mut d));
    assert!(status(&d).contains("Could not save"), "{}", status(&d));
    assert!(status(&d).contains("Close again"), "{}", status(&d));
    assert!(note_text(&d).contains("NEW"));
    // Retries keep running and must not hide the hint.
    d.h.run_steps(150);
    assert!(status(&d).contains("Close again"), "{}", status(&d));
    assert!(!close_is_refused(&mut d));
}

#[test]
fn successful_save_arms_the_close_warning_again() {
    let mut d = TestApp::with_files(&[("a.md", "old")]);
    open(&mut d, "a.md");
    d.type_text("ONE");
    block_saving(&d);
    assert!(close_is_refused(&mut d));
    fs::remove_dir(d.dir.path().join(".a.md.tmp")).unwrap();
    d.h.run_steps(150);
    assert!(d.read_file("a.md").contains("ONE"));
    d.type_text("TWO");
    block_saving(&d);
    assert!(close_is_refused(&mut d));
}

#[test]
fn closing_after_a_good_save_is_not_refused() {
    let mut d = TestApp::with_files(&[("a.md", "old")]);
    open(&mut d, "a.md");
    d.type_text("NEW");
    assert!(!close_is_refused(&mut d));
    assert!(d.read_file("a.md").contains("NEW"));
}

#[test]
fn note_in_a_renamed_folder_is_still_saved() {
    let mut d = TestApp::with_files(&[("Game/Main.md", "old")]);
    open(&mut d, "Game/Main.md");
    fs::rename(d.dir.path().join("Game"), d.dir.path().join("Game 2")).unwrap();
    d.type_text("NEW");
    d.wait_autosave();
    assert!(d.read_file("Game/Main.md").contains("NEW"));
    assert_eq!(d.read_file("Game 2/Main.md"), "old");
}

#[test]
fn missing_vault_root_is_not_created_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Notes");
    fs::create_dir(&root).unwrap();
    let vault = Vault::open(&root).unwrap();
    fs::remove_dir(&root).unwrap();
    assert!(vault.write("Game/a.md", "x").is_err());
    assert!(!root.exists());
}

#[test]
fn note_that_is_no_longer_text_is_closed_without_loss() {
    let ansi = [0xfe, 0xfd, b'x'];
    for typed in [false, true] {
        let mut d = TestApp::with_files(&[("a.md", "old"), ("b.md", "other")]);
        open(&mut d, "a.md");
        if typed {
            d.type_text("NEW");
        }
        fs::write(d.dir.path().join("a.md"), ansi).unwrap();
        assert!(d.h.state_mut().save_open());
        assert!(matches!(d.app().open, OpenDoc::None));
        assert!(!status(&d).is_empty());
        assert_eq!(fs::read(d.dir.path().join("a.md")).unwrap(), ansi);
        assert_eq!(d.dir.path().join("a (conflict).md").exists(), typed);
        if typed {
            assert!(d.read_file("a (conflict).md").contains("NEW"));
            assert!(status(&d).contains("a (conflict).md"), "{}", status(&d));
        }
        open(&mut d, "b.md");
        assert_eq!(note_text(&d), "other");
    }
}

#[test]
fn locked_file_does_not_trap_an_unchanged_note() {
    let mut d = TestApp::with_files(&[("a.md", "old"), ("b.md", "other")]);
    open(&mut d, "a.md");
    let path = d.dir.path().join("a.md");
    let _lock = fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
    open(&mut d, "b.md");
    assert_eq!(note_text(&d), "other");
}

#[test]
fn undo_does_not_bring_back_text_from_before_an_outside_change() {
    let mut d = TestApp::with_files(&[("a.md", "first")]);
    open(&mut d, "a.md");
    d.type_text("MINE");
    d.wait_autosave();
    fs::write(d.dir.path().join("a.md"), "OBSIDIAN").unwrap();
    d.h.state_mut().save_open();
    d.h.run_steps(5);
    d.press(CTRL, Key::Z);
    d.wait_autosave();
    assert_eq!(d.read_file("a.md"), "OBSIDIAN");
}

#[test]
fn undo_does_not_reach_into_another_vault() {
    let mut d = TestApp::with_files(&[("a.md", "A")]);
    open(&mut d, "a.md");
    d.type_text("HIDDEN");
    d.wait_autosave();
    let other = tempfile::tempdir().unwrap();
    fs::write(other.path().join("a.md"), "B").unwrap();
    d.h.state_mut().apply(Action::OpenVault(other.path().to_owned()));
    open(&mut d, "a.md");
    d.press(CTRL, Key::Z);
    d.wait_autosave();
    assert_eq!(fs::read_to_string(other.path().join("a.md")).unwrap(), "B");
}

#[test]
fn undo_still_works_across_an_autosave() {
    let mut d = TestApp::with_files(&[("a.md", "first")]);
    open(&mut d, "a.md");
    d.h.run_steps(90);
    d.type_text("NEW");
    d.wait_autosave();
    assert!(d.read_file("a.md").contains("NEW"));
    d.press(CTRL, Key::Z);
    assert_eq!(note_text(&d), "first");
}

#[test]
fn conflict_copy_of_an_untitled_note_keeps_its_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    vault.write("Untitled.md", "Idea").unwrap();
    vault.write("Untitled (conflict).md", "Idea").unwrap();
    let mut index = Index::default();
    index.refresh(&vault, &vault.scan().unwrap().entries);
    assert_eq!(index.title("Untitled.md"), "Idea");
    assert_eq!(index.title("Untitled (conflict).md"), "Untitled (conflict)");
}

#[test]
fn conflict_message_survives_a_vault_switch() {
    let mut d = TestApp::with_files(&[("a.md", "old")]);
    open(&mut d, "a.md");
    d.type_text("MINE");
    fs::write(d.dir.path().join("a.md"), "THEIRS").unwrap();
    let other = tempfile::tempdir().unwrap();
    d.h.state_mut().apply(Action::OpenVault(other.path().to_owned()));
    assert!(status(&d).contains("a (conflict).md"), "{}", status(&d));
    // Without news from the save, the old message goes away.
    d.h.state_mut().apply(Action::OpenVault(d.dir.path().to_owned()));
    assert_eq!(d.app().status, None);
}

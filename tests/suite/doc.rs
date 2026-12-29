use dungeon::core::doc::{AutoSave, SyncOutcome, TextDoc};
use dungeon::core::vault::Vault;
use std::fs;

fn temp_vault() -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    (dir, vault)
}

#[test]
fn change_is_saved() {
    let (_dir, vault) = temp_vault();
    vault.write("a.md", "old").unwrap();
    let mut doc = TextDoc::load(&vault, "a.md").unwrap();
    assert!(!doc.is_dirty());
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Unchanged);
    doc.text.push_str(" new");
    assert!(doc.is_dirty());
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Saved);
    assert!(!doc.is_dirty());
    assert_eq!(vault.read("a.md").unwrap(), "old new");
}

#[test]
fn crlf_is_preserved() {
    let (dir, vault) = temp_vault();
    fs::write(dir.path().join("a.md"), "one\r\ntwo\r\n").unwrap();
    let mut doc = TextDoc::load(&vault, "a.md").unwrap();
    assert_eq!(doc.text, "one\ntwo\n");
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Unchanged);
    doc.text.push_str("three\n");
    doc.sync(&vault).unwrap();
    assert_eq!(vault.read("a.md").unwrap(), "one\r\ntwo\r\nthree\r\n");
}

#[test]
fn clean_doc_takes_external_change() {
    let (_dir, vault) = temp_vault();
    vault.write("a.md", "old").unwrap();
    let mut doc = TextDoc::load(&vault, "a.md").unwrap();
    vault.write("a.md", "obsidian wrote").unwrap();
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Reloaded);
    assert_eq!(doc.text, "obsidian wrote");
}

#[test]
fn conflict_loses_no_text() {
    let (dir, vault) = temp_vault();
    fs::create_dir(dir.path().join("Game")).unwrap();
    vault.write("Game/Main.md", "old").unwrap();
    let mut doc = TextDoc::load(&vault, "Game/Main.md").unwrap();
    doc.text = "mine".into();
    vault.write("Game/Main.md", "theirs").unwrap();
    let copy = "Game/Main (conflict).md".to_string();
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Conflict { copy: copy.clone() });
    assert_eq!(vault.read(&copy).unwrap(), "mine");
    assert_eq!(vault.read("Game/Main.md").unwrap(), "theirs");
    assert_eq!(doc.text, "theirs");
    assert!(!doc.is_dirty());
}

#[test]
fn externally_deleted_file() {
    let (dir, vault) = temp_vault();
    vault.write("a.md", "old").unwrap();
    let mut doc = TextDoc::load(&vault, "a.md").unwrap();
    fs::remove_file(dir.path().join("a.md")).unwrap();
    // Without changes, a deleted file is not brought back.
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Unchanged);
    assert!(!dir.path().join("a.md").exists());
    // Unsaved text is not lost.
    doc.text.push('!');
    assert_eq!(doc.sync(&vault).unwrap(), SyncOutcome::Saved);
    assert_eq!(vault.read("a.md").unwrap(), "old!");
}

#[test]
fn autosave_fires_once_after_typing_stops() {
    let mut a = AutoSave::default();
    assert!(!a.due(100.0));
    a.changed(10.0);
    a.changed(10.8);
    assert!(!a.due(11.5));
    assert!(a.due(11.8));
    assert!(!a.due(20.0));
}

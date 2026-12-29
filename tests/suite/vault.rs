use dungeon::core::search::fold_tr;
use dungeon::core::vault::{EntryKind, Vault, folder_of, join_rel, stem_of};
use std::fs;

fn temp_vault() -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    (dir, vault)
}

#[test]
fn missing_folder_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Vault::open(dir.path().join("gone")).is_err());
}

#[test]
fn path_parts() {
    assert_eq!(stem_of("Game/Main idea.md"), "Main idea");
    assert_eq!(stem_of("v1.2 notes.md"), "v1.2 notes");
    assert_eq!(folder_of("Game/Part/Main.md"), "Game/Part");
    assert_eq!(folder_of("Main.md"), "");
    assert_eq!(join_rel("", "Main.md"), "Main.md");
    assert_eq!(join_rel("Game", "Main.md"), "Game/Main.md");
}

#[test]
fn turkish_i_letters_match() {
    assert_eq!(fold_tr("İSTANBUL"), fold_tr("istanbul"));
    assert_eq!(fold_tr("ISPARTA"), fold_tr("ısparta"));
    assert_eq!(fold_tr("ÇĞÖŞÜ"), "çğöşü");
}

#[test]
fn scan_sees_only_notes_and_canvases() {
    let (dir, vault) = temp_vault();
    fs::create_dir_all(dir.path().join("Game/Empty")).unwrap();
    fs::create_dir_all(dir.path().join(".obsidian")).unwrap();
    for f in ["b.md", "Game/Map.board", "Game/EK.MD", "picture.png", ".hidden.md", ".obsidian/x.md"]
    {
        fs::write(dir.path().join(f), "").unwrap();
    }
    let scan = vault.scan().unwrap();
    let found: Vec<_> = scan.entries.iter().map(|e| (e.rel.as_str(), e.kind)).collect();
    assert_eq!(
        found,
        [
            ("b.md", EntryKind::Note),
            ("Game/EK.MD", EntryKind::Note),
            ("Game/Map.board", EntryKind::Canvas),
        ]
    );
    assert_eq!(scan.folders, vec!["Game".to_string(), "Game/Empty".to_string()]);
}

#[test]
fn stamp_changes_with_file() {
    let (_dir, vault) = temp_vault();
    vault.write("a.md", "one").unwrap();
    let before = vault.scan().unwrap().entries[0].stamp;
    assert_eq!(before.len, 3);
    assert_eq!(vault.scan().unwrap().entries[0].stamp, before);
    vault.write("a.md", "one two").unwrap();
    assert_ne!(vault.scan().unwrap().entries[0].stamp, before);
}

#[test]
fn write_replaces_and_leaves_no_temp_file() {
    let (dir, vault) = temp_vault();
    vault.write("a.md", "one").unwrap();
    vault.write("a.md", "two ığüşöç").unwrap();
    assert_eq!(vault.read("a.md").unwrap(), "two ığüşöç");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn non_utf8_file_is_an_error() {
    let (dir, vault) = temp_vault();
    fs::write(dir.path().join("old.md"), [0xFE, 0xFF, 0x00]).unwrap();
    assert!(vault.read("old.md").is_err());
}

#[test]
fn create_never_overwrites() {
    let (_dir, vault) = temp_vault();
    assert_eq!(vault.create("", EntryKind::Note).unwrap(), "Untitled.md");
    vault.write("Untitled.md", "full").unwrap();
    assert_eq!(vault.create("", EntryKind::Note).unwrap(), "Untitled 2.md");
    assert_eq!(vault.create("", EntryKind::Note).unwrap(), "Untitled 3.md");
    assert_eq!(vault.create("", EntryKind::Canvas).unwrap(), "Untitled map.board");
    assert_eq!(vault.read("Untitled.md").unwrap(), "full");
    fs::create_dir(vault.abs("Game")).unwrap();
    assert_eq!(vault.create("Game", EntryKind::Note).unwrap(), "Game/Untitled.md");
    assert_eq!(vault.free_name("Game", "Untitled", "md"), "Game/Untitled 2.md");
}

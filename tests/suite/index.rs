use dungeon::core::index::Index;
use dungeon::core::markdown::plain_preview;
use dungeon::core::vault::Vault;

fn setup(files: &[(&str, &str)]) -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    for (rel, text) in files {
        std::fs::create_dir_all(vault.abs(rel).parent().unwrap()).unwrap();
        vault.write(rel, text).unwrap();
    }
    (dir, vault)
}

#[test]
fn untitled_file_uses_first_line_as_title() {
    let (_d, v) = setup(&[
        ("Untitled 2.md", "\n\n## Dark forest\ntext"),
        ("Untitled.md", ""),
        ("Main.md", "# Other title"),
    ]);
    let entries = v.scan().unwrap().entries;
    let mut index = Index::default();
    index.refresh(&v, &entries);
    assert_eq!(index.title("Untitled 2.md"), "Dark forest");
    assert_eq!(index.title("Untitled.md"), "Untitled");
    assert_eq!(index.title("Main.md"), "Main");
}

#[test]
fn reading_can_be_done_in_steps() {
    let (_d, v) = setup(&[("a.md", "one"), ("b.md", "two"), ("c.md", "three")]);
    let entries = v.scan().unwrap().entries;
    let mut index = Index::default();
    index.sync(&entries);
    assert!(index.is_pending());
    assert_eq!(index.work(&v, 2), 2);
    assert_eq!(index.work(&v, 2), 1);
    assert!(!index.is_pending());
    assert_eq!(index.text("a.md"), "one");
    // The old text of a changed file stays until the new one is read.
    v.write("a.md", "one one").unwrap();
    index.sync(&v.scan().unwrap().entries);
    assert_eq!(index.text("a.md"), "one");
    index.work(&v, 10);
    assert_eq!(index.text("a.md"), "one one");
}

#[test]
fn unchanged_file_is_not_read_again() {
    let (_d, v) = setup(&[("a.md", "one"), ("b.md", "two")]);
    let entries = v.scan().unwrap().entries;
    let mut index = Index::default();
    assert_eq!(index.refresh(&v, &entries), 2);
    assert_eq!(index.refresh(&v, &entries), 0);
    v.write("a.md", "one one").unwrap();
    let entries = v.scan().unwrap().entries;
    assert_eq!(index.refresh(&v, &entries), 1);
    assert_eq!(index.text("a.md"), "one one");
    // A file that left the list is forgotten.
    index.refresh(&v, &entries[1..]);
    assert_eq!(index.text("a.md"), "");
}

#[test]
fn preview_has_no_markup() {
    let t = "# Main idea\n\nOne **café** and `code`.\n\n- first\n- second\n";
    assert_eq!(plain_preview(t, 200), "Main idea\nOne café and code.\nfirst\nsecond");
    assert_eq!(plain_preview(t, 6), "Main i");
    assert_eq!(plain_preview("", 10), "");
}

mod ui {
    use crate::common::TestApp;
    use egui_kittest::kittest::Queryable as _;

    #[test]
    fn sidebar_shows_first_line_of_untitled_note() {
        let mut d = TestApp::with_files(&[("Untitled.md", "# Dark forest")]);
        d.h.run_steps(3);
        d.h.get_by_label("Dark forest");
    }
}

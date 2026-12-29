mod core {
    use dungeon::core::canvas::{Canvas, NodeContent};
    use dungeon::core::links::{parse_links, resolve};
    use dungeon::core::rename::{RenameError, RenameReport, create_folder, rename};
    use dungeon::core::vault::Vault;
    use emath::{Pos2, vec2};
    use std::collections::BTreeMap;

    fn setup(files: &[(&str, &str)]) -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for (rel, text) in files {
            std::fs::create_dir_all(vault.abs(rel).parent().unwrap()).unwrap();
            // Not `vault.write`: that waits for the disk each time.
            std::fs::write(vault.abs(rel), text).unwrap();
        }
        (dir, vault)
    }

    fn rename_now(v: &Vault, old: &str, new: &str) -> Result<RenameReport, RenameError> {
        rename(v, &v.scan().unwrap().entries, old, new)
    }

    /// All files with their bytes.
    fn contents(v: &Vault) -> BTreeMap<String, Vec<u8>> {
        let entries = v.scan().unwrap().entries;
        entries
            .into_iter()
            .map(|e| (e.rel.clone(), std::fs::read(v.abs(&e.rel)).unwrap()))
            .collect()
    }

    #[test]
    fn links_and_cards_are_updated() {
        let mut c = Canvas::default();
        c.add_node(
            Pos2::ZERO,
            vec2(200.0, 100.0),
            NodeContent::File { file: "Game/Main.md".into() },
        );
        let (_d, v) = setup(&[
            ("Game/Main.md", "self: [[Main]]"),
            ("x.md", "[[Main]] [[Game/Main|o]] [[Main#Intro]] `[[Main]]` [[Other]]"),
            ("Other.md", "no link"),
            ("h.board", &c.to_json()),
        ]);
        let entries = v.scan().unwrap().entries;
        let r = rename(&v, &entries, "Game/Main.md", "New name").unwrap();
        assert_eq!(r.new_rel, "Game/New name.md");
        assert!(r.failed.is_empty());
        let mut updated = r.updated.clone();
        updated.sort();
        assert_eq!(updated, ["Game/New name.md", "h.board", "x.md"]);
        assert!(!v.abs("Game/Main.md").exists());
        assert_eq!(v.read("Game/New name.md").unwrap(), "self: [[New name]]");
        assert_eq!(
            v.read("x.md").unwrap(),
            "[[New name]] [[Game/New name|o]] [[New name#Intro]] `[[Main]]` [[Other]]"
        );
        let c = Canvas::parse(&v.read("h.board").unwrap()).unwrap();
        assert_eq!(c.nodes[0].content, NodeContent::File { file: "Game/New name.md".into() });
    }

    #[test]
    fn duplicate_name_in_other_folder_uses_full_path() {
        let (_d, v) = setup(&[("A/Note.md", ""), ("B/Old.md", ""), ("x.md", "[[Old]] [[Note]]")]);
        let entries = v.scan().unwrap().entries;
        rename(&v, &entries, "B/Old.md", "Note").unwrap();
        assert_eq!(v.read("x.md").unwrap(), "[[B/Note]] [[Note]]");
    }

    #[test]
    fn taken_name_is_not_overwritten() {
        let (_d, v) = setup(&[("a.md", "A"), ("b.md", "B")]);
        let entries = v.scan().unwrap().entries;
        assert!(matches!(rename(&v, &entries, "a.md", "b"), Err(RenameError::Exists)));
        assert_eq!(v.read("a.md").unwrap(), "A");
        assert_eq!(v.read("b.md").unwrap(), "B");
    }

    #[test]
    fn case_only_rename_works() {
        let (_d, v) = setup(&[("main.md", "x")]);
        let entries = v.scan().unwrap().entries;
        assert_eq!(rename(&v, &entries, "main.md", "Main").unwrap().new_rel, "Main.md");
        assert_eq!(v.scan().unwrap().entries[0].rel, "Main.md");
    }

    #[test]
    fn rename_preserves_crlf() {
        let (_d, v) = setup(&[("a.md", ""), ("x.md", "one\r\n[[a]]\r\n")]);
        let entries = v.scan().unwrap().entries;
        rename(&v, &entries, "a.md", "b").unwrap();
        assert_eq!(v.read("x.md").unwrap(), "one\r\n[[b]]\r\n");
    }

    #[test]
    fn folder_creation() {
        let (_d, v) = setup(&[]);
        assert_eq!(create_folder(&v, "", "Game").unwrap(), "Game");
        assert_eq!(create_folder(&v, "Game", "Part 1").unwrap(), "Game/Part 1");
        assert!(matches!(create_folder(&v, "", "Game"), Err(RenameError::Exists)));
        assert!(matches!(create_folder(&v, "", "a/b"), Err(RenameError::BadName(_))));
    }

    #[test]
    fn only_the_target_is_rewritten() {
        for (before, after) in [
            ("![[Main]] and ![[Main#Part|300]]", "![[New]] and ![[New#Part|300]]"),
            ("| a |\n|---|\n| [[Main\\|x]] |", "| a |\n|---|\n| [[New\\|x]] |"),
            ("[[ Main | tag ]]", "[[ New | tag ]]"),
            ("[[Main.md]] [[main]]", "[[New.md]] [[New]]"),
            ("[[Main|Main]] Main", "[[New|Main]] Main"),
            ("---\nup: \"[[Main]]\"\n---\ntext", "---\nup: \"[[New]]\"\n---\ntext"),
        ] {
            let (_d, v) = setup(&[("Main.md", ""), ("x.md", before)]);
            rename_now(&v, "Main.md", "New").unwrap();
            assert_eq!(v.read("x.md").unwrap(), after);
        }
    }

    #[test]
    fn new_name_does_not_catch_links_to_another_note() {
        let (_d, v) = setup(&[
            ("A/Note.md", ""),
            ("B/Old.md", ""),
            ("B/near.md", "[[Note]] [[Old]]"),
            ("far.md", "[[Note]]"),
            ("Root.md", ""),
        ]);
        rename_now(&v, "B/Old.md", "Note").unwrap();
        // From B the short name now means B/Not, so the old link gets its folder.
        assert_eq!(v.read("B/near.md").unwrap(), "[[A/Note]] [[Note]]");
        assert_eq!(v.read("far.md").unwrap(), "[[Note]]");
        // A note in the root wins everywhere.
        rename_now(&v, "Root.md", "Note").unwrap();
        assert_eq!(v.read("far.md").unwrap(), "[[A/Note]]");
        assert_eq!(v.read("B/near.md").unwrap(), "[[A/Note]] [[B/Note]]");
    }

    #[test]
    fn dotted_and_dotless_i_are_two_notes() {
        let (_d, v) = setup(&[("Sinir.md", ""), ("Sınır.md", ""), ("x.md", "[[Sinir]] [[Sınır]]")]);
        rename_now(&v, "Sinir.md", "Öfke").unwrap();
        assert_eq!(v.read("x.md").unwrap(), "[[Öfke]] [[Sınır]]");
        rename_now(&v, "Öfke.md", "Sinir").unwrap();
        assert_eq!(v.read("x.md").unwrap(), "[[Sinir]] [[Sınır]]");
    }

    #[test]
    fn link_in_another_letter_case_stays_on_its_file() {
        // Both notes fit the folded name after the rename.
        for link in ["sinir", "SİNİR", "SINIR"] {
            let text = format!("[[{link}]]");
            let (_d, v) = setup(&[("Sinir.md", ""), ("Zzz.md", ""), ("x.md", &text)]);
            rename_now(&v, "Zzz.md", "Sınır").unwrap();
            let entries = v.scan().unwrap().entries;
            let links = parse_links(&v.read("x.md").unwrap());
            assert_eq!(resolve(&links[0].target, "x.md", &entries).unwrap().rel, "Sinir.md");
        }
    }

    #[test]
    fn existing_file_is_safe_whatever_the_case() {
        let (_d, v) = setup(&[("a.md", "A"), ("b.md", "B")]);
        for name in ["b", "B", "b.md", " B.MD "] {
            assert!(matches!(rename_now(&v, "a.md", name), Err(RenameError::Exists)), "{name}");
        }
        assert_eq!((v.read("a.md").unwrap(), v.read("b.md").unwrap()), ("A".into(), "B".into()));
        // The typed extension is not doubled.
        assert_eq!(rename_now(&v, "a.md", "c.md").unwrap().new_rel, "c.md");
        assert_eq!(rename_now(&v, "c.md", "v1.2").unwrap().new_rel, "v1.2.md");
    }

    #[test]
    fn unreadable_files_are_reported_and_left_alone() {
        let (_d, v) = setup(&[
            ("Main.md", ""),
            ("broken.board", "<<<<<<< \"file\":\"Main.md\""),
            ("other.board", "<<<<<<<"),
        ]);
        std::fs::write(v.abs("ansi.md"), b"\xfe [[Main]]").unwrap();
        std::fs::write(v.abs("plain.md"), b"\xfe text").unwrap();
        let before = contents(&v);
        let mut r = rename_now(&v, "Main.md", "New").unwrap();
        r.failed.sort();
        assert_eq!(r.failed, ["ansi.md", "broken.board"]);
        assert!(r.updated.is_empty());
        for rel in ["ansi.md", "plain.md", "broken.board", "other.board"] {
            assert_eq!(std::fs::read(v.abs(rel)).unwrap(), before[rel]);
        }
    }

    #[test]
    fn missing_file_changes_nothing() {
        let (_d, v) = setup(&[("Main.md", ""), ("x.md", "[[Main]]")]);
        let entries = v.scan().unwrap().entries;
        std::fs::remove_file(v.abs("Main.md")).unwrap();
        assert!(matches!(rename(&v, &entries, "Main.md", "New"), Err(RenameError::Io(_))));
        assert_eq!(v.read("x.md").unwrap(), "[[Main]]");
    }

    /// Where every link of every note leads. `names` maps a file to the name it should have now.
    fn destinations(
        v: &Vault,
        names: &dyn Fn(&str) -> String,
    ) -> Vec<(String, Vec<Option<String>>)> {
        let entries = v.scan().unwrap().entries;
        let mut all: Vec<_> = entries
            .iter()
            .filter(|e| e.rel.ends_with(".md"))
            .map(|e| {
                let links = parse_links(&v.read(&e.rel).unwrap());
                let to = |l: &dungeon::core::links::WikiLink| {
                    resolve(&l.target, &e.rel, &entries).map(|e| names(&e.rel))
                };
                (names(&e.rel), links.iter().map(to).collect())
            })
            .collect();
        all.sort();
        all
    }

    #[test]
    fn every_link_keeps_its_file_in_random_vaults() {
        let mut seed = 0x2545F4914F6CDD1Du64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let folders = ["", "A/", "B/", "A/C/"];
        let names = ["Note", "note 2", "Sinir", "Sınır", "IŞIK", "ışık", "v1.2", "Main"];
        for round in 0..25 {
            let mut rels: Vec<String> = Vec::new();
            for _ in 0..7 {
                let rel = format!("{}{}.md", folders[next(4)], names[next(8)]);
                if !rels.iter().any(|r| r.to_lowercase() == rel.to_lowercase()) {
                    rels.push(rel);
                }
            }
            let mut files: Vec<(String, String)> = Vec::new();
            for rel in &rels {
                let mut text = format!("{round} before ");
                for _ in 0..6 {
                    let folder = if next(3) == 0 { folders[next(4)] } else { "" };
                    let tail = ["", "#Part", "|tag", ".md"][next(4)];
                    let name = names[next(8)];
                    let name = match next(4) {
                        0 => name.to_uppercase(),
                        1 => name.to_lowercase(),
                        _ => name.to_owned(),
                    };
                    text += &format!("[[{folder}{name}{tail}]] and ");
                }
                files.push((rel.clone(), text));
            }
            let files: Vec<(&str, &str)> =
                files.iter().map(|(r, t)| (r.as_str(), t.as_str())).collect();
            let (_d, v) = setup(&files);
            let original = contents(&v);
            let old = rels[next(rels.len())].clone();
            let stem = names[next(8)];
            let before = destinations(&v, &|rel| rel.to_owned());
            let Ok(report) = rename_now(&v, &old, stem) else { continue };
            assert!(report.failed.is_empty());
            // Seen under the old names, nothing has moved.
            let new = report.new_rel.clone();
            let as_before = |rel: &str| if rel == new { old.clone() } else { rel.to_owned() };
            let now = destinations(&v, &as_before);
            for ((file, was), (_, is)) in before.iter().zip(&now) {
                for (was, is) in was.iter().zip(is) {
                    // A link that led nowhere may find the new name. No other may change.
                    assert!(
                        was.is_none() || was == is,
                        "{file}: {was:?} -> {is:?}, {old} -> {new}"
                    );
                }
            }
            // Files that are not in the report keep every byte.
            for (rel, bytes) in contents(&v) {
                if !report.updated.contains(&rel) {
                    assert_eq!(Some(&bytes), original.get(&as_before(&rel)), "{rel}");
                }
            }
        }
    }
}

mod ui {
    use crate::common::{CTRL, CTRL_SHIFT, TestApp};
    use dungeon::core::canvas::{Canvas, NodeContent};
    use dungeon::ui::app::{Action, OpenDoc};
    use eframe::egui::{Key, Modifiers, PointerButton, Pos2, vec2};
    use egui_kittest::kittest::Queryable as _;
    use std::path::Path;

    const NONE: Modifiers = Modifiers::NONE;

    fn open(d: &mut TestApp, rel: &str) {
        d.h.state_mut().apply(Action::Open(rel.into()));
        d.h.run_steps(3);
    }

    fn act(d: &mut TestApp, action: Action) {
        d.h.state_mut().apply(action);
        d.h.run_steps(3);
    }

    /// Answers the open dialog with `name`.
    fn answer(d: &mut TestApp, name: &str) {
        d.type_text(name);
        d.press(NONE, Key::Enter);
        d.h.run_steps(3);
    }

    /// Stands in for the recycle bin: the tests must not fill the real one.
    fn bin(path: &Path) -> Result<(), String> {
        std::fs::rename(path, path.with_extension("deleted")).map_err(|e| e.to_string())
    }

    fn broken_bin(_: &Path) -> Result<(), String> {
        Err("no bin".into())
    }

    #[test]
    fn f2_renames_open_unsaved_note() {
        let mut d = TestApp::with_files(&[("b.md", "[[Untitled]]")]);
        d.press(CTRL, Key::N);
        d.type_text("text");
        d.press(NONE, Key::F2);
        // The old name is selected: typing replaces it.
        answer(&mut d, "Forest");
        assert_eq!(d.app().open_rel_name(), Some("Forest.md"));
        assert_eq!(d.read_file("Forest.md"), "text");
        assert_eq!(d.read_file("b.md"), "[[Forest]]");
        assert!(!d.dir.path().join("Untitled.md").exists());
        // The cursor is back in the note.
        assert!(d.app().dialog.is_none());
        d.type_text("!");
        d.wait_autosave();
        assert!(d.read_file("Forest.md").contains('!'));
    }

    #[test]
    fn invalid_or_taken_name_keeps_the_dialog_open() {
        let mut d = TestApp::with_files(&[("a.md", "A"), ("b.md", "B")]);
        open(&mut d, "a.md");
        d.press(NONE, Key::F2);
        for name in ["?", "b"] {
            d.press(CTRL, Key::A);
            answer(&mut d, name);
            d.h.get_by_label("New name");
            assert!(d.app().dialog.as_ref().unwrap().error.is_some(), "{name}");
        }
        d.press(NONE, Key::Escape);
        assert!(d.app().dialog.is_none());
        assert_eq!(d.app().open_rel_name(), Some("a.md"));
        assert_eq!((d.read_file("a.md"), d.read_file("b.md")), ("A".into(), "B".into()));
    }

    #[test]
    fn other_shortcuts_wait_until_the_dialog_closes() {
        let mut d = TestApp::with_files(&[("a.md", "")]);
        open(&mut d, "a.md");
        d.press(NONE, Key::F2);
        d.press(CTRL, Key::N);
        d.press(CTRL, Key::P);
        d.press(CTRL_SHIFT, Key::F);
        assert!(d.app().palette.is_none() && d.app().dialog.is_some());
        assert_eq!(std::fs::read_dir(d.dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn right_click_renames_a_file_that_is_not_open() {
        let mut d = TestApp::with_files(&[("Main.md", ""), ("x.md", "[[Main]]")]);
        open(&mut d, "x.md");
        let at = d.h.get_by_label("Main").rect().center();
        for pressed in [true, false] {
            d.h.event(eframe::egui::Event::PointerMoved(at));
            d.h.event(eframe::egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
                modifiers: NONE,
            });
        }
        d.h.run_steps(3);
        d.h.get_by_label("Rename…").click();
        d.h.run_steps(3);
        answer(&mut d, "New");
        assert_eq!(d.app().open_rel_name(), Some("x.md"));
        // The open note shows its changed link.
        match &d.app().open {
            OpenDoc::Note(view) => assert_eq!(view.doc.text, "[[New]]"),
            _ => panic!("the open doc is not a note"),
        }
    }

    #[test]
    fn open_canvas_follows_a_renamed_card_and_otherwise_keeps_its_undo() {
        let mut c = Canvas::default();
        let content = NodeContent::File { file: "Main.md".into() };
        c.add_node(Pos2::new(-120.0, -60.0), vec2(240.0, 120.0), content);
        let mut d =
            TestApp::with_files(&[("Main.md", ""), ("b.md", ""), ("h.board", &c.to_json())]);
        open(&mut d, "h.board");
        d.pen(&[(500.0, 700.0, 0.5), (600.0, 700.0, 0.5)]);
        // This file is not on the canvas, so the drawing can still be undone.
        act(&mut d, Action::AskRename("b.md".into()));
        answer(&mut d, "c");
        d.press(CTRL, Key::Z);
        assert!(d.canvas_view().canvas.strokes.is_empty());
        act(&mut d, Action::AskRename("Main.md".into()));
        answer(&mut d, "New");
        let shown = &d.canvas_view().canvas.nodes[0].content;
        assert_eq!(*shown, NodeContent::File { file: "New.md".into() });
        let saved = Canvas::parse(&d.read_file("h.board")).unwrap();
        assert_eq!(saved.nodes[0].content, *shown);
    }

    #[test]
    fn unchanged_name_only_closes_the_dialog() {
        let mut d = TestApp::with_files(&[("h.board", "")]);
        open(&mut d, "h.board");
        d.pen(&[(500.0, 700.0, 0.5), (600.0, 700.0, 0.5)]);
        d.press(NONE, Key::F2);
        d.press(NONE, Key::Enter);
        assert!(d.app().dialog.is_none());
        d.press(CTRL, Key::Z);
        assert!(d.canvas_view().canvas.strokes.is_empty());
    }

    #[test]
    fn renaming_while_reading_keeps_reading() {
        let mut d = TestApp::with_files(&[("a.md", "text")]);
        open(&mut d, "a.md");
        d.press(CTRL, Key::E);
        d.press(NONE, Key::F2);
        answer(&mut d, "b");
        assert_eq!(d.app().open_rel_name(), Some("b.md"));
        assert!(matches!(&d.app().open, OpenDoc::Note(view) if view.reading));
    }

    #[test]
    fn deleted_note_goes_to_the_bin_with_its_last_words() {
        let mut d = TestApp::with_files(&[("a.md", ""), ("b.md", "")]);
        d.h.state_mut().remove = bin;
        open(&mut d, "a.md");
        d.type_text("end word");
        act(&mut d, Action::Delete("a.md".into()));
        assert_eq!(d.app().open_rel_name(), None);
        d.wait_autosave();
        // Neither autosave nor closing brings it back.
        assert!(!d.dir.path().join("a.md").exists());
        assert_eq!(d.read_file("a.deleted"), "end word");
        assert!(d.h.query_by_label("a").is_none());
        // Deleting another file leaves the open one alone.
        open(&mut d, "b.md");
        d.press(CTRL, Key::N);
        act(&mut d, Action::Delete("b.md".into()));
        assert_eq!(d.app().open_rel_name(), Some("Untitled.md"));
    }

    #[test]
    fn file_stays_when_the_bin_does_not_take_it() {
        let mut d = TestApp::with_files(&[("a.md", "text")]);
        d.h.state_mut().remove = broken_bin;
        open(&mut d, "a.md");
        act(&mut d, Action::Delete("a.md".into()));
        assert_eq!(d.app().open_rel_name(), Some("a.md"));
        assert_eq!(d.read_file("a.md"), "text");
        assert!(d.app().status.as_ref().unwrap().contains("no bin"));
    }

    #[test]
    fn folder_is_made_from_the_dialog() {
        let mut d = TestApp::with_files(&[("Game/a.md", "")]);
        d.h.state_mut().settings.folders_open = true;
        act(&mut d, Action::AskFolder("Game".into()));
        d.h.get_by_label("Folder name");
        answer(&mut d, "Part 1");
        assert!(d.dir.path().join("Game/Part 1").is_dir());
        assert!(d.h.query_by_label("Part 1").is_some());
        act(&mut d, Action::AskFolder("Game".into()));
        answer(&mut d, "Part 1");
        assert!(d.app().dialog.as_ref().unwrap().error.is_some());
    }
}

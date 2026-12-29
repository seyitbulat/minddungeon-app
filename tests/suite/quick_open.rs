use dungeon::core::index::Index;
use dungeon::core::search::quick_open;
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

fn search(vault: &Vault, q: &str) -> Vec<String> {
    let entries = vault.scan().unwrap().entries;
    let mut index = Index::default();
    index.refresh(vault, &entries);
    quick_open(q, &entries, &index).into_iter().map(|i| entries[i].rel.clone()).collect()
}

#[test]
fn better_match_comes_first() {
    let (_d, v) = setup(&[
        ("Café.md", ""),
        ("Cafés.md", ""),
        ("Old café.md", ""),
        ("Café/Main.md", ""),
        ("Dice.md", ""),
    ]);
    assert_eq!(search(&v, "café"), ["Café.md", "Cafés.md", "Old café.md", "Café/Main.md"]);
    assert_eq!(search(&v, "CAFÉ"), search(&v, "café"));
}

#[test]
fn words_match_in_any_order_and_by_folder() {
    let (_d, v) = setup(&[("Game/Main idea.md", ""), ("Main.md", "")]);
    assert_eq!(search(&v, "idea game"), ["Game/Main idea.md"]);
    assert_eq!(search(&v, "no such"), Vec::<String>::new());
    // One matching word is not enough.
    assert_eq!(search(&v, "main such"), Vec::<String>::new());
    assert_eq!(search(&v, "").len(), 2);
}

#[test]
fn note_spelt_as_typed_comes_first() {
    let (_d, v) = setup(&[("Sınır.md", ""), ("Sinir.md", ""), ("Sınırlar.md", "")]);
    assert_eq!(search(&v, "sinir"), ["Sinir.md", "Sınır.md", "Sınırlar.md"]);
    assert_eq!(search(&v, "sınır"), ["Sınır.md", "Sinir.md", "Sınırlar.md"]);
    assert_eq!(search(&v, "SINIR"), search(&v, "sınır"));
    assert_eq!(search(&v, "SİNİR"), search(&v, "sinir"));
}

#[test]
fn untitled_note_is_found_by_first_line() {
    let (_d, v) = setup(&[("Untitled 2.md", "\n\n## Dark forest\ntext"), ("Untitled.md", "")]);
    assert_eq!(search(&v, "forest"), ["Untitled 2.md"]);
    let entries = v.scan().unwrap().entries;
    let mut index = Index::default();
    index.refresh(&v, &entries);
    assert_eq!(index.title("Untitled 2.md"), "Dark forest");
    assert_eq!(index.title("Untitled.md"), "Untitled");
}

mod ui {
    use crate::common::{CTRL, CTRL_SHIFT, TestApp};
    use dungeon::core::canvas::{Canvas, NodeContent};
    use dungeon::ui::app::Action;
    use dungeon::ui::canvas_view::Tool;
    use eframe::egui::{Key, Modifiers, Pos2, vec2};
    use egui_kittest::kittest::Queryable as _;

    const NONE: Modifiers = Modifiers::NONE;

    fn is_open(d: &TestApp) -> bool {
        d.app().palette.is_some()
    }

    fn files(d: &TestApp) -> usize {
        std::fs::read_dir(d.dir.path()).unwrap().count()
    }

    fn open(d: &mut TestApp, rel: &str) {
        d.h.state_mut().apply(Action::Open(rel.into()));
        d.h.run_steps(3);
    }

    #[test]
    fn search_and_open_with_keyboard() {
        let mut d = TestApp::with_files(&[("Café.md", ""), ("Cafés.md", ""), ("Dice.md", "")]);
        d.press(CTRL, Key::P);
        d.type_text("caf");
        d.press(NONE, Key::ArrowDown);
        d.press(NONE, Key::Enter);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("Cafés.md"));
        assert!(!is_open(&d));
    }

    #[test]
    fn typing_goes_back_to_the_best_match() {
        let mut d = TestApp::with_files(&[("Café.md", ""), ("Cafés.md", ""), ("Dice.md", "")]);
        d.press(CTRL, Key::P);
        d.press(NONE, Key::ArrowDown);
        d.press(NONE, Key::ArrowDown);
        d.type_text("caf");
        d.press(NONE, Key::Enter);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("Café.md"));
    }

    #[test]
    fn row_opens_with_a_click() {
        let mut d = TestApp::with_files(&[("Café.md", ""), ("Game/Main idea.md", "")]);
        d.press(CTRL, Key::P);
        d.type_text("game");
        // The sidebar behind the dialog has a row with the same name: take the lower, wider one.
        let rows = d.h.query_all_by_label("Main idea").map(|n| n.rect());
        let row = rows.max_by(|a, b| a.width().total_cmp(&b.width())).unwrap();
        d.click_at((row.right() - 5.0, row.bottom() - 5.0));
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("Game/Main idea.md"));
        assert!(!is_open(&d));
    }

    #[test]
    fn escape_closes_without_opening() {
        let mut d = TestApp::with_files(&[("Café.md", "")]);
        d.press(CTRL, Key::P);
        assert!(is_open(&d));
        d.press(NONE, Key::Escape);
        assert!(!is_open(&d));
        d.press(NONE, Key::Enter);
        assert_eq!(d.app().open_rel_name(), None);
        d.press(CTRL, Key::P);
        d.press(CTRL, Key::P);
        assert!(!is_open(&d));
    }

    #[test]
    fn enter_without_a_match_keeps_the_dialog() {
        let mut d = TestApp::with_files(&[("Café.md", "")]);
        d.press(CTRL, Key::P);
        d.type_text("no such");
        d.press(NONE, Key::ArrowDown);
        d.press(NONE, Key::Enter);
        assert!(is_open(&d));
        assert_eq!(d.app().open_rel_name(), None);
    }

    #[test]
    fn typing_goes_on_in_the_note_after_closing() {
        let mut d = TestApp::with_files(&[("Café.md", "")]);
        open(&mut d, "Café.md");
        d.type_text("one ");
        d.press(CTRL, Key::P);
        d.type_text("wanted");
        d.press(NONE, Key::Escape);
        d.h.run_steps(2);
        d.type_text("two ");
        // Choosing the note that is already open gives the cursor back too.
        d.press(CTRL, Key::P);
        d.type_text("café");
        d.press(NONE, Key::Enter);
        d.h.run_steps(2);
        d.type_text("three");
        d.wait_autosave();
        assert_eq!(d.read_file("Café.md"), "one two three");
    }

    #[test]
    fn other_shortcuts_wait_until_it_closes() {
        let mut d = TestApp::with_files(&[("Café.md", "")]);
        d.press(CTRL, Key::P);
        d.press(CTRL, Key::N);
        d.press(CTRL_SHIFT, Key::N);
        assert!(is_open(&d));
        assert_eq!(files(&d), 1);
        d.press(NONE, Key::Escape);
        d.press(CTRL, Key::N);
        assert_eq!(files(&d), 2);
    }

    #[test]
    fn canvas_behind_it_is_safe() {
        let mut c = Canvas::default();
        let content = NodeContent::Text { text: "card".into() };
        c.add_node(Pos2::new(-120.0, -60.0), vec2(240.0, 120.0), content);
        let mut d = TestApp::with_files(&[("h.board", &c.to_json())]);
        open(&mut d, "h.board");
        d.press(NONE, Key::V);
        d.click_at((710.0, 420.0));
        assert_eq!(d.canvas_view().selection.len(), 1);
        d.press(CTRL, Key::P);
        d.press(NONE, Key::Delete);
        d.press(NONE, Key::E);
        d.press(NONE, Key::Escape);
        assert!(!is_open(&d));
        assert_eq!(d.canvas_view().canvas.nodes.len(), 1);
        assert_eq!(d.canvas_view().tool, Tool::Select);
        assert_eq!(d.canvas_view().selection.len(), 1);
    }

    #[test]
    fn stroke_in_progress_is_kept() {
        let mut d = TestApp::with_files(&[]);
        d.press(CTRL_SHIFT, Key::N);
        d.h.event(eframe::egui::Event::PointerMoved(Pos2::new(500.0, 300.0)));
        d.pointer_button(Pos2::new(500.0, 300.0), true);
        d.h.event(eframe::egui::Event::PointerMoved(Pos2::new(600.0, 300.0)));
        d.h.run_steps(1);
        d.press(CTRL, Key::P);
        assert!(is_open(&d));
        let saved = Canvas::parse(&d.read_file("Untitled map.board")).unwrap();
        assert_eq!(saved.strokes.len(), 1);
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
        d.press(CTRL, Key::P);
        d.h.event(eframe::egui::Event::PointerMoved(at(700.0)));
        d.pointer_button(at(700.0), false);
        d.h.run_steps(2);
        assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
    }

    #[test]
    fn selected_row_is_in_sight_after_opening_and_typing() {
        let names: Vec<String> = (10..60).map(|i| format!("Note {i}.md")).collect();
        let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "")).collect();
        let mut d = TestApp::with_files(&files);
        // The dialog's rows are wider than the sidebar's.
        let first_row_top = |d: &TestApp| {
            let rows = d.h.query_all_by_label("Note 10").map(|n| n.rect());
            rows.max_by(|a, b| a.width().total_cmp(&b.width())).unwrap().top()
        };
        d.press(CTRL, Key::P);
        let start = first_row_top(&d);
        for _ in 0..30 {
            d.press(NONE, Key::ArrowDown);
        }
        d.h.run_steps(30);
        assert!(first_row_top(&d) < start - 300.0);
        d.press(NONE, Key::Escape);
        d.press(CTRL, Key::P);
        assert!((first_row_top(&d) - start).abs() < 1.0);
        for _ in 0..30 {
            d.press(NONE, Key::ArrowDown);
        }
        d.h.run_steps(30);
        d.type_text("note");
        assert!((first_row_top(&d) - start).abs() < 1.0);
    }

    #[test]
    fn file_created_outside_is_found() {
        let mut d = TestApp::with_files(&[("Café.md", "")]);
        std::fs::write(d.dir.path().join("Dice.md"), "").unwrap();
        d.press(CTRL, Key::P);
        d.type_text("dice");
        d.press(NONE, Key::Enter);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("Dice.md"));
    }
}

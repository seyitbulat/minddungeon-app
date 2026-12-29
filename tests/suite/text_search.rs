use dungeon::core::canvas::{Canvas, NodeContent};
use dungeon::core::index::Index;
use dungeon::core::search::{Hit, fold_tr, search_text};
use dungeon::core::vault::Vault;
use emath::{Pos2, vec2};

fn setup() -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    vault.write("a.md", "first line\n  Éclair eaten  \nÉCLAIR").unwrap();
    vault.write("b.md", "nothing").unwrap();
    let mut c = Canvas::default();
    c.add_node(
        Pos2::ZERO,
        vec2(100.0, 50.0),
        NodeContent::Text { text: "an éclair on a card".into() },
    );
    vault.write("h.board", &c.to_json()).unwrap();
    (dir, vault)
}

fn search(vault: &Vault, q: &str, limit: usize) -> Vec<Hit> {
    let entries = vault.scan().unwrap().entries;
    let mut index = Index::default();
    index.refresh(vault, &entries);
    search_text(q, &entries, &index, limit)
}

#[test]
fn searches_notes_and_canvas_cards() {
    let (_d, v) = setup();
    let hits = search(&v, " éclair ", 50);
    assert_eq!(
        hits,
        vec![
            Hit { rel: "a.md".into(), line: 2, snippet: "Éclair eaten".into() },
            Hit { rel: "a.md".into(), line: 3, snippet: "ÉCLAIR".into() },
            Hit { rel: "h.board".into(), line: 1, snippet: "an éclair on a card".into() },
        ]
    );
}

#[test]
fn empty_query_and_limit() {
    let (_d, v) = setup();
    assert!(search(&v, "  ", 50).is_empty());
    assert_eq!(search(&v, "éclair", 2).len(), 2);
}

#[test]
fn long_line_is_shortened() {
    let dir = tempfile::tempdir().unwrap();
    let v = Vault::open(dir.path()).unwrap();
    v.write("a.md", &format!("ığ{}", "ş".repeat(500))).unwrap();
    assert_eq!(search(&v, "ığ", 5)[0].snippet.chars().count(), 120);
}

fn in_note(text: &str, q: &str) -> Vec<Hit> {
    let dir = tempfile::tempdir().unwrap();
    let v = Vault::open(dir.path()).unwrap();
    v.write("a.md", text).unwrap();
    search(&v, q, 50)
}

#[test]
fn word_late_in_a_paragraph_is_shown() {
    let text =
        format!("{} İZMİR and the rest {}", "very long story ".repeat(40), "more ".repeat(40));
    let hits = in_note(&text, "izmir");
    assert_eq!(hits.len(), 1);
    assert!(hits[0].snippet.contains("İZMİR and the rest"), "{}", hits[0].snippet);
    assert!(hits[0].snippet.starts_with('…'));
    assert!(hits[0].snippet.chars().count() <= 120);
}

#[test]
fn found_word_is_in_the_part_a_row_can_show() {
    // A row has room for about 70 characters.
    for before in [0, 20, 39, 40, 60, 79, 80, 300] {
        let text = format!("{}quest {}", "ş ".repeat(before / 2), "end ".repeat(50));
        for query in ["quest", "end quest"] {
            let snippet = in_note(&text, query).remove(0).snippet;
            let at = snippet.chars().collect::<Vec<_>>();
            let at = at.windows(5).position(|w| w.iter().collect::<String>() == "quest");
            assert!(at.is_some_and(|at| at <= 45), "{before} {query}: {snippet}");
        }
    }
}

#[test]
fn all_words_must_be_on_the_line() {
    let hits = in_note("café and éclair\r\nonly café\r\nÉCLAIR at the CAFÉ", "éclair café");
    assert_eq!(hits.iter().map(|h| h.line).collect::<Vec<_>>(), [1, 3]);
    assert_eq!(hits[0].snippet, "café and éclair");
}

#[test]
fn one_file_does_not_fill_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let v = Vault::open(dir.path()).unwrap();
    v.write("a.md", &"éclair\n".repeat(100)).unwrap();
    v.write("b.md", "éclair").unwrap();
    let hits = search(&v, "éclair", 50);
    assert_eq!(hits.iter().filter(|h| h.rel == "a.md").count(), 5);
    assert_eq!(hits.last().unwrap().rel, "b.md");
}

#[test]
fn folded_text_is_kept_and_follows_the_file() {
    // Search runs in every frame, so it must not fold thousands of notes each time.
    let dir = tempfile::tempdir().unwrap();
    let v = Vault::open(dir.path()).unwrap();
    let mut index = Index::default();
    for text in ["İzmir, ÜSKÜDAR\r\nIğdır", "near ISPARTA"] {
        v.write("a.md", text).unwrap();
        index.refresh(&v, &v.scan().unwrap().entries);
        assert_eq!(index.folded("a.md"), fold_tr(text));
    }
    assert_eq!(index.folded("gone.md"), "");
}

mod ui {
    use crate::common::{CTRL, CTRL_SHIFT, TestApp};
    use dungeon::ui::palette::PaletteKind;
    use eframe::egui::{Id, Key, Modifiers};
    use egui_kittest::kittest::Queryable as _;

    fn kind(d: &TestApp) -> Option<PaletteKind> {
        d.app().palette.as_ref().map(|p| p.kind)
    }

    fn files() -> TestApp {
        TestApp::with_files(&[
            ("Main.md", "other"),
            ("Café.md", "first\nÉclair eaten"),
            ("éclair.md", ""),
        ])
    }

    #[test]
    fn found_line_opens_its_note() {
        let mut d = files();
        d.press(CTRL_SHIFT, Key::F);
        d.type_text("eaten éclair");
        assert!(d.h.query_by_label("Éclair eaten").is_some());
        d.press(Modifiers::NONE, Key::Enter);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("Café.md"));
        assert_eq!(kind(&d), None);
    }

    #[test]
    fn shortcuts_switch_the_kind_and_keep_the_query() {
        let mut d = files();
        d.press(CTRL_SHIFT, Key::F);
        d.type_text("éclair");
        d.press(CTRL, Key::P);
        assert_eq!(kind(&d), Some(PaletteKind::Files));
        assert_eq!(d.app().palette.as_ref().unwrap().query, "éclair");
        d.press(Modifiers::NONE, Key::Enter);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("éclair.md"));
        d.press(CTRL_SHIFT, Key::F);
        d.press(CTRL_SHIFT, Key::F);
        assert_eq!(kind(&d), None);
    }

    #[test]
    fn dialog_has_room_for_results_that_come_later() {
        // It opens empty. A dialog that kept that size would show one row and a half.
        let mut d = files();
        d.press(CTRL_SHIFT, Key::F);
        let height = |d: &TestApp| {
            let area = d.h.ctx.memory(|m| m.area_rect(Id::new("palette")));
            area.unwrap().height()
        };
        let empty = height(&d);
        d.type_text("éclair");
        d.h.run_steps(5);
        assert!(height(&d) > 400.0, "{}", height(&d));
        // It does not jump while typing either.
        assert_eq!(height(&d), empty);
    }

    #[test]
    fn switching_the_kind_goes_back_to_the_first_row() {
        let names = ["éclair a.md", "éclair b.md", "éclair c.md"];
        let mut d = TestApp::with_files(&names.map(|n| (n, "éclair")));
        d.press(CTRL_SHIFT, Key::F);
        d.type_text("éclair");
        d.press(Modifiers::NONE, Key::ArrowDown);
        d.press(Modifiers::NONE, Key::ArrowDown);
        d.press(CTRL, Key::P);
        d.press(Modifiers::NONE, Key::Enter);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("éclair a.md"));
    }

    #[test]
    fn nothing_found_is_said_only_when_all_files_are_read() {
        let many: Vec<(String, &str)> = (0..300).map(|i| (format!("{i}.md"), "x")).collect();
        let many: Vec<(&str, &str)> = many.iter().map(|(n, t)| (n.as_str(), *t)).collect();
        let mut d = TestApp::with_files(&many);
        d.press(CTRL_SHIFT, Key::F);
        assert!(d.h.query_by_label("Nothing found").is_none());
        d.type_text("no such");
        assert!(d.h.query_by_label("Reading notes…").is_some());
        d.h.run_steps(40);
        assert!(d.h.query_by_label("Nothing found").is_some());
    }
}

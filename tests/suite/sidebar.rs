use crate::common::{CTRL, CTRL_SHIFT, TestApp, launch};
use dungeon::core::canvas::{Canvas, NodeContent};
use dungeon::ui::app::Action;
use dungeon::ui::settings::Settings;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable as _;
use emath::{Pos2, pos2, vec2};

const NONE: Modifiers = Modifiers::NONE;

/// A board with one card for each file.
fn board(files: &[&str]) -> String {
    let mut c = Canvas::default();
    for (i, file) in files.iter().enumerate() {
        let content = NodeContent::File { file: (*file).into() };
        c.add_node(pos2(i as f32 * 300.0 - 400.0, -300.0), vec2(240.0, 120.0), content);
    }
    c.to_json()
}

mod core {
    use super::*;
    use dungeon::core::lang::{Lang, set_lang, upper};
    use dungeon::core::maps::{MapGroup, MapTree};
    use dungeon::core::tags::{TagGroup, flat_tags};

    fn tree() -> MapTree {
        let map = |board: &str, items: &[&str]| MapGroup {
            board: board.into(),
            items: items.iter().map(|i| (*i).to_owned()).collect(),
        };
        let maps =
            vec![map("Film.board", &["Café.md"]), map("Game.board", &["Main.md", "Café.md"])];
        MapTree { maps, loose: vec!["Idea.md".into()] }
    }

    #[test]
    fn map_of_a_document() {
        let t = tree();
        let cases = [
            // A map is its own, whatever was shown before.
            ("Game.board", Some("Film.board"), Some("Game.board")),
            // The map in hand stays as long as the note is on it.
            ("Café.md", Some("Game.board"), Some("Game.board")),
            ("Café.md", None, Some("Film.board")),
            ("Main.md", Some("Film.board"), Some("Game.board")),
            // A note on no map changes nothing.
            ("Idea.md", Some("Game.board"), Some("Game.board")),
            ("Idea.md", None, None),
            // The map was deleted or renamed outside.
            ("Idea.md", Some("gone.board"), None),
            ("Main.md", Some("gone.board"), Some("Game.board")),
        ];
        for (open, current, want) in cases {
            assert_eq!(t.map_for(open, current), want, "{open} with {current:?}");
        }
    }

    #[test]
    fn tag_tree_becomes_one_list() {
        let group = |name: &str, path: &str, items: &[&str], children| TagGroup {
            name: name.into(),
            path: path.into(),
            items: items.iter().map(|i| (*i).to_owned()).collect(),
            children,
        };
        let deep = group("Side", "game/hero/side", &["c.md"], vec![]);
        let child = group("Hero", "game/hero", &["a.md", "b.md"], vec![deep]);
        let tags = flat_tags(&[
            group("Game", "game", &["b.md"], vec![child]),
            group("x", "x", &["a.md"], vec![]),
        ]);
        let seen: Vec<(&str, &str, Vec<&str>)> = tags
            .iter()
            .map(|t| {
                (t.name.as_str(), t.path.as_str(), t.items.iter().map(String::as_str).collect())
            })
            .collect();
        // A tag also lists what carries a tag below it, and no file twice.
        let want = [
            ("Game", "game", vec!["b.md", "a.md", "c.md"]),
            ("Game/Hero", "game/hero", vec!["a.md", "b.md", "c.md"]),
            ("Game/Hero/Side", "game/hero/side", vec!["c.md"]),
            ("x", "x", vec!["a.md"]),
        ];
        assert_eq!(seen, want);
    }

    #[test]
    fn capitals_follow_the_language() {
        set_lang(Lang::Turkish);
        assert_eq!(upper("Hikâye içi, ışık"), "HİKÂYE İÇİ, IŞIK");
        set_lang(Lang::English);
        assert_eq!(upper("Notes in Fiction"), "NOTES IN FICTION");
    }

    #[test]
    fn new_card_finds_a_free_place_below() {
        let size = vec2(240.0, 120.0);
        let mut c = Canvas::default();
        assert_eq!(c.free_spot(Pos2::ZERO, size), pos2(-120.0, -60.0));
        for _ in 0..5 {
            let pos = c.free_spot(Pos2::ZERO, size);
            c.add_node(pos, size, NodeContent::Text { text: "x".into() });
        }
        for (i, a) in c.nodes.iter().enumerate() {
            for b in &c.nodes[i + 1..] {
                assert!(!a.rect().expand(10.0).intersects(b.rect()), "{a:?} {b:?}");
            }
        }
        // Cards beside it do not push it away.
        c.nodes.truncate(1);
        c.nodes[0].x = 200.0;
        assert_eq!(c.free_spot(Pos2::ZERO, size), pos2(-120.0, -60.0));
    }
}

mod ui {
    use super::*;

    const GAME: &str = "Notes in Game";
    const FILM: &str = "Notes in Film";
    const LOOSE: &str = "Notes on no map";

    /// `Game` holds Main and Café, `Film` holds Café, Idea is on no map.
    fn app(last_open: Option<&str>, map: Option<&str>) -> TestApp {
        let (game, film) = (board(&["Main.md", "Café.md"]), board(&["Café.md"]));
        let files = [
            ("Main.md", ""),
            ("Café.md", ""),
            ("Idea.md", ""),
            ("Game.board", game.as_str()),
            ("Film.board", film.as_str()),
        ];
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            std::fs::write(dir.path().join(rel), text).unwrap();
        }
        let settings = Settings {
            vault: Some(dir.path().to_owned()),
            last_open: last_open.map(str::to_owned),
            map: map.map(str::to_owned),
            ..Default::default()
        };
        let mut d = TestApp { h: launch(settings), dir };
        settle(&mut d);
        d
    }

    fn settle(d: &mut TestApp) {
        d.h.run_steps(10);
    }

    fn rows(d: &TestApp, label: &str) -> usize {
        d.h.query_all_by_label(label).count()
    }

    /// The sidebar comes first: the start page has buttons with the same names.
    fn click(d: &mut TestApp, label: &str) {
        d.h.query_all_by_label(label).next().expect(label).click();
        settle(d);
    }

    fn act(d: &mut TestApp, action: Action) {
        d.h.state_mut().apply(action);
        settle(d);
    }

    #[test]
    fn starts_with_the_maps_and_folded_groups() {
        let d = app(None, None);
        for label in ["Maps", "Game", "Film", "Folders", LOOSE, "Settings"] {
            assert_eq!(rows(&d, label), 1, "{label}");
        }
        for label in ["Main", "Café", "Idea", GAME, FILM, "Tags"] {
            assert_eq!(rows(&d, label), 0, "{label}");
        }
    }

    #[test]
    fn notes_of_the_open_map_are_listed() {
        let mut d = app(None, None);
        click(&mut d, "Game");
        assert_eq!(d.app().open_rel_name(), Some("Game.board"));
        assert_eq!((rows(&d, GAME), rows(&d, "Main"), rows(&d, "Café")), (1, 1, 1));
        click(&mut d, "Film");
        assert_eq!(
            (rows(&d, FILM), rows(&d, GAME), rows(&d, "Main"), rows(&d, "Café")),
            (1, 0, 0, 1)
        );
        // Writing a note does not lose the map it belongs to.
        click(&mut d, "Café");
        assert_eq!(d.app().open_rel_name(), Some("Café.md"));
        assert_eq!(rows(&d, FILM), 1);
    }

    #[test]
    fn note_opened_elsewhere_brings_its_map() {
        let mut d = app(None, None);
        act(&mut d, Action::Open("Main.md".into()));
        assert_eq!((rows(&d, GAME), rows(&d, "Main")), (1, 1));
        // Café is on both maps: the one in hand stays.
        act(&mut d, Action::Open("Café.md".into()));
        assert_eq!((rows(&d, GAME), rows(&d, FILM)), (1, 0));
    }

    #[test]
    fn map_is_remembered_after_a_restart() {
        let d = app(Some("Café.md"), Some("Game.board"));
        assert_eq!((rows(&d, GAME), rows(&d, "Main")), (1, 1));
        let d = app(Some("Café.md"), Some("gone.board"));
        assert_eq!((rows(&d, FILM), rows(&d, GAME)), (1, 0));
    }

    #[test]
    fn groups_fold_by_their_titles() {
        let mut d = app(None, None);
        click(&mut d, LOOSE);
        assert_eq!(rows(&d, "Idea"), 1);
        click(&mut d, LOOSE);
        assert_eq!(rows(&d, "Idea"), 0);
        click(&mut d, "Folders");
        assert!(d.app().settings.folders_open);
        assert_eq!((rows(&d, "Idea"), rows(&d, "Game")), (1, 2));
        click(&mut d, "Folders");
        assert_eq!((rows(&d, "Idea"), rows(&d, "Game")), (0, 1));
    }

    #[test]
    fn folders_open_and_offer_new_files() {
        let mut d = TestApp::with_files(&[("Game/Café.md", ""), ("Game/Part/End.md", "")]);
        d.h.state_mut().settings.folders_open = true;
        d.h.run_steps(3);
        // Also listed as a note, because there is no map yet.
        assert_eq!((rows(&d, "Part"), rows(&d, "End")), (1, 2));
        click(&mut d, "Game");
        assert_eq!((rows(&d, "Part"), rows(&d, "End")), (0, 1));
        d.h.get_by_label("Game").click_secondary();
        d.h.run_steps(3);
        // The `+` of the notes and the start page have the same name. The menu opens at the folder.
        let folder = d.h.get_by_label("Game").rect();
        let near = |y: f32| (y - folder.bottom()).abs();
        let all = d.h.query_all_by_label("New note").map(|n| n.rect().center());
        let at = all.min_by(|a, b| near(a.y).total_cmp(&near(b.y))).unwrap();
        d.click_at((at.x, at.y));
        settle(&mut d);
        assert_eq!(d.app().open_rel_name(), Some("Game/Untitled.md"));
        click(&mut d, "New folder…");
        assert!(d.app().dialog.is_some());
    }

    #[test]
    fn new_note_and_dropped_note_stay_in_sight() {
        let mut d = app(None, None);
        d.press(CTRL, Key::N);
        settle(&mut d);
        assert_eq!((rows(&d, "Untitled"), rows(&d, "Idea")), (1, 1));
        click(&mut d, "Game");
        let p = d.h.get_by_label("Idea").rect().center();
        d.drag((p.x, p.y), (700.0, 600.0));
        d.wait_autosave();
        settle(&mut d);
        let game = d.app().maps.maps.iter().find(|m| m.board == "Game.board").unwrap();
        assert_eq!(game.items, ["Café.md", "Idea.md", "Main.md"]);
        assert_eq!(rows(&d, "Idea"), 1);
    }

    #[test]
    fn without_maps_all_notes_are_listed() {
        let mut d = TestApp::with_files(&[("Main.md", "")]);
        d.h.state_mut().side.loose_open = false;
        d.h.run_steps(3);
        assert_eq!((rows(&d, "Notes"), rows(&d, "Main"), rows(&d, LOOSE)), (1, 1, 0));
        assert_eq!(rows(&d, "No maps yet. Press Ctrl+Shift+N to make one."), 1);
        click(&mut d, "New note");
        assert_eq!(d.app().open_rel_name(), Some("Untitled.md"));
        click(&mut d, "New map");
        assert_eq!(d.app().open_rel_name(), Some("Untitled map.board"));
        assert_eq!((rows(&d, "Notes"), rows(&d, LOOSE)), (0, 1));
        assert_eq!(rows(&d, "No notes on this map yet."), 1);
    }

    /// The `+` stands in the title of the map's notes, so the new note has to appear there.
    #[test]
    fn new_note_of_a_map_gets_a_card_on_it() {
        let mut d = app(None, None);
        click(&mut d, "Game");
        for (name, text) in [("Untitled.md", "one"), ("Untitled 2.md", "two")] {
            click(&mut d, "New note");
            assert_eq!(d.app().open_rel_name(), Some(name));
            // The cursor is in the note, and the note is in the list of the map.
            d.type_text(text);
            d.wait_autosave();
            settle(&mut d);
            assert_eq!(d.read_file(name), text);
            assert_eq!((rows(&d, GAME), rows(&d, text)), (1, 1));
        }
        let map = Canvas::parse(&d.read_file("Game.board")).unwrap();
        assert_eq!(map.nodes.len(), 4);
        for (i, a) in map.nodes.iter().enumerate() {
            assert!(map.nodes[i + 1..].iter().all(|b| !a.rect().intersects(b.rect())));
        }
    }

    #[test]
    fn new_note_of_a_map_in_a_folder_lies_next_to_it() {
        let mut d = TestApp::with_files(&[("Book/Plan.board", "")]);
        click(&mut d, "Plan");
        click(&mut d, "New note");
        assert_eq!(d.app().open_rel_name(), Some("Book/Untitled.md"));
        let map = Canvas::parse(&d.read_file("Book/Plan.board")).unwrap();
        assert_eq!(map.nodes[0].content, NodeContent::File { file: "Book/Untitled.md".into() });
    }

    #[test]
    fn tag_lists_its_files_in_place_of_the_map() {
        let mut card = Canvas::default();
        let content = NodeContent::Text { text: "plan #place".into() };
        card.add_node(Pos2::ZERO, vec2(240.0, 100.0), content);
        card.add_node(
            pos2(0.0, 300.0),
            vec2(240.0, 100.0),
            NodeContent::File { file: "Empty.md".into() },
        );
        let files = [
            ("Main.md", "#hero"),
            ("Café.md", "#place/room"),
            ("Empty.md", ""),
            ("Map.board", &card.to_json()),
        ];
        let mut d = TestApp::with_files(&files);
        d.h.state_mut().side.loose_open = false;
        click(&mut d, "Map");
        assert_eq!((rows(&d, "Empty"), rows(&d, "Café")), (1, 0));
        click(&mut d, "#place");
        // Café carries a tag below it, and the map has the tag in a text card.
        assert_eq!((rows(&d, "Notes with #place"), rows(&d, "Café"), rows(&d, "Map")), (1, 1, 2));
        assert_eq!((rows(&d, "Empty"), rows(&d, "Main")), (0, 0));
        click(&mut d, "Café");
        assert_eq!(d.app().open_rel_name(), Some("Café.md"));
        assert_eq!(rows(&d, "Notes with #place"), 1);
        click(&mut d, "#hero");
        assert_eq!((rows(&d, "Main"), rows(&d, "Café")), (1, 0));
        click(&mut d, "Clear the tag");
        assert_eq!((rows(&d, "Notes in Map"), rows(&d, "Empty")), (1, 1));
        // The tag itself lets go too, and so does opening a map.
        click(&mut d, "#place");
        click(&mut d, "#place");
        assert_eq!(d.app().side.tag, None);
        click(&mut d, "#hero");
        click(&mut d, "Map");
        assert_eq!((d.app().side.tag.as_ref(), rows(&d, "Empty")), (None, 1));
    }

    #[test]
    fn tag_that_is_gone_frees_the_list() {
        let mut d = TestApp::with_files(&[("Main.md", "#old")]);
        click(&mut d, "#old");
        assert_eq!(rows(&d, "Notes with #old"), 1);
        std::fs::write(d.dir.path().join("Main.md"), "#new").unwrap();
        d.h.state_mut().apply(Action::Create(String::new(), dungeon::core::vault::EntryKind::Note));
        settle(&mut d);
        assert_eq!((rows(&d, "#old"), rows(&d, "Notes with #old"), rows(&d, "#new")), (0, 0, 1));
        assert_eq!(rows(&d, "Notes"), 1);
    }

    /// Otherwise the list would jump to the tag by itself, long after it was forgotten.
    #[test]
    fn tag_that_comes_back_is_not_chosen_again() {
        let mut d = TestApp::with_files(&[("Main.md", "#old")]);
        click(&mut d, "#old");
        for text in ["", "#old"] {
            std::fs::write(d.dir.path().join("Main.md"), text).unwrap();
            act(&mut d, Action::CreateNamed("x".into()));
        }
        assert_eq!((rows(&d, "#old"), rows(&d, "Notes with #old")), (1, 0));
    }

    #[test]
    fn open_document_is_always_in_the_lists() {
        let mut d =
            TestApp::with_files(&[("Main.md", "#place"), ("Café.md", "#place"), ("Empty.md", "")]);
        click(&mut d, "#place");
        act(&mut d, Action::Open("Café.md".into()));
        assert_eq!((rows(&d, "Notes with #place"), rows(&d, "Café")), (1, 1));
        // It does not carry the tag, so the list of the tag would hide it.
        act(&mut d, Action::Open("Empty.md".into()));
        assert_eq!((rows(&d, "Notes with #place"), rows(&d, "Empty")), (0, 1));
        click(&mut d, "#place");
        d.press(CTRL, Key::N);
        settle(&mut d);
        assert_eq!((rows(&d, "Notes with #place"), rows(&d, "Untitled")), (0, 1));
    }

    #[test]
    fn deleted_map_makes_way_for_another_map_of_the_note() {
        let mut d = app(None, None);
        d.h.state_mut().remove = |path| std::fs::remove_file(path).map_err(|e| e.to_string());
        click(&mut d, "Game");
        click(&mut d, "Café");
        act(&mut d, Action::Delete("Game.board".into()));
        assert_eq!((rows(&d, GAME), rows(&d, FILM), rows(&d, "Café")), (0, 1, 1));
    }

    #[test]
    fn many_tags_are_shown_on_request() {
        let text: String = (10..30).map(|i| format!("#t{i} ")).collect();
        let mut d = TestApp::with_files(&[("Main.md", text.as_str())]);
        settle(&mut d);
        assert_eq!((rows(&d, "#t21"), rows(&d, "#t22"), rows(&d, "+8")), (1, 0, 1));
        click(&mut d, "+8");
        assert_eq!((rows(&d, "#t29"), rows(&d, "+8")), (1, 0));
    }

    #[test]
    fn renamed_map_keeps_its_list_and_a_deleted_one_leaves_none() {
        let mut d = app(None, None);
        d.h.state_mut().remove = |path| std::fs::remove_file(path).map_err(|e| e.to_string());
        click(&mut d, "Game");
        click(&mut d, "Main");
        act(&mut d, Action::AskRename("Game.board".into()));
        d.type_text("Novel");
        d.press(NONE, Key::Enter);
        settle(&mut d);
        assert_eq!((rows(&d, "Notes in Novel"), rows(&d, "Main")), (1, 1));
        act(&mut d, Action::Delete("Novel.board".into()));
        assert_eq!((rows(&d, "Novel"), rows(&d, "Notes in Novel")), (0, 0));
        assert_eq!(rows(&d, "Film"), 1);
    }

    #[test]
    fn another_folder_starts_afresh_but_keeps_the_folder_group() {
        let mut d = app(None, None);
        click(&mut d, "Game");
        d.h.state_mut().settings.folders_open = true;
        d.h.state_mut().side.loose_open = true;
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("Game.board"), "").unwrap();
        std::fs::write(other.path().join("New.md"), "").unwrap();
        act(&mut d, Action::OpenVault(other.path().to_owned()));
        // A map with the same name here is another map.
        assert_eq!((d.app().settings.map.as_ref(), rows(&d, GAME)), (None, 0));
        assert!(d.app().settings.folders_open && !d.app().side.loose_open);
    }

    #[test]
    fn search_box_opens_the_search() {
        let mut d = app(None, None);
        click(&mut d, "Search or open");
        assert!(d.app().palette.is_some());
        d.press(NONE, Key::Escape);
        assert!(d.app().palette.is_none());
    }

    #[test]
    fn long_names_stay_inside_the_sidebar() {
        let name = "a long name ".repeat(12);
        let (note, map) = (format!("{name}.md"), format!("{name}map.board"));
        let mut d =
            TestApp::with_files(&[(&note, "#thenameofatagcanbeverylongsometimestoo"), (&map, "")]);
        d.h.state_mut().apply(Action::Open(map));
        settle(&mut d);
        let all = d.h.query_all_by_label_contains("long").map(|n| n.rect());
        for rect in all.filter(|r| r.left() < 260.0) {
            assert!(rect.right() <= 260.0, "{rect:?}");
        }
        d.press(CTRL_SHIFT, Key::N);
        assert!(d.app().status.is_none());
    }
}

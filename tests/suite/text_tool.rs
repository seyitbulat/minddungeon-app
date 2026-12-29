use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::{Canvas, NodeContent};
use dungeon::core::rename::{below_title, note_name};
use dungeon::core::vault::Vault;
use dungeon::ui::app::Action;
use dungeon::ui::canvas_view::Tool;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::kittest::Queryable as _;

const NONE: Modifiers = Modifiers::NONE;
const TO_NOTE: &str = "Turn into note";

fn text(s: &str) -> NodeContent {
    NodeContent::Text { text: s.into() }
}

fn file(s: &str) -> NodeContent {
    NodeContent::File { file: s.into() }
}

/// An empty map with the text tool in hand.
fn with_text_tool(files: &[(&str, &str)]) -> TestApp {
    let mut d = TestApp::with_files(files);
    d.press(CTRL_SHIFT, Key::N);
    d.press(NONE, Key::T);
    assert_eq!(d.canvas_view().tool, Tool::Text);
    d
}

fn write(d: &mut TestApp, at: (f32, f32), s: &str) {
    d.click_at(at);
    d.h.run_steps(2);
    assert!(d.canvas_view().editing.is_some(), "no card opened at {at:?}");
    d.type_text(s);
}

fn open_map(files: &[(&str, &str)], rel: &str, canvas: &Canvas) -> TestApp {
    let json = canvas.to_json();
    let mut files = files.to_vec();
    files.push((rel, &json));
    let mut d = TestApp::with_files(&files);
    d.h.state_mut().apply(Action::Open(rel.into()));
    d.h.run_steps(3);
    d.press(NONE, Key::V);
    d
}

fn contents(d: &TestApp) -> Vec<NodeContent> {
    d.canvas_view().canvas.nodes.iter().map(|n| n.content.clone()).collect()
}

/// Names in the folder of the test, sorted.
fn names(d: &TestApp) -> Vec<String> {
    let all = std::fs::read_dir(d.dir.path()).unwrap();
    let mut names: Vec<String> =
        all.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn press_button(d: &mut TestApp, label: &str) {
    let at = d.h.get_by_label(label).rect().center();
    d.click_at((at.x, at.y));
    d.h.run_steps(3);
}

/// Two text cards and a note card, joined by arrows: 1 -> 2 -> 3.
fn three_cards() -> Canvas {
    let mut c = Canvas::default();
    let size = vec2(240.0, 100.0);
    let a = c.add_node(pos2(-400.0, -50.0), size, text("Café\nbusy"));
    let b = c.add_node(pos2(-130.0, -50.0), size, text("Key"));
    let n = c.add_node(pos2(140.0, -50.0), size, file("Home.md"));
    c.connect(a, b);
    c.connect(b, n);
    c
}

/// Screen points on the three cards.
fn on_cards(d: &TestApp) -> [(f32, f32); 3] {
    let v = d.canvas_view();
    // The canvas fills what the sidebar and the toolbar leave: find its center with a card.
    let view = eframe::egui::Rect::from_min_max(pos2(260.0, 56.0), pos2(1200.0, 800.0));
    [0, 1, 2].map(|i| {
        let p = v.camera.to_screen(v.canvas.nodes[i].rect().center(), view);
        (p.x, p.y)
    })
}

mod tool {
    use super::*;

    #[test]
    fn one_click_opens_a_card_where_it_lands() {
        let mut d = with_text_tool(&[]);
        write(&mut d, (600.0, 300.0), "Field, River");
        d.press(NONE, Key::Escape);
        assert_eq!(contents(&d), [text("Field, River")]);
        assert_eq!((d.canvas_view().editing, d.canvas_view().tool), (None, Tool::Text));
        d.wait_autosave();
        assert!(d.read_file("Untitled map.board").contains("Field, River"));
    }

    #[test]
    fn toolbar_has_the_tool() {
        let mut d = TestApp::with_files(&[]);
        d.press(CTRL_SHIFT, Key::N);
        press_button(&mut d, "Text");
        assert_eq!(d.canvas_view().tool, Tool::Text);
        d.press(NONE, Key::F1);
        d.h.get_by_label("P, E, T, V, A");
        d.h.get_by_label("N");
    }

    /// The hand is never quite still: a pen that slips draws a short line, not a point.
    #[test]
    fn a_pen_tap_counts_however_far_it_slips() {
        let mut first = None;
        for slip in [0.0, 5.0, 9.0, 14.0, 40.0] {
            let mut d = with_text_tool(&[]);
            let path =
                [(600.0, 300.0, 0.2), (600.0 + slip * 0.5, 300.0, 0.5), (600.0 + slip, 302.0, 0.3)];
            d.pen(&path);
            d.type_text("pencil");
            d.press(NONE, Key::Escape);
            assert_eq!(contents(&d), [text("pencil")], "slip {slip}");
            assert!(d.canvas_view().canvas.strokes.is_empty());
            // The card belongs to the point where the pen came down.
            let at = d.canvas_view().canvas.nodes[0].rect().min;
            assert_eq!(*first.get_or_insert(at), at, "slip {slip}");
        }
    }

    #[test]
    fn a_tap_within_one_frame_counts() {
        let mut d = with_text_tool(&[]);
        let pos = Pos2::new(600.0, 300.0);
        let button = |pressed| {
            let button = PointerButton::Primary;
            Event::PointerButton { pos, button, pressed, modifiers: NONE }
        };
        let events = [Event::PointerMoved(pos), button(true), button(false), Event::PointerGone];
        d.h.input_mut().events.extend(events);
        d.h.run_steps(3);
        d.type_text("quick");
        assert_eq!(contents(&d), [text("quick")]);
    }

    #[test]
    fn the_next_click_starts_the_next_card() {
        let mut d = with_text_tool(&[]);
        write(&mut d, (500.0, 200.0), "one");
        write(&mut d, (500.0, 400.0), "two");
        // Nothing was written here, so nothing stays.
        d.click_at((800.0, 600.0));
        d.click_at((900.0, 200.0));
        d.press(NONE, Key::Escape);
        assert_eq!(contents(&d), [text("one"), text("two")]);
        d.press(CTRL, Key::Z);
        assert_eq!(contents(&d), [text("one")]);
        d.press(CTRL, Key::Z);
        assert!(contents(&d).is_empty());
    }

    #[test]
    fn cards_that_exist_are_edited_and_notes_are_left_alone() {
        let mut d = open_map(&[("Home.md", "")], "h.board", &three_cards());
        let [a, _, note] = on_cards(&d);
        d.press(NONE, Key::T);
        write(&mut d, a, "x");
        d.press(NONE, Key::Escape);
        assert!(matches!(&contents(&d)[0], NodeContent::Text { text } if text.contains('x')));
        d.click_at(note);
        d.h.run_steps(2);
        assert_eq!(d.canvas_view().editing, None);
        assert_eq!(d.app().open_rel_name(), Some("h.board"));
        assert_eq!(contents(&d).len(), 3);
    }

    #[test]
    fn a_press_that_is_given_up_opens_nothing() {
        let mut d = with_text_tool(&[]);
        let at = Pos2::new(600.0, 300.0);
        for key in [Key::Escape, Key::V] {
            d.press(NONE, Key::T);
            d.h.event(Event::PointerMoved(at));
            d.pointer_button(at, true);
            d.h.run_steps(2);
            d.press(NONE, key);
            d.pointer_button(at, false);
            d.h.run_steps(2);
            assert_eq!((d.canvas_view().editing, contents(&d).len()), (None, 0), "{key:?}");
        }
        // Space moves the map, and a press on the toolbar is not a press on the map.
        d.press(NONE, Key::T);
        d.h.key_down(Key::Space);
        d.drag((600.0, 300.0), (700.0, 300.0));
        d.h.key_up(Key::Space);
        d.h.run_steps(2);
        let toolbar = d.h.get_by_label("Text").rect().center();
        d.drag((toolbar.x, toolbar.y), (600.0, 300.0));
        assert_eq!((d.canvas_view().editing, contents(&d).len()), (None, 0));
    }

    #[test]
    fn a_pen_can_double_tap_a_note_open() {
        let mut d = open_map(&[("Home.md", "")], "h.board", &three_cards());
        let [.., (x, y)] = on_cards(&d);
        d.pen(&[(x, y, 0.3), (x + 2.0, y, 0.5)]);
        d.pen(&[(x + 9.0, y + 9.0, 0.3), (x + 10.0, y + 9.0, 0.5)]);
        d.h.run_steps(2);
        assert_eq!(d.app().open_rel_name(), Some("Home.md"));
    }
}

mod to_note {
    use super::*;

    #[test]
    fn text_just_written_becomes_a_note() {
        let mut d = with_text_tool(&[("a.md", "")]);
        write(&mut d, (600.0, 300.0), "# Café: old\nSecond line #game");
        let before = d.canvas_view().canvas.nodes[0].clone();
        // While the cursor is still in the card.
        press_button(&mut d, TO_NOTE);
        assert_eq!(d.read_file("Café old.md"), "# Café: old\nSecond line #game");
        let after = d.canvas_view().canvas.nodes[0].clone();
        assert_eq!(after.content, file("Café old.md"));
        assert_eq!((after.id, after.rect()), (before.id, before.rect()));
        // The map stays open and is already saved, and the note is in the list.
        assert_eq!(d.app().open_rel_name(), Some("Untitled map.board"));
        let saved = Canvas::parse(&d.read_file("Untitled map.board")).unwrap();
        assert_eq!(saved.nodes[0].content, file("Café old.md"));
        assert!(d.app().scan.entries.iter().any(|e| e.rel == "Café old.md"));
        assert_eq!(d.app().status, None);
    }

    #[test]
    fn selected_cards_become_notes_and_keep_their_arrows() {
        let map = three_cards();
        let mut d = open_map(&[("Home.md", "home")], "h.board", &map);
        d.drag((275.0, 70.0), (1190.0, 780.0));
        assert_eq!(d.canvas_view().selection.len(), 3);
        d.press(NONE, Key::N);
        assert_eq!(contents(&d), [file("Café.md"), file("Key.md"), file("Home.md")]);
        assert_eq!(d.canvas_view().canvas.edges, map.edges);
        assert_eq!(
            (d.read_file("Café.md").as_str(), d.read_file("Home.md").as_str()),
            ("Café\nbusy", "home")
        );
        assert_eq!(names(&d), ["Café.md", "Home.md", "Key.md", "h.board"]);
        // One step back brings both texts; the notes stay, nothing that was written is deleted.
        d.press(CTRL, Key::Z);
        assert_eq!(d.canvas_view().canvas, map);
        assert_eq!(names(&d).len(), 4);
        d.press(CTRL, Key::Y);
        assert_eq!(contents(&d)[0], file("Café.md"));
    }

    #[test]
    fn existing_notes_are_never_overwritten() {
        let mut c = Canvas::default();
        for y in [-200.0, 0.0] {
            c.add_node(pos2(-120.0, y), vec2(240.0, 100.0), text("DOOR\nnew"));
        }
        let mut d = open_map(&[("door.md", "old")], "h.board", &c);
        d.drag((275.0, 70.0), (1190.0, 780.0));
        d.press(NONE, Key::N);
        assert_eq!(contents(&d), [file("DOOR 2.md"), file("DOOR 3.md")]);
        assert_eq!(d.read_file("door.md"), "old");
        assert_eq!(d.read_file("DOOR 3.md"), "DOOR\nnew");
    }

    #[test]
    fn note_goes_next_to_the_map_and_can_be_nameless() {
        let mut c = Canvas::default();
        c.add_node(pos2(-120.0, -50.0), vec2(240.0, 100.0), text("***\n???"));
        let mut d = open_map(&[], "Game/h.board", &c);
        d.drag((275.0, 70.0), (1190.0, 780.0));
        d.press(NONE, Key::N);
        assert_eq!(contents(&d), [file("Game/Untitled.md")]);
        assert_eq!(d.read_file("Game/Untitled.md"), "***\n???");
    }

    #[test]
    fn text_stays_in_the_card_if_the_note_cannot_be_made() {
        let mut c = Canvas::default();
        c.add_node(pos2(-120.0, -50.0), vec2(240.0, 100.0), text("Café"));
        let mut d = open_map(&[], "Game/h.board", &c);
        d.drag((275.0, 70.0), (1190.0, 780.0));
        std::fs::remove_dir_all(d.dir.path().join("Game")).unwrap();
        d.press(NONE, Key::N);
        assert_eq!(contents(&d), [text("Café")]);
        assert!(d.app().status.as_ref().unwrap().starts_with("Could not create the file"));
    }

    #[test]
    fn button_is_shown_only_with_a_text_card() {
        let mut d = open_map(&[("Home.md", "")], "h.board", &three_cards());
        let ready = |d: &TestApp| d.h.query_by_label(TO_NOTE).is_some();
        let [a, _, note] = on_cards(&d);
        assert!(!ready(&d));
        d.click_at(note);
        d.h.run_steps(1);
        assert!(!ready(&d));
        d.click_at(a);
        d.h.run_steps(1);
        assert!(ready(&d));
        d.press(NONE, Key::P);
        d.h.run_steps(1);
        assert!(!ready(&d));
        // An empty card is not a text yet.
        d.press(NONE, Key::T);
        d.click_at((700.0, 700.0));
        d.h.run_steps(2);
        assert!(!ready(&d));
        d.type_text("x");
        assert!(ready(&d));
    }

    /// `N` and `Delete` right after typing: the first makes a note, the second must do nothing.
    #[test]
    fn a_finished_card_waits_for_its_note_without_being_selected() {
        let mut d = with_text_tool(&[]);
        write(&mut d, (600.0, 300.0), "Note N");
        d.press(NONE, Key::N);
        assert_eq!(names(&d), ["Untitled map.board"]);
        d.press(NONE, Key::Escape);
        d.press(NONE, Key::Delete);
        assert_eq!(contents(&d), [text("Note N")]);
        d.press(NONE, Key::N);
        assert_eq!(contents(&d), [file("Note N.md")]);
        // It is a note now: nothing more to turn.
        d.press(NONE, Key::N);
        assert_eq!(names(&d), ["Note N.md", "Untitled map.board"]);
    }

    /// The click that ends the writing decides: on another card it picks that one.
    #[test]
    fn only_the_card_clicked_after_writing_turns() {
        let mut d = open_map(&[("Home.md", "")], "h.board", &three_cards());
        let [a, b, _] = on_cards(&d);
        d.double_click(a);
        d.type_text("x");
        d.click_at(b);
        d.press(NONE, Key::N);
        assert_eq!(names(&d), ["Home.md", "Key.md", "h.board"]);
        d.press(NONE, Key::Escape);
        d.press(NONE, Key::N);
        assert_eq!(names(&d).len(), 3);
        // On empty space it only ends the writing.
        d.double_click(a);
        d.type_text("x");
        d.click_at((700.0, 700.0));
        d.press(NONE, Key::N);
        assert_eq!(names(&d).len(), 4);
        assert!(contents(&d).iter().all(|c| matches!(c, NodeContent::File { .. })));
    }

    #[test]
    fn a_note_dropped_after_writing_ends_the_wait() {
        let mut d = with_text_tool(&[("a.md", "")]);
        write(&mut d, (600.0, 300.0), "one");
        d.press(NONE, Key::Escape);
        let a = d.h.get_by_label("a").rect().center();
        d.drag((a.x, a.y), (900.0, 600.0));
        assert_eq!(contents(&d), [text("one"), file("a.md")]);
        d.press(NONE, Key::N);
        assert_eq!(names(&d), ["Untitled map.board", "a.md"]);
    }

    #[test]
    fn a_card_written_before_something_else_is_forgotten() {
        let quiet = |d: &mut TestApp, why: &str| {
            d.press(NONE, Key::N);
            assert!(names(d).iter().all(|n| !n.ends_with(".md")), "{why}");
        };
        let mut d = with_text_tool(&[]);
        write(&mut d, (600.0, 300.0), "one");
        d.press(NONE, Key::Escape);
        d.press(NONE, Key::V);
        d.click_at((900.0, 600.0));
        quiet(&mut d, "a click elsewhere");
        // The ids start again after an undo, and an outside change can give them to other cards.
        d.press(NONE, Key::T);
        write(&mut d, (600.0, 500.0), "two");
        d.press(NONE, Key::Escape);
        d.press(CTRL, Key::Z);
        d.press(CTRL, Key::Y);
        quiet(&mut d, "undo and redo");
        write(&mut d, (600.0, 700.0), "three");
        d.press(NONE, Key::Escape);
        d.wait_autosave();
        let theirs = d.read_file("Untitled map.board").replace("three", "other");
        std::fs::write(d.dir.path().join("Untitled map.board"), theirs).unwrap();
        d.h.event(Event::WindowFocused(false));
        d.h.input_mut().focused = false;
        d.h.run_steps(2);
        d.h.input_mut().focused = true;
        d.h.run_steps(2);
        assert_eq!(contents(&d).last(), Some(&text("other")));
        quiet(&mut d, "an outside change");
    }
}

mod core {
    use super::*;

    #[test]
    fn name_comes_from_the_first_usable_line() {
        let long = "letter ".repeat(20);
        let cases = [
            ("Café", Some("Café")),
            ("\n\n  ## Dark forest  \ntext", Some("Dark forest")),
            ("- [ ] buy milk", Some("buy milk")),
            ("**bold** and [[Link|name]]", Some("bold and Link name")),
            ("Time 10:30/11?", Some("Time 10 30 11")),
            ("...\nnext", Some("next")),
            ("con\nsecond", Some("second")),
            ("v1.2.", Some("v1.2")),
            ("a\tb", Some("a b")),
            ("🙂 smile", Some("🙂 smile")),
            ("", None),
            ("***\n???", None),
            (long.as_str(), Some("letter letter letter letter letter letter letter letter")),
        ];
        for (text, name) in cases {
            assert_eq!(note_name(text).as_deref(), name, "{text:?}");
        }
        assert_eq!(note_name(&"ş".repeat(200)).unwrap(), "ş".repeat(60));
    }

    #[test]
    fn card_does_not_say_its_title_twice() {
        let long = format!("{}end", "letter ".repeat(12));
        let name = note_name(&long).unwrap();
        let cases = [
            ("Café open", "Café open?\nKey", "Key"),
            ("Café open", "Café open?", ""),
            ("Café", "Café\nbusy", "busy"),
            ("Café", "Café busy", "Café busy"),
            ("Café 2", "Café?\nbusy", "Café?\nbusy"),
            // The end of this line is not in the title.
            (name.as_str(), long.as_str(), long.as_str()),
            ("Café", "", ""),
        ];
        for (title, preview, body) in cases {
            assert_eq!(below_title(title, preview), body, "{title:?} {preview:?}");
        }
    }

    #[test]
    fn new_note_takes_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        vault.write("Café.md", "old").unwrap();
        assert_eq!(vault.create_note("", "Café", "new").unwrap(), "Café 2.md");
        assert_eq!(vault.create_note("", "Café", "newest").unwrap(), "Café 3.md");
        assert_eq!(vault.read("Café.md").unwrap(), "old");
        assert_eq!(vault.read("Café 2.md").unwrap(), "new");
        assert!(vault.create_note("gone", "Café", "x").is_err());
    }
}

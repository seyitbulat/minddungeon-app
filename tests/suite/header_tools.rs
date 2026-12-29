use crate::common::{CTRL_SHIFT, TestApp, launch};
use dungeon::core::camera::Camera;
use dungeon::core::canvas::{Canvas, Ink, NodeContent};
use dungeon::ui::app::{Action, OpenDoc};
use dungeon::ui::canvas_view::Tool;
use dungeon::ui::name_dialog::Ask;
use dungeon::ui::settings::Settings;
use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit, Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const NONE: Modifiers = Modifiers::NONE;
/// What the sidebar and the header leave for the map in the test window.
const MAP: Rect = Rect::from_min_max(pos2(260.0, 56.0), pos2(1200.0, 800.0));

fn new_map(files: &[(&str, &str)]) -> TestApp {
    let mut d = TestApp::with_files(files);
    d.press(CTRL_SHIFT, Key::N);
    d.h.run_steps(3);
    d
}

fn open(d: &mut TestApp, rel: &str) {
    d.h.state_mut().apply(Action::Open(rel.into()));
    d.h.run_steps(10);
}

fn rect(d: &TestApp, label: &str) -> Rect {
    d.h.get_by_label(label).rect()
}

fn click(d: &mut TestApp, label: &str) {
    let at = rect(d, label).center();
    d.click_at((at.x, at.y));
    d.h.run_steps(3);
}

fn shown(d: &TestApp, label: &str) -> bool {
    d.h.query_by_label(label).is_some()
}

fn enabled(d: &TestApp, label: &str) -> bool {
    !d.h.get_by_label(label).accesskit_node().is_disabled()
}

fn strokes(d: &TestApp) -> usize {
    d.canvas_view().canvas.strokes.len()
}

fn cards(contents: &[(f32, f32, NodeContent)]) -> String {
    let mut c = Canvas::default();
    for (x, y, content) in contents {
        c.add_node(pos2(*x, *y), vec2(240.0, 100.0), content.clone());
    }
    c.to_json()
}

fn text(s: &str) -> NodeContent {
    NodeContent::Text { text: s.into() }
}

fn screen(d: &TestApp, card: usize) -> Rect {
    let v = d.canvas_view();
    v.camera.rect_to_screen(v.canvas.nodes[card].rect(), MAP)
}

mod header {
    use super::*;

    #[test]
    fn zoom_goes_from_level_to_level() {
        let mut c = Camera::default();
        let mut seen = vec![];
        for _ in 0..8 {
            c.step_zoom(true);
            seen.push(c.zoom);
        }
        assert_eq!(seen, [1.25, 1.5, 2.0, 3.0, 5.0, 8.0, 8.0, 8.0]);
        for (zoom, closer, want) in [
            (1.0, false, 0.75),
            (0.1, false, 0.1),
            (0.1, true, 0.25),
            (1.1, true, 1.25),
            (1.1, false, 1.0),
            // As good as there already.
            (1.2499, true, 1.5),
            (1.0001, false, 0.75),
        ] {
            c.zoom = zoom;
            c.step_zoom(closer);
            assert_eq!(c.zoom, want, "{zoom} {closer}");
        }
    }

    #[test]
    fn says_what_is_open_and_whether_it_is_saved() {
        let mut d = TestApp::with_files(&[("Café.md", "")]);
        assert!(!shown(&d, "Saved"));
        open(&mut d, "Café.md");
        assert!(shown(&d, "Café · Rename…") && shown(&d, "Saved"));
        d.type_text("one");
        assert!(shown(&d, "Saving…"));
        d.wait_autosave();
        assert!(shown(&d, "Saved"));
        d.press(CTRL_SHIFT, Key::N);
        d.h.run_steps(3);
        assert!(shown(&d, "Untitled map · Rename…") && shown(&d, "Saved"));
        d.pen(&[(600.0, 300.0, 0.5), (700.0, 300.0, 0.5)]);
        assert!(shown(&d, "Saving…"));
        d.wait_autosave();
        assert!(shown(&d, "Saved"));
        click(&mut d, "Untitled map · Rename…");
        let ask = &d.app().dialog.as_ref().unwrap().ask;
        assert!(matches!(ask, Ask::Rename(rel) if rel == "Untitled map.board"));
    }

    #[test]
    fn undo_and_redo_have_buttons() {
        let mut d = new_map(&[]);
        assert!(!enabled(&d, "Undo") && !enabled(&d, "Redo"));
        d.pen(&[(600.0, 300.0, 0.5), (700.0, 300.0, 0.5)]);
        assert!(enabled(&d, "Undo"));
        click(&mut d, "Undo");
        assert_eq!((strokes(&d), enabled(&d, "Undo"), enabled(&d, "Redo")), (0, false, true));
        click(&mut d, "Redo");
        assert_eq!((strokes(&d), enabled(&d, "Redo")), (1, false));
    }

    #[test]
    fn undo_button_takes_back_the_text_being_written() {
        let mut d = new_map(&[]);
        d.press(NONE, Key::T);
        d.click_at((600.0, 300.0));
        d.h.run_steps(2);
        d.type_text("one");
        click(&mut d, "Undo");
        assert!(d.canvas_view().canvas.nodes.is_empty());
        click(&mut d, "Redo");
        assert_eq!(d.canvas_view().canvas.nodes[0].content, text("one"));
    }

    #[test]
    fn zoom_has_buttons() {
        let mut d = new_map(&[]);
        let center = d.canvas_view().camera.center;
        click(&mut d, "Zoom in");
        assert_eq!(d.canvas_view().camera.zoom, 1.25);
        click(&mut d, "Zoom out");
        click(&mut d, "Zoom out");
        assert_eq!(d.canvas_view().camera.zoom, 0.75);
        click(&mut d, "75%");
        assert_eq!(d.canvas_view().camera, Camera { center, zoom: 1.0 });
        assert!(shown(&d, "100%"));
    }

    #[test]
    fn note_leads_back_to_its_map_and_can_be_read() {
        let map = cards(&[(0.0, 0.0, NodeContent::File { file: "Café.md".into() })]);
        let mut d =
            TestApp::with_files(&[("Café.md", "**old**"), ("Idea.md", ""), ("Game.board", &map)]);
        open(&mut d, "Café.md");
        click(&mut d, "Read");
        assert!(matches!(&d.app().open, OpenDoc::Note(v) if v.reading));
        click(&mut d, "Write");
        assert!(matches!(&d.app().open, OpenDoc::Note(v) if !v.reading));
        // The cursor is back in the text.
        d.type_text("x");
        d.wait_autosave();
        assert!(d.read_file("Café.md").contains('x'));
        // The map stays in hand, but this note is not on it.
        open(&mut d, "Idea.md");
        assert!(!shown(&d, "Back to Game"));
        open(&mut d, "Café.md");
        click(&mut d, "Back to Game");
        assert_eq!(d.app().open_rel_name(), Some("Game.board"));
        assert!(!shown(&d, "Read") && !shown(&d, "Back to Game"));
    }

    #[test]
    fn question_mark_shows_the_shortcuts() {
        let mut d = new_map(&[]);
        click(&mut d, "?");
        assert!(d.app().help);
        d.press(NONE, Key::Escape);
        assert!(!d.app().help);
    }

    #[test]
    fn long_map_name_leaves_room_for_the_title() {
        let map =
            cards(&[(0.0, 0.0, NodeContent::File { file: "What lies behind the café.md".into() })]);
        let name = format!("{}.board", "a long name ".repeat(14).trim());
        let mut d = TestApp::with_files(&[("What lies behind the café.md", ""), (&name, &map)]);
        d.h.set_size(vec2(1000.0, 600.0));
        open(&mut d, "What lies behind the café.md");
        assert!(rect(&d, "What lies behind the café · Rename…").width() > 200.0);
        let back = d.h.get_by_label_contains("Back to").rect();
        assert!(back.width() < 330.0, "{back:?}");
    }

    #[test]
    fn long_title_leaves_room_for_the_buttons() {
        let name = format!("{}.board", "a long name ".repeat(14).trim());
        let mut d = TestApp::with_files(&[(&name, "")]);
        d.h.set_size(vec2(760.0, 500.0));
        open(&mut d, &name);
        let title = d.h.query_all_by_label_contains("a long name").map(|n| n.rect());
        let title = title.max_by(|a, b| a.left().total_cmp(&b.left())).unwrap();
        assert!(title.right() < rect(&d, "Undo").left(), "{title:?}");
        assert!(rect(&d, "?").right() <= 760.0);
    }
}

mod tools {
    use super::*;

    #[test]
    fn every_tool_has_a_button_and_only_the_pen_has_colours() {
        let mut d = new_map(&[]);
        for (name, tool) in [
            ("Eraser", Tool::Eraser),
            ("Text", Tool::Text),
            ("Select", Tool::Select),
            ("Arrow", Tool::Arrow),
        ] {
            click(&mut d, name);
            assert_eq!(d.canvas_view().tool, tool);
            assert!(!shown(&d, "Red") && !shown(&d, "Thick"), "{name}");
        }
        click(&mut d, "Pen");
        click(&mut d, "Red");
        click(&mut d, "Thick");
        assert_eq!((d.canvas_view().ink, d.canvas_view().width), (Ink::Red, 10.0));
        d.pen(&[(600.0, 300.0, 0.5), (700.0, 300.0, 0.5)]);
        let stroke = &d.canvas_view().canvas.strokes[0];
        assert_eq!((stroke.ink, stroke.width), (Ink::Red, 10.0));
    }

    #[test]
    fn nothing_is_drawn_through_the_tools() {
        let mut d = new_map(&[]);
        let on = rect(&d, "Text").center();
        // Between two buttons too.
        for x in [on.x, on.x + 38.0] {
            d.pen(&[(x, on.y, 0.5), (x, on.y - 300.0, 0.5)]);
            assert_eq!(strokes(&d), 0);
        }
        d.press(NONE, Key::P);
        let camera = d.canvas_view().camera;
        d.h.event(Event::PointerMoved(on));
        let (unit, delta) = (MouseWheelUnit::Point, vec2(0.0, 60.0));
        d.h.event(Event::MouseWheel { unit, delta, modifiers: NONE });
        d.h.run_steps(10);
        assert_eq!(d.canvas_view().camera, camera);
        // A stroke that began on the map goes on under them.
        d.pen(&[(on.x, 300.0, 0.5), (on.x, on.y, 0.5), (on.x + 20.0, on.y + 40.0, 0.5)]);
        assert_eq!(strokes(&d), 1);
        assert_eq!(d.canvas_view().canvas.strokes[0].points.len(), 3);
    }

    #[test]
    fn map_reaches_the_edges() {
        let mut d = new_map(&[]);
        for x in [262.0, 1196.0] {
            d.pen(&[(x, 58.0, 0.5), (700.0, 300.0, 0.5)]);
        }
        d.pen(&[(262.0, 797.0, 0.5), (300.0, 700.0, 0.5)]);
        assert_eq!(strokes(&d), 3);
    }

    #[test]
    fn tools_rest_behind_a_dialog() {
        let mut d = new_map(&[]);
        let at = rect(&d, "Text").center();
        d.press(NONE, Key::F1);
        d.click_at((at.x, at.y));
        assert_eq!(d.canvas_view().tool, Tool::Pen);
    }

    /// A card can lie under the tools, where nobody sees it.
    #[test]
    fn arrow_let_go_over_the_tools_joins_nothing() {
        let map = cards(&[(-300.0, -250.0, text("a")), (-300.0, 280.0, text("b"))]);
        let mut d = TestApp::with_files(&[("h.board", &map)]);
        open(&mut d, "h.board");
        d.press(NONE, Key::A);
        let (from, to) = (screen(&d, 0).center(), rect(&d, "Pen").center());
        assert!(screen(&d, 1).contains(to));
        d.drag((from.x, from.y), (to.x, to.y));
        assert!(d.canvas_view().canvas.edges.is_empty());
        let free = screen(&d, 1).left_top() + vec2(6.0, 6.0);
        d.drag((from.x, from.y), (free.x, free.y));
        assert_eq!(d.canvas_view().canvas.edges.len(), 1);
    }

    /// The program must not end because its window got small.
    #[test]
    fn no_window_is_too_small() {
        let map = cards(&[(-100.0, -200.0, text("Café"))]);
        let mut d = TestApp::with_files(&[("Café.md", ""), ("h.board", &map)]);
        for rel in ["h.board", "Café.md"] {
            open(&mut d, rel);
            if let OpenDoc::Canvas(v) = &mut d.h.state_mut().open {
                v.tool = Tool::Select;
                let id = v.canvas.nodes[0].id;
                v.selection.insert(id);
            }
            for side in [900.0, 400.0, 280.0, 270.0, 262.0, 215.0, 120.0, 40.0, 1.0] {
                for size in [vec2(side, 700.0), vec2(900.0, side), vec2(side, side)] {
                    d.h.set_size(size);
                    for key in [Key::F1, Key::Escape] {
                        d.press(NONE, key);
                    }
                }
            }
            d.h.set_size(vec2(1200.0, 800.0));
            d.h.run_steps(3);
        }
        assert!(shown(&d, "Café · Rename…"));
    }

    #[test]
    fn everything_fits_into_a_small_window() {
        let mut d = new_map(&[]);
        d.h.set_size(vec2(620.0, 420.0));
        d.h.run_steps(5);
        let names = ["Pen", "Eraser", "Text", "Select", "Arrow"].map(|n| rect(&d, n));
        for pair in names.windows(2) {
            assert!(pair[0].right() <= pair[1].left(), "{pair:?}");
        }
        assert!(names[0].left() >= 260.0 && names[4].right() <= 620.0, "{names:?}");
        assert!(names[0].bottom() <= 420.0);
        assert!(rect(&d, "White").bottom() <= names[0].top());
        click(&mut d, "Arrow");
        assert_eq!(d.canvas_view().tool, Tool::Arrow);
    }
}

mod card_actions {
    use super::*;

    fn map_with(contents: &[(f32, f32, NodeContent)]) -> TestApp {
        let mut d = TestApp::with_files(&[("Home.md", "home"), ("h.board", &cards(contents))]);
        open(&mut d, "h.board");
        d.press(NONE, Key::V);
        d
    }

    fn click_card(d: &mut TestApp, card: usize) {
        let at = screen(d, card).center();
        d.click_at((at.x, at.y));
        d.h.run_steps(3);
    }

    #[test]
    fn appear_under_the_selected_card() {
        let ev = NodeContent::File { file: "Home.md".into() };
        let mut d = map_with(&[(-300.0, -200.0, text("Café")), (100.0, -200.0, ev)]);
        assert!(!shown(&d, "Delete") && !shown(&d, "Turn into note"));
        click_card(&mut d, 0);
        let (card, button) = (screen(&d, 0), rect(&d, "Turn into note"));
        assert!(button.top() > card.bottom() && button.top() < card.bottom() + 30.0);
        assert!((button.left() - card.left()).abs() < 12.0);
        // A note can only be taken off the map.
        click_card(&mut d, 1);
        assert!(shown(&d, "Delete") && !shown(&d, "Turn into note"));
        click(&mut d, "Delete");
        assert_eq!(d.canvas_view().canvas.nodes.len(), 1);
        assert!(!shown(&d, "Delete"));
        assert_eq!(d.read_file("Home.md"), "home");
        click(&mut d, "Undo");
        assert_eq!(d.canvas_view().canvas.nodes.len(), 2);
    }

    #[test]
    fn stay_away_while_something_is_dragged() {
        let mut d = map_with(&[(-100.0, -200.0, text("Café"))]);
        let at = screen(&d, 0).center();
        d.h.event(Event::PointerMoved(at));
        d.pointer_button(at, true);
        d.h.event(Event::PointerMoved(at + vec2(60.0, 0.0)));
        d.h.run_steps(3);
        assert_eq!(d.canvas_view().selection.len(), 1);
        assert!(!shown(&d, "Delete"));
        d.pointer_button(at + vec2(60.0, 0.0), false);
        d.h.run_steps(3);
        assert!(shown(&d, "Delete"));
    }

    #[test]
    fn stay_clear_of_the_tools_and_the_edges() {
        let far = [(-300.0, 230.0), (460.0, -100.0), (-600.0, -420.0), (-120.0, 300.0)];
        for (x, y) in far {
            let mut d = map_with(&[(x, y, text("Café"))]);
            d.h.state_mut().side.loose_open = false;
            let id = d.canvas_view().canvas.nodes[0].id;
            if let OpenDoc::Canvas(v) = &mut d.h.state_mut().open {
                v.selection.insert(id);
            }
            d.h.run_steps(4);
            let (a, b) = (rect(&d, "Turn into note"), rect(&d, "Delete"));
            let all = a.union(b);
            assert!(MAP.contains_rect(all), "{x} {y}: {all:?}");
            assert!(all.bottom() < rect(&d, "Pen").top(), "{x} {y}: {all:?}");
        }
    }

    #[test]
    fn text_is_turned_while_it_is_written() {
        let mut d = new_map(&[]);
        click(&mut d, "Text");
        d.click_at((600.0, 300.0));
        d.h.run_steps(3);
        assert!(!shown(&d, "Turn into note"));
        d.type_text("Café");
        d.h.run_steps(2);
        // Nothing is selected, so there is nothing to delete.
        assert!(shown(&d, "Turn into note") && !shown(&d, "Delete"));
        click(&mut d, "Turn into note");
        assert_eq!(d.read_file("Café.md"), "Café");
        // The offer does not stand in the way of the pen.
        d.click_at((600.0, 500.0));
        d.h.run_steps(3);
        d.type_text("Room");
        d.press(NONE, Key::Escape);
        d.h.run_steps(2);
        assert!(shown(&d, "Turn into note"));
        click(&mut d, "Pen");
        assert!(!shown(&d, "Turn into note"));
        d.press(NONE, Key::N);
        assert!(!d.dir.path().join("Room.md").exists());
    }
}

mod start {
    use super::*;

    #[test]
    fn first_steps_have_buttons() {
        let click_big = |d: &mut TestApp, label: &str| {
            // The sidebar has a small one with the same name.
            let all = d.h.query_all_by_label(label).map(|n| n.rect());
            let at = all.max_by(|a, b| a.left().total_cmp(&b.left())).unwrap().center();
            assert!(at.x > 260.0, "{label}");
            d.click_at((at.x, at.y));
            d.h.run_steps(3);
        };
        for (label, rel) in [("New map", "Untitled map.board"), ("New note", "Untitled.md")] {
            let mut d = TestApp::with_files(&[]);
            d.h.run_steps(2);
            click_big(&mut d, label);
            assert_eq!(d.app().open_rel_name(), Some(rel));
        }
        let mut d = TestApp::with_files(&[]);
        d.h.run_steps(2);
        click_big(&mut d, "Search or open");
        assert!(d.app().palette.is_some());
    }

    #[test]
    fn without_a_folder_only_that_is_asked() {
        let h = launch(Settings::default());
        for label in ["Mind Dungeon", "Choose the folder for your notes.", "Choose folder"] {
            h.get_by_label(label);
        }
        assert!(h.query_by_label("New map").is_none());
        let at: Pos2 = h.get_by_label("Choose folder").rect().center();
        assert!((at.x - 600.0).abs() < 5.0 && at.y > 200.0 && at.y < 600.0, "{at:?}");
    }
}

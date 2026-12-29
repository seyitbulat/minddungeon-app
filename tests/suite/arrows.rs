use dungeon::core::canvas::{Canvas, Ink, NodeContent, arrow_ends};
use emath::{Rect, pos2, vec2};

fn card(x: f32, y: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(100.0, 50.0))
}

#[test]
fn arrow_runs_from_edge_to_edge() {
    let [a, b] = arrow_ends(card(0.0, 0.0), card(300.0, 0.0)).unwrap();
    assert!(a.distance(pos2(100.0, 25.0)) < 0.01);
    assert!(b.distance(pos2(300.0, 25.0)) < 0.01);
    let [a, b] = arrow_ends(card(0.0, 0.0), card(0.0, 200.0)).unwrap();
    assert!(a.distance(pos2(50.0, 50.0)) < 0.01);
    assert!(b.distance(pos2(50.0, 200.0)) < 0.01);
}

#[test]
fn no_arrow_between_overlapping_cards() {
    assert!(arrow_ends(card(0.0, 0.0), card(50.0, 20.0)).is_none());
    assert!(arrow_ends(card(0.0, 0.0), card(0.0, 0.0)).is_none());
}

#[test]
fn node_at_finds_only_cards_latest_first() {
    let mut c = Canvas::default();
    let text = || NodeContent::Text { text: "x".into() };
    c.add_stroke(Ink::White, 2.0, vec![[0.0, 0.0, 0.5], [300.0, 0.0, 0.5]]);
    let below = c.add_node(pos2(0.0, -10.0), vec2(100.0, 50.0), text());
    let above = c.add_node(pos2(50.0, -10.0), vec2(100.0, 50.0), text());
    assert_eq!(c.node_at(pos2(70.0, 0.0)), Some(above));
    assert_eq!(c.node_at(pos2(20.0, 0.0)), Some(below));
    assert_eq!(c.node_at(pos2(200.0, 0.0)), None);
}

mod ui {
    use crate::common::{CTRL, TestApp};
    use dungeon::core::canvas::{Canvas, Ink, NodeContent};
    use dungeon::ui::app::OpenDoc;
    use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
    use egui_kittest::kittest::Queryable as _;

    /// Screen points inside card 1 and card 2.
    const ONE: (f32, f32) = (510.0, 420.0);
    const TWO: (f32, f32) = (910.0, 420.0);

    /// Two cards side by side, ids 1 and 2.
    fn two_cards() -> Canvas {
        let mut c = Canvas::default();
        for x in [-300.0, 100.0] {
            let text = NodeContent::Text { text: "card".into() };
            c.add_node(Pos2::new(x, -50.0), vec2(200.0, 100.0), text);
        }
        c
    }

    fn open_with_arrow_tool(json: &str) -> TestApp {
        let mut d = TestApp::with_files(&[("h.board", json)]);
        d.h.get_by_label("h").click();
        d.h.run_steps(3);
        d.press(Modifiers::NONE, Key::A);
        d
    }

    fn arrows(d: &TestApp) -> Vec<(u64, u64)> {
        d.canvas_view().canvas.edges.iter().map(|e| (e.from, e.to)).collect()
    }

    fn move_to(d: &mut TestApp, p: (f32, f32)) {
        d.h.event(Event::PointerMoved(p.into()));
        d.h.run_steps(1);
    }

    fn button(d: &mut TestApp, p: (f32, f32), pressed: bool) {
        d.pointer_button(p.into(), pressed);
        d.h.run_steps(1);
    }

    #[test]
    fn arrow_tool_connects_two_cards() {
        let mut d = open_with_arrow_tool(&two_cards().to_json());
        d.drag(ONE, TWO);
        assert_eq!(arrows(&d), [(1, 2)]);
        // An arrow dropped on empty space is not added.
        d.drag(ONE, (700.0, 700.0));
        assert_eq!(arrows(&d), [(1, 2)]);
        // Neither is one that starts there.
        d.drag((700.0, 700.0), TWO);
        assert_eq!(arrows(&d), [(1, 2)]);
        d.wait_autosave();
        assert_eq!(Canvas::parse(&d.read_file("h.board")).unwrap().edges.len(), 1);
    }

    #[test]
    fn repeated_or_self_arrow_is_not_an_undo_step() {
        let mut d = open_with_arrow_tool(&two_cards().to_json());
        d.drag(ONE, TWO);
        d.drag(ONE, TWO);
        d.drag((460.0, 400.0), (560.0, 440.0));
        assert_eq!(arrows(&d), [(1, 2)]);
        d.press(CTRL, Key::Z);
        assert_eq!(arrows(&d), []);
        d.press(CTRL, Key::Y);
        assert_eq!(arrows(&d), [(1, 2)]);
    }

    #[test]
    fn both_directions_can_exist() {
        let mut d = open_with_arrow_tool(&two_cards().to_json());
        d.drag(ONE, TWO);
        d.drag(TWO, ONE);
        assert_eq!(arrows(&d), [(1, 2), (2, 1)]);
    }

    #[test]
    fn quick_pen_flick_connects() {
        let mut d = open_with_arrow_tool(&two_cards().to_json());
        move_to(&mut d, ONE);
        button(&mut d, ONE, true);
        // Move, release and PointerGone share one frame, as with a real pen.
        let (pos, button, modifiers) = (TWO.into(), PointerButton::Primary, Modifiers::NONE);
        let release = Event::PointerButton { pos, button, pressed: false, modifiers };
        d.h.input_mut().events.extend([Event::PointerMoved(pos), release, Event::PointerGone]);
        d.h.step();
        assert_eq!(arrows(&d), [(1, 2)]);
    }

    #[test]
    fn strokes_over_the_cards_do_not_get_in_the_way() {
        let mut c = two_cards();
        c.add_stroke(Ink::Red, 4.0, vec![[-400.0, 9.0, 0.5], [400.0, 9.0, 0.5]]);
        let mut d = open_with_arrow_tool(&c.to_json());
        d.drag(ONE, TWO);
        assert_eq!(arrows(&d), [(1, 2)]);
    }

    #[test]
    fn card_hidden_behind_the_sidebar_is_not_a_target() {
        let mut d = open_with_arrow_tool(&two_cards().to_json());
        if let OpenDoc::Canvas(v) = &mut d.h.state_mut().open {
            // Card 2 is now at x = 500, card 1 at x = 100, under the sidebar.
            v.camera.center.x = 410.0;
        }
        d.h.run_steps(1);
        d.drag((500.0, 420.0), (100.0, 420.0));
        assert_eq!(arrows(&d), []);
    }

    #[test]
    fn tool_key_or_undo_while_dragging_cancels_the_arrow() {
        for (modifiers, key) in [(Modifiers::NONE, Key::P), (CTRL, Key::Z)] {
            let mut d = open_with_arrow_tool(&two_cards().to_json());
            d.drag(ONE, TWO);
            move_to(&mut d, TWO);
            button(&mut d, TWO, true);
            move_to(&mut d, (700.0, 600.0));
            d.press(modifiers, key);
            move_to(&mut d, ONE);
            button(&mut d, ONE, false);
            assert!(!arrows(&d).contains(&(2, 1)), "{key:?}");
            assert!(d.canvas_view().canvas.strokes.is_empty());
        }
    }

    #[test]
    fn outside_change_ends_a_held_arrow_or_eraser() {
        let mut c = two_cards();
        c.add_stroke(Ink::Red, 4.0, vec![[-400.0, 200.0, 0.5], [400.0, 200.0, 0.5]]);
        let ours = c.to_json();
        c.add_node(
            Pos2::new(-50.0, -300.0),
            vec2(100.0, 50.0),
            NodeContent::Text { text: "x".into() },
        );
        let theirs = c.to_json();
        for tool in [Key::A, Key::E] {
            let mut d = open_with_arrow_tool(&ours);
            d.press(Modifiers::NONE, tool);
            move_to(&mut d, ONE);
            button(&mut d, ONE, true);
            std::fs::write(d.dir.path().join("h.board"), &theirs).unwrap();
            assert!(d.h.state_mut().save_open());
            d.h.run_steps(1);
            // Crosses the stroke, then ends on card 2.
            move_to(&mut d, (700.0, 700.0));
            move_to(&mut d, TWO);
            button(&mut d, TWO, false);
            assert_eq!(arrows(&d), []);
            assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
        }
    }

    #[test]
    fn outside_change_while_drawing_keeps_the_stroke_whole() {
        let mut c = two_cards();
        let ours = c.to_json();
        c.add_stroke(Ink::Red, 4.0, vec![[-400.0, 200.0, 0.5], [400.0, 200.0, 0.5]]);
        let mut d = open_with_arrow_tool(&ours);
        d.press(Modifiers::NONE, Key::P);
        move_to(&mut d, (500.0, 700.0));
        button(&mut d, (500.0, 700.0), true);
        move_to(&mut d, (550.0, 700.0));
        std::fs::write(d.dir.path().join("h.board"), c.to_json()).unwrap();
        assert!(d.h.state_mut().save_open());
        move_to(&mut d, (600.0, 700.0));
        button(&mut d, (600.0, 700.0), false);
        assert_eq!(d.canvas_view().canvas.strokes.len(), 2);
        // The next stroke must not be joined onto it.
        d.pen(&[(300.0, 750.0, 0.5), (400.0, 750.0, 0.5)]);
        let strokes = &d.canvas_view().canvas.strokes;
        assert_eq!(strokes.len(), 3);
        for s in &strokes[1..] {
            let y = s.points[0][1];
            assert!(s.points.iter().all(|p| (p[1] - y).abs() < 0.01), "{:?}", s.points);
        }
    }

    #[test]
    fn arrow_to_a_missing_card_is_harmless() {
        let json =
            two_cards().to_json().replace("\"edges\":[]", r#""edges":[{"id":9,"from":1,"to":77}]"#);
        assert!(json.contains("77"));
        let mut d = open_with_arrow_tool(&json);
        d.drag(ONE, TWO);
        assert_eq!(arrows(&d), [(1, 77), (1, 2)]);
    }
}

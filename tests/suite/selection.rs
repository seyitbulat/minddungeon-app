use dungeon::core::canvas::{Canvas, Ink, NodeContent};
use emath::{Rect, pos2, vec2};
use std::collections::HashSet;

fn sample() -> Canvas {
    let mut c = Canvas::default();
    let t = |s: &str| NodeContent::Text { text: s.into() };
    c.add_node(pos2(0.0, 0.0), vec2(100.0, 50.0), t("low"));
    c.add_node(pos2(50.0, 20.0), vec2(100.0, 50.0), t("high"));
    c.add_stroke(Ink::White, 4.0, vec![[0.0, 200.0, 0.5], [100.0, 200.0, 0.5]]);
    c
}

#[test]
fn hit_test_finds_topmost() {
    let c = sample();
    assert_eq!(c.item_at(pos2(60.0, 30.0), 4.0), Some(2));
    assert_eq!(c.item_at(pos2(10.0, 10.0), 4.0), Some(1));
    assert_eq!(c.item_at(pos2(50.0, 203.0), 4.0), Some(3));
    assert_eq!(c.item_at(pos2(500.0, 500.0), 4.0), None);
}

#[test]
fn rect_selects_only_fully_contained() {
    let c = sample();
    let all = Rect::from_min_max(pos2(-10.0, -10.0), pos2(200.0, 300.0));
    assert_eq!(c.items_in(all), HashSet::from([1, 2, 3]));
    let half = Rect::from_min_max(pos2(-10.0, -10.0), pos2(110.0, 60.0));
    assert_eq!(c.items_in(half), HashSet::from([1]));
}

#[test]
fn arrows_lists_only_what_is_drawn() {
    let mut c = sample();
    let far =
        c.add_node(pos2(300.0, 0.0), vec2(100.0, 50.0), NodeContent::Text { text: "f".into() });
    let edge = c.connect(1, far).unwrap();
    // Cards 1 and 2 overlap, so their arrow has no visible line.
    c.connect(1, 2).unwrap();
    let arrows = c.arrows();
    assert_eq!(arrows.len(), 1);
    assert_eq!(arrows[0].0, edge);
    assert!(arrows[0].1[0].distance(pos2(100.0, 25.0)) < 0.01);
}

mod ui {
    use crate::common::{CTRL, CTRL_SHIFT, TestApp};
    use dungeon::core::canvas::{Canvas, Ink, NodeContent};
    use dungeon::ui::app::{Action, OpenDoc};
    use dungeon::ui::theme;
    use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Shape, vec2};
    use std::collections::HashSet;

    /// Screen points inside card 1 and card 2 of `two_cards`.
    const ONE: (f32, f32) = (510.0, 420.0);
    const TWO: (f32, f32) = (910.0, 420.0);

    /// Cards 1 and 2 side by side, arrow 3 between them, stroke 4 above the arrow.
    fn two_cards() -> Canvas {
        let mut c = Canvas::default();
        for x in [-300.0, 100.0] {
            let text = NodeContent::Text { text: "card".into() };
            c.add_node(Pos2::new(x, -50.0), vec2(200.0, 100.0), text);
        }
        c.connect(1, 2);
        c.add_stroke(Ink::Red, 2.0, vec![[-50.0, -40.0, 0.5], [50.0, -40.0, 0.5]]);
        c
    }

    fn open_with_select(c: &Canvas) -> TestApp {
        let mut d = TestApp::with_files(&[("h.board", &c.to_json())]);
        d.h.state_mut().apply(Action::Open("h.board".into()));
        d.h.run_steps(3);
        d.press(Modifiers::NONE, Key::V);
        d
    }

    fn canvas(d: &TestApp) -> &Canvas {
        &d.canvas_view().canvas
    }

    fn selected(d: &TestApp) -> &HashSet<u64> {
        &d.canvas_view().selection
    }

    fn card_x(d: &TestApp, i: usize) -> f32 {
        canvas(d).nodes[i].x
    }

    fn move_to(d: &mut TestApp, p: (f32, f32)) {
        d.h.event(Event::PointerMoved(p.into()));
        d.h.run_steps(1);
    }

    fn button(d: &mut TestApp, p: (f32, f32), pressed: bool) {
        d.pointer_button(p.into(), pressed);
        d.h.run_steps(1);
    }

    /// Small steps, and the last move, the release and PointerGone in one frame.
    fn drag_like_a_pen(d: &mut TestApp, from: Pos2, to: Pos2) {
        move_to(d, from.into());
        button(d, from.into(), true);
        for k in 1..20 {
            move_to(d, from.lerp(to, k as f32 / 20.0).into());
        }
        let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
        let release = Event::PointerButton { pos: to, button, pressed: false, modifiers };
        d.h.input_mut().events.extend([Event::PointerMoved(to), release, Event::PointerGone]);
        d.h.step();
        d.h.run_steps(1);
    }

    fn two_strokes() -> TestApp {
        let mut d = TestApp::with_files(&[]);
        d.press(CTRL_SHIFT, Key::N);
        d.pen(&[(500.0, 300.0, 0.5), (500.0, 400.0, 0.5)]);
        d.pen(&[(600.0, 300.0, 0.5), (600.0, 400.0, 0.5)]);
        d.press(Modifiers::NONE, Key::V);
        d
    }

    #[test]
    fn marquee_delete_and_undo() {
        let mut d = two_strokes();
        d.drag((450.0, 250.0), (650.0, 450.0));
        assert_eq!(d.canvas_view().selection.len(), 2);
        d.press(Modifiers::NONE, Key::Delete);
        assert!(d.canvas_view().canvas.strokes.is_empty());
        d.press(CTRL, Key::Z);
        assert_eq!(d.canvas_view().canvas.strokes.len(), 2);
    }

    #[test]
    fn drag_move_undoes_in_one_step() {
        let mut d = two_strokes();
        let before = d.canvas_view().canvas.strokes[0].points[0][0];
        d.drag((500.0, 350.0), (540.0, 350.0));
        let after = d.canvas_view().canvas.strokes[0].points[0][0];
        assert!((after - before - 40.0).abs() < 0.5, "{before} -> {after}");
        let other = d.canvas_view().canvas.strokes[1].points[0][0];
        assert!((other - before - 100.0).abs() < 0.5);
        d.press(CTRL, Key::Z);
        assert!((d.canvas_view().canvas.strokes[0].points[0][0] - before).abs() < 0.01);
    }

    #[test]
    fn moved_card_ends_exactly_under_the_pen() {
        for zoom in [1.0, 0.5] {
            let mut d = open_with_select(&two_cards());
            if let OpenDoc::Canvas(v) = &mut d.h.state_mut().open {
                v.camera.zoom = zoom;
            }
            d.h.run_steps(1);
            let from = Pos2::new(710.0 - 200.0 * zoom, 420.0);
            drag_like_a_pen(&mut d, from, from + vec2(60.0, 0.0));
            assert!((card_x(&d, 0) + 300.0 - 60.0 / zoom).abs() < 0.01, "{}", card_x(&d, 0));
            assert_eq!(card_x(&d, 1), 100.0);
        }
    }

    #[test]
    fn everything_selected_moves_together_as_one_step() {
        let before = two_cards();
        let mut d = open_with_select(&before);
        d.drag((380.0, 330.0), (1040.0, 500.0));
        assert_eq!(*selected(&d), HashSet::from([1, 2, 4]));
        d.drag(ONE, (540.0, 460.0));
        assert_eq!((card_x(&d, 0), card_x(&d, 1)), (-270.0, 130.0));
        assert_eq!(canvas(&d).strokes[0].points[0][..2], [-20.0, 0.0]);
        assert_eq!(canvas(&d).edges, before.edges);
        d.wait_autosave();
        assert_eq!(Canvas::parse(&d.read_file("h.board")).unwrap(), *canvas(&d));
        d.press(CTRL, Key::Z);
        assert_eq!(*canvas(&d), before);
    }

    #[test]
    fn click_selects_and_shift_adds_or_removes() {
        let mut d = open_with_select(&two_cards());
        d.click_at(ONE);
        assert_eq!(*selected(&d), HashSet::from([1]));
        d.h.input_mut().modifiers = Modifiers::SHIFT;
        d.click_at(TWO);
        assert_eq!(*selected(&d), HashSet::from([1, 2]));
        d.click_at(ONE);
        assert_eq!(*selected(&d), HashSet::from([2]));
        d.h.input_mut().modifiers = Modifiers::NONE;
        d.click_at((700.0, 650.0));
        assert!(selected(&d).is_empty());
    }

    #[test]
    fn deleted_card_takes_its_arrow_and_undo_brings_both_back() {
        let before = two_cards();
        let mut d = open_with_select(&before);
        d.click_at(ONE);
        d.press(Modifiers::NONE, Key::Delete);
        assert_eq!((canvas(&d).nodes.len(), canvas(&d).edges.len()), (1, 0));
        assert!(selected(&d).is_empty());
        d.press(CTRL, Key::Z);
        assert_eq!(*canvas(&d), before);
        // With nothing selected, Delete does nothing and is not an undo step.
        d.press(Modifiers::NONE, Key::Delete);
        d.press(CTRL, Key::Y);
        assert_eq!(canvas(&d).nodes.len(), 1);
    }

    #[test]
    fn delete_while_typing_edits_the_text_only() {
        let mut d = open_with_select(&two_cards());
        d.double_click(ONE);
        assert!(d.canvas_view().editing.is_some());
        d.press(Modifiers::NONE, Key::Delete);
        d.press(Modifiers::NONE, Key::Backspace);
        assert_eq!(canvas(&d).nodes.len(), 2);
        d.press(Modifiers::NONE, Key::Escape);
        // Opening a card is not selecting it.
        d.press(Modifiers::NONE, Key::Delete);
        assert_eq!(canvas(&d).nodes.len(), 2);
    }

    #[test]
    fn escape_clears_the_selection() {
        let mut d = open_with_select(&two_cards());
        d.click_at(ONE);
        d.press(Modifiers::NONE, Key::Escape);
        assert!(selected(&d).is_empty());
        d.press(Modifiers::NONE, Key::Delete);
        assert_eq!(canvas(&d).nodes.len(), 2);
    }

    #[test]
    fn erased_items_id_does_not_select_the_next_stroke() {
        // A new item gets the highest id + 1, so the id of the last one is used again.
        let mut d = two_strokes();
        d.click_at((600.0, 350.0));
        assert_eq!(selected(&d).len(), 1);
        d.press(Modifiers::NONE, Key::E);
        d.drag((580.0, 350.0), (620.0, 350.0));
        assert_eq!(canvas(&d).strokes.len(), 1);
        d.press(Modifiers::NONE, Key::P);
        d.pen(&[(700.0, 300.0, 0.5), (700.0, 400.0, 0.5)]);
        d.press(Modifiers::NONE, Key::V);
        assert!(selected(&d).is_empty());
        d.press(Modifiers::NONE, Key::Delete);
        assert_eq!(canvas(&d).strokes.len(), 2);
    }

    #[test]
    fn dragging_another_card_while_typing_keeps_the_undo_order() {
        let before = two_cards();
        let mut d = open_with_select(&before);
        d.double_click(ONE);
        d.type_text("X");
        d.drag(TWO, (950.0, 420.0));
        assert_eq!(card_x(&d, 1), 140.0);
        let typed = NodeContent::Text { text: "cardX".into() };
        d.press(CTRL, Key::Z);
        assert_eq!(card_x(&d, 1), 100.0);
        assert_eq!(canvas(&d).nodes[0].content, typed);
        d.press(CTRL, Key::Z);
        assert_eq!(*canvas(&d), before);
    }

    #[test]
    fn undo_or_delete_while_dragging_ends_the_move() {
        for (modifiers, key, left) in [(CTRL, Key::Z, 2), (Modifiers::NONE, Key::Delete, 1)] {
            let mut d = open_with_select(&two_cards());
            move_to(&mut d, ONE);
            button(&mut d, ONE, true);
            move_to(&mut d, (540.0, 420.0));
            d.press(modifiers, key);
            move_to(&mut d, (600.0, 600.0));
            button(&mut d, (600.0, 600.0), false);
            assert_eq!(canvas(&d).nodes.len(), left, "{key:?}");
            let last = &canvas(&d).nodes[left - 1];
            assert_eq!((last.x, last.y), (100.0, -50.0));
            if left == 2 {
                assert_eq!(card_x(&d, 0), -300.0);
            }
        }
    }

    #[test]
    fn outside_change_while_dragging_ends_the_move() {
        let mut d = open_with_select(&two_cards());
        let mut theirs = two_cards();
        theirs.add_stroke(Ink::Blue, 2.0, vec![[0.0, 200.0, 0.5]]);
        move_to(&mut d, ONE);
        button(&mut d, ONE, true);
        move_to(&mut d, (540.0, 420.0));
        std::fs::write(d.dir.path().join("h.board"), theirs.to_json()).unwrap();
        assert!(d.h.state_mut().save_open());
        move_to(&mut d, (600.0, 600.0));
        button(&mut d, (600.0, 600.0), false);
        assert_eq!(*canvas(&d), theirs);
        assert!(selected(&d).is_empty());
    }

    #[test]
    fn leaving_the_window_does_not_drop_a_dragged_card() {
        let mut d = open_with_select(&two_cards());
        move_to(&mut d, ONE);
        button(&mut d, ONE, true);
        move_to(&mut d, (540.0, 420.0));
        d.h.event(Event::PointerGone);
        d.h.run_steps(3);
        move_to(&mut d, (560.0, 420.0));
        button(&mut d, (560.0, 420.0), false);
        assert_eq!(card_x(&d, 0), -250.0);
    }

    #[test]
    fn eraser_removes_an_arrow_and_a_stroke_in_one_step() {
        let before = two_cards();
        let mut d = open_with_select(&before);
        d.press(Modifiers::NONE, Key::E);
        d.drag((710.0, 340.0), (710.0, 470.0));
        assert_eq!((canvas(&d).edges.len(), canvas(&d).strokes.len()), (0, 0));
        assert_eq!(canvas(&d).nodes.len(), 2);
        d.press(CTRL, Key::Z);
        assert_eq!(*canvas(&d), before);
    }

    #[test]
    fn eraser_does_not_remove_an_arrow_hidden_under_a_card() {
        let mut c = two_cards();
        let text = NodeContent::Text { text: "over".into() };
        c.add_node(Pos2::new(-50.0, -30.0), vec2(100.0, 60.0), text);
        let mut d = open_with_select(&c);
        d.press(Modifiers::NONE, Key::E);
        d.drag((700.0, 395.0), (700.0, 430.0));
        assert_eq!(canvas(&d).edges.len(), 1);
        d.drag((635.0, 395.0), (635.0, 430.0));
        assert_eq!(canvas(&d).edges.len(), 0);
    }

    #[test]
    fn delete_or_escape_while_drawing_keeps_the_stroke_whole() {
        for key in [Key::Delete, Key::Escape] {
            let mut d = two_strokes();
            d.press(Modifiers::NONE, Key::P);
            move_to(&mut d, (700.0, 500.0));
            button(&mut d, (700.0, 500.0), true);
            move_to(&mut d, (750.0, 500.0));
            d.press(Modifiers::NONE, key);
            move_to(&mut d, (800.0, 500.0));
            button(&mut d, (800.0, 500.0), false);
            assert_eq!(canvas(&d).strokes.len(), 3, "{key:?}");
            d.pen(&[(700.0, 600.0, 0.5), (800.0, 600.0, 0.5)]);
            assert_eq!(canvas(&d).strokes.len(), 4, "{key:?}");
        }
    }

    /// Left edge of the red ink as it was painted in the last frame.
    fn painted_red_left(d: &TestApp) -> f32 {
        let red = theme::ink_color(Ink::Red);
        let shapes = &d.h.output().shapes;
        let meshes = shapes.iter().filter_map(|s| match &s.shape {
            Shape::Mesh(m) => Some(m),
            _ => None,
        });
        let vertices = meshes.flat_map(|m| &m.vertices).filter(|v| v.color == red);
        vertices.map(|v| v.pos.x).fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn moved_stroke_is_painted_where_it_is() {
        // Meshes are cached: a stale one would leave the ink behind.
        let mut d = open_with_select(&two_cards());
        let start = painted_red_left(&d);
        assert!(start.is_finite());
        let y = 428.0 - 40.0;
        d.drag((690.0, y), (730.0, y));
        assert!((painted_red_left(&d) - start - 40.0).abs() < 0.1);
        d.drag((730.0, y), (710.0, y));
        assert!((painted_red_left(&d) - start - 20.0).abs() < 0.1);
        d.press(CTRL, Key::Z);
        assert!((painted_red_left(&d) - start - 40.0).abs() < 0.1);
    }

    #[test]
    fn undo_clears_the_selection() {
        // Undo removes the last stroke, and the next item gets its id.
        let mut d = two_strokes();
        d.click_at((600.0, 350.0));
        assert_eq!(selected(&d).len(), 1);
        d.press(CTRL, Key::Z);
        assert_eq!(canvas(&d).strokes.len(), 1);
        assert!(selected(&d).is_empty());
    }

    #[test]
    fn delete_while_holding_still_is_one_undo_step() {
        let before = two_cards();
        let mut d = open_with_select(&before);
        move_to(&mut d, ONE);
        button(&mut d, ONE, true);
        // Long enough for egui to call it a drag without any movement.
        d.h.run_steps(70);
        d.press(Modifiers::NONE, Key::Delete);
        assert_eq!(canvas(&d).nodes.len(), 1);
        move_to(&mut d, (600.0, 600.0));
        button(&mut d, (600.0, 600.0), false);
        d.press(CTRL, Key::Z);
        assert_eq!(*canvas(&d), before);
    }
}

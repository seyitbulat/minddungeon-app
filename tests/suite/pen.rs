use dungeon::core::camera::Camera;
use dungeon::core::mesh::{stroke_hit, stroke_mesh, width_at};
use dungeon::core::pen::{PenInput, PenPhase, PenSource, StrokeBuilder, simplify};
use emath::{Pos2, Rect, pos2, vec2};

/// A view centered on (0,0): at zoom 1, screen point = canvas point.
fn view() -> Rect {
    Rect::from_center_size(Pos2::ZERO, vec2(1000.0, 1000.0))
}

fn feed(
    b: &mut StrokeBuilder,
    s: PenSource,
    f: PenPhase,
    x: f32,
    y: f32,
    g: Option<f32>,
) -> Option<Vec<[f32; 3]>> {
    let input = PenInput { source: s, phase: f, screen: pos2(x, y), force: g };
    b.handle(input, &Camera::default(), view())
}

use PenPhase::{Cancel, Down, Move, Up};
use PenSource::{Mouse, Pen};

#[test]
fn hovering_pen_does_not_draw() {
    let mut b = StrokeBuilder::default();
    assert_eq!(feed(&mut b, Pen, Move, 10.0, 10.0, None), None);
    assert_eq!(feed(&mut b, Pen, Up, 10.0, 10.0, None), None);
    assert!(b.points().is_empty());
}

#[test]
fn emulated_mouse_events_are_ignored() {
    // egui emits a mouse event after every pen event.
    let mut b = StrokeBuilder::default();
    feed(&mut b, Pen, Down, 0.0, 0.0, Some(0.4));
    feed(&mut b, Mouse, Down, 0.0, 0.0, None);
    feed(&mut b, Pen, Move, 0.0, 50.0, Some(0.4));
    feed(&mut b, Mouse, Move, 0.0, 50.0, None);
    assert_eq!(b.points().len(), 2);
    let done = feed(&mut b, Pen, Up, 0.0, 50.0, None).unwrap();
    assert_eq!(done, vec![[0.0, 0.0, 0.4], [0.0, 50.0, 0.4]]);
    assert_eq!(feed(&mut b, Mouse, Up, 0.0, 50.0, None), None);
}

#[test]
fn mouse_draws_with_medium_pressure() {
    let mut b = StrokeBuilder::default();
    feed(&mut b, Mouse, Down, 0.0, 0.0, None);
    feed(&mut b, Mouse, Move, 20.0, 0.0, None);
    let done = feed(&mut b, Mouse, Up, 20.0, 0.0, None).unwrap();
    assert_eq!(done, vec![[0.0, 0.0, 0.5], [20.0, 0.0, 0.5]]);
}

#[test]
fn first_real_pressure_is_backfilled() {
    // On first contact Windows reports pressure 0, which winit turns into None.
    let mut b = StrokeBuilder::default();
    feed(&mut b, Pen, Down, 0.0, 0.0, None);
    feed(&mut b, Pen, Move, 10.0, 0.0, Some(0.1));
    assert_eq!(b.points()[0], [0.0, 0.0, 0.1]);
}

#[test]
fn single_tap_leaves_a_dot() {
    let mut b = StrokeBuilder::default();
    feed(&mut b, Pen, Down, 5.0, 5.0, Some(0.5));
    assert_eq!(feed(&mut b, Pen, Up, 5.0, 5.0, None).unwrap(), vec![[5.0, 5.0, 0.5]]);
    let m = stroke_mesh(&[[5.0, 5.0, 0.5]], 4.0);
    assert!(!m.indices.is_empty());
    assert!(m.bounds.contains(pos2(5.0, 5.0)));
}

#[test]
fn cancelled_stroke_is_dropped() {
    let mut b = StrokeBuilder::default();
    feed(&mut b, Pen, Down, 0.0, 0.0, Some(0.5));
    feed(&mut b, Pen, Move, 30.0, 0.0, Some(0.5));
    assert_eq!(feed(&mut b, Pen, Cancel, 30.0, 0.0, None), None);
    assert!(!b.is_active());
    assert!(b.points().is_empty());
}

#[test]
fn straight_line_reduces_to_two_points_corner_stays() {
    let line: Vec<[f32; 3]> = (0..100).map(|i| [i as f32, 0.0, 0.5]).collect();
    assert_eq!(simplify(&line, 0.3), vec![[0.0, 0.0, 0.5], [99.0, 0.0, 0.5]]);
    let mut corner = line.clone();
    corner.extend((1..50).map(|i| [99.0, i as f32, 0.5]));
    assert_eq!(simplify(&corner, 0.3).len(), 3);
}

#[test]
fn simplify_keeps_pressure_changes() {
    let mut p: Vec<[f32; 3]> = (0..=100).map(|i| [i as f32, 0.0, 0.2]).collect();
    p[50][2] = 0.9;
    assert!(simplify(&p, 0.3).contains(&[50.0, 0.0, 0.9]));
}

#[test]
fn width_grows_with_pressure() {
    assert_eq!(width_at(4.0, 0.5), 4.0);
    assert_eq!(width_at(4.0, 0.0), 1.0);
    assert_eq!(width_at(4.0, 1.0), 7.0);
}

#[test]
fn mesh_is_valid_and_survives_sharp_turns() {
    // A stroke that goes out and comes back along the same path.
    let pts = [[0.0, 0.0, 0.5], [100.0, 0.0, 0.5], [0.0, 1.0, 0.5], [50.0, 80.0, 1.0]];
    let m = stroke_mesh(&pts, 4.0);
    assert_eq!(m.indices.len() % 3, 0);
    assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
    assert!(m.vertices.iter().all(|v| v.x.is_finite() && v.y.is_finite()));
    let limit = Rect::from_min_max(pos2(-4.0, -4.0), pos2(104.0, 84.0));
    assert!(limit.contains_rect(m.bounds), "{:?}", m.bounds);
    // No triangle may be longer than the gap between neighboring points.
    for t in m.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| m.vertices[t[k] as usize]);
        assert!(a.distance(b).max(b.distance(c)).max(c.distance(a)) < 110.0);
    }
    assert!(stroke_mesh(&[], 4.0).indices.is_empty());
}

#[test]
fn stroke_hit_test() {
    let pts = [[0.0, 0.0, 0.5], [100.0, 0.0, 0.5]];
    assert!(stroke_hit(&pts, 4.0, pos2(50.0, 6.0), 5.0));
    assert!(!stroke_hit(&pts, 4.0, pos2(50.0, 8.0), 5.0));
    assert!(!stroke_hit(&pts, 4.0, pos2(120.0, 0.0), 5.0));
    assert!(stroke_hit(&[[0.0, 0.0, 0.5]], 4.0, pos2(3.0, 0.0), 2.0));
    assert!(!stroke_hit(&[], 4.0, Pos2::ZERO, 5.0));
}

use dungeon::core::camera::{Camera, MAX_ZOOM, MIN_ZOOM};
use emath::{Pos2, Rect, pos2, vec2};

fn view() -> Rect {
    Rect::from_min_size(pos2(200.0, 40.0), vec2(800.0, 600.0))
}

fn assert_near(a: Pos2, b: Pos2) {
    assert!(a.distance(b) < 0.01, "{a:?} != {b:?}");
}

#[test]
fn default_camera_centers_origin() {
    assert_near(Camera::default().to_screen(Pos2::ZERO, view()), view().center());
}

#[test]
fn transform_round_trips() {
    let cam = Camera { center: pos2(-120.0, 55.0), zoom: 2.5 };
    let p = pos2(333.0, 444.0);
    assert_near(cam.to_screen(cam.to_world(p, view()), view()), p);
}

#[test]
fn pan_follows_pointer() {
    let mut cam = Camera { center: Pos2::ZERO, zoom: 2.0 };
    let before = cam.to_screen(pos2(10.0, 10.0), view());
    cam.pan(vec2(30.0, -12.0));
    assert_near(cam.to_screen(pos2(10.0, 10.0), view()), before + vec2(30.0, -12.0));
}

#[test]
fn zoom_keeps_point_under_cursor() {
    let mut cam = Camera { center: pos2(5.0, 5.0), zoom: 1.0 };
    let cursor = pos2(900.0, 100.0);
    let under = cam.to_world(cursor, view());
    cam.zoom_at(cursor, 1.7, view());
    assert!((cam.zoom - 1.7).abs() < 0.001);
    assert_near(cam.to_world(cursor, view()), under);
}

#[test]
fn zoom_is_limited() {
    let mut cam = Camera::default();
    cam.zoom_at(view().center(), 1000.0, view());
    assert_eq!(cam.zoom, MAX_ZOOM);
    cam.zoom_at(view().center(), 0.00001, view());
    assert_eq!(cam.zoom, MIN_ZOOM);
}

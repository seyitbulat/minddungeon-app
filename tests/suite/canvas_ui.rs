use crate::common::{CTRL_SHIFT, TestApp, launch};
use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit, Pos2, vec2};

#[test]
fn ctrl_shift_n_opens_only_a_canvas() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    assert_eq!(d.app().open_rel_name(), Some("Untitled map.board"));
    assert_eq!(d.app().scan.entries.len(), 1);
}

#[test]
fn wheel_pans_and_ctrl_wheel_zooms() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    let middle = Pos2::new(700.0, 400.0);
    let wheel = |m: Modifiers| Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, 60.0),
        modifiers: m,
    };
    d.h.event(Event::PointerMoved(middle));
    d.h.event(wheel(Modifiers::NONE));
    d.h.run_steps(30);
    assert!(d.canvas_view().camera.center.y < -30.0);
    assert_eq!(d.canvas_view().camera.zoom, 1.0);
    d.h.event_modifiers(wheel(Modifiers::COMMAND), Modifiers::COMMAND);
    d.h.run_steps(30);
    assert!(d.canvas_view().camera.zoom > 1.05);
}

#[test]
fn broken_canvas_is_not_opened_or_overwritten() {
    let mut d = TestApp::with_files(&[("h.board", "{broken")]);
    d.h.state_mut().apply(dungeon::ui::app::Action::Open("h.board".into()));
    d.wait_autosave();
    assert_eq!(d.app().open_rel_name(), None);
    assert!(d.app().status.is_some());
    assert_eq!(d.read_file("h.board"), "{broken");
}

#[test]
fn camera_is_restored() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    let rel = d.app().open_rel_name().unwrap().to_owned();
    let camera = dungeon::core::camera::Camera { center: Pos2::new(50.0, 60.0), zoom: 2.0 };
    if let dungeon::ui::app::OpenDoc::Canvas(c) = &mut d.h.state_mut().open {
        c.camera = camera;
    }
    d.h.state_mut().save_open();
    assert_eq!(d.app().settings.cameras[&rel], camera);
    let h = launch(d.app().settings.clone());
    match &h.state().open {
        dungeon::ui::app::OpenDoc::Canvas(c) => assert_eq!(c.camera, camera),
        _ => panic!("canvas did not open"),
    }
}

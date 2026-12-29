//! Shared helpers for UI tests. Opens no window.
#![allow(dead_code)]

use dungeon::ui::app::DungeonApp;
use dungeon::ui::settings::Settings;
use dungeon::ui::theme;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;

pub const CTRL: Modifiers = Modifiers::COMMAND;
pub const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

pub struct TestApp {
    pub h: Harness<'static, DungeonApp>,
    pub dir: tempfile::TempDir,
}

impl TestApp {
    /// Creates a temp folder with the given files and opens the app on it.
    pub fn with_files(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let settings = Settings { vault: Some(dir.path().to_owned()), ..Default::default() };
        let mut d = Self { h: launch(settings), dir };
        // Folded away at the start, but most tests work with notes that are on no map.
        d.h.state_mut().side.loose_open = true;
        d
    }

    pub fn app(&self) -> &DungeonApp {
        self.h.state()
    }

    pub fn read_file(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(rel)).unwrap()
    }

    pub fn press(&mut self, m: Modifiers, k: Key) {
        self.h.key_press_modifiers(m, k);
        self.h.run_steps(2);
    }

    pub fn type_text(&mut self, s: &str) {
        self.h.event(Event::Text(s.into()));
        self.h.run_steps(2);
    }

    /// Waits long enough for autosave to run (virtual time).
    pub fn wait_autosave(&mut self) {
        self.h.run_steps(90);
    }

    pub fn pointer_button(&self, pos: Pos2, pressed: bool) {
        let button = PointerButton::Primary;
        self.h.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    }

    pub fn drag(&mut self, a: (f32, f32), b: (f32, f32)) {
        let (a, b) = (Pos2::from(a), Pos2::from(b));
        self.h.event(Event::PointerMoved(a));
        self.h.run_steps(1);
        self.pointer_button(a, true);
        self.h.run_steps(1);
        for t in [0.25, 0.5, 0.75, 1.0] {
            self.h.event(Event::PointerMoved(a.lerp(b, t)));
            self.h.run_steps(1);
        }
        self.pointer_button(b, false);
        self.h.run_steps(2);
    }

    pub fn click_at(&mut self, p: (f32, f32)) {
        let p = Pos2::from(p);
        self.h.event(Event::PointerMoved(p));
        self.h.run_steps(1);
        self.pointer_button(p, true);
        self.h.run_steps(1);
        self.pointer_button(p, false);
        self.h.run_steps(1);
    }

    pub fn double_click(&mut self, p: (f32, f32)) {
        self.click_at(p);
        self.click_at(p);
        self.h.run_steps(2);
    }
}

pub fn launch(settings: Settings) -> Harness<'static, DungeonApp> {
    let mut fonts_ready = false;
    let mut h = Harness::builder().with_step_dt(1.0 / 60.0).with_size([1200.0, 800.0]).build_state(
        move |ctx, app: &mut DungeonApp| {
            // Fonts take effect on the next frame.
            if fonts_ready {
                app.ui(ctx);
            } else {
                theme::install(ctx);
                fonts_ready = true;
            }
        },
        DungeonApp::new(settings),
    );
    h.run_steps(3);
    h
}

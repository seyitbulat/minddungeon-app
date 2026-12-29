//! Shared helpers for canvas tests.
#![allow(dead_code)]

use crate::common::TestApp;
use dungeon::ui::app::OpenDoc;
use dungeon::ui::canvas_view::CanvasView;
use eframe::egui::{Event, Pos2, TouchDeviceId, TouchId, TouchPhase};

impl TestApp {
    pub fn canvas_view(&self) -> &CanvasView {
        match &self.app().open {
            OpenDoc::Canvas(c) => c,
            _ => panic!("the open doc is not a canvas"),
        }
    }

    /// The order egui produces with a real pen: Touch first, then an emulated mouse event.
    pub fn pen(&mut self, path: &[(f32, f32, f32)]) {
        let last = path.len() - 1;
        for (i, (x, y, pressure)) in path.iter().enumerate() {
            let pos = Pos2::new(*x, *y);
            let phase = if i == 0 { TouchPhase::Start } else { TouchPhase::Move };
            self.touch(phase, pos, Some(*pressure));
            self.h.event(Event::PointerMoved(pos));
            if i == 0 {
                self.pointer_button(pos, true);
            }
            self.h.run_steps(1);
            if i == last {
                self.touch(TouchPhase::End, pos, None);
                self.pointer_button(pos, false);
                self.h.event(Event::PointerGone);
                self.h.run_steps(2);
            }
        }
    }

    fn touch(&self, phase: TouchPhase, pos: Pos2, force: Option<f32>) {
        let (device_id, id) = (TouchDeviceId(1), TouchId(1));
        self.h.event(Event::Touch { device_id, id, phase, pos, force });
    }
}

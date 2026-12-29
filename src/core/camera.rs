use emath::{Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 8.0;

/// 2D infinite-canvas camera storing world center and zoom factor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub center: Pos2,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { center: Pos2::ZERO, zoom: 1.0 }
    }
}

impl Camera {
    /// Converts a world-space point into screen coordinates within `view`.
    pub fn to_screen(&self, world: Pos2, view: Rect) -> Pos2 {
        view.center() + (world - self.center) * self.zoom
    }

    /// Converts a screen-space point within `view` into world coordinates.
    pub fn to_world(&self, screen: Pos2, view: Rect) -> Pos2 {
        self.center + (screen - view.center()) / self.zoom
    }

    /// Converts a world-space rectangle into screen coordinates within `view`.
    pub fn rect_to_screen(&self, world: Rect, view: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(world.min, view), self.to_screen(world.max, view))
    }

    /// Moves the camera so world content shifts by `screen_delta` pixels on screen.
    pub fn pan(&mut self, screen_delta: Vec2) {
        self.center -= screen_delta / self.zoom;
    }

    /// The canvas point under `anchor` stays in place.
    pub fn zoom_at(&mut self, anchor: Pos2, factor: f32, view: Rect) {
        let before = self.to_world(anchor, view);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.to_world(anchor, view);
        self.center += before - after;
    }

    /// Goes to the next of a few round levels around the middle of the view.
    pub fn step_zoom(&mut self, closer: bool) {
        let levels = [MIN_ZOOM, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 5.0, MAX_ZOOM];
        // A level this near counts as reached, or a press would seem to do nothing.
        let next = if closer {
            levels.into_iter().find(|&z| z > self.zoom * 1.01)
        } else {
            levels.into_iter().rev().find(|&z| z < self.zoom * 0.99)
        };
        self.zoom = next.unwrap_or(self.zoom);
    }
}

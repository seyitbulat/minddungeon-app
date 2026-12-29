use crate::core::camera::Camera;
use emath::{Pos2, Rect, pos2};

pub const DEFAULT_PRESSURE: f32 = 0.5;
pub const MIN_STEP: f32 = 1.0;
pub const SIMPLIFY: f32 = 0.35;

/// Input device that initiated a stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenSource {
    Pen,
    Mouse,
}

/// Lifecycle phase of a pointer or pen sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// Normalized pointer/pen sample in screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenInput {
    pub source: PenSource,
    pub phase: PenPhase,
    pub screen: Pos2,
    pub force: Option<f32>,
}

/// Collects samples from a single source until stroke end, ignoring emulated mouse events.
#[derive(Default)]
pub struct StrokeBuilder {
    active: Option<PenSource>,
    points: Vec<[f32; 3]>,
    has_force: bool,
}

impl StrokeBuilder {
    /// Returns whether a stroke is currently in progress.
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Returns the world-space `[x, y, pressure]` points accumulated so far.
    pub fn points(&self) -> &[[f32; 3]] {
        &self.points
    }

    /// Processes a single input sample and returns simplified points when the stroke finishes.
    pub fn handle(&mut self, input: PenInput, cam: &Camera, view: Rect) -> Option<Vec<[f32; 3]>> {
        match input.phase {
            PenPhase::Down => {
                if self.active.is_some() {
                    return None;
                }
                self.active = Some(input.source);
                self.points.clear();
                self.has_force = false;
                self.push(input, cam, view);
                None
            }
            PenPhase::Move => {
                if self.active == Some(input.source) {
                    self.push(input, cam, view);
                }
                None
            }
            PenPhase::Up => {
                if self.active != Some(input.source) {
                    return None;
                }
                self.push(input, cam, view);
                self.finish(cam)
            }
            PenPhase::Cancel => {
                if self.active == Some(input.source) {
                    self.active = None;
                    self.points.clear();
                    self.has_force = false;
                }
                None
            }
        }
    }

    /// Ends the current stroke where it is, for when no `Up` sample will arrive.
    pub fn finish(&mut self, cam: &Camera) -> Option<Vec<[f32; 3]>> {
        self.active?;
        let out = simplify(&self.points, SIMPLIFY / cam.zoom);
        self.active = None;
        self.points.clear();
        self.has_force = false;
        if out.is_empty() { None } else { Some(out) }
    }

    fn push(&mut self, input: PenInput, cam: &Camera, view: Rect) {
        let w = cam.to_world(input.screen, view);
        let pressure = match input.force {
            Some(f) => {
                let f = f.clamp(0.0, 1.0);
                if !self.has_force {
                    self.points.iter_mut().for_each(|p| p[2] = f);
                    self.has_force = true;
                }
                f
            }
            None => self.points.last().map_or(DEFAULT_PRESSURE, |p| p[2]),
        };
        if let Some(last) = self.points.last()
            && pos2(last[0], last[1]).distance(w) * cam.zoom < MIN_STEP
        {
            return;
        }
        self.points.push([w.x, w.y, pressure]);
    }
}

/// Ramer-Douglas-Peucker. Pressure counts as deviation too; both end points always stay.
pub fn simplify(points: &[[f32; 3]], tolerance: f32) -> Vec<[f32; 3]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let mut worst = (0.0, a);
        for i in a + 1..b {
            let d = deviation(points[i], points[a], points[b], tolerance);
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tolerance {
            keep[worst.1] = true;
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    points.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect()
}

/// A pressure deviation of 0.1 equals a position deviation of exactly `tolerance`.
fn deviation(p: [f32; 3], a: [f32; 3], b: [f32; 3], tolerance: f32) -> f32 {
    let (pp, pa, pb) = (pos2(p[0], p[1]), pos2(a[0], a[1]), pos2(b[0], b[1]));
    let ab = pb - pa;
    let len2 = ab.length_sq();
    let t = if len2 == 0.0 { 0.0 } else { ((pp - pa).dot(ab) / len2).clamp(0.0, 1.0) };
    let dist = pp.distance(pa + ab * t);
    let pressure = (p[2] - (a[2] + (b[2] - a[2]) * t)).abs() / 0.1 * tolerance;
    dist.max(pressure)
}

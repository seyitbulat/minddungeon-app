use crate::core::pen::{PenInput, PenPhase, PenSource};
use eframe::egui::{self, Event, PointerButton, TouchDeviceId, TouchId, TouchPhase};

/// Identifies one finger or pen tip for as long as it stays on the surface.
pub type Contact = (TouchDeviceId, TouchId);

/// Converts touch and primary mouse events into ordered `PenInput` values.
pub fn pen_inputs(events: &[egui::Event], contact: &mut Option<Contact>) -> Vec<PenInput> {
    let mut out = Vec::new();
    for event in events {
        match event {
            Event::Touch { device_id, id, phase, pos, force } => {
                let this = (*device_id, *id);
                if *phase == TouchPhase::Start && contact.is_none() {
                    *contact = Some(this);
                }
                // A resting palm must not move or end the stroke of the first contact.
                if *contact != Some(this) {
                    continue;
                }
                if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                    *contact = None;
                }
                let phase = match phase {
                    TouchPhase::Start => PenPhase::Down,
                    TouchPhase::Move => PenPhase::Move,
                    TouchPhase::End => PenPhase::Up,
                    TouchPhase::Cancel => PenPhase::Cancel,
                };
                out.push(PenInput { source: PenSource::Pen, phase, screen: *pos, force: *force });
            }
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } => {
                let phase = if *pressed { PenPhase::Down } else { PenPhase::Up };
                out.push(PenInput { source: PenSource::Mouse, phase, screen: *pos, force: None });
            }
            Event::PointerMoved(pos) => {
                out.push(PenInput {
                    source: PenSource::Mouse,
                    phase: PenPhase::Move,
                    screen: *pos,
                    force: None,
                });
            }
            _ => {}
        }
    }
    out
}

//! Pen trial. Run: cargo run --release --example pen_trial
//! Trial only: the app uses nothing from this file.
use eframe::egui::{self, Color32, Event, Pos2, Stroke, TouchPhase};

#[derive(Default)]
struct PenTrial {
    strokes: Vec<Vec<(Pos2, f32)>>,
    down: bool,
    pen_events: u32,
    pressure_events: u32,
    mouse_events: u32,
    min_pressure: f32,
    max_pressure: f32,
    max_samples: usize,
}

impl eframe::App for PenTrial {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let events = ctx.input(|i| i.events.clone());
        let mut samples = 0;
        for e in &events {
            match e {
                Event::Touch { phase, pos, force, .. } => {
                    self.pen_events += 1;
                    if let Some(f) = force {
                        self.pressure_events += 1;
                        self.min_pressure =
                            if self.pressure_events == 1 { *f } else { self.min_pressure.min(*f) };
                        self.max_pressure = self.max_pressure.max(*f);
                    }
                    match phase {
                        TouchPhase::Start => {
                            self.down = true;
                            self.strokes.push(vec![(*pos, force.unwrap_or(0.0))]);
                        }
                        TouchPhase::Move if self.down => {
                            samples += 1;
                            if let Some(c) = self.strokes.last_mut() {
                                c.push((*pos, force.unwrap_or(0.0)));
                            }
                        }
                        TouchPhase::Move => {}
                        TouchPhase::End | TouchPhase::Cancel => self.down = false,
                    }
                }
                Event::PointerMoved(_) => self.mouse_events += 1,
                _ => {}
            }
        }
        self.max_samples = self.max_samples.max(samples);
        egui::TopBottomPanel::top("info").show(ctx, |ui| {
            ui.label(format!(
                "Pen events: {}   With pressure: {}   Pressure: {:.3} - {:.3}   Most samples in one frame: {}   Mouse events: {}",
                self.pen_events, self.pressure_events, self.min_pressure, self.max_pressure, self.max_samples, self.mouse_events
            ));
            if ui.button("Clear").clicked() {
                *self = Self::default();
            }
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            for c in &self.strokes {
                for w in c.windows(2) {
                    let width = 1.0 + 12.0 * w[1].1;
                    ui.painter().line_segment([w[0].0, w[1].0], Stroke::new(width, Color32::WHITE));
                }
            }
        });
    }
}

fn main() -> eframe::Result {
    let app = Box::new(|_: &eframe::CreationContext<'_>| {
        Ok(Box::<PenTrial>::default() as Box<dyn eframe::App>)
    });
    eframe::run_native("Kalem denemesi", eframe::NativeOptions::default(), app)
}

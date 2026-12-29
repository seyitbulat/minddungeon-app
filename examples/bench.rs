//! Speed measurement. Run: cargo run --release --example bench
//! Sets up 2000 notes, 2000 strokes and a 50 KB note in a temp folder, prints results, exits.
use dungeon::core::canvas::{Canvas, Ink, NodeContent};
use dungeon::ui::app::{Action, DungeonApp};
use dungeon::ui::settings::Settings;
use dungeon::ui::theme;
use eframe::egui::{self, Event, ViewportCommand, pos2, vec2};
use std::path::Path;
use std::time::Instant;

struct Bench {
    app: DungeonApp,
    start: Instant,
    frame: u32,
    samples: Vec<f32>,
    shot: Option<String>,
}

const CANVAS_FRAMES: std::ops::Range<u32> = 20..220;
const NOTE_FRAMES: std::ops::Range<u32> = 240..340;

impl eframe::App for Bench {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if NOTE_FRAMES.contains(&self.frame) {
            raw.events.push(Event::Text("é".into()));
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        match self.frame {
            2 => {
                println!("Startup (first frame included): {} ms", self.start.elapsed().as_millis())
            }
            10 => self.app.apply(Action::Open("canvas.board".into())),
            230 => self.app.apply(Action::Open("long.md".into())),
            _ => {}
        }
        if CANVAS_FRAMES.contains(&self.frame)
            && let dungeon::ui::app::OpenDoc::Canvas(c) = &mut self.app.open
        {
            // The camera moves every frame: the worst case.
            c.camera.pan(vec2(if self.frame.is_multiple_of(2) { 3.0 } else { -3.0 }, 0.0));
        }
        let t = Instant::now();
        self.app.ui(ctx);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        if CANVAS_FRAMES.contains(&self.frame) || NOTE_FRAMES.contains(&self.frame) {
            self.samples.push(ms);
        }
        if self.frame == CANVAS_FRAMES.end {
            report("Canvas frame, 2000 strokes", &mut self.samples);
        }
        if self.frame == NOTE_FRAMES.end {
            report("Typing frame, 50 KB note", &mut self.samples);
        }
        let shot_name = match self.frame {
            200 => Some("canvas.png"),
            238 => Some("note.png"),
            _ => None,
        };
        if let Some(name) = shot_name {
            self.shot = Some(name.into());
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
        }
        ctx.input(|i| {
            for e in &i.raw.events {
                if let (Event::Screenshot { image, .. }, Some(name), Ok(dir)) =
                    (e, self.shot.take(), std::env::var("BENCH_SHOTS"))
                {
                    let [w, h] = image.size;
                    let _ = image::save_buffer(
                        Path::new(&dir).join(name),
                        image.as_raw(),
                        w as u32,
                        h as u32,
                        image::ColorType::Rgba8,
                    );
                }
            }
        });
        if self.frame > NOTE_FRAMES.end + 5 {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

fn report(name: &str, s: &mut Vec<f32>) {
    s.sort_by(f32::total_cmp);
    println!("{name}: median {:.1} ms, 95% {:.1} ms", s[s.len() / 2], s[s.len() * 95 / 100]);
    s.clear();
}

fn prepare(dir: &Path) {
    for i in 0..2000 {
        let text = format!("# Note {i}\n\nOne [[Note {}]] and **bold** text.\n", (i + 1) % 2000);
        std::fs::write(dir.join(format!("Note {i}.md")), text).unwrap();
    }
    let mut c = Canvas::default();
    for i in 0..2000 {
        let (x, y) = ((i % 50) as f32 * 22.0 - 540.0, (i / 50) as f32 * 18.0 - 350.0);
        let point = |k: usize| {
            let t = k as f32 / 40.0;
            let y = y + (t * 9.0 + i as f32).sin() * 7.0;
            [x + t * 20.0, y, 0.3 + 0.4 * (t * 6.0).sin().abs()]
        };
        let ink = [Ink::White, Ink::Red, Ink::Yellow, Ink::Green, Ink::Blue][i % 5];
        c.add_stroke(ink, 2.0, (0..40).map(point).collect());
    }
    let note = NodeContent::File { file: "Note 1.md".into() };
    let a = c.add_node(pos2(-420.0, -160.0), vec2(240.0, 120.0), note);
    let text = NodeContent::Text { text: "The light went out, the café opened. What now?".into() };
    let b = c.add_node(pos2(40.0, 40.0), vec2(240.0, 80.0), text);
    c.connect(a, b);
    std::fs::write(dir.join("canvas.board"), c.to_json()).unwrap();
    let part = "## Part\n\nA line with **bold**, *italic* and `code` text, and a link to [[Note 5]], naïve.\n\n- item\n- [x] done task\n\n> a quoted line\n\n";
    std::fs::write(dir.join("long.md"), part.repeat(50 * 1024 / part.len())).unwrap();
}

fn main() -> eframe::Result {
    let dir = tempfile::tempdir().unwrap();
    prepare(dir.path());
    let settings = Settings { vault: Some(dir.path().to_owned()), ..Default::default() };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
        multisampling: 4,
        vsync: false,
        persistence_path: Some(dir.path().join(".bench.ron")),
        ..Default::default()
    };
    let start = Instant::now();
    eframe::run_native(
        "Dungeon bench",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            let app = DungeonApp::new(settings);
            Ok(Box::new(Bench { app, start, frame: 0, samples: vec![], shot: None }))
        }),
    )
}

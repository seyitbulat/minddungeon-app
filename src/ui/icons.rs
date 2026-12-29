//! Line icons on a 20 x 20 grid. Drawn here because the program takes no icon package.
use crate::ui::theme;
use eframe::egui::{Color32, IconData, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Map,
    Note,
    Folder,
    Search,
    Settings,
    Pen,
    Eraser,
    Text,
    Select,
    Arrow,
    Undo,
    Redo,
    Right,
    Down,
    Plus,
    Minus,
    Close,
    Picture,
}

/// Grid points in tenths, so the tables stay readable.
type Points = &'static [(i16, i16)];

enum Part {
    Line(Points),
    Loop(Points),
    /// Center and radius.
    Ring((i16, i16), i16),
}

use Part::{Line, Loop, Ring};

const BACK: Points = &[
    (35, 75),
    (120, 75),
    (140, 80),
    (155, 95),
    (160, 115),
    (155, 135),
    (140, 150),
    (120, 155),
    (80, 155),
];

fn parts(icon: Icon) -> &'static [Part] {
    match icon {
        Icon::Map => &[
            Loop(&[
                (30, 50),
                (80, 30),
                (120, 50),
                (170, 30),
                (170, 150),
                (120, 170),
                (80, 150),
                (30, 170),
            ]),
            Line(&[(80, 30), (80, 150)]),
            Line(&[(120, 50), (120, 170)]),
        ],
        Icon::Note => &[
            Loop(&[(50, 25), (120, 25), (160, 65), (160, 175), (50, 175)]),
            Line(&[(120, 25), (120, 65), (160, 65)]),
            Line(&[(80, 110), (130, 110)]),
            Line(&[(80, 140), (130, 140)]),
        ],
        Icon::Folder => &[Loop(&[(25, 50), (75, 50), (92, 72), (175, 72), (175, 155), (25, 155)])],
        Icon::Search => &[Ring((90, 90), 55), Line(&[(132, 132), (170, 170)])],
        Icon::Settings => &[
            Line(&[(30, 60), (100, 60)]),
            Line(&[(140, 60), (170, 60)]),
            Line(&[(30, 140), (60, 140)]),
            Line(&[(100, 140), (170, 140)]),
            Ring((120, 60), 20),
            Ring((80, 140), 20),
        ],
        Icon::Pen => &[
            Loop(&[(30, 170), (40, 130), (135, 35), (165, 65), (70, 160)]),
            Line(&[(115, 55), (145, 85)]),
        ],
        Icon::Eraser => &[
            Loop(&[
                (85, 165),
                (60, 165),
                (26, 131),
                (26, 121),
                (117, 30),
                (127, 30),
                (171, 74),
                (171, 84),
                (90, 165),
            ]),
            Line(&[(70, 77), (123, 130)]),
            Line(&[(90, 165), (170, 165)]),
        ],
        Icon::Text => &[
            Line(&[(40, 60), (40, 40), (160, 40), (160, 60)]),
            Line(&[(100, 40), (100, 160)]),
            Line(&[(75, 160), (125, 160)]),
        ],
        Icon::Select => &[Loop(&[(40, 30), (160, 90), (110, 108), (85, 160)])],
        Icon::Arrow => &[Line(&[(40, 160), (160, 40)]), Line(&[(85, 40), (160, 40), (160, 115)])],
        // `paint` turns it around for `Redo`.
        Icon::Undo | Icon::Redo => &[Line(&[(70, 40), (35, 75), (70, 110)]), Line(BACK)],
        Icon::Right => &[Line(&[(75, 45), (130, 100), (75, 155)])],
        Icon::Down => &[Line(&[(45, 75), (100, 130), (155, 75)])],
        Icon::Plus => &[Line(&[(100, 40), (100, 160)]), Line(&[(40, 100), (160, 100)])],
        Icon::Minus => &[Line(&[(40, 100), (160, 100)])],
        Icon::Picture => &[
            Loop(&[(25, 40), (175, 40), (175, 160), (25, 160)]),
            Line(&[(30, 145), (75, 95), (105, 128), (130, 105), (170, 145)]),
            Ring((130, 75), 14),
        ],
        Icon::Close => &[Line(&[(50, 50), (150, 150)]), Line(&[(150, 50), (50, 150)])],
    }
}

/// Draws the icon into `rect`, which should be square.
pub fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let scale = rect.width() / 200.0;
    let stroke = Stroke::new(16.0 * scale, color);
    let at = |&(x, y): &(i16, i16)| -> Pos2 {
        let x = if icon == Icon::Redo { 200 - x } else { x };
        rect.min + pos2(f32::from(x), f32::from(y)).to_vec2() * scale
    };
    for part in parts(icon) {
        painter.add(match part {
            Line(points) => Shape::line(points.iter().map(at).collect(), stroke),
            Loop(points) => Shape::closed_line(points.iter().map(at).collect(), stroke),
            Ring(center, radius) => {
                Shape::circle_stroke(at(center), f32::from(*radius) * scale, stroke)
            }
        });
    }
}

/// The map on a dark ground, for the title bar and the taskbar. `examples/make_icon.rs` turns it
/// into the icon of the `.exe`.
pub fn app_icon(size: usize) -> IconData {
    let (ground, line) = (theme::PANEL, theme::ACCENT);
    let lines: Vec<Vec<(f32, f32)>> = parts(Icon::Map)
        .iter()
        .map(|part| match part {
            Line(points) => points.to_vec(),
            Loop(points) => points.iter().chain(points.first()).copied().collect(),
            Ring(..) => Vec::new(),
        })
        .map(|points| points.iter().map(|(x, y)| (f32::from(*x), f32::from(*y))).collect())
        .collect();
    // Grid units per pixel, and where the picture begins: the map keeps a margin on every side.
    let (unit, first) = (216.0 / size as f32, -8.0);
    let mut rgba = Vec::with_capacity(size * size * 4);
    let round = size as f32 * 0.22;
    for i in 0..size * size {
        let p = pos2((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
        let at = pos2(first + p.x * unit, first + p.y * unit);
        let far = lines.iter().flat_map(|l| l.windows(2)).map(|w| distance(at, w[0], w[1]));
        // One pixel of blur at the edge, or the lines would look like stairs.
        let ink = (9.0 / unit - far.fold(f32::MAX, f32::min) / unit + 0.5).clamp(0.0, 1.0);
        let corner = Rect::from_min_size(Pos2::ZERO, Vec2::splat(size as f32)).shrink(round);
        let solid = (round + 0.5 - corner.distance_to_pos(p)).clamp(0.0, 1.0);
        let color = ground.lerp_to_gamma(line, ink);
        rgba.extend([color.r(), color.g(), color.b(), (solid * 255.0) as u8]);
    }
    IconData { rgba, width: size as u32, height: size as u32 }
}

fn distance(p: Pos2, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (a, b) = (Pos2::from(a), Pos2::from(b));
    let along = ((p - a).dot(b - a) / (b - a).length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + (b - a) * along)
}

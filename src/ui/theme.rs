use crate::core::canvas::Ink;
use crate::core::markdown::{Style, highlight};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontFamily, FontId, Shadow, Stroke, TextStyle,
};
use std::sync::Arc;

/// The map and the page behind a note.
pub const BG: Color32 = Color32::from_rgb(0x15, 0x18, 0x1b);
/// Sidebar, header and dialogs.
pub const PANEL: Color32 = Color32::from_rgb(0x1c, 0x20, 0x24);
/// What lies above the rest: tools, and whatever the pointer is on.
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x2b, 0x31);
pub const CARD: Color32 = Color32::from_rgb(0x26, 0x2c, 0x32);
pub const LINE: Color32 = Color32::from_rgb(0x30, 0x36, 0x3d);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x3b, 0x43, 0x4b);
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xea, 0xe4);
/// Longer text that is not the main thing.
pub const SOFT: Color32 = Color32::from_rgb(0xb4, 0xbc, 0xc4);
pub const MUTED: Color32 = Color32::from_rgb(0x9b, 0xa4, 0xad);
/// Lines on the map and the signs of the markdown.
pub const FAINT: Color32 = Color32::from_rgb(0x7c, 0x86, 0x8f);
pub const ACCENT: Color32 = Color32::from_rgb(0xf0, 0xb4, 0x5a);
/// Behind what is selected, and the text on it.
pub const ACCENT_BG: Color32 = Color32::from_rgb(0x3a, 0x31, 0x22);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0xf6, 0xce, 0x8e);
/// Text of the text cards and of messages.
pub const ON_ACCENT_BG: Color32 = Color32::from_rgb(0xf8, 0xe9, 0xcd);
/// Text on a button filled with `ACCENT`.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1b, 0x14, 0x08);
/// A pressed choice on a `RAISED` ground.
pub const PRESSED: Color32 = Color32::from_rgb(0x43, 0x4c, 0x55);
pub const SHADOW: Color32 = Color32::from_black_alpha(110);
pub const LINK: Color32 = Color32::from_rgb(0x8f, 0xbc, 0xf7);
pub const TEXT_SIZE: f32 = 17.0;
const HEADING_SIZE: f32 = 30.0;
pub const STRONG: Color32 = Color32::WHITE;

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Under whatever floats over the rest.
pub fn shadow() -> Shadow {
    Shadow { offset: [0, 10], blur: 28, spread: 0, color: SHADOW }
}

/// Maps a logical ink name to its display color.
pub fn ink_color(ink: Ink) -> Color32 {
    match ink {
        Ink::White => Color32::from_rgb(0xec, 0xec, 0xf0),
        Ink::Red => Color32::from_rgb(0xf0, 0x6a, 0x6a),
        Ink::Yellow => Color32::from_rgb(0xf2, 0xcc, 0x5c),
        Ink::Green => Color32::from_rgb(0x7c, 0xcf, 0x8a),
        Ink::Blue => Color32::from_rgb(0x6f, 0xa8, 0xf5),
    }
}

/// The look of one highlighted stretch in the editor.
pub fn text_format(style: Style) -> TextFormat {
    let size = match style.heading {
        1 => HEADING_SIZE,
        2 => 23.0,
        3 => 19.0,
        _ => TEXT_SIZE,
    };
    let family = if style.code {
        FontFamily::Monospace
    } else if style.heading > 0 || (style.strong && !style.syntax) {
        bold()
    } else {
        FontFamily::Proportional
    };
    let color = if style.syntax {
        FAINT
    } else if style.tag {
        ACCENT
    } else if style.link {
        LINK
    } else if style.quote || style.meta {
        MUTED
    } else {
        TEXT
    };
    let mut format = TextFormat::simple(FontId::new(size, family), color);
    let spacing = if style.heading > 0 { 1.35 } else { 1.6 };
    format.line_height = Some((size * spacing).round());
    format.italics = style.emphasis;
    if style.strike {
        format.strikethrough = Stroke::new(1.0, color);
    }
    if style.code {
        format.background = CARD;
    }
    format
}

/// The editor text with its styles. It holds every byte, or the cursor would drift.
pub fn layout_job(text: &str, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for span in highlight(text) {
        job.append(&text[span.range], 0.0, text_format(span.style));
    }
    // Without a section an empty text has no row height, so no visible cursor.
    if job.sections.is_empty() {
        job.append("", 0.0, text_format(Style::default()));
    }
    job
}

/// The look of the reading view. The app paints all text in one colour, which would hide links and
/// bold words there.
pub fn reading_style(style: &mut egui::Style) {
    let v = &mut style.visuals;
    v.override_text_color = None;
    v.widgets.noninteractive.fg_stroke.color = TEXT;
    // The viewer has no bold font, it only paints strong text in this colour.
    v.widgets.active.fg_stroke.color = STRONG;
    let sizes = [(TextStyle::Body, TEXT_SIZE), (TextStyle::Heading, HEADING_SIZE)];
    for (text_style, size) in sizes {
        style.text_styles.insert(text_style, FontId::proportional(size));
    }
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(TEXT_SIZE - 1.0));
}

/// Called once at startup.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let mut bold_list = fallback.clone();
    for (key, file) in [("segoe", "segoeui.ttf"), ("segoe-bold", "segoeuib.ttf")] {
        // Without the font file, egui's own font stays.
        if let Ok(bytes) = std::fs::read(format!("C:/Windows/Fonts/{file}")) {
            fonts.font_data.insert(key.into(), Arc::new(FontData::from_owned(bytes)));
            if key == "segoe-bold" {
                bold_list.insert(0, key.into());
            } else if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.insert(0, key.into());
            }
        }
    }
    // This family must always be registered, or egui panics while drawing.
    fonts.families.insert(bold(), bold_list);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.window_stroke = Stroke::new(1.0, LINE_STRONG);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    let w = &mut v.widgets;
    for (widget, fill) in
        [(&mut w.inactive, RAISED), (&mut w.hovered, LINE), (&mut w.active, LINE_STRONG)]
    {
        widget.weak_bg_fill = fill;
        widget.bg_fill = fill;
        widget.corner_radius = CornerRadius::same(6);
    }
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = LINK;
    v.selection.bg_fill = ACCENT_BG;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    ctx.set_visuals_of(egui::Theme::Dark, v);
}

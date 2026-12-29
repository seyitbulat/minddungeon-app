//! How a card looks on the map. Everything grows and shrinks with `zoom`.
use crate::core::canvas::{Node, NodeContent};
use crate::core::index::Index;
use crate::core::lang::t;
use crate::core::markdown::{plain_preview, tag_ranges};
use crate::core::rename::below_title;
use crate::core::vault::is_board;
use crate::ui::icons::{Icon, paint as paint_icon};
use crate::ui::pictures::{Picture, Pictures};
use crate::ui::theme;
use eframe::egui::epaint::RectShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Color32, Context, FontId, Painter, Pos2, Rect, Shadow, Stroke, StrokeKind, Vec2, pos2, vec2,
};

/// Between the edge of a card and its text.
pub const PAD: f32 = 12.0;
/// Size of the text in a text card. Their heights are saved for this size.
pub const FONT: f32 = 15.0;
const TITLE: f32 = 16.0;
const BODY: f32 = 14.0;
pub const RADIUS: f32 = 10.0;
/// Height of a new text card, and the least it can have.
pub const TEXT_CARD_HEIGHT: f32 = 48.0;
/// Radius of the handle, and how far from its center a press still counts, in screen pixels.
pub const HANDLE: f32 = 6.0;
pub const HANDLE_REACH: f32 = 14.0;

/// Rounded to whole sizes: every in-between size fills the font atlas again.
pub fn font_size(size: f32, zoom: f32) -> f32 {
    (size * zoom).floor().max(1.0)
}

/// Height of a text card with this width. Measured at zoom 1: the same text gives the same card at
/// every zoom.
pub fn text_height(ctx: &Context, text: &str, width: f32) -> f32 {
    let (font, wrap) = (FontId::proportional(FONT), (width - 2.0 * PAD).max(1.0));
    let galley = ctx.fonts_mut(|f| f.layout(text.to_owned(), font, theme::TEXT, wrap));
    (galley.size().y + 2.0 * PAD).max(TEXT_CARD_HEIGHT)
}

/// Draws `node`, which covers `rect` on the screen. The text being `written` is drawn by its
/// text box.
pub fn paint(painter: &Painter, node: &Node, rect: Rect, zoom: f32, written: bool, index: &Index) {
    let is_text = matches!(node.content, NodeContent::Text { .. });
    let radius = RADIUS * zoom;
    shadow(painter, rect, radius, zoom);
    let (fill, border) = if is_text {
        (theme::ACCENT_BG, Stroke::NONE)
    } else {
        (theme::CARD, Stroke::new(1.0, theme::LINE_STRONG))
    };
    painter.rect(rect, radius, fill, border, StrokeKind::Inside);
    if font_size(FONT, zoom) < 4.0 {
        return;
    }
    let painter = painter.with_clip_rect(rect);
    let inner = rect.shrink(PAD * zoom);
    match &node.content {
        NodeContent::Text { .. } if written => {}
        NodeContent::Text { text } => {
            let font = FontId::proportional(font_size(FONT, zoom));
            let galley =
                painter.layout(text.clone(), font, theme::ON_ACCENT_BG, inner.width().max(1.0));
            painter.galley(inner.min, galley, theme::ON_ACCENT_BG);
        }
        NodeContent::File { file } => paint_file(&painter, file, inner, zoom, index),
    }
}

fn shadow(painter: &Painter, rect: Rect, radius: f32, zoom: f32) {
    // Far away a shadow is only dirt around the card.
    if zoom >= 0.4 {
        let (blur, down) = ((14.0 * zoom).min(60.0) as u8, (4.0 * zoom).min(30.0) as i8);
        let shadow = Shadow { offset: [0, down], blur, spread: 0, color: theme::SHADOW };
        painter.add(shadow.as_shape(rect, radius));
    }
}

/// The size of the card for a picture with this many points: as large as a few cards at most, and
/// never so small that it could not be taken hold of.
pub fn picture_size(points: (u32, u32)) -> Vec2 {
    let points = vec2(points.0 as f32, points.1 as f32);
    let longest = points.max_elem().max(1.0);
    // Of a very thin picture the card shows more ground than picture, but it can be held.
    (points * (longest.clamp(96.0, 360.0) / longest)).max(Vec2::splat(24.0))
}

/// Draws a picture into `rect`. If the file was replaced by one of another shape, it keeps its own.
pub fn paint_picture(
    painter: &Painter,
    file: &str,
    rect: Rect,
    zoom: f32,
    pictures: &mut Pictures,
) {
    let radius = RADIUS * zoom;
    match pictures.get(painter.ctx(), file) {
        Picture::Ready(texture) => {
            let size = texture.size_vec2();
            let mut size = size * (rect.size() / size).min_elem();
            // The size of a card is rounded, and a hair of ground at one side looks like a mistake.
            if (size - rect.size()).abs().max_elem() < 1.5 {
                size = rect.size();
            }
            let place = Rect::from_center_size(rect.center(), size);
            shadow(painter, place, radius, zoom);
            let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            let shape = RectShape::filled(place, radius, Color32::WHITE);
            painter.add(shape.with_texture(texture.id(), whole));
        }
        other => {
            let broken = matches!(other, Picture::Broken);
            let border = Stroke::new(1.0, theme::LINE_STRONG);
            painter.rect(rect, radius, theme::CARD, border, StrokeKind::Inside);
            let painter = painter.with_clip_rect(rect);
            if !broken {
                let side = (28.0 * zoom).min(rect.size().min_elem() * 0.5);
                let mark = Rect::from_center_size(rect.center(), Vec2::splat(side));
                paint_icon(&painter, Icon::Picture, mark, theme::FAINT);
                return;
            }
            let inner = rect.shrink(PAD * zoom);
            let mark = Rect::from_min_size(inner.min, Vec2::splat(16.0 * zoom));
            paint_icon(&painter, Icon::Picture, mark, theme::MUTED);
            let name = file.rsplit_once('/').map_or(file, |(_, name)| name);
            let text = format!("{}: {name}", t().picture_missing);
            let font = FontId::proportional(font_size(12.0, zoom));
            let left = 22.0 * zoom;
            let width = (inner.width() - left).max(1.0);
            let galley = painter.layout(text, font, theme::MUTED, width);
            painter.galley(inner.min + vec2(left, 0.0), galley, theme::MUTED);
        }
    }
}

/// The name of the file, and as many whole lines of what it says as fit under it.
fn paint_file(painter: &Painter, file: &str, inner: Rect, zoom: f32, index: &Index) {
    let icon = if is_board(file) { Icon::Map } else { Icon::Note };
    let side = TITLE * zoom;
    let mark = Rect::from_min_size(inner.min + vec2(0.0, 3.0 * zoom), Vec2::splat(side));
    paint_icon(painter, icon, mark, theme::ACCENT);
    let title = index.title(file);
    let left = side + 8.0 * zoom;
    let font = FontId::new(font_size(TITLE, zoom), theme::bold());
    // A card that is too low for one line still shows the upper part of its name.
    let height = inner.height().max(2.0 * font.size);
    let name = lines(painter, &title, font, theme::TEXT, inner.width() - left, height);
    let below = name.map_or(0.0, |galley| {
        let height = galley.size().y;
        painter.galley(inner.min + vec2(left, 0.0), galley, theme::TEXT);
        height + 4.0 * zoom
    });
    let preview = plain_preview(index.text(file), 200);
    let body = below_title(&title, &preview);
    let font = FontId::proportional(font_size(BODY, zoom));
    // Letters may come a little closer to the lower edge than to the others.
    let room = inner.height() + PAD * 0.5 * zoom - below;
    if let Some(galley) = lines(painter, body, font, theme::SOFT, inner.width(), room) {
        painter.galley(inner.min + vec2(0.0, below), galley, theme::SOFT);
    }
}

/// Lays out the lines of `text` that fit into `height` as a whole, with its tags in color. The
/// last one ends in `…` if there is more.
fn lines(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    height: f32,
) -> Option<std::sync::Arc<eframe::egui::Galley>> {
    painter.ctx().fonts_mut(|fonts| {
        let rows = (height / fonts.row_height(&font) + 0.05).floor();
        if rows < 1.0 || text.is_empty() {
            return None;
        }
        let mut job = LayoutJob::default();
        job.wrap.max_width = width.max(1.0);
        job.wrap.max_rows = rows as usize;
        let mut at = 0;
        let add = |job: &mut LayoutJob, range: std::ops::Range<usize>, color| {
            if !range.is_empty() {
                job.append(&text[range], 0.0, TextFormat::simple(font.clone(), color));
            }
        };
        for tag in tag_ranges(text) {
            add(&mut job, at..tag.start, color);
            at = tag.end;
            add(&mut job, tag, theme::ACCENT);
        }
        add(&mut job, at..text.len(), color);
        Some(fonts.layout_job(job))
    })
}

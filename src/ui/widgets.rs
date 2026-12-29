//! The controls that every part of the window is made of.
use crate::core::lang::upper;
use crate::ui::icons::{Icon, paint};
use crate::ui::theme;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    Align2, Color32, FontFamily, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetType, pos2, vec2,
};

pub const ROW: f32 = 34.0;
const SIDE: f32 = 12.0;

/// One line of `text`, cut with `…` at `width`, centered on `y`.
fn line(ui: &Ui, text: &str, font: FontId, color: Color32, left: f32, y: f32, width: f32) {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    // The letters sit low in the line, so its middle would look too low next to an icon.
    ui.painter().galley(pos2(left, y - galley.size().y * 0.5 - 1.5), galley, color);
}

fn icon_at(ui: &Ui, icon: Icon, left: f32, y: f32, size: f32, color: Color32) {
    let rect = Rect::from_center_size(pos2(left + size * 0.5, y), vec2(size, size));
    paint(ui.painter(), icon, rect, color);
}

/// A line of a list: icon and name, clickable and draggable over its whole width.
pub fn row(ui: &mut Ui, icon: Icon, text: &str, selected: bool, indent: f32) -> Response {
    let size = vec2(ui.available_width(), ROW);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click_and_drag());
    r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, text));
    let (fill, color, mark, family) = if selected {
        (theme::ACCENT_BG, theme::ACCENT_TEXT, theme::ACCENT, theme::bold())
    } else if r.hovered() {
        (theme::RAISED, theme::TEXT, theme::MUTED, FontFamily::Proportional)
    } else {
        (Color32::TRANSPARENT, theme::TEXT, theme::MUTED, FontFamily::Proportional)
    };
    // A folder can hold thousands of files, and few of them are in sight.
    if !ui.is_rect_visible(rect) {
        return r;
    }
    ui.painter().rect_filled(rect, 6.0, fill);
    let left = rect.left() + SIDE + indent;
    let y = rect.center().y;
    icon_at(ui, icon, left, y, 17.0, mark);
    let text_left = left + 27.0;
    line(ui, text, FontId::new(14.0, family), color, text_left, y, rect.right() - 8.0 - text_left);
    r
}

/// The title of a group of rows. `open`: the group can be folded, and this is its state.
pub fn section(ui: &mut Ui, title: &str, open: Option<bool>, color: Color32) -> Response {
    let sense = if open.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), sense);
    let kind = if open.is_some() { WidgetType::CollapsingHeader } else { WidgetType::Label };
    r.widget_info(|| WidgetInfo::labeled(kind, true, title));
    let color = if r.hovered() && open.is_some() { theme::TEXT } else { color };
    let mut left = rect.left() + SIDE;
    if let Some(open) = open {
        let icon = if open { Icon::Down } else { Icon::Right };
        icon_at(ui, icon, left - 1.0, rect.center().y, 12.0, color);
        left += 20.0;
    }
    let mut format = TextFormat::simple(FontId::new(12.0, theme::bold()), color);
    format.extra_letter_spacing = 0.6;
    let mut job = LayoutJob::single_section(upper(title), format);
    job.wrap = TextWrapping::truncate_at_width((rect.right() - 36.0 - left).max(1.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let top = rect.center().y - galley.size().y * 0.5;
    ui.painter().galley(pos2(left, top), galley, color);
    r
}

/// A square button with an icon only. `label` is its tooltip and its name for screen readers.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, size: f32, color: Color32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    icon_look(ui, &r, rect, icon, label, color);
    r.on_hover_text(label)
}

fn icon_look(ui: &Ui, r: &Response, rect: Rect, icon: Icon, label: &str, color: Color32) {
    let enabled = ui.is_enabled();
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if r.hovered() {
        ui.painter().rect_filled(rect, 6.0, theme::RAISED);
    }
    let icon_rect = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
    paint(ui.painter(), icon, icon_rect, color);
}

/// The button at the right end of the line that `section` has just drawn.
pub fn section_button(ui: &mut Ui, line: Rect, icon: Icon, label: &str, color: Color32) -> bool {
    let rect = Rect::from_center_size(pos2(line.right() - 18.0, line.center().y), vec2(30.0, 30.0));
    let r = ui.interact(rect, ui.id().with(("section", label)), Sense::click());
    icon_look(ui, &r, rect, icon, label, color);
    r.on_hover_text(label).clicked()
}

/// A round button that stays pressed.
pub fn chip(ui: &mut Ui, text: &str, on: bool) -> Response {
    let color = if on { theme::ACCENT_TEXT } else { theme::SOFT };
    let font = FontId::proportional(13.0);
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font.clone(), color));
    let width = (galley.size().x + 24.0).min(ui.max_rect().width());
    let (rect, r) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, text));
    let fill = match (on, r.hovered()) {
        (true, _) => theme::ACCENT_BG,
        (false, true) => theme::RAISED,
        (false, false) => Color32::TRANSPARENT,
    };
    let border = Stroke::new(1.0, if on { theme::ACCENT } else { theme::LINE_STRONG });
    ui.painter().rect(rect, 14.0, fill, border, StrokeKind::Inside);
    line(ui, text, font, color, rect.left() + 12.0, rect.center().y, rect.width() - 24.0);
    r
}

/// Looks like a text box, but a click opens the search dialog. `keys` is its shortcut.
pub fn search_box(ui: &mut Ui, text: &str, keys: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    let border = if r.hovered() { theme::LINE_STRONG } else { theme::LINE };
    ui.painter().rect(rect, 8.0, theme::BG, Stroke::new(1.0, border), StrokeKind::Inside);
    let y = rect.center().y;
    icon_at(ui, Icon::Search, rect.left() + SIDE, y, 18.0, theme::MUTED);
    let font = FontId::proportional(12.0);
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(keys.to_owned(), font, theme::MUTED));
    let size = galley.size() + vec2(12.0, 4.0);
    let keys = Align2::RIGHT_CENTER.anchor_size(pos2(rect.right() - 10.0, y), size);
    let border = Stroke::new(1.0, theme::LINE_STRONG);
    ui.painter().rect_stroke(keys, 4.0, border, StrokeKind::Inside);
    ui.painter().galley(keys.min + vec2(6.0, 2.0), galley, theme::MUTED);
    let left = rect.left() + 41.0;
    let font = FontId::proportional(14.0);
    line(ui, text, font, theme::MUTED, left, y, keys.left() - 8.0 - left);
    r
}

/// Icon over name. The pressed one is the tool in hand.
pub fn tool_button(ui: &mut Ui, icon: Icon, name: &str, on: bool, width: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 60.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, name));
    let (fill, color) = match (on, r.hovered()) {
        (true, _) => (theme::ACCENT, theme::ON_ACCENT),
        (false, true) => (theme::LINE, theme::TEXT),
        (false, false) => (Color32::TRANSPARENT, theme::TEXT),
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    let center = pos2(rect.center().x, rect.top() + 22.0);
    paint(ui.painter(), icon, Rect::from_center_size(center, vec2(22.0, 22.0)), color);
    let font = FontId::proportional(13.0);
    let below = pos2(rect.center().x, rect.top() + 43.0);
    ui.painter().with_clip_rect(rect).text(below, Align2::CENTER_CENTER, name, font, color);
    r
}

fn choice(ui: &mut Ui, size: Vec2, name: &str, on: bool) -> (Rect, Response) {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, name));
    if on || r.hovered() {
        let fill = if on { theme::PRESSED } else { theme::LINE };
        ui.painter().rect_filled(rect, 8.0, fill);
    }
    (rect, r.on_hover_text(name))
}

pub fn ink_button(ui: &mut Ui, color: Color32, name: &str, on: bool) -> Response {
    let (rect, r) = choice(ui, vec2(40.0, 40.0), name, on);
    ui.painter().circle_filled(rect.center(), 10.0, color);
    r
}

pub fn width_button(ui: &mut Ui, width: f32, name: &str, on: bool) -> Response {
    let (rect, r) = choice(ui, vec2(44.0, 40.0), name, on);
    let line = Rect::from_center_size(rect.center(), vec2(24.0, width));
    ui.painter().rect_filled(line, width * 0.5, theme::TEXT);
    r
}

/// A button with text only. `main` is the one that most people are here for.
pub fn small_button(ui: &mut Ui, text: &str, main: bool) -> Response {
    let (font, color) = if main {
        (FontId::new(14.0, theme::bold()), theme::ON_ACCENT)
    } else {
        (FontId::proportional(14.0), theme::TEXT)
    };
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, color));
    let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x + 28.0, 36.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    let fill = match (main, r.hovered()) {
        (true, false) => theme::ACCENT,
        (true, true) => theme::ACCENT_TEXT,
        (false, true) => theme::LINE,
        (false, false) => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().galley(rect.center() - galley.size() * 0.5 - vec2(0.0, 1.0), galley, color);
    r
}

/// A button that is there, but not the one most people are here for.
pub fn outlined_button(ui: &mut Ui, text: &str) -> Response {
    let r = small_button(ui, text, false);
    let border = Stroke::new(1.0, theme::LINE_STRONG);
    ui.painter().rect_stroke(r.rect, 6.0, border, StrokeKind::Inside);
    r
}

/// Icon and text side by side, `width` wide or as wide as they need.
fn labeled(ui: &mut Ui, icon: Icon, text: &str, width: Option<f32>, main: bool) -> Response {
    let color = if main { theme::ON_ACCENT } else { theme::TEXT };
    let mark = if main { theme::ON_ACCENT } else { theme::ACCENT };
    let font = FontId::new(14.0, if main { theme::bold() } else { FontFamily::Proportional });
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font.clone(), color));
    let inner = galley.size().x + 26.0;
    let width = width.unwrap_or(inner + 24.0).min(ui.available_width());
    let height = if main { 44.0 } else { 36.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    let fill = match (main, r.hovered()) {
        (true, false) => theme::ACCENT,
        (true, true) => theme::ACCENT_TEXT,
        (false, true) => theme::RAISED,
        (false, false) => Color32::TRANSPARENT,
    };
    let border = if main { Stroke::NONE } else { Stroke::new(1.0, theme::LINE_STRONG) };
    ui.painter().rect(rect, 8.0, fill, border, StrokeKind::Inside);
    let left = (rect.center().x - inner * 0.5).max(rect.left() + 12.0);
    icon_at(ui, icon, left, rect.center().y, 17.0, mark);
    line(ui, text, font, color, left + 26.0, rect.center().y, rect.right() - 10.0 - left - 26.0);
    r
}

/// Leads to another document.
pub fn link_button(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    labeled(ui, icon, text, None, false)
}

/// One of the few things to begin with. `main` is the first of them.
pub fn start_button(ui: &mut Ui, icon: Icon, text: &str, main: bool) -> Response {
    labeled(ui, icon, text, Some(240.0), main)
}

/// Two or more names of which one is chosen. Returns the chosen one.
pub fn segments<const N: usize>(ui: &mut Ui, names: [&str; N], chosen: usize) -> usize {
    let bold = FontId::new(13.0, theme::bold());
    let width = |name: &str| {
        ui.fonts_mut(|f| f.layout_no_wrap(name.to_owned(), bold.clone(), theme::TEXT)).size().x
    };
    // All as wide as the widest, so nothing moves when the choice does.
    let widest = names.iter().map(|name| width(name) + 24.0).fold(68.0, f32::max);
    let each = vec2(widest, 28.0);
    let size = vec2(each.x * N as f32 + 8.0, 36.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 8.0, theme::BG);
    let mut now = chosen;
    for (i, name) in names.into_iter().enumerate() {
        let min = rect.min + vec2(4.0 + each.x * i as f32, 4.0);
        let part = Rect::from_min_size(min, each);
        let r = ui.interact(part, ui.id().with(("segment", i)), Sense::click());
        let on = i == chosen;
        r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, name));
        if on {
            ui.painter().rect_filled(part, 6.0, theme::LINE);
        }
        let color = if on || r.hovered() { theme::TEXT } else { theme::MUTED };
        let font = FontId::new(13.0, if on { theme::bold() } else { FontFamily::Proportional });
        let at = part.center() - vec2(0.0, 1.0);
        ui.painter().text(at, Align2::CENTER_CENTER, name, font, color);
        if r.clicked() {
            now = i;
        }
    }
    now
}

/// The name of the open document. A click changes it.
pub fn title_button(ui: &mut Ui, icon: Icon, text: &str, action: &str, max: f32) -> Response {
    let font = FontId::new(20.0, theme::bold());
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT));
    let width = (galley.size().x + 46.0).min(max.max(60.0));
    let (rect, r) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    let name = format!("{text} · {action}");
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
    if r.hovered() {
        ui.painter().rect_filled(rect, 8.0, theme::RAISED);
    }
    let y = rect.center().y;
    icon_at(ui, icon, rect.left() + 4.0, y, 22.0, theme::ACCENT);
    line(
        ui,
        text,
        font,
        theme::TEXT,
        rect.left() + 38.0,
        y,
        rect.right() - 6.0 - rect.left() - 38.0,
    );
    r.on_hover_text(action)
}

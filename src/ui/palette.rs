use crate::core::index::Index;
use crate::core::lang::t;
use crate::core::search::{quick_open, search_text};
use crate::core::vault::{Entry, is_board};
use crate::ui::app::Action;
use crate::ui::icons::{Icon, paint};
use crate::ui::widgets::segments;
use crate::ui::{dialog, theme};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, FontId, Id, Key, Modal, Modifiers, Rect, Response, RichText, Sense, WidgetInfo,
    WidgetType, pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKind {
    Files,
    Text,
}

/// The dialog that finds a file or a line by typing.
pub struct Palette {
    pub kind: PaletteKind,
    pub query: String,
    selected: usize,
    /// First frame.
    fresh: bool,
}

impl Palette {
    pub fn new(kind: PaletteKind) -> Self {
        Self { kind, query: String::new(), selected: 0, fresh: true }
    }

    /// Changes what is searched and keeps what was typed.
    pub fn switch(&mut self, kind: PaletteKind) {
        self.kind = kind;
        self.selected = 0;
        // The other list was scrolled elsewhere; the first row has to be in sight.
        self.fresh = true;
    }

    /// Draws the dialog. It closes when this returns `false`.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        entries: &[Entry],
        index: &Index,
        actions: &mut Vec<Action>,
    ) -> bool {
        // Taken before the text box is drawn, or it would eat them.
        let (up, down, enter) = ctx.input_mut(|i| {
            let mut hit = |key| i.consume_key(Modifiers::NONE, key);
            (hit(Key::ArrowUp), hit(Key::ArrowDown), hit(Key::Enter))
        });
        let mut open = true;
        let modal = Modal::new(Id::new("palette")).frame(dialog::frame()).show(ctx, |ui| {
            // A fixed height: a dialog that opens empty does not grow when results come, and one that
            // changes its size jumps with every letter.
            let size = dialog::room(ctx, vec2(560.0, 430.0));
            ui.set_width(size.x);
            ui.set_height(size.y);
            let hint = match self.kind {
                PaletteKind::Files => t().open_file,
                PaletteKind::Text => t().search_text,
            };
            let input = egui::TextEdit::singleline(&mut self.query)
                .hint_text(RichText::new(hint).color(theme::MUTED))
                .font(FontId::proportional(16.0))
                .margin(vec2(12.0, 10.0))
                .desired_width(f32::INFINITY);
            let r = ui.add(input);
            r.request_focus();
            ui.add_space(4.0);
            let kinds = [PaletteKind::Files, PaletteKind::Text];
            let now = usize::from(self.kind == PaletteKind::Text);
            let chosen = segments(ui, [t().in_names, t().in_texts], now);
            if chosen != now {
                self.switch(kinds[chosen]);
            }
            ui.add_space(4.0);
            // egui remembers where the list was scrolled to. The selected row has to be in sight, or
            // Enter opens a note the user does not see.
            let to_top = r.changed() || std::mem::take(&mut self.fresh);
            if r.changed() {
                self.selected = 0;
            }
            let rows: Vec<(String, String)> = match self.kind {
                PaletteKind::Files => quick_open(&self.query, entries, index)
                    .into_iter()
                    .take(50)
                    .map(|i| (entries[i].rel.clone(), index.title(&entries[i].rel)))
                    .collect(),
                PaletteKind::Text => {
                    let hits = search_text(&self.query, entries, index, 50);
                    hits.into_iter().map(|h| (h.rel, h.snippet)).collect()
                }
            };
            if rows.is_empty() && !self.query.trim().is_empty() {
                // While files are still being read, "nothing found" would be a lie.
                let note = if index.is_pending() { t().reading_files } else { t().nothing_found };
                ui.label(RichText::new(note).color(theme::MUTED));
            }
            // The list can also shrink on its own, when a file disappears.
            let last = rows.len().saturating_sub(1);
            self.selected = (self.selected + usize::from(down)).min(last);
            self.selected = self.selected.saturating_sub(usize::from(up));
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if to_top {
                area = area.vertical_scroll_offset(0.0);
            }
            area.show(ui, |ui| {
                for (i, (rel, text)) in rows.into_iter().enumerate() {
                    let selected = i == self.selected;
                    let icon = if is_board(&rel) { Icon::Map } else { Icon::Note };
                    let r = row(ui, selected, icon, &text, &rel);
                    if selected && (up || down) {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() || (enter && selected) {
                        actions.push(Action::Open(rel));
                        open = false;
                    }
                }
            });
        });
        open && !modal.should_close()
    }
}

/// Two lines, clickable as a whole. A long line is cut, so every row has the same height.
fn row(ui: &mut egui::Ui, selected: bool, icon: Icon, text: &str, path: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, text));
    if selected {
        ui.painter().rect_filled(rect, 8.0, theme::ACCENT_BG);
    } else if r.hovered() {
        ui.painter().rect_filled(rect, 8.0, theme::RAISED);
    }
    let mark = Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y), vec2(18.0, 18.0));
    paint(ui.painter(), icon, mark, if selected { theme::ACCENT } else { theme::MUTED });
    let color = if selected { theme::ACCENT_TEXT } else { theme::TEXT };
    for (y, size, text, color) in [(5.0, 15.0, text, color), (27.0, 12.0, path, theme::MUTED)] {
        let mut job = LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
        job.wrap = TextWrapping::truncate_at_width(rect.width() - 54.0);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(rect.min + vec2(42.0, y), galley, color);
    }
    r
}

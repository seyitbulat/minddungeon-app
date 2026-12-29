use crate::core::lang::t;
use crate::ui::{dialog, theme};
use eframe::egui::{self, RichText, ScrollArea};

/// Lists the shortcuts. The window closes when this returns `false`.
pub fn show(ctx: &egui::Context) -> bool {
    let close = dialog::show(ctx, "help", t().help, 480.0, |ui| {
        // With large text the list is taller than the window.
        let room = (ctx.content_rect().height() - 130.0).max(1.0);
        ScrollArea::vertical().min_scrolled_height(room).max_height(room).show(ui, |ui| {
            for (title, rows) in t().help_groups {
                ui.label(RichText::new(title).color(theme::ACCENT).family(theme::bold()));
                // In a narrow window both columns give way, and their texts wrap.
                let left = ((ui.available_width() - 16.0) * 0.5).min(200.0);
                let right = ui.available_width() - 16.0 - left;
                let grid = egui::Grid::new(title).num_columns(2).spacing([16.0, 6.0]);
                grid.min_col_width(left).max_col_width(right).show(ui, |ui| {
                    for (keys, what) in rows {
                        ui.label(*keys);
                        ui.label(RichText::new(*what).color(theme::MUTED));
                        ui.end_row();
                    }
                });
                ui.add_space(14.0);
            }
        });
    });
    !close
}

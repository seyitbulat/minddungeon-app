use crate::core::lang::{LANGUAGE_LABEL, Lang, t};
use crate::ui::app::Action;
use crate::ui::icons::Icon;
use crate::ui::settings::Settings;
use crate::ui::widgets::{icon_button, outlined_button, segments};
use crate::ui::{dialog, theme};
use eframe::egui::{self, Label, RichText};

/// Text sizes the buttons can reach. Below it nothing can be read, above it no dialog fits.
const SIZES: std::ops::RangeInclusive<i32> = 80..=200;

/// Draws the settings. The window closes when this returns `false`.
pub fn show(ctx: &egui::Context, settings: &mut Settings, actions: &mut Vec<Action>) -> bool {
    let mut open = true;
    let close = dialog::show(ctx, "settings", t().settings, 480.0, |ui| {
        line(ui, LANGUAGE_LABEL, |ui| {
            let now = Lang::ALL.iter().position(|l| *l == settings.lang).unwrap_or(0);
            settings.lang = Lang::ALL[segments(ui, Lang::ALL.map(Lang::name), now)];
        });
        line(ui, t().notes_folder, |ui| {
            if outlined_button(ui, t().change).clicked() {
                actions.push(Action::PickVault);
                open = false;
            }
            if let Some(path) = &settings.vault {
                let path = RichText::new(path.display().to_string()).color(theme::MUTED);
                ui.add(Label::new(path).truncate());
            }
        });
        line(ui, t().size, |ui| {
            // egui keeps this value itself, and Ctrl+Plus and Ctrl+Minus change it too.
            let percent = (ctx.zoom_factor() * 100.0).round() as i32;
            let step = |ui: &mut egui::Ui, icon, name, by| {
                let next = percent + by;
                let button = |ui: &mut egui::Ui| icon_button(ui, icon, name, 32.0, theme::TEXT);
                if ui.add_enabled_ui(SIZES.contains(&next), button).inner.clicked() {
                    ctx.set_zoom_factor(next as f32 / 100.0);
                }
            };
            step(ui, Icon::Minus, t().smaller, -10);
            ui.label(t().percent.replace("{}", &percent.to_string()));
            step(ui, Icon::Plus, t().larger, 10);
        });
    });
    open && !close
}

/// One setting: its name, and on the same line what changes it.
fn line(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let size = egui::vec2(124.0, 40.0);
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(size, layout, |ui| {
            ui.set_min_width(size.x);
            ui.label(name);
        });
        add(ui);
    });
}

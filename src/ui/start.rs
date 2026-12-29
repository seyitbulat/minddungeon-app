//! What the window shows while no document is open.
use crate::core::lang::{LANGUAGE_LABEL, t};
use crate::core::vault::EntryKind;
use crate::ui::app::Action;
use crate::ui::icons::Icon;
use crate::ui::settings::NAME;
use crate::ui::theme;
use crate::ui::widgets::start_button;
use eframe::egui::{RichText, Ui};

/// Returns whether the search was asked for.
pub fn show(ui: &mut Ui, has_folder: bool, actions: &mut Vec<Action>) -> bool {
    let mut find = false;
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() - 220.0).max(0.0) * 0.5);
        ui.spacing_mut().item_spacing.y = 8.0;
        if !has_folder {
            ui.label(RichText::new(NAME).size(28.0).family(theme::bold()));
            ui.label(RichText::new(t().pick_folder_hint).color(theme::SOFT));
            ui.add_space(8.0);
            if start_button(ui, Icon::Folder, t().pick_folder, true).clicked() {
                actions.push(Action::PickVault);
            }
            if start_button(ui, Icon::Settings, LANGUAGE_LABEL, false).clicked() {
                actions.push(Action::OpenSettings);
            }
            return;
        }
        let create = |kind| Action::Create(String::new(), kind);
        if start_button(ui, Icon::Map, t().new_map, true).clicked() {
            actions.push(create(EntryKind::Canvas));
        }
        if start_button(ui, Icon::Note, t().new_note, false).clicked() {
            actions.push(create(EntryKind::Note));
        }
        find = start_button(ui, Icon::Search, t().find, false).clicked();
        ui.add_space(12.0);
        ui.label(RichText::new(t().empty_hint).size(13.0).color(theme::MUTED));
    });
    find
}

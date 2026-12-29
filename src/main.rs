#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dungeon::ui::app::DungeonApp;
use dungeon::ui::icons;
use dungeon::ui::settings::{NAME, SETTINGS_ID, Settings};
use dungeon::ui::theme;
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(NAME)
            .with_app_id(SETTINGS_ID)
            .with_icon(icons::app_icon(64))
            .with_inner_size([1200.0, 800.0])
            // Below this the header has no room for its buttons.
            .with_min_inner_size([720.0, 480.0]),
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        NAME,
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            let settings = cc
                .storage
                .and_then(|s| eframe::get_value::<Settings>(s, "settings"))
                .unwrap_or_default();
            Ok(Box::new(DungeonApp::new(settings)))
        }),
    )
}

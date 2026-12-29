use crate::common::launch;
use dungeon::ui::settings::{NAME, SETTINGS_ID, Settings};
use egui_kittest::kittest::Queryable as _;

#[test]
fn start_page_says_the_name() {
    let h = launch(Settings::default());
    h.get_by_label("Mind Dungeon");
    assert_eq!(NAME, "Mind Dungeon");
}

/// Windows keeps the settings under this name: another one would lose everybody's folder.
#[test]
fn settings_stay_where_they_were() {
    let dir = eframe::storage_dir(SETTINGS_ID).unwrap();
    assert!(dir.ends_with("Dungeon/data"), "{dir:?}");
    let main = include_str!("../../src/main.rs");
    assert!(main.contains(".with_app_id(SETTINGS_ID)") && main.contains("NAME,"));
}

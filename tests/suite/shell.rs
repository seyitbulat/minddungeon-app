use crate::common::{TestApp, launch};
use dungeon::ui::settings::Settings;
use egui_kittest::kittest::Queryable as _;

#[test]
fn asks_for_folder_when_none_chosen() {
    let h = launch(Settings::default());
    h.get_by_label("Choose folder");
}

#[test]
fn missing_saved_folder_does_not_crash() {
    let vault = Some("C:/missing/dungeon/folder".into());
    let h = launch(Settings { vault, ..Default::default() });
    h.get_by_label("Choose folder");
    assert!(h.state().status.is_some());
}

#[test]
fn files_show_in_sidebar() {
    let mut d = TestApp::with_files(&[
        ("Main.md", ""),
        ("Game/Café.md", ""),
        ("Game/Map.board", ""),
        ("x.png", ""),
    ]);
    d.h.state_mut().settings.folders_open = true;
    d.h.state_mut().side.loose_open = false;
    d.h.run_steps(2);
    for name in ["Main", "Game", "Café"] {
        d.h.get_by_label(name);
    }
    // Once among the maps, once in its folder.
    assert_eq!(d.h.query_all_by_label("Map").count(), 2);
    assert!(d.h.query_by_label("x").is_none());
}

#[test]
fn settings_load_from_older_file() {
    // Adding a field must not break an older settings file.
    let s: Settings = serde_json::from_str(r#"{"last_open":"a.md"}"#).unwrap();
    assert_eq!(s.last_open.as_deref(), Some("a.md"));
}

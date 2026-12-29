use crate::common::{CTRL, CTRL_SHIFT, TestApp, launch};
use dungeon::core::index::Index;
use dungeon::core::lang::{LANGUAGE_LABEL, Lang, set_lang, t};
use dungeon::core::vault::{EntryKind, Vault};
use dungeon::ui::app::{Action, DungeonApp};
use dungeon::ui::settings::Settings;
use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::path::Path;

const NONE: Modifiers = Modifiers::NONE;

/// All texts of a language, taken from the table itself so that no new one is forgotten.
fn texts(lang: Lang) -> Vec<String> {
    let all = format!("{:?}", lang.texts()).replace("\\\"", "'");
    all.split('"').skip(1).step_by(2).map(str::to_owned).collect()
}

fn only_turkish() -> Vec<String> {
    let english = texts(Lang::English);
    texts(Lang::Turkish).into_iter().filter(|s| !english.contains(s)).collect()
}

fn shown(h: &Harness<DungeonApp>) -> Vec<String> {
    let mut out = Vec::new();
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        out.extend([node.label(), node.value(), node.placeholder().map(Into::into)]);
    }
    out.into_iter().flatten().collect()
}

/// Fails if anything on the screen is one of the Turkish texts or contains a long one.
fn no_turkish(h: &Harness<DungeonApp>, screen: &str) {
    let turkish = only_turkish();
    let status = h.state().status.clone();
    for text in shown(h).into_iter().chain(status) {
        let text = text.replace('"', "'");
        let bad = turkish.iter().find(|s| **s == text || (s.len() > 9 && text.contains(*s)));
        assert!(bad.is_none(), "{screen}: {text:?} is Turkish");
    }
}

/// Was Turkish a moment ago, so a text that was kept instead of read again is found.
fn english(files: &[(&str, &str)]) -> TestApp {
    let mut d = TestApp::with_files(files);
    d.h.state_mut().settings.lang = Lang::Turkish;
    d.h.run_steps(3);
    d.h.state_mut().settings.lang = Lang::English;
    d.h.run_steps(3);
    d
}

fn click(d: &mut TestApp, label: &str) {
    d.h.get_by_label(label).click();
    d.h.run_steps(3);
}

#[test]
fn language_changes_at_once_and_is_kept() {
    let mut d = TestApp::with_files(&[("a.md", "")]);
    click(&mut d, "Settings");
    assert!(d.app().settings_open);
    d.h.get_by_label("Notes folder");
    d.h.get_by_label(&d.dir.path().display().to_string());
    click(&mut d, "Türkçe");
    for label in ["Ayarlar", "Not klasörü", "Yazı boyutu", "Haritalar", "Klasörler", "Notlar"] {
        assert!(d.h.query_all_by_label(label).count() > 0, "{label}");
    }
    assert_eq!(d.app().settings.lang, Lang::Turkish);
    // Another notes folder starts with fresh settings, but the user is the same.
    let other = tempfile::tempdir().unwrap();
    d.h.state_mut().apply(Action::OpenVault(other.path().to_owned()));
    d.h.run_steps(2);
    assert_eq!(d.app().settings.lang, Lang::Turkish);
    click(&mut d, "English");
    assert_eq!(d.app().settings.lang, Lang::English);
    assert!(d.h.query_all_by_label("Maps").count() > 0);
}

#[test]
fn settings_from_before_this_version_still_load() {
    let old = r#"{"vault":"C:/x","last_open":"a.md","cameras":{},"sidebar":"Tags"}"#;
    let settings: Settings = serde_json::from_str(old).unwrap();
    // The tabs of the old sidebar are gone, and what they remembered is ignored.
    assert_eq!((settings.lang, settings.last_open.as_deref()), (Lang::English, Some("a.md")));
    let turkish = Settings { lang: Lang::Turkish, ..settings };
    let json = serde_json::to_string(&turkish).unwrap();
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), turkish);
}

#[test]
fn language_can_be_changed_before_a_folder_is_chosen() {
    let mut h = launch(Settings { lang: Lang::Turkish, ..Default::default() });
    h.get_by_label("Klasör seç");
    h.get_by_label(LANGUAGE_LABEL).click();
    h.run_steps(3);
    h.get_by_label("English").click();
    h.run_steps(3);
    no_turkish(&h, "settings without a folder");
    h.key_press(Key::Escape);
    h.run_steps(3);
    h.get_by_label("Choose folder");
    no_turkish(&h, "first screen");
}

#[test]
fn opens_with_the_shortcut_and_keeps_others_away() {
    let mut d = TestApp::with_files(&[("a.md", "")]);
    d.h.state_mut().apply(Action::Open("a.md".into()));
    d.h.run_steps(3);
    d.type_text("one ");
    d.press(CTRL, Key::Comma);
    assert!(d.app().settings_open);
    for (m, k) in [(CTRL, Key::N), (CTRL, Key::P), (NONE, Key::F2), (NONE, Key::F1)] {
        d.press(m, k);
    }
    let app = d.app();
    assert!(app.settings_open && !app.help && app.palette.is_none() && app.dialog.is_none());
    assert_eq!(std::fs::read_dir(d.dir.path()).unwrap().count(), 1);
    d.press(CTRL, Key::Comma);
    assert!(!d.app().settings_open);
    d.press(CTRL, Key::Comma);
    d.press(NONE, Key::Escape);
    assert!(!d.app().settings_open);
    d.h.run_steps(2);
    d.type_text("two");
    d.wait_autosave();
    assert_eq!(d.read_file("a.md"), "one two");
    // Not over another dialog either.
    d.press(NONE, Key::F1);
    d.press(CTRL, Key::Comma);
    assert!(d.app().help && !d.app().settings_open);
    d.press(NONE, Key::Escape);
    d.press(CTRL, Key::P);
    d.press(CTRL, Key::Comma);
    assert!(d.app().palette.is_some() && !d.app().settings_open);
}

#[test]
fn map_is_safe_behind_the_settings() {
    let mut d = TestApp::with_files(&[]);
    d.press(CTRL_SHIFT, Key::N);
    d.pen(&[(600.0, 300.0, 0.5), (600.0, 500.0, 0.5)]);
    d.press(NONE, Key::V);
    d.click_at((600.0, 400.0));
    assert_eq!(d.canvas_view().selection.len(), 1);
    d.press(CTRL, Key::Comma);
    d.press(NONE, Key::Delete);
    d.press(NONE, Key::Escape);
    assert_eq!(d.canvas_view().selection.len(), 1);
    // An eraser held down must not go on behind the window.
    d.press(NONE, Key::E);
    let at = |x: f32| Pos2::new(x, 400.0);
    d.h.event(Event::PointerMoved(at(500.0)));
    d.pointer_button(at(500.0), true);
    d.h.event(Event::PointerMoved(at(520.0)));
    d.h.run_steps(1);
    d.press(CTRL, Key::Comma);
    d.h.event(Event::PointerMoved(at(700.0)));
    d.pointer_button(at(700.0), false);
    d.h.run_steps(2);
    assert_eq!(d.canvas_view().canvas.strokes.len(), 1);
}

/// The harness reports places as if the text size were 100 %.
fn click_scaled(d: &mut TestApp, label: &str) {
    let at = d.h.get_by_label(label).rect().center() / d.h.ctx.zoom_factor();
    d.click_at((at.x, at.y));
    d.h.run_steps(3);
}

#[test]
fn text_size_has_buttons_with_limits() {
    let mut d = TestApp::with_files(&[]);
    click(&mut d, "Settings");
    d.h.get_by_label("100%");
    click_scaled(&mut d, "Larger");
    assert_eq!(d.h.ctx.zoom_factor(), 1.1);
    click_scaled(&mut d, "Smaller");
    click_scaled(&mut d, "Smaller");
    d.h.get_by_label("90%");
    for _ in 0..5 {
        click_scaled(&mut d, "Smaller");
    }
    d.h.get_by_label("80%");
    for _ in 0..15 {
        click_scaled(&mut d, "Larger");
    }
    d.h.get_by_label("200%");
    assert!(d.app().settings_open);
}

#[test]
fn all_shortcuts_can_be_reached_in_a_low_window() {
    let mut d = TestApp::with_files(&[]);
    d.h.set_size(vec2(600.0, 400.0));
    d.h.run_steps(2);
    d.press(NONE, Key::F1);
    let (first, last) = (d.h.get_by_label("Shortcuts").rect(), "Move around the map");
    assert!(first.top() >= 0.0, "{first:?}");
    d.h.event(Event::PointerMoved(Pos2::new(300.0, 200.0)));
    for _ in 0..20 {
        let (unit, delta) = (MouseWheelUnit::Point, vec2(0.0, -100.0));
        d.h.event(Event::MouseWheel { unit, delta, modifiers: NONE });
        d.h.run_steps(3);
    }
    d.h.run_steps(30);
    let last = d.h.get_by_label(last).rect();
    assert!(last.bottom() <= 400.0, "{last:?}");
}

#[test]
fn settings_button_stays_in_sight_below_a_long_list() {
    let names: Vec<String> = (0..80).map(|i| format!("Note {i}.md")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "")).collect();
    let mut d = TestApp::with_files(&files);
    for folders in [false, true] {
        d.h.state_mut().settings.folders_open = folders;
        d.h.run_steps(3);
        let rect = d.h.get_by_label("Settings").rect();
        assert!(rect.bottom() <= 800.0, "{rect:?}");
    }
}

#[test]
fn no_screen_has_turkish_left_in_english() {
    let d = english(&[]);
    no_turkish(&d.h, "empty folder");
    let broken =
        [("a.md", "x"), ("k/b.md", "#t"), ("bad.board", "{"), ("new.board", r#"{"version":9}"#)];
    let mut d = english(&broken);
    let app = d.h.state_mut();
    app.settings.folders_open = true;
    app.side.loose_open = false;
    d.h.run_steps(3);
    no_turkish(&d.h, "full folder");
    d.h.get_by_label("#t").click();
    d.h.run_steps(3);
    d.h.get_by_label("Notes with #t");
    no_turkish(&d.h, "notes of a tag");
    d.h.get_by_label("#t").click();
    d.h.run_steps(3);
    for label in ["a", "k"] {
        d.h.get_by_label(label).click_secondary();
        d.h.run_steps(3);
        no_turkish(&d.h, &format!("menu of {label}"));
        d.press(NONE, Key::Escape);
    }
    for (m, k) in [(NONE, Key::F1), (CTRL, Key::Comma), (CTRL, Key::P), (CTRL_SHIFT, Key::F)] {
        d.press(m, k);
        no_turkish(&d.h, &format!("window of {k:?}"));
        if k == Key::F {
            d.type_text("zzz");
            d.h.get_by_label("Nothing found");
        }
        d.press(NONE, Key::Escape);
    }
    for name in ["", ".x", "a?", "con", &"u".repeat(130), "b"] {
        let ask = if name == "b" {
            Action::AskRename("a.md".into())
        } else {
            Action::AskFolder("".into())
        };
        d.h.state_mut().apply(ask);
        d.h.run_steps(2);
        d.type_text(name);
        d.press(NONE, Key::Enter);
        no_turkish(&d.h, &format!("name {name:?}"));
        d.press(NONE, Key::Escape);
    }
    d.h.state_mut().remove = |_| Err("why".into());
    let wrong = [
        Action::Open("bad.board".into()),
        Action::Open("new.board".into()),
        Action::Open("gone.md".into()),
        Action::CreateNamed("nowhere/x".into()),
        Action::Delete("b.md".into()),
        Action::OpenVault("Z:/not/there".into()),
    ];
    for action in wrong {
        d.h.state_mut().status = None;
        d.h.state_mut().apply(action.clone());
        d.h.run_steps(2);
        assert!(d.app().status.is_some(), "{action:?} reported nothing");
        no_turkish(&d.h, &format!("{action:?}"));
    }
}

#[test]
fn map_and_new_files_are_english_in_english() {
    let mut d = english(&[("a.md", "one")]);
    d.press(CTRL_SHIFT, Key::N);
    assert_eq!(d.app().open_rel_name(), Some("Untitled map.board"));
    for label in ["Pen", "Eraser", "Select", "Arrow", "Thin", "Medium", "Thick"] {
        d.h.get_by_label(label);
    }
    no_turkish(&d.h, "map");
    d.press(CTRL, Key::N);
    assert_eq!(d.app().open_rel_name(), Some("Untitled.md"));
    // Changed here and outside: both texts stay, and the message is English too.
    d.h.state_mut().apply(Action::Open("a.md".into()));
    d.h.run_steps(3);
    d.type_text("mine ");
    std::fs::write(d.dir.path().join("a.md"), "outside").unwrap();
    d.wait_autosave();
    assert!(d.read_file("a (conflict).md").contains("mine"));
    assert!(d.app().status.as_ref().unwrap().contains("a (conflict).md"));
    no_turkish(&d.h, "conflict");
}

#[test]
fn files_without_a_name_show_their_first_line_in_every_language() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    let cases = [
        ("İsimsiz.md", "Idea"),
        ("İsimsiz 2.md", "Idea"),
        ("Untitled.md", "Idea"),
        ("Untitled 12.md", "Idea"),
        ("İsimsiz (çakışma).md", "İsimsiz (çakışma)"),
        ("Untitled (conflict).md", "Untitled (conflict)"),
        // Names the user has chosen.
        ("İsimsiz kahraman.md", "İsimsiz kahraman"),
        ("Untitled story.md", "Untitled story"),
        ("Untitled2.md", "Untitled2"),
    ];
    for (rel, _) in cases {
        vault.write(rel, "# Idea").unwrap();
    }
    let mut index = Index::default();
    index.refresh(&vault, &vault.scan().unwrap().entries);
    for lang in Lang::ALL {
        set_lang(lang);
        for (rel, title) in cases {
            assert_eq!(index.title(rel), title, "{rel} in {lang:?}");
        }
    }
    set_lang(Lang::English);
    assert_eq!(t().ok, "OK");
    assert_eq!(vault.create("", EntryKind::Canvas).unwrap(), "Untitled map.board");
    assert_eq!(vault.create("", EntryKind::Note).unwrap(), "Untitled 2.md");
}

/// A Turkish text outside the table would stay Turkish in English.
#[test]
fn texts_are_only_in_the_table() {
    let turkish = only_turkish();
    let mut found = Vec::new();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for folder in ["core", "ui"] {
        for file in std::fs::read_dir(src.join(folder)).unwrap() {
            let path = file.unwrap().path();
            if path.ends_with("lang.rs") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            let code = code.lines().filter(|l| !l.trim_start().starts_with("//"));
            for line in code {
                for text in line.split('"').skip(1).step_by(2) {
                    let letters = text.contains(|c| "çğıöşüÇĞİÖŞÜ".contains(c));
                    if letters || turkish.iter().any(|t| t == text) {
                        found.push(format!("{:?}: {text}", path.file_name().unwrap()));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn english_table_is_english_and_complete() {
    let (turkish, english) = (texts(Lang::Turkish), texts(Lang::English));
    assert_eq!(turkish.len(), english.len());
    for text in &english {
        assert!(!text.trim().is_empty());
        assert!(!text.contains(|c| "çğıöşüÇĞİÖŞÜ".contains(c)), "{text}");
    }
}

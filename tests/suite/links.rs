use dungeon::core::links::{parse_links, resolve, to_markdown};
use dungeon::core::rename::{RenameError, check_name};
use dungeon::core::vault::{Entry, EntryKind};

fn entries_of(rels: &[&str]) -> Vec<Entry> {
    rels.iter()
        .map(|r| {
            let is_note = r.ends_with(".md");
            Entry::new(*r, if is_note { EntryKind::Note } else { EntryKind::Canvas })
        })
        .collect()
}

#[test]
fn link_parts() {
    let t = "ğ [[Main]] and [[Game/Café|the café]] and [[Main#Part 1]]";
    let l = parse_links(t);
    assert_eq!(l.len(), 3);
    assert_eq!(&t[l[0].range.clone()], "[[Main]]");
    assert_eq!((l[0].target.as_str(), l[0].label.as_deref()), ("Main", None));
    assert_eq!((l[1].target.as_str(), l[1].label.as_deref()), ("Game/Café", Some("the café")));
    assert_eq!((l[2].target.as_str(), l[2].heading.as_str()), ("Main", "#Part 1"));
}

#[test]
fn links_inside_code_are_ignored() {
    assert!(parse_links("`[[Main]]`\n\n```\n[[Main]]\n```\n").is_empty());
    assert!(parse_links("[[half").is_empty());
}

#[test]
fn target_resolution_order() {
    let e = entries_of(&["Main.md", "Game/Main.md", "Game/Café.md", "Game/Map.board"]);
    let find = |t: &str, from: &str| resolve(t, from, &e).map(|e| e.rel.as_str());
    assert_eq!(find("Main", "Game/Café.md"), Some("Main.md"));
    assert_eq!(find("Café", "Main.md"), Some("Game/Café.md"));
    assert_eq!(find("CAFÉ", "Main.md"), Some("Game/Café.md"));
    assert_eq!(find("Game/Main", "Main.md"), Some("Game/Main.md"));
    assert_eq!(find("Map.board", "Main.md"), Some("Game/Map.board"));
    assert_eq!(find("Map", "Main.md"), None);
    assert_eq!(find("Gone", "Main.md"), None);
    assert_eq!(find("", "Main.md"), None);
}

#[test]
fn same_name_prefers_same_folder() {
    let e = entries_of(&["A/Note.md", "B/Note.md"]);
    assert_eq!(resolve("Note", "B/x.md", &e).unwrap().rel, "B/Note.md");
    assert_eq!(resolve("Note", "A/x.md", &e).unwrap().rel, "A/Note.md");
}

#[test]
fn exact_spelling_wins_over_turkish_folding() {
    // `fold_tr` makes these pairs equal.
    let e = entries_of(&["Sınır.md", "Sinir.md", "a/Kasim.md", "a/b/Kasım.md"]);
    let find = |t: &str| resolve(t, "a/x.md", &e).map(|e| e.rel.as_str());
    assert_eq!(find("Sinir"), Some("Sinir.md"));
    assert_eq!(find("Sınır"), Some("Sınır.md"));
    assert_eq!(find("Kasım"), Some("a/b/Kasım.md"));
    assert_eq!(find("Kasim"), Some("a/Kasim.md"));
    // Letter case is read in Turkish: the capital of ı is I, the capital of i is İ.
    assert_eq!((find("KASIM"), find("KASİM")), (Some("a/b/Kasım.md"), Some("a/Kasim.md")));
    assert_eq!((find("SINIR"), find("sinir")), (Some("Sınır.md"), Some("Sinir.md")));
}

#[test]
fn order_of_the_list_does_not_decide() {
    let rels = ["Sınır.md", "Sinir.md", "a/Note.md", "b/note.md", "a/IŞIK.md", "b/ışık.md"];
    let (forward, mut backward) = (entries_of(&rels), entries_of(&rels));
    backward.reverse();
    for target in ["Sınır", "sinir", "SİNIR", "sınir", "note", "NOTE", "ışik", "IŞIK", "b/NOTE"]
    {
        for from in ["x.md", "a/x.md", "c/x.md"] {
            let find = |e| resolve(target, from, e).map(|e: &Entry| e.rel.clone());
            assert_eq!(find(&forward), find(&backward), "{target} from {from}");
        }
    }
}

#[test]
fn many_links_in_a_large_folder_are_fast() {
    let rels: Vec<String> = (0..3000).map(|i| format!("Folder/Note {i}.md")).collect();
    let e = entries_of(&rels.iter().map(String::as_str).collect::<Vec<_>>());
    let text: String = (0..1000).map(|i| format!("[[Note {i}]] [[Gone {i}]]\n")).collect();
    let start = std::time::Instant::now();
    let (_, urls) = to_markdown(&text, "x.md", &e);
    assert_eq!((urls.len(), urls[0].as_str()), (2000, "dungeon:Folder/Note 0.md"));
    // Comparing every link with every file takes many seconds here.
    assert!(start.elapsed().as_millis() < 1000, "{:?}", start.elapsed());
}

#[test]
fn separator_inside_a_table() {
    let l = parse_links("| a |\n|---|\n| [[Main\\|the]] |\n");
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].target.as_str(), l[0].label.as_deref()), ("Main", Some("the")));
}

/// The text and the addresses a markdown viewer sees.
fn seen(md: &str) -> (String, Vec<String>) {
    use pulldown_cmark::{Event, Parser, Tag};
    let (mut text, mut urls) = (String::new(), vec![]);
    for event in Parser::new(md) {
        match event {
            Event::Text(t) => text.push_str(&t),
            Event::Start(Tag::Link { dest_url, .. }) => urls.push(dest_url.to_string()),
            _ => {}
        }
    }
    (text, urls)
}

#[test]
fn odd_names_survive_the_conversion() {
    for name in ["a_b_ c_d_", "R&amp;D", "*star*", "x ~~y~~", "one ` tick", "a <b> c"] {
        let (md, urls) = to_markdown(&format!("[[{name}]]"), "x.md", &[]);
        assert_eq!(urls, [format!("dungeon:?{name}")]);
        assert_eq!(seen(&md), (name.to_owned(), urls), "{md}");
    }
}

#[test]
fn conversion_for_reading_view() {
    let e = entries_of(&["Game/Main idea.md"]);
    let (md, urls) = to_markdown("See: [[Main idea]], [[Main idea|it]], [[Gone]].", "x.md", &e);
    assert_eq!(
        md,
        "See: [Main idea](<dungeon:Game/Main idea.md>), [it](<dungeon:Game/Main idea.md>), [Gone](<dungeon:?Gone>)."
    );
    assert_eq!(urls, ["dungeon:Game/Main idea.md", "dungeon:Game/Main idea.md", "dungeon:?Gone"]);
    // An empty label would be a link nobody can see.
    assert_eq!(to_markdown("[[Gone|]]", "x.md", &e).0, "[Gone](<dungeon:?Gone>)");
    // A link to a heading in the same note has no target to open.
    assert_eq!(to_markdown("See: [[#Part]].", "x.md", &e), ("See: #Part.".into(), vec![]));
}

#[test]
fn invalid_names() {
    for name in [
        "",
        "  ",
        "a/b",
        "a:b",
        "question?",
        "a#b",
        "[x]",
        ".hidden",
        "end.",
        "CON",
        "nul.txt",
        "Lpt1",
        "a\nb",
        "a`b",
    ] {
        assert!(matches!(check_name(name), Err(RenameError::BadName(_))), "{name:?} was accepted");
    }
    assert!(check_name(&"a".repeat(121)).is_err());
    assert_eq!(check_name("  Éclair and crème v1.2 ").unwrap(), "Éclair and crème v1.2");
}

mod ui {
    use crate::common::{CTRL, TestApp};
    use dungeon::ui::app::{Action, OpenDoc};
    use dungeon::ui::theme;
    use eframe::egui::accesskit::Role;
    use eframe::egui::{Color32, Event, Key, Modifiers, MouseWheelUnit, Shape, vec2};
    use egui_kittest::kittest::Queryable as _;

    fn open_reading(text: &str) -> TestApp {
        let mut d = TestApp::with_files(&[("Main.md", text), ("Game/Café.md", "old")]);
        open(&mut d, "Main.md");
        d.press(CTRL, Key::E);
        assert!(reading(&d));
        d
    }

    fn open(d: &mut TestApp, rel: &str) {
        d.h.state_mut().apply(Action::Open(rel.into()));
        d.h.run_steps(3);
    }

    fn reading(d: &TestApp) -> bool {
        match &d.app().open {
            OpenDoc::Note(n) => n.reading,
            _ => panic!("the open doc is not a note"),
        }
    }

    fn click(d: &mut TestApp, label: &str) {
        d.h.get_by_label(label).click();
        d.h.run_steps(3);
    }

    fn opened(d: &TestApp) -> Option<&str> {
        d.app().open_rel_name()
    }

    #[test]
    fn link_in_reading_view_opens_note_for_reading() {
        let mut d = open_reading("See: [[Café|the café]]");
        click(&mut d, "the café");
        assert_eq!(opened(&d), Some("Game/Café.md"));
        assert!(reading(&d));
        d.press(CTRL, Key::E);
        assert!(!reading(&d));
        // The cursor is back in the text.
        d.type_text("new ");
        d.wait_autosave();
        assert!(d.read_file("Game/Café.md").contains("new"));
    }

    #[test]
    fn clicking_missing_target_creates_note_for_writing() {
        let mut d = open_reading("[[New idea]]");
        click(&mut d, "New idea");
        assert_eq!(opened(&d), Some("New idea.md"));
        assert!(d.dir.path().join("New idea.md").exists());
        assert!(!reading(&d));
        // Back in the first note the link now has a target.
        open(&mut d, "Main.md");
        d.press(CTRL, Key::E);
        // The sidebar row now has the same name: the link is the label.
        d.h.get_by_role_and_label(Role::Label, "New idea").click();
        d.h.run_steps(3);
        assert_eq!(opened(&d), Some("New idea.md"));
        assert!(reading(&d));
    }

    #[test]
    fn target_that_appears_outside_is_opened_and_not_made_again() {
        let mut d = open_reading("[[New]]");
        std::fs::write(d.dir.path().join("Game/New.md"), "full").unwrap();
        // Coming back to the window scans the folder again.
        for focused in [false, true] {
            d.h.input_mut().focused = focused;
            d.h.run_steps(2);
        }
        d.h.get_by_role_and_label(Role::Label, "New").click();
        d.h.run_steps(3);
        assert_eq!(opened(&d), Some("Game/New.md"));
        assert!(!d.dir.path().join("New.md").exists());
    }

    #[test]
    fn missing_target_keeps_its_folder_and_kind() {
        for (link, rel) in [
            ("game/New", "Game/New.md"),
            ("New.md", "New.md"),
            ("Map.board", "Map.board"),
            ("v1.2 plan", "v1.2 plan.md"),
        ] {
            let mut d = open_reading(&format!("[[{link}]]"));
            click(&mut d, link);
            assert_eq!(opened(&d), Some(rel));
        }
    }

    #[test]
    fn bad_target_creates_nothing_and_says_why() {
        for link in ["Gone/New", "../outside", "a:b", "CON"] {
            let mut d = open_reading(&format!("[[{link}]]"));
            click(&mut d, link);
            assert_eq!(opened(&d), Some("Main.md"), "{link}");
            assert!(d.app().status.is_some(), "{link}");
            assert_eq!(std::fs::read_dir(d.dir.path()).unwrap().count(), 2, "{link}");
        }
        assert!(!std::env::temp_dir().join("outside.md").exists());
    }

    #[test]
    fn existing_file_is_never_emptied() {
        let mut d = open_reading("text");
        d.h.state_mut().apply(Action::CreateNamed("Game/Café".into()));
        d.h.run_steps(3);
        assert_eq!(opened(&d), Some("Game/Café.md"));
        assert_eq!(d.read_file("Game/Café.md"), "old");
    }

    #[test]
    fn ctrl_click_opens_a_link_while_writing() {
        for (modifiers, expected) in [(CTRL, "Game/Café.md"), (Modifiers::NONE, "Main.md")] {
            let mut d = TestApp::with_files(&[("Main.md", "ğş [[Café]]"), ("Game/Café.md", "")]);
            open(&mut d, "Main.md");
            let r = d.h.get_by_role(Role::MultilineTextInput).rect();
            d.h.input_mut().modifiers = modifiers;
            d.click_at((r.left() + 50.0, r.top() + 10.0));
            d.h.input_mut().modifiers = Modifiers::NONE;
            d.h.run_steps(3);
            assert_eq!(opened(&d), Some(expected));
        }
    }

    /// Colour and size of `text` as it was painted in the last frame.
    fn painted(d: &TestApp, text: &str) -> (Color32, f32) {
        let shapes = d.h.output().shapes.iter();
        let mut texts = shapes.filter_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == text => Some(t),
            _ => None,
        });
        let shape = texts.next_back().unwrap();
        let format = &shape.galley.job.sections[0].format;
        let own = Some(format.color).filter(|c| *c != Color32::PLACEHOLDER);
        let color = shape.override_text_color.or(own).unwrap_or(shape.fallback_color);
        (color, format.font_id.size)
    }

    #[test]
    fn links_and_headings_stand_out_while_reading() {
        let d = open_reading("# Title\n\nplain\n\n[[Café|gate]]\n\n[[Gone|lost]]");
        assert_eq!(painted(&d, "plain"), (theme::TEXT, theme::TEXT_SIZE));
        assert_eq!(painted(&d, "gate").0, theme::LINK);
        assert_eq!(painted(&d, "lost").0, theme::LINK);
        assert!(painted(&d, "Title").1 > 24.0);
    }

    #[test]
    fn front_matter_is_not_shown_while_reading() {
        let d = open_reading("---\ntags: [a]\n---\nDark forest");
        assert!(d.h.query_by_label("Dark forest").is_some());
        assert!(d.h.query_by_label_contains("tags").is_none());
    }

    #[test]
    fn next_note_starts_at_its_top() {
        let long = "line\n\n".repeat(200);
        let mut d =
            TestApp::with_files(&[("a.md", &long), ("b.md", &format!("First line\n\n{long}"))]);
        open(&mut d, "a.md");
        d.press(CTRL, Key::E);
        d.h.hover_at((700.0, 400.0).into());
        d.h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -2000.0),
            modifiers: Modifiers::NONE,
        });
        d.h.run_steps(30);
        open(&mut d, "b.md");
        let top = d.h.get_by_label("First line").rect().top();
        assert!((0.0..200.0).contains(&top), "{top}");
    }
}

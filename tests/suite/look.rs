use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::{Canvas, NodeContent};
use dungeon::ui::app::{Action, OpenDoc};
use dungeon::ui::palette::PaletteKind;
use dungeon::ui::theme;
use eframe::egui::epaint::TextShape;
use eframe::egui::{Color32, Key, Modifiers, Rect, Shape, pos2, vec2};
use egui_kittest::kittest::Queryable as _;

const NONE: Modifiers = Modifiers::NONE;

fn open(d: &mut TestApp, rel: &str) {
    d.h.state_mut().apply(Action::Open(rel.into()));
    d.h.run_steps(10);
}

fn click(d: &mut TestApp, label: &str) {
    let at = d.h.get_by_label(label).rect().center();
    d.click_at((at.x, at.y));
    d.h.run_steps(3);
}

/// Every painted text with the part of the screen it was allowed to use.
fn painted(d: &TestApp) -> Vec<(Rect, TextShape)> {
    fn add(shape: &Shape, clip: Rect, out: &mut Vec<(Rect, TextShape)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| add(s, clip, out)),
            Shape::Text(text) => out.push((clip, text.clone())),
            _ => {}
        }
    }
    let mut out = Vec::new();
    d.h.output().shapes.iter().for_each(|s| add(&s.shape, s.clip_rect, &mut out));
    out
}

fn fills(d: &TestApp) -> Vec<(Rect, Color32)> {
    let shapes = d.h.output().shapes.iter();
    let rects = shapes.filter_map(|s| match &s.shape {
        Shape::Rect(r) => Some((r.rect, r.fill)),
        _ => None,
    });
    rects.collect()
}

mod signs {
    use super::*;
    use dungeon::core::markdown::highlight;

    /// The text with every sign replaced by `·`.
    fn without_signs(text: &str) -> String {
        let show = |s: dungeon::core::markdown::Span| {
            let part = &text[s.range];
            if s.style.syntax { "·".repeat(part.len()) } else { part.to_owned() }
        };
        highlight(text).into_iter().map(show).collect()
    }

    #[test]
    fn are_told_apart_from_the_text() {
        let cases = [
            ("# Café", "· Café"),
            ("### Three ###", "··· Three ###"),
            ("**old** café", "··old·· café"),
            ("__old__ *a* _b_", "··old·· ·a· ·b·"),
            ("***both***", "···both···"),
            ("~~gone~~", "··gone··"),
            ("`code` ``a`b``", "·code· ··a`b··"),
            ("[[Smith]] and [[Café|o]]", "··Smith·· and ··Café|o··"),
            ("[name](x.y) end", "·name······ end"),
            ("- one\n* two\n12. three", "· one\n· two\n··· three"),
            ("> one\n> two", "··one\n··two"),
            // Nothing here is markdown, or not yet.
            ("**half", "**half"),
            ("2 * 3 * 4", "2 * 3 * 4"),
            ("#tag", "#tag"),
            ("a_b_c", "a_b_c"),
            ("ş", "ş"),
        ];
        for (text, want) in cases {
            assert_eq!(without_signs(text), want, "{text:?}");
        }
    }

    #[test]
    fn cover_any_text_without_gaps() {
        let parts = [
            "*", "**", "_", "~~", "`", "[[", "]]", "[", "](", ")", "!", "#", "> ", "- ", "1. ",
            "\n", "\n\n", " ", "ı", "ş🙂", "a", "\\", "```", "|", "---", "<b>",
        ];
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..6000 {
            let mut text = String::new();
            for _ in 0..14 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                text.push_str(parts[(seed % parts.len() as u64) as usize]);
            }
            let mut at = 0;
            for span in highlight(&text) {
                assert_eq!(span.range.start, at, "{text:?}");
                assert!(text.is_char_boundary(span.range.end), "{text:?}");
                at = span.range.end;
            }
            assert_eq!(at, text.len(), "{text:?}");
        }
    }

    #[test]
    fn are_faint_in_the_editor() {
        let job = theme::layout_job("**old** café", 500.0);
        let color = |part: &str| {
            let at = job.text.find(part).unwrap();
            job.sections.iter().find(|s| s.byte_range.contains(&at)).unwrap().format.color
        };
        assert_eq!((color("**"), color("old")), (theme::FAINT, theme::TEXT));
    }
}

mod cards {
    use super::*;

    const LONG: &str = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen \
        fifteen sixteen seventeen eighteen nineteen twenty and one more and then the #end";

    fn map(contents: &[(f32, f32, f32, NodeContent)]) -> String {
        let mut c = Canvas::default();
        for (x, y, height, content) in contents {
            c.add_node(pos2(*x, *y), vec2(240.0, *height), content.clone());
        }
        c.to_json()
    }

    fn note(rel: &str) -> NodeContent {
        NodeContent::File { file: rel.into() }
    }

    fn screen(d: &TestApp, card: usize) -> Rect {
        let v = d.canvas_view();
        let view = Rect::from_min_max(pos2(260.0, 56.0), pos2(1200.0, 800.0));
        v.camera.rect_to_screen(v.canvas.nodes[card].rect(), view)
    }

    #[test]
    fn lines_are_whole_at_every_height_and_zoom() {
        let heights = [40.0, 48.0, 60.0, 64.0, 84.0, 100.0, 120.0, 150.0];
        for height in heights {
            let json = map(&[(-120.0, -100.0, height, note("Café.md"))]);
            let mut d = TestApp::with_files(&[("Café.md", LONG), ("h.board", &json)]);
            open(&mut d, "h.board");
            for zoom in [0.3, 0.5, 0.8, 1.0, 1.3, 2.0, 3.0] {
                if let OpenDoc::Canvas(v) = &mut d.h.state_mut().open {
                    v.camera.zoom = zoom;
                }
                d.h.run_steps(2);
                let card = screen(&d, 0);
                let texts: Vec<_> = painted(&d)
                    .into_iter()
                    .filter(|(clip, t)| {
                        card.expand(1.0).contains_rect(*clip) && card.contains(t.pos)
                    })
                    .collect();
                assert!(!texts.is_empty(), "{height} {zoom}");
                for (_, text) in &texts {
                    let bottom = text.pos.y + text.galley.rect.bottom();
                    assert!(bottom <= card.bottom() + 0.5, "{height} {zoom}: {bottom} {card:?}");
                }
            }
        }
    }

    /// A file written by hand can hold any height.
    #[test]
    fn low_card_shows_its_name_first() {
        for height in [20.0, 30.0, 40.0] {
            let json = map(&[(-120.0, -100.0, height, note("Café.md"))]);
            let mut d = TestApp::with_files(&[("Café.md", LONG), ("h.board", &json)]);
            open(&mut d, "h.board");
            let card = screen(&d, 0);
            let on_card = |(clip, t): &(Rect, TextShape)| {
                card.expand(1.0).contains_rect(*clip) && t.pos.x > card.left()
            };
            let texts: Vec<String> = painted(&d)
                .into_iter()
                .filter(on_card)
                .map(|(_, t)| t.galley.job.text.clone())
                .collect();
            assert_eq!(texts, ["Café"], "{height}");
        }
    }

    #[test]
    fn body_ends_in_dots_and_shows_tags_in_color() {
        let json = map(&[
            (-300.0, -200.0, 100.0, note("Long.md")),
            (100.0, -200.0, 84.0, note("Smith.md")),
        ]);
        let mut d = TestApp::with_files(&[
            ("Long.md", LONG),
            ("Smith.md", "When did they leave the town? #hero"),
            ("h.board", &json),
        ]);
        open(&mut d, "h.board");
        let find = |d: &TestApp, text: &str| {
            let mut all = painted(d).into_iter().map(|(_, t)| t);
            all.find(|t| t.galley.job.text.contains(text) && t.pos.x > 260.0).unwrap()
        };
        assert!(find(&d, "one two three").galley.elided);
        let short = find(&d, "When did");
        assert!(!short.galley.elided);
        let colors: Vec<Color32> =
            short.galley.job.sections.iter().map(|s| s.format.color).collect();
        assert_eq!(colors, [theme::SOFT, theme::ACCENT]);
    }

    #[test]
    fn note_and_text_look_different() {
        let text = NodeContent::Text { text: "Café open?".into() };
        let json = map(&[(-300.0, -200.0, 100.0, note("Home.md")), (100.0, -200.0, 64.0, text)]);
        let mut d = TestApp::with_files(&[("Home.md", "home"), ("h.board", &json)]);
        open(&mut d, "h.board");
        let fill = |card: Rect| {
            let mut all = fills(&d).into_iter();
            all.rfind(|(r, c)| {
                r.center().distance(card.center()) < 1.0 && *c != Color32::TRANSPARENT
            })
        };
        assert_eq!(fill(screen(&d, 0)).unwrap().1, theme::CARD);
        assert_eq!(fill(screen(&d, 1)).unwrap().1, theme::ACCENT_BG);
    }

    #[test]
    fn title_is_not_repeated_and_long_ones_are_cut() {
        let name = "one very long name ".repeat(7);
        let rel = format!("{}.md", name.trim());
        let json = map(&[(-120.0, -100.0, 84.0, note(&rel))]);
        let mut d = TestApp::with_files(&[(&rel, "text"), ("h.board", &json)]);
        open(&mut d, "h.board");
        let card = screen(&d, 0);
        let title = painted(&d).into_iter().find(|(_, t)| card.contains(t.pos)).unwrap().1;
        assert!(title.galley.elided);
        assert!(title.pos.y + title.galley.rect.bottom() <= card.bottom());
    }
}

mod dialogs {
    use super::*;

    #[test]
    fn close_with_their_cross() {
        let mut d = TestApp::with_files(&[("a.md", "")]);
        open(&mut d, "a.md");
        d.press(NONE, Key::F1);
        click(&mut d, "Close");
        assert!(!d.app().help);
        d.press(CTRL, Key::Comma);
        click(&mut d, "Close");
        assert!(!d.app().settings_open);
        for button in ["Close", "Cancel"] {
            d.press(NONE, Key::F2);
            d.type_text("b");
            click(&mut d, button);
            assert!(d.app().dialog.is_none(), "{button}");
        }
        assert_eq!(d.read_file("a.md"), "");
        // The cursor is back in the note.
        d.type_text("x");
        d.wait_autosave();
        assert_eq!(d.read_file("a.md"), "x");
    }

    #[test]
    fn search_changes_between_names_and_texts() {
        let mut d = TestApp::with_files(&[("Café.md", "old"), ("Smith.md", "café")]);
        d.h.run_steps(10);
        d.press(CTRL, Key::P);
        d.type_text("caf");
        click(&mut d, "In texts");
        let kind = |d: &TestApp| {
            let palette = d.app().palette.as_ref().unwrap();
            (palette.kind, palette.query.clone())
        };
        assert_eq!(kind(&d), (PaletteKind::Text, "caf".into()));
        // The box still has the cursor.
        d.type_text("é");
        assert_eq!(kind(&d).1, "café");
        d.press(NONE, Key::Enter);
        assert_eq!(d.app().open_rel_name(), Some("Smith.md"));
        d.press(CTRL_SHIFT, Key::F);
        click(&mut d, "In names");
        d.type_text("café");
        d.press(NONE, Key::Enter);
        assert_eq!(d.app().open_rel_name(), Some("Café.md"));
    }

    #[test]
    fn fit_into_the_smallest_window() {
        let mut d = TestApp::with_files(&[("a.md", ""), ("b.md", "")]);
        d.h.set_size(vec2(720.0, 480.0));
        d.h.run_steps(2);
        // As large as the settings allow: half as much room.
        d.h.ctx.set_zoom_factor(2.0);
        open(&mut d, "a.md");
        let room = Rect::from_min_size(pos2(0.0, 0.0), vec2(720.0, 480.0));
        d.press(NONE, Key::F1);
        d.h.run_steps(5);
        for label in ["Ctrl+Shift+N", "Switch between reading and writing", "The + next to Folders"]
        {
            let r = d.h.get_by_label(label).rect();
            assert!(r.left() >= 0.0 && r.right() <= 720.0, "{label} {r:?}");
        }
        d.press(NONE, Key::Escape);
        for (m, k) in [(NONE, Key::F1), (CTRL, Key::Comma), (NONE, Key::F2)] {
            d.press(m, k);
            d.h.run_steps(5);
            let cross = d.h.get_by_label("Close").rect();
            assert!(room.contains_rect(cross), "{k:?} {cross:?}");
            d.press(NONE, Key::Escape);
        }
        d.press(CTRL, Key::P);
        d.h.run_steps(5);
        let kinds = d.h.get_by_label("In texts").rect();
        assert!(room.contains_rect(kinds), "{kinds:?}");
    }

    #[test]
    fn shortcuts_use_the_height_there_is() {
        let mut d = TestApp::with_files(&[]);
        d.press(NONE, Key::F1);
        d.h.run_steps(5);
        for label in ["Shortcuts", "Switch between reading and writing", "Move around the map"] {
            let r = d.h.get_by_label(label).rect();
            assert!(r.top() >= 0.0 && r.bottom() <= 800.0, "{label} {r:?}");
        }
    }

    #[test]
    fn message_can_be_closed_and_leaves_no_gap() {
        let mut d = TestApp::with_files(&[]);
        d.h.state_mut().status = Some("one long message ".repeat(30));
        d.h.run_steps(3);
        let close = d.h.get_by_label("Close").rect();
        assert!(close.bottom() <= 800.0 && close.right() <= 1200.0, "{close:?}");
        // Not more than the text needs.
        let settings = d.h.get_by_label("Settings").rect();
        assert!(settings.top() > 600.0, "{settings:?}");
        click(&mut d, "Close");
        assert_eq!(d.app().status, None);
        assert!(d.h.get_by_label("Settings").rect().bottom() > 780.0);
    }
}

mod icon {
    use super::*;
    use dungeon::core::picture::decode;
    use dungeon::ui::icons::app_icon;

    #[test]
    fn program_has_its_own() {
        let icon = app_icon(64);
        assert_eq!((icon.width, icon.height, icon.rgba.len()), (64, 64, 64 * 64 * 4));
        let at = |x: usize, y: usize| {
            let i = (y * 64 + x) * 4;
            [icon.rgba[i], icon.rgba[i + 1], icon.rgba[i + 2], icon.rgba[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(32, 1)[3], 255);
        let [r, g, b, _] = theme::ACCENT.to_array();
        let lit = icon.rgba.chunks(4).filter(|c| c[..3] == [r, g, b]).count();
        // Lines, not a filled square.
        assert!((200..1600).contains(&lit), "{lit}");
    }

    /// If this fails, the drawing has changed: `cargo run --example make_icon`.
    #[test]
    fn exe_has_the_same_one() {
        let ico = include_bytes!("../../assets/icon.ico");
        let number = |at: usize| u32::from_le_bytes([0, 1, 2, 3].map(|k| ico[at + k])) as usize;
        let sizes: Vec<usize> = (0..usize::from(ico[4]))
            .map(|i| {
                let entry = 6 + i * 16;
                let (length, start) = (number(entry + 8), number(entry + 12));
                let picture = decode(&ico[start..start + length], 2048).unwrap();
                assert_eq!(picture.rgba, app_icon(picture.width).rgba);
                // A byte cannot hold 256, which is written as 0.
                assert_eq!(usize::from(ico[entry]), picture.width % 256);
                picture.width
            })
            .collect();
        assert_eq!(sizes, [16, 20, 24, 32, 40, 48, 64, 256]);
    }
}

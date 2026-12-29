use dungeon::core::markdown::{Style, body_start, highlight, is_tag_name};
use dungeon::ui::theme;

fn style_of(text: &str, part: &str) -> Style {
    let at = text.find(part).unwrap();
    highlight(text).into_iter().find(|s| s.range.contains(&at)).unwrap().style
}

fn assert_covers(text: &str) {
    let mut pos = 0;
    for s in highlight(text) {
        assert_eq!(s.range.start, pos);
        assert!(s.range.end > pos);
        assert!(text.is_char_boundary(s.range.end));
        pos = s.range.end;
    }
    assert_eq!(pos, text.len());
}

#[test]
fn styles_are_found() {
    let t = "# Title\n\nplain **bold** *italic* ~~struck~~ `code` [[Main]] ***both***\n\n> quote\n\n### Three\n";
    assert_eq!(style_of(t, "Title").heading, 1);
    assert_eq!(style_of(t, "Three").heading, 3);
    assert_eq!(style_of(t, "plain"), Style::default());
    assert!(style_of(t, "bold").strong);
    assert!(style_of(t, "italic").emphasis);
    assert!(style_of(t, "struck").strike);
    assert!(style_of(t, "code").code);
    assert!(style_of(t, "Main").link);
    assert!(style_of(t, "both").strong && style_of(t, "both").emphasis);
    assert!(style_of(t, "quote").quote);
    assert_covers(t);
}

#[test]
fn unfinished_markup_is_covered() {
    for t in [
        "",
        "a",
        "**half",
        "```\nunclosed code",
        "[[",
        "[[ığüş",
        "| a | b |\n|--",
        "\n\n\n",
        "- [ ] task\n- [x] ş",
        "İ*ı*🙂",
        "#",
        "##",
        "#ş",
        "#a/",
        "#ı#i #🙂",
        "---",
        "---\n---",
        "---\ntags: [ş]\n---\n#ğ",
        "---\r\na: b\r\n---\r\n**ü**",
    ] {
        assert_covers(t);
    }
}

#[test]
fn layout_keeps_every_byte() {
    for t in ["", "# Top\n\n#tag **bold**\n", "---\ntags: a\n---\nİ `ı` 🙂"] {
        assert_eq!(theme::layout_job(t, 300.0).text, t);
    }
}

#[test]
fn tags_are_found() {
    let t = "#first plain #game/side-role, (end) `#code` [[Main #3a]] #1984 color#fff #Éclair's\n\n## Top #inner\n";
    for tag in ["#first", "#game/side-role", "#Éclair", "#inner"] {
        assert!(style_of(t, tag).tag, "{tag}");
    }
    for other in ["plain", ", (end)", "#code", "#3a", "#1984", "#fff", "'s", "Top"] {
        assert!(!style_of(t, other).tag, "{other}");
    }
    assert_eq!(style_of(t, "#inner").heading, 2);
    // Without the space it is a tag, with it a heading.
    assert!(style_of("#Title", "#").tag);
    assert_eq!(style_of("# Title", "Title"), Style { heading: 1, ..Default::default() });
}

#[test]
fn tag_names() {
    for good in ["a", "side-role", "game/hero", "y1984", "2026-summer", "ığüş_1", "🙂"] {
        assert!(is_tag_name(good), "{good}");
    }
    for bad in ["", "1984", "12/34", "a b", "a//b", "/a", "a/", "a.b", "a’s"] {
        assert!(!is_tag_name(bad), "{bad}");
    }
}

#[test]
fn front_matter_is_not_a_heading() {
    let t = "---\ntags: [a]\nauthor: me\n---\n# Top\n";
    assert_eq!(style_of(t, "author"), Style { meta: true, ..Default::default() });
    assert_eq!(style_of(t, "Top"), Style { heading: 1, ..Default::default() });
    assert_eq!(&t[body_start(t)..], "# Top\n");
    let crlf = "---\r\na: b\r\n---\r\ntext";
    assert_eq!(&crlf[body_start(crlf)..], "text");
    for none in ["", "text", "---\nunclosed", "\n---\na\n---\n", "text\n---\na\n---\n"] {
        assert_eq!(body_start(none), 0, "{none:?}");
    }
}

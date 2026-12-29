mod core {
    use dungeon::core::canvas::{Canvas, NodeContent};
    use dungeon::core::index::Index;
    use dungeon::core::markdown::plain_preview;
    use dungeon::core::tags::{TagGroup, tag_groups, tags};
    use dungeon::core::vault::Vault;
    use emath::{pos2, vec2};

    fn indexed(files: &[(&str, &str)]) -> (tempfile::TempDir, Vault, Index) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for (rel, text) in files {
            vault.write(rel, text).unwrap();
        }
        let mut index = Index::default();
        index.refresh(&vault, &vault.scan().unwrap().entries);
        (dir, vault, index)
    }

    fn groups(files: &[(&str, &str)]) -> Vec<TagGroup> {
        let (_dir, vault, index) = indexed(files);
        tag_groups(&vault.scan().unwrap().entries, &index)
    }

    fn names(groups: &[TagGroup]) -> Vec<&str> {
        groups.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn tags_of_a_note() {
        assert_eq!(tags("#one two #crème\n#One #CRÈME"), ["one", "crème"]);
        assert_eq!(tags("#ışık #IŞIK #Işık"), ["ışık"]);
        assert!(tags("plain text, #1 and `#code`").is_empty());
    }

    #[test]
    fn emphasis_that_ends_inside_a_tag_does_not_cut_it() {
        // Reading half a tag from the wrong byte used to crash, and again at every start.
        for (text, tag) in [
            ("_x #a_»", "a_»"),
            ("_x #a_🙂", "a_🙂"),
            ("__x #a__»", "a__»"),
            ("_x #a_/b", "a_/b"),
            ("#_a_", "_a_"),
            ("_x #ş_", "ş_"),
        ] {
            assert_eq!(tags(text), [tag], "{text}");
        }
    }

    #[test]
    fn every_obsidian_form_of_front_matter() {
        for head in [
            "tags: [one, \"two\"]",
            "tags: one, two",
            "tags: one two",
            "tags: ['#one', two]",
            "tags:\n  - one\n  - \"two\"",
            "tags:\n- one\n- two\naliases:\n- other",
            "tag: one\ntags:\n- two",
        ] {
            assert_eq!(
                tags(&format!("---\n{head}\n---\ntext #three")),
                ["one", "two", "three"],
                "{head}"
            );
            let crlf = format!("---\n{head}\n---\ntext #three").replace('\n', "\r\n");
            assert_eq!(tags(&crlf), ["one", "two", "three"], "{head} with CRLF");
        }
        // Outside the front matter it is only text.
        assert!(tags("tags: [one]").is_empty());
    }

    #[test]
    fn nested_tags_form_a_tree() {
        let g = groups(&[
            ("Main.md", "#game/hero"),
            ("Café.md", "#game"),
            ("Zero.md", "#Game/Hero #town"),
            ("Empty.md", ""),
        ]);
        assert_eq!(names(&g), ["game", "town"]);
        assert_eq!(g[0].items, ["Café.md"]);
        assert_eq!(names(&g[0].children), ["hero"]);
        assert_eq!(g[0].children[0].items, ["Main.md", "Zero.md"]);
        assert_eq!(g[0].children[0].path, "game/hero");
        assert_eq!(g[1].items, ["Zero.md"]);
    }

    #[test]
    fn groups_follow_the_turkish_alphabet() {
        let g = groups(&[("a.md", "#zar #şal #sis #çam #cam #ızgara #iz")]);
        assert_eq!(names(&g), ["cam", "çam", "ızgara", "iz", "sis", "şal", "zar"]);
    }

    #[test]
    fn text_cards_give_their_tags_to_the_board() {
        let mut c = Canvas::default();
        // The open code fence of the first card must not hide the tag of the second.
        for text in ["```\nunclosed", "#idea could grow", "#Idea"] {
            let content = NodeContent::Text { text: text.into() };
            c.add_node(pos2(0.0, 0.0), vec2(240.0, 48.0), content);
        }
        let (_dir, _vault, index) = indexed(&[("Game.board", &c.to_json())]);
        assert_eq!(index.tags("Game.board"), ["idea"]);
        assert!(index.tags("gone.md").is_empty());
    }

    #[test]
    fn tags_follow_the_file() {
        let (_dir, vault, mut index) = indexed(&[("a.md", "#old")]);
        vault.write("a.md", "#new text").unwrap();
        index.refresh(&vault, &vault.scan().unwrap().entries);
        assert_eq!(index.tags("a.md"), ["new"]);
    }

    #[test]
    fn front_matter_is_not_shown_as_text() {
        let note = "---\r\ntags: [a]\r\n---\r\nDark forest\r\n";
        assert_eq!(plain_preview(note, 200), "Dark forest");
        let (_dir, _vault, index) = indexed(&[("Untitled.md", note)]);
        assert_eq!(index.title("Untitled.md"), "Dark forest");
    }
}

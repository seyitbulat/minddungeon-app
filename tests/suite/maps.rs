use dungeon::core::canvas::{Canvas, NodeContent};
use emath::{pos2, vec2};

/// A board with one card for each file.
fn board(files: &[&str]) -> String {
    let mut c = Canvas::default();
    for (i, file) in files.iter().enumerate() {
        let content = NodeContent::File { file: (*file).into() };
        c.add_node(pos2(i as f32 * 300.0 - 400.0, -300.0), vec2(240.0, 120.0), content);
    }
    c.to_json()
}

mod core {
    use super::board;
    use dungeon::core::index::Index;
    use dungeon::core::maps::MapTree;
    use dungeon::core::search::sort_key;
    use dungeon::core::vault::{Vault, is_board};

    fn tree(files: &[(&str, &str)]) -> MapTree {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for (rel, text) in files {
            vault.write(rel, text).unwrap();
        }
        let entries = vault.scan().unwrap().entries;
        let mut index = Index::default();
        index.refresh(&vault, &entries);
        MapTree::build(&entries, &index)
    }

    fn items(t: &MapTree, board: &str) -> Vec<String> {
        t.maps.iter().find(|m| m.board == board).unwrap().items.clone()
    }

    #[test]
    fn note_on_two_maps_is_under_both() {
        let t = tree(&[
            ("Main.md", ""),
            ("Café.md", ""),
            ("Idea.md", ""),
            ("Game.board", &board(&["Café.md", "Main.md"])),
            ("Show.board", &board(&["Café.md"])),
        ]);
        assert_eq!(items(&t, "Game.board"), ["Café.md", "Main.md"]);
        assert_eq!(items(&t, "Show.board"), ["Café.md"]);
        assert_eq!(t.loose, ["Idea.md"]);
    }

    #[test]
    fn missing_repeated_and_own_cards_are_left_out() {
        let t = tree(&[
            ("Main.md", ""),
            ("a.board", &board(&["Main.md", "Deleted.md", "Main.md", "a.board"])),
        ]);
        assert_eq!(items(&t, "a.board"), ["Main.md"]);
    }

    #[test]
    fn maps_that_show_each_other_are_plain_rows() {
        let t = tree(&[("a.board", &board(&["b.board"])), ("b.board", &board(&["a.board"]))]);
        assert_eq!(t.maps.len(), 2);
        assert_eq!(items(&t, "a.board"), ["b.board"]);
        assert_eq!(items(&t, "b.board"), ["a.board"]);
        assert!(t.loose.is_empty());
    }

    #[test]
    fn rows_are_sorted_by_title_not_by_folder() {
        let t = tree(&[
            ("z/Pear.md", ""),
            ("a/violin.md", ""),
            ("a/Yoga.md", ""),
            ("Untitled.md", "Plum"),
            ("z/Atlas.board", ""),
            ("a/Zoo.board", ""),
        ]);
        assert_eq!(t.loose, ["z/Pear.md", "Untitled.md", "a/violin.md", "a/Yoga.md"]);
        let maps: Vec<&str> = t.maps.iter().map(|m| m.board.as_str()).collect();
        assert_eq!(maps, ["z/Atlas.board", "a/Zoo.board"]);
    }

    #[test]
    fn names_follow_the_turkish_alphabet() {
        let sorted = [
            "Cam", "Çam", "Dağ", "Gül", "ğ", "Irmak", "ısı", "İnci", "iz", "Oda", "Öz", "Sis",
            "Şal", "Uç", "Üç", "Zar",
        ];
        let mut names = sorted;
        names.reverse();
        names.sort_by_key(|n| sort_key(n));
        assert_eq!(names, sorted);
        // The folder view uses the same order.
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for name in ["Zar.md", "Şal.md", "Çam.md"] {
            vault.write(name, "").unwrap();
        }
        let rels: Vec<String> = vault.scan().unwrap().entries.into_iter().map(|e| e.rel).collect();
        assert_eq!(rels, ["Çam.md", "Şal.md", "Zar.md"]);
    }

    #[test]
    fn boards_are_read_before_notes() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        vault.write("a.md", "").unwrap();
        vault.write("z.board", &board(&["a.md"])).unwrap();
        let mut index = Index::default();
        index.sync(&vault.scan().unwrap().entries);
        index.work(&vault, 1);
        assert_eq!(index.files("z.board"), ["a.md"]);
        assert!(index.files("a.md").is_empty() && index.files("gone.board").is_empty());
    }

    #[test]
    fn board_extension_ignores_case() {
        assert!(is_board("Game/a.board") && is_board("a.BOARD"));
        assert!(!is_board("a.md") && !is_board("board"));
    }
}

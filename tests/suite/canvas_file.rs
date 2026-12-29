use dungeon::core::canvas::{Canvas, CanvasError, Ink, NodeContent};
use dungeon::core::history::{HISTORY_LIMIT, History};
use emath::{pos2, vec2};
use std::collections::HashSet;

fn text(s: &str) -> NodeContent {
    NodeContent::Text { text: s.into() }
}

fn sample() -> Canvas {
    let mut c = Canvas::default();
    let a = c.add_node(pos2(0.0, 0.0), vec2(100.0, 50.0), text("one"));
    let b = c.add_node(
        pos2(300.0, 0.0),
        vec2(100.0, 50.0),
        NodeContent::File { file: "Game/Main.md".into() },
    );
    c.connect(a, b).unwrap();
    c.add_stroke(Ink::Red, 3.0, vec![[0.0, 100.0, 0.5], [50.0, 120.5, 0.75]]);
    c
}

#[test]
fn save_and_load() {
    let c = sample();
    assert_eq!(Canvas::parse(&c.to_json()).unwrap(), c);
}

#[test]
fn file_format_is_stable() {
    let json = r#"{"version":1,
        "nodes":[{"id":1,"x":0.0,"y":0.0,"width":100.0,"height":50.0,"type":"text","text":"one"},
                 {"id":2,"x":300.0,"y":0.0,"width":100.0,"height":50.0,"type":"file","file":"Game/Main.md"}],
        "edges":[{"id":3,"from":1,"to":2}],
        "strokes":[{"id":4,"ink":"red","width":3.0,"points":[[0.0,100.0,0.5],[50.0,120.5,0.75]]}]}"#;
    assert_eq!(Canvas::parse(json).unwrap(), sample());
}

#[test]
fn empty_file_is_empty_canvas() {
    assert_eq!(Canvas::parse("").unwrap(), Canvas::default());
    assert_eq!(Canvas::parse("  \n").unwrap(), Canvas::default());
}

#[test]
fn broken_and_newer_files_are_rejected() {
    assert!(matches!(Canvas::parse("{\"version\":1,\"nodes\":["), Err(CanvasError::Broken(_))));
    assert_eq!(Canvas::parse(r#"{"version":2,"new":true}"#), Err(CanvasError::NewerVersion(2)));
}

#[test]
fn ids_are_unique() {
    let c = sample();
    let mut ids: Vec<u64> = c.nodes.iter().map(|n| n.id).collect();
    ids.extend(c.edges.iter().map(|e| e.id));
    ids.extend(c.strokes.iter().map(|s| s.id));
    let unique: HashSet<u64> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
    assert_eq!(c.next_id(), 5);
}

#[test]
fn invalid_arrow_is_not_added() {
    let mut c = sample();
    assert_eq!(c.connect(1, 1), None);
    assert_eq!(c.connect(1, 2), None);
    assert_eq!(c.connect(1, 99), None);
    assert!(c.connect(2, 1).is_some());
}

#[test]
fn removing_card_removes_its_arrows() {
    let mut c = sample();
    c.remove(&HashSet::from([1]));
    assert_eq!(c.nodes.len(), 1);
    assert!(c.edges.is_empty());
    assert_eq!(c.strokes.len(), 1);
}

#[test]
fn translate_moves_only_given_items() {
    let mut c = sample();
    c.translate(&HashSet::from([1, 4]), vec2(10.0, -5.0));
    assert_eq!((c.nodes[0].x, c.nodes[0].y), (10.0, -5.0));
    assert_eq!((c.nodes[1].x, c.nodes[1].y), (300.0, 0.0));
    assert_eq!(c.strokes[0].points[0], [10.0, 95.0, 0.5]);
}

#[test]
fn file_name_is_updated_on_card() {
    let mut c = sample();
    assert!(!c.rename_file("Game/Gone.md", "x.md"));
    assert!(c.rename_file("Game/Main.md", "Game/New.md"));
    assert_eq!(c.nodes[1].content, NodeContent::File { file: "Game/New.md".into() });
    assert_eq!(c.text_content(), "one\n");
}

#[test]
fn undo_and_redo() {
    let mut h = History::default();
    let mut c = Canvas::default();
    assert!(!h.undo(&mut c));
    h.record(c.clone());
    c.add_stroke(Ink::White, 3.0, vec![[0.0, 0.0, 0.5]]);
    let full = c.clone();
    assert!(h.undo(&mut c));
    assert!(c.strokes.is_empty());
    assert!(h.redo(&mut c));
    assert_eq!(c, full);
    // A new edit after undo clears the redo history.
    h.undo(&mut c);
    h.record(c.clone());
    c.add_stroke(Ink::Blue, 3.0, vec![[1.0, 1.0, 0.5]]);
    assert!(!h.redo(&mut c));
}

#[test]
fn history_is_limited() {
    let mut h = History::default();
    let mut c = Canvas::default();
    for _ in 0..HISTORY_LIMIT + 20 {
        h.record(c.clone());
        c.add_stroke(Ink::White, 1.0, vec![[0.0, 0.0, 0.5]]);
    }
    let mut n = 0;
    while h.undo(&mut c) {
        n += 1;
    }
    assert_eq!(n, HISTORY_LIMIT);
}

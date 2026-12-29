use crate::core::index::Index;
use crate::core::search::sort_key;
use crate::core::vault::{Entry, EntryKind};
use std::collections::HashSet;

/// A board and the files that have a card on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapGroup {
    pub board: String,
    pub items: Vec<String>,
}

/// Every board with its files, and the notes that are on no board.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapTree {
    pub maps: Vec<MapGroup>,
    pub loose: Vec<String>,
}

impl MapTree {
    /// Groups the files by the boards that hold a card for them.
    pub fn build(entries: &[Entry], index: &Index) -> Self {
        let key = |rel: &String| (sort_key(&index.title(rel)), rel.clone());
        let known: HashSet<&str> = entries.iter().map(|e| e.rel.as_str()).collect();
        let mut placed: HashSet<&str> = HashSet::new();
        let mut maps = Vec::new();
        for board in entries.iter().filter(|e| e.kind == EntryKind::Canvas) {
            // A card can outlive its file, repeat, or show its own board.
            let mut seen = HashSet::from([board.rel.as_str()]);
            let mut items: Vec<String> = Vec::new();
            for file in index.files(&board.rel) {
                if known.contains(file.as_str()) && seen.insert(file.as_str()) {
                    items.push(file.clone());
                }
            }
            items.sort_by_cached_key(key);
            placed.extend(seen);
            maps.push(MapGroup { board: board.rel.clone(), items });
        }
        maps.sort_by_cached_key(|m| key(&m.board));
        let notes = entries.iter().filter(|e| e.kind == EntryKind::Note);
        let mut loose: Vec<String> =
            notes.filter(|e| !placed.contains(e.rel.as_str())).map(|e| e.rel.clone()).collect();
        loose.sort_by_cached_key(key);
        Self { maps, loose }
    }

    /// The map whose notes are listed while `open` is shown. `current`, the one listed so far,
    /// stays unless another one fits the document better.
    pub fn map_for<'a>(&'a self, open: &str, current: Option<&str>) -> Option<&'a str> {
        let current = self.maps.iter().find(|m| Some(m.board.as_str()) == current);
        let holds = |m: &&MapGroup| m.items.iter().any(|i| i == open);
        self.maps
            .iter()
            .find(|m| m.board == open)
            .or_else(|| current.filter(holds))
            .or_else(|| self.maps.iter().find(holds))
            .or(current)
            .map(|m| m.board.as_str())
    }
}

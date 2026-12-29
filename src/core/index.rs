use crate::core::canvas::{Canvas, NodeContent};
use crate::core::lang::Lang;
use crate::core::markdown::body_start;
use crate::core::search::fold_tr;
use crate::core::tags::tags;
use crate::core::vault::{Entry, EntryKind, Stamp, Vault, stem_of};
use std::collections::{HashMap, HashSet};

struct Item {
    stamp: Stamp,
    text: String,
    /// Kept because search runs in every frame and folding thousands of notes there stutters.
    folded: String,
    files: Vec<String>,
    tags: Vec<String>,
}

/// In-memory text cache of vault entries, populated incrementally to keep UI frames fast.
#[derive(Default)]
pub struct Index {
    items: HashMap<String, Item>,
    queue: Vec<Entry>,
}

impl Index {
    /// Reconciles the index against `entries` without reading files; queues new or changed entries.
    pub fn sync(&mut self, entries: &[Entry]) {
        let present: HashSet<&str> = entries.iter().map(|e| e.rel.as_str()).collect();
        self.items.retain(|rel, _| present.contains(rel.as_str()));
        self.queue.clear();

        for entry in entries {
            let needs_read = match self.items.get(&entry.rel) {
                Some(item) => item.stamp != entry.stamp,
                None => true,
            };
            if needs_read {
                self.queue.push(entry.clone());
            }
        }
        // Boards first, so the map view does not wait for thousands of notes.
        self.queue.sort_by_key(|e| e.kind != EntryKind::Canvas);
        // Reverse so `pop()` processes entries in that order.
        self.queue.reverse();
    }

    /// Reads at most `max` queued files from disk and returns how many were processed.
    pub fn work(&mut self, vault: &Vault, max: usize) -> usize {
        let mut processed = 0;
        while processed < max {
            let Some(entry) = self.queue.pop() else {
                break;
            };
            let (mut text, mut files) = (String::new(), Vec::new());
            let mut found = Vec::new();
            if let Ok(raw) = vault.read(&entry.rel) {
                match entry.kind {
                    EntryKind::Note => {
                        found = tags(&raw);
                        text = raw;
                    }
                    EntryKind::Canvas => {
                        if let Ok(canvas) = Canvas::parse(&raw) {
                            text = canvas.text_content();
                            // Card by card: unclosed code in one must not hide another's tags.
                            let mut seen = HashSet::new();
                            found = canvas
                                .nodes
                                .iter()
                                .filter_map(|n| match &n.content {
                                    NodeContent::Text { text } => Some(tags(text)),
                                    NodeContent::File { .. } => None,
                                })
                                .flatten()
                                .filter(|t| seen.insert(fold_tr(t)))
                                .collect();
                            files = canvas
                                .nodes
                                .into_iter()
                                .filter_map(|n| match n.content {
                                    NodeContent::File { file } => Some(file),
                                    _ => None,
                                })
                                .collect();
                        }
                    }
                }
            }
            let folded = fold_tr(&text);
            let item = Item { stamp: entry.stamp, text, folded, files, tags: found };
            self.items.insert(entry.rel, item);
            processed += 1;
        }
        processed
    }

    /// Returns whether queued entries are still waiting to be read.
    pub fn is_pending(&self) -> bool {
        !self.queue.is_empty()
    }

    /// Syncs with `entries` and immediately reads all queued files.
    pub fn refresh(&mut self, vault: &Vault, entries: &[Entry]) -> usize {
        self.sync(entries);
        let total = self.queue.len();
        self.work(vault, total)
    }

    /// Returns the cached text for `rel`, or `""` if not indexed yet.
    pub fn text(&self, rel: &str) -> &str {
        self.items.get(rel).map_or("", |item| item.text.as_str())
    }

    /// Returns `fold_tr` of `text`.
    pub fn folded(&self, rel: &str) -> &str {
        self.items.get(rel).map_or("", |item| item.folded.as_str())
    }

    /// Returns the files with a card on the board `rel`, in card order; empty for notes.
    pub fn files(&self, rel: &str) -> &[String] {
        self.items.get(rel).map_or(&[], |item| item.files.as_slice())
    }

    /// Returns the tags of `rel` without `#`; empty if not indexed yet.
    pub fn tags(&self, rel: &str) -> &[String] {
        self.items.get(rel).map_or(&[], |item| item.tags.as_slice())
    }

    /// Returns the display title for `rel`, using the first non-empty line for files the program named.
    pub fn title(&self, rel: &str) -> String {
        let stem = stem_of(rel);
        // A conflict copy shares its first line with the original; only the name tells them apart.
        if !is_unnamed(stem) {
            return stem.to_owned();
        }
        let text = self.text(rel);
        for line in text[body_start(text)..].lines() {
            let clean = line
                .trim_start_matches(|c: char| {
                    matches!(c, '#' | '-' | '*' | '>') || c.is_whitespace()
                })
                .trim_end();
            if !clean.is_empty() {
                return clean.chars().take(60).collect();
            }
        }
        stem.to_owned()
    }
}

/// Whether the program gave this name, in any of its languages: `Untitled`, `İsimsiz 2`.
fn is_unnamed(stem: &str) -> bool {
    let names = Lang::ALL.map(|l| [l.texts().unnamed_note, l.texts().unnamed_map]);
    names.as_flattened().iter().any(|name| {
        stem.strip_prefix(name).is_some_and(|rest| {
            let number = rest.strip_prefix(' ').unwrap_or("x");
            rest.is_empty() || (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        })
    })
}

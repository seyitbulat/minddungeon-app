use crate::core::index::Index;
use crate::core::vault::Entry;

/// Folds Turkish `I`, `İ`, `ı`, `i` to `'i'` and lowercases all other characters.
pub fn fold_tr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'I' | 'İ' | 'ı' | 'i' => out.push('i'),
            _ => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

/// Lowercases by Turkish rules: `I` is `ı` and `İ` is `i`.
pub fn lower_tr(c: char) -> char {
    match c {
        'I' => 'ı',
        'İ' => 'i',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Sort key in the order of the Turkish alphabet: ç after c, ğ after g, ı before i, ş after s.
pub fn sort_key(s: &str) -> Vec<(char, u8)> {
    let place = |c: char| match c {
        'ç' => ('c', 1),
        'ğ' => ('g', 1),
        'ı' => ('i', 0),
        'i' => ('i', 1),
        'ö' => ('o', 1),
        'ş' => ('s', 1),
        'ü' => ('u', 1),
        _ => (c, 0),
    };
    s.chars().map(|c| place(lower_tr(c))).collect()
}

/// Indices into `entries` of the matches, best first. An empty query matches everything.
pub fn quick_open(query: &str, entries: &[Entry], index: &Index) -> Vec<usize> {
    let literal: String = query.trim().chars().map(lower_tr).collect();
    let q = fold_tr(query.trim());
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let shown = index.title(&entry.rel);
        let (title, path) = (fold_tr(&shown), fold_tr(&entry.rel));
        if !words.iter().all(|w| title.contains(w) || path.contains(w)) {
            continue;
        }
        let rank = if title == q {
            0
        } else if title.starts_with(&q) {
            1
        } else if title.contains(&q) {
            2
        } else {
            3
        };
        // ı and i match each other, but the note that is spelt as typed comes first.
        let respelt = !shown.chars().map(lower_tr).collect::<String>().contains(&literal);
        hits.push((rank, respelt, title.chars().count(), i));
    }
    if !words.is_empty() {
        hits.sort_unstable();
    }
    hits.into_iter().map(|(.., i)| i).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub rel: String,
    /// From 1.
    pub line: usize,
    pub snippet: String,
}

/// One long note must not push all the others out of the list.
const PER_FILE: usize = 5;

/// Lines that hold every word of the query, in any order.
pub fn search_text(query: &str, entries: &[Entry], index: &Index, limit: usize) -> Vec<Hit> {
    let q = fold_tr(query);
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits = Vec::new();
    if words.is_empty() {
        return hits;
    }
    for entry in entries {
        let folded = index.folded(&entry.rel);
        // Most files end here, without a look at their lines.
        if !words.iter().all(|w| folded.contains(w)) {
            continue;
        }
        let lines = index.text(&entry.rel).lines().zip(folded.lines()).enumerate();
        let found = lines.filter(|(_, (_, f))| words.iter().all(|w| f.contains(w)));
        for (i, (line, f)) in found.take(PER_FILE) {
            if hits.len() == limit {
                return hits;
            }
            let snippet = snippet(line, f, &words);
            hits.push(Hit { rel: entry.rel.clone(), line: i + 1, snippet });
        }
    }
    hits
}

/// At most 120 characters, of which a row shows about 70. A paragraph is one long line: when the
/// first found word comes late in it, the part around the word is shown and not the beginning.
fn snippet(line: &str, folded: &str, words: &[&str]) -> String {
    let first = words.iter().filter_map(|w| folded.find(w)).min().unwrap_or(0);
    let at = folded[..first].chars().count();
    if at < 40 {
        return line.trim().chars().take(120).collect();
    }
    let around: String = line.chars().skip(at - 25).take(119).collect();
    format!("…{}", around.trim_end())
}

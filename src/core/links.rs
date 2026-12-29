use crate::core::markdown::options;
use crate::core::search::{fold_tr, lower_tr};
use crate::core::vault::{Entry, EntryKind, folder_of};
use pulldown_cmark::{Event, LinkType, Parser, Tag};
use std::collections::HashMap;
use std::ops::Range;

/// Scheme of the addresses the reading view hands back to the app.
pub const SCHEME: &str = "dungeon:";

/// A `[[target#heading|label]]` in the source; `range` is in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WikiLink {
    pub range: Range<usize>,
    pub target: String,
    /// "#Heading" or "".
    pub heading: String,
    pub label: Option<String>,
}

/// `[[...]]` inside code blocks and inline code is not a link.
pub fn parse_links(text: &str) -> Vec<WikiLink> {
    wiki_links(text, false)
}

/// `embeds`: `![[...]]` too. A rename must not break an embedded file.
fn wiki_links(text: &str, embeds: bool) -> Vec<WikiLink> {
    let mut out = Vec::new();
    for (event, range) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Link { link_type: LinkType::WikiLink { .. }, .. }) => {}
            Event::Start(Tag::Image { link_type: LinkType::WikiLink { .. }, .. }) if embeds => {}
            _ => continue,
        }
        let source = &text[range.clone()];
        let source = source.strip_prefix('!').unwrap_or(source);
        let Some(inner) = source.strip_prefix("[[").and_then(|s| s.strip_suffix("]]")) else {
            continue;
        };
        let (path, label) = match inner.split_once('|') {
            // Inside a table the separator is written `\|`.
            Some((p, l)) => (p.trim_end_matches('\\'), Some(l.trim().to_owned())),
            None => (inner, None),
        };
        let (target, heading) = match path.find('#') {
            Some(i) => (&path[..i], &path[i..]),
            None => (path, ""),
        };
        out.push(WikiLink {
            range,
            target: target.trim().to_owned(),
            heading: heading.trim().to_owned(),
            label,
        });
    }
    out
}

/// The files by name. Built once for many links: comparing each link with every file takes most of
/// a second in a large folder.
pub struct Names<'a> {
    full: HashMap<String, Vec<&'a Entry>>,
    file: HashMap<String, Vec<&'a Entry>>,
}

impl<'a> Names<'a> {
    pub fn new(entries: &'a [Entry]) -> Self {
        let mut names = Self { full: HashMap::new(), file: HashMap::new() };
        for entry in entries {
            for name in spellings(entry) {
                let file = name.rsplit('/').next().unwrap_or(name);
                names.full.entry(fold_tr(name)).or_default().push(entry);
                names.file.entry(fold_tr(file)).or_default().push(entry);
            }
        }
        names
    }

    /// Finds the entry a link points to. A full path wins, then the exact spelling, the same
    /// folder and the shortest path.
    pub fn resolve(&self, target: &str, from_rel: &str) -> Option<&'a Entry> {
        let want = fold_tr(target);
        // `fold_tr` makes ı and i equal, but `Sınır` and `Sinir` are two notes. Letter case alone
        // does not matter: `SINIR` means the first and `sinir` the second.
        let lower = |s: &str| s.chars().map(lower_tr).collect::<String>();
        let misspelt = |e: &Entry| {
            let same = |a: &str, b: &str| a.ends_with(b);
            let exact = spellings(e).any(|n| same(n, target));
            (!exact, !spellings(e).any(|n| same(&lower(n), &lower(target))))
        };
        // Every tie ends with the path. The order of the list must not decide, or a link could
        // move to another file when the list is sorted again.
        if let Some(full) = self.full.get(&want) {
            return full.iter().copied().min_by_key(|e| (misspelt(e), e.rel.clone()));
        }
        if target.contains('/') {
            return None;
        }
        let here = folder_of(from_rel);
        let near = |e: &&Entry| {
            (misspelt(e), folder_of(&e.rel) != here, e.rel.chars().count(), e.rel.clone())
        };
        self.file.get(&want)?.iter().copied().min_by_key(near)
    }
}

/// How a link may write this file. Notes may omit the extension; canvas links must include it.
fn spellings(entry: &Entry) -> impl Iterator<Item = &str> {
    let note = entry.kind == EntryKind::Note;
    let bare = entry.rel.rsplit_once('.').filter(|_| note).map(|(stem, _)| stem);
    [Some(entry.rel.as_str()), bare].into_iter().flatten()
}

/// `Names::resolve` for a single link.
pub fn resolve<'a>(target: &str, from_rel: &str, entries: &'a [Entry]) -> Option<&'a Entry> {
    Names::new(entries).resolve(target, from_rel)
}

/// Keeps every link on its file across a rename.
pub struct Retarget<'a> {
    before: Names<'a>,
    after: Names<'a>,
    old_rel: &'a str,
    new_rel: &'a str,
}

impl<'a> Retarget<'a> {
    /// `before` and `after`: all files before and after the rename.
    pub fn new(
        before: &'a [Entry],
        after: &'a [Entry],
        old_rel: &'a str,
        new_rel: &'a str,
    ) -> Self {
        Self { before: Names::new(before), after: Names::new(after), old_rel, new_rel }
    }

    /// The new text of the note that was called `from_rel`, or `None` if nothing has to change.
    /// Only link targets are replaced: labels, headings, spaces and table bars stay as written.
    pub fn apply(&self, text: &str, from_rel: &str) -> Option<String> {
        if !text.contains("[[") {
            return None;
        }
        let mut out = String::with_capacity(text.len());
        let mut pos = 0;
        for link in wiki_links(text, true) {
            let Some(file) = self.before.resolve(&link.target, from_rel) else { continue };
            let renamed = file.rel == self.old_rel;
            let goal = if renamed { self.new_rel } else { file.rel.as_str() };
            // `from_rel` is only used for its folder, and a rename keeps the folder.
            let finds = |target: &str| {
                self.after.resolve(target, from_rel).is_some_and(|found| found.rel == goal)
            };
            // A link to another file changes only when the new name would catch it.
            if !renamed && finds(&link.target) {
                continue;
            }
            let written = fold_tr(&link.target).ends_with(".md");
            let full = goal.strip_suffix(".md").filter(|_| !written).unwrap_or(goal);
            let short = full.rsplit('/').next().unwrap_or(full);
            let target = if !link.target.contains('/') && finds(short) { short } else { full };
            let inside = text[link.range.clone()].find("[[").map_or(0, |i| i + 2);
            let from = link.range.start + inside;
            let Some(at) = text[from..link.range.end].find(&link.target) else { continue };
            out.push_str(&text[pos..from + at]);
            out.push_str(target);
            pos = from + at + link.target.len();
        }
        (pos > 0).then(|| out + &text[pos..])
    }
}

/// Rewrites wiki links as links the viewer knows. Returns the addresses in order of appearance.
pub fn to_markdown(text: &str, from_rel: &str, entries: &[Entry]) -> (String, Vec<String>) {
    let (mut out, mut urls, mut pos) = (String::with_capacity(text.len()), Vec::new(), 0);
    let names = Names::new(entries);
    for link in parse_links(text) {
        out.push_str(&text[pos..link.range.start]);
        pos = link.range.end;
        let label = link.label.filter(|l| !l.is_empty());
        let shown = label.unwrap_or_else(|| format!("{}{}", link.target, link.heading));
        if link.target.is_empty() {
            out.push_str(&escape(&shown));
            continue;
        }
        let url = match names.resolve(&link.target, from_rel) {
            Some(e) => format!("{SCHEME}{}", e.rel),
            None => format!("{SCHEME}?{}", link.target),
        };
        out.push_str(&format!("[{}](<{}>)", escape(&shown), escape(&url)));
        urls.push(url);
    }
    out.push_str(&text[pos..]);
    (out, urls)
}

/// A file name such as `a_b_ [1]` must be shown as it is and must not end the link.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~' | '|') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

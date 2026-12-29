use crate::core::index::Index;
use crate::core::markdown::{body_start, is_tag_name, tag_ranges};
use crate::core::search::{fold_tr, sort_key};
use crate::core::vault::Entry;
use std::collections::{BTreeMap, HashSet};

/// One level of a tag, with the files that carry exactly this tag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagGroup {
    /// This level only.
    pub name: String,
    /// Folded, for the widget id.
    pub path: String,
    /// Relative paths of the files.
    pub items: Vec<String>,
    pub children: Vec<TagGroup>,
}

/// Every tag of a note: from the front matter, then from the text.
pub fn tags(text: &str) -> Vec<String> {
    let mut found = front_matter_tags(&text[..body_start(text)]);
    found.extend(tag_ranges(text).into_iter().map(|r| text[r.start + 1..r.end].to_owned()));
    let mut seen = HashSet::new();
    found.retain(|t| seen.insert(fold_tr(t)));
    found
}

/// The forms Obsidian writes: `tags: [a, b]`, `tags: a, b` and one `- a` per line.
fn front_matter_tags(head: &str) -> Vec<String> {
    let mut raw: Vec<&str> = Vec::new();
    let mut in_list = false;
    for line in head.lines() {
        if let Some(rest) = line.strip_prefix("tags:").or_else(|| line.strip_prefix("tag:")) {
            let rest = rest.trim().trim_start_matches('[').trim_end_matches(']');
            raw.extend(rest.split([',', ' ']));
            in_list = rest.is_empty();
        } else if let Some(item) = line.trim_start().strip_prefix("- ").filter(|_| in_list) {
            raw.push(item);
        } else {
            in_list = false;
        }
    }
    let clean = |t: &str| t.trim().trim_matches(['"', '\'']).trim_start_matches('#').to_owned();
    raw.into_iter().map(clean).filter(|t| is_tag_name(t)).collect()
}

#[derive(Default)]
struct Level {
    name: String,
    items: Vec<String>,
    children: BTreeMap<String, Level>,
}

impl Level {
    fn into_groups(self, path: &str, index: &Index) -> Vec<TagGroup> {
        let mut groups: Vec<TagGroup> = Vec::new();
        for (key, mut level) in self.children {
            let path = if path.is_empty() { key } else { format!("{path}/{key}") };
            let mut items = std::mem::take(&mut level.items);
            items.sort_by_cached_key(|rel| (sort_key(&index.title(rel)), rel.clone()));
            let name = std::mem::take(&mut level.name);
            let children = level.into_groups(&path, index);
            groups.push(TagGroup { name, path, items, children });
        }
        groups.sort_by_cached_key(|g| sort_key(&g.name));
        groups
    }
}

/// Files by tag. `#a/b` lies under `b` inside `a`, and is not repeated under `a`.
pub fn tag_groups(entries: &[Entry], index: &Index) -> Vec<TagGroup> {
    let mut root = Level::default();
    for entry in entries {
        for tag in index.tags(&entry.rel) {
            let mut level = &mut root;
            for part in tag.split('/') {
                level = level.children.entry(fold_tr(part)).or_default();
                if level.name.is_empty() {
                    level.name = part.to_owned();
                }
            }
            level.items.push(entry.rel.clone());
        }
    }
    root.into_groups("", index)
}

/// One tag of the flat list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tag {
    /// The whole tag as written, such as `Game/Hero`.
    pub name: String,
    /// The same, folded as in the tree.
    pub path: String,
    /// Files that carry this tag or one below it.
    pub items: Vec<String>,
}

/// Every tag of the tree in one list, each one followed by those below it.
pub fn flat_tags(groups: &[TagGroup]) -> Vec<Tag> {
    let mut list = Vec::new();
    flatten(groups, "", &mut list);
    list
}

fn flatten(groups: &[TagGroup], parent: &str, list: &mut Vec<Tag>) {
    for group in groups {
        let name = format!("{parent}{}", group.name);
        let at = list.len();
        list.push(Tag { name: name.clone(), path: group.path.clone(), items: Vec::new() });
        flatten(&group.children, &format!("{name}/"), list);
        let mut seen = HashSet::new();
        let below = list[at + 1..].iter().flat_map(|t| &t.items);
        let items = group.items.iter().chain(below).filter(|i| seen.insert(i.as_str()));
        let items = items.cloned().collect();
        list[at].items = items;
    }
}

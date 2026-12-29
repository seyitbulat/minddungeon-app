use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// How a stretch of markdown source looks in the editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    /// 0 outside a heading, otherwise 1..=6.
    pub heading: u8,
    pub strong: bool,
    pub emphasis: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    pub quote: bool,
    pub tag: bool,
    /// Front matter.
    pub meta: bool,
    /// The signs themselves, such as `**`, `#` and `[[`.
    pub syntax: bool,
}

/// A stretch of the source, in bytes, with one style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub style: Style,
}

/// Returns the markdown parser options enabled across the app.
pub fn options() -> Options {
    Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_WIKILINKS
}

/// Strips markdown syntax into a plain-text preview bounded to `max_chars`.
pub fn plain_preview(text: &str, max_chars: usize) -> String {
    // Properties are not what the note says.
    let text = &text[body_start(text)..];
    // Every visible note card asks in every frame, so a huge note must not be parsed whole.
    let end = text.char_indices().nth(max_chars.saturating_mul(20));
    let text = end.map_or(text, |(i, _)| &text[..i]);
    let mut out = String::new();
    for event in Parser::new_ext(text, options()) {
        match event {
            Event::Text(s) | Event::Code(s) => out.push_str(&s),
            Event::SoftBreak | Event::HardBreak => {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock,
            ) => {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    out.trim().chars().take(max_chars).collect()
}

/// Where the text after the front matter begins. Obsidian keeps a note's properties there, between
/// two `---` lines at the very top.
pub fn body_start(text: &str) -> usize {
    let mut end = 0;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        let fence = line.trim_end() == "---";
        if i == 0 && !fence {
            return 0;
        }
        end += line.len();
        if i > 0 && fence {
            return end;
        }
    }
    0
}

/// Obsidian's rule: no spaces or punctuation except `_`, `-` and `/`.
fn is_tag_char(c: char) -> bool {
    let punctuation = c.is_ascii_punctuation() && !matches!(c, '_' | '-' | '/');
    let general = matches!(c, '\u{2000}'..='\u{206F}' | '\u{2E00}'..='\u{2E7F}');
    !(punctuation || general || c.is_whitespace() || c.is_control())
}

/// `#1984` is a number, not a tag.
pub fn is_tag_name(name: &str) -> bool {
    name.chars().all(is_tag_char)
        && name.split('/').all(|part| !part.is_empty())
        && name.chars().any(|c| !c.is_numeric() && c != '/')
}

/// Ranges of `#tags`, the `#` included. In `skip` (code and links) `#` means something else.
fn inline_tags(text: &str, from: usize, skip: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    for (i, _) in text[from..].match_indices('#') {
        let at = from + i;
        let rest = &text[at + 1..];
        let len = rest.find(|c| !is_tag_char(c)).unwrap_or(rest.len());
        let name = rest[..len].trim_end_matches('/');
        let fresh = text[from..at].chars().next_back().is_none_or(char::is_whitespace);
        if fresh && is_tag_name(name) && !skip.iter().any(|r| r.contains(&at)) {
            out.push(at..at + 1 + name.len());
        }
    }
    out
}

// Kinds of marks. 1..=6 are the heading levels.
const SYNTAX: u8 = 18;
const KINDS: usize = SYNTAX as usize + 1;

/// How many of the bytes from the start of `bytes` are `sign`.
fn run(bytes: &[u8], sign: u8) -> usize {
    bytes.iter().take_while(|b| **b == sign).count()
}

/// The signs at both ends of a pair such as `**bold**`. The parser closes some elements itself,
/// so only what is really written counts.
fn pair(
    bytes: &[u8],
    range: &Range<usize>,
    signs: &[u8],
    most: usize,
) -> Option<[Range<usize>; 2]> {
    let part = &bytes[range.clone()];
    let sign = *part.first().filter(|b| signs.contains(b))?;
    let len = run(part, sign).min(most);
    let closed = part.len() >= 2 * len && part[part.len() - len..].iter().all(|b| *b == sign);
    closed.then_some([range.start..range.start + len, range.end - len..range.end])
}

/// The `#`s of a heading. A heading underlined with `===` may begin with a `#` that is a word.
fn heading_sign(bytes: &[u8], range: &Range<usize>, level: usize) -> Option<Range<usize>> {
    let part = &bytes[range.clone()];
    let start = part.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
    let len = run(&part[start..], b'#');
    let alone = part.get(start + len).is_none_or(u8::is_ascii_whitespace);
    let at = range.start + start;
    (len == level && alone).then(|| at..at + len)
}

/// The `-`, `*`, `+` or `12.` in front of a list item.
fn item_sign(bytes: &[u8], range: &Range<usize>) -> Option<Range<usize>> {
    let part = &bytes[range.clone()];
    let start = part.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
    let digits = part[start..].iter().take_while(|b| b.is_ascii_digit()).count();
    let last = *part.get(start + digits)?;
    let fits = if digits == 0 { b"-*+".contains(&last) } else { b".)".contains(&last) };
    let at = range.start + start;
    fits.then(|| at..at + digits + 1)
}

/// The `>` in front of every line of a quote that lies `depth` quotes deep.
fn quote_signs(
    bytes: &[u8],
    range: &Range<usize>,
    depth: usize,
    out: &mut Vec<(Range<usize>, u8)>,
) {
    let blank = |at: usize| {
        at + bytes[at..range.end].iter().take_while(|b| matches!(b, b' ' | b'\t')).count()
    };
    let mut line = range.start;
    let mut first = true;
    while line < range.end {
        let next = bytes[line..range.end]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(range.end, |i| line + i + 1);
        let mut at = blank(line);
        // The first line begins at the quote's own sign; later ones repeat those around it.
        if !first {
            for _ in 1..depth {
                // Lines may repeat fewer of them, and a note can nest thousands.
                if at >= range.end || bytes[at] != b'>' {
                    break;
                }
                at = blank(at + 1);
            }
        }
        if at < range.end && bytes[at] == b'>' {
            let space = usize::from(at + 1 < range.end && bytes[at + 1] == b' ');
            out.push((at..at + 1 + space, SYNTAX));
        }
        line = next;
        first = false;
    }
}

/// `[` and `](address)` of a link or picture, or the double brackets of a wikilink. `inner` is
/// where what stands between them ends.
fn link_signs(
    bytes: &[u8],
    range: &Range<usize>,
    kind: LinkType,
    inner: usize,
) -> Option<[Range<usize>; 2]> {
    let part = &bytes[range.clone()];
    let bang = usize::from(part.starts_with(b"!"));
    let (open, close) = match kind {
        LinkType::WikiLink { .. } => {
            if !part[bang..].starts_with(b"[[") || !part.ends_with(b"]]") {
                return None;
            }
            (bang + 2, range.end - 2)
        }
        LinkType::Inline => {
            if !part[bang..].starts_with(b"[") || !part.ends_with(b")") {
                return None;
            }
            let from = inner.max(range.start + bang + 1);
            let at = bytes.get(from..range.end)?.windows(2).position(|w| w == b"](")?;
            (bang + 1, from + at)
        }
        _ => return None,
    };
    let open = range.start + open;
    (open <= close).then_some([range.start..open, close..range.end])
}

/// Everything `highlight` draws, with its kind. Ranges may overlap.
fn marks(text: &str) -> Vec<(Range<usize>, u8)> {
    let body = body_start(text);
    let mut marks: Vec<(Range<usize>, u8)> = Vec::new();
    if body > 0 {
        marks.push((0..body, 17));
    }
    let mut skip = Vec::new();
    let bytes = text.as_bytes();
    // The links that are open: their kind and where their text ends so far.
    let mut links: Vec<(LinkType, usize)> = Vec::new();
    let mut quotes = 0;
    for (event, range) in Parser::new_ext(&text[body..], options()).into_offset_iter() {
        let range = range.start + body..range.end + body;
        if let Event::End(TagEnd::Link | TagEnd::Image) = event
            && let Some((kind, inner)) = links.pop()
        {
            let signs = link_signs(bytes, &range, kind, inner);
            marks.extend(signs.into_iter().flatten().map(|r| (r, SYNTAX)));
        }
        if let Event::End(TagEnd::BlockQuote(_)) = event {
            quotes -= 1;
        }
        if let Some((_, inner)) = links.last_mut() {
            *inner = (*inner).max(range.end);
        }
        match &event {
            Event::Start(Tag::Link { link_type, .. } | Tag::Image { link_type, .. }) => {
                // Its own end is not where its text ends.
                links.push((*link_type, range.start));
            }
            Event::Start(Tag::BlockQuote(_)) => {
                quotes += 1;
                quote_signs(bytes, &range, quotes, &mut marks);
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let sign = heading_sign(bytes, &range, *level as usize);
                marks.extend(sign.map(|r| (r, SYNTAX)));
            }
            Event::Start(Tag::Item) => {
                marks.extend(item_sign(bytes, &range).map(|r| (r, SYNTAX)));
            }
            _ => {}
        }
        let signs = match event {
            Event::Start(Tag::Strong) => pair(bytes, &range, b"*_", 2),
            Event::Start(Tag::Emphasis) => pair(bytes, &range, b"*_", 1),
            Event::Start(Tag::Strikethrough) => pair(bytes, &range, b"~", 2),
            Event::Code(_) => pair(bytes, &range, b"`", usize::MAX),
            _ => None,
        };
        marks.extend(signs.into_iter().flatten().map(|r| (r, SYNTAX)));
        let kind = match event {
            Event::Start(Tag::Heading { level, .. }) => level as u8,
            Event::Start(Tag::Strong) => 10,
            Event::Start(Tag::Emphasis) => 11,
            Event::Start(Tag::Strikethrough) => 12,
            Event::Start(Tag::CodeBlock(_)) | Event::Code(_) => 13,
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => 14,
            Event::Start(Tag::BlockQuote(_)) => 15,
            _ => continue,
        };
        if matches!(kind, 13 | 14) {
            skip.push(range.clone());
        }
        marks.push((range, kind));
    }
    marks.extend(inline_tags(text, body, &skip).into_iter().map(|r| (r, 16)));
    marks
}

/// Tags are read from here and not from `highlight`: where an emphasis ends inside a tag, as in
/// `_x #a_b`, the drawing splits that tag in two.
pub fn tag_ranges(text: &str) -> Vec<Range<usize>> {
    marks(text).into_iter().filter(|(_, kind)| *kind == 16).map(|(range, _)| range).collect()
}

/// Spans that cover the whole text without gaps or overlaps.
pub fn highlight(text: &str) -> Vec<Span> {
    let marks = marks(text);
    let mut edges: Vec<(usize, bool, u8)> = Vec::with_capacity(marks.len() * 2);
    for (r, k) in &marks {
        edges.push((r.start, true, *k));
        edges.push((r.end, false, *k));
    }
    edges.sort_unstable();
    let mut depth = [0i32; KINDS];
    let mut out: Vec<Span> = Vec::new();
    let mut pos = 0;
    let mut flush = |from: usize, to: usize, depth: &[i32; KINDS]| {
        if from == to {
            return;
        }
        let style = Style {
            heading: (1..=6).find(|l| depth[*l as usize] > 0).unwrap_or(0),
            strong: depth[10] > 0,
            emphasis: depth[11] > 0,
            strike: depth[12] > 0,
            code: depth[13] > 0,
            link: depth[14] > 0,
            quote: depth[15] > 0,
            tag: depth[16] > 0,
            meta: depth[17] > 0,
            syntax: depth[SYNTAX as usize] > 0,
        };
        match out.last_mut() {
            Some(s) if s.style == style => s.range.end = to,
            _ => out.push(Span { range: from..to, style }),
        }
    };
    for (at, start, kind) in edges {
        flush(pos, at, &depth);
        pos = at;
        depth[kind as usize] += if start { 1 } else { -1 };
    }
    flush(pos, text.len(), &depth);
    out
}

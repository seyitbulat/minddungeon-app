use crate::core::canvas::Canvas;
use crate::core::lang::t;
use crate::core::links::Retarget;
use crate::core::vault::{Entry, EntryKind, Vault, folder_of, join_rel};
use std::path::Path;
use std::{fs, io};

/// Why a file could not get a name.
#[derive(Debug)]
pub enum RenameError {
    /// Message for the user.
    BadName(&'static str),
    Exists,
    Io(io::Error),
}

impl From<io::Error> for RenameError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Characters that Windows or a wiki link cannot take.
const BAD_CHARS: &str = "<>:\"/\\|?*#^[]`";
const NOTE_NAME: usize = 60;

/// Returns the trimmed name if Windows and wiki links can both take it.
pub fn check_name(name: &str) -> Result<String, RenameError> {
    let name = name.trim();
    let bad = |msg| Err(RenameError::BadName(msg));
    if name.is_empty() {
        return bad(t().name_empty);
    }
    if name.starts_with('.') || name.ends_with('.') {
        return bad(t().name_dot);
    }
    if name.chars().any(|c| c.is_control() || BAD_CHARS.contains(c)) {
        return bad(t().name_chars);
    }
    if name.chars().count() > 120 {
        return bad(t().name_long);
    }
    if is_reserved(name) {
        return bad(t().name_reserved);
    }
    Ok(name.to_owned())
}

/// Makes a file name from the first line of `text` that can give one.
pub fn note_name(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim_start_matches(|c: char| "-*>#".contains(c) || c.is_whitespace());
        let clean = line.replace(|c: char| c.is_control() || BAD_CHARS.contains(c), " ");
        let mut name = String::new();
        for word in clean.split_whitespace() {
            if !name.is_empty() {
                if name.chars().count() + 1 + word.chars().count() > NOTE_NAME {
                    break;
                }
                name.push(' ');
            }
            name.extend(word.chars().take(NOTE_NAME));
        }
        check_name(name.trim_matches(['.', ' '])).ok()
    })
}

/// What a card shows under its title: the preview without a first line that says the same.
pub fn below_title<'a>(title: &str, preview: &'a str) -> &'a str {
    let (first, rest) = preview.split_once('\n').unwrap_or((preview, ""));
    // A name cannot hold `?` or `:`, so the line can differ from the name it gave. A longer line
    // was cut to make the name and has more to say.
    let named = || first.chars().count() <= NOTE_NAME && note_name(first).as_deref() == Some(title);
    if first == title || named() { rest } else { preview }
}

/// Windows takes these for devices, with or without an extension.
fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || stem
            .strip_prefix("com")
            .or_else(|| stem.strip_prefix("lpt"))
            .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct RenameReport {
    pub new_rel: String,
    /// Files whose links or cards were rewritten.
    pub updated: Vec<String>,
    /// Files that may still point to the old name.
    pub failed: Vec<String>,
}

/// Renames a file and updates the links and cards that point to it. `entries`: a fresh list from
/// before the rename. Save the open document first.
pub fn rename(
    vault: &Vault,
    entries: &[Entry],
    old_rel: &str,
    new_name: &str,
) -> Result<RenameReport, RenameError> {
    let ext = old_rel.rsplit_once('.').map_or("md", |(_, e)| e);
    let typed = new_name.trim();
    let suffix = format!(".{ext}");
    // Someone who types the extension does not want it twice.
    let bare = typed.len().checked_sub(suffix.len()).filter(|cut| typed.is_char_boundary(*cut));
    let bare = bare.filter(|cut| typed[*cut..].eq_ignore_ascii_case(&suffix));
    let name = check_name(bare.map_or(typed, |cut| &typed[..cut]))?;
    let new_rel = join_rel(folder_of(old_rel), &format!("{name}{suffix}"));
    let mut report = RenameReport { new_rel: new_rel.clone(), ..Default::default() };
    if new_rel == old_rel {
        return Ok(report);
    }
    let (old_path, new_path) = (vault.abs(old_rel), vault.abs(&new_rel));
    // `fs::rename` replaces an existing file without a word. Only a change of letter case may find
    // the target already there, because then it is the same file.
    if new_path.exists() && fs::canonicalize(&new_path)? != fs::canonicalize(&old_path)? {
        return Err(RenameError::Exists);
    }
    fs::rename(old_path, new_path)?;
    let after: Vec<Entry> = entries
        .iter()
        .map(|e| {
            let rel = if e.rel == old_rel { new_rel.clone() } else { e.rel.clone() };
            Entry { rel, ..e.clone() }
        })
        .collect();
    let links = Retarget::new(entries, &after, old_rel, &new_rel);
    for (was, is) in entries.iter().zip(&after) {
        match updated_text(vault, was, is, &links, old_rel, &new_rel) {
            Ok(None) => {}
            Ok(Some(text)) if vault.write(&is.rel, &text).is_ok() => {
                report.updated.push(is.rel.clone());
            }
            Ok(Some(_)) | Err(Unreadable) => report.failed.push(is.rel.clone()),
        }
    }
    Ok(report)
}

/// The file could not be read and may point to the renamed one.
struct Unreadable;

fn updated_text(
    vault: &Vault,
    was: &Entry,
    is: &Entry,
    links: &Retarget,
    old_rel: &str,
    new_rel: &str,
) -> Result<Option<String>, Unreadable> {
    let raw = match vault.read(&is.rel) {
        Ok(raw) => raw,
        // Not UTF-8: worth a word to the user only if it has links at all.
        Err(e) if e.kind() == io::ErrorKind::InvalidData => {
            let bytes = fs::read(vault.abs(&is.rel)).map_err(|_| Unreadable)?;
            let has_links = bytes.windows(2).any(|w| w == b"[[");
            return if has_links { Err(Unreadable) } else { Ok(None) };
        }
        Err(_) => return Err(Unreadable),
    };
    match (was.kind, Canvas::parse(&raw)) {
        (EntryKind::Note, _) => Ok(links.apply(&raw, &was.rel)),
        (EntryKind::Canvas, Ok(mut canvas)) => {
            Ok(canvas.rename_file(old_rel, new_rel).then(|| canvas.to_json()))
        }
        // Broken or from a newer version: never written over.
        (EntryKind::Canvas, Err(_)) if raw.contains(old_rel) => Err(Unreadable),
        (EntryKind::Canvas, Err(_)) => Ok(None),
    }
}

/// Makes one new folder; a missing parent is an error, not something to make on the way.
pub fn create_folder(vault: &Vault, parent: &str, name: &str) -> Result<String, RenameError> {
    let rel = join_rel(parent, &check_name(name)?);
    match fs::create_dir(vault.abs(&rel)) {
        Ok(()) => Ok(rel),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(RenameError::Exists),
        Err(e) => Err(e.into()),
    }
}

/// Recycle bin only: where Windows has none, this fails and the file stays.
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| e.to_string())
}

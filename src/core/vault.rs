use crate::core::lang::t;
use crate::core::search::sort_key;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Kind of document managed inside a vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Note,
    Canvas,
}

impl EntryKind {
    /// File extension without the leading dot.
    pub fn ext(self) -> &'static str {
        match self {
            Self::Note => "md",
            Self::Canvas => "board",
        }
    }
}

/// Lightweight file stamp taken from directory enumeration metadata.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub modified: Option<SystemTime>,
    pub len: u64,
}

/// A note or canvas entry inside a vault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub rel: String,
    pub kind: EntryKind,
    pub stamp: Stamp,
}

impl Entry {
    /// Creates an entry with a default stamp.
    pub fn new(rel: impl Into<String>, kind: EntryKind) -> Self {
        Self { rel: rel.into(), kind, stamp: Stamp::default() }
    }

    /// File stem without folder prefix or extension.
    pub fn stem(&self) -> &str {
        stem_of(&self.rel)
    }
}

/// Whether `rel` names a board, by its extension in any case.
pub fn is_board(rel: &str) -> bool {
    rel.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("board"))
}

/// Returns the file name without its folder prefix or extension.
pub fn stem_of(rel: &str) -> &str {
    let name = rel.rsplit_once('/').map_or(rel, |(_, name)| name);
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

/// Returns the `/` separated folder prefix of `rel`, or `""` at the root.
pub fn folder_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Joins a relative folder and child name using `/`.
pub fn join_rel(folder: &str, name: &str) -> String {
    let folder = folder.trim_end_matches('/');
    if folder.is_empty() { name.to_owned() } else { format!("{folder}/{name}") }
}

/// Result of scanning a vault root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub entries: Vec<Entry>,
    pub folders: Vec<String>,
}

/// Plain-file vault rooted at a directory on disk.
#[derive(Clone, Debug)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Opens an existing directory as a vault.
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        let meta = fs::metadata(&root)?;
        if !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "vault root is not a directory",
            ));
        }
        Ok(Self { root })
    }

    /// Returns the vault root path.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolves a `/`-separated relative path under the vault root.
    pub fn abs(&self, rel: &str) -> PathBuf {
        let mut path = self.root.clone();
        for part in rel.split('/') {
            if !part.is_empty() {
                path.push(part);
            }
        }
        path
    }

    /// Scans the vault for `.md` and `.board` files and visible folders, skipping dotfiles and symlinks.
    pub fn scan(&self) -> io::Result<Scan> {
        let mut scan = Scan::default();
        let mut stack = Vec::new();

        // Iterate the root eagerly so an unreadable vault root surfaces as an error.
        let root_iter = fs::read_dir(&self.root)?;
        collect_dir(root_iter, "", &mut stack, &mut scan);

        while let Some((abs_dir, rel_dir)) = stack.pop() {
            // Unreadable subdirectories must not abort the rest of the scan.
            if let Ok(iter) = fs::read_dir(&abs_dir) {
                collect_dir(iter, &rel_dir, &mut stack, &mut scan);
            }
        }

        scan.entries.sort_by_cached_key(|e| (sort_key(&e.rel), e.rel.clone()));
        scan.folders.sort_by_cached_key(|f| (sort_key(f), f.clone()));
        Ok(scan)
    }

    /// Reads a UTF-8 file from the vault.
    pub fn read(&self, rel: &str) -> io::Result<String> {
        fs::read_to_string(self.abs(rel))
    }

    /// Writes `contents` atomically via a same-directory temp file, `sync_all`, and `rename`.
    pub fn write(&self, rel: &str, contents: &str) -> io::Result<()> {
        if rel.is_empty() || rel.ends_with('/') {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid relative path"));
        }
        let target = self.abs(rel);
        let parent = target.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "target path has no parent directory")
        })?;
        let file_name = target.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "target path has no valid file name")
        })?;
        let tmp = parent.join(format!(".{file_name}.tmp"));

        // A renamed folder is recreated so the text survives; a vanished vault root is not.
        if self.root.is_dir() {
            fs::create_dir_all(parent)?;
        }

        let res = (|| -> io::Result<()> {
            let mut file =
                fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
            file.write_all(contents.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &target)?;
            Ok(())
        })();

        if res.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        res
    }

    /// Creates a new empty note or canvas without overwriting existing files.
    pub fn create(&self, folder: &str, kind: EntryKind) -> io::Result<String> {
        let base = match kind {
            EntryKind::Note => t().unnamed_note,
            EntryKind::Canvas => t().unnamed_map,
        };
        self.create_file(folder, base, kind.ext(), b"")
    }

    /// Creates a new note holding `text`, under the first free name.
    pub fn create_note(&self, folder: &str, base: &str, text: &str) -> io::Result<String> {
        self.create_file(folder, base, EntryKind::Note.ext(), text.as_bytes())
    }

    /// Creates a picture file holding `bytes`, under the first free name, making `folder` if needed.
    pub fn create_picture(
        &self,
        folder: &str,
        base: &str,
        ext: &str,
        bytes: &[u8],
    ) -> io::Result<String> {
        // A vanished vault root must not come back with one picture in it.
        if self.root.is_dir() {
            fs::create_dir_all(self.abs(folder))?;
        }
        self.create_file(folder, base, ext, bytes)
    }

    /// Never opens an existing file, and leaves no half written one behind.
    fn create_file(&self, folder: &str, base: &str, ext: &str, bytes: &[u8]) -> io::Result<String> {
        let mut n = 1usize;
        loop {
            let rel = numbered_rel(folder, base, ext, n);
            let path = self.abs(&rel);
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let written = file.write_all(bytes).and_then(|()| file.sync_all());
                    if let Err(e) = written {
                        drop(file);
                        let _ = fs::remove_file(&path);
                        return Err(e);
                    }
                    return Ok(rel);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(e),
            }
        }
    }

    /// Creates an empty file at `rel`; fails with `AlreadyExists` instead of overwriting.
    pub fn create_empty(&self, rel: &str) -> io::Result<()> {
        fs::OpenOptions::new().write(true).create_new(true).open(self.abs(rel))?;
        Ok(())
    }

    /// Returns the first unused relative path matching `base.ext`, `base 2.ext`, `base 3.ext`, ...
    pub fn free_name(&self, folder: &str, base: &str, ext: &str) -> String {
        let mut n = 1usize;
        loop {
            let rel = numbered_rel(folder, base, ext, n);
            if !self.abs(&rel).exists() {
                return rel;
            }
            n += 1;
        }
    }
}

fn numbered_rel(folder: &str, base: &str, ext: &str, n: usize) -> String {
    let name = if n <= 1 { format!("{base}.{ext}") } else { format!("{base} {n}.{ext}") };
    join_rel(folder, &name)
}

fn collect_dir(
    iter: fs::ReadDir,
    rel_dir: &str,
    stack: &mut Vec<(PathBuf, String)>,
    scan: &mut Scan,
) {
    for item in iter {
        let Ok(entry) = item else { continue };
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }

        let rel = join_rel(rel_dir, name);
        if ft.is_dir() {
            scan.folders.push(rel.clone());
            stack.push((entry.path(), rel));
        } else if ft.is_file() {
            let kind = match name.rsplit_once('.') {
                Some((_, ext)) if ext.eq_ignore_ascii_case("md") => EntryKind::Note,
                Some((_, ext)) if ext.eq_ignore_ascii_case("board") => EntryKind::Canvas,
                _ => continue,
            };
            // Read metadata from the directory entry directly to avoid per-file stat overhead.
            let stamp = match entry.metadata() {
                Ok(m) => Stamp { modified: m.modified().ok(), len: m.len() },
                Err(_) => Stamp::default(),
            };
            scan.entries.push(Entry { rel, kind, stamp });
        }
    }
}

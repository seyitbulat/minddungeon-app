use crate::core::lang::t;
use crate::core::vault::{Vault, folder_of, stem_of};
use std::io;

pub const AUTOSAVE_DELAY: f64 = 1.0;

/// Result of syncing an in-memory text document with disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncOutcome {
    Unchanged,
    Saved,
    Reloaded,
    Conflict {
        copy: String,
    },
    /// The file on disk can no longer be opened. It was left untouched; the view must be closed.
    Unreadable {
        reason: String,
        copy: Option<String>,
    },
}

/// Plain-text document with conflict detection and CRLF preservation.
#[derive(Clone, Debug)]
pub struct TextDoc {
    pub rel: String,
    pub text: String,
    saved: String,
    crlf: bool,
}

impl TextDoc {
    /// Loads a document from the vault, normalizing line endings while remembering CRLF usage.
    pub fn load(vault: &Vault, rel: &str) -> io::Result<Self> {
        let raw = vault.read(rel)?;
        let (text, crlf) = split_crlf(raw);
        Ok(Self { rel: rel.to_owned(), saved: text.clone(), text, crlf })
    }

    /// Returns whether the in-memory text differs from the last known disk contents.
    pub fn is_dirty(&self) -> bool {
        self.text != self.saved
    }

    fn encode(&self) -> String {
        if self.crlf {
            if self.text.contains("\r\n") {
                self.text.replace("\r\n", "\n").replace('\n', "\r\n")
            } else {
                self.text.replace('\n', "\r\n")
            }
        } else {
            self.text.clone()
        }
    }

    /// Keeps our version next to the original so an outside change never costs the user text.
    fn write_copy(&self, vault: &Vault) -> io::Result<String> {
        let base = format!("{} ({})", stem_of(&self.rel), t().conflict);
        let ext = self.rel.rsplit_once('.').map_or("md", |(_, e)| e);
        let copy = vault.free_name(folder_of(&self.rel), &base, ext);
        vault.write(&copy, &self.encode())?;
        Ok(copy)
    }

    /// The only path for saving and for picking up external changes.
    pub fn sync(&mut self, vault: &Vault) -> io::Result<SyncOutcome> {
        let disk = match vault.read(&self.rel) {
            Ok(raw) => Some(split_crlf(raw)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                // No longer UTF-8: never write over it, keep our text in a copy.
                let copy = if self.is_dirty() { Some(self.write_copy(vault)?) } else { None };
                self.saved = self.text.clone();
                let reason = t().not_text.to_owned();
                return Ok(SyncOutcome::Unreadable { reason, copy });
            }
            // Nothing to save, so a temporarily locked file must not trap the user here.
            Err(_) if !self.is_dirty() => return Ok(SyncOutcome::Unchanged),
            Err(e) => return Err(e),
        };
        match disk {
            Some((disk, crlf)) if disk != self.saved && disk != self.text => {
                let outcome = if self.is_dirty() {
                    SyncOutcome::Conflict { copy: self.write_copy(vault)? }
                } else {
                    SyncOutcome::Reloaded
                };
                self.text = disk.clone();
                self.saved = disk;
                self.crlf = crlf;
                Ok(outcome)
            }
            Some((disk, _)) if disk == self.text => {
                self.saved = disk;
                Ok(SyncOutcome::Unchanged)
            }
            None if !self.is_dirty() => Ok(SyncOutcome::Unchanged),
            _ => {
                vault.write(&self.rel, &self.encode())?;
                self.saved = self.text.clone();
                Ok(SyncOutcome::Saved)
            }
        }
    }
}

fn split_crlf(raw: String) -> (String, bool) {
    if raw.contains("\r\n") { (raw.replace("\r\n", "\n"), true) } else { (raw, false) }
}

/// Debounced autosave timer that fires once after typing stops.
#[derive(Clone, Copy, Debug, Default)]
pub struct AutoSave {
    changed_at: Option<f64>,
}

impl AutoSave {
    /// Marks the document as modified at `now`.
    pub fn changed(&mut self, now: f64) {
        self.changed_at = Some(now);
    }

    /// Returns `true` once after `AUTOSAVE_DELAY` seconds have elapsed since the last edit.
    pub fn due(&mut self, now: f64) -> bool {
        match self.changed_at {
            Some(t) if now - t >= AUTOSAVE_DELAY => {
                self.changed_at = None;
                true
            }
            _ => false,
        }
    }
}

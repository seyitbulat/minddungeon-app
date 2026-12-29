//! Brings pictures from the clipboard, the Explorer and a dialog onto the open map.
use crate::core::lang::{Lang, t};
use crate::core::picture::{KINDS, MOST_BYTES, Pixels, encode, is_picture, size};
use crate::core::rename::check_name;
use crate::core::vault::{Vault, stem_of};
use crate::ui::app::{DungeonApp, OpenDoc};
use crate::ui::theme;
use eframe::egui::{
    Align2, Context, Event, FontId, Id, Key, LayerId, Order, Pos2, Rect, Stroke, StrokeKind,
};
use std::path::{Path, PathBuf};

/// What can be pasted onto a map.
pub enum Clip {
    Picture(Pixels),
    /// Files that were copied in the Explorer.
    Files(Vec<PathBuf>),
}

pub fn clipboard() -> Option<Clip> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    // Files first: for a copied file Windows can also offer its small icon as a picture.
    if let Ok(files) = clipboard.get().file_list()
        && !files.is_empty()
    {
        return Some(Clip::Files(files));
    }
    let picture = clipboard.get_image().ok()?;
    let (width, height) = (picture.width, picture.height);
    Some(Clip::Picture(Pixels { width, height, rgba: picture.bytes.into_owned() }))
}

/// Asks for pictures with the dialog of Windows.
pub fn pick() -> Vec<PathBuf> {
    let dialog = rfd::FileDialog::new().add_filter(t().pictures_folder, &KINDS);
    dialog.pick_files().unwrap_or_default()
}

/// What is on its way onto the map.
#[derive(Default)]
pub struct Incoming {
    /// `V` went down as a letter, not as a part of Ctrl+V.
    letter: bool,
    /// The last Ctrl+V brought a text.
    text: bool,
    /// When Ctrl was last held.
    ctrl: Option<f64>,
    /// Files that were just let go over the window, and when.
    dropped: Option<(Vec<PathBuf>, f64)>,
}

impl Incoming {
    /// Whether Ctrl+V was pressed for a picture. egui reports a pasted text, but for a picture it
    /// swallows the key: all that is left is a `V` that comes up without having gone down.
    fn pasted(&mut self, ctx: &Context) -> bool {
        ctx.input(|i| {
            if i.modifiers.command {
                self.ctrl = Some(i.time);
            }
            let mut pasted = false;
            for event in &i.events {
                match event {
                    Event::Paste(_) => self.text = true,
                    Event::Key { key: Key::V, pressed: true, .. } => self.letter = true,
                    Event::Key { key: Key::V, pressed: false, .. } => {
                        let letter = std::mem::take(&mut self.letter);
                        let text = std::mem::take(&mut self.text);
                        // Ctrl is often let go a moment before the letter.
                        let ctrl = self.ctrl.is_some_and(|at| i.time - at < 1.0);
                        pasted |= ctrl && !letter && !text;
                    }
                    _ => {}
                }
            }
            pasted
        })
    }

    /// Files that were let go over the window, with the place if it is known. While files are
    /// dragged Windows does not tell where the pointer is, but right after it does.
    fn dropped(&mut self, ctx: &Context) -> Option<(Vec<PathBuf>, Option<Pos2>)> {
        let (now, new, moved) = ctx.input(|i| {
            let new: Vec<PathBuf> =
                i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect();
            let moved = i.events.iter().rev().find_map(|e| match e {
                Event::PointerMoved(p) => Some(*p),
                _ => None,
            });
            (i.time, new, moved)
        });
        if !new.is_empty() {
            self.dropped = Some((new, now));
        }
        let (_, since) = self.dropped.as_ref()?;
        if moved.is_none() && now - since < 0.3 {
            ctx.request_repaint();
            return None;
        }
        self.dropped.take().map(|(files, _)| (files, moved))
    }
}

impl DungeonApp {
    /// Takes in what was pasted or dropped since the last frame.
    pub(super) fn take_in_pictures(&mut self, ctx: &Context) {
        let map = self.map_area;
        let pasted = self.incoming.pasted(ctx);
        let dropped = self.incoming.dropped(ctx);
        let busy = self.help || self.settings_open;
        if busy || self.dialog.is_some() || self.palette.is_some() {
            return;
        }
        let on_map = matches!(self.open, OpenDoc::Canvas(_));
        if on_map && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            show_target(ctx, map);
        }
        if let Some((files, at)) = dropped {
            if on_map {
                self.add_files(files, at.filter(|p| map.contains(*p)));
            } else if self.vault.is_some() {
                self.status = Some(t().picture_needs_map.to_owned());
            }
        }
        if !pasted || !on_map || ctx.wants_keyboard_input() {
            return;
        }
        match (self.clipboard)() {
            Some(Clip::Files(files)) => self.add_files(files, None),
            Some(Clip::Picture(picture)) => match encode(&picture) {
                Some(bytes) => self.add_picture(&bytes, t().picture, "png", None),
                None => self.status = Some(t().picture_unknown.to_owned()),
            },
            None => {}
        }
    }

    pub(super) fn pick_pictures(&mut self) {
        let files = (self.pick)();
        self.add_files(files, None);
    }

    fn add_files(&mut self, files: Vec<PathBuf>, at: Option<Pos2>) {
        for (i, path) in files.into_iter().enumerate() {
            // Only the first one can lie where the pointer is.
            let at = at.filter(|_| i == 0);
            // Reading a film would stop the window for seconds, only to refuse it then.
            let small = std::fs::metadata(&path).map(|m| m.len() <= MOST_BYTES);
            let bytes =
                match small.and_then(|small| small.then(|| std::fs::read(&path)).transpose()) {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => {
                        self.status = Some(t().picture_unknown.to_owned());
                        continue;
                    }
                    Err(e) => {
                        self.status = Some(format!("{}: {e}", t().file_open_failed));
                        continue;
                    }
                };
            // One that lies in the folder of the user already is not copied again.
            if let Some(rel) = self.vault.as_ref().and_then(|v| inside(v, &path)) {
                match size(&bytes) {
                    Some(size) => self.place(&rel, size, at),
                    None => self.status = Some(t().picture_unknown.to_owned()),
                }
                continue;
            }
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            let name = name.unwrap_or_default();
            let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext).to_ascii_lowercase();
            let ext = if is_picture(&name) { ext.as_str() } else { "png" };
            self.add_picture(&bytes, stem_of(&name), ext, at);
        }
    }

    /// Copies a picture into the folder and puts it on the map.
    fn add_picture(&mut self, bytes: &[u8], name: &str, ext: &str, at: Option<Pos2>) {
        // Before anything is written: a file that cannot be shown is not wanted in the folder.
        let Some(size) = size(bytes) else {
            self.status = Some(t().picture_unknown.to_owned());
            return;
        };
        let Some(vault) = &self.vault else { return };
        let name = check_name(name).unwrap_or_else(|_| t().picture.to_owned());
        let folder = pictures_folder(&self.scan.folders);
        match vault.create_picture(&folder, &name, ext, bytes) {
            Ok(rel) => self.place(&rel, size, at),
            Err(e) => self.status = Some(format!("{}: {e}", t().file_create_failed)),
        }
    }

    fn place(&mut self, rel: &str, size: (u32, u32), at: Option<Pos2>) {
        if let OpenDoc::Canvas(view) = &mut self.open {
            view.add_picture(rel, size, at.map(|p| view.camera.to_world(p, self.map_area)));
        }
    }
}

/// The folder for pictures: the one that is there, in whatever language it was made.
fn pictures_folder(folders: &[String]) -> String {
    let names = Lang::ALL.map(|l| l.texts().pictures_folder);
    let there = folders.iter().find(|f| names.contains(&f.as_str()));
    there.cloned().unwrap_or_else(|| t().pictures_folder.to_owned())
}

/// Whether this is a folder that the program made for pictures.
pub fn is_pictures_folder(rel: &str) -> bool {
    Lang::ALL.iter().any(|l| l.texts().pictures_folder == rel)
}

/// The path of a picture that already lies in the folder of the user.
fn inside(vault: &Vault, path: &Path) -> Option<String> {
    let (root, path) = (vault.root().canonicalize().ok()?, path.canonicalize().ok()?);
    let parts = path.strip_prefix(root).ok()?.components();
    let parts: Option<Vec<&str>> = parts.map(|c| c.as_os_str().to_str()).collect();
    let rel = parts?.join("/");
    is_picture(&rel).then_some(rel)
}

fn show_target(ctx: &Context, map: Rect) {
    let layer = LayerId::new(Order::Foreground, Id::new("drop_target"));
    let painter = ctx.layer_painter(layer).with_clip_rect(map);
    let (rect, line) = (map.shrink(8.0), Stroke::new(2.0, theme::ACCENT));
    painter.rect(rect, 12.0, theme::SHADOW, line, StrokeKind::Inside);
    let font = FontId::new(20.0, theme::bold());
    painter.text(rect.center(), Align2::CENTER_CENTER, t().drop_here, font, theme::TEXT);
}

use crate::core::doc::{AutoSave, SyncOutcome, TextDoc};
use crate::core::links::{SCHEME, parse_links, resolve, to_markdown};
use crate::core::markdown::body_start;
use crate::core::vault::{Entry, Vault};
use crate::ui::app::Action;
use crate::ui::theme;
use eframe::egui::{self, text_edit::TextEditState};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use std::io;

/// Drops the undo history egui keeps for a text box.
pub fn forget_undo(ctx: &egui::Context, id: egui::Id) {
    if let Some(mut state) = TextEditState::load(ctx, id) {
        state.clear_undoer();
        state.store(ctx, id);
    }
}

/// egui cursors count characters, Rust strings count bytes.
pub fn byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices().nth(char_index).map_or(text.len(), |(i, _)| i)
}

/// Centered multiline note editor with per-document state and autosave tracking.
pub struct NoteView {
    pub doc: TextDoc,
    pub autosave: AutoSave,
    pub focus: bool,
    pub reading: bool,
    undo_stale: bool,
    cache: CommonMarkCache,
    /// What `to_markdown` returned for the current text and files.
    rendered: Option<(String, Vec<String>)>,
}

impl NoteView {
    /// Creates an editor view for `doc` and requests initial focus.
    pub fn new(doc: TextDoc) -> Self {
        Self {
            doc,
            autosave: AutoSave::default(),
            focus: true,
            reading: false,
            undo_stale: true,
            cache: CommonMarkCache::default(),
            rendered: None,
        }
    }

    /// Switches between writing and reading.
    pub fn toggle_reading(&mut self) {
        self.reading = !self.reading;
        if self.reading {
            self.forget_rendered();
        } else {
            self.focus = true;
        }
    }

    /// The text or the files the links point to have changed.
    pub fn forget_rendered(&mut self) {
        self.rendered = None;
    }

    /// Syncs with disk; undo must not bring back the text from before an outside change.
    pub fn sync(&mut self, vault: &Vault) -> io::Result<SyncOutcome> {
        let outcome = self.doc.sync(vault)?;
        if matches!(outcome, SyncOutcome::Reloaded | SyncOutcome::Conflict { .. }) {
            self.undo_stale = true;
            self.forget_rendered();
        }
        Ok(outcome)
    }

    /// Renders the note, as an editor or formatted for reading, inside a vertical scroll area.
    pub fn show(&mut self, ui: &mut egui::Ui, entries: &[Entry], actions: &mut Vec<Action>) {
        let now = ui.input(|i| i.time);
        let avail_h = ui.available_height();
        let id = egui::Id::new(("editor", &self.doc.rel));
        // egui keeps undo history per widget id until exit, even across documents and vaults.
        if std::mem::take(&mut self.undo_stale) {
            forget_undo(ui.ctx(), id);
        }
        // One scroll position per note and mode, or a note would open halfway down.
        egui::ScrollArea::vertical().id_salt((&self.doc.rel, self.reading)).show(ui, |ui| {
            let avail_w = ui.available_width();
            let width = avail_w.min(680.0);
            let side = ((avail_w - width) * 0.5).max(0.0);
            // The reading view puts its own space over a first heading.
            ui.add_space(if self.reading { 20.0 } else { 40.0 });
            if self.reading {
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        theme::reading_style(ui.style_mut());
                        self.show_reading(ui, entries, actions);
                    });
                });
                ui.add_space(16.0);
                return;
            }
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                        let job = theme::layout_job(buf.as_str(), wrap);
                        ui.fonts_mut(|f| f.layout_job(job))
                    };
                    let output = egui::TextEdit::multiline(&mut self.doc.text)
                        .id(id)
                        .frame(false)
                        .font(egui::FontId::proportional(theme::TEXT_SIZE))
                        .layouter(&mut layouter)
                        .desired_width(width)
                        .min_size(egui::vec2(width, (avail_h - 56.0).max(200.0)))
                        .show(ui);
                    if self.focus {
                        output.response.request_focus();
                        self.focus = false;
                    }
                    if output.response.changed() {
                        self.autosave.changed(now);
                    }
                    // Not `clicked()`: that is also true for Ctrl+Enter in a focused box.
                    if output.response.clicked_by(egui::PointerButton::Primary)
                        && ui.input(|i| i.modifiers.command)
                        && let Some(cursor) = output.cursor_range
                    {
                        let at = byte_index(&self.doc.text, cursor.primary.index);
                        self.follow_link(at, entries, actions);
                    }
                });
            });
            ui.add_space(16.0);
        });
    }

    /// Opens or creates the target of the link at byte `at`, if there is one.
    fn follow_link(&self, at: usize, entries: &[Entry], actions: &mut Vec<Action>) {
        let link = parse_links(&self.doc.text).into_iter().find(|l| l.range.contains(&at));
        if let Some(link) = link.filter(|l| !l.target.is_empty()) {
            actions.push(match resolve(&link.target, &self.doc.rel, entries) {
                Some(e) => Action::Open(e.rel.clone()),
                None => Action::CreateNamed(link.target),
            });
        }
    }

    fn show_reading(&mut self, ui: &mut egui::Ui, entries: &[Entry], actions: &mut Vec<Action>) {
        // Resolving every link walks all files: once per text, not once per frame.
        let (md, urls) = self.rendered.get_or_insert_with(|| {
            // The front matter is for programs, not for reading.
            let body = &self.doc.text[body_start(&self.doc.text)..];
            to_markdown(body, &self.doc.rel, entries)
        });
        self.cache.link_hooks_clear();
        for url in urls.iter() {
            self.cache.add_link_hook(url.as_str());
        }
        CommonMarkViewer::new().show(ui, &mut self.cache, md);
        let clicked = urls.iter().find(|u| self.cache.get_link_hook(u) == Some(true));
        if let Some(url) = clicked {
            let rest = &url[SCHEME.len()..];
            actions.push(match rest.strip_prefix('?') {
                Some(name) => Action::CreateNamed(name.to_owned()),
                None => Action::Open(rest.to_owned()),
            });
        }
    }
}

use crate::core::canvas::{ItemId, NodeContent};
use crate::core::doc::{SyncOutcome, TextDoc};
use crate::core::index::Index;
use crate::core::lang::{set_lang, t};
use crate::core::maps::MapTree;
use crate::core::rename::{
    RenameError, check_name, create_folder, move_to_trash, note_name, rename,
};
use crate::core::search::fold_tr;
use crate::core::tags::{Tag, flat_tags, tag_groups};
use crate::core::vault::{EntryKind, Scan, Vault, folder_of, is_board, join_rel};
use crate::ui::canvas_view::CanvasView;
use crate::ui::header::{self, Header};
use crate::ui::help;
use crate::ui::icons::Icon;
use crate::ui::insert::{self, Clip, Incoming};
use crate::ui::name_dialog::{Answer, Ask, NameDialog};
use crate::ui::note_view::NoteView;
use crate::ui::palette::{Palette, PaletteKind};
use crate::ui::pictures::Pictures;
use crate::ui::settings::Settings;
use crate::ui::settings_window;
use crate::ui::sidebar::{self, Lists, SideState};
use crate::ui::start;
use crate::ui::theme;
use crate::ui::tools;
use crate::ui::widgets::{outlined_button, row, search_box};
use eframe::egui;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CTRL_SHIFT: egui::Modifiers = egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT);

/// Deferred UI action applied at the end of the frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    PickVault,
    OpenVault(PathBuf),
    Open(String),
    Create(String, EntryKind),
    /// A link target as written, a folder included, that no file matched.
    CreateNamed(String),
    /// Ask for the name of a folder to make inside this one.
    AskFolder(String),
    AskRename(String),
    Delete(String),
    OpenSettings,
    /// Text cards of the open map that are to be notes.
    CardsToNotes(Vec<ItemId>),
    /// Make a note with a card on this map.
    CreateOnMap(String),
    /// Ask for picture files and put them on the open map.
    PickPictures,
}

/// Currently open document in the central panel.
pub enum OpenDoc {
    None,
    Note(Box<NoteView>),
    Canvas(Box<CanvasView>),
}

/// Top-level application state.
pub struct DungeonApp {
    pub settings: Settings,
    pub vault: Option<Vault>,
    pub scan: Scan,
    pub index: Index,
    pub maps: MapTree,
    pub tags: Vec<Tag>,
    pub side: SideState,
    pub status: Option<String>,
    pub open: OpenDoc,
    pub palette: Option<Palette>,
    pub dialog: Option<NameDialog>,
    /// The list of shortcuts is shown.
    pub help: bool,
    pub settings_open: bool,
    /// How a file is deleted. Tests put their own here, away from the real recycle bin.
    pub remove: fn(&Path) -> Result<(), String>,
    /// Where a pasted picture and picked files come from. Tests put their own here too.
    pub clipboard: fn() -> Option<Clip>,
    pub pick: fn() -> Vec<PathBuf>,
    pub pictures: Pictures,
    pub(super) incoming: Incoming,
    /// Where the map was drawn in this frame.
    pub(super) map_area: egui::Rect,
    last_focused: Option<bool>,
    close_warned: bool,
    /// A just opened document that the sidebar has still to show.
    reveal: Option<String>,
}

impl DungeonApp {
    /// Creates the app, opens `settings.vault` if present, and restores `last_open` if it still exists.
    pub fn new(settings: Settings) -> Self {
        set_lang(settings.lang);
        let vault_path = settings.vault.clone();
        let last_open = settings.last_open.clone();
        let mut app = Self {
            settings,
            vault: None,
            scan: Scan::default(),
            index: Index::default(),
            maps: MapTree::default(),
            tags: Vec::new(),
            side: SideState::default(),
            status: None,
            open: OpenDoc::None,
            palette: None,
            dialog: None,
            help: false,
            settings_open: false,
            remove: move_to_trash,
            clipboard: insert::clipboard,
            pick: insert::pick,
            // Replaced as soon as a folder is opened.
            pictures: Pictures::new(Path::new("")),
            incoming: Incoming::default(),
            map_area: egui::Rect::NOTHING,
            last_focused: None,
            close_warned: false,
            reveal: None,
        };
        if let Some(path) = vault_path {
            match Vault::open(&path) {
                Ok(vault) => {
                    let restore = last_open.filter(|rel| vault.abs(rel).is_file());
                    app.pictures = Pictures::new(vault.root());
                    app.vault = Some(vault);
                    app.rescan();
                    if let Some(rel) = restore {
                        app.open_rel(&rel);
                    }
                }
                Err(e) => {
                    app.status = Some(format!("{}: {e}", t().folder_open_failed));
                }
            }
        }
        app
    }

    /// Returns the relative path of the currently open document, if any.
    pub fn open_rel_name(&self) -> Option<&str> {
        match &self.open {
            OpenDoc::None => None,
            OpenDoc::Note(view) => Some(&view.doc.rel),
            OpenDoc::Canvas(view) => Some(&view.doc.rel),
        }
    }

    /// Syncs the open document with disk, returning `false` if saving failed.
    pub fn save_open(&mut self) -> bool {
        let outcome = match (&self.vault, &mut self.open) {
            (Some(vault), OpenDoc::Note(view)) => view.sync(vault),
            (Some(vault), OpenDoc::Canvas(view)) => {
                self.settings.cameras.insert(view.doc.rel.clone(), view.camera);
                view.sync(vault)
            }
            _ => Ok(SyncOutcome::Unchanged),
        };
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(e) => {
                let mut msg = format!("{}: {e}", t().save_failed);
                if self.close_warned {
                    msg = format!("{msg}. {}", t().close_again);
                }
                self.status = Some(msg);
                return false;
            }
        };
        self.close_warned = false;
        match outcome {
            SyncOutcome::Unchanged => {}
            SyncOutcome::Saved | SyncOutcome::Reloaded => self.rescan(),
            SyncOutcome::Conflict { copy } => {
                let text = t();
                self.status = Some(format!("{} {}: {copy}", text.changed_outside, text.your_text));
                self.rescan();
            }
            SyncOutcome::Unreadable { reason, copy } => {
                let mut msg = format!("{reason}. {}", t().doc_closed);
                if let Some(copy) = copy {
                    msg = format!("{msg} {}: {copy}", t().your_text);
                }
                self.status = Some(msg);
                self.open = OpenDoc::None;
                self.settings.last_open = None;
                self.rescan();
            }
        }
        true
    }

    fn finish_stroke(&mut self, now: f64) {
        if let OpenDoc::Canvas(view) = &mut self.open {
            view.finish_editing(now);
            view.finish_stroke(now);
        }
    }

    /// Saves first and stays closed if that fails, so the failure is not hidden behind the dialog.
    fn toggle_palette(&mut self, kind: PaletteKind, now: f64) {
        if let Some(palette) = &mut self.palette {
            if palette.kind == kind {
                self.close_palette();
            } else {
                palette.switch(kind);
            }
            return;
        }
        self.finish_stroke(now);
        // A held eraser or a drag would go on behind the dialog.
        if let OpenDoc::Canvas(view) = &mut self.open {
            view.end_held_gesture();
        }
        if self.save_open() {
            self.rescan();
            self.palette = Some(Palette::new(kind));
        }
    }

    fn toggle_help(&mut self, now: f64) {
        if self.help {
            self.close_window();
            return;
        }
        self.finish_stroke(now);
        // A held eraser or a drag would go on behind the dialog.
        if let OpenDoc::Canvas(view) = &mut self.open {
            view.end_held_gesture();
        }
        self.help = true;
    }

    /// Closes the shortcut list or the settings; only one of them is ever open.
    fn close_window(&mut self) {
        self.help = false;
        self.settings_open = false;
        self.refocus_note();
    }

    fn close_palette(&mut self) {
        self.palette = None;
        self.refocus_note();
    }

    fn refocus_note(&mut self) {
        if let OpenDoc::Note(view) = &mut self.open {
            view.focus = true;
        }
    }

    /// Saves first: a rename reads the files from disk.
    fn ask(&mut self, ask: Ask) {
        // A held eraser or a drag would go on behind the dialog.
        if let OpenDoc::Canvas(view) = &mut self.open {
            view.end_held_gesture();
        }
        if self.save_open() {
            self.dialog = Some(NameDialog::new(ask));
        }
    }

    fn close_dialog(&mut self) {
        self.dialog = None;
        self.refocus_note();
    }

    /// The dialog stays open with the reason if the name could not be used.
    fn submit_dialog(&mut self) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let done = match &dialog.ask {
            Ask::Rename(rel) => self.do_rename(rel, &dialog.name),
            Ask::Folder(parent) => self.make_folder(parent, &dialog.name),
        };
        match done {
            Ok(()) => self.close_dialog(),
            Err(e) => {
                dialog.error = Some(e);
                self.dialog = Some(dialog);
            }
        }
    }

    fn make_folder(&mut self, parent: &str, name: &str) -> Result<(), String> {
        let Some(vault) = &self.vault else { return Ok(()) };
        create_folder(vault, parent, name).map_err(|e| match e {
            RenameError::Exists => t().folder_exists.to_owned(),
            e => message(&e),
        })?;
        self.rescan();
        Ok(())
    }

    fn do_rename(&mut self, rel: &str, name: &str) -> Result<(), String> {
        if !self.save_open() {
            return Err(t().save_first.into());
        }
        // Files made outside since the last scan can hold links too.
        self.rescan();
        let Some(vault) = &self.vault else { return Ok(()) };
        let report = rename(vault, &self.scan.entries, rel, name).map_err(|e| message(&e))?;
        if report.new_rel == rel {
            return Ok(());
        }
        if let Some(camera) = self.settings.cameras.remove(rel) {
            self.settings.cameras.insert(report.new_rel.clone(), camera);
        }
        if self.settings.map.as_deref() == Some(rel) {
            self.settings.map = Some(report.new_rel.clone());
        }
        if self.open_rel_name() == Some(rel) {
            let reading = matches!(&self.open, OpenDoc::Note(view) if view.reading);
            self.open = OpenDoc::None;
            self.rescan();
            self.open_rel(&report.new_rel);
            if let OpenDoc::Note(view) = &mut self.open {
                view.reading = reading;
            }
        } else {
            // Loads the open document again only if the rename changed it, so undo survives.
            self.save_open();
            self.rescan();
        }
        if !report.failed.is_empty() {
            let files = report.failed.join(", ");
            let news = format!("{}: {files}", t().links_failed);
            // A conflict copy reported by the save must not be lost.
            self.status =
                Some(self.status.take().map_or(news.clone(), |old| format!("{old} {news}")));
        }
        Ok(())
    }

    fn delete(&mut self, rel: &str) {
        let is_open = self.open_rel_name() == Some(rel);
        // The bin gets the last words too.
        if is_open && !self.save_open() {
            return;
        }
        let Some(vault) = &self.vault else { return };
        if let Err(e) = (self.remove)(&vault.abs(rel)) {
            self.status = Some(format!("{}: {e}", t().delete_failed));
            return;
        }
        if is_open {
            // Closed without a save, which would bring the file back.
            self.open = OpenDoc::None;
            self.settings.last_open = None;
        }
        self.settings.cameras.remove(rel);
        if self.settings.map.as_deref() == Some(rel) {
            // The open note may be on another map too.
            self.reveal = self.open_rel_name().map(str::to_owned);
        }
        self.rescan();
    }

    /// `due` fires only once, so a failed save has to be scheduled again.
    fn retry_autosave(&mut self, now: f64) {
        match &mut self.open {
            OpenDoc::Note(view) => view.autosave.changed(now),
            OpenDoc::Canvas(view) => view.autosave.changed(now),
            OpenDoc::None => {}
        }
    }

    fn open_rel(&mut self, rel: &str) {
        if self.open_rel_name() == Some(rel) {
            // The sidebar may show something else by now.
            self.reveal = Some(rel.to_owned());
            return;
        }
        if !self.save_open() {
            return;
        }
        let Some(vault) = &self.vault else {
            return;
        };
        if is_board(rel) {
            let cam = self.settings.cameras.get(rel).copied();
            match CanvasView::open(vault, rel, cam) {
                Ok(view) => {
                    self.open = OpenDoc::Canvas(Box::new(view));
                    self.settings.last_open = Some(rel.to_owned());
                    self.reveal = Some(rel.to_owned());
                }
                Err(e) => {
                    self.status = Some(e.to_string());
                }
            }
        } else {
            match TextDoc::load(vault, rel) {
                Ok(doc) => {
                    let mut view = NoteView::new(doc);
                    // Following links while reading keeps reading.
                    view.reading = matches!(&self.open, OpenDoc::Note(v) if v.reading);
                    self.open = OpenDoc::Note(Box::new(view));
                    self.settings.last_open = Some(rel.to_owned());
                    self.reveal = Some(rel.to_owned());
                }
                Err(e) => {
                    self.status = Some(format!("{}: {e}", t().file_open_failed));
                }
            }
        }
    }

    /// Returns whether the search was asked for.
    fn sidebar(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) -> bool {
        let open = self.open_rel_name().map(str::to_owned);
        let mut search = false;
        let frame = egui::Frame::new().fill(theme::PANEL).inner_margin(8.0);
        egui::SidePanel::left("sidebar").default_width(260.0).min_width(200.0).frame(frame).show(
            ctx,
            |ui| {
                ui.add_space(4.0);
                search = search_box(ui, t().find, "Ctrl P").clicked();
                // Before the list: a long one would leave no room.
                egui::TopBottomPanel::bottom("sidebar_bottom")
                    .frame(egui::Frame::new())
                    .show_inside(ui, |ui| {
                        ui.add_space(4.0);
                        if row(ui, Icon::Settings, t().settings, false, 0.0).clicked() {
                            actions.push(Action::OpenSettings);
                        }
                    });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let lists = Lists {
                        scan: &self.scan,
                        index: &self.index,
                        maps: &self.maps,
                        tags: &self.tags,
                        open: open.as_deref(),
                        map: self.settings.map.as_deref(),
                    };
                    let folders_open = &mut self.settings.folders_open;
                    sidebar::show(ui, &lists, &mut self.side, folders_open, actions);
                });
            },
        );
        search
    }

    /// The bar over the open document. Returns whether the list of shortcuts was asked for.
    fn header(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) -> bool {
        let Some(rel) = self.open_rel_name() else {
            return false;
        };
        let title = self.index.title(rel);
        // The map in hand may be one that has no card for this document.
        let holds = |board: &&str| {
            let mut maps = self.maps.maps.iter();
            maps.any(|m| m.board == *board && m.items.iter().any(|i| i == rel))
        };
        let map = self.settings.map.as_deref().filter(holds);
        let map = map.map(|board| (board.to_owned(), self.index.title(board)));
        let map = map.as_ref().map(|(board, name)| (board.as_str(), name.as_str()));
        header::show(ctx, &Header { title: &title, map }, &mut self.open, actions)
    }

    /// Renders the entire user interface and applies collected actions at the end of the frame.
    pub fn ui(&mut self, ctx: &egui::Context) {
        set_lang(self.settings.lang);
        self.pictures.begin_frame(ctx);
        let (now, focused, close_requested) =
            ctx.input(|i| (i.time, i.focused, i.viewport().close_requested()));

        if let Some(prev) = self.last_focused
            && prev != focused
        {
            if !self.save_open() {
                self.retry_autosave(now);
            }
            if focused {
                self.rescan();
                self.pictures.refresh();
            }
        }
        self.last_focused = Some(focused);

        if close_requested {
            self.finish_stroke(now);
            let warned = std::mem::replace(&mut self.close_warned, true);
            if !self.save_open() {
                self.retry_autosave(now);
                if !warned {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }

        let mut actions = Vec::new();
        let hit = |m, k| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(m, k)));
        if self.dialog.is_none() && self.palette.is_none() {
            if !self.settings_open && hit(egui::Modifiers::NONE, egui::Key::F1) {
                self.toggle_help(now);
            }
            if !self.help && hit(egui::Modifiers::COMMAND, egui::Key::Comma) {
                if self.settings_open {
                    self.close_window();
                } else {
                    actions.push(Action::OpenSettings);
                }
            }
        }
        // Taken before anything is drawn, or the canvas behind the dialog would see it too.
        if (self.help || self.settings_open)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.close_window();
        }
        // These dialogs have no text box, so the canvas behind them would take a `Delete` as its own.
        if self.help || self.settings_open {
            ctx.input_mut(|i| {
                i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
            });
        }
        if self.dialog.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.close_dialog();
        }
        // The shortcuts would act on what lies behind the name dialog.
        if self.vault.is_some() && self.dialog.is_none() {
            if hit(CTRL_SHIFT, egui::Key::F) {
                self.toggle_palette(PaletteKind::Text, now);
            } else if hit(egui::Modifiers::COMMAND, egui::Key::P) {
                self.toggle_palette(PaletteKind::Files, now);
            }
            // Taken before the canvas is drawn, or it would drop its selection too.
            if self.palette.is_some()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.close_palette();
            }
            // The others would act on what lies behind the dialog.
            if self.palette.is_none() {
                let folder = self.open_rel_name().map_or("", folder_of).to_owned();
                // Shift variant FIRST, otherwise Ctrl+N catches Ctrl+Shift+N too.
                if hit(CTRL_SHIFT, egui::Key::N) {
                    actions.push(Action::Create(folder, EntryKind::Canvas));
                } else if hit(egui::Modifiers::COMMAND, egui::Key::N) {
                    actions.push(Action::Create(folder, EntryKind::Note));
                }
                if hit(egui::Modifiers::COMMAND, egui::Key::S) {
                    self.save_open();
                }
                if hit(egui::Modifiers::NONE, egui::Key::F2)
                    && let Some(rel) = self.open_rel_name()
                {
                    actions.push(Action::AskRename(rel.to_owned()));
                }
                if let OpenDoc::Note(view) = &mut self.open
                    && hit(egui::Modifiers::COMMAND, egui::Key::E)
                {
                    view.toggle_reading();
                }
            }
        }

        let mut clear_status = false;
        if let Some(msg) = &self.status {
            let margin = egui::Margin::symmetric(16, 8);
            let frame = egui::Frame::new().fill(theme::ACCENT_BG).inner_margin(margin);
            egui::TopBottomPanel::bottom("status").frame(frame).show(ctx, |ui| {
                // The button takes its room first, so a long message wraps beside it.
                egui::Sides::new().shrink_left().wrap().show(
                    ui,
                    |ui| ui.label(egui::RichText::new(msg).color(theme::ON_ACCENT_BG)),
                    |ui| clear_status = outlined_button(ui, t().close).clicked(),
                );
            });
        }
        if clear_status {
            self.status = None;
        }

        // Before every file is read, a tag seems to be gone, and a note could be looked for on the
        // wrong map.
        if !self.index.is_pending() {
            self.side.tag.take_if(|path| self.tags.iter().all(|g| g.path != *path));
            if let Some(rel) = self.reveal.take() {
                self.show_in_sidebar(&rel);
            }
        }

        let mut search = self.vault.is_some() && self.sidebar(ctx, &mut actions);
        if self.header(ctx, &mut actions) {
            self.toggle_help(now);
        }

        // The map reaches the edges; text keeps a margin.
        let page = match self.open {
            OpenDoc::Canvas(_) => egui::Frame::NONE,
            _ => egui::Frame::central_panel(&ctx.style()),
        };
        let page = page.fill(theme::BG);
        let center =
            egui::CentralPanel::default().frame(page).show(ctx, |ui| match &mut self.open {
                OpenDoc::None => search |= start::show(ui, self.vault.is_some(), &mut actions),
                OpenDoc::Note(view) => view.show(ui, &self.scan.entries, &mut actions),
                OpenDoc::Canvas(view) => {
                    view.show(ui, &self.index, &mut self.pictures, &mut actions);
                }
            });
        if let OpenDoc::Canvas(view) = &mut self.open {
            tools::show(ctx, center.response.rect, view, &mut actions);
        }
        self.map_area = center.response.rect;
        self.take_in_pictures(ctx);
        // After the panels: opening the search saves and reads the folder again.
        if search {
            self.toggle_palette(PaletteKind::Files, now);
        }

        if let Some(palette) = &mut self.palette
            && !palette.show(ctx, &self.scan.entries, &self.index, &mut actions)
        {
            self.close_palette();
        }

        if self.help && !help::show(ctx) {
            self.close_window();
        }

        if self.settings_open && !settings_window::show(ctx, &mut self.settings, &mut actions) {
            self.close_window();
        }

        if let Some(dialog) = &mut self.dialog {
            match dialog.show(ctx) {
                Answer::Open => {}
                Answer::Submit => self.submit_dialog(),
                Answer::Cancel => self.close_dialog(),
            }
        }

        // An action may replace the open document before the pen is lifted.
        if !actions.is_empty() {
            self.finish_stroke(now);
        }
        for action in actions {
            self.apply(action);
        }

        let due = match &mut self.open {
            OpenDoc::Note(view) => view.autosave.due(now),
            OpenDoc::Canvas(view) => view.autosave.due(now),
            OpenDoc::None => false,
        };
        if due && !self.save_open() {
            self.retry_autosave(now);
        }

        if let Some(vault) = &self.vault
            && self.index.is_pending()
        {
            if self.index.work(vault, 20) > 0 {
                self.maps = MapTree::build(&self.scan.entries, &self.index);
                self.tags = flat_tags(&tag_groups(&self.scan.entries, &self.index));
            }
            ctx.request_repaint();
        }

        ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// Applies a single deferred action.
    pub fn apply(&mut self, action: Action) {
        match action {
            Action::PickVault => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.apply(Action::OpenVault(path));
                }
            }
            Action::OpenVault(path) => {
                // Cleared first: saving may report a conflict copy the user has to see.
                self.status = None;
                if !self.save_open() {
                    return;
                }
                match Vault::open(&path) {
                    Ok(vault) => {
                        let Settings { folders_open, lang, .. } = self.settings;
                        let vault_path = Some(path);
                        self.settings = Settings {
                            vault: vault_path,
                            folders_open,
                            lang,
                            ..Default::default()
                        };
                        self.side = SideState::default();
                        self.pictures = Pictures::new(vault.root());
                        self.vault = Some(vault);
                        self.open = OpenDoc::None;
                        // A request from the old folder must not choose a map here.
                        self.reveal = None;
                        self.rescan();
                    }
                    Err(e) => {
                        self.vault = None;
                        self.open = OpenDoc::None;
                        self.scan = Scan::default();
                        self.index.sync(&[]);
                        self.status = Some(format!("{}: {e}", t().folder_open_failed));
                    }
                }
            }
            Action::Open(rel) => {
                self.open_rel(&rel);
            }
            Action::Create(folder, kind) => {
                let created = match &self.vault {
                    Some(vault) => vault.create(&folder, kind),
                    None => return,
                };
                match created {
                    Ok(rel) => {
                        self.rescan();
                        self.open_rel(&rel);
                        self.start_writing(&rel);
                    }
                    Err(e) => {
                        self.status = Some(format!("{}: {e}", t().file_create_failed));
                    }
                }
            }
            Action::CreateNamed(target) => self.create_named(&target),
            Action::AskFolder(parent) => self.ask(Ask::Folder(parent)),
            Action::AskRename(rel) => self.ask(Ask::Rename(rel)),
            Action::Delete(rel) => self.delete(&rel),
            Action::OpenSettings => {
                // A held eraser or a drag would go on behind the dialog.
                if let OpenDoc::Canvas(view) = &mut self.open {
                    view.end_held_gesture();
                }
                self.settings_open = true;
            }
            Action::CardsToNotes(cards) => self.cards_to_notes(&cards),
            Action::CreateOnMap(map) => self.create_on_map(&map),
            Action::PickPictures => self.pick_pictures(),
        }
    }

    /// The card goes on the map first, so the sidebar lists the new note under it.
    fn create_on_map(&mut self, map: &str) {
        self.open_rel(map);
        let (Some(vault), OpenDoc::Canvas(view)) = (&self.vault, &mut self.open) else {
            return;
        };
        // Another board stays open if the one before it could not be saved, or this one not read.
        if view.doc.rel != map {
            return;
        }
        match vault.create(folder_of(map), EntryKind::Note) {
            Ok(rel) => {
                view.add_note(&rel);
                self.rescan();
                // Leaving the map saves it.
                self.open_rel(&rel);
                self.start_writing(&rel);
            }
            Err(e) => self.status = Some(format!("{}: {e}", t().file_create_failed)),
        }
    }

    /// Points the sidebar at a document that has just been opened.
    fn show_in_sidebar(&mut self, rel: &str) {
        let map = self.maps.map_for(rel, self.settings.map.as_deref()).map(str::to_owned);
        self.settings.map = map;
        // The list of a tag would hide the notes of a map, or a note that does not carry the tag.
        let listed = |path: &String| {
            self.tags.iter().any(|g| g.path == *path && g.items.iter().any(|i| i == rel))
        };
        if is_board(rel) || !self.side.tag.as_ref().is_some_and(listed) {
            self.side.tag = None;
        }
        if self.side.tag.is_none() && self.maps.loose.iter().any(|l| l == rel) {
            self.side.loose_open = true;
        }
    }

    /// The file comes first: a card gives up its text only once a note holds it.
    fn cards_to_notes(&mut self, cards: &[ItemId]) {
        let (Some(vault), OpenDoc::Canvas(view)) = (&self.vault, &mut self.open) else {
            return;
        };
        let folder = folder_of(&view.doc.rel);
        let mut notes = Vec::new();
        for &id in cards {
            let Some(NodeContent::Text { text }) = view.canvas.node(id).map(|n| &n.content) else {
                continue;
            };
            let name = note_name(text);
            match vault.create_note(folder, name.as_deref().unwrap_or(t().unnamed_note), text) {
                Ok(rel) => notes.push((id, rel)),
                Err(e) => {
                    self.status = Some(format!("{}: {e}", t().file_create_failed));
                    break;
                }
            }
        }
        view.show_notes(notes);
        self.rescan();
    }

    /// A note that was just made is empty, so there is nothing to read yet.
    fn start_writing(&mut self, rel: &str) {
        if let OpenDoc::Note(view) = &mut self.open
            && view.doc.rel == rel
            && view.reading
        {
            view.toggle_reading();
        }
    }

    /// Creates the file a link asks for and opens it; an existing one is only opened.
    fn create_named(&mut self, target: &str) {
        let Some(vault) = &self.vault else {
            return;
        };
        let (folder, name) = match target.rsplit_once('/') {
            Some((wanted, name)) => {
                // Only listed folders, so a link can never lead out of the vault.
                // `fold_tr` makes ı and i equal, so the exact spelling goes first.
                let folders = &self.scan.folders;
                let found = folders
                    .iter()
                    .find(|f| *f == wanted)
                    .or_else(|| folders.iter().find(|f| fold_tr(f) == fold_tr(wanted)));
                let Some(folder) = found else {
                    self.status = Some(format!("{}: {wanted}", t().no_folder));
                    return;
                };
                (folder.as_str(), name)
            }
            None => (self.open_rel_name().map_or("", folder_of), target),
        };
        let name = match check_name(name) {
            Ok(name) => name,
            Err(RenameError::BadName(reason)) => {
                self.status = Some(reason.to_owned());
                return;
            }
            Err(e) => {
                self.status = Some(format!("{}: {e:?}", t().file_create_failed));
                return;
            }
        };
        let has_ext = is_board(&name) || name.to_ascii_lowercase().ends_with(".md");
        let name = if has_ext { name } else { format!("{name}.md") };
        let rel = join_rel(folder, &name);
        let made = match vault.create_empty(&rel) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => false,
            Err(e) => {
                self.status = Some(format!("{}: {e}", t().file_create_failed));
                return;
            }
        };
        self.rescan();
        self.open_rel(&rel);
        if made {
            self.start_writing(&rel);
        }
    }

    fn rescan(&mut self) {
        let Some(vault) = &self.vault else {
            self.scan = Scan::default();
            self.index.sync(&[]);
            return;
        };
        match vault.scan() {
            Ok(scan) => {
                self.index.sync(&scan.entries);
                self.scan = scan;
            }
            Err(e) => self.status = Some(format!("{}: {e}", t().scan_failed)),
        }
        self.maps = MapTree::build(&self.scan.entries, &self.index);
        self.tags = flat_tags(&tag_groups(&self.scan.entries, &self.index));
        // A link that had no target may have one now.
        if let OpenDoc::Note(view) = &mut self.open {
            view.forget_rendered();
        }
    }
}

fn message(e: &RenameError) -> String {
    match e {
        RenameError::BadName(reason) => (*reason).to_owned(),
        RenameError::Exists => t().file_exists.to_owned(),
        RenameError::Io(e) => format!("{}: {e}", t().failed),
    }
}

impl eframe::App for DungeonApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_open();
        eframe::set_value(storage, "settings", &self.settings);
    }
}

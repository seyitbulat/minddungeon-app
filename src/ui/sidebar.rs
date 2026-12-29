use crate::core::index::Index;
use crate::core::lang::t;
use crate::core::maps::MapTree;
use crate::core::tags::Tag;
use crate::core::vault::{EntryKind, Scan, folder_of, is_board};
use crate::ui::app::Action;
use crate::ui::icons::Icon;
use crate::ui::insert::is_pictures_folder;
use crate::ui::theme;
use crate::ui::widgets::{chip, row, section, section_button};
use eframe::egui::collapsing_header::CollapsingState;
use eframe::egui::{self, Id, RichText, vec2};

/// More tags than this are shown only on request, or they would push the rest out of sight.
const FEW_TAGS: usize = 12;

/// What the sidebar remembers until the program ends.
#[derive(Default)]
pub struct SideState {
    pub loose_open: bool,
    /// Path of the tag whose files are listed in place of the notes of the map.
    pub tag: Option<String>,
    pub all_tags: bool,
}

/// What the sidebar shows.
pub struct Lists<'a> {
    pub scan: &'a Scan,
    pub index: &'a Index,
    pub maps: &'a MapTree,
    pub tags: &'a [Tag],
    /// The open document.
    pub open: Option<&'a str>,
    /// The map whose notes are listed.
    pub map: Option<&'a str>,
}

impl Lists<'_> {
    /// New files go next to the open one.
    fn folder(&self) -> String {
        self.open.map_or("", folder_of).to_owned()
    }
}

pub fn show(
    ui: &mut egui::Ui,
    lists: &Lists,
    side: &mut SideState,
    folders_open: &mut bool,
    actions: &mut Vec<Action>,
) {
    ui.spacing_mut().item_spacing.y = 1.0;
    if title(ui, t().maps, None, Some(t().new_map)).1 {
        actions.push(Action::Create(lists.folder(), EntryKind::Canvas));
    }
    if lists.maps.maps.is_empty() {
        hint(ui, t().no_maps);
    }
    for map in &lists.maps.maps {
        file(ui, lists, &map.board, 0.0, actions);
    }
    let tag = side.tag.as_ref().and_then(|path| lists.tags.iter().find(|g| g.path == *path));
    let map = lists.maps.maps.iter().find(|m| Some(m.board.as_str()) == lists.map);
    if let Some(tag) = tag {
        ui.add_space(14.0);
        let name = t().notes_with.replace("{}", &tag.name);
        let r = section(ui, &name, None, theme::ACCENT);
        if section_button(ui, r.rect, Icon::Close, t().clear_tag, theme::MUTED) {
            side.tag = None;
        }
        for rel in &tag.items {
            file(ui, lists, rel, 0.0, actions);
        }
    } else if let Some(map) = map {
        let name = t().notes_in.replace("{}", &lists.index.title(&map.board));
        if title(ui, &name, None, Some(t().new_note)).1 {
            actions.push(Action::CreateOnMap(map.board.clone()));
        }
        if map.items.is_empty() {
            hint(ui, t().map_empty);
        }
        for rel in &map.items {
            file(ui, lists, rel, 0.0, actions);
        }
    } else if lists.maps.maps.is_empty() {
        if title(ui, t().notes, None, Some(t().new_note)).1 {
            actions.push(Action::Create(lists.folder(), EntryKind::Note));
        }
        for rel in &lists.maps.loose {
            file(ui, lists, rel, 0.0, actions);
        }
    }
    tags(ui, lists.tags, side);
    let (flip, plus) = title(ui, t().folders, Some(*folders_open), Some(t().new_folder));
    if flip {
        *folders_open = !*folders_open;
    }
    if plus {
        actions.push(Action::AskFolder(String::new()));
    }
    if *folders_open {
        folder(ui, lists, "", 0.0, actions);
    }
    if lists.maps.maps.is_empty() || lists.maps.loose.is_empty() {
        return;
    }
    if title(ui, t().loose, Some(side.loose_open), None).0 {
        side.loose_open = !side.loose_open;
    }
    if side.loose_open {
        for rel in &lists.maps.loose {
            file(ui, lists, rel, 0.0, actions);
        }
    }
}

/// Returns whether the title and whether its `+` was clicked.
fn title(ui: &mut egui::Ui, name: &str, open: Option<bool>, plus: Option<&str>) -> (bool, bool) {
    ui.add_space(if open.is_some() { 6.0 } else { 14.0 });
    let r = section(ui, name, open, theme::MUTED);
    let plus = plus.is_some_and(|p| section_button(ui, r.rect, Icon::Plus, p, theme::ACCENT));
    (r.clicked() && !plus, plus)
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.add(egui::Label::new(RichText::new(text).color(theme::MUTED).size(13.0)).wrap());
    });
}

fn tags(ui: &mut egui::Ui, tags: &[Tag], side: &mut SideState) {
    if tags.is_empty() {
        return;
    }
    title(ui, t().tags, None, None);
    let chosen = side.tag.as_ref().and_then(|path| tags.iter().position(|g| g.path == *path));
    let all = side.all_tags || tags.len() <= FEW_TAGS || chosen.is_some_and(|i| i >= FEW_TAGS);
    let shown = if all { tags.len() } else { FEW_TAGS };
    egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        ui.horizontal_wrapped(|ui| {
            for tag in &tags[..shown] {
                let on = side.tag.as_ref() == Some(&tag.path);
                if chip(ui, &format!("#{}", tag.name), on).clicked() {
                    side.tag = (!on).then(|| tag.path.clone());
                }
            }
            if !all && chip(ui, &format!("+{}", tags.len() - shown), false).clicked() {
                side.all_tags = true;
            }
        });
    });
}

/// Draws the contents of `parent`: subfolders first, then files.
fn folder(ui: &mut egui::Ui, lists: &Lists, parent: &str, indent: f32, actions: &mut Vec<Action>) {
    for sub in lists.scan.folders.iter().filter(|f| folder_of(f) == parent) {
        if is_pictures_folder(sub) && holds_only_pictures(lists, sub) {
            continue;
        }
        let name = sub.rsplit_once('/').map_or(sub.as_str(), |(_, n)| n);
        let id = Id::new(("folder", sub));
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
        let r = row(ui, Icon::Folder, name, false, indent);
        if r.clicked() {
            state.toggle(ui);
        }
        r.context_menu(|ui| {
            for (label, kind) in [(t().new_note, EntryKind::Note), (t().new_map, EntryKind::Canvas)]
            {
                if ui.button(label).clicked() {
                    actions.push(Action::Create(sub.clone(), kind));
                    ui.close();
                }
            }
            if ui.button(t().new_folder).clicked() {
                actions.push(Action::AskFolder(sub.clone()));
                ui.close();
            }
        });
        state.store(ui.ctx());
        if state.is_open() {
            folder(ui, lists, sub, indent + 16.0, actions);
        }
    }
    for entry in lists.scan.entries.iter().filter(|e| folder_of(&e.rel) == parent) {
        file(ui, lists, &entry.rel, indent, actions);
    }
}

/// Whether the folder has pictures of a map in it and no note or map. Its row would open to
/// nothing: pictures are seen on the maps.
fn holds_only_pictures(lists: &Lists, folder: &str) -> bool {
    let below = |rel: &str| rel.strip_prefix(folder).is_some_and(|r| r.starts_with('/'));
    let mut maps = lists.maps.maps.iter();
    maps.any(|m| lists.index.files(&m.board).iter().any(|file| below(file)))
        && !lists.scan.entries.iter().any(|e| below(&e.rel))
}

/// One file: a click opens it, a drag carries its path onto a map, a right click offers more.
fn file(ui: &mut egui::Ui, lists: &Lists, rel: &str, indent: f32, actions: &mut Vec<Action>) {
    let icon = if is_board(rel) { Icon::Map } else { Icon::Note };
    let r = row(ui, icon, &lists.index.title(rel), lists.open == Some(rel), indent);
    r.dnd_set_drag_payload(rel.to_owned());
    if r.clicked() {
        actions.push(Action::Open(rel.to_owned()));
    }
    r.context_menu(|ui| {
        if ui.button(t().rename).clicked() {
            actions.push(Action::AskRename(rel.to_owned()));
            ui.close();
        }
        if ui.button(t().trash).clicked() {
            actions.push(Action::Delete(rel.to_owned()));
            ui.close();
        }
    });
}

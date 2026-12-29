//! The bar over the open document: what it is, whether it is saved, and what can be done with it.
use crate::core::lang::t;
use crate::ui::app::{Action, OpenDoc};
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::widgets::{icon_button, link_button, segments, title_button};
use eframe::egui::{self, Align, Button, Frame, Label, Layout, Margin, RichText, Ui};

pub struct Header<'a> {
    pub title: &'a str,
    /// The map to go back to from a note, with its name.
    pub map: Option<(&'a str, &'a str)>,
}

/// Returns whether the list of shortcuts was asked for.
pub fn show(ctx: &egui::Context, h: &Header, doc: &mut OpenDoc, actions: &mut Vec<Action>) -> bool {
    let frame = Frame::new().fill(theme::PANEL).inner_margin(Margin::symmetric(16, 0));
    let panel = egui::TopBottomPanel::top("header").exact_height(56.0).frame(frame);
    let shown = panel.show(ctx, |ui| {
        // From the right, so a long title gets what is left and not the other way round.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let help = ui.add(Button::new("?").min_size([32.0, 32.0].into()));
            let help = help.on_hover_text(t().help).clicked();
            let (icon, rel, saved) = match doc {
                OpenDoc::None => return help,
                OpenDoc::Note(view) => {
                    let choice = segments(ui, [t().write, t().read], usize::from(view.reading));
                    if choice != usize::from(view.reading) {
                        view.toggle_reading();
                    }
                    if let Some((map, name)) = h.map {
                        let text = t().back_to_map.replace("{}", &short(name));
                        // Where the words do not fit next to the title, the icon has to do.
                        let r = if ui.available_width() > 600.0 {
                            link_button(ui, Icon::Map, &text)
                        } else {
                            icon_button(ui, Icon::Map, &text, 36.0, theme::ACCENT)
                        };
                        if r.clicked() {
                            actions.push(Action::Open(map.to_owned()));
                        }
                    }
                    (Icon::Note, view.doc.rel.clone(), !view.doc.is_dirty())
                }
                OpenDoc::Canvas(view) => {
                    map_buttons(ui, view);
                    (Icon::Map, view.doc.rel.clone(), view.is_saved())
                }
            };
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let state = if saved { t().saved } else { t().unsaved };
                let room = ui.available_width() - 110.0;
                if title_button(ui, icon, h.title, t().rename, room).clicked() {
                    actions.push(Action::AskRename(rel));
                }
                let state = RichText::new(state).size(13.0).color(theme::MUTED);
                ui.add(Label::new(state).truncate().selectable(false));
            });
            help
        })
    });
    shown.inner.inner
}

/// A long name would take the room of the title.
fn short(name: &str) -> String {
    const MOST: usize = 24;
    if name.chars().count() <= MOST {
        return name.to_owned();
    }
    let start: String = name.chars().take(MOST - 1).collect();
    format!("{}…", start.trim_end())
}

fn map_buttons(ui: &mut Ui, view: &mut crate::ui::canvas_view::CanvasView) {
    let now = ui.input(|i| i.time);
    let percent = (view.camera.zoom * 100.0).round();
    if icon_button(ui, Icon::Plus, t().closer, 32.0, theme::TEXT).clicked() {
        view.camera.step_zoom(true);
    }
    let text = RichText::new(t().percent.replace("{}", &percent.to_string())).size(13.0);
    let reset = ui.add(Button::new(text).frame(false).min_size([48.0, 32.0].into()));
    if reset.on_hover_text(t().real_size).clicked() {
        view.camera.zoom = 1.0;
    }
    if icon_button(ui, Icon::Minus, t().farther, 32.0, theme::TEXT).clicked() {
        view.camera.step_zoom(false);
    }
    ui.add_space(8.0);
    for (icon, name, able, redo) in [
        (Icon::Redo, t().redo, view.can_redo(), true),
        (Icon::Undo, t().undo, view.can_undo(), false),
    ] {
        let clicked = ui
            .add_enabled_ui(able, |ui| icon_button(ui, icon, name, 36.0, theme::TEXT).clicked())
            .inner;
        if clicked && redo {
            view.redo(now);
        } else if clicked {
            view.undo(now);
        }
    }
}

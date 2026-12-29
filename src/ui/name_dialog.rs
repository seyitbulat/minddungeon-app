use crate::core::canvas::Ink;
use crate::core::lang::t;
use crate::core::vault::stem_of;
use crate::ui::widgets::small_button;
use crate::ui::{dialog, theme};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{self, Align, Id, Key, Layout, Modifiers, TextEdit, vec2};

/// What the name is for.
pub enum Ask {
    /// A new name for this file.
    Rename(String),
    /// A folder to make inside this one.
    Folder(String),
}

/// The dialog that asks for a name.
pub struct NameDialog {
    pub ask: Ask,
    pub name: String,
    pub error: Option<String>,
    /// First frame.
    fresh: bool,
}

/// What the user did with the dialog in this frame.
pub enum Answer {
    Open,
    Submit,
    Cancel,
}

impl NameDialog {
    pub fn new(ask: Ask) -> Self {
        let name = match &ask {
            Ask::Rename(rel) => stem_of(rel).to_owned(),
            Ask::Folder(_) => String::new(),
        };
        Self { ask, name, error: None, fresh: true }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Answer {
        let id = Id::new("name_dialog_text");
        if std::mem::take(&mut self.fresh) {
            // The old name is selected, so typing replaces it.
            let mut state = TextEditState::load(ctx, id).unwrap_or_default();
            let all = CCursorRange::two(CCursor::new(0), CCursor::new(self.name.chars().count()));
            state.cursor.set_char_range(Some(all));
            state.clear_undoer();
            state.store(ctx, id);
        }
        let mut submit = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let title = match self.ask {
            Ask::Rename(_) => t().new_name,
            Ask::Folder(_) => t().folder_name,
        };
        let mut cancel = false;
        let close = dialog::show(ctx, "name_dialog", title, 380.0, |ui| {
            let r = ui.add(
                TextEdit::singleline(&mut self.name)
                    .id(id)
                    .margin(vec2(12.0, 9.0))
                    .desired_width(f32::INFINITY),
            );
            r.request_focus();
            if r.changed() {
                self.error = None;
            }
            if let Some(error) = &self.error {
                ui.colored_label(theme::ink_color(Ink::Red), error);
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                submit |= small_button(ui, t().ok, true).clicked();
                cancel = small_button(ui, t().cancel, false).clicked();
            });
        });
        if submit {
            Answer::Submit
        } else if cancel || close {
            Answer::Cancel
        } else {
            Answer::Open
        }
    }
}

//! What floats over the map: the tools at the bottom and the actions of the selected cards.
use crate::core::canvas::Ink;
use crate::core::lang::t;
use crate::ui::app::Action;
use crate::ui::canvas_view::{CanvasView, Tool};
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::widgets::{ink_button, small_button, tool_button, width_button};
use eframe::egui::{self, Align2, Area, Context, Frame, Id, Margin, Pos2, Rect, Stroke, vec2};

const INKS: [Ink; 5] = [Ink::White, Ink::Red, Ink::Yellow, Ink::Green, Ink::Blue];
const WIDTHS: [f32; 3] = [2.0, 4.0, 10.0];
/// Between the tools and the lower edge of the map.
const EDGE: f32 = 20.0;
const TOOLS_HEIGHT: f32 = 72.0;

fn floating(radius: u8, margin: Margin) -> Frame {
    Frame::new()
        .fill(theme::RAISED)
        .stroke(Stroke::new(1.0, theme::LINE_STRONG))
        .corner_radius(radius)
        .inner_margin(margin)
        .shadow(theme::shadow())
}

/// Draws everything that floats over the map, which fills `map`.
pub fn show(ctx: &Context, map: Rect, view: &mut CanvasView, actions: &mut Vec<Action>) {
    card_actions(ctx, map, view, actions);
    let below = map.center_bottom() - vec2(0.0, EDGE);
    let tools = Area::new(Id::new("tools")).pivot(Align2::CENTER_BOTTOM).fixed_pos(below);
    tools.constrain_to(map).show(ctx, |ui| {
        floating(14, Margin::same(6)).show(ui, |ui| {
            let width = ((map.width() - 64.0) / 6.0 - 4.0).clamp(36.0, 72.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                for (tool, icon, name) in [
                    (Tool::Pen, Icon::Pen, t().pen),
                    (Tool::Eraser, Icon::Eraser, t().eraser),
                    (Tool::Text, Icon::Text, t().text),
                    (Tool::Select, Icon::Select, t().select),
                    (Tool::Arrow, Icon::Arrow, t().arrow),
                ] {
                    if tool_button(ui, icon, name, view.tool == tool, width).clicked() {
                        view.tool = tool;
                    }
                }
                let (line, _) = ui.allocate_exact_size(vec2(1.0, 44.0), egui::Sense::hover());
                ui.painter().rect_filled(line, 0.0, theme::LINE_STRONG);
                if tool_button(ui, Icon::Picture, t().picture, false, width).clicked() {
                    actions.push(Action::PickPictures);
                }
            });
        });
    });
    if view.tool != Tool::Pen {
        return;
    }
    let above = below - vec2(0.0, TOOLS_HEIGHT + 8.0);
    let pens = Area::new(Id::new("pens")).pivot(Align2::CENTER_BOTTOM).fixed_pos(above);
    pens.constrain_to(map).show(ctx, |ui| {
        floating(10, Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                let names = [t().white, t().red, t().yellow, t().green, t().blue];
                for (ink, name) in INKS.into_iter().zip(names) {
                    if ink_button(ui, theme::ink_color(ink), name, view.ink == ink).clicked() {
                        view.ink = ink;
                    }
                }
                ui.add_space(4.0);
                let (line, _) = ui.allocate_exact_size(vec2(1.0, 24.0), egui::Sense::hover());
                ui.painter().rect_filled(line, 0.0, theme::LINE_STRONG);
                ui.add_space(4.0);
                for (width, name) in WIDTHS.into_iter().zip([t().thin, t().medium, t().thick]) {
                    let on = (view.width - width).abs() < 0.01;
                    if width_button(ui, width, name, on).clicked() {
                        view.width = width;
                    }
                }
            });
        });
    });
}

/// The buttons under the selected items, or under the text that is being written.
fn card_actions(ctx: &Context, map: Rect, view: &mut CanvasView, actions: &mut Vec<Action>) {
    let cards = view.written_cards();
    let Some(items) = view.items_with_actions(map) else { return };
    const HEIGHT: f32 = 44.0;
    // Under the items, or over them where the tools or the edge leave no room.
    let floor = map.bottom() - EDGE - TOOLS_HEIGHT - 8.0;
    let y = if items.bottom() + 12.0 + HEIGHT <= floor {
        items.bottom() + 12.0
    } else {
        (items.top() - 12.0 - HEIGHT).clamp(map.top() + 8.0, (floor - HEIGHT).max(map.top() + 8.0))
    };
    let at = Pos2::new(items.left().min(map.right() - 8.0).max(map.left() + 8.0), y);
    let area = Area::new(Id::new("card_actions")).fixed_pos(at).constrain_to(map);
    area.show(ctx, |ui| {
        floating(10, Margin::same(4)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                if !cards.is_empty() && small_button(ui, t().to_note, true).clicked() {
                    actions.push(Action::CardsToNotes(cards));
                }
                if !view.selection.is_empty() && small_button(ui, t().delete, false).clicked() {
                    view.delete_selection(ui.input(|i| i.time));
                }
            });
        });
    });
}

//! The frame that every window over the document shares.
use crate::core::lang::t;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::widgets::icon_button;
use eframe::egui::{
    Align, Context, Frame, Id, Layout, Margin, Modal, RichText, Stroke, Ui, Vec2, vec2,
};

/// Draws a window with a title and a `×`. Returns whether it is to be closed.
pub fn show(ctx: &Context, id: &str, title: &str, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let mut close = false;
    let modal = Modal::new(Id::new(id)).frame(frame()).show(ctx, |ui| {
        ui.set_width(room(ctx, vec2(width, 0.0)).x);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(20.0).family(theme::bold()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = icon_button(ui, Icon::Close, t().close, 32.0, theme::MUTED).clicked();
            });
        });
        ui.add_space(12.0);
        add(ui);
    });
    close || modal.should_close()
}

/// The part of `wanted` that a window can have. With large text in a small program window the
/// frame would reach over the edges.
pub fn room(ctx: &Context, wanted: Vec2) -> Vec2 {
    let most = ctx.content_rect().size() - vec2(64.0, 80.0);
    wanted.min(most).max(Vec2::splat(1.0))
}

pub fn frame() -> Frame {
    Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE_STRONG))
        .corner_radius(12)
        .inner_margin(Margin::same(20))
        .shadow(theme::shadow())
}

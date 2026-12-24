//! 卡片容器：卡片底色 + 分隔描边 + 圆角 10 + 内边距 16（plan.md §6 尺寸）。

use crate::ui::theme::{Palette, CARD_PADDING, CARD_RADIUS};
use eframe::egui;
use egui::{CornerRadius, Frame, InnerResponse, Margin, Stroke, Ui};

pub fn card<R>(
    ui: &mut Ui,
    palette: &Palette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let frame = Frame::NONE
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.divider))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(CARD_PADDING as i8));
    frame.show(ui, add_contents)
}

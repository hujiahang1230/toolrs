//! 卡片容器：半透明玻璃底色 + 细高光描边 + 圆角 10 + 内边距 16。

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
        .stroke(Stroke::new(1.0, palette.glass_stroke))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(CARD_PADDING as i8));
    frame.show(ui, add_contents)
}

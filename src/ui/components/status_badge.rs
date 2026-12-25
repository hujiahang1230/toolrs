//! 状态徽标（plan-2 §8）：语义色小标签，颜色取自主题 Token，禁止页面硬编码。

use crate::ui::theme::{Palette, RADIUS_SMALL};
use eframe::egui;
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Success,
    Warning,
    Danger,
    Info,
    Neutral,
}

pub fn status_badge(ui: &mut Ui, palette: &Palette, kind: BadgeKind, text: &str) {
    let color = match kind {
        BadgeKind::Success => palette.success,
        BadgeKind::Warning => palette.warning,
        BadgeKind::Danger => palette.danger,
        BadgeKind::Info => palette.info,
        BadgeKind::Neutral => palette.text_secondary,
    };
    let frame = Frame::NONE
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(RADIUS_SMALL + 2))
        .inner_margin(Margin::symmetric(8, 2));
    frame.show(ui, |ui| {
        ui.label(RichText::new(text).color(color).small().strong());
    });
}

//! 指标卡（plan-2 §8）：标签 + 大数值 + 说明 + 可选进度条，Dashboard/性能页共用。

use crate::ui::components::card::card;
use crate::ui::theme::{Palette, SPACE_1, SPACE_2};
use eframe::egui;
use egui::{Color32, RichText, Ui};

pub fn metric_card(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    value: &str,
    sub: &str,
    fraction: Option<f32>,
    color: Color32,
) {
    card(ui, palette, |ui| {
        ui.label(RichText::new(label).small().color(palette.text_secondary));
        ui.add_space(SPACE_1);
        ui.label(RichText::new(value).strong().size(20.0).color(color));
        if !sub.is_empty() {
            ui.add_space(SPACE_1);
            ui.label(RichText::new(sub).small().color(palette.text_secondary));
        }
        if let Some(f) = fraction {
            ui.add_space(SPACE_2);
            ui.add(
                egui::ProgressBar::new(f.clamp(0.0, 1.0)).desired_width(ui.available_width()),
            );
        }
    });
}

//! 空状态：居中的图标（egui-icons 字体字符）+ 提示文字；可选操作按钮由页面自行添加。

use eframe::egui;
use egui::{Align, RichText, Ui};

pub fn empty_state(ui: &mut Ui, icon: &str, message: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(28.0);
        ui.label(RichText::new(icon).size(36.0));
        ui.add_space(8.0);
        ui.label(
            RichText::new(message)
                .color(ui.visuals().weak_text_color.unwrap_or(egui::Color32::GRAY)),
        );
        ui.add_space(28.0);
    });
    let _ = Align::Center; // 居中排版由 vertical_centered 提供
}

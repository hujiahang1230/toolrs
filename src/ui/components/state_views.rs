//! 加载 / 错误状态视图（plan-2 §8）：统一空数据之外的两种页面状态。

use crate::ui::components::card::card;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::theme::Palette;
use eframe::egui;
use egui::{Button, RichText, Ui};

/// 加载中占位（短暂等待提示；长任务使用任务中心进度而非本视图）
pub fn loading_state(ui: &mut Ui, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(20.0);
        ui.label(text);
        ui.add_space(20.0);
    });
}

/// 错误状态卡片：标题 + 详情 + 重试按钮；返回 true 表示点击了重试
pub fn error_state(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    detail: &str,
    retry_label: &str,
) -> bool {
    let mut retry = false;
    card(ui, palette, |ui| {
        ui.label(RichText::new(title).strong().color(palette.danger));
        if !detail.is_empty() {
            ui.add_space(4.0);
            ui.label(detail);
        }
        ui.add_space(8.0);
        if ui
            .add(
                Button::new(RichText::new(retry_label).color(palette.on_accent))
                    .fill(palette.accent),
            )
            .with_mouse()
            .clicked()
        {
            retry = true;
        }
    });
    retry
}

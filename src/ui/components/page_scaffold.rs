//! 页面外壳（plan.md §7）：统一页面标题、说明与内容区边距。
//! 内容全宽（含表格占满剩余高度），边距 24 交由 shell 的中央面板 Frame 提供。

use eframe::egui;
use egui::{RichText, Ui};

pub fn page_scaffold<R>(
    ui: &mut Ui,
    title: &str,
    description: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.heading(title);
    if !description.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new(description)
                .color(ui.visuals().weak_text_color.unwrap_or(egui::Color32::GRAY)),
        );
    }
    ui.add_space(12.0);
    add_contents(ui)
}

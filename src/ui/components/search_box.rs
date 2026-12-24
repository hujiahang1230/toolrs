//! 过滤搜索框（纯内存字符串过滤，不影响数据源）。

use eframe::egui;
use egui::{RichText, Ui};

/// 渲染搜索输入框；宽度 min(260, 可用宽)，提示文字带放大镜
pub fn search_box(ui: &mut Ui, query: &mut String, hint: &str) -> bool {
    let width = (ui.available_width() * 0.4).clamp(160.0, 280.0);
    let resp = ui.add(
        egui::TextEdit::singleline(query)
            .hint_text(RichText::new(format!("🔍 {hint}")).italics())
            .desired_width(width),
    );
    resp.changed()
}

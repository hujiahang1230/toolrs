//! 页面外壳（plan.md §7）：统一页面标题、说明与内容区边距。
//! 内容全宽（含表格占满剩余高度），边距 24 交由 shell 的中央面板 Frame 提供。

use crate::ui::components::mouse::{queue_status, MouseResponseExt};
use eframe::egui::{self, RichText, Sense, Ui};

pub fn page_scaffold<R>(
    ui: &mut Ui,
    title: &str,
    description: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let title_response =
        ui.add(egui::Label::new(RichText::new(title).heading()).sense(Sense::click()));
    let title_response = title_response
        .with_mouse()
        .on_hover_text("右键或双击复制页面名称");
    let mut copy_title = title_response.double_clicked();
    title_response.context_menu(|ui| {
        if ui.button("复制页面名称").with_mouse().clicked() {
            copy_title = true;
            ui.close();
        }
    });
    if copy_title {
        let message = match crate::platform::windows::clipboard::set_text(title) {
            Ok(()) => format!("已复制页面名称：{title}"),
            Err(error) => format!("复制页面名称失败：{error}"),
        };
        queue_status(ui.ctx(), message);
    }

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

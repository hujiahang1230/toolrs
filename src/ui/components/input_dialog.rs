//! 输入对话框（自旧 `gui::dialog::input_dialog` 模态迁移）：
//! 多字段表单（名称/值、账户名/密码等），Enter 提交、Esc 取消。
//! 单字段为退化情形；窗口默认聚焦首个文本框。

use crate::ui::components::mouse::MouseResponseExt;
use eframe::egui;
use egui::{RichText, TextEdit, Ui, Vec2, Window};

pub use crate::app_state::dialog::InputDialogState;

/// 绘制输入对话框；返回全部字段值表示用户确认，Esc/取消返回 None 并关闭。
pub fn show_input_dialog(ctx: &egui::Context, state: &mut InputDialogState) -> Option<Vec<String>> {
    if !state.open {
        return None;
    }
    let mut submitted = false;
    let mut cancelled = false;
    Window::new(&state.title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            let mut first_focus = true;
            for (index, (name, value)) in state.fields.iter_mut().enumerate() {
                ui.label(name.as_str());
                let mut edit = TextEdit::singleline(value).desired_width(360.0);
                if state.mask_fields.get(index).copied().unwrap_or(false) {
                    edit = edit.password(true);
                }
                let resp = ui.add(edit);
                if first_focus {
                    resp.request_focus();
                    first_focus = false;
                }
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("取消").with_mouse().clicked() {
                    cancelled = true;
                }
                if ui
                    .button(RichText::new("确定").strong())
                    .with_mouse()
                    .clicked()
                {
                    submitted = true;
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submitted = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancelled = true;
            }
        });
    if submitted || cancelled {
        state.open = false;
    }
    if submitted {
        Some(state.values())
    } else {
        None
    }
}

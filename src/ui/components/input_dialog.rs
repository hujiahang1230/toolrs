//! 输入对话框（自旧 `gui::dialog::input_dialog` 模态迁移）：
//! 多字段表单（名称/值、账户名/密码等），Enter 提交、Esc 取消。
//! 单字段为退化情形；窗口默认聚焦首个文本框。

use eframe::egui;
use egui::{RichText, TextEdit, Ui, Vec2, Window};

pub struct InputDialogState {
    pub open: bool,
    pub title: String,
    pub fields: Vec<(String, String)>, // (字段名, 当前值)
    pub mask_password: bool,
}

impl Default for InputDialogState {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            fields: Vec::new(),
            mask_password: false,
        }
    }
}

impl InputDialogState {
    pub fn open_with(
        &mut self,
        title: impl Into<String>,
        fields: &[(&str, &str)],
        mask_password: bool,
    ) {
        self.title = title.into();
        self.fields = fields
            .iter()
            .map(|(name, val)| (name.to_string(), val.to_string()))
            .collect();
        self.mask_password = mask_password;
        self.open = true;
    }

    /// 提交后的全部字段值（按定义顺序）
    pub fn values(&self) -> Vec<String> {
        self.fields.iter().map(|(_, v)| v.clone()).collect()
    }
}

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
            for (name, value) in state.fields.iter_mut() {
                ui.label(name.as_str());
                let mut edit = TextEdit::singleline(value).desired_width(360.0);
                if state.mask_password {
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
                if ui.button("取消").clicked() {
                    cancelled = true;
                }
                if ui.button(RichText::new("确定").strong()).clicked() {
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

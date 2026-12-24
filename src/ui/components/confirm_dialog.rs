//! 确认对话框：显示操作名、影响说明、风险等级；Esc 或取消按钮关闭。

use crate::core::events::OperationRequest;
use eframe::egui;
use egui::{Button, RichText, Vec2, Window};

#[derive(Debug, Clone)]
pub struct ConfirmRequest {
    pub request: OperationRequest,
    pub detail: String,
}

pub enum ConfirmAction {
    Confirm,
    Cancel,
}

pub fn show_confirm_dialog(ctx: &egui::Context, req: &ConfirmRequest) -> Option<ConfirmAction> {
    let mut action: Option<ConfirmAction> = None;
    let risk_text = match req.request.risk {
        crate::core::events::OperationRisk::Destructive => "破坏性操作",
        crate::core::events::OperationRisk::SystemCritical => "系统关键操作",
        crate::core::events::OperationRisk::Reversible => "可逆操作",
        crate::core::events::OperationRisk::ReadOnly => "只读操作",
    };
    Window::new("请确认")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.set_max_width(560.0);
            ui.label(RichText::new(&req.request.title).strong().size(16.0));
            ui.add_space(4.0);
            ui.label(format!("影响说明：{}", req.request.description));
            ui.label(format!("风险级别：{risk_text}"));
            if !req.detail.is_empty() {
                ui.add_space(4.0);
                ui.label(&req.detail);
            }
            if req.request.requires_admin {
                ui.add_space(4.0);
                ui.label("此操作需要管理员权限；未提升时将提示以 UAC 重启。");
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::new("取消").min_size(Vec2::new(96.0, 0.0)))
                    .clicked()
                {
                    action = Some(ConfirmAction::Cancel);
                }
                let confirm_btn = Button::new(RichText::new("确认").color(egui::Color32::WHITE))
                    .fill(egui::Color32::from_rgb(0xC4, 0x2B, 0x1C))
                    .min_size(Vec2::new(96.0, 0.0));
                if ui.add(confirm_btn).clicked() {
                    action = Some(ConfirmAction::Confirm);
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                action = Some(ConfirmAction::Cancel);
            }
        });
    action
}

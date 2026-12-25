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

pub fn show_confirm_dialog(
    ctx: &egui::Context,
    req: &ConfirmRequest,
    palette: &crate::ui::theme::Palette,
) -> Option<ConfirmAction> {
    let mut action: Option<ConfirmAction> = None;
    let risk = req.request.risk;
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
            ui.horizontal(|ui| {
                ui.label("风险级别：");
                let (kind, text) = match risk {
                    crate::core::events::OperationRisk::ReadOnly => (
                        crate::ui::components::status_badge::BadgeKind::Info,
                        format!("L0 · {}", risk.label()),
                    ),
                    crate::core::events::OperationRisk::Reversible => (
                        crate::ui::components::status_badge::BadgeKind::Success,
                        format!("L1 · {}", risk.label()),
                    ),
                    crate::core::events::OperationRisk::Destructive => (
                        crate::ui::components::status_badge::BadgeKind::Warning,
                        format!("L2 · {}", risk.label()),
                    ),
                    crate::core::events::OperationRisk::SystemCritical => (
                        crate::ui::components::status_badge::BadgeKind::Danger,
                        format!("L3 · {}", risk.label()),
                    ),
                };
                crate::ui::components::status_badge::status_badge(ui, palette, kind, &text);
            });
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
                let fill = if risk.needs_strong_confirm() {
                    palette.danger
                } else {
                    palette.accent
                };
                let confirm_btn = Button::new(RichText::new("确认").color(egui::Color32::WHITE))
                    .fill(fill)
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

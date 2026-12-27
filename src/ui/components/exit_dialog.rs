//! 退出确认：使用居中模态卡片，避免默认 Window 的标题栏和固定尺寸造成突兀感。

use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::theme::{Palette, RADIUS_LARGE, SPACE_1, SPACE_2, SPACE_5};
use eframe::egui;
use egui::{Button, Color32, CornerRadius, Frame, Margin, RichText, Shadow, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitAction {
    Cancel,
    Confirm,
}

/// 显示退出确认卡片；返回用户选择，未选择时返回 `None`。
/// 保留无参兼容入口，实际应用使用下面的详情版本。
pub fn show_exit_dialog(ctx: &egui::Context, palette: &Palette) -> Option<ExitAction> {
    show_exit_dialog_with_details(
        ctx,
        palette,
        "有后台任务、性能采样或定时关机正在进行中。",
        "退出将取消它们；偏好设置会先保存。确定退出吗？",
        None,
    )
}

/// 详情版本：忙原因、保存说明和保存错误都来自真实状态，不固定文案。
pub fn show_exit_dialog_with_details(
    ctx: &egui::Context,
    palette: &Palette,
    busy_reason: &str,
    save_note: &str,
    error: Option<&str>,
) -> Option<ExitAction> {
    let mut action = None;
    let button_size = Vec2::new(112.0, 36.0);
    let frame = Frame::NONE
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0, palette.divider))
        .corner_radius(CornerRadius::same(RADIUS_LARGE))
        .inner_margin(Margin::same(20))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(80),
        });

    let response = egui::Modal::new(egui::Id::new("toolrs_exit_confirmation"))
        .backdrop_color(Color32::from_black_alpha(110))
        .frame(frame)
        .show(ctx, |ui| {
            // Modal 的 Area 默认使用较大的可用区域；把内容宽度显式限定后，
            // Frame 会按照实际文字和按钮高度收缩，而不是保留大片空白。
            let content_width = ui.available_width().min(360.0);
            ui.set_width(content_width);

            ui.label(
                RichText::new("退出 ToolRS？")
                    .strong()
                    .size(18.0)
                    .color(palette.text_primary),
            );
            ui.add_space(SPACE_2);
            ui.label(RichText::new(busy_reason).color(palette.text_secondary));
            ui.add_space(SPACE_1);
            ui.label(RichText::new(save_note).color(palette.text_secondary));
            if let Some(message) = error {
                ui.add_space(SPACE_1);
                ui.label(RichText::new(message).color(palette.danger));
            }
            ui.add_space(SPACE_5);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::new("继续使用").min_size(button_size))
                    .with_mouse()
                    .clicked()
                {
                    action = Some(ExitAction::Cancel);
                }
                let confirm_button =
                    Button::new(RichText::new("退出程序").strong().color(palette.on_accent))
                        .fill(palette.accent)
                        .min_size(button_size);
                if ui.add(confirm_button).with_mouse().clicked() {
                    action = Some(ExitAction::Confirm);
                }
            });
        });

    // 与其他确认框一致：Esc 或点击遮罩都不退出，只关闭询问。
    if action.is_none() && response.should_close() {
        action = Some(ExitAction::Cancel);
    }
    action
}

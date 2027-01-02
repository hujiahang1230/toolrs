//! 底部状态栏：状态消息、后台任务、定时关机倒计时、权限与版本。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use eframe::egui::{RichText, Ui};

pub fn show_footer(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.label(&state.global_ui.status_message);

        let running: Vec<_> = state
            .tasks
            .snapshot()
            .into_iter()
            .filter(|r| r.is_running())
            .collect();
        ui.separator();
        let task_label = if running.is_empty() {
            "任务中心".to_string()
        } else {
            let stage: String = running[0].stage.chars().take(24).collect();
            format!("后台任务 {} 个：{stage}…（点击查看）", running.len())
        };
        if ui
            .button(task_label)
            .with_mouse()
            .on_hover_text("打开或关闭任务中心")
            .clicked()
        {
            let opening = !state.task_ui.show_task_center;
            state.task_ui.toggle_task_center();
            state.set_status(if opening {
                "已打开任务中心"
            } else {
                "已关闭任务中心"
            });
        }

        if state.shutdown_plan.is_some() || state.shutdown_deferred_plan.is_some() {
            ui.separator();
            ui.label(RichText::new(state.shutdown_countdown_text()).strong());
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(format!("v{}", env!("CARGO_PKG_VERSION")));
            ui.separator();
            ui.label(if state.is_elevated() {
                "管理员"
            } else {
                "标准权限"
            });
        });
    });
}

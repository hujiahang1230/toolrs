//! 底部状态栏：状态消息、后台任务、定时关机倒计时、权限与版本。

use crate::app_state::AppState;
use eframe::egui::{RichText, Ui};

pub fn show_footer(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.label(&state.status_message);

        let running: Vec<_> = state
            .tasks
            .snapshot()
            .into_iter()
            .filter(|r| r.is_running())
            .collect();
        if !running.is_empty() {
            let first = &running[0];
            ui.separator();
            ui.label(format!("后台任务 {} 个：{}…", running.len(), first.stage));
        }

        if state.shutdown_plan.is_some() {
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

//! 定时关机页：倒计时排程（关机/重启），1 秒 tick，结果明确回执。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{card::card, page_scaffold::page_scaffold};
use crate::ui::theme::Palette;
use eframe::egui::{RichText, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "定时关机",
        "排程在本进程内存中自计时；会启用 SeShutdownPrivilege；取消即终止本次排期。关机使用 EWX_SHUTDOWN，停在可安全断电状态，不保证实际切断电源。",
        |ui| {
            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut state.shutdown_reboot, "重启（不勾选则关机）");
                    ui.checkbox(&mut state.shutdown_force, "强制结束应用 (EWX_FORCE)");
                });
                ui.horizontal(|ui| {
                    ui.label("倒计时（分钟，1–1440）：");
                    ui.add(TextEdit::singleline(&mut state.shutdown_minutes).desired_width(110.0));
                });
                ui.label(RichText::new("⚠ 强制结束会跳过应用的未保存确认，可能丢失数据；不勾选时使用 EWX_FORCEIFHUNG 等待无响应程序先行关闭。若有后台任务在运行，排程前会先确认并取消它们。").italics());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("开始倒计时").with_mouse().clicked() {
                        state.start_shutdown_plan();
                    }
                    if ui.button("取消").with_mouse().clicked() {
                        state.cancel_shutdown_plan();
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new(state.shutdown_countdown_text()).strong());
            });
        },
    );
}

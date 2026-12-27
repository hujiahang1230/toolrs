//! 顶部栏：页面标题、主题切换与提权入口。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::core::settings::ThemeMode;
use crate::ui::components::mouse::MouseResponseExt;
use eframe::egui::{self, ComboBox, RichText, Ui};

pub fn show_header(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(state.navigation.current_page.label()).strong().size(18.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if state.is_elevated() {
                ui.label(RichText::new("管理员权限").strong());
            } else if ui
                .button("以管理员运行…")
                .on_hover_text("以管理员身份重启 ToolRS")
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                state.request_confirm(
                    OperationRequest::new(
                        "提权重启",
                        "将以管理员权限重启 ToolRS（UAC 将弹出确认）。重启后当前未保存的页面数据会丢失。",
                        OperationRisk::SystemCritical,
                        true,
                    ),
                    "用于需要管理员权限的操作（服务启停、Hosts 保存、注册表写入等）。",
                    PendingAction::RestartElevated,
                );
            }
            ui.label("主题：");
            let sel = state.prefs.theme.label();
            ComboBox::from_id_salt("header_theme")
                .selected_text(sel)
                .width(110.0)
                .show_ui(ui, |ui| {
                    let light_changed = ui
                        .selectable_value(&mut state.prefs.theme, ThemeMode::Light, "浅色")
                        .with_mouse()
                        .changed();
                    let dark_changed = ui
                        .selectable_value(&mut state.prefs.theme, ThemeMode::Dark, "深色")
                        .with_mouse()
                        .changed();
                    let system_changed = ui
                        .selectable_value(&mut state.prefs.theme, ThemeMode::System, "跟随系统")
                        .with_mouse()
                        .changed();
                    if light_changed || dark_changed || system_changed {
                        state.prefs_dirty = true;
                    }
                });
            let task_response = ui
                .button(format!("任务 ({})", state.tasks.running_count()))
                .on_hover_text("打开或关闭任务中心")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if task_response.clicked() {
                let opening = !state.task_ui.show_task_center;
                state.task_ui.toggle_task_center();
                state.set_status(if opening {
                    "已打开任务中心"
                } else {
                    "已关闭任务中心"
                });
            }
            let search_response = ui
                .button("全局搜索 (Ctrl+K)")
                .on_hover_text("搜索并打开页面")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if search_response.clicked() {
                state.global_ui.open_command_palette();
                state.set_status("已打开全局搜索");
            }
        });
    });
}

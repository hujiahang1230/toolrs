//! 解锁器页：Restart Manager 查找占用进程并结束。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::unlock::{self, LockerInfo};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    empty_state::empty_state,
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "解锁器",
        "通过 Restart Manager 查找占用进程；以特殊方式打开的文件可能检测不到，不保证绝对无人占用。结束进程会丢失其未保存数据。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("要检查的路径（多个以 ; 或换行分隔）");
                ui.add(
                    TextEdit::multiline(&mut state.unlock_path)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal(|ui| {
                    if ui.button("浏览追加…").with_mouse().clicked() {
                        if let Some(p) = crate::platform::windows::dialogs::pick_open_file(
                            "选择要检查占用进程的文件",
                            &[("所有文件", "*.*")],
                        ) {
                            if state.unlock_path.trim().is_empty() {
                                state.unlock_path = p;
                            } else {
                                state.unlock_path.push_str(&format!("\n{p}"));
                            }
                        }
                    }
                    if ui.button("查找占用进程").with_mouse().clicked() {
                        state.run_unlock_query();
                    }
                });
                ui.label(&state.unlock_status);
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                if state.lockers.is_empty() {
                    empty_state(ui, "🔓", "输入路径后点“查找占用进程” — 结束进程前会二次确认，且不会结束本程序自身、系统关键进程（RmCritical）与 PID 0。");
                } else {
                    let rows: Vec<Vec<String>> = state
                        .lockers
                        .iter()
                        .map(|l| {
                            vec![
                                l.pid.to_string(),
                                l.app_name.clone(),
                                l.service.clone(),
                                unlock::app_type_text(l.app_type).to_string(),
                                unlock::status_text(l.app_status).to_string(),
                                if l.restartable { "是" } else { "否" }.into(),
                            ]
                        })
                        .collect();
                    let mut sel = state.locker_selected;
                    data_table_rows(
                        ui,
                        "lockers",
                        &["PID", "应用", "服务", "类型", "状态", "可重启"],
                        &[
                            ColSpec::Exact(80.0),
                            ColSpec::Exact(220.0),
                            ColSpec::Exact(180.0),
                            ColSpec::Exact(110.0),
                            ColSpec::Exact(150.0),
                            ColSpec::Exact(90.0),
                        ],
                        &rows,
                        &mut sel,
                    );
                    state.locker_selected = sel;

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("结束选中进程").with_mouse().clicked() {
                            kill_selected(state);
                        }
                        if ui.button("结束全部可结束进程…").with_mouse().clicked() {
                            kill_all(state);
                        }
                    });
                }
            });
        },
    );
}

fn locker_refusal(l: &LockerInfo) -> Option<String> {
    if l.pid == std::process::id() {
        Some("不能结束自身进程".into())
    } else if l.app_type == unlock::RM_CRITICAL {
        Some("系统关键进程（RmCritical），已拒绝结束".into())
    } else if l.pid == 0 {
        Some("不能结束系统进程（PID 0）".into())
    } else {
        None
    }
}

fn kill_selected(state: &mut AppState) {
    let Some(idx) = state.locker_selected else {
        state.notify_info("请先选中一个进程");
        return;
    };
    let Some(l) = state.lockers.get(idx).cloned() else {
        return;
    };
    if let Some(r) = locker_refusal(&l) {
        state.notify_error(r);
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "结束占用进程",
            format!(
                "结束进程 {}（PID {}）？\n\n未保存的数据可能丢失，此操作不可恢复。",
                l.app_name, l.pid
            ),
            OperationRisk::Destructive,
            false,
        ),
        "结束进程后对应文件通常可再次打开/移动/删除。",
        PendingAction::KillLocker { info: l },
    );
}

fn kill_all(state: &mut AppState) {
    let targets: Vec<LockerInfo> = state
        .lockers
        .iter()
        .filter(|l| locker_refusal(l).is_none() && unlock::is_killable(l, std::process::id()))
        .cloned()
        .collect();
    if targets.is_empty() {
        state.notify_error("没有可结束的进程（自身/系统关键进程/PID 0 已排除）");
        return;
    }
    let names: Vec<String> = targets
        .iter()
        .map(|l| format!("{}（PID {}）", l.app_name, l.pid))
        .collect();
    state.request_confirm(
        OperationRequest::new(
            "结束全部占用进程",
            format!(
                "确定结束以下 {} 个进程吗？\n\n{}\n\n未保存的数据可能丢失。",
                targets.len(),
                names.join("\n")
            ),
            OperationRisk::Destructive,
            false,
        ),
        "可重启的应用可能被系统自动重启。",
        PendingAction::KillAllLockers { targets },
    );
}

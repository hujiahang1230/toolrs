//! 进程页：列表（按工作集降序）/ 过滤 / 结束进程。

use crate::app_state::{AppState, PageId, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows_with_mouse, ColSpec},
    page_scaffold::page_scaffold,
    search_box::search_box,
};
use crate::ui::theme::Palette;
use eframe::egui::{self, Ui};

#[derive(Clone, Copy)]
enum ProcessMenuAction {
    Details,
    Kill,
    CopyPid,
    CopyName,
}

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.proc_loaded {
        state.refresh_processes();
    }
    page_scaffold(
        ui,
        "进程",
        "按内存占用排序；支持按名称或 PID 过滤。单击选中、双击查看详情；右键可结束进程或复制 PID/名称。",
        |ui| {
            let filter = state.proc_filter.to_lowercase();
            let indices: Vec<usize> = state
                .processes
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    filter.is_empty()
                        || p.name.to_lowercase().contains(&filter)
                        || p.pid.to_string().contains(&filter)
                })
                .map(|(i, _)| i)
                .collect();
            let shown = indices.len();
            let total = state.processes.len();

            ui.horizontal(|ui| {
                let previous_filter = state.proc_filter.clone();
                search_box(ui, &mut state.proc_filter, "过滤名称或 PID");
                if state.proc_filter != previous_filter {
                    state.proc_selected = None;
                    state.proc_detail_open = false;
                }
                ui.label(format!("共 {shown} 个进程（按内存排序，总数 {total}）"));
                if ui.button("刷新").with_mouse().clicked() {
                    state.refresh_processes();
                }
                if ui.button("结束进程").with_mouse().clicked() {
                    kill_selected(state, &indices);
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                let rows: Vec<Vec<String>> = indices
                    .iter()
                    .filter_map(|&i| state.processes.get(i))
                    .map(|p| {
                        // 列顺序：名称 / PID / 父 PID / 线程 / 工作集（名称置首）
                        vec![
                            p.name.clone(),
                            p.pid.to_string(),
                            p.ppid.to_string(),
                            p.threads.to_string(),
                            crate::util::human_size(p.ws),
                        ]
                    })
                    .collect();
                let mut sel = state.proc_selected;
                let mut menu_action = None;
                let mut double_clicked = None;
                data_table_rows_with_mouse(
                    ui,
                    "processes",
                    &["名称", "PID", "父 PID", "线程", "工作集"],
                    &[
                        ColSpec::Remainder(1.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(70.0),
                        ColSpec::Exact(120.0),
                    ],
                    &rows,
                    &mut sel,
                    |row, ui| {
                        if ui.button("查看详情").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::Details));
                            ui.close();
                        } else if ui.button("结束进程").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::Kill));
                            ui.close();
                        } else if ui.button("复制 PID").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::CopyPid));
                            ui.close();
                        } else if ui.button("复制进程名").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::CopyName));
                            ui.close();
                        }
                    },
                    |row| double_clicked = Some(row),
                );
                state.proc_selected = sel;
                if let Some(row) = double_clicked {
                    state.proc_selected = Some(row);
                    state.proc_detail_open = true;
                }
                if let Some((row, action)) = menu_action {
                    state.proc_selected = Some(row);
                    match action {
                        ProcessMenuAction::Details => {
                            state.proc_detail_open = true;
                        }
                        ProcessMenuAction::Kill => kill_selected(state, &indices),
                        ProcessMenuAction::CopyPid => {
                            if let Some(value) = rows.get(row).and_then(|r| r.get(1)).cloned() {
                                copy_process_value(state, value, "PID");
                            }
                        }
                        ProcessMenuAction::CopyName => {
                            if let Some(value) = rows.get(row).and_then(|r| r.first()).cloned() {
                                copy_process_value(state, value, "进程名");
                            }
                        }
                    }
                }
                let export_rows = rows.clone();
                if ui.button("导出").with_mouse().clicked() {
                    state.export_table(
                        "导出进程列表",
                        "processes.csv",
                        &["名称", "PID", "父PID", "线程", "工作集"],
                        &export_rows,
                    );
                }
            });

            // 详情面板（plan-2 §4.3）：选中进程详情 + 结束入口
            let detail = state
                .proc_selected
                .and_then(|sel| indices.get(sel).copied())
                .and_then(|idx| state.processes.get(idx).cloned());
            if let Some(p) = detail {
                ui.add_space(8.0);
                card(ui, palette, |ui| {
                    ui.strong(format!("{}（PID {}）", p.name, p.pid));
                    ui.label(format!(
                        "父 PID：{} · 线程：{} · 工作集：{}",
                        p.ppid,
                        p.threads,
                        crate::util::human_size(p.ws)
                    ));
                    if ui.button("结束此进程").with_mouse().clicked() {
                        kill_selected(state, &indices);
                    }
                });
            }
            show_detail_window(ui, state, &indices);
        },
    );
}

fn show_detail_window(ui: &mut Ui, state: &mut AppState, indices: &[usize]) {
    if !state.proc_detail_open {
        return;
    }
    let detail = state
        .proc_selected
        .and_then(|sel| indices.get(sel).copied())
        .and_then(|idx| state.processes.get(idx).cloned());
    let Some(p) = detail else {
        state.proc_detail_open = false;
        return;
    };

    let mut open = state.proc_detail_open;
    let mut kill_requested = false;
    egui::Window::new("进程详情")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.strong(format!("{}（PID {}）", p.name, p.pid));
            ui.label(format!(
                "父 PID：{} · 线程：{} · 工作集：{}",
                p.ppid,
                p.threads,
                crate::util::human_size(p.ws)
            ));
            ui.add_space(6.0);
            if ui.button("结束此进程").with_mouse().clicked() {
                kill_requested = true;
            }
        });
    state.proc_detail_open = open;
    if kill_requested {
        kill_selected(state, indices);
    }
}

fn copy_process_value(state: &mut AppState, value: String, label: &str) {
    match crate::platform::windows::clipboard::set_text(&value) {
        Ok(()) => state.notify_success(format!("已复制{label}")),
        Err(error) => state.notify_error(format!("复制{label}失败：{error}")),
    }
}

fn kill_selected(state: &mut AppState, indices: &[usize]) {
    state.proc_detail_open = false;
    let Some(sel) = state.proc_selected else {
        state.notify_info("请先在列表中选中一个进程");
        return;
    };
    let Some(&idx) = indices.get(sel) else { return };
    let Some(p) = state.processes.get(idx).cloned() else {
        return;
    };
    if p.pid == 0 {
        state.notify_error("不能结束系统进程（PID 0）");
        return;
    }
    if p.pid == std::process::id() {
        state.notify_error("不能结束自身进程");
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "结束进程",
            format!(
                "结束进程 {}（PID {}）？未保存的数据可能丢失。",
                p.name, p.pid
            ),
            OperationRisk::Destructive,
            false,
        ),
        "此操作会立即终止该进程。",
        PendingAction::KillProcess {
            pid: p.pid,
            name: p.name,
            source: PageId::Processes,
        },
    );
}

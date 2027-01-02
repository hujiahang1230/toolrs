//! 服务页：列表 / 过滤 / 查询详情 / 启动 / 停止。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows_with_context, ColSpec},
    page_scaffold::page_scaffold,
    search_box::search_box,
};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

#[derive(Clone, Copy)]
enum ServiceMenuAction {
    Query,
    Start,
    Stop,
}

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.svc_loaded {
        state.refresh_services();
    }
    page_scaffold(
        ui,
        "服务",
        "服务控制管理器中的服务列表；启动/停止需要管理员权限。右键服务可查询、启动或停止。",
        |ui| {
            let filter = state.svc_filter.to_lowercase();
            let indices: Vec<usize> = state
                .services
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    filter.is_empty()
                        || s.name.to_lowercase().contains(&filter)
                        || s.display.to_lowercase().contains(&filter)
                })
                .map(|(i, _)| i)
                .collect();

            ui.horizontal(|ui| {
                let previous_filter = state.svc_filter.clone();
                search_box(ui, &mut state.svc_filter, "过滤服务名或显示名");
                if state.svc_filter != previous_filter {
                    state.svc_selected = None;
                    state.svc_detail.clear();
                }
                if ui.button("刷新").with_mouse().clicked() {
                    state.refresh_services();
                }
                if ui.button("查询详情").with_mouse().clicked() {
                    state.query_selected_service();
                }
                if ui.button("启动").with_mouse().clicked() {
                    if state.ensure_admin("启动服务") {
                        state.start_selected_service();
                    }
                }
                if ui.button("停止").with_mouse().clicked() {
                    stop_selected(state, &indices);
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                let rows: Vec<Vec<String>> = indices
                    .iter()
                    .filter_map(|&i| state.services.get(i))
                    .map(|s| {
                        vec![
                            s.name.clone(),
                            s.display.clone(),
                            s.state.clone(),
                            s.ty.clone(),
                        ]
                    })
                    .collect();
                let mut sel = state.svc_selected;
                let mut menu_action = None;
                data_table_rows_with_context(
                    ui,
                    "services",
                    &["服务名", "显示名称", "状态", "类型"],
                    &[
                        ColSpec::Exact(240.0),
                        ColSpec::Remainder(1.4),
                        ColSpec::Exact(100.0),
                        ColSpec::Exact(140.0),
                    ],
                    &rows,
                    &mut sel,
                    |row, ui| {
                        if ui.button("查询详情").with_mouse().clicked() {
                            menu_action = Some((row, ServiceMenuAction::Query));
                            ui.close();
                        } else if ui.button("启动服务").with_mouse().clicked() {
                            menu_action = Some((row, ServiceMenuAction::Start));
                            ui.close();
                        } else if ui.button("停止服务").with_mouse().clicked() {
                            menu_action = Some((row, ServiceMenuAction::Stop));
                            ui.close();
                        }
                    },
                );
                state.svc_selected = sel;
                if let Some((row, action)) = menu_action {
                    state.svc_selected = Some(row);
                    match action {
                        ServiceMenuAction::Query => state.query_selected_service(),
                        ServiceMenuAction::Start => {
                            if state.ensure_admin("启动服务") {
                                state.start_selected_service();
                            }
                        }
                        ServiceMenuAction::Stop => stop_selected(state, &indices),
                    }
                }
            });

            if !state.svc_detail.is_empty() {
                ui.add_space(8.0);
                card(ui, palette, |ui| {
                    ui.strong("服务详情");
                    ui.add(
                        TextEdit::multiline(&mut state.svc_detail)
                            .desired_rows(7)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
            }
        },
    );
}

fn stop_selected(state: &mut AppState, indices: &[usize]) {
    let Some(name) = state.selected_service_name() else {
        state.notify_info("请先选中一个服务");
        return;
    };
    let _ = indices;
    if !state.ensure_admin("停止服务") {
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "停止服务",
            format!("确定要停止服务“{name}”吗？正在使用该服务的程序可能受影响。"),
            OperationRisk::SystemCritical,
            true,
        ),
        "停止后该服务将不再运行，可在需要时重新启动。",
        PendingAction::StopService { name },
    );
}

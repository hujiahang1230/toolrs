//! 已安装程序页：枚举卸载注册表项并启动卸载程序。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
    search_box::search_box,
};
use crate::ui::theme::Palette;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.apps_loaded {
        state.refresh_apps();
    }
    page_scaffold(
        ui,
        "已安装程序",
        "卸载注册表项（64/32 位）；卸载将启动对应程序的卸载器。",
        |ui| {
            let filter = state.apps_filter.to_lowercase();
            let indices: Vec<usize> = state
                .apps
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    filter.is_empty()
                        || a.name.to_lowercase().contains(&filter)
                        || a.publisher.to_lowercase().contains(&filter)
                })
                .map(|(i, _)| i)
                .collect();

            ui.horizontal(|ui| {
                let previous_filter = state.apps_filter.clone();
                search_box(ui, &mut state.apps_filter, "过滤名称或发布者");
                if state.apps_filter != previous_filter {
                    state.apps_selected = None;
                }
                if ui.button("刷新").with_mouse().clicked() {
                    state.refresh_apps();
                }
                if ui.button("卸载所选").with_mouse().clicked() {
                    uninstall_selected(state, &indices);
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                let rows: Vec<Vec<String>> = indices
                    .iter()
                    .filter_map(|&i| state.apps.get(i))
                    .map(|a| {
                        vec![
                            a.name.clone(),
                            a.version.clone(),
                            a.publisher.clone(),
                            a.size.clone(),
                            a.uninstall.clone(),
                        ]
                    })
                    .collect();
                let mut sel = state.apps_selected;
                data_table_rows(
                    ui,
                    "installed_apps",
                    &["名称", "版本", "发布者", "大小", "卸载命令"],
                    &[
                        ColSpec::Exact(270.0),
                        ColSpec::Exact(90.0),
                        ColSpec::Exact(180.0),
                        ColSpec::Exact(90.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.apps_selected = sel;
            });
        },
    );
}

fn uninstall_selected(state: &mut AppState, indices: &[usize]) {
    let Some(sel) = state.apps_selected else {
        state.notify_info("请先选中一个程序");
        return;
    };
    let Some(&idx) = indices.get(sel) else { return };
    let Some(app) = state.apps.get(idx) else {
        return;
    };
    let (name, uninstall) = (app.name.clone(), app.uninstall.clone());
    state.request_confirm(
        OperationRequest::new(
            "卸载程序",
            format!("确定要卸载“{name}”吗？\n\n将启动其卸载程序，请按提示完成操作。"),
            OperationRisk::Destructive,
            false,
        ),
        "卸载由该程序自带的卸载器完成，过程在本程序之外进行。",
        PendingAction::UninstallApp { name, uninstall },
    );
}

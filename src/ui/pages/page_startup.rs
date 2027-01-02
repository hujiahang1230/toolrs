//! 启动项页：Autoruns 风格枚举、类别筛选、启用/禁用、删除。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::startup::{Cat, Item};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{ComboBox, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.startup_loaded {
        state.refresh_startup();
    }
    page_scaffold(
        ui,
        "启动项",
        "注册表 / 启动文件夹 / 计划任务 / 自动服务 / 浏览器扩展（扩展只读）。禁用注册表项与服务项通常需要管理员权限。",
        |ui| {
            let indices = filtered_indices(state);

            ui.horizontal(|ui| {
                let previous_cat = state.startup_cat_idx;
                let label = category_label(state.startup_cat_idx);
                ComboBox::from_id_salt("startup_cat")
                    .selected_text(label)
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.startup_cat_idx, 0, "全部类别");
                        for (i, c) in [Cat::Reg, Cat::Folder, Cat::Task, Cat::Svc, Cat::Ext].iter().enumerate() {
                            ui.selectable_value(&mut state.startup_cat_idx, i + 1, c.label());
                    }
                });
                if state.startup_cat_idx != previous_cat {
                    state.startup_selected = None;
                }
                if ui.button("刷新").with_mouse().clicked() {
                    state.refresh_startup();
                }
                if ui.button("启用/禁用").with_mouse().clicked() {
                    toggle_selected(state, &indices);
                }
                if ui.button("删除所选").with_mouse().clicked() {
                    delete_selected(state, &indices);
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                let rows: Vec<Vec<String>> = indices
                    .iter()
                    .filter_map(|&i| state.startup_items.get(i))
                    .map(row_of)
                    .collect();
                let mut sel = state.startup_selected;
                data_table_rows(
                    ui,
                    "startup_items",
                    &["名称", "类别", "状态", "位置", "详情（命令/触发器/版本）"],
                    &[
                        ColSpec::Exact(270.0),
                        ColSpec::Exact(90.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(170.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.startup_selected = sel;
            });
        },
    );
}

fn category_label(idx: usize) -> &'static str {
    match idx {
        1 => "注册表",
        2 => "启动文件夹",
        3 => "计划任务",
        4 => "服务",
        5 => "浏览器扩展",
        _ => "全部类别",
    }
}

fn want_cat(idx: usize) -> Option<Cat> {
    match idx {
        1 => Some(Cat::Reg),
        2 => Some(Cat::Folder),
        3 => Some(Cat::Task),
        4 => Some(Cat::Svc),
        5 => Some(Cat::Ext),
        _ => None,
    }
}

fn filtered_indices(state: &AppState) -> Vec<usize> {
    let want = want_cat(state.startup_cat_idx);
    state
        .startup_items
        .iter()
        .enumerate()
        .filter(|(_, it)| want.is_none() || want == Some(it.cat))
        .map(|(i, _)| i)
        .collect()
}

fn row_of(it: &Item) -> Vec<String> {
    let state_text = if it.cat == Cat::Ext {
        "浏览器管理".to_string()
    } else if it.enabled {
        "启用".to_string()
    } else {
        "已禁用".to_string()
    };
    vec![
        it.name.clone(),
        it.cat.label().to_string(),
        state_text,
        it.location.clone(),
        it.detail.clone(),
    ]
}

fn selected_item<'a>(state: &'a AppState, indices: &[usize]) -> Option<&'a Item> {
    let sel = state.startup_selected?;
    let idx = *indices.get(sel)?;
    state.startup_items.get(idx)
}

fn toggle_selected(state: &mut AppState, indices: &[usize]) {
    let Some(item) = selected_item(state, indices).cloned() else {
        state.notify_info("请先选中一个启动项");
        return;
    };
    if item.cat == Cat::Ext {
        state.notify_error("浏览器扩展的启用/禁用需在浏览器中管理");
        return;
    }
    if !state.ensure_admin("启用/禁用启动项") {
        return;
    }
    let action = if item.enabled { "禁用" } else { "启用" };
    match crate::tools::startup::set_enabled(&item, !item.enabled) {
        Ok(()) => {
            state.notify_success(format!("已{action}“{}”", item.name));
            state.refresh_startup();
        }
        Err(e) => state.notify_error(format!("{action}“{}”失败：{e}", item.name)),
    }
}

fn delete_selected(state: &mut AppState, indices: &[usize]) {
    let Some(item) = selected_item(state, indices).cloned() else {
        state.notify_info("请先选中一个启动项");
        return;
    };
    if item.cat == Cat::Ext || item.cat == Cat::Svc {
        state.notify_error("服务与浏览器扩展项不可在此删除");
        return;
    }
    if !state.ensure_admin("删除启动项") {
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "删除启动项",
            format!(
                "确定删除启动项“{}”吗？\n\n{}\n\n该操作只删除这一条记录。",
                item.name, item.detail
            ),
            OperationRisk::Destructive,
            true,
        ),
        "删除后该自启将不再生效。",
        PendingAction::DeleteStartup { item },
    );
}

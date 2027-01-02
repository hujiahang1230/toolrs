//! Hosts 规则页：可视化增删改启停（保存需管理员）。

use crate::app_state::{AppState, InputContext, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::hosts::{self, Entry};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.hosts_loaded {
        state.refresh_hosts_rules();
    }
    page_scaffold(
        ui,
        "Hosts 规则",
        "规则保存需要管理员权限；注释与空行会保留，仅规则行可编辑（停用用 # 注释）。保存后自动刷新 DNS 缓存。",
        |ui| {
            ui.horizontal(|ui| {
                if ui.button("重新读取").with_mouse().clicked() {
                    reload_rules(state);
                }
                if ui.button("保存").with_mouse().clicked() {
                    save_rules(state);
                }
                if ui.button("新增规则").with_mouse().clicked() {
                    state.open_input(
                        "新增 hosts 规则",
                        &[("IP 地址", "127.0.0.1"), ("主机名", "example.local")],
                        false,
                        InputContext::AddHostRule,
                    );
                }
                ui.label(&state.hosts_status);
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                let rows: Vec<Vec<String>> = state
                    .hosts_entries
                    .iter()
                    .map(|e| {
                        if e.is_rule {
                            vec![
                                if e.enabled { "启用" } else { "停用" }.into(),
                                e.addr.clone(),
                                e.host.clone(),
                                e.raw.clone(),
                            ]
                        } else {
                            vec!["（非规则）".into(), String::new(), String::new(), e.raw.clone()]
                        }
                    })
                    .collect();
                let mut sel = state.hosts_selected;
                data_table_rows(
                    ui,
                    "hosts_entries",
                    &["状态", "IP", "主机名", "原文"],
                    &[ColSpec::Exact(90.0), ColSpec::Exact(170.0), ColSpec::Exact(220.0), ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
                state.hosts_selected = sel;

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("启停选中").with_mouse().clicked() {
                        toggle_selected(state);
                    }
                    if ui.button("编辑选中").with_mouse().clicked() {
                        edit_selected(state);
                    }
                    if ui.button("删除选中").with_mouse().clicked() {
                        delete_selected(state);
                    }
                });
            });
        },
    );
}

fn selected_entry_index(state: &AppState) -> Option<usize> {
    state
        .hosts_selected
        .filter(|&i| state.hosts_entries.get(i).is_some_and(|e| e.is_rule))
}

fn toggle_selected(state: &mut AppState) {
    let Some(idx) = selected_entry_index(state) else {
        state.notify_info("请先选中一条规则行");
        return;
    };
    state.hosts_entries = hosts::toggle(&state.hosts_entries, idx);
    state.hosts_dirty = true;
    state.notify_info("已切换启停（需保存后写入）");
}

fn edit_selected(state: &mut AppState) {
    let Some(idx) = selected_entry_index(state) else {
        state.notify_info("请先选中一条规则行");
        return;
    };
    let entry = state.hosts_entries[idx].clone();
    state.open_input(
        "编辑 hosts 规则",
        &[
            ("IP 地址", entry.addr.as_str()),
            ("主机名", entry.host.as_str()),
        ],
        false,
        InputContext::HostsRuleEdit { index: idx },
    );
}

fn delete_selected(state: &mut AppState) {
    let Some(idx) = selected_entry_index(state) else {
        state.notify_info("请先选中一条规则行");
        return;
    };
    let entry = state.hosts_entries[idx].clone();
    state.request_confirm(
        OperationRequest::new(
            "删除 hosts 规则",
            format!("确定删除规则“{} {}”吗？", entry.addr, entry.host),
            OperationRisk::Reversible,
            true,
        ),
        "删除后需点“保存”才会写入系统文件。",
        PendingAction::DeleteHostRule { entry_index: idx },
    );
}

fn reload_rules(state: &mut AppState) {
    if !state.hosts_dirty {
        state.refresh_hosts_rules();
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "放弃未保存的 Hosts 修改",
            "重新读取将丢弃页面中尚未保存的新增、编辑、删除和启停修改。",
            OperationRisk::Destructive,
            false,
        ),
        "只有明确确认后才会重新读取系统文件。",
        PendingAction::ReloadHosts,
    );
}

fn save_rules(state: &mut AppState) {
    if !state.ensure_admin("保存 hosts") {
        return;
    }
    let text = hosts::render(&state.hosts_entries);
    match hosts::save_hosts(&text) {
        Ok(()) => {
            state.hosts_dirty = false;
            state.notify_success("已保存本机 hosts 文件");
            state.refresh_hosts_rules();
        }
        Err(e) if e.starts_with("hosts 文件已写入") => {
            // atomic write 已成功，只有 DNS 刷新失败；不要因重试而误判为未保存。
            state.hosts_dirty = false;
            state.refresh_hosts_rules();
            state.notify_warning("Hosts 文件已保存，但 DNS 缓存刷新失败", e);
        }
        Err(e) => state.notify_error(e),
    }
}

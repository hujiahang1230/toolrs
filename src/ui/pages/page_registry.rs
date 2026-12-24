//! 注册表页：浏览子键与值、新建字符串/DWORD、删除值。

use crate::app_state::{AppState, InputContext, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.reg_loaded {
        let p = state.reg_path_text.clone();
        state.open_registry(&p);
    }
    page_scaffold(
        ui,
        "注册表",
        "支持 HKLM / HKCU / HKCR / HKU / HKCC；写入 HKLM 需要管理员权限。修改注册表请谨慎。",
        |ui| {
            ui.horizontal(|ui| {
                ui.label("路径：");
                ui.add(TextEdit::singleline(&mut state.reg_path_text).desired_width(520.0));
                if ui.button("打开").clicked() {
                    let p = state.reg_path_text.clone();
                    state.open_registry(&p);
                }
                if ui.button("上级").clicked() {
                    state.registry_go_up();
                }
                if ui.button("刷新").clicked() {
                    state.refresh_registry();
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("子键（选中后点“进入”）");
                let rows: Vec<Vec<String>> =
                    state.reg_subkeys.iter().map(|s| vec![s.clone()]).collect();
                let mut sel = state.reg_sub_selected;
                let clicked = data_table_rows(
                    ui,
                    "reg_subkeys",
                    &["名称"],
                    &[ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
                state.reg_sub_selected = sel;
                if clicked {
                    // 保持“点击选中”语义；进入由按钮/双击替代（此处不自动进入，避免误触深层键）
                }
                if ui.button("进入选中子键").clicked() {
                    state.registry_enter_subkey();
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("值（名称 / 类型 / 数据）");
                let rows: Vec<Vec<String>> = state
                    .reg_values
                    .iter()
                    .map(|(n, t, d)| vec![n.clone(), t.clone(), d.clone()])
                    .collect();
                let mut sel = state.reg_val_selected;
                data_table_rows(
                    ui,
                    "reg_values",
                    &["名称", "类型", "数据"],
                    &[
                        ColSpec::Exact(260.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.reg_val_selected = sel;

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("删除选中值").clicked() {
                        delete_selected_value(state);
                    }
                    if ui.button("新建字符串值").clicked() {
                        if can_write_here(state, "新建字符串值") {
                            state.open_input(
                                "新建字符串值",
                                &[("值名称（留空 = 默认值）", ""), ("字符串数据", "")],
                                false,
                                InputContext::NewRegistrySz,
                            );
                        }
                    }
                    if ui.button("新建 DWORD 值").clicked() {
                        if can_write_here(state, "新建 DWORD 值") {
                            state.open_input(
                                "新建 DWORD 值",
                                &[("值名称", ""), ("数据（十进制或 0x 十六进制）", "0")],
                                false,
                                InputContext::NewRegistryDword,
                            );
                        }
                    }
                });
            });
        },
    );
}

fn current_is_hklm(state: &AppState) -> bool {
    state
        .reg_current_path
        .to_lowercase()
        .starts_with("hkey_local_machine")
}

fn can_write_here(state: &mut AppState, title: &str) -> bool {
    if state.reg_current_path.is_empty() {
        state.notify_info("请先打开一个注册表键");
        return false;
    }
    if current_is_hklm(state) {
        state.ensure_admin(title)
    } else {
        true
    }
}

fn delete_selected_value(state: &mut AppState) {
    let Some(idx) = state.reg_val_selected else {
        state.notify_info("请先在值列表中选中一项");
        return;
    };
    let Some((display, _, _)) = state.reg_values.get(idx).cloned() else {
        return;
    };
    let name = if display == "(默认)" {
        String::new()
    } else {
        display.clone()
    };
    state.request_confirm(
        OperationRequest::new(
            "删除注册表值",
            format!("确定要删除值“{display}”吗？"),
            OperationRisk::Destructive,
            current_is_hklm(state),
        ),
        format!("键路径：{}", state.reg_current_path),
        PendingAction::DeleteRegistryValue {
            path: state.reg_current_path.clone(),
            name,
        },
    );
}

//! 批量改名页：添加文件/文件夹（仅直属）、规则设置、实时预览、两阶段执行与撤销。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::batchrename;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{ComboBox, TextEdit, Ui};

const MAX_FILES: usize = 10_000;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "批量改名",
        "顺序：替换 → 大小写 → 序号 → 前缀/后缀（仅作用于主名）；两阶段改名支持批内互换，撤销仅在本次运行期间有效。",
        |ui| {
            ui.columns(2, |cols| {
                card(&mut cols[0], palette, |ui| {
                    ui.strong("文件列表");
                    ui.horizontal(|ui| {
                        if ui.button("添加文件…").with_mouse().clicked() {
                            add_files_dialog(state);
                        }
                        if ui.button("添加文件夹…").with_mouse().clicked() {
                            add_folder_dialog(state);
                        }
                        if ui.button("清空").with_mouse().clicked() {
                            state.rename_files.clear();
                            state.rebuild_rename_plan();
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("移除选中").with_mouse().clicked() {
                            remove_selected(state);
                        }
                        ui.label(format!("已添加 {} 个（上限 {}）", state.rename_files.len(), MAX_FILES));
                    });
                    ui.add_space(4.0);
                    let rows: Vec<Vec<String>> =
                        state.rename_files.iter().map(|f| vec![f.clone()]).collect();
                    let mut sel = state.rename_selected;
                    data_table_rows(ui, "rename_files", &["路径"], &[ColSpec::Remainder(1.0)], &rows, &mut sel);
                    state.rename_selected = sel;
                });

                card(&mut cols[1], palette, |ui| {
                    ui.strong("规则");
                    let mut rules_changed = false;
                    rules_changed |= rule_row(ui, "前缀：", &mut state.rename_prefix);
                    rules_changed |= rule_row(ui, "后缀：", &mut state.rename_suffix);
                    rules_changed |= rule_row(ui, "替换查找：", &mut state.rename_find);
                    rules_changed |= rule_row(ui, "替换为：", &mut state.rename_to);
                    ui.horizontal(|ui| {
                        ui.label("大小写：");
                        let sel = case_label(state.rename_case_idx);
                        ComboBox::from_id_salt("rename_case")
                            .selected_text(sel)
                            .width(140.0)
                            .show_ui(ui, |ui| {
                                rules_changed |= ui
                                    .selectable_value(&mut state.rename_case_idx, 0, "保持不变")
                                    .changed();
                                rules_changed |= ui
                                    .selectable_value(&mut state.rename_case_idx, 1, "全部小写")
                                    .changed();
                                rules_changed |= ui
                                    .selectable_value(&mut state.rename_case_idx, 2, "全部大写")
                                    .changed();
                            });
                    });
                    ui.horizontal(|ui| {
                        rules_changed |= ui.checkbox(&mut state.rename_use_seq, "使用序号").changed();
                        ui.label("起始：");
                        rules_changed |= ui
                            .add(TextEdit::singleline(&mut state.rename_seq_start).desired_width(60.0))
                            .changed();
                        ui.label("宽度：");
                        rules_changed |= ui
                            .add(TextEdit::singleline(&mut state.rename_seq_width).desired_width(50.0))
                            .changed();
                        rules_changed |= ui
                            .checkbox(&mut state.rename_seq_head, "序号置前")
                            .changed();
                    });
                    if rules_changed {
                        state.rebuild_rename_plan();
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button("执行改名…").with_mouse().clicked() {
                            execute_clicked(state);
                        }
                        if ui.button("撤销上一步").with_mouse().clicked() {
                            undo_clicked(state);
                        }
                    });
                    ui.label(&state.rename_status);
                });
            });

            ui.add_space(8.0);
            card(ui, palette, |ui| {
                ui.strong("预览");
                if state.rename_files.is_empty() {
                    ui.label("先添加文件，再设置规则；右侧预览实时更新。");
                }
                let rows: Vec<Vec<String>> = state
                    .rename_plan
                    .iter()
                    .map(|it| {
                        vec![
                            it.old_name.clone(),
                            it.new_name.clone(),
                            batchrename::status_text(&it.status),
                        ]
                    })
                    .collect();
                let mut sel = None;
                data_table_rows(
                    ui,
                    "rename_plan",
                    &["原名", "新名", "状态"],
                    &[ColSpec::Exact(260.0), ColSpec::Exact(260.0), ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
            });
        },
    );
}

fn case_label(idx: usize) -> &'static str {
    match idx {
        1 => "全部小写",
        2 => "全部大写",
        _ => "保持不变",
    }
}

fn rule_row(ui: &mut Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed |= ui
            .add(TextEdit::singleline(value).desired_width(240.0))
            .changed();
    });
    changed
}

fn add_files_dialog(state: &mut AppState) {
    // 复用系统“打开文件”对话框（单选路径）；可重复点击连续添加
    let mut added_any = false;
    loop {
        let Some(path) = crate::platform::windows::dialogs::pick_open_file(
            "添加文件（可重复点击继续添加）",
            &[("所有文件", "*.*")],
        ) else {
            break;
        };
        if state.rename_files.len() >= MAX_FILES {
            state.notify_error(format!("已达添加上限（{MAX_FILES} 个）"));
            break;
        }
        if !state
            .rename_files
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&path))
        {
            state.rename_files.push(path);
            added_any = true;
        }
        // 每次只加一个文件后退出对话框循环由用户决定是否再次点击；
        // 为减少误操作，这里每次点击只处理一个文件
        break;
    }
    if added_any {
        state.rename_files.sort_by(|a, b| {
            batchrename::base_name(a)
                .to_lowercase()
                .cmp(&batchrename::base_name(b).to_lowercase())
        });
        state.rebuild_rename_plan();
    }
}

fn add_folder_dialog(state: &mut AppState) {
    let Some(dir) =
        crate::platform::windows::dialogs::pick_folder("添加文件夹（仅直属文件，不递归）")
    else {
        return;
    };
    match std::fs::read_dir(&dir) {
        Ok(rd) => {
            let mut names: Vec<String> = Vec::new();
            for e in rd.flatten() {
                if e.path().is_file() {
                    names.push(e.file_name().to_string_lossy().into_owned());
                }
            }
            names.sort_by_key(|s| s.to_lowercase());
            for name in names {
                if state.rename_files.len() >= MAX_FILES {
                    break;
                }
                let full = format!("{}\\{}", dir.trim_end_matches('\\'), name);
                if !state
                    .rename_files
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(&full))
                {
                    state.rename_files.push(full);
                }
            }
            state.rebuild_rename_plan();
            state.notify_success(format!(
                "已添加文件夹直属文件，当前共 {} 个",
                state.rename_files.len()
            ));
        }
        Err(e) => state.notify_error(format!("读取文件夹失败：{e}")),
    }
}

fn remove_selected(state: &mut AppState) {
    let Some(idx) = state.rename_selected else {
        state.notify_info("请先选中一个文件");
        return;
    };
    if idx < state.rename_files.len() {
        state.rename_files.remove(idx);
        state.rename_selected = None;
        state.rebuild_rename_plan();
    }
}

fn execute_clicked(state: &mut AppState) {
    // 执行前以当前规则重建一次，防止任何未被响应捕获的编辑留下过期计划。
    state.rebuild_rename_plan();
    if state.rename_plan.is_empty() {
        state.notify_info("请先添加文件并设置规则");
        return;
    }
    let executable: Vec<_> = state
        .rename_plan
        .iter()
        .filter(|it| it.status.is_executable())
        .cloned()
        .collect();
    if executable.is_empty() {
        state.notify_error("没有可执行的改名项（请查看预览的状态列）");
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "执行批量改名",
            format!(
                "确定改名 {} 个文件吗？\n\n（不可执行项将跳过；执行后可用“撤销上一步”恢复）",
                executable.len()
            ),
            OperationRisk::Destructive,
            false,
        ),
        "两阶段执行：先改临时名再改正式名，支持批内互换/链式改名。",
        PendingAction::ExecuteRename { items: executable },
    );
}

fn undo_clicked(state: &mut AppState) {
    let Some(entry) = state.rename_undo_stack.last().cloned() else {
        state.notify_info("没有可撤销的上一步（仅本次运行期间有效，重启程序后失效）");
        return;
    };
    state.request_confirm(
        OperationRequest::new(
            "撤销批量改名",
            format!("确定恢复上一步的 {} 个文件原名吗？", entry.pairs.len()),
            OperationRisk::Reversible,
            false,
        ),
        "按逆序恢复；如目标已被占用会逐项报告。",
        PendingAction::UndoRename { entry },
    );
}

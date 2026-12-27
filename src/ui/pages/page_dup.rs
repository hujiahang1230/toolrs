//! 重复查找页：三级漏斗结果；勾选=待删（默认不勾），删除走回收站。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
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
        "重复查找",
        "三级漏斗：大小 → 前 64 KB → 全量 SHA-256；云占位不打开，硬链接不误报。勾选表示待删（默认不勾），删除进回收站可恢复。",
        |ui| {
            ui.horizontal(|ui| {
                ui.label("目录：");
                ui.add(TextEdit::singleline(&mut state.dup_dir).desired_width(420.0));
                if ui.button("选目录…").with_mouse().clicked() {
                    if let Some(p) = crate::platform::windows::dialogs::pick_folder("选择重复查找根目录") {
                        state.dup_dir = p;
                    }
                }
                let running = state.task_running(state.task_ui.dup_task);
                if ui.add_enabled(!running, egui::Button::new("开始查找")).with_mouse().clicked() {
                    state.start_dup();
                }
                if running && ui.button("取消").with_mouse().clicked() {
                    state.cancel_task(state.task_ui.dup_task);
                }
            });
            ui.label(&state.dup_status);
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                if state.dup_rows.is_empty() {
                    empty_state(ui, "⧉", "尚未查找 — 选择目录后点“开始查找”（全量哈希大目录可能需要较长时间，可取消）。");
                    return;
                }

                let rows: Vec<Vec<String>> = state
                    .dup_rows
                    .iter()
                    .map(|r| {
                        vec![
                            if state.dup_delete.contains(&r.group) { "☑ 待删" } else { "☐" }.into(),
                            (r.group + 1).to_string(),
                            crate::util::human_size(r.size),
                            r.sha.chars().take(12).collect(),
                            r.path.clone(),
                        ]
                    })
                    .collect();
                let mut sel = state.dup_selected;
                data_table_rows(
                    ui,
                    "dup_rows",
                    &["勾选", "组", "大小", "SHA256（前12）", "路径"],
                    &[
                        ColSpec::Exact(70.0),
                        ColSpec::Exact(50.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(150.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.dup_selected = sel;

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("勾选/取消勾选选中行").with_mouse().clicked() {
                        toggle_selected_group(state);
                    }
                    if ui.button("删除勾选项到回收站…").with_mouse().clicked() {
                        delete_checked(state);
                    }
                    ui.label("同一组内至少保留一个文件；删除前会二次确认。");
                });
            });
        },
    );
}

fn toggle_selected_group(state: &mut AppState) {
    let Some(idx) = state.dup_selected else {
        state.notify_info("请先选中一行");
        return;
    };
    let Some(row) = state.dup_rows.get(idx).cloned() else {
        return;
    };
    if state.dup_delete.contains(&row.group) {
        state.dup_delete.remove(&row.group);
    } else {
        state.dup_delete.insert(row.group);
    }
}

fn delete_checked(state: &mut AppState) {
    if state.dup_delete.is_empty() {
        state.notify_info("尚未勾选任何组 — 先选中文件所在行并点“勾选/取消勾选选中行”");
        return;
    }
    // 安全核对：同一组若全部文件都被勾选，按组勾选模型该组所有文件都会进删除列表；
    // 逐组保留第一条不删，其余进删除列表。
    let mut groups: std::collections::HashMap<usize, Vec<String>> =
        std::collections::HashMap::new();
    for r in &state.dup_rows {
        groups.entry(r.group).or_default().push(r.path.clone());
    }
    let mut paths: Vec<String> = Vec::new();
    for g in &state.dup_delete {
        if let Some(files) = groups.get(g) {
            for p in files.iter().skip(1) {
                paths.push(p.clone());
            }
        }
    }
    if paths.is_empty() {
        state.notify_info("勾选组内没有可删除的重复项（每组至少保留第一个文件）");
        return;
    }
    let preview: Vec<&str> = paths.iter().take(8).map(|s| s.as_str()).collect();
    state.request_confirm(
        OperationRequest::new(
            "删除重复文件（回收站）",
            format!(
                "将 {} 个文件移入回收站（可恢复）：\n\n{}",
                paths.len(),
                preview.join("\n")
            ),
            OperationRisk::Destructive,
            false,
        ),
        "每组保留第一个文件；删除后会在结果区报告实际移入数量与残留核对。",
        PendingAction::DeleteDuplicates { paths },
    );
}

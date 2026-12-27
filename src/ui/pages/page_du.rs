//! 占用分析页：目录树占用（逻辑大小口径），可导出 CSV。

use crate::app_state::AppState;
use crate::tools::du;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    empty_state::empty_state,
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{ProgressBar, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "占用分析",
        "目录占用分析（du）：口径为逻辑大小（目录项），云端/无法读取单独计数；扫描为递归全量 + 后台任务，可取消。",
        |ui| {
            ui.horizontal(|ui| {
                ui.label("目录：");
                ui.add(TextEdit::singleline(&mut state.du_dir).desired_width(420.0));
                if ui.button("浏览…").with_mouse().clicked() {
                    if let Some(p) = crate::platform::windows::dialogs::pick_folder("选择要分析的目录") {
                        state.du_dir = p;
                    }
                }
                let running = state.task_running(state.task_ui.du_task);
                if ui.add_enabled(!running, egui::Button::new("开始分析")).with_mouse().clicked() {
                    state.start_du();
                }
                if running && ui.button("取消").with_mouse().clicked() {
                    state.cancel_task(state.task_ui.du_task);
                }
            });
            ui.label(&state.du_summary);
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                let Some(analysis) = state.du_analysis.clone() else {
                    empty_state(ui, "▥", "尚未分析 — 选择目录后点“开始分析”（大目录可能需要数分钟，可随时取消）。");
                    return;
                };
                let root_total = analysis.root_total().max(1) as f64;
                let mut flat: Vec<(usize, &du::DirAgg)> = Vec::new();
                du::flatten(&analysis.root, 0, &mut flat);

                let rows: Vec<Vec<String>> = flat
                    .iter()
                    .map(|(depth, agg)| {
                        let pct = agg.total as f64 / root_total * 100.0;
                        vec![
                            depth.to_string(),
                            format!("{}{}", "　".repeat((*depth).min(16)), agg.path),
                            crate::util::human_size(agg.own),
                            crate::util::human_size(agg.total),
                            format!("{pct:.1}"),
                            agg.files.to_string(),
                            agg.cloud.to_string(),
                            crate::util::human_size(agg.cloud_bytes),
                            if agg.unreadable { "是" } else { "" }.into(),
                        ]
                    })
                    .collect();
                let mut sel = state.du_selected;
                data_table_rows(
                    ui,
                    "du_rows",
                    &["深度", "路径", "自有（逻辑）", "累计", "占比%", "文件数", "云端数", "云端字节", "不可读"],
                    &[
                        ColSpec::Exact(50.0),
                        ColSpec::Remainder(1.4),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(70.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(70.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.du_selected = sel;

                // 占比条（选中行或第一行=根）
                if let Some(idx) = sel.or(Some(0)) {
                    if let Some((_, agg)) = flat.get(idx) {
                        let frac = (agg.total as f32 / root_total as f32).clamp(0.0, 1.0);
                        ui.add_space(4.0);
                        ui.label(format!("占比条：{} — {:.1}%", agg.path, frac * 100.0));
                        ui.add(ProgressBar::new(frac).desired_width(ui.available_width().min(520.0)));
                    }
                }

                if ui.button("导出结果（CSV）").with_mouse().clicked() {
                    let headers = ["深度", "路径", "自有(逻辑)", "累计", "占比%", "文件数", "云端数", "云端字节", "不可读"];
                    state.export_table("导出占用分析", "du.csv", &headers, &rows);
                }
            });
        },
    );
}

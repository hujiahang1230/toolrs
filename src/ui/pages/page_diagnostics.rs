//! 系统诊断页：只读检查 + 可解释健康评分 + HTML 报告导出。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    empty_state::empty_state,
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{self, RichText, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "系统诊断",
        "只读检查系统、硬件、存储、网络、启动项与关键服务；健康评分由明确规则计算（严重 -15 / 警告 -5），未知项不扣分。本页不修改任何系统设置。",
        |ui| {
            ui.horizontal(|ui| {
                let running = state.task_running(state.task_ui.diag_task);
                if ui.add_enabled(!running, egui::Button::new("开始诊断")).with_mouse().clicked() {
                    state.start_diagnostics();
                }
                if running && ui.button("取消").with_mouse().clicked() {
                    state.cancel_task(state.task_ui.diag_task);
                }
                if state.diag_loaded && ui.button("导出 HTML 报告").with_mouse().clicked() {
                    export_html_report(state);
                }
            });
            ui.label(&state.diag_status);
            ui.add_space(8.0);

            if state.diag_items.is_empty() {
                let message = if state.diag_failed {
                    state.diag_status.as_str()
                } else if state.diag_cancelled {
                    "诊断已取消，没有可显示的检查结果。"
                } else {
                    "尚未运行诊断 — 点击“开始诊断”（后台执行，可取消；离线时 DNS 项将显示未知且不扣分）。"
                };
                card(ui, palette, |ui| {
                    empty_state(ui, "✚", message);
                });
                return;
            }

            if state.diag_loaded {
                let (score, lines) =
                    crate::services::diagnostics_service::health_score(&state.diag_items);
                card(ui, palette, |ui| {
                    ui.strong(format!("健康评分：{score} / 100"));
                    ui.add(egui::ProgressBar::new((score.max(0) as f32 / 100.0).clamp(0.0, 1.0)).show_percentage());
                    ui.add_space(4.0);
                    for line in &lines {
                        ui.label(line);
                    }
                });
            } else if state.diag_failed {
                card(ui, palette, |ui| {
                    ui.strong("诊断内部错误");
                    ui.label(&state.diag_status);
                    ui.label("本次没有完整报告，请重试。");
                });
            } else {
                card(ui, palette, |ui| {
                    ui.strong("诊断已取消（部分结果）");
                    ui.label("以下仅为已完成的检查项；不计算健康评分，也不导出完整报告。");
                });
            }
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("检查明细");
                let rows: Vec<Vec<String>> = state
                    .diag_items
                    .iter()
                    .map(|it| {
                        vec![
                            it.category.clone(),
                            it.name.clone(),
                            it.level.label().to_string(),
                            it.result.clone(),
                            it.basis.clone(),
                            it.suggestion.clone(),
                        ]
                    })
                    .collect();
                let mut sel = None;
                data_table_rows(
                    ui,
                    "diag_items",
                    &["类别", "项目", "级别", "结果", "检测依据", "建议"],
                    &[
                        ColSpec::Exact(90.0),
                        ColSpec::Exact(170.0),
                        ColSpec::Exact(70.0),
                        ColSpec::Remainder(1.2),
                        ColSpec::Remainder(1.0),
                        ColSpec::Remainder(1.4),
                    ],
                    &rows,
                    &mut sel,
                );
                if state.diag_loaded && ui.button("导出明细表").with_mouse().clicked() {
                    let export_rows = rows.clone();
                    state.export_table("导出诊断明细", "diagnostics.csv", &["类别", "项目", "级别", "结果", "检测依据", "建议"], &export_rows);
                }
            });

            ui.add_space(4.0);
            ui.label(RichText::new("提示：未知表示接口不可用或离线环境，不代表故障，也不扣分。").italics());
        },
    );
}

fn export_html_report(state: &mut AppState) {
    let html = crate::services::diagnostics_service::export_report_html(&state.diag_items);
    let Some(path) = crate::platform::windows::dialogs::pick_save_file(
        "导出诊断报告",
        &[("HTML 报告", "*.html")],
        Some("toolrs-diagnostics.html"),
    ) else {
        return;
    };
    match state.write_export_bytes(&path, html.as_bytes()) {
        Ok(()) => state.notify_success(format!("已导出诊断报告：{path}")),
        Err(e) => state.notify_error(format!("导出失败：{e}")),
    }
}

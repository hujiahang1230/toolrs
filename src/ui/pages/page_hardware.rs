//! 硬件信息页：只展示真实接口数据；未获取项明确标注。

use crate::app_state::AppState;
use crate::core::events::TaskKind;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    empty_state::empty_state,
    page_scaffold::page_scaffold,
    search_box::search_box,
};
use crate::ui::theme::Palette;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "硬件信息",
        "处理器、内存、主板/BIOS、显卡、逻辑驱动器、显示器与电池的真实读取结果；不可获取项会如实标注，不虚构数值。",
        |ui| {
            ui.horizontal(|ui| {
                let running = state.task_running(state.task_ui.hardware_task);
                if ui.add_enabled(!running, egui::Button::new("开始采集")).with_mouse().clicked() {
                    state.start_hardware();
                }
                if running && ui.button("取消").with_mouse().clicked() {
                    state.cancel_task(state.task_ui.hardware_task);
                }
                search_box(ui, &mut state.hardware_filter, "筛选分组/项目/值");
                if let Some(rec) = state.tasks.snapshot().iter().find(|r| r.kind == TaskKind::Hardware && r.is_running()) {
                    ui.label(format!("{}…", rec.stage));
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                if state.hardware_rows.is_empty() {
                    empty_state(ui, "⬢", "尚未采集 — 点击“开始采集”读取硬件信息（后台执行，可取消）。");
                } else {
                    let q = state.hardware_filter.to_lowercase();
                    let rows: Vec<Vec<String>> = state
                        .hardware_rows
                        .iter()
                        .filter(|r| {
                            q.is_empty()
                                || r.group.to_lowercase().contains(&q)
                                || r.item.to_lowercase().contains(&q)
                                || r.value.to_lowercase().contains(&q)
                        })
                        .map(|r| {
                            vec![
                                r.group.clone(),
                                r.item.clone(),
                                r.value.clone(),
                                if r.available { "可用" } else { "未获取" }.into(),
                            ]
                        })
                        .collect();
                    let mut sel = None;
                    data_table_rows(
                        ui,
                        "hardware_rows",
                        &["分组", "项目", "值", "状态"],
                        &[ColSpec::Exact(140.0), ColSpec::Exact(210.0), ColSpec::Remainder(1.0), ColSpec::Exact(80.0)],
                        &rows,
                        &mut sel,
                    );
                    if ui.button("导出硬件表").with_mouse().clicked() {
                        let export_rows = rows.clone();
                        state.export_table("导出硬件信息", "hardware.csv", &["分组", "项目", "值", "状态"], &export_rows);
                    }
                }
            });
        },
    );
}

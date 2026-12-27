//! 系统信息页：系统信息 / 磁盘空间 / 当前账户三表。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.system.sys_loaded {
        state.refresh_system();
    }
    page_scaffold(
        ui,
        "系统信息",
        "操作系统、磁盘容量与当前账户的只读信息。",
        |ui| {
            ui.horizontal(|ui| {
                if ui.button("刷新").with_mouse().clicked() {
                    state.refresh_system();
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("系统信息");
                let rows: Vec<Vec<String>> = state
                    .system
                    .sys_rows
                    .iter()
                    .map(|(k, v)| vec![k.clone(), v.clone()])
                    .collect();
                let mut sel = state.system.sys_selected;
                data_table_rows(
                    ui,
                    "sys_info",
                    &["项目", "值"],
                    &[ColSpec::Exact(200.0), ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
                state.system.sys_selected = sel;
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("磁盘空间");
                let rows = state.system.disk_rows.clone();
                let mut sel = state.system.disk_selected;
                data_table_rows(
                    ui,
                    "sys_disks",
                    &[
                        "盘符",
                        "卷标",
                        "文件系统",
                        "总容量",
                        "可用",
                        "可用率",
                        "可用空间",
                    ],
                    &[
                        ColSpec::Exact(64.0),
                        ColSpec::Exact(180.0),
                        ColSpec::Exact(90.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.system.disk_selected = sel;
                if ui.button("导出磁盘表").with_mouse().clicked() {
                    let headers = [
                        "盘符",
                        "卷标",
                        "文件系统",
                        "总容量",
                        "可用",
                        "可用率",
                        "可用空间",
                    ];
                    let rows = state.system.disk_rows.clone();
                    state.export_table("导出磁盘空间", "disks.csv", &headers, &rows);
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("当前账户");
                let rows: Vec<Vec<String>> = state
                    .system
                    .who_rows
                    .iter()
                    .map(|(k, v)| vec![k.clone(), v.clone()])
                    .collect();
                let mut sel = state.system.who_selected;
                data_table_rows(
                    ui,
                    "sys_who",
                    &["项目", "值"],
                    &[ColSpec::Exact(220.0), ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
                state.system.who_selected = sel;
            });
        },
    );
}

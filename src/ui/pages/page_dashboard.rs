//! 总览页：系统摘要、内存概览、磁盘概览与快捷入口。

use crate::app_state::{AppState, PageId};
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.dash_loaded {
        state.refresh_dashboard();
    }
    page_scaffold(
        ui,
        "总览",
        "关键指标一屏总览；详细数据在各功能页。",
        |ui| {
            ui.horizontal(|ui| {
                if ui.button("刷新").clicked() {
                    state.refresh_dashboard();
                }
                if ui.button("硬件信息").clicked() {
                    state.current_page = PageId::Hardware;
                }
                if ui.button("系统诊断").clicked() {
                    state.current_page = PageId::Diagnostics;
                }
                if ui.button("实时性能").clicked() {
                    state.current_page = PageId::Performance;
                }
            });
            ui.add_space(8.0);

            let mem_text = match state.dash_memory {
                Some((total, avail, load)) => format!(
                    "已用 {}%（{} / {}，可用 {}）",
                    load,
                    crate::util::human_size(total.saturating_sub(avail)),
                    crate::util::human_size(total),
                    crate::util::human_size(avail)
                ),
                None => "未获取到（GlobalMemoryStatusEx 失败）".into(),
            };
            let mem_frac = match state.dash_memory {
                Some((_, _, load)) => (load as f32 / 100.0).clamp(0.0, 1.0),
                None => 0.0,
            };

            ui.columns(2, |cols| {
                card(&mut cols[0], palette, |ui| {
                    ui.strong("内存概览");
                    ui.add_space(4.0);
                    ui.label(&mem_text);
                    ui.add(egui::ProgressBar::new(mem_frac).show_percentage());
                    ui.label(format!(
                        "系统已运行 {}",
                        crate::util::human_uptime(state.dash_uptime)
                    ));
                    ui.add_space(4.0);
                    ui.label("建议：打开“系统诊断”查看可解释的健康评分（只读）。");
                });
                card(&mut cols[1], palette, |ui| {
                    ui.strong("快捷入口");
                    ui.add_space(4.0);
                    for (label, page) in [
                        ("占用分析", PageId::DiskUsage),
                        ("进程", PageId::Processes),
                        ("启动项", PageId::Startup),
                        ("文件搜索", PageId::FileSearch),
                    ] {
                        if ui.button(label).clicked() {
                            state.current_page = page;
                        }
                    }
                });
            });

            ui.add_space(8.0);
            card(ui, palette, |ui| {
                ui.strong("系统摘要");
                let rows: Vec<Vec<String>> = state
                    .dash_sys
                    .iter()
                    .map(|(k, v)| vec![k.clone(), v.clone()])
                    .collect();
                let mut sel = state.sys_selected;
                data_table_rows(
                    ui,
                    "dashboard_sys",
                    &["项目", "值"],
                    &[ColSpec::Exact(190.0), ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
                state.sys_selected = sel;
            });

            ui.add_space(8.0);
            card(ui, palette, |ui| {
                ui.strong("磁盘概览");
                let rows = state.dash_disks.clone();
                let mut sel = state.disk_selected;
                data_table_rows(
                    ui,
                    "dashboard_disks",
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
                        ColSpec::Exact(170.0),
                        ColSpec::Exact(100.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.disk_selected = sel;
            });
        },
    );
}

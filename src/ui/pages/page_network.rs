//! 网络页：适配器 / TCP 连接表 / 端口探测（后台任务）。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{RichText, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.net_loaded {
        state.refresh_network();
    }
    page_scaffold(
        ui,
        "网络",
        "网卡与 TCP 连接的实时快照；端口探测在后台执行。",
        |ui| {
            ui.horizontal(|ui| {
                if ui.button("刷新").with_mouse().clicked() {
                    state.refresh_network();
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("网络适配器");
                let rows: Vec<Vec<String>> = state
                    .adapters
                    .iter()
                    .map(|r| {
                        let mut cells = r.clone();
                        cells.resize(8, String::new());
                        cells
                    })
                    .collect();
                let mut sel = state.adapter_selected;
                data_table_rows(
                    ui,
                    "adapters",
                    &[
                        "索引",
                        "名称",
                        "类型",
                        "状态",
                        "地址",
                        "MAC",
                        "MTU",
                        "IP 地址",
                    ],
                    &[
                        ColSpec::Exact(50.0),
                        ColSpec::Exact(150.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(70.0),
                        ColSpec::Exact(150.0),
                        ColSpec::Exact(60.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.adapter_selected = sel;
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("TCP 连接");
                let rows: Vec<Vec<String>> = state
                    .connections
                    .iter()
                    .map(|c| {
                        vec![
                            c.proto.to_string(),
                            c.local.clone(),
                            c.remote.clone(),
                            c.state.clone(),
                            c.pid.to_string(),
                            c.name.clone(),
                        ]
                    })
                    .collect();
                let mut sel = state.connection_selected;
                data_table_rows(
                    ui,
                    "tcp_conns",
                    &["协议", "本地地址", "远程地址", "状态", "PID", "进程"],
                    &[
                        ColSpec::Exact(60.0),
                        ColSpec::Exact(220.0),
                        ColSpec::Exact(220.0),
                        ColSpec::Exact(110.0),
                        ColSpec::Exact(70.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.connection_selected = sel;
                if ui.button("导出连接表").with_mouse().clicked() {
                    let export_rows = rows.clone();
                    state.export_table(
                        "导出 TCP 连接",
                        "connections.csv",
                        &["协议", "本地地址", "远程地址", "状态", "PID", "进程"],
                        &export_rows,
                    );
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("端口探测");
                ui.horizontal(|ui| {
                    ui.label("主机：");
                    ui.add(TextEdit::singleline(&mut state.net_host).desired_width(200.0));
                    ui.label("端口：");
                    ui.add(TextEdit::singleline(&mut state.net_port).desired_width(80.0));
                    let running = state.task_running(state.task_ui.probe_task);
                    if ui
                        .add_enabled(!running, egui::Button::new("探测"))
                        .with_mouse()
                        .clicked()
                    {
                        state.start_port_probe();
                    }
                    if running && ui.button("取消").with_mouse().clicked() {
                        state.cancel_task(state.task_ui.probe_task);
                    }
                });
                ui.label(RichText::new(&state.probe_output).italics());
                if !state.probe_lines.is_empty() {
                    ui.add_space(4.0);
                    let mut lines_text = state.probe_lines.join("\n");
                    ui.add(
                        TextEdit::multiline(&mut lines_text)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY)
                            .interactive(false)
                            .font(egui::TextStyle::Monospace),
                    );
                }
            });
        },
    );
}

//! 网络工具页：Ping（后台）与 DNS 记录查询。

use crate::app_state::AppState;
use crate::tools::dns;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{ComboBox, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "网络工具",
        "ICMP Ping 与 DNS 记录查询（DnsQuery_W，绕过缓存）。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("Ping 目标（IPv4）");
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut state.ping_host).desired_width(260.0));
                    let running = state.task_running(state.task_ui.ping_task);
                    if ui
                        .add_enabled(!running, egui::Button::new("开始 Ping"))
                        .with_mouse()
                        .clicked()
                    {
                        state.start_ping();
                    }
                    if running && ui.button("取消").with_mouse().clicked() {
                        state.cancel_task(state.task_ui.ping_task);
                    }
                });
                ui.add(
                    TextEdit::multiline(&mut state.ping_output)
                        .desired_rows(7)
                        .desired_width(f32::INFINITY)
                        .interactive(false)
                        .font(egui::TextStyle::Monospace),
                );
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("DNS 查询");
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut state.dns_domain).desired_width(260.0));
                    let selected_label = dns::TYPES
                        .get(state.dns_type_idx)
                        .map(|(l, _)| *l)
                        .unwrap_or("A");
                    ComboBox::from_id_salt("dns_type_combo")
                        .selected_text(selected_label)
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for (i, (label, _)) in dns::TYPES.iter().enumerate() {
                                ui.selectable_value(&mut state.dns_type_idx, i, *label);
                            }
                        });
                    if ui.button("查询").with_mouse().clicked() {
                        state.do_dns_query();
                    }
                });
                ui.add_space(4.0);
                let rows: Vec<Vec<String>> = state
                    .dns_rows
                    .iter()
                    .map(|(t, d, ttl)| vec![t.clone(), d.clone(), ttl.clone()])
                    .collect();
                let mut sel = state.dns_selected;
                data_table_rows(
                    ui,
                    "dns_rows",
                    &["类型", "数据", "TTL（秒）"],
                    &[
                        ColSpec::Exact(90.0),
                        ColSpec::Remainder(1.0),
                        ColSpec::Exact(90.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.dns_selected = sel;
            });
        },
    );
}

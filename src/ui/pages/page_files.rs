//! 文件页：SHA-256 校验 / hosts 查看 / 环境变量只读列表。

use crate::app_state::AppState;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.files_loaded {
        state.refresh_files_page();
    }
    page_scaffold(
        ui,
        "文件",
        "SHA-256 文件校验、系统 hosts 文件查看与环境变量。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("SHA-256 文件校验");
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut state.hash_path).desired_width(520.0));
                    if ui.button("选择文件…").clicked() {
                        if let Some(path) = crate::platform::windows::dialogs::pick_open_file(
                            "选择要计算哈希的文件",
                            &[("所有文件", "*.*")],
                        ) {
                            state.hash_path = path;
                            state.hash_selected_file();
                        }
                    }
                    if ui.button("计算哈希").clicked() {
                        state.hash_selected_file();
                    }
                });
                ui.add_space(4.0);
                ui.add(
                    TextEdit::singleline(&mut state.hash_result)
                        .desired_width(f32::INFINITY)
                        .interactive(false),
                );
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("hosts 文件（只读预览）");
                    if ui.button("用记事本编辑").clicked() {
                        crate::platform::windows::dialogs::open_hosts_in_notepad();
                    }
                    if ui.button("重新读取").clicked() {
                        match crate::tools::hosts::read_hosts() {
                            Ok(text) => state.hosts_text = text,
                            Err(e) => state.notify_error(e),
                        }
                    }
                });
                ui.add(
                    TextEdit::multiline(&mut state.hosts_text)
                        .desired_rows(10)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace)
                        .interactive(false),
                );
                ui.label(
                    "规则的可视化管理请使用“Hosts 规则”页；这里的修改请用记事本（需管理员保存）。",
                );
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("环境变量（只读）");
                    if ui.button("重新读取").clicked() {
                        state.env_rows = crate::tools::env::collect(None);
                    }
                });
                let rows: Vec<Vec<String>> = state
                    .env_rows
                    .iter()
                    .map(|(k, v)| vec![k.clone(), v.clone()])
                    .collect();
                let mut sel = None;
                data_table_rows(
                    ui,
                    "env_rows",
                    &["名称", "值"],
                    &[ColSpec::Exact(260.0), ColSpec::Remainder(1.0)],
                    &rows,
                    &mut sel,
                );
            });
        },
    );
}

//! 隐私清理页：10 类痕迹勾选、扫描估算、二次确认清理。

use crate::app_state::{AppState, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::privacy::Pv;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{card::card, page_scaffold::page_scaffold};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "隐私清理",
        "勾选要清理的类别；清理前会二次确认，文件类只删内容保留目录，被占用项自动跳过。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("清理类别（默认全选）");
                ui.columns(2, |cols| {
                    for col in 0..2 {
                        ui_in_col(&mut cols[col], state, col);
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("扫描所选").with_mouse().clicked() {
                        scan_picked(state);
                    }
                    if ui.button("立即清理…").with_mouse().clicked() {
                        clean_picked(state);
                    }
                    ui.label("清理后无法恢复；请先扫描确认范围。");
                });
            });
            ui.add_space(8.0);
            card(ui, palette, |ui| {
                ui.strong("结果");
                ui.add(
                    TextEdit::multiline(&mut state.privacy_output)
                        .desired_rows(10)
                        .desired_width(f32::INFINITY)
                        .interactive(false)
                        .font(egui::TextStyle::Monospace),
                );
            });
        },
    );
}

fn ui_in_col(ui: &mut Ui, state: &mut AppState, col: usize) {
    for row in 0..5 {
        let idx = col * 5 + row;
        if let Some(pv) = Pv::ALL.get(idx) {
            ui.checkbox(&mut state.pv_checked[idx], pv.label());
        }
    }
}

fn picked(state: &AppState) -> Vec<Pv> {
    Pv::ALL
        .iter()
        .zip(state.pv_checked.iter())
        .filter(|(_, on)| **on)
        .map(|(pv, _)| *pv)
        .collect()
}

fn scan_picked(state: &mut AppState) {
    let picked = picked(state);
    if picked.is_empty() {
        state.notify_info("请至少勾选一个类别");
        return;
    }
    let mut lines = Vec::new();
    for pv in picked {
        match pv.scan() {
            Ok(Some((n, bytes))) => {
                let size = if bytes > 0 {
                    format!("{:.1} MB", bytes as f64 / 1048576.0)
                } else {
                    "—".into()
                };
                lines.push(format!("· {}：{} 项，{}", pv.label(), n, size));
            }
            Ok(None) => lines.push(format!("· {}：无法预估（清理时直接执行）", pv.label())),
            Err(e) => lines.push(format!("· {}：扫描失败 — {e}", pv.label())),
        }
    }
    state.privacy_output = lines.join("\n");
}

fn clean_picked(state: &mut AppState) {
    let picked = picked(state);
    if picked.is_empty() {
        state.notify_info("请至少勾选一个类别");
        return;
    }
    let names: Vec<&str> = picked.iter().map(|p| p.label()).collect();
    state.request_confirm(
        OperationRequest::new(
            "清理隐私痕迹",
            format!(
                "确定清理以下 {} 项吗？\n\n{}\n\n清理后无法恢复。",
                picked.len(),
                names.join("、")
            ),
            OperationRisk::Destructive,
            false,
        ),
        "不会删除程序或系统文件本身之外的个人痕迹以外的其它数据；被占用项会跳过并报告。",
        PendingAction::CleanPrivacy { picked },
    );
}

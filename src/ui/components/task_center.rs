//! 任务中心（plan-2 §6/§9）：统一查看后台任务（状态/进度/取消）+ 最近通知。
//! 数据来自 TaskManager 快照与 NotificationCenter 历史，窗口关闭不影响后台任务。

use crate::app_state::AppState;
use crate::core::task_manager::TaskState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::status_badge::{status_badge, BadgeKind};
use crate::ui::theme::Palette;
use eframe::egui;
use egui::{RichText, ScrollArea, Vec2, Window};

pub fn show_task_center(ctx: &egui::Context, state: &mut AppState, palette: &Palette) {
    if !state.task_ui.show_task_center {
        return;
    }
    let records = state.tasks.snapshot();
    let recent: Vec<String> = state
        .global_ui
        .notifications
        .items()
        .take(6)
        .map(|n| {
            if n.message.is_empty() {
                format!("{}：{}", n.level.label(), n.title)
            } else {
                format!("{}：{} — {}", n.level.label(), n.title, n.message)
            }
        })
        .collect();

    let mut cancel_ids: Vec<u64> = Vec::new();
    let mut close = false;
    Window::new("任务中心")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(540.0);
            ui.set_max_width(680.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("后台任务").strong().size(15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").with_mouse().clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            if records.is_empty() {
                crate::ui::components::empty_state::empty_state(
                    ui,
                    "▥",
                    "暂无任务记录 — 文件扫描、诊断等后台任务会显示在这里。",
                );
            } else {
                ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for r in records.iter().rev() {
                        let (kind, text) = match r.state {
                            TaskState::Running => (BadgeKind::Info, "运行中"),
                            TaskState::Succeeded => (BadgeKind::Success, "成功"),
                            TaskState::Failed => (BadgeKind::Danger, "失败"),
                            TaskState::Cancelled => (BadgeKind::Neutral, "已取消"),
                        };
                        let mut cancel_this = false;
                        ui.horizontal(|ui| {
                            status_badge(ui, palette, kind, text);
                            ui.label(RichText::new(&r.name).strong());
                            ui.label(RichText::new(r.kind.label()).small());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if r.is_running()
                                        && ui.small_button("取消").with_mouse().clicked()
                                    {
                                        cancel_this = true;
                                    }
                                },
                            );
                        });
                        if cancel_this {
                            cancel_ids.push(r.id);
                        }
                        ui.label(format!("阶段：{} · 已用 {}", r.stage, r.elapsed_text()));
                        if let Some(p) = r.percent {
                            ui.add(egui::ProgressBar::new(p.clamp(0.0, 1.0)).show_percentage());
                        }
                        if !r.message.is_empty() {
                            ui.label(RichText::new(&r.message).small());
                        }
                        ui.separator();
                    }
                });
            }
            ui.add_space(4.0);
            ui.label(RichText::new("最近通知").strong());
            if recent.is_empty() {
                ui.label(RichText::new("暂无通知").small());
            } else {
                for line in &recent {
                    ui.label(RichText::new(line).small());
                }
            }
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("关闭").with_mouse().clicked() {
                    close = true;
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });

    for id in cancel_ids {
        state.cancel_task(id);
    }
    if close {
        state.task_ui.close_task_center();
    }
}

//! Toast 轻提示层：右下角卡片队列（最多 4 条、自动消失、可关闭）。

use crate::core::notification::{Notification, NotificationLevel};
use eframe::egui;
use egui::{Color32, Frame, Margin, RichText, Stroke, Vec2, Window};
use std::time::{Duration, Instant};

const MAX_VISIBLE: usize = 4;

pub struct ToastState {
    visible: Vec<(Notification, Instant)>,
}

impl Default for ToastState {
    fn default() -> Self {
        Self {
            visible: Vec::new(),
        }
    }
}

impl ToastState {
    pub fn push(&mut self, item: Notification) {
        if self.visible.len() >= MAX_VISIBLE {
            self.visible.remove(0);
        }
        self.visible.push((item, Instant::now()));
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.visible.retain(|(item, since)| {
            let ttl = match item.level {
                NotificationLevel::Error => Duration::from_secs(6),
                NotificationLevel::Warning => Duration::from_millis(4500),
                _ => Duration::from_secs(3),
            };
            now.duration_since(*since) < ttl
        });
        if self.visible.is_empty() {
            return;
        }
        let mut close_idx: Option<usize> = None;
        let mut y_offset = 0.0f32;
        let visible = std::mem::take(&mut self.visible);
        for (idx, (item, _since)) in visible.iter().enumerate() {
            let accent = match item.level {
                NotificationLevel::Success => Color32::from_rgb(0x10, 0x7C, 0x10),
                NotificationLevel::Warning => Color32::from_rgb(0x9D, 0x5D, 0x00),
                NotificationLevel::Error => Color32::from_rgb(0xC4, 0x2B, 0x1C),
                NotificationLevel::Info => Color32::from_rgb(0x0F, 0x6C, 0xBD),
            };
            Window::new(format!("toast-{idx}"))
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .movable(false)
                .anchor(
                    egui::Align2::RIGHT_BOTTOM,
                    Vec2::new(-12.0, -12.0 - y_offset),
                )
                .frame(
                    Frame::NONE
                        .fill(ctx.style_of(ctx.theme()).visuals.window_fill)
                        .stroke(Stroke::new(1.0, accent))
                        .corner_radius(8)
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |ui: &mut egui::Ui| {
                    ui.set_min_width(260.0);
                    ui.set_max_width(340.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(match item.level {
                                NotificationLevel::Success => "✓",
                                NotificationLevel::Warning => "⚠",
                                NotificationLevel::Error => "✕",
                                NotificationLevel::Info => "ℹ",
                            })
                            .color(accent)
                            .strong(),
                        );
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&item.title).strong());
                            if !item.message.is_empty() {
                                ui.label(RichText::new(&item.message).small());
                            }
                        });
                        if ui.small_button("×").clicked() {
                            close_idx = Some(idx);
                        }
                    });
                });
            y_offset += 72.0;
        }
        self.visible = visible;
        if let Some(i) = close_idx {
            if i < self.visible.len() {
                self.visible.remove(i);
            }
        }
    }
}

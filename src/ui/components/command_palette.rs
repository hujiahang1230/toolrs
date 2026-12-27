//! 全局命令面板（plan-2 §9，Ctrl+K）：搜索页面并跳转，带收藏星标。
//! 匹配逻辑在 app_state::match_pages（纯函数，可测）；本组件只负责交互。

use crate::app_state::{match_pages, AppState, PageId};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::theme::Palette;
use eframe::egui;
use egui::{RichText, ScrollArea, Vec2, Window};

pub fn show_command_palette(ctx: &egui::Context, state: &mut AppState, palette: &Palette) {
    if !state.global_ui.show_command_palette {
        return;
    }
    let matches = match_pages(&state.global_ui.command_query);
    let mut chosen: Option<PageId> = None;
    let mut close = false;

    Window::new("全局搜索")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, -120.0))
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(540.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.global_ui.command_query)
                    .hint_text("搜索页面（名称 / 分组 / 关键词，如 ping、进程、注册表）")
                    .desired_width(360.0),
            );
            if state.global_ui.command_focus_pending {
                state.global_ui.command_focus_pending = false;
                resp.request_focus();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(p) = matches.first() {
                    chosen = Some(*p);
                }
            }
            ui.add_space(6.0);
            ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                if matches.is_empty() {
                    ui.label("无匹配页面");
                }
                for page in &matches {
                    let page = *page;
                    let mut pick = false;
                    let mut toggle_fav = false;
                    ui.horizontal(|ui| {
                        if ui
                            .button(format!("{}  {}", page.icon(), page.label()))
                            .with_mouse()
                            .clicked()
                        {
                            pick = true;
                        }
                        ui.label(
                            RichText::new(page.group())
                                .small()
                                .color(palette.text_secondary),
                        );
                        let star = if state.is_favorite(page) {
                            "★"
                        } else {
                            "☆"
                        };
                        if ui
                            .small_button(star)
                            .on_hover_text("收藏/取消收藏")
                            .with_mouse()
                            .clicked()
                        {
                            toggle_fav = true;
                        }
                    });
                    if pick {
                        chosen = Some(page);
                    }
                    if toggle_fav {
                        state.toggle_favorite(page);
                    }
                }
            });
        });

    if let Some(page) = chosen {
        state.navigate_to(page);
        state.global_ui.close_command_palette();
    }
    if close {
        state.global_ui.close_command_palette();
    }
}

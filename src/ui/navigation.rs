//! 左侧导航：收藏 / 最近使用 + 分组导航 + 展开/收起（plan-2 §3.3/§9）。
//! 收藏与最近使用持久化在偏好中（settings.recent_pages/favorite_pages）。

use crate::app_state::{AppState, PageId};
use eframe::egui::{self, Button, RichText, Ui};

pub fn show_navigation(ui: &mut Ui, state: &mut AppState) {
    let collapsed = state.sidebar_collapsed;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if !collapsed {
                ui.label(RichText::new("ToolRS").strong().size(17.0));
            }
            if ui
                .small_button(if collapsed { "»" } else { "«" })
                .on_hover_text(if collapsed {
                    "展开侧栏"
                } else {
                    "收起侧栏"
                })
                .clicked()
            {
                state.sidebar_collapsed = !state.sidebar_collapsed;
                state.prefs.sidebar_collapsed = state.sidebar_collapsed;
                state.prefs_dirty = true;
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !collapsed {
                    if !state.favorite_pages.is_empty() {
                        section_title(ui, "收藏");
                        for page in state.favorite_pages.clone() {
                            nav_item(ui, state, page, false);
                        }
                        ui.add_space(6.0);
                    }
                    if !state.recent_pages.is_empty() {
                        section_title(ui, "最近使用");
                        for page in state.recent_pages.clone() {
                            nav_item(ui, state, page, false);
                        }
                        ui.add_space(6.0);
                    }
                }
                let mut last_group = "";
                for page in PageId::ALL {
                    let group = page.group();
                    if group != last_group {
                        last_group = group;
                        if !collapsed {
                            section_title(ui, group);
                        } else {
                            ui.separator();
                        }
                    }
                    nav_item(ui, state, page, collapsed);
                }
            });
    });
}

fn section_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .small()
            .strong()
            .color(ui.visuals().weak_text_color.unwrap_or(egui::Color32::GRAY)),
    );
    ui.add_space(2.0);
}

fn nav_item(ui: &mut Ui, state: &mut AppState, page: PageId, collapsed: bool) {
    let selected = state.current_page == page;
    if collapsed {
        let mut btn = Button::new(RichText::new(page.icon()).strong().size(17.0));
        if selected {
            btn = btn.fill(ui.visuals().selection.bg_fill);
        }
        let resp = ui.add_sized([ui.available_width(), 30.0], btn);
        resp.clone().on_hover_text(page.label());
        if resp.clicked() {
            state.navigate_to(page);
        }
    } else {
        let mut btn = Button::new(
            RichText::new(format!("{}  {}", page.icon(), page.label()))
                .strong()
                .size(14.0),
        );
        if selected {
            btn = btn.fill(ui.visuals().selection.bg_fill);
        }
        let mut clicked = false;
        let mut toggle_fav = false;
        ui.horizontal(|ui| {
            // 在行内实测可用宽度并为星标预留 40px（按钮约 28px + 间距）：
            // 此前在 horizontal 之外测宽，ScrollArea 内容宽度可超出侧栏面板，
            // 导致主按钮与星标被面板边缘截断（真机截图证实）。
            let avail = ui.available_width();
            let resp = ui.add_sized([(avail - 40.0).max(40.0), 30.0], btn);
            if resp.clicked() {
                clicked = true;
            }
            let star = if state.is_favorite(page) {
                "★"
            } else {
                "☆"
            };
            if ui
                .small_button(star)
                .on_hover_text("收藏/取消收藏")
                .clicked()
            {
                toggle_fav = true;
            }
        });
        if clicked {
            state.navigate_to(page);
        }
        if toggle_fav {
            state.toggle_favorite(page);
        }
    }
    ui.add_space(1.0);
}

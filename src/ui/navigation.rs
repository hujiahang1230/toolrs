//! 左侧模块化导航：八个可折叠模块 + 可选快捷入口。
//! 收藏与最近使用仍持久化在偏好中，但默认收起，避免与模块列表重复占用空间。

use crate::app_state::{AppState, PageId};
use eframe::egui::{self, Button, RichText, Ui};

#[derive(Clone, Copy)]
struct NavGroup {
    title: &'static str,
    icon: &'static str,
}

const NAV_GROUPS: [NavGroup; 8] = [
    NavGroup {
        title: "总览",
        icon: "⌂",
    },
    NavGroup {
        title: "系统",
        icon: "▦",
    },
    NavGroup {
        title: "进程和服务",
        icon: "≣",
    },
    NavGroup {
        title: "网络",
        icon: "◎",
    },
    NavGroup {
        title: "文件",
        icon: "▤",
    },
    NavGroup {
        title: "系统配置",
        icon: "⚙",
    },
    NavGroup {
        title: "工具",
        icon: "✦",
    },
    NavGroup {
        title: "帮助与设置",
        icon: "?",
    },
];

impl NavGroup {
    fn pages(self) -> Vec<PageId> {
        PageId::ALL
            .into_iter()
            .filter(|page| page.group() == self.title)
            .collect()
    }
}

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
                if collapsed {
                    show_collapsed_modules(ui, state);
                    return;
                }

                // 快捷入口默认收起，保留功能但不与模块列表重复显示。
                let shortcuts_open = state.nav_shortcuts_open;
                if ui
                    .button(format!(
                        "{}  快捷入口",
                        if shortcuts_open { "▾" } else { "▸" }
                    ))
                    .on_hover_text("展开或收起收藏与最近使用")
                    .clicked()
                {
                    state.nav_shortcuts_open = !shortcuts_open;
                }
                if state.nav_shortcuts_open {
                    let favorites = state.favorite_pages.clone();
                    let recent = state.recent_pages.clone();
                    shortcut_list(ui, state, "收藏", &favorites, "暂无收藏");
                    shortcut_list(ui, state, "最近使用", &recent, "暂无最近使用");
                    ui.add_space(4.0);
                }

                ui.separator();
                for group in NAV_GROUPS {
                    let pages = group.pages();
                    if pages.len() == 1 {
                        // 单页模块直接导航，避免“总览”标题与子页重复。
                        let page = pages[0];
                        let selected = state.current_page == page;
                        let mut button = Button::new(
                            RichText::new(format!("{}  {}", group.icon, group.title))
                                .strong()
                                .size(14.0),
                        );
                        if selected {
                            button = button.fill(ui.visuals().selection.bg_fill);
                        }
                        if ui.add_sized([ui.available_width(), 30.0], button).clicked() {
                            state.navigate_to(page);
                        }
                        ui.add_space(2.0);
                        continue;
                    }
                    let expanded = state.expanded_nav_group.as_deref() == Some(group.title);
                    let selected = pages.contains(&state.current_page);
                    let mut header = Button::new(
                        RichText::new(format!(
                            "{}  {}  {}",
                            if expanded { "▾" } else { "▸" },
                            group.icon,
                            group.title
                        ))
                        .strong()
                        .size(14.0),
                    );
                    if selected {
                        header = header.fill(ui.visuals().selection.bg_fill);
                    }
                    if ui
                        .add_sized([ui.available_width(), 30.0], header)
                        .on_hover_text("点击展开或收起此模块")
                        .clicked()
                    {
                        // 手风琴式展示：一次只展开一个模块，点击当前模块可全部收起。
                        state.expanded_nav_group = if expanded {
                            None
                        } else {
                            Some(group.title.to_string())
                        };
                    }
                    if expanded {
                        for page in pages {
                            nav_item(ui, state, page, false);
                        }
                    }
                    ui.add_space(2.0);
                }
            });
    });
}

fn show_collapsed_modules(ui: &mut Ui, state: &mut AppState) {
    for group in NAV_GROUPS {
        let pages = group.pages();
        let selected = pages.contains(&state.current_page);
        let mut button = Button::new(RichText::new(group.icon).strong().size(17.0));
        if selected {
            button = button.fill(ui.visuals().selection.bg_fill);
        }
        let response = ui
            .add_sized([ui.available_width(), 32.0], button)
            .on_hover_text(group.title);
        if response.clicked() {
            if pages.len() == 1 {
                state.navigate_to(pages[0]);
            } else {
                state.sidebar_collapsed = false;
                state.prefs.sidebar_collapsed = false;
                state.prefs_dirty = true;
                state.expanded_nav_group = Some(group.title.to_string());
            }
        }
        ui.add_space(2.0);
    }
}

fn shortcut_list(
    ui: &mut Ui,
    state: &mut AppState,
    title: &str,
    pages: &[PageId],
    empty_text: &str,
) {
    section_title(ui, title);
    if pages.is_empty() {
        ui.label(
            RichText::new(empty_text)
                .small()
                .color(ui.visuals().weak_text_color.unwrap_or(egui::Color32::GRAY)),
        );
        return;
    }
    for &page in pages {
        let selected = state.current_page == page;
        let mut button = Button::new(RichText::new(format!("{}  {}", page.icon(), page.label())));
        if selected {
            button = button.fill(ui.visuals().selection.bg_fill);
        }
        if ui.add_sized([ui.available_width(), 28.0], button).clicked() {
            state.navigate_to(page);
        }
    }
    ui.add_space(4.0);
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
            // 在行内实测可用宽度并为星标预留 40px，避免按钮被侧栏边缘截断。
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_cover_every_page_exactly_once() {
        let mut grouped = Vec::new();
        for group in NAV_GROUPS {
            grouped.extend(group.pages());
        }
        let mut all = PageId::ALL.to_vec();
        grouped.sort_by_key(|page| page.key());
        all.sort_by_key(|page| page.key());
        assert_eq!(grouped, all);
    }
}

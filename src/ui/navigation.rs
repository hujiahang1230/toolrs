//! 左侧模块化导航：统一左对齐的模块标题、子页和快捷入口。
//! 收藏与最近使用仍持久化在偏好中，但默认收起，避免与模块列表重复占用空间。

use crate::app_state::{AppState, PageId};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::theme::Palette;
use eframe::egui::{self, Button, Color32, CornerRadius, RichText, Stroke, Ui};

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

const GROUP_ROW_H: f32 = 38.0;
const PAGE_ROW_H: f32 = 34.0;
const SHORTCUT_ROW_H: f32 = 30.0;
const COLLAPSED_ROW_H: f32 = 38.0;
const NAV_RADIUS: u8 = 9;

impl NavGroup {
    fn pages(self) -> Vec<PageId> {
        PageId::ALL
            .into_iter()
            .filter(|page| page.group() == self.title)
            .collect()
    }
}

/// 导航按钮使用右侧占位文本，让主文字左对齐，而不是默认居中。
fn nav_button(
    text: RichText,
    trailing: &'static str,
    selected: bool,
    palette: &Palette,
) -> Button<'static> {
    let foreground = if selected {
        palette.nav_selected_fg
    } else {
        palette.text_primary
    };
    let trailing = RichText::new(trailing).size(12.0).color(foreground);
    let mut button = Button::new(text.color(foreground))
        .right_text(trailing)
        .corner_radius(CornerRadius::same(NAV_RADIUS))
        .selected(selected);
    if selected {
        button = button
            .fill(palette.nav_selected)
            .stroke(Stroke::new(1.0, palette.glass_stroke));
    } else {
        button = button.frame(true).stroke(Stroke::NONE);
    }
    button
}

fn icon_button(text: RichText, selected: bool, palette: &Palette) -> Button<'static> {
    let foreground = if selected {
        palette.nav_selected_fg
    } else {
        palette.text_primary
    };
    let mut button = Button::new(text.color(foreground))
        .small()
        .corner_radius(CornerRadius::same(NAV_RADIUS))
        .selected(selected);
    if selected {
        button = button.fill(palette.nav_selected);
    } else {
        button = button.frame(true).stroke(Stroke::NONE);
    }
    button
}

/// 页面按钮的统一鼠标交互：左键导航，右键提供收藏和复制操作。
fn page_mouse_response(response: egui::Response, state: &mut AppState, page: PageId) -> bool {
    let favorite = state.is_favorite(page);
    let response = response
        .with_mouse()
        .on_hover_text(format!("打开 {}（右键打开操作菜单）", page.label()));
    let clicked = response.clicked();
    let mut toggle_favorite = false;
    let mut copy_label = false;
    response.context_menu(|ui| {
        if ui
            .button(if favorite { "取消收藏" } else { "收藏" })
            .with_mouse()
            .clicked()
        {
            toggle_favorite = true;
            ui.close();
        }
        if ui.button("复制页面名称").with_mouse().clicked() {
            copy_label = true;
            ui.close();
        }
    });

    if toggle_favorite {
        state.toggle_favorite(page);
        let favorite = state.is_favorite(page);
        state.set_status(format!(
            "{}：{}",
            page.label(),
            if favorite {
                "已收藏"
            } else {
                "已取消收藏"
            }
        ));
    }
    if copy_label {
        match crate::platform::windows::clipboard::set_text(page.label()) {
            Ok(()) => state.set_status(format!("已复制页面名称：{}", page.label())),
            Err(error) => state.set_status(format!("复制页面名称失败：{error}")),
        }
    }
    clicked
}

pub fn show_navigation(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    // 只覆盖当前侧栏的按钮背景；全局控件继续使用主题中的玻璃表面。
    {
        let style = ui.style_mut();
        style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        style.visuals.widgets.hovered.weak_bg_fill = palette.nav_hover;
        style.visuals.widgets.active.weak_bg_fill = palette.nav_selected;
    }

    let collapsed = state.navigation.sidebar_collapsed;
    ui.vertical(|ui| {
        ui.add_space(2.0);
        show_brand(ui, state, palette);
        ui.add_space(12.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if collapsed {
                    show_collapsed_modules(ui, state, palette);
                    return;
                }

                show_quick_access(ui, state, palette);
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                show_modules(ui, state, palette);
            });
    });
}

fn show_brand(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    let collapsed = state.navigation.sidebar_collapsed;
    ui.horizontal(|ui| {
        if collapsed {
            ui.label(RichText::new("T").strong().size(18.0).color(palette.accent));
        } else {
            ui.label(
                RichText::new("ToolRS")
                    .strong()
                    .size(19.0)
                    .color(palette.text_primary),
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = icon_button(
                RichText::new(if collapsed { "»" } else { "«" }).size(14.0),
                false,
                palette,
            );
            if ui
                .add_sized([28.0, 28.0], button)
                .on_hover_text(if collapsed {
                    "展开侧栏"
                } else {
                    "收起侧栏"
                })
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                state.set_sidebar_collapsed(!state.navigation.sidebar_collapsed);
            }
        });
    });
}

fn show_quick_access(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    let shortcuts_open = state.navigation.nav_shortcuts_open;
    let button = nav_button(
        RichText::new("★  快捷入口").size(13.0),
        if shortcuts_open { "⌃" } else { "⌄" },
        shortcuts_open,
        palette,
    );
    let response = ui
        .add_sized([ui.available_width(), 34.0], button)
        .on_hover_text("展开或收起收藏与最近使用")
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        let opening = !state.navigation.nav_shortcuts_open;
        state.navigation.nav_shortcuts_open = opening;
        state.set_status(if opening {
            "已展开快捷入口"
        } else {
            "已收起快捷入口"
        });
    }

    if state.navigation.nav_shortcuts_open {
        ui.add_space(4.0);
        let favorites = state.navigation.favorite_pages.clone();
        let recent = state.navigation.recent_pages.clone();
        shortcut_list(ui, state, "收藏", &favorites, "暂无收藏", palette);
        shortcut_list(ui, state, "最近使用", &recent, "暂无最近使用", palette);
    }
}

fn show_modules(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    section_title(ui, "功能模块", palette);
    ui.add_space(6.0);

    for (index, group) in NAV_GROUPS.into_iter().enumerate() {
        let pages = group.pages();
        if pages.len() == 1 {
            // 单页模块直接导航，避免“总览”标题与子页重复。
            let page = pages[0];
            let selected = state.navigation.current_page == page;
            let button = nav_button(
                RichText::new(format!("{}  {}", group.icon, group.title))
                    .strong()
                    .size(14.0),
                "",
                selected,
                palette,
            );
            let response = ui.add_sized([ui.available_width(), GROUP_ROW_H], button);
            if page_mouse_response(response, state, page) {
                state.navigate_to(page);
                state.set_status(format!("已打开：{}", page.label()));
            }
        } else {
            let expanded = state.navigation.expanded_nav_group.as_deref() == Some(group.title);
            let selected = pages.contains(&state.navigation.current_page);
            let header = nav_button(
                RichText::new(format!("{}  {}", group.icon, group.title))
                    .strong()
                    .size(14.0),
                if expanded { "⌄" } else { "›" },
                // 展开时由子页承担当前位置高亮，避免双层同时抢眼。
                selected && !expanded,
                palette,
            );
            let response = ui
                .add_sized([ui.available_width(), GROUP_ROW_H], header)
                .on_hover_text("点击展开或收起此模块")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                // 手风琴式展示：一次只展开一个模块，点击当前模块可全部收起。
                state.navigation.expanded_nav_group = if expanded {
                    None
                } else {
                    Some(group.title.to_string())
                };
                state.set_status(format!(
                    "{}模块：{}",
                    group.title,
                    if expanded { "已收起" } else { "已展开" }
                ));
            }
            if expanded {
                ui.add_space(3.0);
                for page in pages {
                    nav_item(ui, state, page, palette);
                }
            }
        }

        if index + 1 < NAV_GROUPS.len() {
            ui.add_space(4.0);
        }
    }
}

fn show_collapsed_modules(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    for group in NAV_GROUPS {
        let pages = group.pages();
        let selected = pages.contains(&state.navigation.current_page);
        let button = icon_button(
            RichText::new(group.icon).strong().size(18.0),
            selected,
            palette,
        );
        let response = ui
            .add_sized([ui.available_width(), COLLAPSED_ROW_H], button)
            .on_hover_text(group.title)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            if pages.len() == 1 {
                state.navigate_to(pages[0]);
            }
            state.set_sidebar_collapsed(false);
            state.navigation.expanded_nav_group = Some(group.title.to_string());
            state.set_status(format!("已打开模块：{}", group.title));
        }
        ui.add_space(4.0);
    }
}

fn shortcut_list(
    ui: &mut Ui,
    state: &mut AppState,
    title: &str,
    pages: &[PageId],
    empty_text: &str,
    palette: &Palette,
) {
    section_title(ui, title, palette);
    if pages.is_empty() {
        ui.label(
            RichText::new(empty_text)
                .small()
                .color(palette.text_secondary),
        );
        ui.add_space(4.0);
        return;
    }
    for &page in pages {
        let selected = state.navigation.current_page == page;
        let button = nav_button(
            RichText::new(format!("{}  {}", page.icon(), page.label())).size(13.0),
            "",
            selected,
            palette,
        );
        let response = ui.add_sized([ui.available_width(), SHORTCUT_ROW_H], button);
        if page_mouse_response(response, state, page) {
            state.navigate_to(page);
            state.set_status(format!("已打开：{}", page.label()));
        }
    }
    ui.add_space(4.0);
}

fn section_title(ui: &mut Ui, text: &str, palette: &Palette) {
    ui.label(
        RichText::new(text)
            .small()
            .strong()
            .color(palette.text_secondary),
    );
    ui.add_space(2.0);
}

fn nav_item(ui: &mut Ui, state: &mut AppState, page: PageId, palette: &Palette) {
    let selected = state.navigation.current_page == page;
    let mut clicked = false;
    let mut toggle_fav = false;
    ui.horizontal(|ui| {
        // 统一子项缩进，并将收藏按钮固定在右侧，避免文字与星号挤在一起。
        ui.add_space(10.0);
        let avail = ui.available_width();
        let button = nav_button(
            RichText::new(format!("{}  {}", page.icon(), page.label()))
                .strong()
                .size(13.0),
            "",
            selected,
            palette,
        );
        let response = ui.add_sized([(avail - 34.0).max(40.0), PAGE_ROW_H], button);
        if page_mouse_response(response, state, page) {
            clicked = true;
        }

        let favorite = state.is_favorite(page);
        let star = if favorite { "★" } else { "☆" };
        let star_color = if favorite {
            palette.warning
        } else {
            palette.text_secondary
        };
        let star_button = Button::new(RichText::new(star).size(13.0).color(star_color))
            .frame(false)
            .small()
            .corner_radius(CornerRadius::same(5));
        if ui
            .add_sized([26.0, 26.0], star_button)
            .on_hover_text(if favorite { "取消收藏" } else { "收藏" })
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            toggle_fav = true;
        }
    });
    if clicked {
        state.navigate_to(page);
        state.set_status(format!("已打开：{}", page.label()));
    }
    if toggle_fav {
        state.toggle_favorite(page);
        let favorite = state.is_favorite(page);
        state.set_status(format!(
            "{}：{}",
            page.label(),
            if favorite {
                "已收藏"
            } else {
                "已取消收藏"
            }
        ));
    }
    ui.add_space(2.0);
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

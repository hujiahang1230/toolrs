//! 左侧导航：分组（总览/系统/进程与服务/网络/文件/系统配置/工具/帮助与设置）+ 展开/收起。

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
                let mut last_group = "";
                for page in PageId::ALL {
                    let group = page.group();
                    if group != last_group {
                        last_group = group;
                        if !collapsed {
                            ui.label(RichText::new(group).small().strong());
                            ui.add_space(2.0);
                        } else {
                            ui.separator();
                        }
                    }
                    let selected = state.current_page == page;
                    let label = if collapsed {
                        page.icon().to_string()
                    } else {
                        format!("{}  {}", page.icon(), page.label())
                    };
                    let mut btn = Button::new(RichText::new(label).strong().size(if collapsed {
                        17.0
                    } else {
                        14.0
                    }));
                    if selected {
                        btn = btn.fill(ui.visuals().selection.bg_fill);
                    }
                    let resp = ui.add_sized([ui.available_width(), 30.0], btn);
                    if collapsed {
                        // 悬停提示页面名
                        resp.clone().on_hover_text(page.label());
                    }
                    if resp.clicked() {
                        state.current_page = page;
                    }
                    ui.add_space(1.0);
                }
            });
    });
}

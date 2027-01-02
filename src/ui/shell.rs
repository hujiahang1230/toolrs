//! 主窗口外壳：侧栏 + 顶栏 + 状态栏 + 中央页面区；页面切换钩子（性能停表、剪贴板监听）集中在此。

use crate::app_state::{AppState, PageId};
use crate::ui::pages;
use crate::ui::theme::{
    Palette, FOOTER_H, HEADER_H, PAGE_MARGIN, SIDEBAR_W, SIDEBAR_W_COLLAPSED, SIDEBAR_W_MAX,
    SIDEBAR_W_MIN,
};
use eframe::egui::{self, Frame, Margin, ScrollArea, Stroke, Ui};

pub fn show_shell(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    // 左侧导航：展开模式可拖动右侧边框调整宽度；折叠与展开使用不同 ID，
    // 避免折叠时覆盖先前调整好的展开宽度。
    let collapsed = state.navigation.sidebar_collapsed;
    let panel_id = if collapsed {
        "sidebar_collapsed"
    } else {
        "sidebar_expanded"
    };
    let panel = egui::Panel::left(panel_id).frame(
        Frame::NONE
            .fill(palette.sidebar_bg)
            .stroke(Stroke::new(1.0, palette.glass_stroke))
            .inner_margin(Margin::same(10)),
    );
    let panel = if collapsed {
        panel.exact_size(SIDEBAR_W_COLLAPSED).resizable(false)
    } else {
        panel
            .default_size(SIDEBAR_W)
            .min_size(SIDEBAR_W_MIN)
            .max_size(SIDEBAR_W_MAX)
            .resizable(true)
    };
    panel.show(ui, |ui| {
        crate::ui::navigation::show_navigation(ui, state, palette);
    });

    // 顶部栏
    egui::Panel::top("header")
        .exact_size(HEADER_H)
        .resizable(false)
        .frame(
            Frame::NONE
                .fill(palette.page_bg)
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(ui, |ui| {
            crate::ui::header::show_header(ui, state);
        });

    // 底部状态栏
    if state.prefs.show_status_bar {
        egui::Panel::bottom("footer")
            .exact_size(FOOTER_H)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(palette.sidebar_bg)
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                crate::ui::footer::show_footer(ui, state);
            });
    }

    // 中央页面区（最后添加）
    egui::CentralPanel::default()
        .frame(
            Frame::NONE
                .fill(palette.page_bg)
                .inner_margin(Margin::same(PAGE_MARGIN as i8)),
        )
        .show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_page(ui, state, palette);
                    if let Some(message) = crate::ui::components::mouse::take_status(ui.ctx()) {
                        state.set_status(message);
                    }
                });
        });

    // 剪贴板监听有效开关 = 偏好开关 && 当前在剪贴板页（离开本页停止监听）
    let clip_on =
        state.prefs.clipboard_listening && state.navigation.current_page == PageId::Clipboard;
    if let Some(w) = &state.clipboard_watcher {
        if w.is_enabled() != clip_on {
            w.set_enabled(clip_on);
        }
    }
}

fn show_page(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    match state.navigation.current_page {
        PageId::Dashboard => pages::page_dashboard::show(ui, state, palette),
        PageId::System => pages::page_system::show(ui, state, palette),
        PageId::Hardware => pages::page_hardware::show(ui, state, palette),
        PageId::Diagnostics => pages::page_diagnostics::show(ui, state, palette),
        PageId::Performance => pages::page_performance::show(ui, state, palette),
        PageId::Processes => pages::page_processes::show(ui, state, palette),
        PageId::Services => pages::page_services::show(ui, state, palette),
        PageId::Network => pages::page_network::show(ui, state, palette),
        PageId::Wifi => pages::page_wifi::show(ui, state, palette),
        PageId::NetworkTools => pages::page_network_tools::show(ui, state, palette),
        PageId::Registry => pages::page_registry::show(ui, state, palette),
        PageId::Screenshot => pages::page_screenshot::show(ui, state, palette),
        PageId::Files => pages::page_files::show(ui, state, palette),
        PageId::Startup => pages::page_startup::show(ui, state, palette),
        PageId::InstalledApps => pages::page_apps::show(ui, state, palette),
        PageId::FileSearch => pages::page_finder::show(ui, state, palette),
        PageId::Users => pages::page_users::show(ui, state, palette),
        PageId::Privacy => pages::page_privacy::show(ui, state, palette),
        PageId::Help => pages::page_help::show(ui, state, palette),
        PageId::ErrorCode => pages::page_errcode::show(ui, state, palette),
        PageId::TextTool => pages::page_texttool::show(ui, state, palette),
        PageId::Commands => pages::page_commands::show(ui, state, palette),
        PageId::Clipboard => pages::page_cliphist::show(ui, state, palette),
        PageId::HostsRules => pages::page_hosts::show(ui, state, palette),
        PageId::Shutdown => pages::page_shutdown::show(ui, state, palette),
        PageId::DiskUsage => pages::page_du::show(ui, state, palette),
        PageId::Duplicates => pages::page_dup::show(ui, state, palette),
        PageId::FileUnlock => pages::page_unlock::show(ui, state, palette),
        PageId::BatchRename => pages::page_rename::show(ui, state, palette),
        PageId::Settings => pages::page_settings::show(ui, state, palette),
    }
}

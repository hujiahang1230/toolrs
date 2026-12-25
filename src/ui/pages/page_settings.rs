//! 设置页：主题 / 侧栏 / 状态栏 / 采样间隔 / 诊断阈值（保存于本机 %LOCALAPPDATA%）。

use crate::app_state::{AppState, PageId, PendingAction};
use crate::core::events::OperationRequest;
use crate::core::settings::ThemeMode;
use crate::ui::components::{card::card, page_scaffold::page_scaffold};
use crate::ui::theme::{self, Palette};
use eframe::egui::{ComboBox, DragValue, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "设置",
        "偏好保存在本机（%LOCALAPPDATA%\\ToolRS\\prefs.toml）；主题与侧栏即时生效，采样间隔与诊断阈值按新值用于后续采样/诊断。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("外观与布局");
                ui.horizontal(|ui| {
                    ui.label("主题：");
                    let label = theme_label(state.prefs.theme);
                    ComboBox::from_id_salt("settings_theme")
                        .selected_text(label)
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.prefs.theme, ThemeMode::Light, "浅色");
                            ui.selectable_value(&mut state.prefs.theme, ThemeMode::Dark, "深色");
                            ui.selectable_value(&mut state.prefs.theme, ThemeMode::System, "跟随系统");
                        });
                });
                if ui.checkbox(&mut state.prefs.sidebar_collapsed, "侧栏默认收起（图标模式）").clicked() {
                    state.sidebar_collapsed = state.prefs.sidebar_collapsed;
                    state.prefs_dirty = true;
                }
                if ui.checkbox(&mut state.prefs.show_status_bar, "显示底部状态栏").changed() {
                    state.prefs_dirty = true;
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("性能与诊断");
                ui.horizontal(|ui| {
                    ui.label("采样间隔（毫秒，250–5000）：");
                    let mut ms = state.prefs.refresh_interval_ms as i32;
                    if ui.add(DragValue::new(&mut ms).range(250..=5000).speed(50)).changed() {
                        state.prefs.refresh_interval_ms = ms.clamp(250, 5000) as u64;
                        state.prefs_dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("磁盘剩余警告阈值（%）：");
                    let mut v = state.prefs.disk_low_warn_pct as i32;
                    if ui.add(DragValue::new(&mut v).range(1..=50)).changed() {
                        state.prefs.disk_low_warn_pct = v.clamp(1, 50) as u32;
                        state.prefs_dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("内存警告阈值（%）：");
                    let mut v = state.prefs.mem_warn_pct as i32;
                    if ui.add(DragValue::new(&mut v).range(50..=99)).changed() {
                        state.prefs.mem_warn_pct = v.clamp(50, 99) as u32;
                        state.prefs_dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("系统已运行警告天数：");
                    let mut v = state.prefs.uptime_warn_days as i32;
                    if ui.add(DragValue::new(&mut v).range(1..=365)).changed() {
                        state.prefs.uptime_warn_days = v.clamp(1, 365) as u32;
                        state.prefs_dirty = true;
                    }
                });
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("导航（收藏与最近使用）");
                if state.favorite_pages.is_empty() {
                    ui.label("暂无收藏 — 在左侧导航栏点击 ☆ 可收藏页面。");
                } else {
                    let favs = state.favorite_pages.clone();
                    for page in favs {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}  {}", page.icon(), page.label()));
                            if ui.small_button("取消收藏").clicked() {
                                state.toggle_favorite(page);
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "最近使用 {} 个页面（上限 6）",
                        state.recent_pages.len()
                    ));
                    if ui.button("清空最近使用").clicked() {
                        state.clear_recent();
                    }
                });
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("保存与重置");
                ui.horizontal(|ui| {
                    if ui.button("保存设置").clicked() {
                        save_prefs(state);
                    }
                    if ui.button("以管理员身份重启…").clicked() {
                        state.request_confirm(
                            OperationRequest::new(
                                "提权重启",
                                "将以管理员权限重启 ToolRS（UAC 将弹出确认）。重启后当前未保存的页面数据会丢失。",
                                crate::core::events::OperationRisk::SystemCritical,
                                true,
                            ),
                            "用于需要管理员权限的操作（服务启停、Hosts 保存、注册表写入等）。",
                            PendingAction::RestartElevated,
                        );
                    }
                    if ui.button("恢复默认设置…").clicked() {
                        state.request_confirm(
                            OperationRequest::new(
                                "恢复默认设置",
                                "将主题、侧栏、采样间隔与诊断阈值恢复为默认值并立即保存。",
                                crate::core::events::OperationRisk::Reversible,
                                false,
                            ),
                            "当前设置会被覆盖。",
                            PendingAction::ResetPreferences,
                        );
                    }
                });
                ui.label(format!(
                    "主题当前生效：{} · 侧栏：{} · 状态栏：{}",
                    theme_label(state.prefs.theme),
                    if state.sidebar_collapsed { "收起" } else { "展开" },
                    if state.prefs.show_status_bar { "显示" } else { "隐藏" }
                ));
                ui.label("提示：主题选“跟随系统”时，深/浅色随 Windows 切换实时变化。");
            });

            let _ = palette;
            let _ = theme::CARD_RADIUS;
            let _ = PageId::Settings;
        },
    );
}

fn theme_label(m: ThemeMode) -> &'static str {
    match m {
        ThemeMode::Light => "浅色",
        ThemeMode::Dark => "深色",
        ThemeMode::System => "跟随系统",
    }
}

fn save_prefs(state: &mut AppState) {
    state.prefs.normalized();
    state.sidebar_collapsed = state.prefs.sidebar_collapsed;
    match crate::core::settings::save(&state.prefs) {
        Ok(()) => {
            state.prefs_dirty = false;
            state.notify_success("设置已保存");
        }
        Err(e) => state.notify_error(format!("保存设置失败：{e}")),
    }
}

//! 设置页：主题 / 侧栏 / 状态栏 / 采样间隔 / 诊断阈值，支持自定义偏好文件路径。

use crate::app_state::{AppState, PageId, PendingAction};
use crate::core::events::OperationRequest;
use crate::core::settings::ThemeMode;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{card::card, page_scaffold::page_scaffold};
use crate::ui::theme::{self, Palette};
use eframe::egui::{ComboBox, DragValue, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "设置",
        "偏好默认保存在 %LOCALAPPDATA%\\ToolRS\\prefs.toml，也可自定义完整文件路径；主题与侧栏即时生效。",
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
                            let light_changed = ui
                                .selectable_value(
                                    &mut state.prefs.theme,
                                    ThemeMode::Light,
                                    "浅色",
                                )
                                .with_mouse()
                                .changed();
                            let dark_changed = ui
                                .selectable_value(
                                    &mut state.prefs.theme,
                                    ThemeMode::Dark,
                                    "深色",
                                )
                                .with_mouse()
                                .changed();
                            let system_changed = ui
                                .selectable_value(
                                    &mut state.prefs.theme,
                                    ThemeMode::System,
                                    "跟随系统",
                                )
                                .with_mouse()
                                .changed();
                            if light_changed || dark_changed || system_changed {
                                state.prefs_dirty = true;
                            }
                        });
                });
                if ui
                    .checkbox(&mut state.prefs.sidebar_collapsed, "侧栏默认收起（图标模式）")
                    .with_mouse()
                    .changed()
                {
                    let collapsed = state.prefs.sidebar_collapsed;
                    state.set_sidebar_collapsed(collapsed);
                }
                ui.label("拖动侧栏右侧边框可调整展开宽度，也可收起为图标模式。");
                if ui
                    .checkbox(&mut state.prefs.show_status_bar, "显示底部状态栏")
                    .with_mouse()
                    .changed()
                {
                    state.prefs_dirty = true;
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("偏好文件位置");
                ui.label("默认位置：%LOCALAPPDATA%\\ToolRS\\prefs.toml");
                ui.label("自定义完整文件路径（保存设置后生效）：");
                ui.add(
                    TextEdit::singleline(&mut state.prefs_path_edit).desired_width(520.0),
                );
                ui.horizontal(|ui| {
                    if ui.button("浏览目录…").with_mouse().clicked() {
                        if let Some(dir) = crate::platform::windows::dialogs::pick_folder(
                            "选择偏好文件保存目录",
                        ) {
                            state.prefs_path_edit = std::path::Path::new(&dir)
                                .join("prefs.toml")
                                .to_string_lossy()
                                .into_owned();
                        }
                    }
                    if ui.button("填入默认路径").with_mouse().clicked() {
                        state.prefs_path_edit = crate::core::settings::prefs_path()
                            .to_string_lossy()
                            .into_owned();
                    }
                });
                ui.label(format!("当前生效位置：{}", state.prefs_path.display()));
                ui.label("修改路径后请点击下方“保存设置”；该位置会在下次启动时自动恢复。");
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
                if state.navigation.favorite_pages.is_empty() {
                    ui.label("暂无收藏 — 在左侧导航栏点击 ☆ 可收藏页面。");
                } else {
                    let favs = state.navigation.favorite_pages.clone();
                    for page in favs {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}  {}", page.icon(), page.label()));
                            if ui.small_button("取消收藏").with_mouse().clicked() {
                                state.toggle_favorite(page);
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "最近使用 {} 个页面（上限 6）",
                        state.navigation.recent_pages.len()
                    ));
                    if ui.button("清空最近使用").with_mouse().clicked() {
                        state.clear_recent();
                    }
                });
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("保存与重置");
                ui.horizontal(|ui| {
                    if ui.button("保存设置").with_mouse().clicked() {
                        save_prefs(state);
                    }
                    if ui.button("以管理员身份重启…").with_mouse().clicked() {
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
                    if ui.button("恢复默认设置…").with_mouse().clicked() {
                        state.request_confirm(
                            OperationRequest::new(
                                "恢复默认设置",
                                "将主题、侧栏、采样间隔、诊断阈值和偏好文件路径恢复为默认值并立即保存。",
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
                    if state.navigation.sidebar_collapsed { "收起" } else { "展开" },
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
    let path_text = state.prefs_path_edit.trim().to_string();
    // 空路径也交给统一保存入口，确保 dirty 和保存错误状态一致。
    let path = std::path::PathBuf::from(path_text);
    match state.save_preferences_to(&path) {
        Ok(()) => {
            let saved_path = state.prefs_path.display().to_string();
            state.notify_success(format!("设置已保存到 {saved_path}"));
        }
        Err(e) => state.notify_error(format!("保存设置失败：{e}")),
    }
}

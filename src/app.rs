//! eframe 应用入口：主题解析、事件泵（任务/剪贴板/倒计时）、确认与输入对话框、退出确认与持久化。

use crate::app_state::{AppState, PageId, ShotKind};
use crate::core::settings::{ThemeMode, UserPreferences};
use crate::platform::windows::clipboard::ClipboardWatcher;
use crate::ui::components::confirm_dialog::{show_confirm_dialog, ConfirmAction};
use crate::ui::components::input_dialog::show_input_dialog;
use crate::ui::theme::{self, Palette};
use eframe::egui;
use std::sync::mpsc::channel;
use std::time::Duration;

pub struct ToolApp {
    state: AppState,
    /// 已应用主题的缓存键：(偏好模式解析后, 系统深色) 变化时才重设 visuals
    applied_theme: Option<(bool, ThemeMode)>,
    /// 退出确认对话框是否显示
    show_exit_confirm: bool,
    allowed_to_close: bool,
    cleaned_up: bool,
}

impl ToolApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // 偏好：默认 prefs.toml 或用户指定的自定义文件；仅在没有设置文件时使用 eframe storage 兜底。
        let (mut prefs, prefs_path, loaded_from_file) = crate::core::settings::load_with_path();
        if !loaded_from_file {
            if let Some(storage) = cc.storage {
                if let Some(saved) = eframe::get_value::<UserPreferences>(storage, "toolrs_prefs") {
                    prefs = saved;
                }
            }
        }
        prefs.normalized();
        let mut state = AppState::new(prefs);
        state.set_prefs_path(prefs_path);
        // 剪贴板独立监听线程（事件经 mpsc 投递；有效开关由 shell 按页面切换）
        let (tx, rx) = channel();
        let watcher = ClipboardWatcher::start(tx, false);
        state.set_clipboard(rx, watcher);
        state.set_status("就绪");
        Self {
            state,
            applied_theme: None,
            show_exit_confirm: false,
            allowed_to_close: false,
            cleaned_up: false,
        }
    }

    fn effective_mode(&self, ctx: &egui::Context) -> (ThemeMode, bool) {
        // 返回（实际生效模式 Light/Dark, 是否深色）
        match self.state.prefs.theme {
            ThemeMode::Light => (ThemeMode::Light, false),
            ThemeMode::Dark => (ThemeMode::Dark, true),
            ThemeMode::System => {
                let dark = matches!(ctx.system_theme(), Some(egui::Theme::Dark));
                (
                    if dark {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    },
                    dark,
                )
            }
        }
    }

    fn palette(&self, ctx: &egui::Context) -> Palette {
        let (mode, _) = self.effective_mode(ctx);
        Palette::from_mode(mode)
    }

    fn poll_events(&mut self) {
        // 后台任务事件
        let events = self.state.tasks.poll_events();
        for ev in events {
            self.state.apply_task_event(ev);
        }
        // 剪贴板事件
        self.state.poll_clipboard();
        // 定时关机 1 秒 tick
        self.state.tick_shutdown_if_due();
    }

    fn needs_repaint(&self) -> bool {
        if self.state.current_page == PageId::Performance && !self.state.perf_paused {
            return true;
        }
        if self.state.shutdown_plan.is_some() {
            return true;
        }
        self.state.tasks.running_count() > 0
            || self.state.show_task_center
            || self.state.show_command_palette
    }

    fn cleanup(&mut self) {
        if !self.cleaned_up {
            self.cleaned_up = true;
            self.state.on_exit_cleanup();
            // 关闭时若偏好有变更则落盘（设置页另有显式保存按钮）
            if self.state.prefs_dirty {
                let _ = crate::core::settings::save_with_path(
                    &self.state.prefs_path,
                    &self.state.prefs,
                );
                self.state.prefs_dirty = false;
            }
        }
    }
}

impl eframe::App for ToolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 主题：仅在生效模式变化时应用
        let (eff_mode, _dark) = self.effective_mode(&ctx);
        let key = (_dark, eff_mode);
        if self.applied_theme != Some(key) {
            self.applied_theme = Some(key);
            theme::apply_theme(&ctx, eff_mode);
        }
        let palette = self.palette(&ctx);

        self.poll_events();

        crate::ui::shell::show_shell(ui, &mut self.state, &palette);

        // 全局截图快捷键：Ctrl+Shift+S / PrintScreen 直接捕获全屏并打开截图编辑页。
        // 普通 Ctrl+S 仍保留在截图页用于保存，输入框聚焦时不触发全局快捷键。
        let capture_shortcut = ui.input(|i| {
            (i.modifiers.ctrl
                && i.modifiers.shift
                && !i.modifiers.alt
                && i.key_pressed(egui::Key::S))
                || i.key_pressed(egui::Key::PrintScreen)
        });
        let modal_open = self.state.confirm.is_some()
            || self.state.input_dialog.open
            || self.state.show_command_palette
            || self.state.show_task_center
            || self.show_exit_confirm;
        // 只屏蔽文本输入框；按钮获得焦点不应禁用全局截图快捷键。
        if capture_shortcut && !modal_open && !ctx.text_edit_focused() {
            if self.state.task_running(self.state.shot_task) {
                self.state.notify_info("截图任务已在进行中");
            } else {
                self.state.navigate_to(PageId::Screenshot);
                self.state.start_shot(ShotKind::Full);
            }
        }

        // 确认对话框
        if self.state.confirm.is_some() {
            let req = self.state.confirm.clone().unwrap();
            match show_confirm_dialog(&ctx, &req, &palette) {
                Some(ConfirmAction::Confirm) => {
                    self.state.confirm = None;
                    self.state.execute_pending();
                }
                Some(ConfirmAction::Cancel) => {
                    self.state.confirm = None;
                    self.state.cancel_pending();
                }
                None => {}
            }
        }

        // 输入对话框
        if self.state.input_dialog.open {
            match show_input_dialog(&ctx, &mut self.state.input_dialog) {
                Some(values) => self.state.handle_input_submit(values),
                None => {
                    if !self.state.input_dialog.open {
                        self.state.cancel_input();
                    }
                }
            }
        }

        // 全局搜索（Ctrl+K）与任务中心
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            self.state.show_command_palette = !self.state.show_command_palette;
            if self.state.show_command_palette {
                self.state.command_focus_pending = true;
            }
        }
        crate::ui::components::command_palette::show_command_palette(
            &ctx,
            &mut self.state,
            &palette,
        );
        crate::ui::components::task_center::show_task_center(&ctx, &mut self.state, &palette);

        // Toast
        self.state.toast.show(&ctx, &palette);

        // 退出确认：有未保存偏好或运行中任务/性能采样/定时关机时询问
        if self.show_exit_confirm {
            let mut act: Option<bool> = None; // Some(true)=退出, Some(false)=取消
            egui::Window::new("退出 ToolRS？")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.label("有后台任务、性能采样或定时关机正在进行中。");
                    ui.label("退出将取消它们；偏好设置会先保存。确定退出吗？");
                    ui.add_space(10.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("取消").clicked() {
                            act = Some(false);
                        }
                        if ui.button(egui::RichText::new("退出").strong()).clicked() {
                            act = Some(true);
                        }
                    });
                });
            match act {
                Some(true) => {
                    self.show_exit_confirm = false;
                    self.allowed_to_close = true;
                    self.cleanup();
                    ui.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Some(false) => {
                    self.show_exit_confirm = false;
                }
                None => {}
            }
        }
        if ui.input(|i| i.viewport().close_requested()) && !self.allowed_to_close {
            let busy = self.state.tasks.running_count() > 0
                || self.state.shutdown_plan.is_some()
                || self.state.perf_active
                || self.state.prefs_dirty;
            if busy {
                ui.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_exit_confirm = true;
            } else {
                self.cleanup();
            }
        }

        if self.needs_repaint() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "toolrs_prefs", &self.state.prefs);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cleanup();
    }
}

//! eframe 应用入口：主题解析、事件泵（任务/剪贴板/倒计时）、确认与输入对话框、退出确认与持久化。

use crate::app_state::{AppState, PageId, ShotKind};
use crate::core::settings::{ThemeMode, UserPreferences};
use crate::platform::windows::clipboard::ClipboardWatcher;
use crate::ui::components::confirm_dialog::{show_confirm_dialog, ConfirmAction};
use crate::ui::components::exit_dialog::{show_exit_dialog_with_details, ExitAction};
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
    /// 上次退出时偏好保存失败的原因；保存成功后清空。
    exit_save_error: Option<String>,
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
            exit_save_error: None,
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
        if self.state.navigation.current_page == PageId::Performance && !self.state.perf_paused {
            return true;
        }
        if self.state.shutdown_plan.is_some() {
            return true;
        }
        self.state.tasks.running_count() > 0
            || self.show_exit_confirm
            || self.state.task_ui.show_task_center
            || self.state.global_ui.show_command_palette
    }

    fn cleanup(&mut self) -> Result<(), String> {
        if self.cleaned_up {
            return Ok(());
        }
        // 先持久化：失败时不能标记为已清理，也不能取消任务或关闭窗口。
        // 路径编辑和上次保存错误也必须重试，不能静默改用旧路径后关闭。
        if self.state.prefs_dirty
            || self.state.prefs_path_pending()
            || self.state.prefs_save_error.is_some()
        {
            let path_text = self.state.prefs_path_edit.trim().to_string();
            if path_text.is_empty() {
                self.state.prefs_dirty = true;
                let error = "偏好文件路径不能为空".to_string();
                self.state.prefs_save_error = Some(error.clone());
                return Err(error);
            }
            let path = std::path::PathBuf::from(path_text);
            self.state.save_preferences_to(&path)?;
        }
        self.state.on_exit_cleanup();
        self.cleaned_up = true;
        self.exit_save_error = None;
        self.state.prefs_save_error = None;
        Ok(())
    }
}

impl eframe::App for ToolApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // 透明窗口由 ViewportBuilder 开启；面板自身保留高 alpha，保证文字可读。
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 主题：仅在生效模式变化时应用
        let (eff_mode, _dark) = self.effective_mode(&ctx);
        let key = (_dark, eff_mode);
        if self.applied_theme != Some(key) {
            self.applied_theme = Some(key);
            theme::apply_theme(&ctx, eff_mode);
            // 根 Ui 会在当前帧保留旧 Style；重置后本帧也使用新主题。
            ui.reset_style();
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
        let modal_open = self.state.dialog.confirm.is_some()
            || self.state.dialog.input_dialog.open
            || self.state.global_ui.show_command_palette
            || self.state.task_ui.show_task_center
            || self.show_exit_confirm;
        // 只屏蔽文本输入框；按钮获得焦点不应禁用全局截图快捷键。
        if capture_shortcut && !modal_open && !ctx.text_edit_focused() {
            if self.state.task_running(self.state.task_ui.shot_task) {
                self.state.notify_info("截图任务已在进行中");
            } else {
                self.state.navigate_to(PageId::Screenshot);
                self.state.start_shot(ShotKind::Full);
            }
        }

        // 确认对话框
        if self.state.dialog.confirm.is_some() {
            let req = self.state.dialog.confirm.clone().unwrap();
            match show_confirm_dialog(&ctx, &req, &palette) {
                Some(ConfirmAction::Confirm) => {
                    self.state.dialog.close_confirm();
                    self.state.execute_pending();
                }
                Some(ConfirmAction::Cancel) => {
                    self.state.dialog.close_confirm();
                    self.state.cancel_pending();
                }
                None => {}
            }
        }

        // 输入对话框
        if self.state.dialog.input_dialog.open {
            match show_input_dialog(&ctx, &mut self.state.dialog.input_dialog) {
                Some(values) => self.state.handle_input_submit(values),
                None => {
                    if !self.state.dialog.input_dialog.open {
                        self.state.cancel_input();
                    }
                }
            }
        }

        // 全局搜索（Ctrl+K）与任务中心
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            self.state.global_ui.toggle_command_palette();
        }
        crate::ui::components::command_palette::show_command_palette(
            &ctx,
            &mut self.state,
            &palette,
        );
        crate::ui::components::task_center::show_task_center(&ctx, &mut self.state, &palette);

        // Toast
        self.state.global_ui.toast.show(&ctx, &palette);

        // 先快照本帧的关闭事件。对话框动作与 OS 关闭事件可能同一帧发生，
        // 必须分别取消/允许这次关闭，避免取消后又被同一事件重新打开。
        let close_requested = ui.input(|i| i.viewport().close_requested());
        let mut exit_dialog_handled = false;

        // 退出确认：有未保存偏好或运行中任务/性能采样/定时关机时询问
        if self.show_exit_confirm {
            let mut reasons = Vec::new();
            if self.state.tasks.running_count() > 0 {
                reasons.push("后台任务");
            }
            if self.state.perf_active {
                reasons.push("性能采样");
            }
            if self.state.shutdown_plan.is_some() {
                reasons.push("定时关机/重启");
            }
            let busy_reason = if reasons.is_empty() {
                "当前没有后台任务、性能采样或定时关机。".to_string()
            } else {
                format!("检测到：{}。退出将取消它们。", reasons.join("、"))
            };
            let save_note = if self.state.prefs_dirty || self.state.prefs_path_pending() {
                "退出前会保存未保存的偏好或路径；保存失败将阻止退出。"
            } else if self.state.prefs_save_error.is_some() {
                "上次保存失败，退出前会重试；保存失败将阻止退出。"
            } else {
                "没有未保存的偏好，将直接执行退出清理。"
            };
            match show_exit_dialog_with_details(
                &ctx,
                &palette,
                &busy_reason,
                save_note,
                self.exit_save_error
                    .as_deref()
                    .or(self.state.prefs_save_error.as_deref()),
            ) {
                Some(ExitAction::Confirm) => {
                    exit_dialog_handled = true;
                    match self.cleanup() {
                        Ok(()) => {
                            self.show_exit_confirm = false;
                            self.allowed_to_close = true;
                            ui.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(e) => {
                            self.exit_save_error =
                                Some(format!("偏好保存失败：{e}，未退出。请检查设置路径后重试。"));
                            self.show_exit_confirm = true;
                            if close_requested {
                                ui.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                            }
                        }
                    }
                }
                Some(ExitAction::Cancel) => {
                    exit_dialog_handled = true;
                    self.show_exit_confirm = false;
                    self.exit_save_error = None;
                    if close_requested {
                        ui.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    }
                }
                None => {}
            }
        }
        if close_requested && !self.allowed_to_close && !exit_dialog_handled {
            let busy = self.state.tasks.running_count() > 0
                || self.state.shutdown_plan.is_some()
                || self.state.perf_active
                || self.state.prefs_dirty
                || self.state.prefs_path_pending()
                || self.state.prefs_save_error.is_some();
            if busy {
                ui.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_exit_confirm = true;
            } else {
                match self.cleanup() {
                    Ok(()) => self.allowed_to_close = true,
                    Err(e) => {
                        ui.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                        self.exit_save_error =
                            Some(format!("偏好保存失败：{e}，未退出。请检查设置路径后重试。"));
                        self.show_exit_confirm = true;
                    }
                }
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
        if let Err(e) = self.cleanup() {
            self.state.notify_error(format!("退出时保存偏好失败：{e}"));
        }
    }
}

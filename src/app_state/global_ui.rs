//! 全局 UI 状态：状态栏消息、通知中心、Toast 和全局命令面板。
//!
//! 页面专属状态、确认/输入对话框和任务中心仍分别由后续状态域管理。

use crate::core::notification::NotificationCenter;
use crate::ui::components::toast::ToastState;

pub struct GlobalUiState {
    pub notifications: NotificationCenter,
    pub toast: ToastState,
    pub status_message: String,
    pub show_command_palette: bool,
    pub command_query: String,
    pub command_focus_pending: bool,
}

impl GlobalUiState {
    pub fn new() -> Self {
        Self {
            notifications: NotificationCenter::new(),
            toast: ToastState::default(),
            status_message: "就绪".into(),
            show_command_palette: false,
            command_query: String::new(),
            command_focus_pending: false,
        }
    }

    fn toast_for(&mut self, id: u64) {
        if let Some(item) = self.notifications.items().find(|n| n.id == id).cloned() {
            self.toast.push(item);
        }
    }

    pub fn notify_info(&mut self, msg: impl Into<String>) {
        let id = self.notifications.info(msg);
        self.toast_for(id);
    }

    pub fn notify_success(&mut self, msg: impl Into<String>) {
        let id = self.notifications.success(msg);
        self.toast_for(id);
    }

    pub fn notify_warning(&mut self, title: impl Into<String>, msg: impl Into<String>) {
        let id = self.notifications.warning(title, msg);
        self.toast_for(id);
    }

    pub fn notify_error(&mut self, msg: impl Into<String>) {
        let id = self.notifications.error(msg);
        self.toast_for(id);
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
    }

    /// Ctrl+K 的切换语义：关闭时保留查询，打开时请求焦点。
    pub fn toggle_command_palette(&mut self) {
        self.show_command_palette = !self.show_command_palette;
        if self.show_command_palette {
            self.command_focus_pending = true;
        }
    }

    /// 头部按钮打开命令面板，并请求输入框焦点。
    pub fn open_command_palette(&mut self) {
        self.show_command_palette = true;
        self.command_focus_pending = true;
    }

    /// 选择页面或按 Esc 后关闭；与原组件行为一致，清空本次查询。
    pub fn close_command_palette(&mut self) {
        self.show_command_palette = false;
        self.command_query.clear();
    }
}

impl Default for GlobalUiState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_toggle_preserves_query_on_close() {
        let mut state = GlobalUiState::new();
        state.command_query = "进程".into();
        state.toggle_command_palette();
        assert!(state.show_command_palette);
        assert!(state.command_focus_pending);
        state.command_focus_pending = false;
        state.toggle_command_palette();
        assert!(!state.show_command_palette);
        assert_eq!(state.command_query, "进程");
    }

    #[test]
    fn close_clears_query_and_open_requests_focus() {
        let mut state = GlobalUiState::new();
        state.command_query = "ping".into();
        state.close_command_palette();
        assert!(!state.show_command_palette);
        assert!(state.command_query.is_empty());
        state.open_command_palette();
        assert!(state.show_command_palette);
        assert!(state.command_focus_pending);
    }

    #[test]
    fn notifications_and_status_use_global_state() {
        let mut state = GlobalUiState::new();
        state.set_status("正在同步");
        state.notify_info("已就绪");
        assert_eq!(state.status_message, "正在同步");
        assert_eq!(state.notifications.len(), 1);
        assert_eq!(
            state.notifications.items().next().unwrap().message,
            "已就绪"
        );
    }
}

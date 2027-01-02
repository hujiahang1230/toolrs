//! 确认与输入对话框状态。
//!
//! 此模块只保存对话框及待执行动作的状态；具体操作仍由 `AppState` 的兼容方法
//! 执行，避免状态拆分改变危险操作确认或审计流程。

use super::{InputContext, PendingAction};
use crate::core::events::OperationRequest;

#[derive(Debug, Clone)]
pub struct ConfirmRequest {
    pub request: OperationRequest,
    pub detail: String,
}

fn is_password_field(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("password") || lower.contains("passwd") || lower.contains("密码")
}

pub struct InputDialogState {
    pub open: bool,
    pub title: String,
    pub fields: Vec<(String, String)>, // (字段名, 当前值)
    /// 每个字段是否遮蔽；仅密码类字段为 true，避免账户名也被遮蔽。
    pub mask_fields: Vec<bool>,
}

impl Default for InputDialogState {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            fields: Vec::new(),
            mask_fields: Vec::new(),
        }
    }
}

impl InputDialogState {
    pub fn open_with(
        &mut self,
        title: impl Into<String>,
        fields: &[(&str, &str)],
        mask_password: bool,
    ) {
        self.title = title.into();
        self.fields = fields
            .iter()
            .map(|(name, val)| (name.to_string(), val.to_string()))
            .collect();
        self.mask_fields = fields
            .iter()
            .map(|(name, _)| mask_password && is_password_field(name))
            .collect();
        self.open = true;
    }

    /// 提交后的全部字段值（按定义顺序）
    pub fn values(&self) -> Vec<String> {
        self.fields.iter().map(|(_, v)| v.clone()).collect()
    }
}

pub struct DialogState {
    pub confirm: Option<ConfirmRequest>,
    pub pending_action: Option<PendingAction>,
    pub input_dialog: InputDialogState,
    pub input_context: Option<InputContext>,
}

impl DialogState {
    pub fn new() -> Self {
        Self {
            confirm: None,
            pending_action: None,
            input_dialog: InputDialogState::default(),
            input_context: None,
        }
    }

    pub fn request_confirm(
        &mut self,
        request: OperationRequest,
        detail: impl Into<String>,
        action: PendingAction,
    ) {
        self.confirm = Some(ConfirmRequest {
            request,
            detail: detail.into(),
        });
        self.pending_action = Some(action);
    }

    pub fn open_input(
        &mut self,
        title: impl Into<String>,
        fields: &[(&str, &str)],
        mask_password: bool,
        context: InputContext,
    ) {
        self.input_context = Some(context);
        self.input_dialog.open_with(title, fields, mask_password);
    }

    pub fn close_confirm(&mut self) {
        self.confirm = None;
    }

    pub fn take_input_context(&mut self) -> Option<InputContext> {
        self.input_context.take()
    }

    pub fn cancel_input(&mut self) {
        self.input_context = None;
    }

    pub fn take_pending_action(&mut self) -> Option<PendingAction> {
        self.pending_action.take()
    }

    pub fn cancel_pending(&mut self) {
        self.pending_action = None;
    }
}

impl Default for DialogState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::OperationRisk;

    #[test]
    fn confirm_request_keeps_detail_and_pending_action() {
        let mut state = DialogState::new();
        state.request_confirm(
            OperationRequest::new("删除文件", "删除指定文件", OperationRisk::Destructive, true),
            "目标：demo",
            PendingAction::RestartElevated,
        );

        let request = state.confirm.as_ref().expect("确认请求应已打开");
        assert_eq!(request.request.title, "删除文件");
        assert_eq!(request.detail, "目标：demo");
        assert!(matches!(
            state.pending_action.as_ref(),
            Some(PendingAction::RestartElevated)
        ));

        state.close_confirm();
        assert!(state.confirm.is_none());
        assert!(state.pending_action.is_some());
    }

    #[test]
    fn input_context_is_taken_only_once() {
        let mut state = DialogState::new();
        state.open_input(
            "新建条目",
            &[("名称", "demo"), ("密码", "secret")],
            true,
            InputContext::NewRegistrySz {
                path: r"HKEY_CURRENT_USER\Software\ToolRS".into(),
            },
        );

        assert!(state.input_dialog.open);
        assert_eq!(state.input_dialog.values(), vec!["demo", "secret"]);
        assert_eq!(state.input_dialog.mask_fields, vec![false, true]);
        assert!(matches!(
            state.take_input_context().as_ref(),
            Some(InputContext::NewRegistrySz { path })
                if path == r"HKEY_CURRENT_USER\Software\ToolRS"
        ));
        assert!(state.take_input_context().is_none());
    }

    #[test]
    fn cancel_clears_dialog_context_without_executing_action() {
        let mut state = DialogState::new();
        state.open_input(
            "新建用户",
            &[("账户", "demo")],
            false,
            InputContext::NewUser,
        );
        state.input_dialog.open = false;
        state.cancel_input();
        assert!(state.input_context.is_none());
        assert!(!state.input_dialog.open);

        state.request_confirm(
            OperationRequest::new("操作", "说明", OperationRisk::ReadOnly, false),
            "",
            PendingAction::RestartElevated,
        );
        state.cancel_pending();
        assert!(state.pending_action.is_none());
    }
}

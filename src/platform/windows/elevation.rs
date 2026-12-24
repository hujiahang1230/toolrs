//! 管理员权限封装（plan.md §10.3）：进程默认 `asInvoker`，按操作请求检查权限。
//! 提权重启实现位于 `tools::admin`（ShellExecuteW runas），此处提供统一策略门面。

use crate::core::events::{OperationRequest, OperationRisk};

pub fn is_elevated() -> bool {
    crate::tools::admin::is_elevated()
}

/// 以管理员身份重启（需调用方先做风险确认，见 UI 确认对话框）
pub fn restart_elevated() -> Result<(), String> {
    crate::tools::admin::restart_elevated()
}

/// 权限检查：风险与提权需求的统一判定。
/// 返回 Err(理由) 表示应拦截操作并向用户说明（不静默绕过）。
pub fn check_permission(op: &OperationRequest) -> Result<(), String> {
    if op.requires_admin && !is_elevated() {
        return Err(format!(
            "「{}」需要管理员权限：当前进程未提升。请使用侧栏或底部状态栏的“以管理员运行”以 UAC 提权重启后重试。",
            op.title
        ));
    }
    Ok(())
}

/// 是否应要求二次确认：破坏性与系统级操作必须确认；只读与可逆操作免确认
pub fn requires_confirmation(risk: OperationRisk) -> bool {
    matches!(
        risk,
        OperationRisk::Destructive | OperationRisk::SystemCritical
    )
}

/// 启用关机特权（定时关机触发前调用）
pub fn enable_shutdown_privilege() -> Result<(), String> {
    crate::tools::admin::enable_shutdown_privilege()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_by_risk() {
        assert!(!requires_confirmation(OperationRisk::ReadOnly));
        assert!(!requires_confirmation(OperationRisk::Reversible));
        assert!(requires_confirmation(OperationRisk::Destructive));
        assert!(requires_confirmation(OperationRisk::SystemCritical));
    }
}

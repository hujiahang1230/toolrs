//! shutdown — 定时关机/重启 (3.11)
//!
//! - **自行计时**: 页面 SetTimer 每秒滴答, 到点才调 `ExitWindowsExW`;
//!   取消 = KillTimer (无任何系统残留, 不用 `shutdown /s /t` 的系统任务)。
//! - **提权**: 触发前 `AdjustTokenPrivileges(SeShutdownPrivilege)`。
//! - **EWX_FORCE 需明示**: 默认 `EWX_FORCEIFHUNG` (等待无响应程序),
//!   勾选"强制"才附加 `EWX_FORCE` (立即杀)。
//! - 触发前检查是否有进行中的扫描任务 (页面负责确认)。

use crate::platform::windows::ffi;
use crate::tools::admin;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Shutdown,
    Reboot,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub mode: Mode,
    pub secs: u32,   // 剩余秒数 (页面倒计时用)
    pub force: bool, // 用户明示勾选 EWX_FORCE
}

/// 计算 ExitWindowsEx 标志 (纯函数, 单测):
/// 默认 FORCEIFHUNG; force=true 时附加 EWX_FORCE。
/// 注意：EWX_SHUTDOWN 是停到“可安全断电”状态，不等于 EWX_POWEROFF
/// 的实际切断电源；界面和确认文案必须保留这一区别。
pub fn exit_flags(mode: Mode, force: bool) -> u32 {
    let base = match mode {
        Mode::Shutdown => ffi::EWX_SHUTDOWN,
        Mode::Reboot => ffi::EWX_REBOOT,
    };
    let mut f = base | ffi::EWX_FORCEIFHUNG;
    if force {
        f |= ffi::EWX_FORCE;
    }
    f
}

/// 倒计时滴答 (纯函数): 返回剩余秒数 (到 0 停止)
pub fn tick(secs: u32) -> u32 {
    secs.saturating_sub(1)
}

/// 触发关机/重启: 提权准备 + ExitWindowsExW
/// 失败时返回错误 (页面 ctl::error 弹窗); 成功通常不返回 (系统注销中)
pub fn trigger(plan: &Plan) -> Result<(), String> {
    admin::enable_shutdown_privilege()?;
    let flags = exit_flags(plan.mode, plan.force);
    let ok = unsafe { ffi::ExitWindowsEx(flags, 0) };
    if ok == 0 {
        return Err(format!("ExitWindowsEx 失败: {}", crate::util::last_error()));
    }
    Ok(())
}

/// 剩余秒数 → 展示文本 "mm:ss"
pub fn format_left(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_default_forceifhung() {
        let f = exit_flags(Mode::Shutdown, false);
        assert_eq!(f & ffi::EWX_SHUTDOWN, ffi::EWX_SHUTDOWN);
        assert_eq!(f & ffi::EWX_REBOOT, 0);
        assert_eq!(f & ffi::EWX_FORCEIFHUNG, ffi::EWX_FORCEIFHUNG);
        assert_eq!(f & ffi::EWX_FORCE, 0); // 未明示不强杀
    }

    #[test]
    fn flags_force_and_reboot() {
        let f = exit_flags(Mode::Reboot, true);
        assert_eq!(f & ffi::EWX_REBOOT, ffi::EWX_REBOOT);
        assert_eq!(f & ffi::EWX_FORCE, ffi::EWX_FORCE);
        assert_eq!(f & ffi::EWX_SHUTDOWN, 0);
    }

    #[test]
    fn tick_counts_down_to_zero() {
        assert_eq!(tick(3), 2);
        assert_eq!(tick(1), 0);
        assert_eq!(tick(0), 0); // 饱和, 不回绕
    }

    #[test]
    fn format_mmss() {
        assert_eq!(format_left(0), "00:00");
        assert_eq!(format_left(65), "01:05");
        assert_eq!(format_left(3600), "60:00");
    }
}

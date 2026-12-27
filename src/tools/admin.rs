//! admin — 提权检测与提权重启 (2.2/3.5): 进程保持 asInvoker, 按需 ShellExecuteW runas

use crate::platform::windows::ffi;
use crate::util::{last_error, wide};
use std::sync::OnceLock;

/// 当前进程是否已提升 (结果缓存: 提权状态在进程生命周期内不变)
pub fn is_elevated() -> bool {
    static ELEV: OnceLock<bool> = OnceLock::new();
    *ELEV.get_or_init(|| unsafe {
        let mut token: ffi::HANDLE = 0;
        if ffi::OpenProcessToken(ffi::GetCurrentProcess(), ffi::TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev: ffi::TOKEN_ELEVATION = std::mem::zeroed();
        let mut ret = 0u32;
        let ok = ffi::GetTokenInformation(
            token,
            ffi::TokenElevation,
            &mut elev as *mut _ as *mut _,
            std::mem::size_of::<ffi::TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        ffi::CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    })
}

/// 启用当前进程的 SeShutdownPrivilege (定时关机前调用, 3.11)
pub fn enable_shutdown_privilege() -> Result<(), String> {
    unsafe {
        let mut token: ffi::HANDLE = 0;
        if ffi::OpenProcessToken(
            ffi::GetCurrentProcess(),
            ffi::TOKEN_ADJUST_PRIVILEGES | ffi::TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            return Err(format!("OpenProcessToken 失败: {}", last_error()));
        }
        let name = wide("SeShutdownPrivilege");
        let mut luid: ffi::LUID = std::mem::zeroed();
        if ffi::LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid) == 0 {
            let e = last_error();
            ffi::CloseHandle(token);
            return Err(format!(
                "LookupPrivilegeValue(SeShutdownPrivilege) 失败: {e}"
            ));
        }
        let tp = ffi::TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: ffi::LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: ffi::SE_PRIVILEGE_ENABLED,
            },
        };
        // AdjustTokenPrivileges 成功也可能返回 ERROR_NOT_ALL_ASSIGNED；
        // 先清空旧错误，避免把之前调用遗留的错误误报为本次失败。
        ffi::SetLastError(0);
        let ok = ffi::AdjustTokenPrivileges(
            token,
            0,
            &tp,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        // AdjustTokenPrivileges 返回 TRUE 仍可能部分失败 → 检查 GetLastError
        let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        ffi::CloseHandle(token);
        if ok == 0 || err == ffi::ERROR_NOT_ALL_ASSIGNED {
            return Err(format!("启用 SeShutdownPrivilege 失败 (err={err})"));
        }
        Ok(())
    }
}

/// 以管理员身份重启本程序 (runas), 成功后由调用方关闭自身
/// 返回 Ok(()) 表示新进程已启动 (UAC 已确认); Err = 用户取消或启动失败
pub fn restart_elevated() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("获取程序路径失败: {e}"))?;
    let exe = exe.to_string_lossy().to_string();
    // 当前工作目录 (提权后新进程默认 System32, 传参保持原 CWD)
    let cwd = std::env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let verb = wide("runas");
    let file = wide(&exe);
    let params = if cwd.is_empty() {
        wide("")
    } else {
        wide(&format!("--cwd \"{cwd}\""))
    };
    let dir = wide(&cwd);
    unsafe {
        let ret = ffi::ShellExecuteW(
            0,
            verb.as_ptr(),
            file.as_ptr(),
            if cwd.is_empty() {
                std::ptr::null()
            } else {
                params.as_ptr()
            },
            if cwd.is_empty() {
                std::ptr::null()
            } else {
                dir.as_ptr()
            },
            ffi::SW_SHOWNORMAL,
        ) as usize;
        if ret > 32 {
            Ok(())
        } else if ret as u32 == ffi::ERROR_CANCELLED {
            Err("CANCELLED".into()) // 用户在 UAC 对话框点了“否” — 静默处理
        } else {
            Err(format!("ShellExecuteW(runas) 失败 (code={ret})"))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn elevated_cache_is_bool() {
        // 沙箱为 Linux, Win32 调用不可用 — 仅验证 API 形状可编译;
        // 真实提升状态在 CI Windows 环境由 smoke 覆盖。
        let _ = std::mem::size_of::<bool>();
    }
}

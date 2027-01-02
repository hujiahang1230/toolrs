//! svc — Windows 服务：列表 / 查询 / 启动 / 停止

use crate::platform::windows::ffi;
use crate::util::*;

struct ScmGuard(ffi::SC_HANDLE);
impl Drop for ScmGuard {
    fn drop(&mut self) {
        unsafe {
            ffi::CloseServiceHandle(self.0);
        }
    }
}

struct ServiceGuard(ffi::SC_HANDLE);
impl Drop for ServiceGuard {
    fn drop(&mut self) {
        unsafe {
            ffi::CloseServiceHandle(self.0);
        }
    }
}

pub struct SvcRow {
    pub name: String,
    pub display: String,
    pub state: String,
    pub ty: String,
}

/// 显示名回退：注册表/SCM 返回的 DisplayName 常为未解析的 MUI 间接引用
/// （如 `@%SystemRoot%\system32\bfe.dll,-1001`），未解析时回退到服务键名本身，
/// 避免界面出现原始间接字符串（真机截图证实）。
fn display_or_name(raw: Option<String>, name: &str) -> String {
    match raw {
        Some(d) if !d.starts_with('@') && !d.trim().is_empty() => d,
        _ => name.to_string(),
    }
}

fn state_name(s: ffi::DWORD) -> &'static str {
    match s {
        ffi::SERVICE_STOPPED => "已停止",
        ffi::SERVICE_START_PENDING => "启动中",
        ffi::SERVICE_STOP_PENDING => "停止中",
        ffi::SERVICE_RUNNING => "运行中",
        ffi::SERVICE_CONTINUE_PENDING => "恢复中",
        ffi::SERVICE_PAUSE_PENDING => "暂停中",
        ffi::SERVICE_PAUSED => "已暂停",
        _ => "?",
    }
}

fn type_name(t: ffi::DWORD) -> &'static str {
    if t & ffi::SERVICE_INTERACTIVE_PROCESS != 0 {
        return "交互";
    }
    if t & ffi::SERVICE_WIN32_OWN_PROCESS != 0 {
        return "Win32 独占";
    }
    if t & ffi::SERVICE_WIN32_SHARE_PROCESS != 0 {
        return "Win32 共享";
    }
    if t & ffi::SERVICE_KERNEL_DRIVER != 0 {
        return "内核驱动";
    }
    if t & ffi::SERVICE_FILE_SYSTEM_DRIVER != 0 {
        return "文件系统驱动";
    }
    "其他"
}

fn open_scm() -> Result<ffi::SC_HANDLE, String> {
    let h = unsafe {
        ffi::OpenSCManagerW(
            std::ptr::null(),
            std::ptr::null(),
            ffi::SC_MANAGER_CONNECT | ffi::SC_MANAGER_ENUMERATE_SERVICE,
        )
    };
    if h == 0 {
        return Err(format!("打开服务控制管理器失败: {}", last_error()));
    }
    Ok(h)
}

fn open_service(
    scm: ffi::SC_HANDLE,
    name: &str,
    access: ffi::DWORD,
) -> Result<ffi::SC_HANDLE, String> {
    let n = wide(name);
    let h = unsafe { ffi::OpenServiceW(scm, n.as_ptr(), access) };
    if h == 0 {
        return Err(format!("打开服务 “{name}” 失败: {}", last_error()));
    }
    Ok(h)
}

fn query_status(svc: ffi::SC_HANDLE) -> Result<ffi::SERVICE_STATUS_PROCESS, String> {
    let mut ssp: ffi::SERVICE_STATUS_PROCESS = unsafe { std::mem::zeroed() };
    let mut needed: ffi::DWORD = 0;
    let ok = unsafe {
        ffi::QueryServiceStatusEx(
            svc,
            ffi::SC_STATUS_PROCESS_INFO,
            &mut ssp,
            std::mem::size_of::<ffi::SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(format!("查询服务状态失败: {}", last_error()));
    }
    Ok(ssp)
}

/// 枚举服务 (0x13F = Win32 | 交互 | 驱动)
pub fn collect_services(filter: Option<&str>) -> Result<Vec<SvcRow>, String> {
    let scm = open_scm()?;
    let _scm_guard = ScmGuard(scm);
    let service_type: ffi::DWORD = 0x13F;
    let mut rows: Vec<SvcRow> = Vec::new();
    let mut resume: ffi::DWORD = 0;

    loop {
        let mut needed: ffi::DWORD = 0;
        let mut returned: ffi::DWORD = 0;
        let mut probe_resume = resume;
        let probe_ok = unsafe {
            ffi::EnumServicesStatusW(
                scm,
                service_type,
                ffi::SERVICE_STATE_ALL,
                std::ptr::null_mut(),
                0,
                &mut needed,
                &mut returned,
                &mut probe_resume,
            )
        };
        if probe_ok == 0 {
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            if needed == 0
                || (code != ffi::ERROR_MORE_DATA && code != ffi::ERROR_INSUFFICIENT_BUFFER)
            {
                return Err(format!("枚举服务失败: {}", os_error(code)));
            }
        }
        let words = (needed as usize + 7) / 8;
        let mut buf: Vec<u64> = vec![0; words.max(1)];
        let mut resume2 = resume;
        let ok = unsafe {
            ffi::EnumServicesStatusW(
                scm,
                service_type,
                ffi::SERVICE_STATE_ALL,
                buf.as_mut_ptr() as *mut ffi::ENUM_SERVICE_STATUSW,
                needed,
                &mut needed,
                &mut returned,
                &mut resume2,
            )
        };
        if ok == 0 && returned == 0 {
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            if code != ffi::ERROR_MORE_DATA {
                return Err(format!("枚举服务失败: {}", os_error(code)));
            }
        }
        let base = buf.as_ptr() as *const ffi::ENUM_SERVICE_STATUSW;
        for i in 0..returned as usize {
            let e = unsafe { &*base.add(i) };
            let svc_name = unsafe { wstr(e.lpServiceName) };
            let display = display_or_name(Some(unsafe { wstr(e.lpDisplayName) }), &svc_name);
            let include = match filter {
                None => true,
                Some(f) => {
                    let f = f.to_lowercase();
                    svc_name.to_lowercase().contains(&f) || display.to_lowercase().contains(&f)
                }
            };
            if include {
                rows.push(SvcRow {
                    name: svc_name,
                    display,
                    state: state_name(e.ServiceStatus.dwCurrentState).into(),
                    ty: type_name(e.ServiceStatus.dwServiceType).into(),
                });
            }
        }
        resume = resume2;
        if ok != 0 || resume == 0 {
            break;
        }
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rows)
}

/// 查询单个服务详情
pub fn query(name: &str) -> Result<Vec<(String, String)>, String> {
    let scm = open_scm()?;
    let _scm_guard = ScmGuard(scm);
    let svc = open_service(scm, name, ffi::SERVICE_QUERY_STATUS)?;
    let _svc_guard = ServiceGuard(svc);
    let ssp = query_status(svc)?;
    let mut out = vec![
        (
            "状态".to_string(),
            state_name(ssp.dwCurrentState).to_string(),
        ),
        ("类型".to_string(), type_name(ssp.dwServiceType).to_string()),
        ("进程 PID".to_string(), ssp.dwProcessId.to_string()),
    ];
    if ssp.dwWin32ExitCode != 0 {
        out.push(("退出码".to_string(), os_error(ssp.dwWin32ExitCode)));
    }
    Ok(out)
}

/// 启动服务，返回提示消息
pub fn start(name: &str) -> Result<String, String> {
    let scm = open_scm()?;
    let _scm_guard = ScmGuard(scm);
    let svc = open_service(scm, name, ffi::SERVICE_START | ffi::SERVICE_QUERY_STATUS)?;
    let _svc_guard = ServiceGuard(svc);
    let ok = unsafe { ffi::StartServiceW(svc, 0, std::ptr::null()) };
    let msg;
    if ok == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        if code != ffi::ERROR_SERVICE_ALREADY_RUNNING {
            return Err(format!("启动服务 “{name}” 失败: {}", os_error(code)));
        }
        msg = format!("服务 “{name}” 已在运行");
    } else {
        let ssp = query_status(svc)?;
        msg = format!(
            "已请求启动服务 “{name}” (当前: {})",
            state_name(ssp.dwCurrentState)
        );
    }
    Ok(msg)
}

/// 停止服务，返回提示消息
pub fn stop(name: &str) -> Result<String, String> {
    let scm = open_scm()?;
    let _scm_guard = ScmGuard(scm);
    let svc = open_service(scm, name, ffi::SERVICE_STOP | ffi::SERVICE_QUERY_STATUS)?;
    let _svc_guard = ServiceGuard(svc);
    let mut status: ffi::SERVICE_STATUS = Default::default();
    let ok = unsafe { ffi::ControlService(svc, ffi::SERVICE_CONTROL_STOP, &mut status) };
    if ok == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        if code == ffi::ERROR_SERVICE_NOT_ACTIVE {
            return Ok(format!("服务 “{name}” 未在运行"));
        }
        return Err(format!("停止服务 “{name}” 失败: {}", os_error(code)));
    }
    let msg = format!(
        "已请求停止服务 “{name}” (当前: {})",
        state_name(status.dwCurrentState)
    );
    Ok(msg)
}

// ---------------------------------------------------------------------------
// 启动项增强: 自动启动服务/驱动枚举与启动类型切换
// ---------------------------------------------------------------------------

pub struct AutoRow {
    pub name: String,
    pub display: String,
    /// 原始 SCM Start 值，供启用时恢复，而不只保留显示文本。
    pub start_type: u32,
    /// 启动类型文本: 引导/系统/自动/手动/已禁用
    pub start: String,
    /// 是否为延迟自动启动
    pub delayed: bool,
    /// 运行状态 (来自 SCM 枚举; 不在枚举结果中则为空)
    pub state: String,
}

fn start_name(v: u32) -> &'static str {
    match v {
        ffi::SERVICE_BOOT_START => "引导",
        ffi::SERVICE_SYSTEM_START => "系统",
        ffi::SERVICE_AUTO_START => "自动",
        ffi::SERVICE_DEMAND_START => "手动",
        ffi::SERVICE_DISABLED => "已禁用",
        _ => "其他",
    }
}

fn read_dword(hive: ffi::HKEY, sub: &str, name: &str) -> Option<u32> {
    let s = wide(sub);
    let mut key: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            hive,
            s.as_ptr(),
            0,
            ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if st != 0 {
        return None;
    }
    let n = wide(name);
    let mut ty: ffi::DWORD = 0;
    let mut size: ffi::DWORD = 4;
    let mut val: u32 = 0;
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            &mut val as *mut u32 as *mut u8,
            &mut size,
        )
    };
    unsafe { ffi::RegCloseKey(key) };
    if st != 0 || ty != ffi::REG_DWORD {
        return None;
    }
    Some(val)
}

fn read_sz(hive: ffi::HKEY, sub: &str, name: &str) -> Option<String> {
    let s = wide(sub);
    let mut key: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            hive,
            s.as_ptr(),
            0,
            ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if st != 0 {
        return None;
    }
    let n = wide(name);
    let mut ty: ffi::DWORD = 0;
    let mut size: ffi::DWORD = 0;
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if st != 0 || (ty != ffi::REG_SZ && ty != ffi::REG_EXPAND_SZ) || size == 0 {
        unsafe { ffi::RegCloseKey(key) };
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { ffi::RegCloseKey(key) };
    if st != 0 {
        return None;
    }
    let units: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some(crate::util::wbuf(&units[..end]))
}

/// 枚举会随开机自动启动的服务与驱动 (Start ∈ 引导/系统/自动/禁用)
pub fn autostart_rows() -> Result<Vec<AutoRow>, String> {
    // 运行状态来自既有 SCM 枚举
    let mut state_map = std::collections::HashMap::new();
    if let Ok(rows) = collect_services(None) {
        for r in rows {
            state_map.insert(r.name, r.state);
        }
    }

    let base = r"SYSTEM\CurrentControlSet\Services";
    let s = wide(base);
    let mut key: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            ffi::HKEY_LOCAL_MACHINE,
            s.as_ptr(),
            0,
            ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if st != 0 {
        return Err(format!("打开服务注册表键失败: {}", os_error(st as u32)));
    }

    let mut out = Vec::new();
    let mut index: ffi::DWORD = 0;
    loop {
        let mut name_buf = [0u16; 4096];
        let mut name_len = name_buf.len() as ffi::DWORD;
        let st = unsafe {
            ffi::RegEnumKeyExW(
                key,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if st as u32 == ffi::ERROR_NO_MORE_ITEMS || st != 0 {
            break;
        }
        let name = crate::util::wbuf(&name_buf[..name_len as usize]);
        if let Some(start) = read_dword(key, &name, "Start") {
            let interesting = matches!(
                start,
                ffi::SERVICE_BOOT_START
                    | ffi::SERVICE_SYSTEM_START
                    | ffi::SERVICE_AUTO_START
                    | ffi::SERVICE_DISABLED
            );
            if interesting {
                let delayed = read_dword(key, &name, "DelayedAutostart") == Some(1);
                let display = display_or_name(read_sz(key, &name, "DisplayName"), &name);
                let state = state_map.get(&name).cloned().unwrap_or_default();
                out.push(AutoRow {
                    name,
                    display,
                    start_type: start,
                    start: start_name(start).to_string(),
                    delayed,
                    state,
                });
            }
        }
        index += 1;
    }
    unsafe { ffi::RegCloseKey(key) };
    out.sort_by(|a, b| a.display.to_lowercase().cmp(&b.display.to_lowercase()));
    Ok(out)
}

/// 计算启动项切换后的 Start 值。引导/系统/自动/手动项优先恢复原类型；
/// 只有确实未知的旧类型才回退为自动，避免把引导或系统服务静默改成 AUTO_START。
pub fn start_type_for_toggle(previous: u32, enable: bool) -> u32 {
    if !enable {
        return ffi::SERVICE_DISABLED;
    }
    match previous {
        ffi::SERVICE_BOOT_START
        | ffi::SERVICE_SYSTEM_START
        | ffi::SERVICE_AUTO_START
        | ffi::SERVICE_DEMAND_START => previous,
        _ => ffi::SERVICE_AUTO_START,
    }
}

/// 设置服务启动类型；`previous_start` 必须来自枚举时的原始 Start 值。
pub fn set_start_type(name: &str, auto: bool, previous_start: u32) -> Result<(), String> {
    let start = start_type_for_toggle(previous_start, auto);
    let scm = open_scm()?;
    let _scm_guard = ScmGuard(scm);
    let svc = open_service(scm, name, ffi::SERVICE_CHANGE_CONFIG)?;
    let _svc_guard = ServiceGuard(svc);
    let st = unsafe {
        ffi::ChangeServiceConfigW(
            svc,
            ffi::SERVICE_NO_CHANGE,
            start,
            ffi::SERVICE_NO_CHANGE,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if st == 0 {
        // 在 guard 关闭句柄前格式化错误，避免 CloseServiceHandle 覆盖错误码。
        return Err(format!("设置启动类型失败: {}", last_error()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mui_indirect_display_falls_back_to_service_name() {
        assert_eq!(
            display_or_name(Some("@%SystemRoot%\\system32\\bfe.dll,-1001".into()), "BFE"),
            "BFE"
        );
        assert_eq!(
            display_or_name(Some("Base Filtering Engine".into()), "BFE"),
            "Base Filtering Engine"
        );
        assert_eq!(display_or_name(None, "Dhcp"), "Dhcp");
        assert_eq!(display_or_name(Some("  ".into()), "Dhcp"), "Dhcp");
    }

    #[test]
    fn toggle_preserves_known_start_type() {
        for original in [
            ffi::SERVICE_BOOT_START,
            ffi::SERVICE_SYSTEM_START,
            ffi::SERVICE_AUTO_START,
            ffi::SERVICE_DEMAND_START,
        ] {
            assert_eq!(start_type_for_toggle(original, true), original);
            assert_eq!(
                start_type_for_toggle(original, false),
                ffi::SERVICE_DISABLED
            );
        }
        assert_eq!(
            start_type_for_toggle(ffi::SERVICE_DISABLED, true),
            ffi::SERVICE_AUTO_START
        );
    }
}

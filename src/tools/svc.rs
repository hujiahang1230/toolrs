//! svc — Windows 服务：列表 / 查询 / 启动 / 停止

use crate::ffi;
use crate::util::*;

pub struct SvcRow {
    pub name: String,
    pub display: String,
    pub state: String,
    pub ty: String,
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

fn open_service(scm: ffi::SC_HANDLE, name: &str, access: ffi::DWORD) -> Result<ffi::SC_HANDLE, String> {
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
            if needed == 0 || (code != ffi::ERROR_MORE_DATA && code != ffi::ERROR_INSUFFICIENT_BUFFER)
            {
                unsafe { ffi::CloseServiceHandle(scm) };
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
                unsafe { ffi::CloseServiceHandle(scm) };
                return Err(format!("枚举服务失败: {}", os_error(code)));
            }
        }
        let base = buf.as_ptr() as *const ffi::ENUM_SERVICE_STATUSW;
        for i in 0..returned as usize {
            let e = unsafe { &*base.add(i) };
            let svc_name = unsafe { wstr(e.lpServiceName) };
            let display = unsafe { wstr(e.lpDisplayName) };
            let include = match filter {
                None => true,
                Some(f) => {
                    let f = f.to_lowercase();
                    svc_name.to_lowercase().contains(&f)
                        || display.to_lowercase().contains(&f)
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
    unsafe { ffi::CloseServiceHandle(scm) };
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rows)
}

/// 查询单个服务详情
pub fn query(name: &str) -> Result<Vec<(String, String)>, String> {
    let scm = open_scm()?;
    let svc = open_service(scm, name, ffi::SERVICE_QUERY_STATUS)?;
    let ssp = query_status(svc)?;
    unsafe {
        ffi::CloseServiceHandle(svc);
        ffi::CloseServiceHandle(scm);
    }
    let mut out = vec![
        ("状态".to_string(), state_name(ssp.dwCurrentState).to_string()),
        ("类型".to_string(), type_name(ssp.dwServiceType).to_string()),
        ("进程 PID".to_string(), ssp.dwProcessId.to_string()),
    ];
    if ssp.dwWin32ExitCode != 0 {
        out.push((
            "退出码".to_string(),
            os_error(ssp.dwWin32ExitCode),
        ));
    }
    Ok(out)
}

/// 启动服务，返回提示消息
pub fn start(name: &str) -> Result<String, String> {
    let scm = open_scm()?;
    let svc = open_service(scm, name, ffi::SERVICE_START | ffi::SERVICE_QUERY_STATUS)?;
    let ok = unsafe { ffi::StartServiceW(svc, 0, std::ptr::null()) };
    let msg;
    if ok == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        if code != ffi::ERROR_SERVICE_ALREADY_RUNNING {
            unsafe {
                ffi::CloseServiceHandle(svc);
                ffi::CloseServiceHandle(scm);
            }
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
    unsafe {
        ffi::CloseServiceHandle(svc);
        ffi::CloseServiceHandle(scm);
    }
    Ok(msg)
}

/// 停止服务，返回提示消息
pub fn stop(name: &str) -> Result<String, String> {
    let scm = open_scm()?;
    let svc = open_service(scm, name, ffi::SERVICE_STOP | ffi::SERVICE_QUERY_STATUS)?;
    let mut status: ffi::SERVICE_STATUS = Default::default();
    let ok = unsafe { ffi::ControlService(svc, ffi::SERVICE_CONTROL_STOP, &mut status) };
    if ok == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        unsafe {
            ffi::CloseServiceHandle(svc);
            ffi::CloseServiceHandle(scm);
        }
        if code == ffi::ERROR_SERVICE_NOT_ACTIVE {
            return Ok(format!("服务 “{name}” 未在运行"));
        }
        return Err(format!("停止服务 “{name}” 失败: {}", os_error(code)));
    }
    let msg = format!(
        "已请求停止服务 “{name}” (当前: {})",
        state_name(status.dwCurrentState)
    );
    unsafe {
        ffi::CloseServiceHandle(svc);
        ffi::CloseServiceHandle(scm);
    }
    Ok(msg)
}

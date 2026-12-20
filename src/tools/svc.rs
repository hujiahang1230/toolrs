//! svc — Windows 服务：列表 / 查询 / 启动 / 停止

use crate::ffi;
use crate::util::*;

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

fn open_scm() -> ffi::SC_HANDLE {
    let h = unsafe {
        ffi::OpenSCManagerW(
            std::ptr::null(),
            std::ptr::null(),
            ffi::SC_MANAGER_CONNECT | ffi::SC_MANAGER_ENUMERATE_SERVICE,
        )
    };
    if h == 0 {
        fail(&format!("打开服务控制管理器失败: {}", last_error()));
    }
    h
}

fn open_service(scm: ffi::SC_HANDLE, name: &str, access: ffi::DWORD) -> ffi::SC_HANDLE {
    let n = wide(name);
    let h = unsafe { ffi::OpenServiceW(scm, n.as_ptr(), access) };
    if h == 0 {
        fail(&format!("打开服务 “{name}” 失败: {}", last_error()));
    }
    h
}

fn query_status(svc: ffi::SC_HANDLE) -> ffi::SERVICE_STATUS_PROCESS {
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
        fail(&format!("查询服务状态失败: {}", last_error()));
    }
    ssp
}

pub fn run(args: &[String]) {
    let cmd = args.first().map(String::as_str).unwrap_or("list");
    match cmd {
        "list" => list(args.get(1).map(String::as_str)),
        "query" => {
            let name = args.get(1).unwrap_or_else(|| fail("用法: toolrs svc query <服务名>"));
            query(name)
        }
        "start" => {
            let name = args.get(1).unwrap_or_else(|| fail("用法: toolrs svc start <服务名>"));
            start(name)
        }
        "stop" => {
            let name = args.get(1).unwrap_or_else(|| fail("用法: toolrs svc stop <服务名>"));
            stop(name)
        }
        _ => fail("用法: toolrs svc [list [过滤词]] | query <服务名> | start <服务名> | stop <服务名>"),
    }
}

fn list(filter: Option<&str>) {
    let scm = open_scm();
    // 0x13F = Win32 | 交互 | 驱动
    let service_type: ffi::DWORD = 0x13F;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut resume: ffi::DWORD = 0;

    loop {
        let mut needed: ffi::DWORD = 0;
        let mut returned: ffi::DWORD = 0;
        // 第一次探测缓冲区大小（NULL 缓冲区 + ERROR_MORE_DATA/INSUFFICIENT_BUFFER）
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
            if needed == 0 || (code != ffi::ERROR_MORE_DATA && code != ffi::ERROR_INSUFFICIENT_BUFFER) {
                unsafe { ffi::CloseServiceHandle(scm) };
                fail(&format!("枚举服务失败: {}", os_error(code)));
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
                fail(&format!("枚举服务失败: {}", os_error(code)));
            }
        }
        let base = buf.as_ptr() as *const ffi::ENUM_SERVICE_STATUSW;
        for i in 0..returned as usize {
            let e = unsafe { &*base.add(i) };
            let svc_name = unsafe { wstr(e.lpServiceName) };
            let display = unsafe { wstr(e.lpDisplayName) };
            let st = e.ServiceStatus.dwCurrentState;
            let ty = e.ServiceStatus.dwServiceType;
            let include = match filter {
                None => true,
                Some(f) => {
                    let f = f.to_lowercase();
                    svc_name.to_lowercase().contains(&f)
                        || display.to_lowercase().contains(&f)
                }
            };
            if include {
                rows.push(vec![
                    svc_name,
                    display,
                    state_name(st).into(),
                    type_name(ty).into(),
                ]);
            }
        }
        resume = resume2;
        if ok != 0 || resume == 0 {
            break;
        }
    }
    unsafe { ffi::CloseServiceHandle(scm) };

    rows.sort_by(|a, b| a[0].cmp(&b[0]));
    let running = rows.iter().filter(|r| r[2] == "运行中").count();
    println!();
    println!(
        "\x1b[1m== 服务 (共 {} 个, 运行中 {running}) ==\x1b[0m",
        rows.len()
    );
    print_table(&["服务名", "显示名称", "状态", "类型"], &rows, &[]);
    println!();
}

fn query(name: &str) {
    let scm = open_scm();
    let svc = open_service(scm, name, ffi::SERVICE_QUERY_STATUS);
    let ssp = query_status(svc);
    unsafe {
        ffi::CloseServiceHandle(svc);
        ffi::CloseServiceHandle(scm);
    }
    println!();
    println!("\x1b[1m== 服务 {name} ==\x1b[0m");
    println!("  状态      : {}", state_name(ssp.dwCurrentState));
    println!("  类型      : {}", type_name(ssp.dwServiceType));
    println!("  进程 PID  : {}", ssp.dwProcessId);
    if ssp.dwWin32ExitCode != 0 {
        println!(
            "  退出码    : {}",
            os_error(ssp.dwWin32ExitCode)
        );
    }
    println!();
}

fn start(name: &str) {
    let scm = open_scm();
    let svc = open_service(scm, name, ffi::SERVICE_START | ffi::SERVICE_QUERY_STATUS);
    let ok = unsafe { ffi::StartServiceW(svc, 0, std::ptr::null()) };
    if ok == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        if code != ffi::ERROR_SERVICE_ALREADY_RUNNING {
            unsafe {
                ffi::CloseServiceHandle(svc);
                ffi::CloseServiceHandle(scm);
            }
            fail(&format!("启动服务 “{name}” 失败: {}", os_error(code)));
        }
        println!("服务 “{name}” 已在运行");
    } else {
        let ssp = query_status(svc);
        println!("已请求启动服务 “{name}” (当前: {})", state_name(ssp.dwCurrentState));
    }
    unsafe {
        ffi::CloseServiceHandle(svc);
        ffi::CloseServiceHandle(scm);
    }
}

fn stop(name: &str) {
    let scm = open_scm();
    let svc = open_service(scm, name, ffi::SERVICE_STOP | ffi::SERVICE_QUERY_STATUS);
    let mut status: ffi::SERVICE_STATUS = Default::default();
    let ok = unsafe { ffi::ControlService(svc, ffi::SERVICE_CONTROL_STOP, &mut status) };
    if ok == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        unsafe {
            ffi::CloseServiceHandle(svc);
            ffi::CloseServiceHandle(scm);
        }
        if code == ffi::ERROR_SERVICE_NOT_ACTIVE {
            println!("服务 “{name}” 未在运行");
            return;
        }
        fail(&format!("停止服务 “{name}” 失败: {}", os_error(code)));
    }
    println!(
        "已请求停止服务 “{name}” (当前: {})",
        state_name(status.dwCurrentState)
    );
    unsafe {
        ffi::CloseServiceHandle(svc);
        ffi::CloseServiceHandle(scm);
    }
}

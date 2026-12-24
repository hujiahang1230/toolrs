//! sysinfo — 系统概况：OS 版本、主机名、CPU、内存、运行时间

use crate::platform::windows::ffi;
use crate::util::*;

fn registry_string(hive: ffi::HKEY, path: &str, name: &str) -> Option<String> {
    let sub = wide(path);
    let val = wide(name);
    let mut key: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            hive,
            sub.as_ptr(),
            0,
            ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if st != 0 {
        return None;
    }
    let mut ty: ffi::DWORD = 0;
    let mut size: ffi::DWORD = 0;
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            val.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if st != 0 || size == 0 {
        unsafe { ffi::RegCloseKey(key) };
        return None;
    }
    let mut buf = vec![0u16; (size as usize + 1) / 2];
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            val.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    unsafe { ffi::RegCloseKey(key) };
    if st != 0 {
        return None;
    }
    Some(wbuf(&buf))
}

/// 收集系统信息，返回 (项目, 值) 列表
pub fn collect() -> Vec<(String, String)> {
    // —— OS 版本 ——
    let mut ver = ffi::OSVERSIONINFOEXW {
        dwOSVersionInfoSize: std::mem::size_of::<ffi::OSVERSIONINFOEXW>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let rtl_ok = unsafe { ffi::RtlGetVersion(&mut ver) } == 0;

    let product = registry_string(
        ffi::HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "ProductName",
    )
    .unwrap_or_else(|| "Windows".into());
    let display_ver = registry_string(
        ffi::HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "DisplayVersion",
    );
    let build = registry_string(
        ffi::HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
    );
    let edition = registry_string(
        ffi::HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "EditionID",
    );

    let mut os_line = product;
    if let Some(dv) = &display_ver {
        os_line.push_str(&format!(" {dv}"));
    }
    if rtl_ok {
        os_line.push_str(&format!(
            "  (版本 {}.{} build {})",
            ver.dwMajorVersion, ver.dwMinorVersion, ver.dwBuildNumber
        ));
    } else if let Some(b) = &build {
        os_line.push_str(&format!(" (build {b})"));
    }
    if let Some(e) = &edition {
        os_line.push_str(&format!(" [{e}]"));
    }

    // —— 主机名 ——
    let mut name_len: ffi::DWORD = 256;
    let mut hostname = vec![0u16; name_len as usize];
    let hn_ok = unsafe {
        ffi::GetComputerNameExW(
            ffi::COMPUTER_NAME_PHYSICAL_DNS_HOST,
            hostname.as_mut_ptr(),
            &mut name_len,
        )
    };
    let hostname = if hn_ok != 0 {
        wbuf(&hostname)
    } else {
        "unknown".into()
    };

    // —— CPU ——
    let mut sys_info: ffi::SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { ffi::GetSystemInfo(&mut sys_info) };
    let arch = match sys_info.wProcessorArchitecture {
        9 => "x86_64",
        0 => "x86",
        12 => "ARM64",
        5 => "ARM",
        _ => "未知",
    };
    let cpu_name = registry_string(
        ffi::HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| format!("{arch} 处理器"));

    // —— 内存 ——
    let mut mem: ffi::MEMORYSTATUSEX = ffi::MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<ffi::MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    let mem_ok = unsafe { ffi::GlobalMemoryStatusEx(&mut mem) } != 0;

    // —— 运行时间 ——
    let tick = unsafe { ffi::GetTickCount64() };
    let uptime_secs = tick / 1000;
    let now = unix_now();
    let boot = now - uptime_secs as i64;

    let mut out: Vec<(String, String)> = Vec::new();
    let mut push = |k: &str, v: String| out.push((k.to_string(), v));

    push("操作系统", os_line);
    push("主机名", hostname);
    push("处理器", cpu_name);
    push(
        "CPU 架构",
        format!(
            "{}  |  逻辑核心 {}  |  页大小 {} KB",
            arch,
            sys_info.dwNumberOfProcessors,
            sys_info.dwPageSize / 1024
        ),
    );
    if mem_ok {
        push(
            "内存",
            format!(
                "总计 {} / 可用 {}  (已用 {}%)",
                human_size(mem.ullTotalPhys),
                human_size(mem.ullAvailPhys),
                mem.dwMemoryLoad
            ),
        );
        push(
            "提交内存",
            format!(
                "总计 {} / 可用 {}",
                human_size(mem.ullTotalPageFile),
                human_size(mem.ullAvailPageFile)
            ),
        );
        push(
            "虚拟内存",
            format!(
                "总计 {} / 可用 {}",
                human_size(mem.ullTotalVirtual),
                human_size(mem.ullAvailVirtual)
            ),
        );
    }
    push("运行时间", human_uptime(uptime_secs));
    push("开机时间", local_time_string(boot));
    push("当前时间", local_time_string(now));
    out
}

/// 运行时间 (秒): GetTickCount64 / 1000 (诊断中心规则使用)
pub fn uptime_secs() -> u64 {
    (unsafe { ffi::GetTickCount64() }) / 1000
}

/// 物理内存状态: (总计字节, 可用字节, 已用百分比)。失败返回 None。
pub fn memory_status() -> Option<(u64, u64, u32)> {
    let mut mem: ffi::MEMORYSTATUSEX = ffi::MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<ffi::MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    if unsafe { ffi::GlobalMemoryStatusEx(&mut mem) } == 0 {
        return None;
    }
    Some((mem.ullTotalPhys, mem.ullAvailPhys, mem.dwMemoryLoad))
}

//! ps — 进程列表 / 结束进程

use crate::platform::windows::ffi;
use crate::util::*;

#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    pub ppid: u32,
    pub threads: u32,
    pub ws: u64, // 工作集 (字节)，查询失败时为 0
    pub name: String,
}

/// 枚举系统进程（Toolhelp32 快照 + 工作集内存查询）
pub fn snapshot_processes() -> Vec<ProcInfo> {
    let snap = unsafe { ffi::CreateToolhelp32Snapshot(ffi::TH32CS_SNAPPROCESS, 0) };
    if snap == ffi::INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut entry: ffi::PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<ffi::PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { ffi::Process32FirstW(snap, &mut entry) };
    while ok != 0 {
        let name = {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            String::from_utf16_lossy(&entry.szExeFile[..len])
        };
        let mut ws = 0u64;
        let proc_handle = unsafe {
            ffi::OpenProcess(
                ffi::PROCESS_QUERY_INFORMATION | ffi::PROCESS_VM_READ,
                0,
                entry.th32ProcessID,
            )
        };
        if proc_handle != 0 {
            let mut counters: ffi::PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
            counters.cb = std::mem::size_of::<ffi::PROCESS_MEMORY_COUNTERS_EX>() as u32;
            if unsafe {
                ffi::K32GetProcessMemoryInfo(
                    proc_handle,
                    &mut counters,
                    std::mem::size_of::<ffi::PROCESS_MEMORY_COUNTERS_EX>() as u32,
                )
            } != 0
            {
                ws = counters.WorkingSetSize as u64;
            }
            unsafe { ffi::CloseHandle(proc_handle) };
        }
        out.push(ProcInfo {
            pid: entry.th32ProcessID,
            ppid: entry.th32ParentProcessID,
            threads: entry.cntThreads,
            ws,
            name,
        });
        ok = unsafe { ffi::Process32NextW(snap, &mut entry) };
    }
    unsafe { ffi::CloseHandle(snap) };
    out
}

/// 结束进程
pub fn kill(pid: u32) -> Result<(), String> {
    if pid == 0 {
        return Err("拒绝结束 PID 0 (idle 进程)".into());
    }
    let h = unsafe { ffi::OpenProcess(ffi::PROCESS_TERMINATE, 0, pid) };
    if h == 0 {
        return Err(format!("无法打开进程 {pid}: {}", last_error()));
    }
    let ok = unsafe { ffi::TerminateProcess(h, 1) };
    let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    unsafe { ffi::CloseHandle(h) };
    if ok == 0 {
        return Err(format!("结束进程 {pid} 失败: {}", os_error(err as u32)));
    }
    Ok(())
}

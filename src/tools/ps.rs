//! ps — 进程列表 / 结束进程

use crate::ffi;
use crate::util::*;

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
        fail(&format!("创建进程快照失败: {}", last_error()));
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

pub fn run(args: &[String]) {
    // toolrs ps            → 列表
    // toolrs ps kill <pid> → 结束进程
    if args.first().map(String::as_str) == Some("kill") {
        let pid: u32 = args
            .get(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| fail("用法: toolrs ps kill <PID>"));
        return kill(pid);
    }

    let mut procs = snapshot_processes();
    procs.sort_by(|a, b| b.ws.cmp(&a.ws).then(b.pid.cmp(&a.pid)));

    let rows: Vec<Vec<String>> = procs
        .iter()
        .map(|p| {
            vec![
                p.pid.to_string(),
                p.ppid.to_string(),
                p.threads.to_string(),
                if p.ws > 0 {
                    human_size(p.ws)
                } else {
                    "-".into()
                },
                p.name.clone(),
            ]
        })
        .collect();

    println!();
    println!("\x1b[1m== 进程列表 (按内存占用排序, 共 {} 个) ==\x1b[0m", procs.len());
    print_table(&["PID", "父PID", "线程", "内存", "名称"], &rows, &[0, 1, 2, 3]);
    println!();
}

fn kill(pid: u32) {
    if pid == 0 {
        fail("拒绝结束 PID 0 (idle 进程)");
    }
    let h = unsafe { ffi::OpenProcess(ffi::PROCESS_TERMINATE, 0, pid) };
    if h == 0 {
        fail(&format!("无法打开进程 {pid}: {}", last_error()));
    }
    let ok = unsafe { ffi::TerminateProcess(h, 1) };
    let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    unsafe { ffi::CloseHandle(h) };
    if ok == 0 {
        fail(&format!("结束进程 {pid} 失败: {}", os_error(err as u32)));
    }
    println!("已请求结束进程 {pid}");
}

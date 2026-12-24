//! unlock — 文件解锁器 (v0.3 4.6, Restart Manager)
//!
//! 只走 Restart Manager (RmStartSession/RmRegisterResources/RmGetList):
//! 由系统对已注册资源返回占用进程列表, 不枚举系统句柄表
//! (NtQueryObject 逐句柄查名可能卡死在管道等对象上, 规格明令不做)。
//! 限制 (如实显示): RM 只能报告它能检测到的占用; 以特殊方式打开的
//! 文件可能不在列表中, 页面文案据此措辞。
//! 结束进程复用 ps::kill (TerminateProcess), 不用 RmShutdown/RmRestart。

use std::collections::HashSet;

/// RM 返回的一个占用进程
#[derive(Clone, Debug, PartialEq)]
pub struct LockerInfo {
    pub pid: u32,
    /// 进程启动时间 (FILETIME 100ns 计数); 与 pid 组合唯一标识一次进程启动
    pub start100: u64,
    pub app_name: String,
    pub service: String, // 服务短名 (非服务进程为空)
    pub app_type: u32,   // RM_APP_TYPE
    pub app_status: u32, // RM_APP_STATUS 位掩码
    pub ts_session: u32,
    pub restartable: bool,
}

// RM_APP_TYPE (restartmanager.h)
pub const RM_MAIN_WINDOW: u32 = 1;
pub const RM_OTHER_WINDOW: u32 = 2;
pub const RM_SERVICE: u32 = 3;
pub const RM_EXPLORER: u32 = 4;
pub const RM_CONSOLE: u32 = 5;
pub const RM_CRITICAL: u32 = 1000;

/// 类型文案 (未知值归"未知")
pub fn app_type_text(t: u32) -> &'static str {
    match t {
        RM_MAIN_WINDOW => "主窗口",
        RM_OTHER_WINDOW => "其他窗口",
        RM_SERVICE => "服务",
        RM_EXPLORER => "资源管理器",
        RM_CONSOLE => "控制台",
        RM_CRITICAL => "关键进程",
        _ => "未知",
    }
}

/// 状态位掩码文案 (多位组合以 / 连接; 0 = 未知)
pub fn status_text(status: u32) -> String {
    if status == 0 {
        return "未知".into();
    }
    let mut parts: Vec<&str> = Vec::new();
    if status & 0x01 != 0 {
        parts.push("运行中");
    }
    if status & 0x02 != 0 {
        parts.push("已停止");
    }
    if status & 0x04 != 0 {
        parts.push("由其他方停止");
    }
    if status & 0x08 != 0 {
        parts.push("已重启");
    }
    if status & 0x10 != 0 {
        parts.push("停止失败");
    }
    if status & 0x20 != 0 {
        parts.push("重启失败");
    }
    if status & 0x40 != 0 {
        parts.push("屏蔽关机");
    }
    if status & 0x80 != 0 {
        parts.push("屏蔽重启");
    }
    if parts.is_empty() {
        "未知".into()
    } else {
        parts.join("/")
    }
}

/// 解析路径输入: ; 或换行分隔, 去空白/首尾引号, 丢弃空项, 保序去重
pub fn parse_paths(input: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for seg in input.split([';', '\n']) {
        let mut s = seg.trim();
        if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
            s = s[1..s.len() - 1].trim();
        }
        if s.is_empty() {
            continue;
        }
        let s = s.to_string();
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    out
}

/// 定宽 WCHAR 字段 → String (遇 NUL 截断)
pub fn wide_field(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// 按 (pid, 启动时间) 去重, 保序 (RM 偶尔重复报告同一进程)
pub fn dedupe(lockers: Vec<LockerInfo>) -> Vec<LockerInfo> {
    let mut seen: HashSet<(u32, u64)> = HashSet::new();
    let mut out = Vec::new();
    for l in lockers {
        if seen.insert((l.pid, l.start100)) {
            out.push(l);
        }
    }
    out
}

/// 是否可结束: 排除自身、PID 0 与关键进程 (结束关键进程可能触发系统崩溃检查)
pub fn is_killable(l: &LockerInfo, self_pid: u32) -> bool {
    l.pid != 0 && l.pid != self_pid && l.app_type != RM_CRITICAL
}

/// 相对路径补当前目录前缀 (RM 注册资源要求完整路径); 绝对路径原样
pub fn absolutize(p: &str) -> String {
    let path = std::path::Path::new(p);
    if path.is_absolute() {
        return p.to_string();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path).to_string_lossy().into_owned(),
        Err(_) => p.to_string(),
    }
}

// =====================================================================
// Win32 采集层
// =====================================================================

/// 查询占用进程 (Restart Manager): StartSession → RegisterResources →
/// GetList(ERROR_MORE_DATA 两段式) → EndSession。任一步失败返回错误文本。
#[cfg(windows)]
pub fn query_lockers(paths: &[String]) -> Result<Vec<LockerInfo>, String> {
    use crate::platform::windows::ffi;
    use crate::util::{os_error, wide};
    if paths.is_empty() {
        return Err("路径列表为空".into());
    }
    let mut handle: u32 = 0;
    let mut key = [0u16; 33]; // CCH_RM_SESSION_KEY(32) + 1
    let rc = unsafe { ffi::RmStartSession(&mut handle, 0, key.as_mut_ptr()) };
    if rc != ffi::ERROR_SUCCESS {
        return Err(format!("RmStartSession 失败: {}", os_error(rc)));
    }
    let result = (|| -> Result<Vec<LockerInfo>, String> {
        let abs: Vec<String> = paths.iter().map(|p| absolutize(p)).collect();
        let wides: Vec<Vec<u16>> = abs.iter().map(|p| wide(p)).collect();
        let ptrs: Vec<*const u16> = wides.iter().map(|w| w.as_ptr()).collect();
        let rc = unsafe {
            ffi::RmRegisterResources(
                handle,
                ptrs.len() as u32,
                ptrs.as_ptr(),
                0,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if rc != ffi::ERROR_SUCCESS {
            return Err(format!(
                "RmRegisterResources 失败 (路径不存在或不可访问?): {}",
                os_error(rc)
            ));
        }
        // 两段式取列表; 期间占用进程可能增多 → MORE_DATA 时重取 (最多 3 次)
        for _ in 0..3 {
            let mut needed: u32 = 0;
            let mut got: u32 = 0;
            let mut reasons: u32 = 0;
            let rc = unsafe {
                ffi::RmGetList(
                    handle,
                    &mut needed,
                    &mut got,
                    std::ptr::null_mut(),
                    &mut reasons,
                )
            };
            if rc == ffi::ERROR_SUCCESS {
                return Ok(Vec::new());
            }
            if rc != ffi::ERROR_MORE_DATA {
                return Err(format!("RmGetList 失败: {}", os_error(rc)));
            }
            if needed == 0 {
                return Ok(Vec::new());
            }
            let mut buf: Vec<ffi::RM_PROCESS_INFO> =
                (0..needed).map(|_| unsafe { std::mem::zeroed() }).collect();
            let mut needed2: u32 = 0;
            got = needed;
            let rc = unsafe {
                ffi::RmGetList(
                    handle,
                    &mut needed2,
                    &mut got,
                    buf.as_mut_ptr(),
                    &mut reasons,
                )
            };
            if rc == ffi::ERROR_SUCCESS {
                buf.truncate((got as usize).min(buf.len()));
                let list: Vec<LockerInfo> = buf.iter().map(from_rm).collect();
                return Ok(dedupe(list));
            }
            if rc != ffi::ERROR_MORE_DATA {
                return Err(format!("RmGetList 失败: {}", os_error(rc)));
            }
        }
        Err("占用进程列表持续变化, 请稍后重试".into())
    })();
    unsafe { ffi::RmEndSession(handle) };
    result
}

#[cfg(not(windows))]
pub fn query_lockers(paths: &[String]) -> Result<Vec<LockerInfo>, String> {
    let _ = paths;
    Err("文件解锁仅支持 Windows".into())
}

#[cfg(windows)]
fn from_rm(info: &crate::platform::windows::ffi::RM_PROCESS_INFO) -> LockerInfo {
    LockerInfo {
        pid: info.Process.dwProcessId,
        start100: ((info.Process.ProcessStartTime.dwHighDateTime as u64) << 32)
            | info.Process.ProcessStartTime.dwLowDateTime as u64,
        app_name: wide_field(&info.strAppName),
        service: wide_field(&info.strServiceShortName),
        app_type: info.ApplicationType,
        app_status: info.AppStatus,
        ts_session: info.TSSessionId,
        restartable: info.bRestartable != 0,
    }
}

// =====================================================================
// 测试 (纯逻辑)
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn locker(pid: u32, start: u64, ty: u32) -> LockerInfo {
        LockerInfo {
            pid,
            start100: start,
            app_name: format!("app{pid}.exe"),
            service: String::new(),
            app_type: ty,
            app_status: 1,
            ts_session: 0,
            restartable: false,
        }
    }

    #[test]
    fn parse_paths_cases() {
        let v = parse_paths("C:\\a.txt; \"C:\\b.txt\" \nC:\\a.txt;;\n  ");
        assert_eq!(v, vec!["C:\\a.txt".to_string(), "C:\\b.txt".to_string()]);
        assert!(parse_paths("").is_empty());
        assert!(parse_paths(" ; \n ").is_empty());
        // 内部空格保留
        assert_eq!(
            parse_paths("C:\\my file.txt"),
            vec!["C:\\my file.txt".to_string()]
        );
    }

    #[test]
    fn type_and_status_text() {
        assert_eq!(app_type_text(RM_MAIN_WINDOW), "主窗口");
        assert_eq!(app_type_text(RM_SERVICE), "服务");
        assert_eq!(app_type_text(RM_CRITICAL), "关键进程");
        assert_eq!(app_type_text(999), "未知");
        assert_eq!(status_text(0), "未知");
        assert_eq!(status_text(1), "运行中");
        assert_eq!(status_text(1 | 8), "运行中/已重启");
        assert_eq!(status_text(0x200), "未知"); // 未知位不误报
    }

    #[test]
    fn dedupe_by_pid_and_start() {
        let v = vec![
            locker(10, 100, 1),
            locker(10, 100, 1), // 重复 → 去
            locker(10, 200, 1), // pid 复用后新启动 → 留
            locker(11, 100, 3),
        ];
        let out = dedupe(v);
        assert_eq!(out.len(), 3);
        assert_eq!(out[1].start100, 200);
    }

    #[test]
    fn wide_field_truncates() {
        let buf: Vec<u16> = "notepad.exe\0junk".encode_utf16().collect();
        assert_eq!(wide_field(&buf), "notepad.exe");
        assert_eq!(wide_field(&[]), "");
        assert_eq!(wide_field(&[0u16, 65]), "");
    }

    #[test]
    fn killable_guards() {
        assert!(is_killable(&locker(42, 1, RM_MAIN_WINDOW), 99));
        assert!(!is_killable(&locker(99, 1, RM_MAIN_WINDOW), 99)); // 自身
        assert!(!is_killable(&locker(0, 1, RM_MAIN_WINDOW), 99)); // PID 0
        assert!(!is_killable(&locker(4, 1, RM_CRITICAL), 99)); // 关键进程
    }

    #[cfg(windows)]
    #[test]
    fn absolutize_windows_paths() {
        assert_eq!(absolutize(r"C:\a\b.txt"), r"C:\a\b.txt");
        assert_eq!(absolutize(r"\\srv\share\f.txt"), r"\\srv\share\f.txt");
        let rel = absolutize("rel.txt");
        assert!(rel.ends_with("rel.txt") && rel.len() > 7, "rel={rel}");
    }
}

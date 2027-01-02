//! privacy — 隐私痕迹清理 (注册表 MRU + 临时文件 + 剪贴板/回收站/DNS)

use crate::platform::windows::ffi;
use crate::util::{os_error, wide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pv {
    RecentDocs,
    RunMr,
    TypedPaths,
    FileDlg,
    Clipboard,
    InetCache,
    TempFiles,
    RecycleBin,
    JumpLists,
    DnsCache,
}

const EXPLORER: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer";

impl Pv {
    pub const ALL: [Pv; 10] = [
        Pv::RecentDocs,
        Pv::RunMr,
        Pv::TypedPaths,
        Pv::FileDlg,
        Pv::Clipboard,
        Pv::InetCache,
        Pv::TempFiles,
        Pv::RecycleBin,
        Pv::JumpLists,
        Pv::DnsCache,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pv::RecentDocs => "最近打开的文档",
            Pv::RunMr => "运行对话框历史",
            Pv::TypedPaths => "资源管理器地址栏",
            Pv::FileDlg => "文件打开/保存对话框历史",
            Pv::Clipboard => "剪贴板内容",
            Pv::InetCache => "临时 Internet 文件",
            Pv::TempFiles => "系统临时文件",
            Pv::RecycleBin => "回收站",
            Pv::JumpLists => "任务栏跳转列表",
            Pv::DnsCache => "DNS 解析缓存",
        }
    }

    /// 扫描估计: (条目数, 字节数); None = 无法预估 (显示 “—”)
    pub fn scan(self) -> Result<Option<(usize, u64)>, String> {
        match self {
            Pv::RecentDocs => reg_value_count(EXPLORER, "RecentDocs", true),
            Pv::RunMr => reg_value_count(EXPLORER, "RunMRU", false),
            Pv::TypedPaths => reg_value_count(EXPLORER, "TypedPaths", false),
            Pv::FileDlg => {
                let a = reg_value_count(EXPLORER, "ComDlg32\\LastVisitedPidlMRU", false)?;
                let b = reg_value_count(EXPLORER, "ComDlg32\\OpenSavePidlMRU", false)?;
                Ok(Some((a.unwrap_or((0, 0)).0 + b.unwrap_or((0, 0)).0, 0)))
            }
            Pv::Clipboard => Ok(Some((clipboard_available()?, 0))),
            Pv::InetCache => Ok(Some(dir_stats(&inetcache_dir()))),
            Pv::TempFiles => {
                let (n1, s1) = dir_stats(&std::env::temp_dir().to_string_lossy());
                let (n2, s2) = dir_stats(&windows_temp_dir());
                Ok(Some((n1 + n2, s1 + s2)))
            }
            Pv::RecycleBin => Ok(Some(dir_stats(&recycle_dir()))),
            Pv::JumpLists => {
                let (n1, s1) = dir_stats(&automatic_dest_dir());
                let (n2, s2) = dir_stats(&custom_dest_dir());
                Ok(Some((n1 + n2, s1 + s2)))
            }
            Pv::DnsCache => Ok(None), // 无公开查询接口
        }
    }

    /// 执行清理, 返回摘要文本
    pub fn clean(self) -> Result<String, String> {
        match self {
            Pv::RecentDocs => {
                clean_reg_values(EXPLORER, "RecentDocs", true).map(|n| format!("清除 {n} 个值"))
            }
            Pv::RunMr => {
                clean_reg_values(EXPLORER, "RunMRU", false).map(|n| format!("清除 {n} 个值"))
            }
            Pv::TypedPaths => {
                clean_reg_values(EXPLORER, "TypedPaths", false).map(|n| format!("清除 {n} 个值"))
            }
            Pv::FileDlg => {
                let a = clean_reg_values(EXPLORER, "ComDlg32\\LastVisitedPidlMRU", false)?;
                let b = clean_reg_values(EXPLORER, "ComDlg32\\OpenSavePidlMRU", false)?;
                Ok(format!("清除 {} 个值", a + b))
            }
            Pv::Clipboard => clean_clipboard().map(|_| "剪贴板已清空".to_string()),
            Pv::InetCache => clean_dirs(&[inetcache_dir()]),
            Pv::TempFiles => clean_dirs(&[
                std::env::temp_dir().to_string_lossy().into_owned(),
                windows_temp_dir(),
            ]),
            Pv::RecycleBin => empty_recycle_bin(),
            Pv::JumpLists => clean_dirs(&[automatic_dest_dir(), custom_dest_dir()]),
            Pv::DnsCache => {
                // dnsapi 导出无参数的 DnsFlushResolverCache (等价 ipconfig /flushdns;
                // mingw 的 dnsapi.def 未含旧名 DnsFlushCache)。BOOL=False 必须报告，
                // 不能把“调用已返回”误写成“缓存已清空”。
                if unsafe { ffi::DnsFlushResolverCache() } == 0 {
                    Err(format!(
                        "清空 DNS 解析缓存失败: {}",
                        crate::util::last_error()
                    ))
                } else {
                    Ok("DNS 解析缓存已清空".to_string())
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 注册表辅助
// ---------------------------------------------------------------------------

fn open_key(sub: &str, access: ffi::DWORD) -> Result<ffi::HKEY, String> {
    let s = wide(sub);
    let mut key: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            ffi::HKEY_CURRENT_USER,
            s.as_ptr(),
            0,
            access | ffi::KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if st != 0 {
        return Err(os_error(st as u32));
    }
    Ok(key)
}

fn value_names(key: ffi::HKEY) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut index: ffi::DWORD = 0;
    loop {
        let mut name_buf = [0u16; 16384];
        let mut name_len = name_buf.len() as ffi::DWORD;
        let st = unsafe {
            ffi::RegEnumValueW(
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
        if st as u32 == ffi::ERROR_NO_MORE_ITEMS {
            break;
        }
        if st != 0 {
            return Err(format!("枚举注册表值失败: {}", os_error(st as u32)));
        }
        out.push(crate::util::wbuf(&name_buf[..name_len as usize]));
        index += 1;
    }
    Ok(out)
}

fn subkey_names(key: ffi::HKEY) -> Result<Vec<String>, String> {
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
        if st as u32 == ffi::ERROR_NO_MORE_ITEMS {
            break;
        }
        if st != 0 {
            return Err(format!("枚举注册表子键失败: {}", os_error(st as u32)));
        }
        out.push(crate::util::wbuf(&name_buf[..name_len as usize]));
        index += 1;
    }
    Ok(out)
}

/// 估算键内值数量; with_subkeys = 同时统计子键内的值 (RecentDocs 每扩展一个子键)
fn reg_value_count(
    base: &str,
    sub: &str,
    with_subkeys: bool,
) -> Result<Option<(usize, u64)>, String> {
    let full = format!("{base}\\{sub}");
    let key = open_key(&full, ffi::KEY_READ)?;
    let result = (|| -> Result<usize, String> {
        let mut n = value_names(key)?.len();
        if with_subkeys {
            for sk in subkey_names(key)? {
                let mut sub_key: ffi::HKEY = 0;
                let s = wide(&sk);
                let st =
                    unsafe { ffi::RegOpenKeyExW(key, s.as_ptr(), 0, ffi::KEY_READ, &mut sub_key) };
                if st != 0 {
                    return Err(format!("打开子键 {sk} 失败: {}", os_error(st as u32)));
                }
                let names = value_names(sub_key);
                unsafe { ffi::RegCloseKey(sub_key) };
                n += names?.len();
            }
        }
        Ok(n)
    })();
    unsafe { ffi::RegCloseKey(key) };
    result.map(|n| Some((n, 0)))
}

fn clean_reg_values(base: &str, sub: &str, with_subkeys: bool) -> Result<usize, String> {
    let full = format!("{base}\\{sub}");
    let key = open_key(&full, ffi::KEY_WRITE | ffi::KEY_QUERY_VALUE)?;
    let result = (|| -> Result<usize, String> {
        let mut removed = 0usize;
        let mut failures = Vec::new();
        for name in value_names(key)? {
            let v = wide(&name);
            let st = unsafe { ffi::RegDeleteValueW(key, v.as_ptr()) };
            if st == 0 {
                removed += 1;
            } else {
                failures.push(format!("{name}: {}", os_error(st as u32)));
            }
        }
        if with_subkeys {
            for sk in subkey_names(key)? {
                let mut sub_key: ffi::HKEY = 0;
                let s = wide(&sk);
                let st =
                    unsafe { ffi::RegOpenKeyExW(key, s.as_ptr(), 0, ffi::KEY_WRITE, &mut sub_key) };
                if st != 0 {
                    failures.push(format!("子键 {sk}: {}", os_error(st as u32)));
                    continue;
                }
                match value_names(sub_key) {
                    Ok(names) => {
                        for name in names {
                            let v = wide(&name);
                            let st = unsafe { ffi::RegDeleteValueW(sub_key, v.as_ptr()) };
                            if st == 0 {
                                removed += 1;
                            } else {
                                failures.push(format!("{sk}\\{name}: {}", os_error(st as u32)));
                            }
                        }
                    }
                    Err(e) => failures.push(format!("子键 {sk}: {e}")),
                }
                unsafe { ffi::RegCloseKey(sub_key) };
            }
        }
        if failures.is_empty() {
            Ok(removed)
        } else {
            Err(format!(
                "已清除 {removed} 个值，{} 项失败：{}",
                failures.len(),
                failures.join("；")
            ))
        }
    })();
    unsafe { ffi::RegCloseKey(key) };
    result
}

// ---------------------------------------------------------------------------
// 剪贴板
// ---------------------------------------------------------------------------

fn clipboard_available() -> Result<usize, String> {
    if unsafe { ffi::OpenClipboard(0) } == 0 {
        return Err("剪贴板被其他程序占用".into());
    }
    let formats = [1u32, 2, 8, 13, 15]; // TEXT/BITMAP/DIB/UNICODETEXT/HDROP
    let n = formats
        .iter()
        .filter(|&&f| unsafe { ffi::IsClipboardFormatAvailable(f) } != 0)
        .count();
    unsafe { ffi::CloseClipboard() };
    Ok(n)
}

fn clean_clipboard() -> Result<(), String> {
    // 历史与系统剪贴板在同一个函数内完成，避免第二次 OpenClipboard
    //掩盖第一次操作的错误；失败时明确说明历史已经清空。
    crate::tools::cliphist::clear_and_empty()
}

// ---------------------------------------------------------------------------
// 文件辅助
// ---------------------------------------------------------------------------

fn inetcache_dir() -> String {
    std::env::var("LOCALAPPDATA")
        .map(|l| format!("{l}\\Microsoft\\Windows\\INetCache"))
        .unwrap_or_else(|_| String::new())
}

fn windows_temp_dir() -> String {
    std::env::var("SystemRoot")
        .map(|r| format!("{r}\\Temp"))
        .unwrap_or_else(|_| String::new())
}

fn recycle_dir() -> String {
    std::env::var("SystemDrive")
        .map(|d| format!("{d}\\$Recycle.Bin"))
        .unwrap_or_else(|_| "C:\\$Recycle.Bin".into())
}

fn automatic_dest_dir() -> String {
    std::env::var("APPDATA")
        .map(|a| format!("{a}\\Microsoft\\Windows\\Recent\\AutomaticDestinations"))
        .unwrap_or_default()
}

fn custom_dest_dir() -> String {
    std::env::var("APPDATA")
        .map(|a| format!("{a}\\Microsoft\\Windows\\Recent\\CustomDestinations"))
        .unwrap_or_default()
}

/// 递归统计 (文件数, 字节数) — best-effort, 无权限目录返回0
fn dir_stats(dir: &str) -> (usize, u64) {
    if dir.is_empty() {
        return (0, 0);
    }
    let mut files = 0usize;
    let mut bytes = 0u64;
    // 栈中保存真实递归深度，不能把“已访问目录总数”当深度，否则宽目录会被提前截断。
    let mut stack = vec![(dir.to_string(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        if depth > 512 {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push((p.to_string_lossy().to_string(), depth + 1));
            } else {
                files += 1;
                if let Ok(md) = e.metadata() {
                    bytes += md.len();
                }
            }
        }
    }
    (files, bytes)
}

/// 清理一组目录并聚合结果。任何无法读取/删除的项都返回 Err，
/// 否则调用方会把“部分失败”误报为全部清理完成。
fn clean_dirs(dirs: &[String]) -> Result<String, String> {
    let mut ok = 0usize;
    let mut fail = 0usize;
    for dir in dirs {
        let (a, f) = clear_dir(dir);
        ok += a;
        fail += f;
    }
    let summary = format!("删除 {ok} 项，{fail} 项失败或被占用跳过");
    if fail == 0 {
        Ok(summary)
    } else {
        Err(format!("部分清理失败：{summary}"))
    }
}

/// 删除目录内容 (保留目录本身): (成功数, 失败数)
fn clear_dir(dir: &str) -> (usize, usize) {
    if dir.is_empty() {
        return (0, 0);
    }
    let mut ok = 0usize;
    let mut fail = 0usize;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 1);
    };
    for e in rd {
        let e = match e {
            Ok(e) => e,
            Err(_) => {
                fail += 1;
                continue;
            }
        };
        let p = e.path();
        let r = if p.is_dir() {
            std::fs::remove_dir_all(&p)
        } else {
            std::fs::remove_file(&p)
        };
        if r.is_ok() {
            ok += 1;
        } else {
            fail += 1;
        }
    }
    (ok, fail)
}

fn empty_recycle_bin() -> Result<String, String> {
    let hr = unsafe {
        ffi::SHEmptyRecycleBinW(
            0,
            std::ptr::null(),
            ffi::SHERB_NOCONFIRMATION | ffi::SHERB_NOPROGRESSUI | ffi::SHERB_NOSOUND,
        )
    };
    if hr == 0 {
        Ok("回收站已清空".to_string())
    } else if hr == ffi::HRESULT_FILE_NOT_FOUND {
        Ok("回收站为空".to_string())
    } else if hr == ffi::HRESULT_ACCESS_DENIED {
        Err("清空回收站需要管理员权限".into())
    } else {
        Err(format!("清空回收站失败 (HRESULT 0x{:08X})", hr as u32))
    }
}

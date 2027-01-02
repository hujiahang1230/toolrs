//! apps — 已安装程序 (卸载注册表键)

use crate::platform::windows::ffi;
use crate::util::{human_size, last_error, wbuf, wide};

pub struct AppRow {
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// 预估大小 (已格式化, 可为空)
    pub size: String,
    pub uninstall: String,
}

fn read_sz(key: ffi::HKEY, name: &str) -> String {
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
    if st != 0 {
        return String::new();
    }
    if ty == ffi::REG_DWORD && size == 4 {
        let mut b = [0u8; 4];
        let st = unsafe {
            ffi::RegQueryValueExW(
                key,
                n.as_ptr(),
                std::ptr::null_mut(),
                &mut ty,
                b.as_mut_ptr(),
                &mut size,
            )
        };
        if st != 0 {
            return String::new();
        }
        let v = u32::from_le_bytes(b);
        // EstimatedSize 单位为 KB
        if name == "EstimatedSize" {
            return human_size(v as u64 * 1024);
        }
        return v.to_string();
    }
    let mut buf = vec![0u16; (size as usize / 2 + 1).max(2)];
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    if st != 0 {
        return String::new();
    }
    let units = (size as usize / 2).min(buf.len().saturating_sub(1));
    wbuf(&buf[..units])
}

fn enum_uninstall_root(hive: ffi::HKEY, sub: &str, out: &mut Vec<AppRow>) {
    let s = wide(sub);
    let mut root: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            hive,
            s.as_ptr(),
            0,
            ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
            &mut root,
        )
    };
    if st != 0 {
        return;
    }
    let mut index: ffi::DWORD = 0;
    loop {
        let mut name_buf = [0u16; 512];
        let mut name_len = name_buf.len() as ffi::DWORD;
        let st = unsafe {
            ffi::RegEnumKeyExW(
                root,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if st != 0 {
            break;
        }
        let sub_name = wbuf(&name_buf[..name_len as usize]);
        let sn = wide(&sub_name);
        let mut key: ffi::HKEY = 0;
        let st = unsafe {
            ffi::RegOpenKeyExW(
                root,
                sn.as_ptr(),
                0,
                ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if st == 0 {
            let display = read_sz(key, "DisplayName");
            if !display.is_empty() {
                out.push(AppRow {
                    name: display,
                    version: read_sz(key, "DisplayVersion"),
                    publisher: read_sz(key, "Publisher"),
                    size: read_sz(key, "EstimatedSize"),
                    uninstall: read_sz(key, "UninstallString"),
                });
            }
            unsafe { ffi::RegCloseKey(key) };
        }
        index += 1;
    }
    unsafe { ffi::RegCloseKey(root) };
}

/// 收集已安装程序列表 (按名称排序)
pub fn collect() -> Result<Vec<AppRow>, String> {
    let mut rows = Vec::new();
    const ROOTS: [(&str, &str); 3] = [
        (
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            "HKLM",
            "SOFTWARE\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            "HKCU",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ];
    for (hive_name, sub) in ROOTS {
        let hive = if hive_name == "HKLM" {
            ffi::HKEY_LOCAL_MACHINE
        } else {
            ffi::HKEY_CURRENT_USER
        };
        enum_uninstall_root(hive, sub, &mut rows);
    }
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    rows.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    Ok(rows)
}

/// 拆分卸载命令。Windows 注册表中的 UninstallString 不统一加引号，
/// 因此未加引号时不能简单在第一个空格处截断；优先定位可执行文件扩展名。
fn split_uninstall_command(cmd: &str) -> Result<(&str, Option<&str>), String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return Err("该程序没有可用的卸载命令".into());
    }
    fn params(rest: &str) -> Option<&str> {
        let rest = rest.trim();
        if rest.is_empty() {
            None
        } else {
            Some(rest)
        }
    }
    if let Some(rest) = cmd.strip_prefix('"') {
        let Some(end) = rest.find('"') else {
            return Err("卸载命令的引号不完整".into());
        };
        let file = &rest[..end];
        if file.is_empty() {
            return Err("卸载命令缺少可执行文件路径".into());
        }
        return Ok((file, params(&rest[end + 1..])));
    }

    // 常见形式：C:\Program Files\App\uninstall.exe /S。
    // `.exe` 后必须是空格或命令结束，避免把参数中的 .exe 误当程序路径。
    let bytes = cmd.as_bytes();
    let mut executable_end = None;
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i] == b'.' && bytes[i + 1..i + 4].eq_ignore_ascii_case(b"exe") {
            let end = i + 4;
            if end == bytes.len() || bytes[end].is_ascii_whitespace() {
                executable_end = Some(end);
                break;
            }
        }
    }
    let end = executable_end.or_else(|| cmd.find(|c: char| c.is_whitespace()));
    let (file, rest) = match end {
        Some(end) => (&cmd[..end], &cmd[end..]),
        None => (cmd, ""),
    };
    if file.is_empty() {
        return Err("卸载命令缺少可执行文件路径".into());
    }
    Ok((file, params(rest)))
}

/// 执行卸载命令 (解析引号/空格分词后 ShellExecute)
pub fn uninstall(cmd: &str) -> Result<(), String> {
    let (file, params) = split_uninstall_command(cmd)?;
    let f = wide(file);
    let p = params.map(wide);
    let ret = unsafe {
        ffi::ShellExecuteW(
            0,
            wide("open").as_ptr(),
            f.as_ptr(),
            p.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null()),
            std::ptr::null(),
            ffi::SW_SHOWNORMAL,
        )
    };
    if ret <= 32 {
        return Err(format!(
            "启动卸载程序失败 (ShellExecute 返回 {ret}), 最后错误: {}",
            last_error()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::split_uninstall_command;

    #[test]
    fn split_quoted_uninstall_command() {
        let (file, params) =
            split_uninstall_command("\"C:\\Program Files\\App\\uninstall.exe\" /S").unwrap();
        assert_eq!(file, r"C:\Program Files\App\uninstall.exe");
        assert_eq!(params, Some("/S"));
    }

    #[test]
    fn split_unquoted_path_with_spaces() {
        let (file, params) =
            split_uninstall_command(r"C:\Program Files\App\uninstall.exe /S /NorCrash").unwrap();
        assert_eq!(file, r"C:\Program Files\App\uninstall.exe");
        assert_eq!(params, Some("/S /NorCrash"));

        let (file, params) = split_uninstall_command(r"C:\Tools\Uninstall.EXE").unwrap();
        assert_eq!(file, r"C:\Tools\Uninstall.EXE");
        assert_eq!(params, None);
    }

    #[test]
    fn split_rejects_incomplete_or_empty_commands() {
        assert!(split_uninstall_command("").is_err());
        assert!(split_uninstall_command("\"C:\\Tools\\uninstall.exe").is_err());
        assert!(split_uninstall_command("\"\" /S").is_err());
    }
}

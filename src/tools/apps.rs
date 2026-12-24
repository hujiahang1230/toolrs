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
        let sub_name = wbuf(&name_buf[..name_len as usize + 1]);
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

/// 执行卸载命令 (解析引号/空格分词后 ShellExecute)
pub fn uninstall(cmd: &str) -> Result<(), String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return Err("该程序没有可用的卸载命令".into());
    }
    let (file, params): (&str, Option<&str>) = if let Some(rest) = cmd.strip_prefix('"') {
        match rest.find('"') {
            Some(i) => (&rest[..i], {
                let p = rest[i + 1..].trim();
                if p.is_empty() {
                    None
                } else {
                    Some(p)
                }
            }),
            None => (cmd, None),
        }
    } else {
        match cmd.find(' ') {
            Some(i) => (&cmd[..i], {
                let p = cmd[i + 1..].trim();
                if p.is_empty() {
                    None
                } else {
                    Some(p)
                }
            }),
            None => (cmd, None),
        }
    };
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

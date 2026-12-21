//! startup — 自启动项管理 (注册表 Run/RunOnce + 启动文件夹)

use crate::ffi;
use crate::util::{last_error, os_error, wbuf, wide};

pub enum Kind {
    Reg {
        hive: ffi::HKEY,
        sub: String,
        val: String,
    },
    File { path: String },
}

pub struct Item {
    /// 来源标签, 如 "HKCU Run" / "启动文件夹"
    pub source: String,
    pub name: String,
    pub cmd: String,
    pub kind: Kind,
}

fn read_sz_value(key: ffi::HKEY, name: &str) -> Option<String> {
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
    if st != 0 || (ty != ffi::REG_SZ && ty != ffi::REG_EXPAND_SZ) {
        return None;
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
        return None;
    }
    let units = (size as usize / 2).min(buf.len().saturating_sub(1));
    Some(wbuf(&buf[..units]))
}

fn enum_run_key(hive: ffi::HKEY, sub: &str, source: &str, out: &mut Vec<Item>) {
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
        return;
    }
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
        if st as u32 == ffi::ERROR_NO_MORE_ITEMS || st != 0 {
            break;
        }
        let name = wbuf(&name_buf[..name_len as usize + 1]);
        if let Some(cmd) = read_sz_value(key, &name) {
            if !cmd.trim().is_empty() {
                out.push(Item {
                    source: source.to_string(),
                    name: name.clone(),
                    cmd,
                    kind: Kind::Reg {
                        hive,
                        sub: sub.to_string(),
                        val: name,
                    },
                });
            }
        }
        index += 1;
    }
    unsafe { ffi::RegCloseKey(key) };
}

fn enum_startup_folder(dir: &str, source: &str, out: &mut Vec<Item>) {
    let pattern = wide(&format!("{}\\*", dir.trim_end_matches('\\')));
    let mut data: ffi::WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe { ffi::FindFirstFileW(pattern.as_ptr(), &mut data) };
    if h == ffi::INVALID_HANDLE_VALUE {
        return;
    }
    loop {
        let attr = data.dwFileAttributes;
        if attr & ffi::FILE_ATTRIBUTE_DIRECTORY == 0 {
            let name = wbuf(&data.cFileName);
            if !name.is_empty() {
                let path = format!("{}\\{}", dir.trim_end_matches('\\'), name);
                out.push(Item {
                    source: source.to_string(),
                    name,
                    cmd: path.clone(),
                    kind: Kind::File { path },
                });
            }
        }
        if unsafe { ffi::FindNextFileW(h, &mut data) } == 0 {
            break;
        }
    }
    unsafe { ffi::FindClose(h) };
}

/// 收集全部自启动项
pub fn collect() -> Result<Vec<Item>, String> {
    let mut items = Vec::new();

    // 注册表 Run / RunOnce (64 位视图 + WOW6432Node)
    enum_run_key(
        ffi::HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKCU Run",
        &mut items,
    );
    enum_run_key(
        ffi::HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKCU RunOnce",
        &mut items,
    );
    enum_run_key(
        ffi::HKEY_LOCAL_MACHINE,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKLM Run",
        &mut items,
    );
    enum_run_key(
        ffi::HKEY_LOCAL_MACHINE,
        "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKLM RunOnce",
        &mut items,
    );
    enum_run_key(
        ffi::HKEY_LOCAL_MACHINE,
        "Software\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKLM Run (32位)",
        &mut items,
    );
    enum_run_key(
        ffi::HKEY_LOCAL_MACHINE,
        "Software\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKLM RunOnce (32位)",
        &mut items,
    );

    // 启动文件夹 (用户 + 公共)
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = format!("{appdata}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        enum_startup_folder(&dir, "启动文件夹", &mut items);
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        let dir = format!("{pd}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        enum_startup_folder(&dir, "公共启动文件夹", &mut items);
    }

    Ok(items)
}

/// 删除自启动项 (注册表值 / 启动文件夹中的文件)
pub fn remove(item: &Item) -> Result<(), String> {
    match &item.kind {
        Kind::Reg { hive, sub, val } => {
            let s = wide(sub);
            let mut key: ffi::HKEY = 0;
            let st = unsafe {
                ffi::RegOpenKeyExW(
                    *hive,
                    s.as_ptr(),
                    0,
                    ffi::KEY_READ | ffi::KEY_WRITE | ffi::KEY_WOW64_64KEY,
                    &mut key,
                )
            };
            if st != 0 {
                return Err(format!("打开键失败: {}", os_error(st as u32)));
            }
            let v = wide(val);
            let st = unsafe { ffi::RegDeleteValueW(key, v.as_ptr()) };
            unsafe { ffi::RegCloseKey(key) };
            if st != 0 {
                return Err(format!("删除注册表值失败: {}", os_error(st as u32)));
            }
            Ok(())
        }
        Kind::File { path } => {
            let p = wide(path);
            if unsafe { ffi::DeleteFileW(p.as_ptr()) } == 0 {
                return Err(format!("删除文件失败: {}", last_error()));
            }
            Ok(())
        }
    }
}

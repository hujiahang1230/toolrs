//! startup — 自启动项统一管理 (Autoruns 风格)
//!
//! 覆盖: 注册表 Run/RunOnce (含禁用镜像键) · 启动文件夹 (含 .disabled) ·
//! 计划任务 (登录/启动触发) · 自动启动服务/驱动 · 浏览器扩展 (只读)。
//! 启用/禁用: 注册表值在 `…Run` ↔ `…RunDisabled` 间移动; 文件夹项改名
//! `.disabled`; 计划任务走 schtasks; 服务改启动类型; 扩展需在浏览器内管理。

use crate::platform::windows::ffi;
use crate::tools::{browsext, tasks};
use crate::util::{last_error, os_error, wide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cat {
    Reg,
    Folder,
    Task,
    Svc,
    Ext,
}

impl Cat {
    pub fn label(self) -> &'static str {
        match self {
            Cat::Reg => "注册表",
            Cat::Folder => "启动文件夹",
            Cat::Task => "计划任务",
            Cat::Svc => "服务",
            Cat::Ext => "浏览器扩展",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    Reg {
        hive: ffi::HKEY,
        sub: String,
        val: String,
    },
    /// path = 当前实际路径 (禁用态带 .disabled 后缀)
    File {
        path: String,
    },
    Task {
        path: String,
    },
    Svc {
        name: String,
        /// 枚举时的原始 Start 值；禁用后也用于恢复引导/系统类型。
        start_type: u32,
    },
    Ext,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub cat: Cat,
    pub name: String,
    /// 详情 (命令 / 触发器 / 版本 …)
    pub detail: String,
    /// 来源位置 (键路径 / 目录 / 任务路径 …)
    pub location: String,
    pub enabled: bool,
    pub kind: Kind,
}

const DISABLED_SUFFIX: &str = "Disabled";
const FILE_DISABLED_SUFFIX: &str = ".disabled";

/// 注册表键切换: `…Run` ↔ `…RunDisabled` (纯函数, 供测试)
pub fn toggle_reg_sub(sub: &str, disable: bool) -> String {
    if disable {
        if sub.ends_with(DISABLED_SUFFIX) {
            sub.to_string()
        } else {
            format!("{sub}{DISABLED_SUFFIX}")
        }
    } else if let Some(stripped) = sub.strip_suffix(DISABLED_SUFFIX) {
        stripped.to_string()
    } else {
        sub.to_string()
    }
}

// ---------------------------------------------------------------------------
// 注册表 Run / RunOnce (含禁用镜像)
// ---------------------------------------------------------------------------

fn query_value_raw(key: ffi::HKEY, name: &str) -> Result<Option<(ffi::DWORD, Vec<u8>)>, u32> {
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
    if st as u32 == ffi::ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if st != 0 {
        return Err(st as u32);
    }
    if size == 0 {
        return Ok(Some((ty, Vec::new())));
    }
    let mut buf = vec![0u8; size as usize];
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    if st != 0 {
        return Err(st as u32);
    }
    buf.truncate(size as usize);
    Ok(Some((ty, buf)))
}

fn read_value_raw(key: ffi::HKEY, name: &str) -> Option<(ffi::DWORD, Vec<u8>)> {
    query_value_raw(key, name).ok().flatten()
}

fn read_sz_value(key: ffi::HKEY, name: &str) -> Option<String> {
    let (ty, buf) = read_value_raw(key, name)?;
    if ty != ffi::REG_SZ && ty != ffi::REG_EXPAND_SZ {
        return None;
    }
    let units: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some(crate::util::wbuf(&units[..end]))
}

fn enum_run_key(hive: ffi::HKEY, sub: &str, location: &str, enabled: bool, out: &mut Vec<Item>) {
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
        let name = crate::util::wbuf(&name_buf[..name_len as usize]);
        if let Some(cmd) = read_sz_value(key, &name) {
            if !cmd.trim().is_empty() {
                out.push(Item {
                    cat: Cat::Reg,
                    name: name.clone(),
                    detail: cmd,
                    location: location.to_string(),
                    enabled,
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

// ---------------------------------------------------------------------------
// 启动文件夹
// ---------------------------------------------------------------------------

fn enum_startup_folder(dir: &str, location: &str, out: &mut Vec<Item>) {
    let pattern = wide(&crate::tools::scan::api_path(&format!(
        "{}\\*",
        dir.trim_end_matches('\\')
    )));
    let mut data: ffi::WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe { ffi::FindFirstFileW(pattern.as_ptr(), &mut data) };
    if h == ffi::INVALID_HANDLE_VALUE {
        return;
    }
    loop {
        let attr = data.dwFileAttributes;
        if attr & ffi::FILE_ATTRIBUTE_DIRECTORY == 0 {
            let file = crate::util::wbuf(&data.cFileName);
            if !file.is_empty() {
                let path = format!("{}\\{}", dir.trim_end_matches('\\'), file);
                let (name, enabled) = match file.strip_suffix(FILE_DISABLED_SUFFIX) {
                    Some(stem) => (stem.to_string(), false),
                    None => (file, true),
                };
                out.push(Item {
                    cat: Cat::Folder,
                    name,
                    detail: path.clone(),
                    location: location.to_string(),
                    enabled,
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

// ---------------------------------------------------------------------------
// 汇总
// ---------------------------------------------------------------------------

/// 收集全部自启动项 (best-effort: 个别来源无权限时跳过)
pub fn collect() -> Vec<Item> {
    let mut items = Vec::new();

    // 注册表 Run / RunOnce: 6 个常规键 + 6 个禁用镜像键
    let bases: [(ffi::HKEY, &str, &str); 3] = [
        (
            ffi::HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion",
            "HKCU",
        ),
        (
            ffi::HKEY_LOCAL_MACHINE,
            "Software\\Microsoft\\Windows\\CurrentVersion",
            "HKLM",
        ),
        (
            ffi::HKEY_LOCAL_MACHINE,
            "Software\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion",
            "HKLM (32位)",
        ),
    ];
    for (hive, base, label) in bases {
        for suffix in ["Run", "RunOnce"] {
            let sub = format!("{base}\\{suffix}");
            enum_run_key(hive, &sub, &format!("{label} {suffix}"), true, &mut items);
            let dsub = format!("{base}\\{suffix}{DISABLED_SUFFIX}");
            enum_run_key(
                hive,
                &dsub,
                &format!("{label} {suffix} (已禁用)"),
                false,
                &mut items,
            );
        }
    }

    // 启动文件夹 (用户 + 公共)
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = format!("{appdata}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        enum_startup_folder(&dir, "启动文件夹", &mut items);
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        let dir = format!("{pd}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        enum_startup_folder(&dir, "公共启动文件夹", &mut items);
    }

    // 计划任务 (登录/启动触发)
    for t in tasks::collect() {
        items.push(Item {
            cat: Cat::Task,
            name: t.name,
            detail: format!(
                "{} · {}",
                t.trigger,
                if t.author.is_empty() {
                    "未知作者"
                } else {
                    &t.author
                }
            ),
            location: t.path.clone(),
            enabled: t.enabled,
            kind: Kind::Task { path: t.path },
        });
    }

    // 自动启动的服务与驱动
    if let Ok(rows) = crate::tools::svc::autostart_rows() {
        for r in rows {
            items.push(Item {
                cat: Cat::Svc,
                name: r.display.clone(),
                detail: format!(
                    "{} · {}{}{}",
                    r.name,
                    r.start,
                    if r.delayed { " · 延迟" } else { "" },
                    if r.state.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", r.state)
                    }
                ),
                location: "服务".to_string(),
                enabled: r.start != "已禁用",
                kind: Kind::Svc {
                    name: r.name,
                    start_type: r.start_type,
                },
            });
        }
    }

    // 浏览器扩展 (只读)
    for e in browsext::collect() {
        items.push(Item {
            cat: Cat::Ext,
            name: e.name,
            detail: format!("{} · {}", e.version, e.dir),
            location: format!("{} · {}", e.browser, e.profile),
            enabled: true,
            kind: Kind::Ext,
        });
    }

    items
}

// ---------------------------------------------------------------------------
// 启用 / 禁用
// ---------------------------------------------------------------------------

fn move_reg_value(hive: ffi::HKEY, src_sub: &str, dst_sub: &str, val: &str) -> Result<(), String> {
    // 源键保持读写句柄到结束，避免写完目标后才发现无法删除源值。
    let src_w = wide(src_sub);
    let mut src: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegOpenKeyExW(
            hive,
            src_w.as_ptr(),
            0,
            ffi::KEY_READ | ffi::KEY_WRITE | ffi::KEY_WOW64_64KEY,
            &mut src,
        )
    };
    if st != 0 {
        return Err(format!("打开源键失败: {}", os_error(st as u32)));
    }
    let (ty, data) = match query_value_raw(src, val) {
        Ok(Some(value)) => value,
        Ok(None) => {
            unsafe { ffi::RegCloseKey(src) };
            return Err("读取原值失败：源值不存在".into());
        }
        Err(code) => {
            unsafe { ffi::RegCloseKey(src) };
            return Err(format!("读取原值失败: {}", os_error(code)));
        }
    };

    let dst_w = wide(dst_sub);
    let mut dst: ffi::HKEY = 0;
    let st = unsafe {
        ffi::RegCreateKeyExW(
            hive,
            dst_w.as_ptr(),
            0,
            std::ptr::null(),
            0,
            ffi::KEY_READ | ffi::KEY_WRITE | ffi::KEY_WOW64_64KEY,
            std::ptr::null(),
            &mut dst,
            std::ptr::null_mut(),
        )
    };
    if st != 0 {
        unsafe { ffi::RegCloseKey(src) };
        return Err(format!("创建目标键失败: {}", os_error(st as u32)));
    }
    // 保存目标原值，-source 删除失败时可恢复，而不是简单删除目标。
    let previous = match query_value_raw(dst, val) {
        Ok(value) => value,
        Err(code) => {
            unsafe {
                ffi::RegCloseKey(dst);
                ffi::RegCloseKey(src);
            }
            return Err(format!("读取目标原值失败: {}", os_error(code)));
        }
    };
    let v = wide(val);
    let st = unsafe {
        ffi::RegSetValueExW(
            dst,
            v.as_ptr(),
            0,
            ty,
            data.as_ptr(),
            data.len() as ffi::DWORD,
        )
    };
    if st != 0 {
        unsafe {
            ffi::RegCloseKey(dst);
            ffi::RegCloseKey(src);
        }
        return Err(format!("写入目标值失败: {}", os_error(st as u32)));
    }

    let delete_st = unsafe { ffi::RegDeleteValueW(src, v.as_ptr()) };
    if delete_st != 0 {
        let rollback_st = match previous {
            Some((old_ty, old_data)) => unsafe {
                ffi::RegSetValueExW(
                    dst,
                    v.as_ptr(),
                    0,
                    old_ty,
                    old_data.as_ptr(),
                    old_data.len() as ffi::DWORD,
                )
            },
            None => unsafe { ffi::RegDeleteValueW(dst, v.as_ptr()) },
        };
        unsafe {
            ffi::RegCloseKey(dst);
            ffi::RegCloseKey(src);
        }
        let delete_error = os_error(delete_st as u32);
        if rollback_st != 0 {
            return Err(format!(
                "删除原值失败: {delete_error}；回滚目标值也失败: {}，源和目标可能同时存在",
                os_error(rollback_st as u32)
            ));
        }
        return Err(format!("删除原值失败: {delete_error}；已回滚目标值"));
    }
    unsafe {
        ffi::RegCloseKey(dst);
        ffi::RegCloseKey(src);
    }
    Ok(())
}

fn rename_file(from: &str, to: &str) -> Result<(), String> {
    let from_api = crate::tools::scan::api_path(from);
    let to_api = crate::tools::scan::api_path(to);
    std::fs::rename(&from_api, &to_api)
        .map_err(|e| format!("重命名失败 ({from} → {to}): {e}"))
}

/// 启用/禁用启动项
pub fn set_enabled(item: &Item, enable: bool) -> Result<(), String> {
    match &item.kind {
        Kind::Reg { hive, sub, val } => {
            let dst = toggle_reg_sub(sub, !enable);
            if dst == *sub {
                return Ok(());
            }
            move_reg_value(*hive, sub, &dst, val)
        }
        Kind::File { path } => {
            if enable {
                let Some(orig) = path.strip_suffix(FILE_DISABLED_SUFFIX) else {
                    return Ok(());
                };
                rename_file(path, orig)
            } else {
                if path.ends_with(FILE_DISABLED_SUFFIX) {
                    return Ok(());
                }
                rename_file(path, &format!("{path}{FILE_DISABLED_SUFFIX}"))
            }
        }
        Kind::Task { path } => tasks::set_enabled(path, enable),
        Kind::Svc { name, start_type } => {
            crate::tools::svc::set_start_type(name, enable, *start_type)
        }
        Kind::Ext => Err("浏览器扩展的启用/禁用需在浏览器中管理".into()),
    }
}

// ---------------------------------------------------------------------------
// 删除
// ---------------------------------------------------------------------------

/// 删除启动项 (服务与浏览器扩展不支持删除)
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
            let p = wide(&crate::tools::scan::api_path(path));
            if unsafe { ffi::DeleteFileW(p.as_ptr()) } == 0 {
                return Err(format!("删除文件失败: {}", last_error()));
            }
            Ok(())
        }
        Kind::Task { path } => tasks::delete(path),
        Kind::Svc { .. } => Err("服务不能在此删除, 可用“禁用”改为不自动启动".into()),
        Kind::Ext => Err("请在浏览器的扩展页中移除该扩展".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_suffix_roundtrip() {
        // 注册表键
        let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
        let disabled = toggle_reg_sub(run, true);
        assert!(disabled.ends_with("RunDisabled"));
        assert_eq!(toggle_reg_sub(&disabled, false), run);
        // RunOnce 同样适用 (Disabled 后缀挂在末尾)
        let once = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
        let d2 = toggle_reg_sub(once, true);
        assert!(d2.ends_with("RunOnceDisabled"));
        assert_eq!(toggle_reg_sub(&d2, false), once);
        // 幂等
        assert_eq!(toggle_reg_sub(&disabled, true), disabled);
        assert_eq!(toggle_reg_sub(run, false), run);
    }

    #[test]
    fn file_disabled_roundtrip() {
        let path = r"C:\Start Menu\Startup\myapp.lnk";
        let disabled = format!("{path}{FILE_DISABLED_SUFFIX}");
        assert!(disabled.ends_with(".disabled"));
        assert_eq!(disabled.strip_suffix(FILE_DISABLED_SUFFIX).unwrap(), path);
    }
}

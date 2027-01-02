//! 原生文件对话框（自旧 `gui::ctl::file_dialog` 与各页面重复的
//! `SHBrowseForFolderW` 代码迁移）：UI 只接收路径字符串，不接触 HWND。
//!
//! owner 窗口传 0（无属主系统对话框）：系统对话框自带模态消息循环，
//! 在 egui 事件循环线程调用为常见用法。

use crate::platform::windows::ffi;
use crate::util::{wbuf, wide};

/// 通用打开/保存文件对话框。filter: [(描述, 通配符), …]
pub fn file_dialog(
    title: &str,
    filter: &[(&str, &str)],
    default_name: Option<&str>,
    save: bool,
) -> Option<String> {
    let mut filter_w: Vec<u16> = Vec::new();
    for (desc, pattern) in filter {
        filter_w.extend(wide(desc));
        filter_w.extend(wide(pattern));
    }
    filter_w.push(0); // 结尾双 NUL

    let mut buf = vec![0u16; 4096];
    if let Some(name) = default_name {
        let w = wide(name);
        buf[..w.len()].copy_from_slice(&w);
    }

    let title_w = wide(title);
    let mut ofn: ffi::OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<ffi::OPENFILENAMEW>() as ffi::DWORD;
    ofn.hwndOwner = 0;
    ofn.lpstrFilter = filter_w.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as ffi::DWORD;
    ofn.lpstrTitle = title_w.as_ptr();
    ofn.Flags = ffi::OFN_PATHMUSTEXIST
        | ffi::OFN_NOCHANGEDIR
        | if save {
            ffi::OFN_OVERWRITEPROMPT
        } else {
            ffi::OFN_FILEMUSTEXIST | ffi::OFN_HIDEREADONLY
        };

    let ok = unsafe {
        if save {
            ffi::GetSaveFileNameW(&mut ofn)
        } else {
            ffi::GetOpenFileNameW(&mut ofn)
        }
    };
    if ok == 0 {
        return None;
    }
    Some(wbuf(&buf))
}

/// 将文件移入回收站（可恢复）。调用方负责事前二次确认与事后残留核对。
pub fn recycle_files(paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut list: Vec<u16> = Vec::new();
    for p in paths {
        let plain = crate::tools::scan::strip_prefix(p);
        list.extend(plain.encode_utf16());
        list.push(0);
    }
    list.push(0);
    let mut op: ffi::SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.hwnd = 0;
    op.wFunc = ffi::FO_DELETE;
    op.pFrom = list.as_ptr();
    op.pTo = std::ptr::null();
    op.fFlags = ffi::FOF_ALLOWUNDO | ffi::FOF_NOCONFIRMATION | ffi::FOF_NOERRORUI;
    let hr = unsafe { ffi::SHFileOperationW(&mut op) };
    if hr != 0 || op.fAnyOperationsAborted != 0 {
        return Err(format!(
            "SHFileOperationW 失败（代码 {hr}，中止标志 {}）",
            op.fAnyOperationsAborted
        ));
    }
    // 即使 API 返回 0，也核对源路径；部分项未移动时不能向调用方报全成功。
    let mut remaining = Vec::new();
    for p in paths {
        let plain = crate::tools::scan::strip_prefix(p);
        let api = crate::tools::scan::api_path(&plain);
        match std::fs::symlink_metadata(api) {
            Ok(_) => remaining.push(p.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => remaining.push(p.clone()), // 无法确认已删除时视为残留
        }
    }
    if !remaining.is_empty() {
        return Err(format!(
            "部分文件未能移入回收站（{} 项）：{}",
            remaining.len(),
            remaining.join("、")
        ));
    }
    Ok(())
}

/// 在资源管理器中定位文件并选中。
pub fn reveal_in_explorer(path: &str) {
    let explorer = wide("explorer.exe");
    let params = wide(&format!("/select,\"{path}\""));
    let open = wide("open");
    unsafe {
        let _ = ffi::ShellExecuteW(
            0,
            open.as_ptr(),
            explorer.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            ffi::SW_SHOWNORMAL,
        );
    }
}

/// 用记事本打开系统 hosts 文件（保存需管理员权限，见文件页提示）。
pub fn open_hosts_in_notepad() {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let path = format!(r"{root}\System32\drivers\etc\hosts");
    let notepad = wide("notepad.exe");
    let path_w = wide(&path);
    let open = wide("open");
    unsafe {
        let _ = ffi::ShellExecuteW(
            0,
            open.as_ptr(),
            notepad.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            ffi::SW_SHOWNORMAL,
        );
    }
}

/// 打开 Windows 10/11 的 Wi-Fi 设置，用于添加新加密网络或管理KnownNetworks。
/// 不在工具内保存密码，避免密码进入日志、剪贴板或配置 XML。
pub fn open_wifi_settings() -> Result<(), String> {
    let target = wide("ms-settings:network-wifi");
    let verb = wide("open");
    let result = unsafe {
        ffi::ShellExecuteW(
            0,
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            ffi::SW_SHOWNORMAL,
        ) as usize
    };
    if result > 32 {
        Ok(())
    } else {
        Err(format!(
            "ShellExecuteW(ms-settings:network-wifi) 失败 (code={result})"
        ))
    }
}

/// 选择单个现有文件
pub fn pick_open_file(title: &str, filter: &[(&str, &str)]) -> Option<String> {
    file_dialog(title, filter, None, false)
}

/// 保存路径（含覆盖确认）
pub fn pick_save_file(
    title: &str,
    filter: &[(&str, &str)],
    default_name: Option<&str>,
) -> Option<String> {
    file_dialog(title, filter, default_name, true)
}

/// 选择文件夹（SHBrowseForFolderW，仅返回文件系统目录）
pub fn pick_folder(title: &str) -> Option<String> {
    let title_w = wide(title);
    let mut display = vec![0u16; 260];
    let bi = ffi::BROWSEINFOW {
        hwndOwner: 0,
        pidlRoot: std::ptr::null_mut(),
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title_w.as_ptr(),
        ulFlags: ffi::BIF_RETURNONLYFSDIRS,
        lpfn: std::ptr::null_mut(),
        lParam: 0,
        iImage: 0,
    };
    unsafe {
        let pidl = ffi::SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 512];
        let ok = ffi::SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0;
        ffi::CoTaskMemFree(pidl);
        if ok {
            Some(wbuf(&buf))
        } else {
            None
        }
    }
}

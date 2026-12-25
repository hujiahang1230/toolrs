//! 文件图标提取：SHGetFileInfoW 取 HICON → GetIconInfo → GetDIBits 转 RGBA。
//! 支持小图标和大图标；任意一步失败返回 None，界面层回退文字徽章；
//! 句柄/位图用后即毁，无泄漏。不涉及 Shell 缩略图处理器或 COM 扩展。

use crate::platform::windows::ffi;
use crate::util;
use std::path::{Path, PathBuf};

/// 取小图标的 RGBA 像素（alpha 不预乘，行序自上而下）。
pub fn small_icon_rgba(path: &Path, is_dir: bool) -> Option<(u32, u32, Vec<u8>)> {
    icon_rgba(path, is_dir, ffi::SHGFI_SMALLICON)
}

/// 取大图标的 RGBA 像素；与小图标共用同一句柄/位图释放链路。
pub fn large_icon_rgba(path: &Path, is_dir: bool) -> Option<(u32, u32, Vec<u8>)> {
    icon_rgba(path, is_dir, ffi::SHGFI_LARGEICON)
}

/// 文件按扩展名取图标（SHGFI_USEFILEATTRIBUTES，文件不存在也可）；
/// 目录用真实路径取系统文件夹图标。
fn icon_rgba(path: &Path, is_dir: bool, size_flag: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (target, flags) = if is_dir {
        (path.to_path_buf(), ffi::SHGFI_ICON | size_flag)
    } else {
        let ext = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        (
            PathBuf::from(format!("dummy{ext}")),
            ffi::SHGFI_ICON | size_flag | ffi::SHGFI_USEFILEATTRIBUTES,
        )
    };
    let target_w = util::wide(&target.to_string_lossy());
    let mut info: ffi::SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ret = unsafe {
        ffi::SHGetFileInfoW(
            target_w.as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<ffi::SHFILEINFOW>() as u32,
            flags,
        )
    };
    if ret == 0 || info.hIcon == 0 {
        return None;
    }
    let icon = info.hIcon;
    let out = icon_to_rgba(icon);
    unsafe {
        ffi::DestroyIcon(icon);
    }
    out
}

fn icon_to_rgba(icon: ffi::HANDLE) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut ii: ffi::ICONINFO = std::mem::zeroed();
        if ffi::GetIconInfo(icon, &mut ii) == 0 {
            return None;
        }
        let color = ii.hbmColor;
        let mask = ii.hbmMask;
        let result = (|| {
            if color == 0 {
                return None;
            }
            let mut bm: ffi::BITMAP = std::mem::zeroed();
            let got = ffi::GetObjectW(
                color,
                std::mem::size_of::<ffi::BITMAP>() as i32,
                std::ptr::addr_of_mut!(bm) as *mut core::ffi::c_void,
            );
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                return None;
            }
            let w = bm.bmWidth as u32;
            let h = bm.bmHeight as u32;
            let mut bmi: ffi::BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<ffi::BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w as i32;
            bmi.bmiHeader.biHeight = -(h as i32); // 负高度 = 自上而下扫描
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let dc = ffi::GetDC(0);
            if dc == 0 {
                return None;
            }
            let lines = ffi::GetDIBits(
                dc,
                color,
                0,
                h,
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                &mut bmi,
                ffi::DIB_RGB_COLORS,
            );
            ffi::ReleaseDC(0, dc);
            if lines != h as i32 {
                return None;
            }
            // GetDIBits 输出 BGRA 字节序 → 交换为 RGBA
            for px in buf.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            Some((w, h, buf))
        })();
        if color != 0 {
            ffi::DeleteObject(color);
        }
        if mask != 0 {
            ffi::DeleteObject(mask);
        }
        result
    }
}

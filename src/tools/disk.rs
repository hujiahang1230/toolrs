//! disk — 逻辑驱动器/磁盘空间

use crate::ffi;
use crate::util::*;

pub fn run() {
    let mut buf = vec![0u16; 512];
    let n = unsafe { ffi::GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) };
    if n == 0 || n as usize >= buf.len() {
        fail(&format!("枚举驱动器失败: {}", last_error()));
    }
    let text = wbuf(&buf);
    let mut rows = Vec::new();
    for root in text.split('\0').filter(|s| !s.is_empty()) {
        let root_w = wide(root);
        let dtype = unsafe { ffi::GetDriveTypeW(root_w.as_ptr()) };
        let type_str = match dtype {
            ffi::DRIVE_FIXED => "本地磁盘",
            ffi::DRIVE_REMOVABLE => "可移动",
            ffi::DRIVE_REMOTE => "网络",
            ffi::DRIVE_CDROM => "光驱",
            ffi::DRIVE_RAMDISK => "RAM",
            _ => "未知",
        };
        if dtype == ffi::DRIVE_NO_ROOT_DIR || dtype == ffi::DRIVE_UNKNOWN {
            rows.push(vec![root.to_string(), type_str.into(), "-".into(), "-".into(), "-".into(), "-".into()]);
            continue;
        }
        // 文件系统 / 卷标
        let mut fs_name = [0u16; 64];
        let mut vol_name = [0u16; 64];
        let mut serial: ffi::DWORD = 0;
        let mut max_comp: ffi::DWORD = 0;
        let mut fs_flags: ffi::DWORD = 0;
        let fs_ok = unsafe {
            ffi::GetVolumeInformationW(
                root_w.as_ptr(),
                vol_name.as_mut_ptr(),
                vol_name.len() as u32,
                &mut serial,
                &mut max_comp,
                &mut fs_flags,
                fs_name.as_mut_ptr(),
                fs_name.len() as u32,
            )
        };
        let (fs, label) = if fs_ok != 0 {
            (wbuf(&fs_name), wbuf(&vol_name))
        } else {
            ("-".into(), "-".into())
        };
        // 空间
        let (mut total, mut free) = (0u64, 0u64);
        let space_ok = unsafe {
            ffi::GetDiskFreeSpaceExW(
                root_w.as_ptr(),
                std::ptr::null_mut(),
                &mut total,
                &mut free,
            )
        };
        let (total_s, free_s, pct) = if space_ok != 0 && total > 0 {
            let used_pct = ((total - free) as f64 / total as f64) * 100.0;
            (
                human_size(total),
                human_size(free),
                format!("{used_pct:.1}%"),
            )
        } else {
            ("-".into(), "-".into(), "-".into())
        };
        rows.push(vec![
            root.trim_end_matches('\\').to_string(),
            type_str.into(),
            fs,
            label,
            format!("{total_s} / {free_s}"),
            pct,
        ]);
    }
    println!();
    println!("\x1b[1m== 磁盘空间 ==\x1b[0m");
    print_table(
        &["盘符", "类型", "文件系统", "卷标", "总计 / 可用", "已用"],
        &rows,
        &[5],
    );
    println!();
}

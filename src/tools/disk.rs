//! disk — 逻辑驱动器/磁盘空间

use crate::platform::windows::ffi;
use crate::util::*;

/// GetLogicalDriveStringsW 返回带多个 NUL 分隔项的字符串块，
/// 不能用 wbuf（它会在第一个 NUL 处截断）。
fn decode_drive_string_block(buf: &[u16], len: usize) -> String {
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

/// 收集磁盘信息，每行固定 7 列：
/// [盘符, 类型, 文件系统, 卷标, 总容量, 可用容量, 已用%]。
/// UI、诊断和导出共用这份 schema，避免列序/列数漂移。
pub fn collect() -> Vec<Vec<String>> {
    let mut buf = vec![0u16; 512];
    let n = unsafe { ffi::GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) };
    if n == 0 || n as usize >= buf.len() {
        return vec![vec![
            "枚举驱动器失败".into(),
            "-".into(),
            "-".into(),
            "-".into(),
            "-".into(),
            "-".into(),
            "-".into(),
        ]];
    }
    let text = decode_drive_string_block(&buf, n as usize);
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
            rows.push(vec![
                root.to_string(),
                type_str.into(),
                "-".into(),
                "-".into(),
                "-".into(),
                "-".into(),
                "-".into(),
            ]);
            continue;
        }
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
        let (mut total, mut free) = (0u64, 0u64);
        let space_ok = unsafe {
            ffi::GetDiskFreeSpaceExW(root_w.as_ptr(), std::ptr::null_mut(), &mut total, &mut free)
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
            total_s,
            free_s,
            pct,
        ]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::decode_drive_string_block;

    fn sample_drive_block() -> String {
        ["C:\\", "D:\\", "E:\\"].join("\0") + "\0\0"
    }

    #[test]
    fn decodes_all_logical_drive_strings() {
        let text = sample_drive_block();
        let buf: Vec<u16> = text.encode_utf16().collect();
        let decoded = decode_drive_string_block(&buf, buf.len());
        let roots: Vec<&str> = decoded.split('\0').filter(|s| !s.is_empty()).collect();
        assert_eq!(roots, vec!["C:\\", "D:\\", "E:\\"]);
    }
}

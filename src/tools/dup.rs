//! 重复文件查找 (v0.3 4.3) — 三级漏斗: 大小分组 → 前64KB部分哈希 → 全量 SHA-256
//! - 同大小组 ≥2 才进入下一级; 云占位文件绝不打开 (可能触发下载) → 跳过并计数
//! - (卷序列号, FileId) 去重: 同一文件的硬链接互不算重复
//! - 全量哈希复用 tools/hash.rs (流式)

use crate::tools::hash;
use crate::tools::scan::{self, Options as ScanOptions};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

/// 部分哈希读取上限
const PARTIAL_LEN: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct DupFile {
    pub path: String,
    pub size: u64,
    /// (卷序列号, FileId 16B); 读取失败 = None (不参与折叠, 视为独立文件)
    pub file_id: Option<(u64, [u8; 16])>,
}

#[derive(Debug, Clone)]
pub struct DupGroup {
    pub size: u64,
    pub sha256: String,
    /// ≥2 个不同 FileId 的文件 (硬链接已折叠)
    pub files: Vec<DupFile>,
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub files_seen: u64,      // 扫描到的普通文件 (不含云端/零字节)
    pub zero_skipped: u64,    // 零字节跳过
    pub cloud_skipped: u64,   // 云占位跳过 (绝不打开)
    pub size_groups: u64,     // 一级: 同大小 ≥2 的组
    pub partial_groups: u64,  // 二级: 部分哈希后仍 ≥2 的组
    pub full_groups: u64,     // 三级: 全量哈希后的完整组
    pub dup_groups: u64,      // 硬链接折叠后仍 ≥2 的真重复组
    pub unreadable: u64,      // 哈希阶段打不开/读失败
    pub links_collapsed: u64, // 折叠的硬链接数
}

#[derive(Debug)]
pub struct DupOut {
    pub groups: Vec<DupGroup>,
    pub stats: Stats,
}

/// 一级漏斗: 按大小分组, 只保留 ≥2 的组
fn group_by_size(items: Vec<(String, u64)>) -> Vec<(u64, Vec<String>)> {
    let mut by_size: HashMap<u64, Vec<String>> = HashMap::new();
    for (p, sz) in items {
        by_size.entry(sz).or_default().push(p);
    }
    let mut out: Vec<(u64, Vec<String>)> =
        by_size.into_iter().filter(|(_, v)| v.len() >= 2).collect();
    out.sort_by(|a, b| b.0.cmp(&a.0)); // 大组在前 (省后续哈希), 稳定输出
    out
}

/// 部分哈希: 读文件前 64KB → SHA-256。失败 = None (调用方计 unreadable)
fn partial_hash(path: &str) -> Option<[u8; 32]> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; PARTIAL_LEN];
    let mut filled = 0usize;
    while filled < PARTIAL_LEN {
        match f.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return None,
        }
    }
    let mut h = hash::Sha256::new();
    h.update(&buf[..filled]);
    Some(h.finalize())
}

/// 三级内的硬链接折叠: 同 (serial, fileid) 只留第一份; file_id=None 各自独立
fn collapse_links(files: Vec<DupFile>) -> (Vec<DupFile>, u64) {
    let mut seen: Vec<(u64, [u8; 16])> = Vec::new();
    let mut kept: Vec<DupFile> = Vec::new();
    let mut collapsed = 0u64;
    for f in files {
        match f.file_id {
            Some(key) => {
                if seen.contains(&key) {
                    collapsed += 1;
                } else {
                    seen.push(key);
                    kept.push(f);
                }
            }
            None => kept.push(f), // 读不到 id: 不误折叠
        }
    }
    (kept, collapsed)
}

/// 读取 (卷序列号, FileId)。失败 = None (非 Windows 测试环境恒 None)
#[cfg(windows)]
fn file_id_of(path: &str) -> Option<(u64, [u8; 16])> {
    use std::os::windows::ffi::OsStrExt;
    let api_path = crate::tools::scan::api_path(path);
    let wide: Vec<u16> = std::ffi::OsStr::new(&api_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let h = crate::platform::windows::ffi::CreateFileW(
            wide.as_ptr(),
            crate::platform::windows::ffi::FILE_READ_ATTRIBUTES,
            crate::platform::windows::ffi::FILE_SHARE_READ
                | crate::platform::windows::ffi::FILE_SHARE_WRITE
                | crate::platform::windows::ffi::FILE_SHARE_DELETE,
            std::ptr::null_mut(),
            crate::platform::windows::ffi::OPEN_EXISTING,
            0,
            0,
        );
        if h == crate::platform::windows::ffi::INVALID_HANDLE_VALUE || h == 0 {
            return None;
        }
        let mut info: crate::platform::windows::ffi::FILE_ID_INFO = std::mem::zeroed();
        let ok = crate::platform::windows::ffi::GetFileInformationByHandleEx(
            h,
            crate::platform::windows::ffi::FileIdInfo,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<crate::platform::windows::ffi::FILE_ID_INFO>() as u32,
        );
        crate::platform::windows::ffi::CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let mut id = [0u8; 16];
        id.copy_from_slice(&info.FileId.Identifier);
        Some((info.VolumeSerialNumber, id))
    }
}

#[cfg(not(windows))]
fn file_id_of(_path: &str) -> Option<(u64, [u8; 16])> {
    None
}

/// 重复查找主流程 (工作线程调用)
pub fn find(
    root: &str,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<DupOut, String> {
    let mut stats = Stats::default();
    // ---- 一级准备: 扫描收集 (云端/零字节不入漏斗) ----
    let mut items: Vec<(String, u64)> = Vec::new();
    let opts = ScanOptions::default();
    scan::scan(
        root,
        &opts,
        cancel,
        progress,
        &mut |e| {
            if e.is_cloud {
                stats.cloud_skipped += 1;
            } else if e.size_logical == 0 {
                stats.zero_skipped += 1;
            } else {
                stats.files_seen += 1;
                // Windows: \?\ API 路径 (支持长路径); 非 Windows 测试环境: 展示路径
                #[cfg(windows)]
                let open_path = e.full.clone();
                #[cfg(not(windows))]
                let open_path = e.path.replace('\\', "/"); // 展示路径用 \ 拼接, 测试环境归一
                items.push((open_path, e.size_logical));
            }
            true
        },
        &mut |_p, _ok| {},
    )?;
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("已取消".into());
    }

    // ---- 一级: 大小分组 ----
    let size_groups = group_by_size(items);
    stats.size_groups = size_groups.len() as u64;
    progress(format!(
        "扫描完成: {} 个文件 → {} 个同大小候选组, 部分哈希…",
        stats.files_seen, stats.size_groups
    ));

    // ---- 二级: 前 64KB 部分哈希 ----
    // (size, partial) → paths
    let mut partial: HashMap<(u64, [u8; 32]), Vec<String>> = HashMap::new();
    for (size, paths) in size_groups {
        for p in paths {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("已取消".into());
            }
            match partial_hash(&p) {
                Some(ph) => {
                    partial.entry((size, ph)).or_default().push(p);
                }
                None => stats.unreadable += 1,
            }
        }
    }
    let partial_groups: Vec<((u64, [u8; 32]), Vec<String>)> =
        partial.into_iter().filter(|(_, v)| v.len() >= 2).collect();
    stats.partial_groups = partial_groups.len() as u64;
    progress(format!(
        "部分哈希完成: {} 组内容疑似相同, 全量 SHA-256…",
        stats.partial_groups
    ));

    // ---- 三级: 全量哈希 + 硬链接折叠 ----
    let mut full: HashMap<(u64, String), Vec<String>> = HashMap::new();
    for ((size, _ph), paths) in partial_groups {
        for p in paths {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("已取消".into());
            }
            match hash::hash_file(&p) {
                Ok(h) => {
                    full.entry((size, h)).or_default().push(p);
                }
                Err(_) => stats.unreadable += 1,
            }
        }
    }
    stats.full_groups = full.len() as u64;

    let mut groups: Vec<DupGroup> = Vec::new();
    for ((size, sha256), paths) in full {
        let files: Vec<DupFile> = paths
            .into_iter()
            .map(|p| {
                let id = file_id_of(&p);
                DupFile {
                    path: p,
                    size,
                    file_id: id,
                }
            })
            .collect();
        let (kept, collapsed) = collapse_links(files);
        stats.links_collapsed += collapsed;
        if kept.len() >= 2 {
            stats.dup_groups += 1;
            groups.push(DupGroup {
                size,
                sha256,
                files: kept,
            });
        }
    }
    groups.sort_by(|a, b| b.size.cmp(&a.size));
    progress(format!(
        "完成: {} 个重复组 (跳过云端 {}, 无法读取 {}, 硬链接折叠 {})",
        stats.dup_groups, stats.cloud_skipped, stats.unreadable, stats.links_collapsed
    ));
    Ok(DupOut { groups, stats })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_funnel_keeps_only_multiples() {
        let items = vec![
            (r"C:\a.bin".into(), 100u64),
            (r"C:\b.bin".into(), 100),
            (r"C:\c.txt".into(), 5),
        ];
        let g = group_by_size(items);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].0, 100);
        assert_eq!(g[0].1.len(), 2);
    }

    #[test]
    fn collapse_by_fileid() {
        let mk = |p: &str, id: Option<(u64, [u8; 16])>| DupFile {
            path: p.into(),
            size: 10,
            file_id: id,
        };
        let k1 = (7u64, [1u8; 16]);
        let k2 = (7u64, [2u8; 16]);
        let files = vec![
            mk(r"C:\x", Some(k1)),
            mk(r"C:\x-hardlink", Some(k1)), // 同一文件的硬链接 → 折叠
            mk(r"C:\y", Some(k2)),
            mk(r"C:\no-id", None), // 读不到 id → 独立
        ];
        let (kept, collapsed) = collapse_links(files);
        assert_eq!(collapsed, 1);
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0].path, r"C:\x");
        assert_eq!(kept[2].path, r"C:\no-id");
    }

    #[test]
    fn partial_hash_distinct_content() {
        let dir = std::env::temp_dir().join("toolrs_dup_t");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.bin");
        let b = dir.join("b.bin");
        let c = dir.join("c.bin");
        std::fs::write(&a, vec![0xAAu8; 100_000]).unwrap();
        std::fs::write(&b, vec![0xAAu8; 100_000]).unwrap();
        // c 在前 64KB 内就有差异 (末字节 0xBB, 全长 64_000)
        let mut cv = vec![0xAAu8; 63_999];
        cv.push(0xBB);
        std::fs::write(&c, cv).unwrap();
        let pa = partial_hash(&a.to_string_lossy()).unwrap();
        let pb = partial_hash(&b.to_string_lossy()).unwrap();
        let pc = partial_hash(&c.to_string_lossy()).unwrap();
        assert_eq!(pa, pb); // 前64KB相同 → 同桶
        assert_ne!(pa, pc); // 前64KB内有差异 → 不同桶
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn funnel_end_to_end_small_files() {
        // 小文件 (<64KB): 部分哈希 = 全量 → 三级漏斗等价
        let dir = std::env::temp_dir().join("toolrs_dup_e2e");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("one.txt"), "hello dup").unwrap();
        std::fs::write(dir.join("two.txt"), "hello dup").unwrap();
        std::fs::write(dir.join("three.txt"), "different").unwrap();
        std::fs::write(dir.join("empty1"), "").unwrap();
        std::fs::write(dir.join("empty2"), "").unwrap();
        let c = AtomicBool::new(false);
        let mut pr = |_s: String| {};
        let out = find(&dir.to_string_lossy(), &c, &mut pr).unwrap();
        // 零字节不入漏斗
        assert_eq!(out.stats.zero_skipped, 2);
        assert_eq!(out.stats.dup_groups, 1);
        let g = &out.groups[0];
        assert_eq!(g.files.len(), 2);
        assert_eq!(g.size, 9); // "hello dup"
        assert_eq!(out.stats.links_collapsed, 0); // 无硬链接
        let _ = std::fs::remove_dir_all(&dir);
    }
}

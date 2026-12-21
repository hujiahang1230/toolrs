//! find — 文件搜索 (大文件 / 按文件名)

use crate::ffi;
use crate::util::{wbuf, wide};

const MAX_VISIT: usize = 400_000; // 最多扫描条目数 (防止卡死)
const MAX_DEPTH: usize = 32;

enum Mode {
    /// 大小 ≥ min_bytes
    Large { min: u64 },
    /// 文件名包含 pattern (不区分大小写)
    Name { pattern: String },
}

fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('\\') || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}\\{name}")
    }
}

/// 递归扫描; 返回是否因达到 limit 提前停止
fn walk(start: &str, mode: &Mode, limit: usize, out: &mut Vec<(String, u64)>) -> bool {
    let mut stack: Vec<(String, usize)> = vec![(start.to_string(), 0)];
    let mut visited: usize = 0;

    while let Some((dir, depth)) = stack.pop() {
        let pattern = wide(&format!("{}\\*", dir.trim_end_matches(['\\', '/'])));
        let mut data: ffi::WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
        let h = unsafe { ffi::FindFirstFileW(pattern.as_ptr(), &mut data) };
        if h == ffi::INVALID_HANDLE_VALUE {
            continue; // 无权限 / 路径不存在 → 跳过
        }
        loop {
            let attr = data.dwFileAttributes;
            let name = wbuf(&data.cFileName);
            if name != "." && name != ".." {
                visited += 1;
                if attr & ffi::FILE_ATTRIBUTE_DIRECTORY != 0 {
                    if attr & ffi::FILE_ATTRIBUTE_REPARSE_POINT == 0 && depth < MAX_DEPTH {
                        stack.push((join(&dir, &name), depth + 1));
                    }
                } else {
                    let size = ((data.nFileSizeHigh as u64) << 32) | data.nFileSizeLow as u64;
                    let hit = match mode {
                        Mode::Large { min } => size >= *min,
                        Mode::Name { pattern } => {
                            name.to_lowercase().contains(&pattern.to_lowercase())
                        }
                    };
                    if hit {
                        out.push((join(&dir, &name), size));
                        if out.len() >= limit {
                            unsafe { ffi::FindClose(h) };
                            return true;
                        }
                    }
                }
            }
            if visited >= MAX_VISIT {
                unsafe { ffi::FindClose(h) };
                return true; // 达到扫描上限, 提前结束
            }
            if unsafe { ffi::FindNextFileW(h, &mut data) } == 0 {
                break;
            }
        }
        unsafe { ffi::FindClose(h) };
    }
    false
}

fn search(dir: &str, mode: Mode, limit: usize) -> Result<Vec<(String, u64)>, String> {
    let dir = dir.trim();
    if dir.is_empty() {
        return Err("请输入目录路径".into());
    }
    let mut out = Vec::new();
    walk(dir, &mode, limit, &mut out);
    Ok(out)
}

/// 查找大文件: 按大小降序, 最多 limit 个
pub fn find_large(dir: &str, min_bytes: u64, limit: usize) -> Result<Vec<(String, u64)>, String> {
    let mut rows = search(dir, Mode::Large { min: min_bytes }, limit)?;
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(rows)
}

/// 按文件名子串搜索 (不区分大小写)
pub fn search_files(dir: &str, pattern: &str, limit: usize) -> Result<Vec<(String, u64)>, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err("请输入文件名关键字".into());
    }
    search(dir, Mode::Name {
        pattern: pattern.to_string(),
    }, limit)
}

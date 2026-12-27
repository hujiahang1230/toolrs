//! find — 文件搜索 (大文件 / 按文件名)
//!
//! v0.3 4.1 起为 **统一扫描器 (tools/scan.rs)** 上的薄封装 —
//! §2.5 全部约定 (云占位/双口径/计数不静默/长路径/reparse/取消+进度) 由 scan 统一落地。

use crate::tools::scan::{self, Options};
use std::sync::atomic::AtomicBool;

/// 搜索结果 (计数齐全, UI 直接汇总展示)
#[derive(Debug, Default, Clone)]
pub struct FindOut {
    /// (展示路径, 逻辑字节数) — 不含云占位 (绝不打开, 不进结果)
    pub files: Vec<(String, u64)>,
    /// 已访问的普通文件项
    pub visited: usize,
    /// 读取失败合计 (独占 + 无权限, 不静默)
    pub denied: usize,
    /// 云占位跳过计数 (绝未打开)
    pub cloud: usize,
    /// reparse point 跳过计数
    pub reparse: usize,
    /// 被用户取消 (部分结果仍有效)
    pub cancelled: bool,
    /// 达到用户指定的结果上限，且后续仍可能有匹配项
    pub truncated: bool,
}

impl FindOut {
    pub fn hits(&self) -> usize {
        self.files.len()
    }
}

fn base_of(host: &str) -> String {
    let h = host.trim();
    if h.is_empty() {
        return String::new();
    }
    if h.starts_with(r"\\?\") || h.starts_with(r"\\.\") {
        return h.to_string();
    }
    if h.starts_with(r"\\") {
        // UNC 根尾部的分隔符可安全移除；普通本地根路径必须保留。
        return h.trim_end_matches('\\').to_string();
    }
    if h.len() == 2 && h.as_bytes()[1] == b':' {
        return format!("{h}\\");
    }
    if h.contains(':') {
        return h.to_string();
    }
    format!(r"\\{h}")
}

/// 扫描大文件: `min_bytes` 阈值 (UI 的 ≥MB), `limit` 用户期望条数上限 (0 = 不限)
pub fn find_large(
    host: &str,
    min_bytes: u64,
    limit: usize,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<FindOut, String> {
    let root = base_of(host);
    let opts = Options::default();
    let mut out = FindOut::default();
    let mut over_limit = false;
    let mut on_dir = |_p: &str, _ok: bool| {};
    let stats = scan::scan(
        &root,
        &opts,
        cancel,
        progress,
        &mut |e| {
            if e.is_cloud {
                return true; // 云占位: 绝不打开, 不进结果 (scan 已计数)
            }
            if e.size_logical >= min_bytes {
                // 只有下一个匹配项到来时才认定“被上限截断”；恰好等于 limit
                // 时自然扫描结束不能误报为截断。
                if limit > 0 && out.files.len() >= limit {
                    over_limit = true;
                    return false;
                }
                out.files.push((e.path.clone(), e.size_logical));
            }
            true
        },
        &mut on_dir,
    )?;
    out.truncated = over_limit;
    out.visited = stats.files;
    out.denied = stats.denied_total();
    out.cloud = stats.cloud;
    out.reparse = stats.reparse;
    out.cancelled = stats.cancelled;
    out.files.sort_by(|a, b| b.1.cmp(&a.1)); // 按大小降序
    Ok(out)
}

/// 按名称模式搜索 (`*`/`?` 通配), 最多 limit 条 (0 = 不限)
pub fn search_files(
    host: &str,
    pattern: &str,
    limit: usize,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<FindOut, String> {
    if pattern.trim().is_empty() {
        return Err("请填写文件名关键字".into());
    }
    let root = base_of(host);
    let pat = pattern.trim().to_lowercase();
    let opts = Options::default();
    let mut out = FindOut::default();
    let mut on_dir = |_p: &str, _ok: bool| {};
    let stats = scan::scan(
        &root,
        &opts,
        cancel,
        progress,
        &mut |e| {
            if e.is_cloud {
                return true;
            }
            if matches_file_pattern(&e.path, &pat) {
                if limit > 0 && out.files.len() >= limit {
                    out.truncated = true;
                    return false;
                }
                out.files.push((e.path.clone(), e.size_logical));
            }
            true
        },
        &mut on_dir,
    )?;
    out.visited = stats.files;
    out.denied = stats.denied_total();
    out.cloud = stats.cloud;
    out.reparse = stats.reparse;
    out.cancelled = stats.cancelled;
    Ok(out)
}

/// 文件搜索匹配：优先匹配文件名；无通配符时也支持路径子串匹配。
pub fn matches_file_pattern(path: &str, pattern: &str) -> bool {
    let path = path.to_lowercase();
    let pattern = pattern.to_lowercase();
    let name = path
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or(path.as_str())
        .to_string();
    if pattern.contains('*') || pattern.contains('?') {
        matches_pattern(&name, &pattern) || matches_pattern(&path, &pattern)
    } else {
        name.contains(&pattern) || path.contains(&pattern)
    }
}

/// 通配符匹配 (`*` = 任意串, `?` = 单字符), 右向左贪心回溯
pub fn matches_pattern(name: &str, pat: &str) -> bool {
    let n: Vec<char> = name.chars().collect();
    let p: Vec<char> = pat.chars().collect();
    let (mut ni, mut pi) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            ni += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ni;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::scan::{is_cloud_placeholder, strip_prefix};

    #[test]
    fn wildcard_basics() {
        assert!(matches_pattern("report-2026.pdf", "*.pdf"));
        assert!(matches_pattern("report-2026.pdf", "report-*.pdf"));
        assert!(matches_pattern("abc", "a?c"));
        assert!(matches_pattern("abc", "*"));
        assert!(!matches_pattern("abc", "a?c?d"));
        assert!(!matches_pattern("abc.pdf", "*.doc"));
        assert!(matches_pattern("数据备份.bak", "*备份*"));
    }

    #[test]
    fn file_pattern_supports_filename_and_substring() {
        assert!(matches_file_pattern("C:\\logs\\app.log", ".log"));
        assert!(matches_file_pattern("C:\\logs\\app.log", "*.log"));
        assert!(matches_file_pattern(
            "C:\\logs\\report-2.pdf",
            "report-?.pdf"
        ));
        assert!(matches_file_pattern("C:\\logs\\report2.pdf", "report?.pdf"));
        assert!(!matches_file_pattern("C:\\logs\\app.txt", ".log"));
    }

    #[test]
    fn wildcard_edge() {
        assert!(matches_pattern("", "*"));
        assert!(!matches_pattern("", "?"));
        assert!(matches_pattern("x", "*x*"));
        assert!(matches_pattern("log2026.txt", "log????.txt"));
    }

    #[test]
    fn cloud_attr_flags() {
        assert!(is_cloud_placeholder(
            crate::platform::windows::ffi::FILE_ATTRIBUTE_OFFLINE
        ));
        assert!(is_cloud_placeholder(
            crate::platform::windows::ffi::FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        ));
        assert!(is_cloud_placeholder(
            crate::platform::windows::ffi::FILE_ATTRIBUTE_OFFLINE
                | crate::platform::windows::ffi::FILE_ATTRIBUTE_ARCHIVE
        ));
        assert!(!is_cloud_placeholder(
            crate::platform::windows::ffi::FILE_ATTRIBUTE_ARCHIVE
        ));
    }

    #[test]
    fn strip_extended_prefix() {
        assert_eq!(strip_prefix(r"\\?\C:\data\x"), r"C:\data\x");
        assert_eq!(strip_prefix(r"\\?\UNC\srv\share\x"), r"\\srv\share\x");
        assert_eq!(strip_prefix(r"C:\plain"), r"C:\plain");
    }

    #[test]
    fn base_host_forms() {
        assert_eq!(base_of(r"\\srv\share"), r"\\srv\share");
        assert_eq!(base_of("srv"), r"\\srv");
        assert_eq!(base_of(r"C:\"), r"C:\");
        assert_eq!(base_of("C:"), r"C:\");
        assert_eq!(base_of(r"C:\data\"), r"C:\data\");
    }

    #[test]
    fn findout_hits_count() {
        let mut o = FindOut::default();
        o.files.push((r"C:\a".into(), 1));
        o.files.push((r"C:\b".into(), 2));
        assert_eq!(o.hits(), 2);
    }

    #[test]
    fn find_errors_on_empty() {
        let c = AtomicBool::new(false);
        let mut p = |_s: String| {};
        assert!(find_large("", 1, 10, &c, &mut p).is_err());
        assert!(search_files("", "x", 10, &c, &mut p).is_err());
        assert!(search_files(r"C:\", "", 10, &c, &mut p).is_err());
    }
}

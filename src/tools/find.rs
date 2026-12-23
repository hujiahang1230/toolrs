//! find — 文件系统搜索与大文件扫描
//!
//! v0.2 扫描公共约定 (2.5):
//! - 云占位属性 (`FILE_ATTRIBUTE_OFFLINE` / `RECALL_ON_DATA_ACCESS`) **绝不打开**,
//!   只按目录枚举结果计数并单独汇总。
//! - 占用口径 = 目录项记录的**逻辑大小** (页面列名"大小(逻辑)"), 非磁盘实际占用;
//!   枚举/读取失败计入 `denied`, 不静默丢弃。
//! - reparse point 跳过 (不跟随联接/挂载, 防环)。
//! - 展示路径剥 `\\?\` 前缀 (`\\?\UNC\` → `\\`)。
//! - 条目死上限解除: 由"可取消 + 进度"驱动 (每 4096 项检查取消, 每 16384 项报进度);
//!   `limit` 是用户在 UI 输入的期望条数上限, 达到即完成。

use crate::ffi;
use crate::util::last_error;
use std::sync::atomic::{AtomicBool, Ordering};

/// 搜索结果 (计数齐全, UI 直接汇总展示)
#[derive(Debug, Default, Clone)]
pub struct FindOut {
    /// (展示路径, 逻辑字节数)
    pub files: Vec<(String, u64)>,
    /// 已访问的普通文件项 (含未命中)
    pub visited: usize,
    /// 读取失败计数 (目录不可枚举等 — 不静默)
    pub denied: usize,
    /// 云占位跳过计数 (绝未打开)
    pub cloud: usize,
    /// reparse point 跳过计数
    pub reparse: usize,
    /// 被用户取消 (部分结果仍有效)
    pub cancelled: bool,
}

impl FindOut {
    pub fn hits(&self) -> usize {
        self.files.len()
    }
}

const WALK_CHECK_EVERY: usize = 4096;
const PROGRESS_EVERY: usize = 16_384;

/// 展示用路径: 剥 `\\?\` 前缀 (UNC: `\\?\UNC\server\share` → `\\server\share`)
pub fn strip_prefix(p: &str) -> String {
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = p.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        p.to_string()
    }
}

fn base_of(host: &str) -> String {
    let h = host.trim().trim_end_matches('\\');
    if h.starts_with(r"\\") {
        h.to_string()
    } else {
        format!(r"\\{h}")
    }
}

/// 云占位属性判定 (纯函数, 单测): OFFLINE 或 RECALL_ON_DATA_ACCESS
pub fn is_cloud_placeholder(attrs: u32) -> bool {
    attrs & ffi::FILE_ATTRIBUTE_OFFLINE != 0
        || attrs & ffi::FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS != 0
}

fn is_reparse(attrs: u32) -> bool {
    attrs & ffi::FILE_ATTRIBUTE_REPARSE_POINT != 0
}

struct Walk<'a> {
    cancel: &'a AtomicBool,
    progress: &'a mut dyn FnMut(String),
    steps: usize,
    done: bool, // 达到用户 limit
    out: FindOut,
}

impl<'a> Walk<'a> {
    /// 返回 false = 应中止本层 (取消或已达 limit)
    fn tick(&mut self, root: &str) -> bool {
        self.steps += 1;
        if self.steps % PROGRESS_EVERY == 0 {
            let v = self.out.visited;
            (self.progress)(format!("已扫描 {v} 项 ({root})"));
        }
        if self.steps % WALK_CHECK_EVERY == 0 && self.cancel.load(Ordering::SeqCst) {
            self.out.cancelled = true;
            return false;
        }
        !self.done && !self.out.cancelled
    }
}

struct Opts {
    min_size: u64,                  // 大文件阈值 (name 搜索 = 0)
    pattern: Option<String>,        // name 搜索的小写通配模式
    limit: Option<usize>,           // 用户输入的条数上限
}

fn walk(dir: &str, w: &mut Walk, o: &Opts) {
    if w.out.cancelled || w.done {
        return;
    }
    let pattern = format!("{dir}\\*");
    let pat_w = crate::util::wide(&pattern);
    let mut fd: ffi::WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe { ffi::FindFirstFileW(pat_w.as_ptr(), &mut fd) };
    if h == ffi::INVALID_HANDLE_VALUE {
        w.out.denied += 1; // 目录不可枚举: 计数不静默
        return;
    }
    loop {
        let name = crate::util::wbuf(&fd.cFileName);
        if name != "." && name != ".." {
            let full = format!("{dir}\\{name}");
            let attrs = fd.dwFileAttributes;
            let size = ((fd.nFileSizeHigh as u64) << 32) | (fd.nFileSizeLow as u64);
            if is_reparse(attrs) {
                w.out.reparse += 1;
            } else if is_cloud_placeholder(attrs) {
                w.out.cloud += 1; // 云占位: 绝不打开
            } else if attrs & ffi::FILE_ATTRIBUTE_DIRECTORY != 0 {
                walk(&full, w, o);
                if w.out.cancelled || w.done {
                    break;
                }
            } else {
                w.out.visited += 1;
                let hit = if let Some(pat) = &o.pattern {
                    matches_pattern(&full.to_lowercase(), pat)
                } else {
                    size >= o.min_size
                };
                if hit {
                    w.out.files.push((strip_prefix(&full), size));
                    if let Some(l) = o.limit {
                        if w.out.files.len() >= l {
                            w.done = true;
                            break;
                        }
                    }
                }
            }
        }
        if !w.tick(dir) {
            break;
        }
        if unsafe { ffi::FindNextFileW(h, &mut fd) } == 0 {
            break;
        }
    }
    unsafe { ffi::FindClose(h) };
}

fn prepare(host: &str) -> Result<String, String> {
    if host.trim().is_empty() {
        return Err("请先填写主机".into());
    }
    let root = base_of(host);
    let root_w = crate::util::wide(&root);
    let attrs = unsafe { ffi::GetFileAttributesW(root_w.as_ptr()) };
    if attrs == ffi::INVALID_FILE_ATTRIBUTES || attrs & ffi::FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(format!("无法访问 {root} ({})", last_error()));
    }
    Ok(root)
}

/// 扫描大文件: `min_bytes` 阈值 (UI 的 ≥MB), `limit` 用户期望条数上限 (0 = 不限)
pub fn find_large(
    host: &str,
    min_bytes: u64,
    limit: usize,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<FindOut, String> {
    let root = prepare(host)?;
    let mut w = Walk {
        cancel,
        progress,
        steps: 0,
        done: false,
        out: FindOut::default(),
    };
    let o = Opts {
        min_size: min_bytes,
        pattern: None,
        limit: if limit == 0 { None } else { Some(limit) },
    };
    walk(&root, &mut w, &o);
    w.out.files.sort_by(|a, b| b.1.cmp(&a.1)); // 按大小降序
    Ok(w.out)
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
    let root = prepare(host)?;
    let mut w = Walk {
        cancel,
        progress,
        steps: 0,
        done: false,
        out: FindOut::default(),
    };
    let o = Opts {
        min_size: 0,
        pattern: Some(pattern.trim().to_lowercase()),
        limit: if limit == 0 { None } else { Some(limit) },
    };
    walk(&root, &mut w, &o);
    Ok(w.out)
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
    fn wildcard_edge() {
        assert!(matches_pattern("", "*"));
        assert!(!matches_pattern("", "?"));
        assert!(matches_pattern("x", "*x*"));
        assert!(matches_pattern("log2026.txt", "log??????.txt"));
    }

    #[test]
    fn cloud_attr_flags() {
        assert!(is_cloud_placeholder(ffi::FILE_ATTRIBUTE_OFFLINE));
        assert!(is_cloud_placeholder(ffi::FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS));
        assert!(is_cloud_placeholder(
            ffi::FILE_ATTRIBUTE_OFFLINE | ffi::FILE_ATTRIBUTE_ARCHIVE
        ));
        assert!(!is_cloud_placeholder(ffi::FILE_ATTRIBUTE_ARCHIVE));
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
        assert_eq!(base_of(r"C:\"), r"\\C:");
    }

    #[test]
    fn findout_hits_count() {
        let mut o = FindOut::default();
        o.files.push((r"C:\a".into(), 1));
        o.files.push((r"C:\b".into(), 2));
        assert_eq!(o.hits(), 2);
    }
}

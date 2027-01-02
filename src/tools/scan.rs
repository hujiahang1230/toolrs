//! scan — 统一文件系统扫描器 (v0.3 4.1): §2.5 扫描公共约定的**唯一实现**
//!
//! 约定清单 (供 4.2 占用分析 / 4.3 重复文件 / 文件搜索页复用):
//! - **云占位绝不打开**: `FILE_ATTRIBUTE_OFFLINE` / `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`
//!   的文件只按目录枚举结果计数 (`stats.cloud` + `bytes_cloud`), 绝不 CreateFile。
//! - **双口径大小**: `size_logical` (目录项逻辑大小) 与 `size_alloc` (分配大小,
//!   经 `FILE_FLAG_NO_RECALL` 仅元数据访问取得 — 不触发下载); 云占位 alloc 恒 None。
//! - **独占/无权限计数不静默**: 枚举失败与元数据打开失败分别计入
//!   `denied_share` (被独占/共享冲突) 与 `denied_acl` (拒绝访问)。
//! - **长路径前缀剥离**: 对外路径一律剥 `\\?\` (`\\?\UNC\` → `\\`), API 用路径保留前缀。
//! - **reparse 跳过**: 不跟随目录联接/挂载 (防环), 计入 `reparse`。
//! - **解除死上限**: 无条目数上限, 由"可取消 + 进度"驱动;
//!   `max_depth` 仅为栈溢出防护 (默认 64), 不是业务上限。
//! - 取消: 每 4096 个目录项检查一次; 进度: 每 16384 项汇报一次 (UI 层再节流)。

use crate::platform::windows::ffi;
use crate::util::{last_error, os_error, wbuf, wide};
use std::sync::atomic::{AtomicBool, Ordering};

// ------------------------------------------------------------------ 约定常量

const CANCEL_EVERY: usize = 4096;
const PROGRESS_EVERY: usize = 16_384;
/// 栈深度防护 (仅防病态路径; 非条目死上限)
pub const MAX_DEPTH_GUARD: usize = 64;

// ------------------------------------------------------------------ 数据结构

/// 扫描选项
#[derive(Clone, Copy)]
pub struct Options {
    /// 是否收集分配大小 (4.2 双口径需要; 元数据访问, 无下载风险)
    pub collect_alloc: bool,
    /// 深度防护 (0 = 用默认 64)
    pub max_depth: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            collect_alloc: false,
            max_depth: MAX_DEPTH_GUARD,
        }
    }
}

/// 单个文件条目
#[derive(Debug, Clone)]
#[allow(dead_code)] // full/name/attrs/size_alloc 由 4.3 重复文件等后续任务消费
pub struct FileEntry {
    /// 展示路径 (已剥 `\\?\`)
    pub path: String,
    /// 原始完整路径 (带前缀, 供 API 调用)
    pub full: String,
    pub name: String,
    /// 所在目录 (展示路径; 根下一级为 root 本身)
    pub parent: String,
    /// 逻辑大小 (目录项记录)
    pub size_logical: u64,
    /// 分配大小; None = 未收集 / 打开失败 / 云占位
    pub size_alloc: Option<u64>,
    pub attrs: u32,
    /// 云占位 (OFFLINE / RECALL_ON_DATA_ACCESS) — 绝未打开
    pub is_cloud: bool,
}

/// 扫描统计 (所有计数不静默)
#[derive(Debug, Default, Clone)]
pub struct Stats {
    /// 普通文件数 (不含云占位)
    pub files: usize,
    /// 目录数 (含根)
    pub dirs: usize,
    /// 逻辑字节合计 (含云占位的逻辑大小)
    pub bytes_logical: u64,
    /// 分配字节合计 (仅 collect_alloc 且成功取得者)
    pub bytes_alloc: u64,
    /// 成功取得分配大小的文件数 (口径分母)
    pub alloc_known: usize,
    /// 云占位文件数 (绝未打开)
    pub cloud: usize,
    /// 云占位逻辑字节 (单独标注, 4.2 展示"云端 N 个")
    pub bytes_cloud: u64,
    /// 无法读取 (共享冲突/被独占)
    pub denied_share: usize,
    /// 无权限 (ACCESS_DENIED)
    pub denied_acl: usize,
    /// reparse 跳过 (目录或文件)
    pub reparse: usize,
    /// 被取消 (部分结果有效)
    pub cancelled: bool,
    /// 访问者回调主动停止 (如达到用户条数上限) — 非取消
    pub stopped_by_visitor: bool,
}

impl Stats {
    /// 无法读取合计 (展示口径)
    pub fn denied_total(&self) -> usize {
        self.denied_share + self.denied_acl
    }
}

// ------------------------------------------------------------------ 约定函数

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

/// API 用路径: 需要长路径前缀时包装 (本地盘 `C:\...` → `\\?\C:\...`)
pub fn add_prefix(p: &str) -> String {
    if p.starts_with(r"\\?\") {
        p.to_string()
    } else if p.starts_with(r"\\") {
        format!(r"\\?\UNC\{}", &p[2..])
    } else if p.len() == 2 && p.as_bytes()[1] == b':' {
        format!(r"\\?\{p}\")
    } else {
        format!(r"\\?\{p}")
    }
}

/// 文件系统 API 用路径：短路径、相对路径、已有 verbatim/device 前缀保持原样；
/// 超过 240 UTF-16 代码单元的本地盘符/UNC 绝对路径添加 verbatim 前缀，
/// 以绕过 MAX_PATH，而不依赖系统的 LongPathsEnabled 开关。
pub fn api_path(p: &str) -> String {
    if p.starts_with(r"\\?\") || p.starts_with(r"\\.\") {
        return p.to_string();
    }
    if p.encode_utf16().count() <= 240 {
        return p.to_string();
    }
    let bytes = p.as_bytes();
    let drive_absolute = bytes
        .first()
        .map(|b| b.is_ascii_alphabetic())
        .unwrap_or(false)
        && bytes.get(1) == Some(&b':')
        && matches!(bytes.get(2).copied(), Some(b'\\' | b'/'));
    if !drive_absolute && !p.starts_with(r"\\") {
        // 盘符相对路径（如 C:foo）不是可直接加 verbatim 前缀的绝对路径。
        return p.to_string();
    }
    add_prefix(p)
}

/// 扫描根需要始终使用与递归枚举一致的 API 路径。相对路径保持原样，
/// 本地盘符/UNC 绝对路径使用 verbatim 前缀，长路径才不会只在校验时生效。
fn root_api_path(p: &str) -> String {
    if p.starts_with(r"\\?\") || p.starts_with(r"\\.\") {
        return p.to_string();
    }
    let bytes = p.as_bytes();
    let drive_root = bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || matches!(bytes.get(2).copied(), Some(b'\\' | b'/')));
    if p.starts_with(r"\\") || drive_root {
        add_prefix(p)
    } else {
        p.to_string()
    }
}

/// 拼接子项时保留根目录的结束分隔符，避免 C:\\ 被裁成 C:。
fn join_child(dir: &str, name: &str) -> String {
    if dir.ends_with('\\') || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}\\{name}")
    }
}

/// 云占位属性判定 (纯函数)
pub fn is_cloud_placeholder(attrs: u32) -> bool {
    attrs & ffi::FILE_ATTRIBUTE_OFFLINE != 0
        || attrs & ffi::FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS != 0
}

pub fn is_reparse(attrs: u32) -> bool {
    attrs & ffi::FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// I/O 错误分类 (纯函数): ACCESS_DENIED → 无权限; 其余 (含共享冲突) → 无法读取
pub fn classify_io_error(code: u32) -> &'static str {
    if code == ffi::ERROR_ACCESS_DENIED {
        "denied_acl"
    } else {
        "denied_share"
    }
}

fn last_err_code() -> u32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
}

// ------------------------------------------------------------------ 扫描核心

struct Ctx<'a> {
    opts: &'a Options,
    cancel: &'a AtomicBool,
    progress: &'a mut dyn FnMut(String),
    stats: Stats,
    steps: usize,
    /// 非正常枚举终止错误；与用户主动停止/取消区分，最终不能静默返回成功。
    fatal_error: Option<String>,
}

/// 递归扫描 (返回 false = 访问者要求停止 / 已取消)
fn walk(
    dir_display: &str,
    dir_full: &str,
    depth: usize,
    ctx: &mut Ctx,
    on_file: &mut dyn FnMut(&FileEntry) -> bool,
    on_dir: &mut dyn FnMut(&str, bool),
) -> bool {
    if ctx.stats.cancelled || ctx.stopped() {
        return false;
    }
    if depth > ctx.opts.max_depth.max(1) {
        return true; // 深度防护: 不再下沉 (reparse 已跳, 正常树不会触发)
    }
    let pattern = if dir_full.ends_with('\\') || dir_full.ends_with('/') {
        format!("{dir_full}*")
    } else {
        format!("{dir_full}\\*")
    };
    let pat_w = wide(&pattern);
    let mut fd: ffi::WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe { ffi::FindFirstFileW(pat_w.as_ptr(), &mut fd) };
    if h == ffi::INVALID_HANDLE_VALUE {
        let code = last_err_code();
        // 空目录的 FindFirstFileW 会返回 ERROR_FILE_NOT_FOUND；它仍是成功枚举，
        // 必须计入目录并通知访问者，不能像读取失败一样漏掉。
        if code == ffi::ERROR_FILE_NOT_FOUND {
            ctx.stats.dirs += 1;
            on_dir(dir_display, true);
            return true;
        }
        match classify_io_error(code) {
            "denied_acl" => ctx.stats.denied_acl += 1,
            _ => ctx.stats.denied_share += 1,
        }
        on_dir(dir_display, false); // 4.2: 不可读目录也要出现在树里
        if depth == 0 {
            ctx.fatal_error = Some(format!(
                "枚举根目录 {} 失败: {}",
                dir_display,
                os_error(code)
            ));
            return false;
        }
        return true;
    }
    ctx.stats.dirs += 1;
    on_dir(dir_display, true);
    loop {
        let name = wbuf(&fd.cFileName);
        if name != "." && name != ".." {
            let full = join_child(dir_full, &name);
            let display = join_child(dir_display, &name);
            let attrs = fd.dwFileAttributes;
            let size = ((fd.nFileSizeHigh as u64) << 32) | (fd.nFileSizeLow as u64);

            if is_reparse(attrs) {
                ctx.stats.reparse += 1; // 跳过: 不跟随联接/挂载
            } else if is_cloud_placeholder(attrs) {
                // 云占位: 绝不打开 — 只按目录项计数
                ctx.stats.cloud += 1;
                ctx.stats.bytes_cloud += size;
                ctx.stats.bytes_logical += size;
                let entry = FileEntry {
                    path: strip_prefix(&display),
                    full: full.clone(),
                    name: name.clone(),
                    parent: strip_prefix(dir_display),
                    size_logical: size,
                    size_alloc: None,
                    attrs,
                    is_cloud: true,
                };
                ctx.tick(dir_display);
                if !on_file(&entry) {
                    ctx.stats.stopped_by_visitor = true;
                    unsafe { ffi::FindClose(h) };
                    return false;
                }
            } else if attrs & ffi::FILE_ATTRIBUTE_DIRECTORY != 0 {
                if !walk(&display, &full, depth + 1, ctx, on_file, on_dir) {
                    unsafe { ffi::FindClose(h) };
                    return false;
                }
            } else {
                ctx.stats.files += 1;
                ctx.stats.bytes_logical += size;
                // 双口径: 按需取分配大小 (仅元数据, FILE_FLAG_NO_RECALL, 无下载)
                let mut size_alloc = None;
                if ctx.opts.collect_alloc {
                    match query_alloc_size(&full) {
                        Ok(Some(v)) => {
                            size_alloc = Some(v);
                            ctx.stats.bytes_alloc += v;
                            ctx.stats.alloc_known += 1;
                        }
                        Ok(None) => {} // 云占位兜底 (属性读取间隙变化): 不计
                        Err(code) => match classify_io_error(code) {
                            "denied_acl" => ctx.stats.denied_acl += 1,
                            _ => ctx.stats.denied_share += 1,
                        },
                    }
                }
                let entry = FileEntry {
                    path: strip_prefix(&display),
                    full,
                    name,
                    parent: strip_prefix(dir_display),
                    size_logical: size,
                    size_alloc,
                    attrs,
                    is_cloud: false,
                };
                ctx.tick(dir_display);
                if !on_file(&entry) {
                    ctx.stats.stopped_by_visitor = true;
                    unsafe { ffi::FindClose(h) };
                    return false;
                }
            }
        }
        if !ctx.tick(dir_display) {
            unsafe { ffi::FindClose(h) };
            return false;
        }
        if unsafe { ffi::FindNextFileW(h, &mut fd) } == 0 {
            let code = last_err_code();
            if code != ffi::ERROR_NO_MORE_FILES {
                match classify_io_error(code) {
                    "denied_acl" => ctx.stats.denied_acl += 1,
                    _ => ctx.stats.denied_share += 1,
                }
                ctx.fatal_error =
                    Some(format!("枚举目录 {} 失败: {}", dir_display, os_error(code)));
                unsafe { ffi::FindClose(h) };
                return false;
            }
            break;
        }
    }
    unsafe { ffi::FindClose(h) };
    !(ctx.stats.cancelled || ctx.stopped() || ctx.fatal_error.is_some())
}

impl Ctx<'_> {
    fn stopped(&self) -> bool {
        self.stats.stopped_by_visitor
    }

    /// 计数 + 取消检查 + 进度; 返回 false = 应停止
    fn tick(&mut self, cur_dir: &str) -> bool {
        self.steps += 1;
        if self.steps % PROGRESS_EVERY == 0 {
            let f = self.stats.files;
            let d = self.stats.dirs;
            (self.progress)(format!("已扫描 {f} 文件 / {d} 目录 ({cur_dir})"));
        }
        if self.steps % CANCEL_EVERY == 0 && self.cancel.load(Ordering::SeqCst) {
            self.stats.cancelled = true;
            return false;
        }
        !(self.stats.cancelled || self.stopped())
    }
}

/// 仅元数据打开取分配大小:
/// - 云占位 (扫描间隙属性变化) → Ok(None)
/// - 打开失败 → Err(错误码) 由调用方分类计数
fn query_alloc_size(full: &str) -> Result<Option<u64>, u32> {
    // full 可能已经是 verbatim/device 路径，也可能是相对路径；不能盲目加前缀。
    let w = wide(&api_path(full));
    unsafe {
        let h = ffi::CreateFileW(
            w.as_ptr(),
            ffi::FILE_READ_ATTRIBUTES,
            ffi::FILE_SHARE_READ | ffi::FILE_SHARE_WRITE | ffi::FILE_SHARE_DELETE,
            std::ptr::null_mut(),
            ffi::OPEN_EXISTING,
            ffi::FILE_FLAG_NO_RECALL, // 关键: 绝不触发云端下载
            0,
        );
        if h == ffi::INVALID_HANDLE_VALUE || h == 0 {
            return Err(last_err_code());
        }
        let mut info: ffi::FILE_STANDARD_INFO = std::mem::zeroed();
        let ok = ffi::GetFileInformationByHandleEx(
            h,
            ffi::FileStandardInfo,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<ffi::FILE_STANDARD_INFO>() as u32,
        );
        let error = if ok == 0 { last_err_code() } else { 0 };
        ffi::CloseHandle(h);
        if ok == 0 {
            return Err(error);
        }
        Ok(Some(info.AllocationSize))
    }
}

/// 统一扫描入口。
/// `on_file` 返回 false = 提前停止 (如达到用户条数上限, 记入 stopped_by_visitor)。
pub fn scan(
    root: &str,
    opts: &Options,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
    on_file: &mut dyn FnMut(&FileEntry) -> bool,
    on_dir: &mut dyn FnMut(&str, bool),
) -> Result<Stats, String> {
    if root.trim().is_empty() {
        return Err("请先填写目录".into());
    }
    // 根校验与递归枚举必须使用同一 API 路径，尤其对长路径。
    let root_api = root_api_path(root);
    let root_w = wide(&root_api);
    let attrs = unsafe { ffi::GetFileAttributesW(root_w.as_ptr()) };
    if attrs == ffi::INVALID_FILE_ATTRIBUTES {
        let code = last_err_code();
        return Err(format!(
            "无法访问 {} ({})",
            strip_prefix(root),
            os_error(code)
        ));
    }
    if attrs & ffi::FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(format!("{} 不是目录", strip_prefix(root)));
    }

    let root_display = strip_prefix(root);
    let root_full = root_api;

    let mut ctx = Ctx {
        opts,
        cancel,
        progress,
        stats: Stats::default(),
        steps: 0,
        fatal_error: None,
    };
    // 每个成功枚举的目录 (含根) 由 walk 计入 stats.dirs
    walk(&root_display, &root_full, 0, &mut ctx, on_file, on_dir);
    if let Some(error) = ctx.fatal_error {
        Err(error)
    } else {
        Ok(ctx.stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_and_add_prefix_roundtrip() {
        assert_eq!(strip_prefix(r"\\?\C:\data\x"), r"C:\data\x");
        assert_eq!(strip_prefix(r"\\?\UNC\srv\share\x"), r"\\srv\share\x");
        assert_eq!(strip_prefix(r"C:\plain"), r"C:\plain");
        assert_eq!(add_prefix(r"C:\data"), r"\\?\C:\data");
        assert_eq!(add_prefix("C:"), r"\\?\C:\");
        assert_eq!(add_prefix(r"\\srv\share"), r"\\?\UNC\srv\share");
        assert_eq!(add_prefix(r"\\?\C:\x"), r"\\?\C:\x"); // 幂等
                                                          // 往返
        assert_eq!(strip_prefix(&add_prefix(r"C:\a\b")), r"C:\a\b");
        assert_eq!(strip_prefix(&add_prefix(r"\\s\v")), r"\\s\v");
    }

    #[test]
    fn root_api_and_child_paths_keep_roots_consistent() {
        assert_eq!(root_api_path(r"C:\data"), r"\\?\C:\data");
        assert_eq!(root_api_path(r"C:\"), r"\\?\C:\");
        assert_eq!(root_api_path("C:"), r"\\?\C:\");
        assert_eq!(root_api_path(r"\\srv\share"), r"\\?\UNC\srv\share");
        assert_eq!(root_api_path("relative\\path"), "relative\\path");
        assert_eq!(join_child(r"C:\", "a.txt"), r"C:\a.txt");
        assert_eq!(join_child(r"C:\data", "a.txt"), r"C:\data\a.txt");
        assert_eq!(join_child(r"\\?\C:\", "a.txt"), r"\\?\C:\a.txt");
    }

    #[test]
    fn api_path_only_prefixes_absolute_long_paths() {
        let long_drive = format!(r"C:\{}", "a".repeat(260));
        assert!(api_path(&long_drive).starts_with(r"\\?\C:\"));
        let drive_relative = format!("C:{}", "a".repeat(260));
        assert_eq!(api_path(&drive_relative), drive_relative);
        let long_unc = format!(r"\\srv\share\{}", "a".repeat(260));
        assert!(api_path(&long_unc).starts_with(r"\\?\UNC\"));
    }

    #[test]
    fn cloud_and_reparse_flags() {
        assert!(is_cloud_placeholder(ffi::FILE_ATTRIBUTE_OFFLINE));
        assert!(is_cloud_placeholder(
            ffi::FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        ));
        assert!(is_cloud_placeholder(ffi::FILE_ATTRIBUTE_OFFLINE | 0x20));
        assert!(!is_cloud_placeholder(0x20));
        assert!(is_reparse(ffi::FILE_ATTRIBUTE_REPARSE_POINT));
        assert!(!is_reparse(0x10));
    }

    #[test]
    fn io_error_classification() {
        assert_eq!(classify_io_error(ffi::ERROR_ACCESS_DENIED), "denied_acl");
        assert_eq!(
            classify_io_error(ffi::ERROR_SHARING_VIOLATION),
            "denied_share"
        );
        assert_eq!(classify_io_error(32), "denied_share");
        assert_eq!(classify_io_error(5), "denied_acl");
        assert_eq!(classify_io_error(1), "denied_share"); // 其他一律归"无法读取"
    }

    #[test]
    fn stats_denied_total() {
        let mut s = Stats::default();
        s.denied_share = 3;
        s.denied_acl = 2;
        assert_eq!(s.denied_total(), 5);
    }

    #[test]
    fn options_default_depth_guard() {
        let o = Options::default();
        assert_eq!(o.max_depth, MAX_DEPTH_GUARD);
        assert!(!o.collect_alloc);
    }

    #[test]
    fn scan_rejects_empty_root() {
        let c = AtomicBool::new(false);
        let mut p = |_s: String| {};
        let mut d = |_p: &str, _ok: bool| {};
        assert!(scan("  ", &Options::default(), &c, &mut p, &mut |_| true, &mut d).is_err());
    }

    #[test]
    fn scan_rejects_nonexistent() {
        let c = AtomicBool::new(false);
        let mut p = |_s: String| {};
        let mut d = |_p: &str, _ok: bool| {};
        let r = scan(
            r"Q:\definitely-missing-dir-zz",
            &Options::default(),
            &c,
            &mut p,
            &mut |_| true,
            &mut d,
        );
        assert!(r.is_err());
    }
}

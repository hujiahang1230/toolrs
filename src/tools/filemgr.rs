//! 文件管理器数据层：目录枚举/排序/驱动器/路径解析与文件操作。
//! 纯数据层（禁止 egui 依赖，见 tests/architecture.rs）：耗时操作通过
//! cancel + progress 回调与任务系统协作，由 app_state 在工作线程调用。

use crate::platform::windows::ffi;
use crate::util;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

const MAX_DEPTH: usize = 64;

/// 目录中的一个条目（符号链接不跟随其目标判定类型时以链接本身为准，
/// is_dir 采用跟随解析以便双击进入链接目录）。
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<i64>,
    pub readonly: bool,
    pub hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Name,
    Size,
    Type,
    Modified,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
    CdRom,
    RamDisk,
}

impl DriveKind {
    pub fn label(self) -> &'static str {
        match self {
            DriveKind::Fixed => "本地磁盘",
            DriveKind::Removable => "可移动磁盘",
            DriveKind::Network => "网络驱动器",
            DriveKind::CdRom => "光驱",
            DriveKind::RamDisk => "内存盘",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DriveInfo {
    pub root: PathBuf,
    pub label: String,
    pub kind: DriveKind,
    /// 总容量/可用容量；网络驱动器或 API 失败时为 None。
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
}

impl DriveInfo {
    /// 已用比例，用于资源管理器风格的驱动器容量条。
    pub fn used_fraction(&self) -> Option<f32> {
        match (self.total_bytes, self.free_bytes) {
            (Some(total), Some(free)) if total > 0 => {
                Some((total.saturating_sub(free) as f32 / total as f32).clamp(0.0, 1.0))
            }
            _ => None,
        }
    }
}

fn io_err(ctx: &str, e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(code) => format!("{ctx}：{}", util::os_error(code as u32)),
        None => format!("{ctx}：{e}"),
    }
}

/// 长路径适配：短路径/相对路径原样返回；过长本地/UNC 绝对路径由
/// `scan::api_path` 加 verbatim 前缀（本地 `\\?\`、UNC `\\?\UNC\`），
/// 绕过 MAX_PATH(260) 限制（不依赖注册表 LongPathsEnabled）。仅内部操作使用，
/// Entry.path 仍保存普通形式供显示（ShellExecute 等场合用原路径）。
fn vpath(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    let api = crate::tools::scan::api_path(&s);
    if api == s {
        p.to_path_buf()
    } else {
        PathBuf::from(api)
    }
}

/// 还原 verbatim 前缀为普通显示形式（以 verbatim 根枚举时子项自带此前缀，
/// 存入 Entry 前剥离以保持界面路径干净）。
fn strip_v(s: &str) -> String {
    crate::tools::scan::strip_prefix(s)
}

fn display_path(p: &Path) -> PathBuf {
    PathBuf::from(strip_v(&p.to_string_lossy()))
}

/// 跟随符号链接读取元数据；长路径内部自动使用 verbatim 前缀。
pub fn path_metadata(path: &Path) -> Option<std::fs::Metadata> {
    std::fs::metadata(vpath(path)).ok()
}

pub fn path_is_dir(path: &Path) -> bool {
    path_metadata(path).map(|m| m.is_dir()).unwrap_or(false)
}

pub fn path_exists(path: &Path) -> bool {
    vpath(path).exists()
}

/// 由路径构建条目（读取 symlink_metadata；is_dir 跟随解析）。
fn entry_of(path: &Path, name: String) -> Option<Entry> {
    let sm = std::fs::symlink_metadata(vpath(path)).ok()?;
    let attrs = {
        use std::os::windows::fs::MetadataExt;
        sm.file_attributes()
    };
    let is_dir = path_is_dir(path);
    let modified = sm
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);
    Some(Entry {
        name,
        path: display_path(path),
        is_dir,
        size: if is_dir { 0 } else { sm.len() },
        modified,
        readonly: attrs & 0x1 != 0,
        hidden: attrs & 0x2 != 0,
    })
}

/// 枚举一个目录的直接子项。单个条目的元数据不可读时跳过该条目；
/// `ReadDir` 本身或条目枚举失败则返回 Err，目录本身不可读也返回 Err。
pub fn list_dir(dir: &Path) -> Result<Vec<Entry>, String> {
    let rd = std::fs::read_dir(vpath(dir)).map_err(|e| io_err("读取目录失败", &e))?;
    let mut out = Vec::new();
    for item in rd {
        let item = item.map_err(|e| io_err("枚举目录失败", &e))?;
        let path = item.path();
        if let Some(e) = entry_of(&path, item.file_name().to_string_lossy().into_owned()) {
            out.push(e);
        }
    }
    Ok(out)
}

fn name_cmp(a: &Entry, b: &Entry) -> std::cmp::Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}

/// 排序：文件夹恒置前，其余按 key（ascending 决定是否反转）；
/// key 相同回退按名称。纯函数，便于单测。
pub fn sort_entries(entries: &mut [Entry], key: SortKey, ascending: bool) {
    use std::cmp::Ordering;
    entries.sort_by(|a, b| {
        match (a.is_dir, b.is_dir) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let ord = match key {
            SortKey::Name => name_cmp(a, b),
            SortKey::Size => a.size.cmp(&b.size).then_with(|| name_cmp(a, b)),
            SortKey::Type => ext_label(a)
                .to_lowercase()
                .cmp(&ext_label(b).to_lowercase())
                .then_with(|| name_cmp(a, b)),
            SortKey::Modified => a
                .modified
                .unwrap_or(0)
                .cmp(&b.modified.unwrap_or(0))
                .then_with(|| name_cmp(a, b)),
        };
        if ascending {
            ord
        } else {
            ord.reverse()
        }
    });
}

/// 类型显示：文件夹 / 大写扩展名 / 文件。
pub fn ext_label(e: &Entry) -> String {
    if e.is_dir {
        return "文件夹".to_string();
    }
    match Path::new(&e.name).extension() {
        Some(ext) => {
            let s = ext.to_string_lossy().to_uppercase();
            if s.is_empty() {
                "文件".to_string()
            } else {
                s
            }
        }
        None => "文件".to_string(),
    }
}

/// 主文件夹：%USERPROFILE%，缺失时回退系统盘根目录。
pub fn home_dir() -> PathBuf {
    if let Ok(p) = std::env::var("USERPROFILE") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(d) = std::env::var("SystemDrive") {
        if !d.trim().is_empty() {
            return PathBuf::from(format!("{d}\\\\"));
        }
    }
    PathBuf::from("C:\\\\")
}

/// 快速访问：经 SHGetKnownFolderPath 取标准 Shell 文件夹（自动适应
/// OneDrive 重定向），失败回退 %USERPROFILE% 约定布局；只保留存在的目录。
/// 只保留实际存在的目录；OneDrive 重定向场景下以驱动器栏兜底）。
pub fn quick_folders() -> Vec<(String, PathBuf)> {
    use crate::platform::windows::ffi;
    let home = home_dir();

    fn known_folder(guid: ffi::GUID) -> Option<PathBuf> {
        unsafe {
            let mut psz: *mut u16 = std::ptr::null_mut();
            if ffi::SHGetKnownFolderPath(&guid, 0, 0, &mut psz) != 0 || psz.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *psz.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(psz, len));
            ffi::CoTaskMemFree(psz as *mut core::ffi::c_void);
            if s.is_empty() {
                None
            } else {
                Some(PathBuf::from(s))
            }
        }
    }

    fn pick(api: Option<PathBuf>, fallback: PathBuf) -> PathBuf {
        match api {
            Some(p) if path_is_dir(&p) => display_path(&p),
            _ => fallback,
        }
    }

    // FOLDERID 真值（官方头文件）：Profile/Desktop/Documents/Downloads/Pictures/Music/Videos
    let specs: Vec<(&str, ffi::GUID, &str)> = vec![
        (
            "主文件夹",
            ffi::GUID {
                Data1: 0x5E6C858F,
                Data2: 0x0E22,
                Data3: 0x4760,
                Data4: [0x9A, 0xFE, 0xEA, 0x93, 0xCE, 0xB4, 0x66, 0xA9],
            },
            "",
        ),
        (
            "桌面",
            ffi::GUID {
                Data1: 0xB4BFCC3A,
                Data2: 0xDB2C,
                Data3: 0x424C,
                Data4: [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
            },
            "Desktop",
        ),
        (
            "文档",
            ffi::GUID {
                Data1: 0xFDD39AD0,
                Data2: 0x238F,
                Data3: 0x46AF,
                Data4: [0xAD, 0xB4, 0x6C, 0x85, 0x41, 0xFF, 0x9C, 0x00],
            },
            "Documents",
        ),
        (
            "下载",
            ffi::GUID {
                Data1: 0x374DE290,
                Data2: 0x123F,
                Data3: 0x4565,
                Data4: [0x91, 0x64, 0x39, 0xC1, 0x3E, 0x6E, 0x4B, 0xA2],
            },
            "Downloads",
        ),
        (
            "图片",
            ffi::GUID {
                Data1: 0x33EAFD81,
                Data2: 0x11A5,
                Data3: 0x4BDF,
                Data4: [0x8C, 0x99, 0x3A, 0x25, 0x06, 0x99, 0x52, 0x33],
            },
            "Pictures",
        ),
        (
            "音乐",
            ffi::GUID {
                Data1: 0x4BD8D571,
                Data2: 0x6D19,
                Data3: 0x48D3,
                Data4: [0xBE, 0x97, 0x42, 0x22, 0x20, 0x08, 0x0E, 0x43],
            },
            "Music",
        ),
        (
            "视频",
            ffi::GUID {
                Data1: 0x18989B1D,
                Data2: 0x99B5,
                Data3: 0x455B,
                Data4: [0x84, 0x1C, 0xAB, 0x7C, 0x74, 0xE4, 0xDD, 0xFC],
            },
            "Videos",
        ),
    ];
    specs
        .into_iter()
        .map(|(label, guid, sub)| {
            let fallback = if sub.is_empty() {
                home.clone()
            } else {
                home.join(sub)
            };
            (label.to_string(), pick(known_folder(guid), fallback))
        })
        .filter(|(_, p)| path_is_dir(p))
        .collect()
}

/// 逻辑驱动器枚举（卷标可能为空，由界面层回退类型名）。
pub fn drives() -> Vec<DriveInfo> {
    // Win32 SDK: DRIVE_REMOVABLE=2, DRIVE_FIXED=3, DRIVE_REMOTE=4,
    // DRIVE_CDROM=5, DRIVE_RAMDISK=6（直接用 SDK 数值，避免依赖
    // ffi.rs 中同名常量的取值约定）。
    unsafe {
        let need = ffi::GetLogicalDriveStringsW(0, std::ptr::null_mut());
        if need == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u16; need as usize];
        let got = ffi::GetLogicalDriveStringsW(need, buf.as_mut_ptr());
        if got == 0 || got as usize >= buf.len() {
            // 第二次调用也可能因驱动器变化而需要更大缓冲；不能解析被截断的块。
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut start = 0usize;
        for i in 0..buf.len() {
            if buf[i] != 0 {
                continue;
            }
            if start < i {
                let root = String::from_utf16_lossy(&buf[start..i]);
                start = i + 1;
                let root_w = util::wide(&root);
                let kind_num = ffi::GetDriveTypeW(root_w.as_ptr());
                let kind = match kind_num {
                    2 => DriveKind::Removable,
                    3 => DriveKind::Fixed,
                    4 => DriveKind::Network,
                    5 => DriveKind::CdRom,
                    6 => DriveKind::RamDisk,
                    _ => continue,
                };
                let mut label_buf = vec![0u16; 256];
                let label = if ffi::GetVolumeInformationW(
                    root_w.as_ptr(),
                    label_buf.as_mut_ptr(),
                    label_buf.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                ) != 0
                {
                    let end = label_buf
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(label_buf.len());
                    String::from_utf16_lossy(&label_buf[..end])
                } else {
                    String::new()
                };
                let (mut total_bytes, mut free_bytes) = (0u64, 0u64);
                let space_ok = ffi::GetDiskFreeSpaceExW(
                    root_w.as_ptr(),
                    std::ptr::null_mut(),
                    &mut total_bytes,
                    &mut free_bytes,
                );
                let (total_bytes, free_bytes) = if space_ok != 0 && total_bytes > 0 {
                    (Some(total_bytes), Some(free_bytes))
                } else {
                    (None, None)
                };
                out.push(DriveInfo {
                    root: PathBuf::from(root),
                    label,
                    kind,
                    total_bytes,
                    free_bytes,
                });
            } else {
                start = i + 1;
            }
        }
        out
    }
}

/// 面包屑：从根到当前路径的每一段 (显示名, 路径)。
pub fn breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut chain: Vec<PathBuf> = path.ancestors().map(|p| p.to_path_buf()).collect();
    chain.reverse();
    chain
        .iter()
        .map(|p| {
            let label = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string());
            (label, p.clone())
        })
        .collect()
}

fn expand_env(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('%') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('%') {
            Some(close) if close > 0 => {
                let var = &after[..close];
                match std::env::var(var) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => {
                        out.push('%');
                        out.push_str(var);
                        out.push('%');
                    }
                }
                rest = &after[close + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn resolve_dots(p: PathBuf) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    display_path(&out)
}

/// 地址栏输入解析：去引号/空白、展开 %VAR%、相对路径拼到当前目录、
/// 盘符相对（C:foo）按该盘根目录、词法解析 . 与 ..。不触磁盘。
pub fn normalize_input(input: &str, current: &Path) -> PathBuf {
    let raw = input.trim().trim_matches('"').trim();
    if raw.is_empty() {
        return current.to_path_buf();
    }
    let expanded = expand_env(raw).replace('/', "\\");
    let chars: Vec<char> = expanded.chars().collect();
    // 盘符相对路径：C:、C:foo（按该盘根目录处理）
    if chars.len() >= 2 && chars[1] == ':' && chars[0].is_ascii_alphabetic() {
        let base = PathBuf::from(format!("{}:\\\\", chars[0]));
        let rest: String = chars[2..].iter().collect();
        return resolve_dots(base.join(rest.trim_start_matches('\\')));
    }
    let p = PathBuf::from(&expanded);
    if p.is_absolute() || expanded.starts_with(r"\\") {
        return resolve_dots(p);
    }
    if p.has_root() {
        // 形如 \foo：挂到当前目录所在盘根
        if let Some(root) = current.ancestors().last() {
            return resolve_dots(root.to_path_buf().join(p.strip_prefix("\\").unwrap_or(&p)));
        }
    }
    resolve_dots(current.join(p))
}

/// 新旧名校验（Windows 文件名规则 + 保留设备名）。
pub fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("名称不能为空".into());
    }
    if name != name.trim() {
        return Err("名称首尾不能有空格".into());
    }
    if name == "." || name == ".." {
        return Err("名称不能是 . 或 ..".into());
    }
    if name.ends_with('.') {
        return Err("名称不能以点号结尾".into());
    }
    for c in name.chars() {
        if c < ' ' || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return Err(format!("名称包含非法字符：{c}"));
        }
    }
    let stem = name.split('.').next().unwrap_or(name).to_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if reserved {
        return Err(format!("「{stem}」是保留设备名，不能用作文件名"));
    }
    Ok(())
}

/// dest_dir 下首个不与现有文件冲突的目标路径（重名追加 (2)、(3)…）。
pub fn unique_dest(dest_dir: &Path, file_name: &str) -> PathBuf {
    let first = dest_dir.join(file_name);
    if !path_exists(&first) {
        return first;
    }
    let p = Path::new(file_name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string());
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 2;
    loop {
        let cand = dest_dir.join(format!("{stem} ({n}){ext}"));
        if !path_exists(&cand) {
            return cand;
        }
        n += 1;
    }
}

/// 用系统关联程序打开文件/目录（ShellExecuteW "open"）。
pub fn open_path(path: &Path) -> Result<(), String> {
    let file_w = util::wide(&path.to_string_lossy());
    let open_w = util::wide("open");
    let ret = unsafe {
        ffi::ShellExecuteW(
            0,
            open_w.as_ptr(),
            file_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            ffi::SW_SHOWNORMAL,
        )
    };
    if ret <= 32 {
        Err(format!(
            "无法打开 {}（ShellExecute 返回 {ret}，≤32 表示失败）",
            path.display()
        ))
    } else {
        Ok(())
    }
}

/// 新建文件夹；name 需通过 validate_name。
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    validate_name(name)?;
    let path = parent.join(name);
    if path_exists(&path) {
        return Err(format!("已存在同名项：{}", path.display()));
    }
    std::fs::create_dir(vpath(&path)).map_err(|e| io_err("新建文件夹失败", &e))?;
    Ok(display_path(&path))
}

/// 重命名（含仅大小写变化的两步法：旧名→临时名→新名）。
pub fn rename_entry(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    validate_name(new_name)?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("无法定位父目录：{}", path.display()))?
        .to_path_buf();
    let target = parent.join(new_name);
    if target == path {
        return Ok(display_path(path));
    }
    let old_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if old_name.eq_ignore_ascii_case(new_name) && old_name != new_name {
        // Windows 下仅大小写改名会被同名已存在挡住，先转临时名
        let pid = std::process::id();
        let mut tmp = parent.join(format!(".toolrs-rename-{pid}-{new_name}"));
        let mut n = 2;
        while path_exists(&tmp) {
            tmp = parent.join(format!(".toolrs-rename-{pid}-{n}-{new_name}"));
            n += 1;
        }
        std::fs::rename(vpath(path), &vpath(&tmp)).map_err(|e| io_err("重命名失败", &e))?;
        if let Err(e) = std::fs::rename(&vpath(&tmp), &vpath(&target)) {
            let _ = std::fs::rename(&vpath(&tmp), vpath(path)); // 回滚
            return Err(io_err("重命名失败", &e));
        }
        return Ok(display_path(&target));
    }
    if path_exists(&target) {
        return Err(format!("目标已存在：{}", target.display()));
    }
    std::fs::rename(vpath(path), &vpath(&target)).map_err(|e| io_err("重命名失败", &e))?;
    Ok(display_path(&target))
}

fn is_symlink(p: &Path) -> bool {
    std::fs::symlink_metadata(vpath(p))
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn root_key(p: &Path) -> String {
    let plain = display_path(p);
    plain
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// 递归测大小（符号链接目录不跟随，避免重复计数与环；深度上限防环）。
pub fn dir_size(path: &Path) -> u64 {
    dir_size_depth(path, 0)
}

fn dir_size_depth(path: &Path, depth: usize) -> u64 {
    if depth > MAX_DEPTH {
        return 0;
    }
    let Ok(sm) = std::fs::symlink_metadata(vpath(path)) else {
        return 0;
    };
    if sm.file_type().is_symlink() {
        return 0;
    }
    if !sm.is_dir() {
        return sm.len();
    }
    let Ok(rd) = std::fs::read_dir(vpath(path)) else {
        return 0;
    };
    rd.flatten()
        .map(|e| dir_size_depth(&e.path(), depth + 1))
        .sum()
}

fn dir_size_cancelable(path: &Path, cancel: &AtomicBool, depth: usize) -> Option<u64> {
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    if depth > MAX_DEPTH {
        return Some(0);
    }
    let Ok(sm) = std::fs::symlink_metadata(vpath(path)) else {
        return Some(0);
    };
    if sm.file_type().is_symlink() {
        return Some(0);
    }
    if !sm.is_dir() {
        return Some(sm.len());
    }
    let Ok(rd) = std::fs::read_dir(vpath(path)) else {
        return Some(0);
    };
    let mut total = 0u64;
    for item in rd {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let Ok(item) = item else { continue };
        total = total.saturating_add(dir_size_cancelable(&item.path(), cancel, depth + 1)?);
    }
    Some(total)
}

fn entry_size_cancelable(p: &Path, cancel: &AtomicBool) -> Option<u64> {
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    if !is_symlink(p) && path_is_dir(p) {
        dir_size_cancelable(p, cancel, 0)
    } else {
        Some(path_metadata(p).map(|m| m.len()).unwrap_or(0))
    }
}

fn total_size_cancelable(paths: &[PathBuf], cancel: &AtomicBool) -> Result<u64, String> {
    let mut total = 0u64;
    for path in paths {
        let size = entry_size_cancelable(path, cancel).ok_or_else(|| "已取消".to_string())?;
        total = total.saturating_add(size);
    }
    Ok(total)
}

fn remove_recursive(p: &Path) -> Result<(), String> {
    let vp = vpath(p);
    if is_symlink(p) || !std::fs::metadata(&vp).map(|m| m.is_dir()).unwrap_or(false) {
        std::fs::remove_file(&vp).map_err(|e| io_err(&format!("删除失败 {}", p.display()), &e))
    } else {
        std::fs::remove_dir_all(&vp).map_err(|e| io_err(&format!("删除失败 {}", p.display()), &e))
    }
}

fn copy_recursive(
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    done: &mut u64,
    total: u64,
    progress: &mut dyn FnMut(u64, u64),
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!(
            "路径层级过深（可能存在循环符号链接）：{}",
            src.display()
        ));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".into());
    }
    let sm = std::fs::symlink_metadata(vpath(src)).map_err(|e| io_err("读取源失败", &e))?;
    if sm.is_dir() {
        std::fs::create_dir_all(vpath(dest)).map_err(|e| io_err("创建目标目录失败", &e))?;
        let rd = std::fs::read_dir(vpath(src)).map_err(|e| io_err("读取源目录失败", &e))?;
        for item in rd {
            // 枚举错误必须终止复制；cut 模式只有在整棵目录复制成功后才删除源。
            let item = item.map_err(|e| io_err("枚举源目录失败", &e))?;
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消".into());
            }
            let child_dest = dest.join(item.file_name());
            copy_recursive(
                &item.path(),
                &child_dest,
                cancel,
                done,
                total,
                progress,
                depth + 1,
            )?;
        }
        Ok(())
    } else {
        // 符号链接经 fs::copy 跟随目标内容；链接到目录时系统报错并向上冒泡
        std::fs::copy(&vpath(src), &vpath(dest))
            .map_err(|e| io_err(&format!("复制失败 {}", src.display()), &e))?;
        *done += sm.len();
        progress(*done, total);
        Ok(())
    }
}

fn absolute_lexical(p: &Path) -> PathBuf {
    if p.is_absolute() {
        resolve_dots(p.to_path_buf())
    } else {
        let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        resolve_dots(base.join(p))
    }
}

fn path_compare_key(p: &Path) -> String {
    let plain = display_path(p).to_string_lossy().replace('/', "\\");
    plain.trim_end_matches('\\').to_lowercase()
}

fn canonical_compare_key(p: &Path) -> String {
    // 目标目录通常已经存在；canonicalize 还能识别软链接/ junction 造成的
    // “逻辑上在源目录外，实际在源目录内”的情况。失败时退回词法绝对路径。
    match std::fs::canonicalize(vpath(p)) {
        Ok(real) => path_compare_key(&real),
        Err(_) => path_compare_key(&absolute_lexical(p)),
    }
}

fn same_or_descendant(path: &Path, ancestor: &Path) -> bool {
    let path = canonical_compare_key(path);
    let ancestor = canonical_compare_key(ancestor);
    if path == ancestor {
        return true;
    }
    let prefix = if ancestor.ends_with('\\') {
        ancestor
    } else {
        format!("{ancestor}\\")
    };
    path.starts_with(prefix.as_str())
}

fn validate_transfer_destination(srcs: &[PathBuf], dest_dir: &Path) -> Result<(), String> {
    for src in srcs {
        if !path_is_dir(src) {
            continue;
        }
        if same_or_descendant(dest_dir, src) {
            return Err(format!(
                "目标目录不能位于源目录或源目录自身：源 “{}” → 目标 “{}”",
                src.display(),
                dest_dir.display()
            ));
        }
    }
    Ok(())
}

/// 复制（cut=false）或移动（cut=true）一批条目到目标目录。
/// 同目录原地操作跳过；cut 且同卷走快速重命名；重名自动加 (2) 后缀。
/// 返回实际处理的条目数。progress(done_bytes, total_bytes)。
pub fn copy_entries(
    srcs: &[PathBuf],
    dest_dir: &Path,
    cut: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<usize, String> {
    validate_transfer_destination(srcs, dest_dir)?;
    let total = total_size_cancelable(srcs, cancel)?;
    let mut done = 0u64;
    let mut count = 0usize;
    for src in srcs {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".into());
        }
        let Some(fname) = src.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if src.parent() == Some(dest_dir) {
            continue; // 原地复制/移动：无操作
        }
        if cut && root_key(src) == root_key(dest_dir) {
            // 同卷移动：重命名即可（目标经 unique_dest 避冲突）
            let dest = unique_dest(dest_dir, &fname);
            let sz = entry_size_cancelable(src, cancel).ok_or_else(|| "已取消".to_string())?;
            std::fs::rename(&vpath(src), &vpath(&dest))
                .map_err(|e| io_err(&format!("移动失败 {}", src.display()), &e))?;
            done += sz;
            progress(done, total);
            count += 1;
            continue;
        }
        let dest = unique_dest(dest_dir, &fname);
        copy_recursive(src, &dest, cancel, &mut done, total, progress, 0)?;
        if cut {
            remove_recursive(src)?;
        }
        count += 1;
    }
    if total > 0 {
        progress(done, total);
    }
    Ok(count)
}

/// 彻底删除一批条目（不可恢复，调用方必须先二次确认）。
pub fn delete_permanent(
    paths: &[PathBuf],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<usize, String> {
    let total = total_size_cancelable(paths, cancel)?;
    let mut done = 0u64;
    let mut count = 0usize;
    for p in paths {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".into());
        }
        let sz = entry_size_cancelable(p, cancel).ok_or_else(|| "已取消".to_string())?;
        remove_recursive(p)?;
        done += sz;
        progress(done, total);
        count += 1;
    }
    Ok(count)
}

/// 当前目录递归搜索（名称包含，不区分大小写）。跳过符号链接目录避免成环；
/// 结果上限 5000（truncated=true 表示截断）。progress 报告已扫描条目数。
pub fn search_recursive(
    root: &Path,
    query: &str,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(Vec<Entry>, bool), String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Err("搜索关键字不能为空".into());
    }
    const MAX_RESULTS: usize = 5000;
    let mut out: Vec<Entry> = Vec::new();
    let mut truncated = false;
    let mut visited = 0u64;
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".into());
        }
        let rd = std::fs::read_dir(vpath(&dir))
            .map_err(|e| io_err(&format!("读取搜索目录失败 {}", dir.display()), &e))?;
        for item in rd {
            let item =
                item.map_err(|e| io_err(&format!("枚举搜索目录失败 {}", dir.display()), &e))?;
            visited += 1;
            if visited % 512 == 0 {
                if cancel.load(Ordering::Relaxed) {
                    return Err("已取消".into());
                }
                progress(visited);
            }
            let path = item.path();
            let name = item.file_name().to_string_lossy().into_owned();
            if name.to_lowercase().contains(&q) {
                if out.len() < MAX_RESULTS {
                    // 条目可能在枚举后被删除或权限变化；与 list_dir 一样跳过，
                    // 不让单个 vanished entry 使整个递归搜索失败。
                    if let Some(e) = entry_of(&path, name.clone()) {
                        out.push(e);
                    }
                } else {
                    truncated = true;
                }
            }
            if depth < MAX_DEPTH && !is_symlink(&path) && path_is_dir(&path) {
                stack.push((path, depth + 1));
            }
        }
    }
    progress(visited);
    out.sort_by(|a, b| {
        a.path
            .to_string_lossy()
            .to_lowercase()
            .cmp(&b.path.to_string_lossy().to_lowercase())
    });
    Ok((out, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn entry(name: &str, is_dir: bool, size: u64) -> Entry {
        Entry {
            name: name.into(),
            path: PathBuf::from(name),
            is_dir,
            size,
            modified: None,
            readonly: false,
            hidden: false,
        }
    }

    #[test]
    fn sort_dirs_first_then_key() {
        let mut v = vec![
            entry("b.txt", false, 20),
            entry("adir", true, 0),
            entry("A.txt", false, 10),
            entry("zdir", true, 0),
        ];
        sort_entries(&mut v, SortKey::Name, true);
        let names: Vec<&str> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["adir", "zdir", "A.txt", "b.txt"]);

        sort_entries(&mut v, SortKey::Size, false);
        let names: Vec<&str> = v.iter().map(|e| e.name.as_str()).collect();
        // 目录恒前（内部按名称降序），文件按大小降序
        assert_eq!(names, ["zdir", "adir", "b.txt", "A.txt"]);
    }

    #[test]
    fn breadcrumbs_from_root() {
        let p = PathBuf::from(r"C:\Users\me\Docs");
        let crumbs = breadcrumbs(&p);
        let labels: Vec<&str> = crumbs.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, [r"C:\", "Users", "me", "Docs"]);
        assert_eq!(crumbs.last().unwrap().1, p);
    }

    #[test]
    fn normalize_relative_parent_quotes() {
        let cur = PathBuf::from(r"C:\base\sub");
        assert_eq!(
            normalize_input(r"..\other", &cur),
            PathBuf::from(r"C:\base\other")
        );
        assert_eq!(
            normalize_input(r#"  ".\inner"  "#, &cur),
            PathBuf::from(r"C:\base\sub\inner")
        );
        assert_eq!(
            normalize_input(r"D:\abs\path", &cur),
            PathBuf::from(r"D:\abs\path")
        );
        assert_eq!(normalize_input("", &cur), cur);
        assert_eq!(normalize_input("..", &cur), PathBuf::from(r"C:\base"));
        assert_eq!(
            normalize_input(r"\\?\C:\base\sub\..\other", &cur),
            PathBuf::from(r"C:\base\other")
        );
    }

    #[test]
    fn validate_rejects_illegal_and_reserved() {
        assert!(validate_name("ok 文件.txt").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("a\\b").is_err());
        assert!(validate_name("CON.txt").is_err());
        assert!(validate_name("lpt1").is_err());
        assert!(validate_name("name.").is_err());
        assert!(validate_name("..").is_err());
        assert!(validate_name(" 新建文件夹 ").is_err());
    }

    fn tempdir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p =
            std::env::temp_dir().join(format!("toolrs-fm-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn cancelled_size_scan_is_reported_before_io() {
        let root = tempdir("cancel-size");
        std::fs::write(root.join("file.txt"), b"data").unwrap();
        let cancel = AtomicBool::new(true);
        assert_eq!(
            total_size_cancelable(&[root.clone()], &cancel),
            Err("已取消".to_string())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ops_roundtrip_copy_cut_rename_delete() {
        let root = tempdir("ops");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        std::fs::create_dir_all(src_dir.join("sub")).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();
        std::fs::write(src_dir.join("a.txt"), "hello").unwrap();
        std::fs::write(src_dir.join("sub").join("b.txt"), "world!!").unwrap();
        assert_eq!(dir_size(&src_dir), 12);

        let cancel = AtomicBool::new(false);
        let mut last = (0u64, 0u64);
        // 复制整个 src 目录到 dst
        let n = copy_entries(&[src_dir.clone()], &dst_dir, false, &cancel, &mut |d, t| {
            last = (d, t)
        })
        .unwrap();
        assert_eq!(n, 1);
        assert_eq!(last, (12, 12));
        assert_eq!(
            std::fs::read_to_string(dst_dir.join("src").join("sub").join("b.txt")).unwrap(),
            "world!!"
        );

        // 重名唯一化：再次复制应得到 src (2)
        let uniq = unique_dest(&dst_dir, "src");
        assert_eq!(uniq.file_name().unwrap(), "src (2)");

        // 仅大小写重命名
        let f = dst_dir.join("src").join("a.txt");
        let renamed = rename_entry(&f, "A.TXT").unwrap();
        assert!(renamed.exists());
        assert!(!f.exists() || renamed != f);

        // 剪切移动单文件到 dst 根（跨目录同卷 rename 快路径）
        let n = copy_entries(&[renamed.clone()], &dst_dir, true, &cancel, &mut |_, _| {}).unwrap();
        assert_eq!(n, 1);
        assert!(!renamed.exists());
        assert!(dst_dir.join("A.TXT").exists());

        // 彻底删除 + 新建文件夹
        let made = create_folder(&dst_dir, "新文件夹").unwrap();
        assert!(made.is_dir());
        let cancel2 = AtomicBool::new(false);
        let n = delete_permanent(&[made], &cancel2, &mut |_, _| {}).unwrap();
        assert_eq!(n, 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn transfer_rejects_destination_inside_source() {
        let root = tempdir("transfer-boundary");
        let src = root.join("source");
        let nested = src.join("nested");
        let sibling = root.join("sibling");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();

        assert!(validate_transfer_destination(&[src.clone()], &nested).is_err());
        assert!(validate_transfer_destination(&[src.clone()], &src).is_err());
        assert!(validate_transfer_destination(&[src.clone()], &sibling).is_ok());

        let cancel = AtomicBool::new(false);
        assert!(copy_entries(&[src.clone()], &nested, false, &cancel, &mut |_, _| {}).is_err());
        assert!(!nested.join("source").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn search_recursive_matches_nested_names() {
        let root = tempdir("search");
        std::fs::create_dir_all(root.join("a").join("b")).unwrap();
        std::fs::write(root.join("Top.TXT"), "1").unwrap();
        std::fs::write(root.join("a").join("inner.txt"), "2").unwrap();
        std::fs::write(root.join("a").join("b").join("deep.log"), "3").unwrap();
        let cancel = AtomicBool::new(false);
        let mut seen = 0u64;
        let (hits, truncated) = search_recursive(&root, "txt", &cancel, &mut |v| seen = v).unwrap();
        assert!(!truncated);
        assert!(seen >= 3);
        assert_eq!(hits.len(), 2);
        let names: Vec<&str> = hits.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"Top.TXT") && names.contains(&"inner.txt"));
        assert!(search_recursive(&root, "  ", &cancel, &mut |_| {}).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn drive_used_fraction_handles_unknown_and_bounds() {
        let mut drive = DriveInfo {
            root: PathBuf::from(r"C:\"),
            label: String::new(),
            kind: DriveKind::Fixed,
            total_bytes: None,
            free_bytes: None,
        };
        assert_eq!(drive.used_fraction(), None);
        drive.total_bytes = Some(100);
        drive.free_bytes = Some(25);
        assert_eq!(drive.used_fraction(), Some(0.75));
        drive.free_bytes = Some(125);
        assert_eq!(drive.used_fraction(), Some(0.0));
    }

    #[test]
    fn quick_folders_exist_and_include_home() {
        let folders = quick_folders();
        assert!(!folders.is_empty());
        assert!(folders.iter().all(|(_, p)| path_is_dir(p)));
        assert!(folders.iter().any(|(label, _)| label == "主文件夹"));
    }

    #[test]
    fn vpath_only_wraps_long_absolute_paths() {
        let short = PathBuf::from(r"C:\short\file.txt");
        assert_eq!(vpath(&short), short);
        let rel = PathBuf::from(r"relative\path");
        assert_eq!(vpath(&rel), rel);
        let long_rel = PathBuf::from(format!("relative\\{}", "r".repeat(250)));
        assert_eq!(vpath(&long_rel), long_rel);
        let device = PathBuf::from(r"\\.\PhysicalDrive0");
        assert_eq!(vpath(&device), device);
        let long = PathBuf::from(format!(r"C:\{}", "a".repeat(250)));
        assert!(long.to_string_lossy().len() > 240);
        assert_eq!(
            vpath(&long).to_string_lossy(),
            format!(r"\\?\{}", long.display())
        );
        // 幂等：已带前缀不变
        assert_eq!(vpath(&vpath(&long)), vpath(&long));
        let unc = PathBuf::from(format!(r"\\server\share\{}", "b".repeat(240)));
        assert_eq!(
            vpath(&unc).to_string_lossy(),
            format!(r"\\?\UNC\server\share\{}", "b".repeat(240))
        );
    }

    #[test]
    fn strip_v_roundtrips_verbatim() {
        assert_eq!(strip_v(r"\\?\C:\foo\bar"), r"C:\foo\bar");
        assert_eq!(strip_v(r"\\?\UNC\srv\sh\x"), r"\\srv\sh\x");
        assert_eq!(strip_v(r"C:\plain"), r"C:\plain");
    }

    #[test]
    fn long_path_verbatim_roundtrip() {
        let root = tempdir("long");
        // 每个组件均小于 Windows 的 255 字符限制，但完整路径超过 MAX_PATH。
        let base = root.join(format!("base-{}", "x".repeat(240)));
        let deep = base.join(format!("deep-{}", "y".repeat(80)));
        let file = deep.join("payload.txt");
        std::fs::create_dir_all(vpath(&deep)).unwrap();
        std::fs::write(vpath(&file), b"long path").unwrap();

        assert!(path_is_dir(&deep));
        assert!(path_exists(&file));
        let entries = list_dir(&deep).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, file);
        assert_eq!(dir_size(&deep), 9);
        let digest = crate::tools::hash::hash_file(&file.to_string_lossy()).unwrap();
        assert_eq!(digest.len(), 64);

        let _ = std::fs::remove_dir_all(vpath(&base));
        let _ = std::fs::remove_dir_all(&root);
    }
}

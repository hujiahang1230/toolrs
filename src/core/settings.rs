//! 用户偏好（持久化状态）与临时 UI 状态分离（plan.md §6.2/§6.3）。
//! 本结构仅保存可序列化偏好；页面、选中行、搜索框等临时状态保存在 AppState，不落盘。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Light
    }
}

/// 解析后的实际主题（System 按系统深色模式决定）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveTheme {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn resolve(self, system_dark: bool) -> EffectiveTheme {
        match self {
            ThemeMode::Light => EffectiveTheme::Light,
            ThemeMode::Dark => EffectiveTheme::Dark,
            ThemeMode::System => {
                if system_dark {
                    EffectiveTheme::Dark
                } else {
                    EffectiveTheme::Light
                }
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
            ThemeMode::System => "跟随系统",
        }
    }
}

fn default_disk_warn_pct() -> u32 {
    10
}
fn default_mem_warn_pct() -> u32 {
    85
}
fn default_uptime_warn_days() -> u32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    pub theme: ThemeMode,
    pub sidebar_collapsed: bool,
    pub show_status_bar: bool,
    /// 性能页刷新间隔（毫秒）
    pub refresh_interval_ms: u64,
    /// 剪贴板监听开关（暂停时独立监听线程不再投递事件）
    pub clipboard_listening: bool,
    /// 诊断：磁盘剩余空间警告阈值（%），严重阈值为其一半（见 diagnostics_service）
    #[serde(default = "default_disk_warn_pct")]
    pub disk_low_warn_pct: u32,
    /// 诊断：内存占用警告阈值（%），严重阈值为 min(99, 本值 + 10)
    #[serde(default = "default_mem_warn_pct")]
    pub mem_warn_pct: u32,
    /// 诊断：系统已运行警告天数
    #[serde(default = "default_uptime_warn_days")]
    pub uptime_warn_days: u32,
    /// 最近使用页面（PageId::key() 列表，最近在前，上限 6；由 app_state 同步）
    #[serde(default)]
    pub recent_pages: Vec<String>,
    /// 收藏页面（PageId::key() 列表；由 app_state 同步）
    #[serde(default)]
    pub favorite_pages: Vec<String>,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            sidebar_collapsed: false,
            show_status_bar: true,
            refresh_interval_ms: 1000,
            clipboard_listening: true,
            disk_low_warn_pct: default_disk_warn_pct(),
            mem_warn_pct: default_mem_warn_pct(),
            uptime_warn_days: default_uptime_warn_days(),
            recent_pages: Vec::new(),
            favorite_pages: Vec::new(),
        }
    }
}

impl UserPreferences {
    /// 归一化：间隔限制在 250..=5000ms，防止误填为 0 导致忙轮询；阈值钳制到合理范围
    pub fn normalized(&mut self) {
        self.refresh_interval_ms = self.refresh_interval_ms.clamp(250, 5000);
        self.disk_low_warn_pct = self.disk_low_warn_pct.clamp(1, 50);
        self.mem_warn_pct = self.mem_warn_pct.clamp(50, 99);
        self.uptime_warn_days = self.uptime_warn_days.clamp(1, 365);
        dedup_cap(&mut self.recent_pages, 6);
        dedup_cap(&mut self.favorite_pages, 28);
    }
}

/// 去重（保序）并截断到上限；空白项视为无效键
fn dedup_cap(v: &mut Vec<String>, cap: usize) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|k| !k.trim().is_empty() && seen.insert(k.clone()));
    v.truncate(cap);
}

fn join_keys(keys: &[String]) -> String {
    keys.join(",")
}

fn split_keys(s: &str) -> Vec<String> {
    s.split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// 默认偏好文件路径：%LOCALAPPDATA%\ToolRS\prefs.toml（无环境变量时回退到当前目录）
pub fn prefs_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| ".".into());
    PathBuf::from(base).join("ToolRS").join("prefs.toml")
}

/// 自定义路径通过同目录的小型指针文件记住；不改写默认 prefs.toml 的完整设置。
fn pointer_path(default_path: &Path) -> PathBuf {
    default_path.with_file_name("prefs-path.txt")
}

fn read_pointer(path: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(path).ok()?;
    let value = text.trim();
    if value.is_empty() {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

fn parse(text: &str) -> UserPreferences {
    let mut p = UserPreferences::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim().trim_matches('"');
        match k {
            "theme" => {
                p.theme = match v {
                    "Dark" => ThemeMode::Dark,
                    "System" => ThemeMode::System,
                    _ => ThemeMode::Light,
                }
            }
            "sidebar_collapsed" => p.sidebar_collapsed = v == "true",
            "show_status_bar" => p.show_status_bar = v != "false",
            "clipboard_listening" => p.clipboard_listening = v != "false",
            "refresh_interval_ms" => {
                if let Ok(n) = v.parse() {
                    p.refresh_interval_ms = n;
                }
            }
            "disk_low_warn_pct" => {
                if let Ok(n) = v.parse() {
                    p.disk_low_warn_pct = n;
                }
            }
            "mem_warn_pct" => {
                if let Ok(n) = v.parse() {
                    p.mem_warn_pct = n;
                }
            }
            "uptime_warn_days" => {
                if let Ok(n) = v.parse() {
                    p.uptime_warn_days = n;
                }
            }
            "recent_pages" => p.recent_pages = split_keys(v),
            "favorite_pages" => p.favorite_pages = split_keys(v),
            _ => {}
        }
    }
    p.normalized();
    p
}

/// 从指定文件加载偏好；文件不存在或解析失败时返回默认值。
pub fn load_from(path: &Path) -> UserPreferences {
    let Ok(text) = std::fs::read_to_string(path) else {
        return UserPreferences::default();
    };
    parse(&text)
}

/// 加载偏好并返回（偏好, 实际文件路径, 是否读到过设置文件）。
/// 默认文件同目录的 prefs-path.txt 指向自定义位置；自定义文件缺失时回退默认设置。
pub fn load_with_path() -> (UserPreferences, PathBuf, bool) {
    load_with_path_from(&prefs_path())
}

fn load_with_path_from(default_path: &Path) -> (UserPreferences, PathBuf, bool) {
    let default_path = default_path.to_path_buf();
    let custom = read_pointer(&pointer_path(&default_path)).filter(|path| path != &default_path);
    let target = custom.unwrap_or_else(|| default_path.clone());

    if target != default_path {
        if let Ok(text) = std::fs::read_to_string(&target) {
            return (parse(&text), target, true);
        }
        if let Ok(text) = std::fs::read_to_string(&default_path) {
            return (parse(&text), target, true);
        }
        return (UserPreferences::default(), target, false);
    }

    match std::fs::read_to_string(&default_path) {
        Ok(text) => (parse(&text), target, true),
        Err(_) => (UserPreferences::default(), target, false),
    }
}

/// 兼容原 API：加载当前有效偏好（包括自定义路径指向的文件）。
pub fn load() -> UserPreferences {
    load_with_path().0
}

/// 保存到指定文件，不修改路径指针；供明确指定存储位置的调用方使用。
pub fn save_to(path: &Path, prefs: &UserPreferences) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("偏好文件路径不能为空".into());
    }
    let mut p = prefs.clone();
    p.normalized();
    let text = format!(
        "theme = \"{}\"\nsidebar_collapsed = {}\nshow_status_bar = {}\nrefresh_interval_ms = {}\nclipboard_listening = {}\ndisk_low_warn_pct = {}\nmem_warn_pct = {}\nuptime_warn_days = {}\nrecent_pages = \"{}\"\nfavorite_pages = \"{}\"\n",
        match p.theme {
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
            ThemeMode::System => "System",
        },
        p.sidebar_collapsed,
        p.show_status_bar,
        p.refresh_interval_ms,
        p.clipboard_listening,
        p.disk_low_warn_pct,
        p.mem_warn_pct,
        p.uptime_warn_days,
        join_keys(&p.recent_pages),
        join_keys(&p.favorite_pages),
    );
    write_atomic(path, &text)
}

/// 保存路径指针可能在目标文件已经原子写入后失败。内部调用方需要区分这两种
/// 情形，避免把“目标已写入但指针未更新”误当成目标完全未保存。
#[derive(Debug)]
pub(crate) struct SavePathError {
    pub message: String,
    pub target_saved: bool,
}

impl SavePathError {
    fn new(message: String, target_saved: bool) -> Self {
        Self {
            message,
            target_saved,
        }
    }
}

/// 保存到指定位置，并更新默认目录中的路径指针；切回默认位置时删除指针。
pub fn save_with_path(path: &Path, prefs: &UserPreferences) -> Result<(), String> {
    save_with_path_detailed(path, prefs).map_err(|e| e.message)
}

pub(crate) fn save_with_path_detailed(
    path: &Path,
    prefs: &UserPreferences,
) -> Result<(), SavePathError> {
    save_with_path_and_pointer(path, prefs, &prefs_path())
}

fn save_with_path_and_pointer(
    path: &Path,
    prefs: &UserPreferences,
    default_path: &Path,
) -> Result<(), SavePathError> {
    let pointer = pointer_path(default_path);
    if path == pointer.as_path() {
        return Err(SavePathError::new(
            "不能将偏好文件保存为路径指针文件".into(),
            false,
        ));
    }
    save_to(path, prefs).map_err(|e| SavePathError::new(e, false))?;
    let pointer_result = if path == default_path {
        match std::fs::remove_file(&pointer) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("无法清除旧的偏好路径指针: {e}")),
        }
    } else {
        let text = format!("{}\n", path.to_string_lossy());
        write_atomic(&pointer, &text)
            .map_err(|e| format!("设置已写入，但无法保存偏好路径指针: {e}"))
    };
    pointer_result.map_err(|e| SavePathError::new(e, true))
}

/// 兼容原 API：保存到默认位置，并清除自定义路径指针。
pub fn save(prefs: &UserPreferences) -> Result<(), String> {
    save_with_path(&prefs_path(), prefs)
}

/// 原子写（plan-3 P2）：同目录临时文件 + 同步 + 替换重命名。
/// 不先删除目标，也不在替换失败后直接覆写，避免原设置被截断或丢失。
fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    crate::core::atomic_write::write(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_plan() {
        let p = UserPreferences::default();
        assert_eq!(p.theme, ThemeMode::Light);
        assert!(!p.sidebar_collapsed);
        assert!(p.show_status_bar);
        assert_eq!(p.refresh_interval_ms, 1000);
        assert!(p.clipboard_listening);
    }

    #[test]
    fn theme_resolve_system() {
        assert_eq!(ThemeMode::System.resolve(true), EffectiveTheme::Dark);
        assert_eq!(ThemeMode::System.resolve(false), EffectiveTheme::Light);
        assert_eq!(ThemeMode::Dark.resolve(false), EffectiveTheme::Dark);
        assert_eq!(ThemeMode::Light.resolve(true), EffectiveTheme::Light);
    }

    #[test]
    fn atomic_write_roundtrip_and_replace() {
        let dir = std::env::temp_dir().join(format!("toolrs-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs.toml");
        write_atomic(&path, "a = 1\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 1\n");
        // 覆盖已有文件：替换重命名，不先删除原文件。
        write_atomic(&path, "a = 2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 2\n");
        assert!(
            !std::fs::read_dir(&dir).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".tmp-")),
            "临时文件应已被替换重命名消费"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_prefs_location_roundtrip() {
        let dir = std::env::temp_dir().join(format!("toolrs-custom-test-{}", std::process::id()));
        let default_path = dir.join("prefs.toml");
        let custom_path = dir.join("custom location").join("prefs.toml");
        std::fs::create_dir_all(&dir).unwrap();
        let mut prefs = UserPreferences::default();
        prefs.theme = ThemeMode::Dark;
        prefs.refresh_interval_ms = 1234;

        save_with_path_and_pointer(&custom_path, &prefs, &default_path).unwrap();
        let (loaded, path, from_file) = load_with_path_from(&default_path);
        assert_eq!(path, custom_path);
        assert!(from_file);
        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert_eq!(loaded.refresh_interval_ms, 1234);
        assert!(pointer_path(&default_path).exists());

        // 切回默认位置后应删除指针，并继续读取默认文件。
        save_with_path_and_pointer(&default_path, &prefs, &default_path).unwrap();
        assert!(!pointer_path(&default_path).exists());
        let (loaded, path, from_file) = load_with_path_from(&default_path);
        assert_eq!(path, default_path);
        assert!(from_file);
        assert_eq!(loaded.theme, ThemeMode::Dark);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pointer_failure_marks_target_saved() {
        let dir = std::env::temp_dir().join(format!(
            "toolrs-pointer-failure-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let default_path = dir.join("prefs.toml");
        let pointer = pointer_path(&default_path);
        std::fs::create_dir(&pointer).unwrap();
        let custom_path = dir.join("custom").join("prefs.toml");
        let err =
            save_with_path_and_pointer(&custom_path, &UserPreferences::default(), &default_path)
                .unwrap_err();
        assert!(err.target_saved, "目标文件已写入，错误必须保留该事实");
        assert!(custom_path.exists());
        assert!(pointer.is_dir());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn nav_keys_normalized() {
        let mut p = UserPreferences::default();
        p.recent_pages = vec!["a".into(), "b".into(), "a".into(), " ".into()];
        p.favorite_pages = (0..30).map(|i| format!("k{i}")).collect();
        p.normalized();
        assert_eq!(p.recent_pages, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(p.favorite_pages.len(), 28);
        assert_eq!(join_keys(&p.recent_pages), "a,b");
        assert_eq!(
            split_keys("a, b,,c"),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
    }

    #[test]
    fn interval_clamped() {
        let mut p = UserPreferences::default();
        p.refresh_interval_ms = 0;
        p.normalized();
        assert_eq!(p.refresh_interval_ms, 250);
        p.refresh_interval_ms = 999_999;
        p.normalized();
        assert_eq!(p.refresh_interval_ms, 5000);
    }
}

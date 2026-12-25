//! 用户偏好（持久化状态）与临时 UI 状态分离（plan.md §6.2/§6.3）。
//! 本结构仅保存可序列化偏好；页面、选中行、搜索框等临时状态保存在 AppState，不落盘。

use serde::{Deserialize, Serialize};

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

/// 偏好文件路径：%LOCALAPPDATA%\ToolRS\prefs.toml（无环境变量时回退到当前目录）
pub fn prefs_path() -> std::path::PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| ".".into());
    std::path::PathBuf::from(base)
        .join("ToolRS")
        .join("prefs.toml")
}

/// 保存偏好（TOML 子集手写，避免引入额外依赖；load 对应解析）
pub fn save(prefs: &UserPreferences) -> Result<(), String> {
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
    write_atomic(&prefs_path(), &text)
}

/// 原子写（plan-3 P2）：先写同目录临时文件，再 rename 替换目标，
/// 强杀/断电时 prefs.toml 不会被写成半截文件。
/// Windows 下 rename 不能覆盖已存在目标，故先删目标再 rename（窗口极小）；
/// 若仍失败则回退直接覆写目标，保证设置可用性优先。
fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建设置目录失败: {e}"))?;
    }
    let mut tmp = path.to_path_buf();
    tmp.set_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("写入临时设置文件失败: {e}"))?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            std::fs::write(path, text)
                .map_err(|e2| format!("写入设置失败：{e}（回退覆写亦失败：{e2}）"))
        }
    }
}

/// 加载偏好；文件不存在或解析失败时返回默认值（不报错打断启动）
pub fn load() -> UserPreferences {
    let path = prefs_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return UserPreferences::default();
    };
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
        // 覆盖已有文件：Windows 下 rename 语义在此走“先删后 rename”分支
        write_atomic(&path, "a = 2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 2\n");
        assert!(
            !dir.join("prefs.toml.tmp").exists(),
            "临时文件应已被 rename 消费"
        );
        let _ = std::fs::remove_dir_all(&dir);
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

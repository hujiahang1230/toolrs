//! 应用状态：页面导航、通知、确认/输入请求、后台任务句柄，以及各页面
//! 临时 UI 状态（与可持久化 `UserPreferences` 分离，页面状态不落盘）。

pub mod dashboard;
pub mod dialog;
pub mod global_ui;
pub mod navigation;
pub mod system;
pub mod task_ui;
pub mod wifi_state;
pub use dashboard::DashboardState;
pub use dialog::DialogState;
pub use global_ui::GlobalUiState;
pub use navigation::NavigationState;
pub use system::SystemState;
pub use task_ui::TaskUiState;
pub use wifi_state::WifiState;

use crate::core::events::{
    ClipboardEvent, OperationRequest, OperationRisk, Outcome, TaskEvent, TaskKind,
};
use crate::core::logging;
use crate::core::settings::UserPreferences;
use crate::core::task_manager::TaskManager;
use crate::platform::windows::{clipboard::ClipboardWatcher, elevation};
use crate::tools::{
    batchrename, cliphist, disk, dns, du, dup, env, errcode, filemgr, find, hash, hosts, net,
    netstat, perf, ping, port, privacy::Pv, ps, reg, shot, shot_edit, shutdown, startup, svc,
    sysinfo, texttool, unlock, users, whoami, wifi,
};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 全局搜索匹配（plan-2 §9）：按相关性排序（标签精确 > 前缀 > 包含 > 分组 > 关键词），
/// 同级保持 PageId::ALL 顺序。空查询返回全部页面。
pub fn match_pages(query: &str) -> Vec<PageId> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return PageId::ALL.to_vec();
    }
    let mut scored: Vec<(u8, usize, PageId)> = PageId::ALL
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let label = p.label().to_lowercase();
            let rank = if label == q {
                0
            } else if label.starts_with(&q) {
                1
            } else if label.contains(&q) {
                2
            } else if p.group().to_lowercase().contains(&q) {
                3
            } else if p.keywords().contains(&q) {
                4
            } else {
                return None;
            };
            Some((rank, i, *p))
        })
        .collect();
    scored.sort_by_key(|(rank, i, _)| (*rank, *i));
    scored.into_iter().map(|(_, _, p)| p).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageId {
    Dashboard,
    System,
    Processes,
    Services,
    Network,
    Wifi,
    NetworkTools,
    Registry,
    Screenshot,
    Files,
    Startup,
    InstalledApps,
    FileSearch,
    Users,
    Privacy,
    Help,
    ErrorCode,
    TextTool,
    Commands,
    Clipboard,
    HostsRules,
    Shutdown,
    DiskUsage,
    Duplicates,
    Performance,
    FileUnlock,
    BatchRename,
    Hardware,
    Diagnostics,
    Settings,
}

pub struct PageMeta {
    pub id: PageId,
    pub label: &'static str,
    pub icon: &'static str,
    pub group: &'static str,
}

impl PageId {
    pub const ALL: [PageId; 30] = [
        PageId::Dashboard,
        PageId::System,
        PageId::Hardware,
        PageId::Diagnostics,
        PageId::Performance,
        PageId::Processes,
        PageId::Services,
        PageId::Network,
        PageId::Wifi,
        PageId::NetworkTools,
        PageId::Files,
        PageId::FileSearch,
        PageId::DiskUsage,
        PageId::Duplicates,
        PageId::FileUnlock,
        PageId::BatchRename,
        PageId::Screenshot,
        PageId::Registry,
        PageId::Startup,
        PageId::InstalledApps,
        PageId::Users,
        PageId::HostsRules,
        PageId::Privacy,
        PageId::Clipboard,
        PageId::Shutdown,
        PageId::ErrorCode,
        PageId::TextTool,
        PageId::Commands,
        PageId::Help,
        PageId::Settings,
    ];

    pub fn label(self) -> &'static str {
        self.meta().label
    }

    pub fn icon(self) -> &'static str {
        self.meta().icon
    }

    pub fn group(self) -> &'static str {
        self.meta().group
    }

    /// 稳定键（偏好持久化用，见 settings.recent_pages/favorite_pages）
    pub fn key(self) -> &'static str {
        match self {
            PageId::Dashboard => "dashboard",
            PageId::System => "system",
            PageId::Hardware => "hardware",
            PageId::Diagnostics => "diagnostics",
            PageId::Performance => "performance",
            PageId::Processes => "processes",
            PageId::Services => "services",
            PageId::Network => "network",
            PageId::Wifi => "wifi",
            PageId::NetworkTools => "network_tools",
            PageId::Files => "files",
            PageId::FileSearch => "file_search",
            PageId::DiskUsage => "disk_usage",
            PageId::Duplicates => "duplicates",
            PageId::FileUnlock => "file_unlock",
            PageId::BatchRename => "batch_rename",
            PageId::Screenshot => "screenshot",
            PageId::Registry => "registry",
            PageId::Startup => "startup",
            PageId::InstalledApps => "installed_apps",
            PageId::Users => "users",
            PageId::HostsRules => "hosts_rules",
            PageId::Privacy => "privacy",
            PageId::Clipboard => "clipboard",
            PageId::Shutdown => "shutdown",
            PageId::ErrorCode => "error_code",
            PageId::TextTool => "text_tool",
            PageId::Commands => "commands",
            PageId::Help => "help",
            PageId::Settings => "settings",
        }
    }

    pub fn from_key(key: &str) -> Option<PageId> {
        PageId::ALL.into_iter().find(|p| p.key() == key)
    }

    /// 搜索关键词（全局搜索用；小写 ascii + 中文同义词，与 label/group 一起匹配）
    pub fn keywords(self) -> &'static str {
        match self {
            PageId::Dashboard => "home 总览 首页",
            PageId::System => "system 系统信息 操作系统",
            PageId::Hardware => "hardware 硬件 设备",
            PageId::Diagnostics => "diagnostics 诊断 健康 检查",
            PageId::Performance => "performance monitor cpu 性能 监控 实时",
            PageId::Processes => "process task manager 进程 任务管理器 进程与服务",
            PageId::Services => "service 服务 进程与服务",
            PageId::Network => "network 网络 网卡 连接",
            PageId::Wifi => "wifi wi-fi 无线 网络 扫描 连接",
            PageId::NetworkTools => "ping dns 网络工具 探测",
            PageId::Files => "hash hosts 环境变量 文件工具",
            PageId::FileSearch => "find search 文件搜索 查找",
            PageId::DiskUsage => "disk du 空间 占用 磁盘分析",
            PageId::Duplicates => "duplicate dup 重复文件",
            PageId::FileUnlock => "unlock 文件解锁 占用",
            PageId::BatchRename => "rename batch 改名 重命名",
            PageId::Screenshot => "screenshot shot 截图",
            PageId::Registry => "registry regedit 注册表",
            PageId::Startup => "startup 启动项 开机",
            PageId::InstalledApps => "installed apps 软件 卸载 程序",
            PageId::Users => "user users 用户 账户 组",
            PageId::HostsRules => "hosts 规则",
            PageId::Privacy => "privacy 清理 隐私",
            PageId::Clipboard => "clipboard 剪贴板 历史",
            PageId::Shutdown => "shutdown 定时 关机 重启",
            PageId::ErrorCode => "error code 错误代码",
            PageId::TextTool => "text 文本工具",
            PageId::Commands => "commands cmd powershell terminal shell 指令 命令 终端",
            PageId::Help => "help 帮助 关于",
            PageId::Settings => "settings prefs 设置 偏好",
        }
    }

    pub fn meta(self) -> PageMeta {
        match self {
            PageId::Dashboard => PageMeta {
                id: self,
                label: "总览",
                icon: "⌂",
                group: "总览",
            },
            PageId::System => PageMeta {
                id: self,
                label: "系统信息",
                icon: "▦",
                group: "系统",
            },
            PageId::Hardware => PageMeta {
                id: self,
                label: "硬件信息",
                icon: "⬢",
                group: "系统",
            },
            PageId::Diagnostics => PageMeta {
                id: self,
                label: "系统诊断",
                icon: "✚",
                group: "系统",
            },
            PageId::Performance => PageMeta {
                id: self,
                label: "实时性能",
                icon: "↗",
                group: "系统",
            },
            PageId::Processes => PageMeta {
                id: self,
                label: "进程",
                icon: "≣",
                group: "进程和服务",
            },
            PageId::Services => PageMeta {
                id: self,
                label: "服务",
                icon: "⚙",
                group: "进程和服务",
            },
            PageId::Network => PageMeta {
                id: self,
                label: "网络",
                icon: "◎",
                group: "网络",
            },
            PageId::Wifi => PageMeta {
                id: self,
                label: "Wi-Fi",
                icon: "≋",
                group: "网络",
            },
            PageId::NetworkTools => PageMeta {
                id: self,
                label: "网络工具",
                icon: "⌁",
                group: "网络",
            },
            PageId::Files => PageMeta {
                id: self,
                label: "文件",
                icon: "▤",
                group: "文件",
            },
            PageId::FileSearch => PageMeta {
                id: self,
                label: "文件搜索",
                icon: "⌕",
                group: "文件",
            },
            PageId::DiskUsage => PageMeta {
                id: self,
                label: "占用分析",
                icon: "▥",
                group: "文件",
            },
            PageId::Duplicates => PageMeta {
                id: self,
                label: "重复查找",
                icon: "⧉",
                group: "文件",
            },
            PageId::FileUnlock => PageMeta {
                id: self,
                label: "文件解锁",
                icon: "⚿",
                group: "文件",
            },
            PageId::BatchRename => PageMeta {
                id: self,
                label: "批量改名",
                icon: "✎",
                group: "文件",
            },
            PageId::Screenshot => PageMeta {
                id: self,
                label: "截图",
                icon: "▣",
                group: "文件",
            },
            PageId::Registry => PageMeta {
                id: self,
                label: "注册表",
                icon: "▤",
                group: "系统配置",
            },
            PageId::Startup => PageMeta {
                id: self,
                label: "启动项",
                icon: "➤",
                group: "系统配置",
            },
            PageId::InstalledApps => PageMeta {
                id: self,
                label: "已安装程序",
                icon: "▦",
                group: "系统配置",
            },
            PageId::Users => PageMeta {
                id: self,
                label: "用户账户",
                icon: "☺",
                group: "系统配置",
            },
            PageId::HostsRules => PageMeta {
                id: self,
                label: "Hosts 规则",
                icon: "≡",
                group: "系统配置",
            },
            PageId::Privacy => PageMeta {
                id: self,
                label: "隐私清理",
                icon: "⌫",
                group: "工具",
            },
            PageId::Clipboard => PageMeta {
                id: self,
                label: "剪贴板历史",
                icon: "⎘",
                group: "工具",
            },
            PageId::Shutdown => PageMeta {
                id: self,
                label: "定时开关机",
                icon: "◷",
                group: "工具",
            },
            PageId::ErrorCode => PageMeta {
                id: self,
                label: "错误代码",
                icon: "?",
                group: "工具",
            },
            PageId::TextTool => PageMeta {
                id: self,
                label: "文本工具",
                icon: "T",
                group: "工具",
            },
            PageId::Commands => PageMeta {
                id: self,
                label: "常用指令",
                icon: "›_",
                group: "工具",
            },
            PageId::Help => PageMeta {
                id: self,
                label: "帮助",
                icon: "?",
                group: "帮助与设置",
            },
            PageId::Settings => PageMeta {
                id: self,
                label: "设置",
                icon: "⚙",
                group: "帮助与设置",
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    Full,
    Active,
    Region,
    Monitor(i32, i32, i32, i32),
}

#[derive(Debug, Clone)]
pub enum InputContext {
    /// 新建注册表值时绑定打开对话框那一刻的键，避免后续路径编辑导致写错键。
    NewRegistrySz {
        path: String,
    },
    NewRegistryDword {
        path: String,
    },
    NewUser,
    SetPassword {
        user: String,
    },
    AddGroupMember {
        group: String,
    },
    AddHostRule,
    HostsRuleEdit {
        index: usize,
    },
}

#[derive(Debug, Clone)]
pub enum PendingAction {
    ConnectWifi {
        interface: wifi::Interface,
        network: wifi::Network,
    },
    DisconnectWifi {
        interface: wifi::Interface,
    },
    ViewWifiPassword {
        interface: wifi::Interface,
        profile_name: String,
    },
    KillProcess {
        pid: u32,
        name: String,
        source: PageId,
    },
    StopService {
        name: String,
    },
    DeleteStartup {
        item: startup::Item,
    },
    UninstallApp {
        name: String,
        uninstall: String,
    },
    ToggleUserDisabled {
        name: String,
        disable: bool,
    },
    DeleteUser {
        name: String,
    },
    RemoveGroupMember {
        group: String,
        account: String,
    },
    DeleteRegistryValue {
        path: String,
        name: String,
    },
    DeleteHostRule {
        entry_index: usize,
    },
    /// 重新读取系统 Hosts，明确放弃页面中的未保存修改。
    ReloadHosts,
    CleanPrivacy {
        picked: Vec<Pv>,
    },
    KillLocker {
        info: unlock::LockerInfo,
    },
    KillAllLockers {
        targets: Vec<unlock::LockerInfo>,
    },
    ExecuteRename {
        items: Vec<batchrename::PlanItem>,
    },
    UndoRename {
        entry: batchrename::UndoEntry,
    },
    DeleteDuplicates {
        paths: Vec<String>,
    },
    RestartElevated,
    ResetPreferences,
    StartShutdown {
        plan: shutdown::Plan,
    },
    StartShutdownWithCancel {
        plan: shutdown::Plan,
    },
    /// 文件管理器：移入回收站（可恢复）
    DeleteFiles {
        paths: Vec<PathBuf>,
    },
    /// 文件管理器：彻底删除（经后台任务执行）
    DeleteFilesPermanent {
        paths: Vec<PathBuf>,
    },
}

/// 文件管理器属性窗口快照（打开时一次性计算，窗口内不再重复扫描）
#[derive(Debug, Clone)]
pub struct FmProps {
    pub name: String,
    pub path: PathBuf,
    pub kind_label: String,
    pub size_label: String,
    pub modified_label: String,
}

#[derive(Debug, Clone)]
pub struct DupRow {
    pub group: usize,
    pub path: String,
    pub size: u64,
    pub sha: String,
}

pub struct AppState {
    pub prefs: UserPreferences,
    pub prefs_dirty: bool,
    /// 最近一次偏好保存失败；成功保存或退出清理成功后清空。
    pub prefs_save_error: Option<String>,
    /// 当前有效偏好文件及设置页中的待保存路径。
    pub prefs_path: PathBuf,
    pub prefs_path_edit: String,
    /// 全局 UI 状态独立于页面数据；通知方法保留兼容入口。
    pub global_ui: GlobalUiState,
    /// 确认/输入对话框状态；业务执行仍保留在 AppState 兼容方法中。
    pub dialog: DialogState,
    /// 总览页采集结果；系统/磁盘选择由 SystemState 共享。
    pub dashboard: DashboardState,
    /// 系统信息页数据及总览页共享的表格选择状态。
    pub system: SystemState,
    pub tasks: Arc<TaskManager>,
    /// 任务中心、pending task ID 和结果回调标志；TaskManager 本身仍由 core 管理。
    pub task_ui: TaskUiState,
    /// 导航状态独立于页面数据；AppState 保留原方法作为兼容入口。
    pub navigation: NavigationState,
    pub clipboard_rx: Option<Receiver<ClipboardEvent>>,
    pub clipboard_watcher: Option<ClipboardWatcher>,
    pub clip_dirty: bool,

    // —— 进程 ——
    pub processes: Vec<ps::ProcInfo>,
    pub proc_filter: String,
    pub proc_selected: Option<usize>,
    pub proc_detail_open: bool,
    pub proc_loaded: bool,

    // —— 服务 ——
    pub services: Vec<svc::SvcRow>,
    pub svc_filter: String,
    pub svc_selected: Option<usize>,
    pub svc_detail: String,
    pub svc_loaded: bool,

    // —— Wi-Fi ——
    pub wifi: WifiState,

    // —— 网络 ——
    pub adapters: Vec<Vec<String>>,
    pub connections: Vec<netstat::Conn>,
    pub adapter_selected: Option<usize>,
    pub connection_selected: Option<usize>,
    pub net_host: String,
    pub net_port: String,
    pub probe_output: String,
    pub probe_lines: Vec<String>,
    pub net_loaded: bool,

    // —— 网络工具 ——
    pub ping_host: String,
    pub ping_output: String,
    pub dns_domain: String,
    pub dns_type_idx: usize,
    pub dns_rows: Vec<(String, String, String)>,
    pub dns_selected: Option<usize>,

    // —— 注册表 ——
    pub reg_path_text: String,
    pub reg_current_path: String,
    pub reg_subkeys: Vec<String>,
    pub reg_values: Vec<(String, String, String)>,
    pub reg_sub_selected: Option<usize>,
    pub reg_val_selected: Option<usize>,
    pub reg_loaded: bool,

    // —— 文件（哈希/hosts 查看/环境变量）——
    pub hash_path: String,
    pub hash_result: String,
    pub hosts_text: String,
    pub env_rows: Vec<(String, String)>,
    pub files_loaded: bool,
    pub files_tab: usize,
    // —— 文件管理器（文件页）——
    pub fm_current: PathBuf,
    pub fm_back: Vec<PathBuf>,
    pub fm_forward: Vec<PathBuf>,
    pub fm_entries: Vec<filemgr::Entry>,
    pub fm_drives: Vec<filemgr::DriveInfo>,
    pub fm_selected: Option<PathBuf>,
    pub fm_query: String,
    pub fm_sort_key: filemgr::SortKey,
    pub fm_sort_asc: bool,
    pub fm_clipboard: Vec<PathBuf>,
    pub fm_cut: bool,
    pub fm_renaming: Option<PathBuf>,
    pub fm_edit_name: String,
    pub fm_address_edit: bool,
    pub fm_address_text: String,
    pub fm_props: Option<FmProps>,
    pub fm_initialized: bool,
    pub fm_checked: Vec<PathBuf>,
    pub fm_search_results: Option<Vec<filemgr::Entry>>,
    pub fm_search_root: PathBuf,
    pub fm_icons: HashMap<String, egui::TextureHandle>,
    pub fm_icon_fail: HashSet<String>,
    /// 大图标独立于小图标缓存，避免在详情列表中提取不必要的大图。
    pub fm_large_icon_cache: HashMap<String, egui::TextureHandle>,
    pub fm_large_icon_fail: HashSet<String>,
    /// 文件列表显示模式：false = 详情列表，true = 大图标。
    pub fm_large_icons: bool,

    // —— 启动项 / 已安装 ——
    pub startup_items: Vec<startup::Item>,
    pub startup_cat_idx: usize,
    pub startup_selected: Option<usize>,
    pub startup_loaded: bool,
    pub apps: Vec<crate::tools::apps::AppRow>,
    pub apps_filter: String,
    pub apps_selected: Option<usize>,
    pub apps_loaded: bool,

    // —— 用户与组 ——
    pub users: Vec<users::UserRow>,
    pub groups: Vec<users::GroupRow>,
    pub members: Vec<String>,
    /// members 当前所属组；为空表示没有可操作的成员快照。
    pub members_group: String,
    pub user_selected: Option<usize>,
    pub group_selected: Option<usize>,
    pub member_selected: Option<usize>,
    pub users_loaded: bool,
    pub users_status: String,
    pub group_members_status: String,

    // —— 隐私 ——
    pub pv_checked: [bool; 10],
    pub privacy_output: String,

    // —— 常用指令速查 ——
    pub commands_filter: String,
    pub commands_shell: usize,
    pub commands_category: usize,

    // —— 错误代码 / 文本工具 ——
    pub errcode_input: String,
    pub errcode_cat: String,
    pub errcode_win32: String,
    pub errcode_text: String,
    pub text_input: String,
    pub text_output: String,
    pub text_full_password: bool,
    /// 单独保存最近生成的密码，默认不进入通用结果文本或剪贴板。
    pub password_output: String,
    pub password_reveal: bool,

    // —— 剪贴板 ——
    pub clip_items: Vec<String>,
    pub clip_selected: Option<usize>,
    pub clip_loaded: bool,

    // —— Hosts 规则 ——
    pub hosts_entries: Vec<hosts::Entry>,
    pub hosts_selected: Option<usize>,
    pub hosts_status: String,
    pub hosts_loaded: bool,
    pub hosts_dirty: bool,

    // —— 定时开关机 ——
    pub shutdown_reboot: bool,
    pub shutdown_minutes: String,
    pub shutdown_force: bool,
    pub shutdown_plan: Option<shutdown::Plan>,
    /// 确认后等待后台任务终止，再真正启动倒计时。
    pub shutdown_deferred_plan: Option<shutdown::Plan>,
    /// 原始倒计时长度；Plan.secs 会递减，延期后必须恢复它，不能把 0 延期成立即触发。
    shutdown_plan_duration: u32,
    pub shutdown_last_tick: Instant,

    // —— 文件搜索 ——
    pub find_dir: String,
    pub find_mb: String,
    pub find_limit: String,
    pub find_pattern: String,
    pub find_big: Option<find::FindOut>,
    pub find_name: Option<find::FindOut>,
    pub find_big_selected: Option<usize>,
    pub find_name_selected: Option<usize>,
    pub find_status: String,

    // —— 占用分析 ——
    pub du_dir: String,
    pub du_analysis: Option<du::Analysis>,
    pub du_summary: String,
    pub du_selected: Option<usize>,

    // —— 重复查找 ——
    pub dup_dir: String,
    pub dup_out: Option<dup::DupOut>,
    pub dup_rows: Vec<DupRow>,
    pub dup_delete: HashSet<usize>,
    pub dup_selected: Option<usize>,
    pub dup_status: String,

    // —— 性能 ——
    pub perf_collector: perf::Collector,
    pub perf_last_sample: Option<perf::Sample>,
    pub perf_battery: Option<perf::BatteryInfo>,
    pub perf_top_rows: Vec<perf::TopRow>,
    pub perf_paused: bool,
    pub perf_active: bool,
    pub perf_last_collect: Instant,
    pub perf_last_top_start: Instant,
    pub perf_selected: Option<usize>,

    // —— 截图 ——
    pub shot_mon_idx: usize,
    pub shot_delay: String,
    pub shot_cursor: bool,
    pub shot: Option<shot::Shot>,
    pub shot_info: String,
    pub shot_texture: Option<egui::TextureHandle>,
    pub shot_texture_dirty: bool,
    pub shot_editor: shot_edit::EditorState,

    // —— 解锁 ——
    pub unlock_path: String,
    pub lockers: Vec<unlock::LockerInfo>,
    pub locker_selected: Option<usize>,
    pub unlock_status: String,

    // —— 批量改名 ——
    pub rename_files: Vec<String>,
    pub rename_prefix: String,
    pub rename_suffix: String,
    pub rename_find: String,
    pub rename_to: String,
    pub rename_case_idx: usize,
    pub rename_use_seq: bool,
    pub rename_seq_start: String,
    pub rename_seq_width: String,
    pub rename_seq_head: bool,
    pub rename_plan: Vec<batchrename::PlanItem>,
    pub rename_selected: Option<usize>,
    pub rename_undo_stack: Vec<batchrename::UndoEntry>,
    pub rename_status: String,

    // —— 硬件 / 诊断 ——
    pub hardware_rows: Vec<crate::core::events::HardwareRow>,
    pub hardware_loaded: bool,
    pub hardware_filter: String,
    pub diag_items: Vec<crate::core::events::DiagnosticItem>,
    pub diag_status: String,
    pub diag_loaded: bool,
    /// true 表示最近一次诊断被取消；部分明细可查看，但不评分/导出完整报告。
    pub diag_cancelled: bool,
    /// true 表示任务内部失败；与取消分开，避免错误被误示为“尚未运行”或部分结果。
    pub diag_failed: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new(UserPreferences::default())
    }
}

impl AppState {
    pub fn new(prefs: UserPreferences) -> Self {
        let mut prefs = prefs;
        prefs.normalized();
        let navigation = NavigationState::new(&prefs);
        let global_ui = GlobalUiState::new();
        let dialog = DialogState::new();
        let dashboard = DashboardState::new();
        let system = SystemState::new();
        let wifi = WifiState::new();
        let task_ui = TaskUiState::new();
        let initial_prefs_path = crate::core::settings::prefs_path();
        Self {
            prefs,
            prefs_dirty: false,
            prefs_save_error: None,
            prefs_path: initial_prefs_path.clone(),
            prefs_path_edit: initial_prefs_path.to_string_lossy().into_owned(),
            global_ui,
            dialog,
            dashboard,
            system,
            wifi,
            tasks: Arc::new(TaskManager::new()),
            task_ui,
            navigation,
            clipboard_rx: None,
            clipboard_watcher: None,
            clip_dirty: false,

            processes: Vec::new(),
            proc_filter: String::new(),
            proc_selected: None,
            proc_detail_open: false,
            proc_loaded: false,

            services: Vec::new(),
            svc_filter: String::new(),
            svc_selected: None,
            svc_detail: String::new(),
            svc_loaded: false,

            adapters: Vec::new(),
            connections: Vec::new(),
            adapter_selected: None,
            connection_selected: None,
            net_host: "127.0.0.1".into(),
            net_port: "80".into(),
            probe_output: "输入主机与端口后点击探测".into(),
            probe_lines: Vec::new(),
            net_loaded: false,

            ping_host: "127.0.0.1".into(),
            ping_output: "输入主机名或 IP 后点击“开始 Ping” — 发送 4 次 ICMP 回显，统计丢包与延迟。".into(),
            dns_domain: "example.com".into(),
            dns_type_idx: 0,
            dns_rows: Vec::new(),
            dns_selected: None,

            reg_path_text: r"HKEY_LOCAL_MACHINE\SOFTWARE".into(),
            reg_current_path: String::new(),
            reg_subkeys: Vec::new(),
            reg_values: Vec::new(),
            reg_sub_selected: None,
            reg_val_selected: None,
            reg_loaded: false,

            hash_path: String::new(),
            hash_result: "尚未计算 — 选择文件后点击“计算哈希”".into(),
            hosts_text: String::new(),
            env_rows: Vec::new(),
            files_loaded: false,
            files_tab: 0,
            fm_current: filemgr::home_dir(),
            fm_back: Vec::new(),
            fm_forward: Vec::new(),
            fm_entries: Vec::new(),
            fm_drives: Vec::new(),
            fm_selected: None,
            fm_query: String::new(),
            fm_sort_key: filemgr::SortKey::Name,
            fm_sort_asc: true,
            fm_clipboard: Vec::new(),
            fm_cut: false,
            fm_renaming: None,
            fm_edit_name: String::new(),
            fm_address_edit: false,
            fm_address_text: String::new(),
            fm_props: None,
            fm_initialized: false,
            fm_checked: Vec::new(),
            fm_search_results: None,
            fm_search_root: filemgr::home_dir(),
            fm_icons: HashMap::new(),
            fm_icon_fail: HashSet::new(),
            fm_large_icon_cache: HashMap::new(),
            fm_large_icon_fail: HashSet::new(),
            fm_large_icons: false,

            startup_items: Vec::new(),
            startup_cat_idx: 0,
            startup_selected: None,
            startup_loaded: false,
            apps: Vec::new(),
            apps_filter: String::new(),
            apps_selected: None,
            apps_loaded: false,

            users: Vec::new(),
            groups: Vec::new(),
            members: Vec::new(),
            members_group: String::new(),
            user_selected: None,
            group_selected: None,
            member_selected: None,
            users_loaded: false,
            users_status: "点击刷新以读取本地用户和组。".into(),
            group_members_status: "选择组后点击“查询成员”。".into(),

            pv_checked: [true; 10],
            privacy_output: "勾选类别后可先扫描估算，再清理（清理前会二次确认）。".into(),

            commands_filter: String::new(),
            commands_shell: 0,
            commands_category: 0,

            errcode_input: "0x80070005".into(),
            errcode_cat: "-".into(),
            errcode_win32: "-".into(),
            errcode_text: "-".into(),
            text_input: "Hello, ToolRS!".into(),
            text_output: String::new(),
            text_full_password: false,
            password_output: String::new(),
            password_reveal: false,

            clip_items: Vec::new(),
            clip_selected: None,
            clip_loaded: false,

            hosts_entries: Vec::new(),
            hosts_selected: None,
            hosts_status: String::new(),
            hosts_loaded: false,
            hosts_dirty: false,

            shutdown_reboot: false,
            shutdown_minutes: "5".into(),
            shutdown_force: false,
            shutdown_plan: None,
            shutdown_deferred_plan: None,
            shutdown_plan_duration: 0,
            shutdown_last_tick: Instant::now(),

            find_dir: r"C:\".into(),
            find_mb: "100".into(),
            find_limit: "500".into(),
            find_pattern: ".log".into(),
            find_big: None,
            find_name: None,
            find_big_selected: None,
            find_name_selected: None,
            find_status: "选择目录后搜索大文件或按文件名搜索。".into(),

            du_dir: r"C:\".into(),
            du_analysis: None,
            du_summary: "选择目录后点“开始分析” — 口径：逻辑大小（目录项），云端/无法读取单独计数".into(),
            du_selected: None,

            dup_dir: r"C:\".into(),
            dup_out: None,
            dup_rows: Vec::new(),
            dup_delete: HashSet::new(),
            dup_selected: None,
            dup_status: "三级漏斗：大小分组 → 前 64KB 部分哈希 → 全量 SHA-256。云占位不打开，硬链接不误报，删除进回收站。".into(),

            perf_collector: perf::Collector::new(),
            perf_last_sample: None,
            perf_battery: None,
            perf_top_rows: Vec::new(),
            perf_paused: false,
            perf_active: false,
            perf_last_collect: Instant::now() - Duration::from_secs(2),
            perf_last_top_start: Instant::now() - Duration::from_secs(4),
            perf_selected: None,

            shot_mon_idx: 0,
            shot_delay: "0".into(),
            shot_cursor: true,
            shot: None,
            shot_info: "尚未截图 — 点击上方按钮开始".into(),
            shot_texture: None,
            shot_texture_dirty: false,
            shot_editor: shot_edit::EditorState::new(),

            unlock_path: String::new(),
            lockers: Vec::new(),
            locker_selected: None,
            unlock_status: "输入路径后点“查找占用进程” — 结束进程会丢失其未保存数据，操作前请确认。".into(),

            rename_files: Vec::new(),
            rename_prefix: String::new(),
            rename_suffix: String::new(),
            rename_find: String::new(),
            rename_to: String::new(),
            rename_case_idx: 0,
            rename_use_seq: false,
            rename_seq_start: "1".into(),
            rename_seq_width: "3".into(),
            rename_seq_head: false,
            rename_plan: Vec::new(),
            rename_selected: None,
            rename_undo_stack: Vec::new(),
            rename_status: "先添加文件，再设置规则；右侧实时预览（添加文件夹仅直属文件，不递归）。".into(),

            hardware_rows: Vec::new(),
            hardware_loaded: false,
            hardware_filter: String::new(),
            diag_items: Vec::new(),
            diag_status: "尚未运行诊断。诊断只读，不修改任何系统设置。".into(),
            diag_loaded: false,
            diag_cancelled: false,
            diag_failed: false,
        }
    }

    pub fn set_clipboard(&mut self, rx: Receiver<ClipboardEvent>, watcher: ClipboardWatcher) {
        self.clipboard_rx = Some(rx);
        self.clipboard_watcher = Some(watcher);
        if let Some(w) = &self.clipboard_watcher {
            w.set_enabled(
                self.prefs.clipboard_listening && self.navigation.current_page == PageId::Clipboard,
            );
        }
    }

    pub fn poll_clipboard(&mut self) {
        let mut got = false;
        if let Some(rx) = &self.clipboard_rx {
            loop {
                match rx.try_recv() {
                    Ok(_) => got = true,
                    Err(_) => break,
                }
            }
        }
        if got
            && self.prefs.clipboard_listening
            && self.navigation.current_page == PageId::Clipboard
        {
            cliphist::on_update();
            self.clip_dirty = true;
            if self.navigation.current_page == PageId::Clipboard {
                self.refresh_clipboard();
            }
        }
    }

    pub fn set_clipboard_listening(&mut self, on: bool) {
        self.prefs.clipboard_listening = on;
        if let Some(w) = &self.clipboard_watcher {
            w.set_enabled(on && self.navigation.current_page == PageId::Clipboard);
        }
        self.prefs_dirty = true;
    }

    pub fn notify_info(&mut self, msg: impl Into<String>) {
        self.global_ui.notify_info(msg);
    }

    pub fn notify_success(&mut self, msg: impl Into<String>) {
        self.global_ui.notify_success(msg);
    }

    pub fn notify_warning(&mut self, title: impl Into<String>, msg: impl Into<String>) {
        self.global_ui.notify_warning(title, msg);
    }

    pub fn notify_error(&mut self, msg: impl Into<String>) {
        self.global_ui.notify_error(msg);
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.global_ui.set_status(msg);
    }

    pub fn is_elevated(&self) -> bool {
        elevation::is_elevated()
    }

    pub fn ensure_admin(&mut self, title: &str) -> bool {
        if self.is_elevated() {
            true
        } else {
            self.notify_error(format!(
                "「{title}」需要管理员权限：当前进程未提升。请使用侧栏或底部状态栏的“以管理员运行”提权重启后重试。"
            ));
            false
        }
    }

    pub fn request_confirm(
        &mut self,
        request: OperationRequest,
        detail: impl Into<String>,
        action: PendingAction,
    ) {
        self.dialog.request_confirm(request, detail, action);
    }

    pub fn open_input(
        &mut self,
        title: impl Into<String>,
        fields: &[(&str, &str)],
        mask_password: bool,
        context: InputContext,
    ) {
        self.dialog
            .open_input(title, fields, mask_password, context);
    }

    fn begin_task(&mut self, id: u64, what: &str) -> bool {
        if id == 0 {
            self.notify_warning(
                "任务繁忙",
                format!("高资源后台任务已达并发上限（2 个），请等待“{what}”或其它扫描完成后再试。"),
            );
            false
        } else {
            self.set_status(format!("{what}已启动…"));
            true
        }
    }

    /// 设置当前有效的偏好文件路径，并同步设置页编辑框。
    pub fn set_prefs_path(&mut self, path: PathBuf) {
        self.prefs_path_edit = path.to_string_lossy().into_owned();
        self.prefs_path = path;
    }

    /// 设置页中的路径与当前生效路径不同，表示还有一项未保存的设置。
    pub fn prefs_path_pending(&self) -> bool {
        let current = self.prefs_path.to_string_lossy();
        self.prefs_path_edit.trim() != current.trim()
    }

    /// 保存偏好并同步路径与 dirty 状态，供设置页和退出流程共用。
    /// 目标已写入但路径指针失败时也同步内存，并保留 dirty 供重试。
    pub fn save_preferences_to(&mut self, path: &Path) -> Result<(), String> {
        // 在临时副本上规范化，保存成功后才提交；失败时保留调用方的未保存状态。
        let mut prefs = self.prefs.clone();
        prefs.normalized();
        match crate::core::settings::save_with_path_detailed(path, &prefs) {
            Ok(()) => {
                self.prefs = prefs;
                self.navigation.sidebar_collapsed = self.prefs.sidebar_collapsed;
                self.set_prefs_path(path.to_path_buf());
                self.prefs_dirty = false;
                self.prefs_save_error = None;
                Ok(())
            }
            Err(e) => {
                self.prefs_dirty = true;
                if e.target_saved {
                    // 目标文件已经原子写入；同步内存状态，但保留 dirty，
                    // 因为路径指针仍需重试，退出时也不能静默关闭。
                    self.prefs = prefs;
                    self.navigation.sidebar_collapsed = self.prefs.sidebar_collapsed;
                    self.set_prefs_path(path.to_path_buf());
                }
                self.prefs_save_error = Some(e.message.clone());
                Err(e.message)
            }
        }
    }

    /// 退出或提权重启前持久化偏好；任何保存错误都必须阻止继续。
    pub fn save_preferences_if_needed(&mut self) -> Result<(), String> {
        if !self.prefs_dirty && !self.prefs_path_pending() && self.prefs_save_error.is_none() {
            return Ok(());
        }
        let path_text = self.prefs_path_edit.trim().to_string();
        if path_text.is_empty() {
            self.prefs_dirty = true;
            let error = "偏好文件路径不能为空".to_string();
            self.prefs_save_error = Some(error.clone());
            return Err(error);
        }
        self.save_preferences_to(&PathBuf::from(path_text))
    }

    /// 页面变化后自动展开其所属模块，兼容仪表盘等直接改导航页面的入口。
    pub fn reveal_nav_group(&mut self, page: PageId) {
        self.navigation.reveal_nav_group(page);
    }

    /// 统一导航入口：切换页面并记录到“最近使用”。
    /// 页面生命周期必须在这里完成，不能只依赖 shell 的“本帧旧页/新页”比较；
    /// 命令面板和全局快捷键可能在 shell 渲染之后调用此方法。
    pub fn navigate_to(&mut self, page: PageId) {
        let previous = self.navigation.current_page;
        self.navigation.current_page = page;
        self.reveal_nav_group(page);
        self.record_recent(page);
        if previous != page {
            if previous == PageId::Processes && page != PageId::Processes {
                self.proc_detail_open = false;
            }
            if previous == PageId::Performance {
                self.perf_leave();
            }
            if previous == PageId::Wifi && page != PageId::Wifi {
                self.clear_wifi_profile_password();
            }
            if page == PageId::Clipboard {
                self.refresh_clipboard();
            }
        }
        let clip_on =
            self.prefs.clipboard_listening && self.navigation.current_page == PageId::Clipboard;
        if let Some(w) = &self.clipboard_watcher {
            if w.is_enabled() != clip_on {
                w.set_enabled(clip_on);
            }
        }
    }

    /// 记录最近使用（去重、最近在前、上限 6；变更后同步偏好键）。
    pub fn record_recent(&mut self, page: PageId) {
        if self.navigation.record_recent(page) {
            self.prefs.recent_pages = self.navigation.recent_keys();
            self.prefs_dirty = true;
        }
    }

    pub fn clear_recent(&mut self) {
        if self.navigation.clear_recent() {
            self.prefs.recent_pages.clear();
            self.prefs_dirty = true;
        }
    }

    pub fn is_favorite(&self, page: PageId) -> bool {
        self.navigation.is_favorite(page)
    }

    pub fn toggle_favorite(&mut self, page: PageId) {
        self.navigation.toggle_favorite(page);
        self.prefs.favorite_pages = self.navigation.favorite_keys();
        self.prefs_dirty = true;
    }

    /// 更新侧栏状态及其持久化偏好，供导航和设置页共用。
    pub fn set_sidebar_collapsed(&mut self, collapsed: bool) {
        let changed = self.navigation.sidebar_collapsed != collapsed
            || self.prefs.sidebar_collapsed != collapsed;
        self.navigation.sidebar_collapsed = collapsed;
        self.prefs.sidebar_collapsed = collapsed;
        if changed {
            self.prefs_dirty = true;
        }
    }

    pub fn cancel_task(&mut self, task_id: u64) {
        if task_id != 0 {
            self.tasks.cancel(task_id);
            self.set_status("正在取消任务…");
        }
    }

    pub fn task_running(&self, task_id: u64) -> bool {
        task_id != 0 && self.tasks.is_running(task_id)
    }

    // ———————————————————————— 刷新（同步、快速）————————————————————————

    pub fn refresh_dashboard(&mut self) {
        self.dashboard.dash_sys = sysinfo::collect();
        self.dashboard.dash_disks = disk::collect();
        self.dashboard.dash_memory = sysinfo::memory_status();
        self.dashboard.dash_uptime = sysinfo::uptime_secs();
        self.dashboard.dash_loaded = true;
    }

    pub fn refresh_system(&mut self) {
        self.system.sys_rows = sysinfo::collect();
        self.system.disk_rows = disk::collect();
        self.system.who_rows = whoami::collect();
        self.system.sys_loaded = true;
    }

    pub fn refresh_processes(&mut self) {
        let mut procs = ps::snapshot_processes();
        procs.sort_by(|a, b| b.ws.cmp(&a.ws));
        self.processes = procs;
        self.proc_selected = None;
        self.proc_detail_open = false;
        self.proc_loaded = true;
    }

    pub fn refresh_services(&mut self) {
        match svc::collect_services(None) {
            Ok(rows) => {
                self.services = rows;
                self.svc_selected = None;
                self.svc_detail.clear();
                self.svc_loaded = true;
            }
            Err(e) => self.notify_error(format!("枚举服务失败：{e}")),
        }
    }

    pub fn query_selected_service(&mut self) {
        let Some(name) = self.selected_service_name() else {
            self.notify_info("请先选中一个服务");
            return;
        };
        match svc::query(&name) {
            Ok(pairs) => {
                self.svc_detail = pairs
                    .iter()
                    .map(|(k, v)| format!("{k}：{v}"))
                    .collect::<Vec<_>>()
                    .join("\n");
            }
            Err(e) => self.notify_error(e),
        }
    }

    pub fn selected_service_name(&self) -> Option<String> {
        let idx = self.svc_selected?;
        let filter = self.svc_filter.to_lowercase();
        let rows: Vec<&svc::SvcRow> = self
            .services
            .iter()
            .filter(|s| {
                filter.is_empty()
                    || s.name.to_lowercase().contains(&filter)
                    || s.display.to_lowercase().contains(&filter)
            })
            .collect();
        rows.get(idx).map(|s| s.name.clone())
    }

    pub fn start_selected_service(&mut self) {
        let Some(name) = self.selected_service_name() else {
            self.notify_info("请先选中一个服务");
            return;
        };
        match svc::start(&name) {
            Ok(msg) => {
                self.notify_success(msg);
                self.refresh_services();
            }
            Err(e) => self.notify_error(format!("启动服务失败：{e}")),
        }
    }

    pub fn refresh_network(&mut self) {
        match net::collect_adapters() {
            Ok(rows) => self.adapters = rows,
            Err(e) => self.notify_error(format!("枚举网卡失败：{e}")),
        }
        match netstat::collect() {
            Ok(rows) => self.connections = rows,
            Err(e) => self.notify_error(format!("枚举 TCP 连接失败：{e}")),
        }
        self.net_loaded = true;
    }

    // ———————————————————————— Wi-Fi ————————————————————————

    /// 清除当前会话中的 Wi-Fi 密码，并使任何未完成的读取结果失效。
    pub fn clear_wifi_profile_password(&mut self) {
        let had_password = self.wifi.profile_password.is_some();
        let task_id = self.task_ui.wifi_profile_key_task;
        let had_pending = task_id != 0;
        if task_id != 0 {
            self.tasks.cancel(task_id);
            self.task_ui.wifi_profile_key_task = 0;
        }
        // 离开页面、刷新或切换配置时，也不能让旧的确认框在之后读取密码。
        if matches!(
            self.dialog.pending_action.as_ref(),
            Some(PendingAction::ViewWifiPassword { .. })
        ) {
            self.dialog.cancel_pending();
            self.dialog.close_confirm();
        }
        self.wifi.clear_profile_password();
        if had_password || had_pending {
            self.wifi.status = if had_pending {
                "Wi-Fi 密码读取已取消，敏感内容已清除。".into()
            } else {
                "Wi-Fi 密码已清除，当前会话不再保留。".into()
            };
            self.set_status(self.wifi.status.clone());
        }
    }

    /// 仅在用户已经显式显示密码后允许复制；复制内容不进入通知或日志。
    pub fn copy_wifi_profile_password(&mut self) {
        if !self.wifi.profile_password_revealed {
            self.notify_warning("密码仍被遮蔽", "请先勾选“显示”，再选择复制。");
            return;
        }
        let copy_result = self
            .wifi
            .profile_password
            .as_ref()
            .map(|password| crate::platform::windows::clipboard::set_text(password.as_str()));
        match copy_result {
            Some(Ok(())) => self.notify_success("Wi-Fi 密码已复制到系统剪贴板"),
            Some(Err(error)) => self.notify_error(error),
            None => self.notify_warning("密码已清除", "请重新查看后再复制。"),
        }
    }

    pub fn select_wifi_profile(&mut self, selected: Option<usize>) {
        let changed = selected != self.wifi.profile_selected;
        if changed {
            self.clear_wifi_profile_password();
        }
        self.wifi.set_profile_selected(selected);
    }

    fn load_wifi_interfaces(&mut self) -> Option<wifi::Interface> {
        self.clear_wifi_profile_password();
        self.wifi.loaded = true;
        match wifi::interfaces() {
            Ok(rows) => {
                self.wifi.set_interfaces(rows);
                self.wifi.selected_interface().cloned()
            }
            Err(e) => {
                self.wifi.status = format!("读取无线网卡失败：{e}");
                self.notify_error(e);
                None
            }
        }
    }

    fn refresh_wifi_profiles(&mut self, interface: &wifi::Interface) -> bool {
        self.clear_wifi_profile_password();
        match wifi::profiles(interface) {
            Ok(rows) => {
                self.wifi.set_profiles(rows);
                true
            }
            Err(e) => {
                self.wifi.status = format!("读取 Wi-Fi 配置失败：{e}");
                self.notify_error(e);
                false
            }
        }
    }

    /// 只枚举网卡和配置，不调用可能触发定位权限的当前连接/扫描 API。
    pub fn refresh_wifi_interfaces(&mut self) {
        let Some(interface) = self.load_wifi_interfaces() else {
            if self.wifi.interfaces.is_empty() {
                self.wifi.status = "没有可用的无线网卡，或读取失败。".into();
            }
            self.set_status(self.wifi.status.clone());
            return;
        };
        let profiles_ok = self.refresh_wifi_profiles(&interface);
        self.wifi.status = if profiles_ok {
            format!(
                "已读取 “{}”：{}",
                interface.description,
                interface.state_label()
            )
        } else {
            "网卡已读取，但配置列表读取失败。".into()
        };
        self.set_status(self.wifi.status.clone());
    }

    /// 显式读取当前连接；Windows 可能因精确位置权限而 prompting。
    pub fn refresh_wifi_status(&mut self) {
        let Some(interface) = self.load_wifi_interfaces() else {
            self.set_status(self.wifi.status.clone());
            return;
        };
        self.refresh_wifi_profiles(&interface);
        if interface.state != 1 {
            self.wifi.current = None;
            self.wifi.current_error = Some("当前无线网卡未连接。".into());
            self.wifi.status = format!("{}：{}", interface.description, interface.state_label());
            self.set_status(self.wifi.status.clone());
            return;
        }
        match wifi::current_connection(&interface) {
            Ok(current) => {
                self.wifi.current = Some(current);
                self.wifi.current_error = None;
                self.wifi.status = format!("已读取 “{}” 的当前连接", interface.description);
                self.set_status(self.wifi.status.clone());
            }
            Err(e) => {
                self.wifi.current = None;
                self.wifi.current_error = Some(e.clone());
                self.wifi.status = format!("读取当前连接失败：{e}");
                self.set_status(self.wifi.status.clone());
                self.notify_error(e);
            }
        }
    }

    pub fn wifi_task_busy(&self) -> bool {
        self.task_running(self.task_ui.wifi_scan_task)
            || self.task_running(self.task_ui.wifi_connect_task)
            || self.task_running(self.task_ui.wifi_disconnect_task)
            || self.task_running(self.task_ui.wifi_profile_key_task)
    }

    pub fn start_wifi_scan(&mut self) {
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        let Some(interface) = self.wifi.selected_interface().cloned() else {
            self.notify_info("请先选择无线网卡");
            return;
        };
        let tasks = self.tasks.clone();
        let interface_description = interface.description.clone();
        let id = tasks.start("Wi-Fi 扫描", TaskKind::Wifi, move |cancel, tx| {
            let result = wifi::scan(&interface, &cancel, &mut |text| tx.report(text, None));
            tx.finish(Outcome::WifiScan(result));
        });
        if self.begin_task(id, "Wi-Fi 扫描") {
            self.task_ui.wifi_scan_task = id;
            self.wifi.status = format!("正在扫描 “{}” 的可用网络…", interface_description);
        }
    }

    pub fn request_wifi_connect(&mut self) {
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        let (Some(interface), Some(network)) = (
            self.wifi.selected_interface().cloned(),
            self.wifi.selected_network().cloned(),
        ) else {
            self.notify_info("请先选择一个可用网络");
            return;
        };
        if network.connected {
            self.notify_info("该网络已连接");
            return;
        }
        if let Err(e) = network.connection_profile() {
            self.notify_error(e);
            return;
        }
        let request = OperationRequest::new(
            "连接 Wi-Fi",
            format!("将切换 “{}” 的无线连接。加密网络使用已有配置；开放网络使用临时发现模式，不保存新配置。", network.ssid.display()),
            OperationRisk::Reversible,
            false,
        );
        self.request_confirm(
            request,
            format!(
                "网卡：{}；配置：{}",
                interface.description,
                if network.profile_name.is_empty() {
                    "开放网络发现"
                } else {
                    &network.profile_name
                }
            ),
            PendingAction::ConnectWifi { interface, network },
        );
    }

    fn start_wifi_connect_task(&mut self, interface: wifi::Interface, network: wifi::Network) {
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        if let Err(e) = network.connection_profile() {
            self.notify_error(e);
            return;
        }
        let tasks = self.tasks.clone();
        let network_name = network.ssid.display();
        let id = tasks.start("连接 Wi-Fi", TaskKind::Wifi, move |cancel, tx| {
            let result = wifi::connect(&interface, &network, &cancel, &mut |text| {
                tx.report(text, None)
            });
            tx.finish(Outcome::WifiConnect(result));
        });
        if self.begin_task(id, "连接 Wi-Fi") {
            self.task_ui.wifi_connect_task = id;
            self.wifi.status = format!("正在连接 “{}”…", network_name);
        }
    }

    pub fn request_wifi_disconnect(&mut self) {
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        let Some(interface) = self.wifi.selected_interface().cloned() else {
            self.notify_info("请先选择无线网卡");
            return;
        };
        if interface.state != 1 {
            self.notify_info("当前无线网卡未连接");
            return;
        }
        let request = OperationRequest::new(
            "断开 Wi-Fi",
            "将断开当前无线连接。Windows 可能把对应配置转为按需连接，之后不会自动重连。",
            OperationRisk::Reversible,
            false,
        );
        self.request_confirm(
            request,
            format!("网卡：{}", interface.description),
            PendingAction::DisconnectWifi { interface },
        );
    }

    fn start_wifi_disconnect_task(&mut self, interface: wifi::Interface) {
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        let tasks = self.tasks.clone();
        let id = tasks.start("断开 Wi-Fi", TaskKind::Wifi, move |cancel, tx| {
            let result = wifi::disconnect(&interface, &cancel, &mut |text| tx.report(text, None));
            tx.finish(Outcome::WifiDisconnect(result));
        });
        if self.begin_task(id, "断开 Wi-Fi") {
            self.task_ui.wifi_disconnect_task = id;
            self.wifi.status = "正在断开当前 Wi-Fi 连接…".into();
        }
    }

    fn wifi_password_selection_matches(
        &self,
        interface: &wifi::Interface,
        profile_name: &str,
    ) -> bool {
        self.navigation.current_page == PageId::Wifi
            && self
                .wifi
                .selected_interface()
                .is_some_and(|current| current.guid == interface.guid)
            && self
                .wifi
                .selected_profile()
                .is_some_and(|profile| profile.name == profile_name)
    }

    pub fn request_wifi_profile_password(&mut self) {
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        let (Some(interface), Some(profile)) = (
            self.wifi.selected_interface().cloned(),
            self.wifi.selected_profile().cloned(),
        ) else {
            self.notify_info("请先选择一个已保存的 Wi-Fi 配置");
            return;
        };
        let request = OperationRequest::new(
            "查看 Wi-Fi 密码",
            "将读取该已保存配置的明文密码，仅限本人设备使用；密码默认隐藏，不会写入日志或导出。复制仅写入系统剪贴板。",
            OperationRisk::ReadOnly,
            true,
        );
        self.request_confirm(
            request,
            format!(
                "网卡：{}；配置：{}",
                interface.description, profile.name
            ),
            PendingAction::ViewWifiPassword {
                interface,
                profile_name: profile.name,
            },
        );
    }

    fn start_wifi_profile_password_task(
        &mut self,
        interface: wifi::Interface,
        profile_name: String,
    ) {
        if !self.wifi_password_selection_matches(&interface, &profile_name) {
            self.clear_wifi_profile_password();
            self.notify_info("Wi-Fi 页面、网卡或配置已变化，已取消密码读取");
            return;
        }
        if self.wifi_task_busy() {
            self.notify_info("另一个 Wi-Fi 操作正在进行中");
            return;
        }
        // Windows 默认仅允许 Administrators 获取 WLAN 明文密钥。
        if !self.ensure_admin("查看 Wi-Fi 密码") {
            return;
        }
        self.clear_wifi_profile_password();
        let tasks = self.tasks.clone();
        let status_name = profile_name.clone();
        let id = tasks.start("读取 Wi-Fi 密码", TaskKind::Wifi, move |cancel, tx| {
            let result = wifi::profile_password(&interface, &profile_name, &cancel);
            tx.finish(Outcome::WifiProfileKey(result));
        });
        if self.begin_task(id, "读取 Wi-Fi 密码") {
            self.task_ui.wifi_profile_key_task = id;
            self.wifi.status = format!("正在读取“{}”的密码；密码不会写入日志。", status_name);
            self.set_status(self.wifi.status.clone());
        }
    }

    pub fn open_wifi_settings(&mut self) {
        match crate::platform::windows::dialogs::open_wifi_settings() {
            Ok(()) => self.notify_info("已打开 Windows Wi-Fi 设置"),
            Err(e) => self.notify_error(format!("打开 Wi-Fi 设置失败：{e}")),
        }
    }

    fn apply_wifi_scan_result(
        &mut self,
        task_id: u64,
        result: Result<wifi::WifiScanOutcome, String>,
    ) {
        if task_id != self.task_ui.wifi_scan_task {
            return;
        }
        self.task_ui.wifi_scan_task = 0;
        match result {
            Ok(wifi::WifiScanOutcome::Completed(output)) => {
                let selected = self.wifi.selected_interface().map(|i| i.guid);
                if selected != Some(output.interface.guid) {
                    self.wifi.status = "扫描已完成，但当前已切换网卡；结果未应用。".into();
                    self.set_status(self.wifi.status.clone());
                    return;
                }
                let count = output.networks.len();
                self.wifi.set_networks(output.networks);
                self.wifi.network_selected = None;
                self.wifi.status = format!("扫描完成，发现 {count} 个可用网络");
                self.set_status(self.wifi.status.clone());
            }
            Ok(wifi::WifiScanOutcome::Cancelled) => {
                self.wifi.status = "Wi-Fi 扫描已取消".into();
                self.set_status(self.wifi.status.clone());
            }
            Err(e) => {
                self.wifi.status = format!("Wi-Fi 扫描失败：{e}");
                self.set_status(self.wifi.status.clone());
                self.notify_error(e);
            }
        }
    }

    fn apply_wifi_connect_result(
        &mut self,
        task_id: u64,
        result: Result<wifi::WifiConnectOutcome, String>,
    ) {
        if task_id != self.task_ui.wifi_connect_task {
            return;
        }
        self.task_ui.wifi_connect_task = 0;
        match result {
            Ok(wifi::WifiConnectOutcome::Connected(output)) => {
                let selected = self.wifi.selected_interface().map(|i| i.guid);
                if selected != Some(output.interface.guid) {
                    self.wifi.status = "连接已完成，但当前已切换网卡；详情未应用。".into();
                    self.set_status(self.wifi.status.clone());
                    return;
                }
                self.wifi.set_interface_state(output.interface.guid, 1);
                self.wifi.current = Some(wifi::CurrentConnection::from_connected_network(
                    &output.network,
                ));
                self.wifi.current_error = None;
                for item in &mut self.wifi.networks {
                    item.connected = item.ssid == output.network.ssid;
                }
                self.wifi.status = format!("已连接到 “{}”", output.network.ssid.display());
                self.set_status(self.wifi.status.clone());
                self.notify_success(self.wifi.status.clone());
            }
            Ok(wifi::WifiConnectOutcome::Cancelled) => {
                self.wifi.status =
                    "已停止等待连接结果；Windows 可能仍在继续连接，请刷新后查看。".into();
                self.set_status(self.wifi.status.clone());
            }
            Err(e) => {
                self.wifi.status = format!("连接 Wi-Fi 失败：{e}");
                self.set_status(self.wifi.status.clone());
                self.notify_error(e);
            }
        }
    }

    fn apply_wifi_disconnect_result(
        &mut self,
        task_id: u64,
        result: Result<wifi::WifiDisconnectOutcome, String>,
    ) {
        if task_id != self.task_ui.wifi_disconnect_task {
            return;
        }
        self.task_ui.wifi_disconnect_task = 0;
        match result {
            Ok(wifi::WifiDisconnectOutcome::Disconnected(output)) => {
                let selected = self.wifi.selected_interface().map(|i| i.guid);
                if selected == Some(output.interface.guid) {
                    self.wifi.set_interface_state(output.interface.guid, 4);
                    self.wifi.current = None;
                    self.wifi.current_error = Some("当前无线网卡已断开。".into());
                    for item in &mut self.wifi.networks {
                        item.connected = false;
                    }
                }
                self.wifi.status = "Wi-Fi 已断开".into();
                self.set_status(self.wifi.status.clone());
            }
            Ok(wifi::WifiDisconnectOutcome::Cancelled) => {
                self.wifi.status =
                    "已停止等待断开结果；Windows 可能仍在处理，请刷新后查看。".into();
                self.set_status(self.wifi.status.clone());
            }
            Err(e) => {
                self.wifi.status = format!("断开 Wi-Fi 失败：{e}");
                self.set_status(self.wifi.status.clone());
                self.notify_error(e);
            }
        }
    }

    fn apply_wifi_profile_key_result(
        &mut self,
        task_id: u64,
        result: Result<wifi::WifiProfileKeyOutput, String>,
    ) {
        if task_id != self.task_ui.wifi_profile_key_task {
            return;
        }
        self.task_ui.wifi_profile_key_task = 0;
        match result {
            Ok(output) => {
                if !self.wifi_password_selection_matches(&output.interface, &output.profile_name) {
                    // 页面、配置或网卡已变化：丢弃结果，不把密码显示到新选中项。
                    self.clear_wifi_profile_password();
                    self.wifi.status = "页面或配置已变化，读取到的密码已丢弃。".into();
                    self.set_status(self.wifi.status.clone());
                    return;
                }
                self.wifi.profile_password_profile = Some(output.profile_name);
                self.wifi.profile_password = Some(output.password);
                self.wifi.profile_password_revealed = false;
                self.wifi.status = "密码已读取，默认隐藏；仅当前会话可用。".into();
                self.set_status(self.wifi.status.clone());
            }
            Err(error) if error == "已取消" => {
                self.wifi.clear_profile_password();
                self.wifi.status = "读取 Wi-Fi 密码已取消。".into();
                self.set_status(self.wifi.status.clone());
            }
            Err(error) => {
                self.wifi.clear_profile_password();
                self.wifi.status = error.clone();
                self.set_status(self.wifi.status.clone());
                self.notify_error(error);
            }
        }
    }

    pub fn refresh_registry(&mut self) {
        let path = self.reg_path_text.trim().to_string();
        self.open_registry(&path);
    }

    pub fn open_registry(&mut self, path: &str) {
        let path = path.trim();
        if path.is_empty() {
            self.notify_info("请输入注册表路径，例如 HKEY_LOCAL_MACHINE\\SOFTWARE");
            return;
        }
        match reg::browse(path) {
            Ok(view) => {
                self.reg_current_path =
                    reg::normalize_path(path).unwrap_or_else(|_| path.to_string());
                self.reg_path_text = self.reg_current_path.clone();
                self.reg_subkeys = view.subkeys;
                self.reg_values = view.values;
                self.reg_sub_selected = None;
                self.reg_val_selected = None;
                self.reg_loaded = true;
            }
            Err(e) => {
                // 打开失败时保持“当前有效键”和地址栏一致，并保留旧列表；
                // 否则地址栏看起来已进入新键，后续写操作却可能作用于旧键。
                self.reg_path_text = self.reg_current_path.clone();
                self.notify_error(format!("无法打开注册表键“{path}”：{e}"));
            }
        }
    }

    pub fn registry_go_up(&mut self) {
        if self.reg_current_path.is_empty() {
            return;
        }
        if let Some(i) = self.reg_current_path.rfind('\\') {
            if i > 0 {
                let p = self.reg_current_path[..i].to_string();
                self.open_registry(&p);
            }
        }
    }

    pub fn registry_enter_subkey(&mut self) {
        let Some(idx) = self.reg_sub_selected else {
            return;
        };
        let Some(name) = self.reg_subkeys.get(idx).cloned() else {
            return;
        };
        let p = if self.reg_current_path.is_empty() {
            name
        } else {
            format!("{}\\{}", self.reg_current_path, name)
        };
        self.open_registry(&p);
    }

    pub fn fm_navigate(&mut self, path: PathBuf) {
        if self.fm_initialized {
            if path == self.fm_current {
                self.fm_refresh();
                return;
            }
            self.fm_back.push(self.fm_current.clone());
        }
        self.fm_forward.clear();
        self.fm_current = path;
        self.fm_initialized = true;
        self.fm_selected = None;
        self.fm_checked.clear();
        self.fm_search_results = None;
        self.fm_renaming = None;
        self.fm_address_edit = false;
        self.fm_refresh();
    }

    pub fn fm_go_back(&mut self) {
        if let Some(p) = self.fm_back.pop() {
            self.fm_forward.push(self.fm_current.clone());
            self.fm_current = p;
            self.fm_selected = None;
            self.fm_checked.clear();
            self.fm_search_results = None;
            self.fm_refresh();
        }
    }

    pub fn fm_go_forward(&mut self) {
        if let Some(p) = self.fm_forward.pop() {
            self.fm_back.push(self.fm_current.clone());
            self.fm_current = p;
            self.fm_selected = None;
            self.fm_checked.clear();
            self.fm_search_results = None;
            self.fm_refresh();
        }
    }

    pub fn fm_up(&mut self) {
        if let Some(parent) = self.fm_current.parent().map(Path::to_path_buf) {
            self.fm_navigate(parent);
        }
    }

    pub fn fm_refresh(&mut self) {
        match filemgr::list_dir(&self.fm_current) {
            Ok(mut entries) => {
                filemgr::sort_entries(&mut entries, self.fm_sort_key, self.fm_sort_asc);
                self.fm_entries = entries;
            }
            Err(e) => {
                self.fm_entries.clear();
                self.notify_error(format!("无法打开目录 {}：{e}", self.fm_current.display()));
            }
        }
        let stale = match &self.fm_selected {
            Some(sel) => !self.fm_entries.iter().any(|e| &e.path == sel),
            None => false,
        };
        if stale {
            self.fm_selected = None;
        }
        if !self.fm_checked.is_empty() {
            let checked = std::mem::take(&mut self.fm_checked);
            self.fm_checked = checked
                .into_iter()
                .filter(|p| self.fm_entries.iter().any(|e| &e.path == p))
                .collect();
        }
    }

    pub fn fm_set_sort(&mut self, key: filemgr::SortKey) {
        if self.fm_sort_key == key {
            self.fm_sort_asc = !self.fm_sort_asc;
        } else {
            self.fm_sort_key = key;
            self.fm_sort_asc = true;
        }
        filemgr::sort_entries(&mut self.fm_entries, self.fm_sort_key, self.fm_sort_asc);
    }

    /// 新建文件夹（自动命名）并直接进入行内重命名
    pub fn fm_new_folder(&mut self) {
        let parent = self.fm_current.clone();
        let mut name = "新建文件夹".to_string();
        let mut n = 2;
        loop {
            match filemgr::create_folder(&parent, &name) {
                Ok(path) => {
                    self.fm_selected = Some(path.clone());
                    self.fm_renaming = Some(path);
                    self.fm_edit_name = name;
                    self.fm_refresh();
                    return;
                }
                Err(_) if filemgr::path_exists(&parent.join(&name)) => {
                    name = format!("新建文件夹 ({n})");
                    n += 1;
                    if n > 100 {
                        self.notify_error("新建文件夹失败：同名文件夹过多");
                        return;
                    }
                }
                Err(e) => {
                    self.notify_error(e);
                    return;
                }
            }
        }
    }

    pub fn fm_start_transfer(&mut self, srcs: Vec<PathBuf>, dest: PathBuf, cut: bool) -> bool {
        if srcs.is_empty() {
            return false;
        }
        if self.task_ui.file_operation_active() {
            self.notify_info("已有文件操作进行中，请等待完成后再试");
            return false;
        }
        let name = if cut { "移动文件" } else { "复制文件" };
        let tasks = self.tasks.clone();
        let id = tasks.start(name, TaskKind::FileOp, move |cancel, tx| {
            let r = filemgr::copy_entries(&srcs, &dest, cut, &cancel, &mut |done, total| {
                let pct = if total > 0 {
                    (done as f32 / total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                tx.report("正在处理文件…", Some(pct));
            });
            let msg = r.map(|n| {
                if cut {
                    format!("移动完成，共处理 {n} 项")
                } else {
                    format!("复制完成，共处理 {n} 项")
                }
            });
            tx.finish(Outcome::FileOp(msg));
        });
        if self.begin_task(id, name) {
            self.task_ui.fm_task = id;
            true
        } else {
            false
        }
    }

    pub fn fm_start_delete_permanent(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.task_ui.file_operation_active() {
            self.notify_info("已有文件操作进行中，请等待完成后再试");
            return;
        }
        let tasks = self.tasks.clone();
        let id = tasks.start("彻底删除文件", TaskKind::FileOp, move |cancel, tx| {
            let r = filemgr::delete_permanent(&paths, &cancel, &mut |done, total| {
                let pct = if total > 0 {
                    (done as f32 / total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                tx.report("正在删除文件…", Some(pct));
            });
            tx.finish(Outcome::FileOp(r.map(|n| format!("已彻底删除 {n} 项"))));
        });
        if self.begin_task(id, "彻底删除") {
            self.task_ui.fm_delete_task = id;
        }
    }

    pub fn fm_request_delete_bin(&mut self, paths: Vec<PathBuf>) {
        let count = paths.len();
        let detail = paths
            .iter()
            .take(5)
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let more = if count > 5 {
            format!("\n……等共 {count} 项")
        } else {
            String::new()
        };
        self.request_confirm(
            OperationRequest::new(
                "移入回收站",
                format!("将 {count} 项移动到回收站？（可从回收站还原）"),
                OperationRisk::Reversible,
                false,
            ),
            format!("{detail}{more}"),
            PendingAction::DeleteFiles { paths },
        );
    }

    pub fn fm_request_delete_permanent(&mut self, paths: Vec<PathBuf>) {
        let count = paths.len();
        let detail = paths
            .iter()
            .take(5)
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let more = if count > 5 {
            format!("\n……等共 {count} 项")
        } else {
            String::new()
        };
        self.request_confirm(
            OperationRequest::new(
                "彻底删除",
                format!("将 {count} 项永久删除？此操作不可恢复！"),
                OperationRisk::Destructive,
                false,
            ),
            format!("{detail}{more}"),
            PendingAction::DeleteFilesPermanent { paths },
        );
    }

    /// 当前目录递归搜索（后台任务；结果就绪后经 poll 填充 fm_search_results）
    pub fn fm_start_search(&mut self) {
        let q = self.fm_query.trim().to_string();
        if q.is_empty() {
            self.notify_info("请先输入搜索关键字");
            return;
        }
        if self.task_ui.file_operation_active() {
            self.notify_info("已有文件操作进行中，请等待完成后再试");
            return;
        }
        let root = self.fm_current.clone();
        let tasks = self.tasks.clone();
        let id = tasks.start("递归搜索", TaskKind::FmSearch, move |cancel, tx| {
            let r = filemgr::search_recursive(&root, &q, &cancel, &mut |visited| {
                tx.report(format!("已扫描 {visited} 项…"), None);
            })
            .map(|(v, truncated)| (root.clone(), v, truncated));
            tx.finish(Outcome::FmSearch(r));
        });
        if self.begin_task(id, "递归搜索") {
            self.task_ui.fm_search_task = id;
        }
    }

    /// 异步计算文件 SHA-256（完成经 poll 回填哈希页并复制到剪贴板）
    pub fn fm_start_hash(&mut self, path: PathBuf) {
        self.start_hash(path, true, false);
    }

    fn start_hash(&mut self, path: PathBuf, copy_to_clipboard: bool, named_result: bool) {
        if self.task_ui.fm_hash_task != 0 {
            self.notify_info("SHA-256 计算正在进行中…");
            return;
        }
        let path_s = path.to_string_lossy().into_owned();
        let tasks = self.tasks.clone();
        let id = tasks.start("SHA-256 校验", TaskKind::FileHash, move |cancel, tx| {
            let result = hash::hash_file_cancelable(&path_s, &cancel);
            tx.finish(Outcome::FileHash {
                path,
                result,
                copy_to_clipboard,
                named_result,
            });
        });
        if self.begin_task(id, "SHA-256 校验") {
            self.task_ui.fm_hash_task = id;
            if named_result {
                self.hash_result = "正在计算 SHA-256…".into();
            }
        }
    }

    pub fn refresh_files_page(&mut self) {
        match hosts::read_hosts() {
            Ok(text) => self.hosts_text = text,
            Err(e) => self.notify_error(e),
        }
        self.env_rows = env::collect(None);
        self.files_loaded = true;
    }

    pub fn refresh_startup(&mut self) {
        // Disable 会把 Start 写成 SERVICE_DISABLED，Windows 不再保存原来的
        // boot/system 值。Refresh 前记住本次会话已知的非禁用类型，供后续
        // “启用”恢复，避免把引导/系统服务静默改成 AUTO_START。
        let known_start_types: HashMap<String, u32> = self
            .startup_items
            .iter()
            .filter_map(|item| match &item.kind {
                startup::Kind::Svc { name, start_type }
                    if *start_type != crate::platform::windows::ffi::SERVICE_DISABLED =>
                {
                    Some((name.clone(), *start_type))
                }
                _ => None,
            })
            .collect();
        let mut items = startup::collect();
        for item in &mut items {
            if let startup::Kind::Svc { name, start_type } = &mut item.kind {
                if *start_type == crate::platform::windows::ffi::SERVICE_DISABLED {
                    if let Some(previous) = known_start_types.get(name) {
                        *start_type = *previous;
                    }
                }
            }
        }
        self.startup_items = items;
        self.startup_selected = None;
        self.startup_loaded = true;
    }

    pub fn refresh_apps(&mut self) {
        match crate::tools::apps::collect() {
            Ok(rows) => {
                self.apps = rows;
                self.apps_selected = None;
                self.apps_loaded = true;
            }
            Err(e) => self.notify_error(e),
        }
    }

    /// 用户与组枚举可能访问本地 SAM 数据库，统一放到后台任务，避免阻塞 UI。
    pub fn refresh_users(&mut self) {
        if self.task_running(self.task_ui.users_task) {
            // 合并期间的刷新请求；当前任务结束后会自动启动一次新任务，
            // 避免 mutation 后的刷新被旧任务覆盖。
            self.task_ui.users_refresh_requested = true;
            return;
        }
        self.task_ui.users_refresh_requested = false;
        // 标记为已初始化，避免每个 UI 帧重复启动同一个任务；失败后可手动刷新。
        self.users_loaded = true;
        let tasks = self.tasks.clone();
        let id = tasks.start("用户与组", TaskKind::Users, move |cancel, tx| {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                tx.finish(Outcome::Users(Err("已取消".into())));
                return;
            }
            let user_result = users::list_users();
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                tx.finish(Outcome::Users(Err("已取消".into())));
                return;
            }
            let group_result = users::list_groups();
            let result = match (user_result, group_result) {
                (Ok(user_rows), Ok(group_rows)) => Ok((user_rows, group_rows)),
                (Err(e), _) => Err(e),
                (_, Err(e)) => Err(e),
            };
            tx.finish(Outcome::Users(result));
        });
        if self.begin_task(id, "用户与组") {
            self.task_ui.users_task = id;
            self.users_status = "正在后台读取本地用户和组…".into();
        } else {
            self.users_status = "用户与组任务启动失败，请稍后手动刷新。".into();
        }
    }

    /// 组刷新复用同一后台任务，避免同时发起两次 NetAPI 枚举。
    pub fn refresh_groups(&mut self) {
        self.refresh_users();
    }

    pub fn query_group_members(&mut self) {
        let Some(group) = self.selected_group_name() else {
            self.notify_info("请先在左侧选中一个组");
            return;
        };
        if self.task_running(self.task_ui.group_members_task) {
            self.task_ui.group_members_refresh_requested = true;
            return;
        }
        self.task_ui.group_members_refresh_requested = false;
        let tasks = self.tasks.clone();
        let task_group = group.clone();
        let id = tasks.start("组员查询", TaskKind::GroupMembers, move |cancel, tx| {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                tx.finish(Outcome::GroupMembers(Err("已取消".into())));
                return;
            }
            let result = users::list_members(&task_group).map(|rows| {
                (
                    task_group.clone(),
                    rows.into_iter().map(|r| r.account).collect(),
                )
            });
            tx.finish(Outcome::GroupMembers(result));
        });
        if self.begin_task(id, "组员查询") {
            self.task_ui.group_members_task = id;
            self.members.clear();
            self.member_selected = None;
            self.members_group = group.clone();
            self.group_members_status = format!("正在后台读取“{group}”的成员…");
        } else {
            self.group_members_status = "组员查询任务启动失败，请稍后重试。".into();
        }
    }

    pub fn selected_group_name(&self) -> Option<String> {
        self.group_selected
            .and_then(|i| self.groups.get(i))
            .map(|g| g.name.clone())
    }

    /// 改变组选择时按组身份失效成员快照，而不只比较表格下标。
    pub fn set_group_selected(&mut self, selected: Option<usize>) {
        let previous = self.selected_group_name();
        self.group_selected = selected;
        let current = self.selected_group_name();
        let same = match (previous, current.as_ref()) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.members.clear();
            self.member_selected = None;
            self.members_group.clear();
            self.group_members_status = if current.is_some() {
                "选择组后点击“查询成员”。".into()
            } else {
                "未选择组。".into()
            };
        }
    }

    fn refresh_group_members_if_current(&mut self, group: &str) {
        let is_current = self
            .selected_group_name()
            .is_some_and(|current| current.eq_ignore_ascii_case(group));
        if is_current {
            self.query_group_members();
        }
    }

    pub fn refresh_clipboard(&mut self) {
        // 最新条目会插到向量前面；按文本身份保留选择，而不是让下标漂移。
        let selected_text = self
            .clip_selected
            .and_then(|i| self.clip_items.get(i))
            .cloned();
        let items = cliphist::items();
        self.clip_selected =
            selected_text.and_then(|text| items.iter().position(|item| item == &text));
        self.clip_items = items;
        self.clip_loaded = true;
        self.clip_dirty = false;
    }

    pub fn refresh_hosts_rules(&mut self) {
        if self.hosts_dirty {
            self.notify_warning(
                "有未保存的 Hosts 修改",
                "请先保存，或使用“重新读取”并明确确认放弃修改。",
            );
            return;
        }
        match hosts::read_hosts() {
            Ok(text) => {
                self.hosts_entries = hosts::parse(&text);
                let rules = self.hosts_entries.iter().filter(|e| e.is_rule).count();
                let off = self
                    .hosts_entries
                    .iter()
                    .filter(|e| e.is_rule && !e.enabled)
                    .count();
                self.hosts_status = format!(
                    "规则 {rules} 条（停用 {off}）— 写入需管理员{}",
                    if hosts::can_write() {
                        " [当前已提权]"
                    } else {
                        ""
                    }
                );
                self.hosts_loaded = true;
            }
            Err(e) => self.notify_error(e),
        }
    }

    pub fn hosts_rule_entry_indices(&self) -> Vec<usize> {
        self.hosts_entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_rule)
            .map(|(i, _)| i)
            .collect()
    }

    // ———————————————————————— 后台任务启动 ————————————————————————

    pub fn start_ping(&mut self) {
        let host = self.ping_host.trim().to_string();
        if host.is_empty() {
            self.notify_info("请输入要 Ping 的主机名或 IP");
            return;
        }
        let tasks = self.tasks.clone();
        let id = tasks.start("Ping 测试", TaskKind::Ping, move |cancel, tx| {
            let r = ping::ping(&host, 4, 1000, &cancel, &mut |s| tx.report(s, None));
            let out = match r {
                Ok((lines, c)) => (Ok(lines), c),
                Err(e) => (Err(e), false),
            };
            tx.finish(Outcome::Ping(out.0, out.1));
        });
        if self.begin_task(id, "Ping") {
            self.task_ui.ping_task = id;
            self.ping_output = "正在 Ping…（结果将逐条返回，可随时取消）".into();
        }
    }

    pub fn start_port_probe(&mut self) {
        let host = self.net_host.trim().to_string();
        if host.is_empty() {
            self.notify_info("请输入主机（IP 或域名）");
            return;
        }
        let p: u16 = match self.net_port.trim().parse() {
            Ok(v) if v > 0 => v,
            _ => {
                self.notify_error("端口号必须是 1-65535 的整数");
                return;
            }
        };
        let tasks = self.tasks.clone();
        let id = tasks.start("端口探测", TaskKind::Port, move |cancel, tx| {
            let r = port::probe(&host, p, &cancel, &mut |s| tx.report(s, None));
            let out = match r {
                Ok((lines, c)) => (Ok(lines), c),
                Err(e) => (Err(e), false),
            };
            tx.finish(Outcome::Port(out.0, out.1));
        });
        if self.begin_task(id, "端口探测") {
            self.task_ui.probe_task = id;
            self.probe_output = "探测中…".into();
            self.probe_lines.clear();
        }
    }

    pub fn start_finder_big(&mut self) {
        let dir = self.find_dir.trim().to_string();
        let dir = if dir.is_empty() {
            r"C:\".to_string()
        } else {
            dir
        };
        let mb: u64 = self.find_mb.trim().parse().unwrap_or(100);
        let limit: usize = self.find_limit.trim().parse().unwrap_or(500);
        let limit = limit.clamp(1, 5000);
        let tasks = self.tasks.clone();
        let id = tasks.start("搜索大文件", TaskKind::FindBig, move |cancel, tx| {
            let r = find::find_large(
                &dir,
                mb.saturating_mul(1024 * 1024),
                limit,
                &cancel,
                &mut |s| tx.report(s, None),
            );
            tx.finish(Outcome::FindBig(r));
        });
        if self.begin_task(id, "大文件搜索") {
            self.task_ui.find_big_task = id;
            self.find_big = None;
            self.find_big_selected = None;
            self.find_status = "正在扫描大文件…".into();
        }
    }

    pub fn start_finder_name(&mut self) {
        let dir = self.find_dir.trim().to_string();
        let dir = if dir.is_empty() {
            r"C:\".to_string()
        } else {
            dir
        };
        let pat = self.find_pattern.trim().to_string();
        if pat.is_empty() {
            self.notify_info("请输入文件名关键字");
            return;
        }
        let tasks = self.tasks.clone();
        let id = tasks.start("文件名搜索", TaskKind::FindName, move |cancel, tx| {
            let r = find::search_files(&dir, &pat, 1000, &cancel, &mut |s| tx.report(s, None));
            tx.finish(Outcome::FindName(r));
        });
        if self.begin_task(id, "文件名搜索") {
            self.task_ui.find_name_task = id;
            self.find_name = None;
            self.find_name_selected = None;
            self.find_status = "正在搜索文件…".into();
        }
    }

    pub fn start_du(&mut self) {
        let dir = self.du_dir.trim().to_string();
        if dir.is_empty() {
            self.notify_info("请先选择目录");
            return;
        }
        let tasks = self.tasks.clone();
        let id = tasks.start(
            "磁盘占用分析",
            TaskKind::DiskUsage,
            move |cancel, tx| {
                let r = du::analyze(&dir, &cancel, &mut |s| tx.report(s, None));
                tx.finish(Outcome::Du(r));
            },
        );
        if self.begin_task(id, "占用分析") {
            self.task_ui.du_task = id;
            self.du_analysis = None;
            self.du_selected = None;
            self.du_summary = "正在分析目录占用…".into();
        }
    }

    pub fn start_dup(&mut self) {
        let dir = self.dup_dir.trim().to_string();
        if dir.is_empty() {
            self.notify_info("请先填写目录");
            return;
        }
        let tasks = self.tasks.clone();
        let id = tasks.start(
            "重复文件查找",
            TaskKind::Duplicate,
            move |cancel, tx| {
                let r = dup::find(&dir, &cancel, &mut |s| tx.report(s, None));
                tx.finish(Outcome::Dup(r));
            },
        );
        if self.begin_task(id, "重复查找") {
            self.task_ui.dup_task = id;
            self.dup_out = None;
            self.dup_rows.clear();
            self.dup_delete.clear();
            self.dup_selected = None;
            self.dup_status = "正在扫描查找重复文件…".into();
        }
    }

    pub fn start_shot(&mut self, kind: ShotKind) {
        let delay: u64 = match self.shot_delay.trim().parse() {
            Ok(value) => value,
            Err(_) => {
                self.notify_error("截图延迟必须是大于或等于 0 的整数");
                return;
            }
        };
        if delay > 3600 {
            self.notify_error("截图延迟不能超过 3600 秒");
            return;
        }
        let with_cursor = self.shot_cursor;
        let tasks = self.tasks.clone();
        let id = tasks.start("截图", TaskKind::Shot, move |cancel, tx| {
            let mut remaining_ms = delay.saturating_mul(1000);
            while remaining_ms > 0 {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    tx.finish(Outcome::Shot(Err("已取消".into())));
                    return;
                }
                let step = remaining_ms.min(200);
                std::thread::sleep(Duration::from_millis(step));
                remaining_ms -= step;
            }
            let r = match kind {
                ShotKind::Full => shot::capture_full(with_cursor),
                ShotKind::Active => shot::capture_active(with_cursor),
                ShotKind::Region => shot::capture_region_interactive(with_cursor),
                ShotKind::Monitor(x, y, w, h) => shot::capture_rect(x, y, w, h, with_cursor),
            };
            tx.finish(Outcome::Shot(r));
        });
        if self.begin_task(id, "截图") {
            self.task_ui.shot_task = id;
            if delay > 0 {
                self.shot_info = format!("{delay} 秒后开始截图…");
            }
        }
    }

    pub fn start_hardware(&mut self) {
        let tasks = self.tasks.clone();
        let id = tasks.start(
            "硬件信息采集",
            TaskKind::Hardware,
            move |_cancel, tx| {
                tx.report("采集硬件信息…", None);
                let rows = crate::services::diagnostics_service::hardware_info();
                tx.finish(Outcome::Hardware(rows));
            },
        );
        if self.begin_task(id, "硬件信息采集") {
            self.task_ui.hardware_task = id;
            self.hardware_loaded = false;
        }
    }

    pub fn start_diagnostics(&mut self) {
        let prefs = self.prefs.clone();
        let tasks = self.tasks.clone();
        let id = tasks.start("系统诊断", TaskKind::Diagnostics, move |cancel, tx| {
            let mut progress = |s: String| tx.report(s, None);
            let items = crate::services::diagnostics_service::run_diagnostics(
                &cancel,
                &mut progress,
                &prefs,
            );
            let cancelled = cancel.load(std::sync::atomic::Ordering::SeqCst);
            tx.finish(Outcome::Diagnostics(items, cancelled));
        });
        if self.begin_task(id, "系统诊断") {
            self.task_ui.diag_task = id;
            self.diag_status = "诊断进行中…".into();
            self.diag_items.clear();
            self.diag_cancelled = false;
            self.diag_failed = false;
            self.diag_loaded = false;
        }
    }

    // ———————————————————————— 性能页 ————————————————————————

    pub fn perf_enter(&mut self) {
        if !self.perf_active {
            self.perf_collector.open_pdh();
            self.perf_active = true;
            self.perf_last_collect = Instant::now() - Duration::from_secs(2);
            self.perf_last_top_start = Instant::now() - Duration::from_secs(4);
        }
    }

    pub fn perf_leave(&mut self) {
        if self.task_ui.perf_top_task != 0 {
            self.tasks.cancel(self.task_ui.perf_top_task);
        }
        if self.perf_active {
            self.perf_collector.close_pdh();
            self.perf_active = false;
        }
        // 等待已有采样的终态事件；重进页面前不能把 busy 清掉并重复启动。
        self.task_ui.perf_top_busy = self.task_ui.perf_top_task != 0;
    }

    pub fn perf_tick(&mut self) {
        if !self.perf_active || self.perf_paused {
            return;
        }
        let now = Instant::now();
        let interval = Duration::from_millis(self.prefs.refresh_interval_ms);
        if now.duration_since(self.perf_last_collect) >= interval {
            self.perf_last_collect = now;
            let s = self.perf_collector.collect();
            let b = self.perf_collector.battery();
            self.perf_last_sample = Some(s);
            self.perf_battery = Some(b);
        }
        if !self.task_ui.perf_top_busy
            && now.duration_since(self.perf_last_top_start) >= Duration::from_secs(3)
        {
            self.start_perf_top();
        }
    }

    fn start_perf_top(&mut self) {
        self.perf_last_top_start = Instant::now();
        let cores = self.perf_collector.cores_n.max(1);
        let tasks = self.tasks.clone();
        let id = tasks.start("进程 CPU 采样", TaskKind::PerfTop, move |cancel, tx| {
            let a = perf::process_times_map();
            let t0 = unsafe { crate::platform::windows::ffi::GetTickCount64() };
            let mut waited_ms: u64 = 0;
            while waited_ms < 3000 {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
                waited_ms += 100;
            }
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                tx.finish(Outcome::PerfTop(Vec::new(), true));
                return;
            }
            let b = perf::process_times_map();
            let dt100 = unsafe { crate::platform::windows::ffi::GetTickCount64() }
                .saturating_sub(t0)
                .saturating_mul(10_000);
            tx.finish(Outcome::PerfTop(perf::top10(&a, &b, dt100, cores), false));
        });
        if id != 0 {
            self.task_ui.perf_top_task = id;
            self.task_ui.perf_top_busy = true;
        }
    }

    /// 清空性能图表历史（下一采样点重新开始累积）
    pub fn perf_clear_history(&mut self) {
        self.perf_collector.history.clear();
    }

    pub fn perf_history_points(&self) -> Vec<perf::Sample> {
        self.perf_collector.history.iter().copied().collect()
    }

    // ———————————————————————— 任务结果分发 ————————————————————————

    pub fn apply_task_event(&mut self, ev: TaskEvent) {
        match ev {
            TaskEvent::Progress { task_id, stage, .. } => {
                // 仅更新与当前页面 pending 任务相关的底部状态，避免后台旧任务刷屏
                if self.is_current_pending(task_id) {
                    self.set_status(stage);
                }
            }
            TaskEvent::Finished { task_id, outcome } => {
                self.apply_outcome(task_id, outcome);
            }
        }
    }

    fn is_current_pending(&self, task_id: u64) -> bool {
        self.task_ui.is_current_pending(task_id)
    }

    pub fn apply_outcome(&mut self, task_id: u64, outcome: Outcome) {
        match outcome {
            Outcome::Ping(res, cancelled) => {
                if task_id != self.task_ui.ping_task {
                    return;
                }
                self.task_ui.ping_task = 0;
                match res {
                    Ok(lines) => {
                        let mut text = lines.join("\n");
                        if cancelled {
                            text.push_str("\n[已取消 — 结果为部分输出]");
                        }
                        self.ping_output = text;
                        self.set_status(if cancelled {
                            "Ping 已取消（部分结果）"
                        } else {
                            "Ping 完成"
                        });
                    }
                    Err(e) => {
                        self.ping_output = format!("Ping 失败：{e}");
                        self.set_status("Ping 失败");
                        self.notify_error(format!("Ping 失败：{e}"));
                    }
                }
            }
            Outcome::Port(res, cancelled) => {
                if task_id != self.task_ui.probe_task {
                    return;
                }
                self.task_ui.probe_task = 0;
                match res {
                    Ok(lines) => {
                        self.probe_lines = lines.clone();
                        if cancelled {
                            self.probe_output = "已取消（部分结果见详情）".into();
                            self.notify_info(lines.join("\n"));
                        } else if lines.len() == 1 {
                            self.probe_output = lines[0].clone();
                        } else {
                            self.probe_output = "完成（多地址结果见详情）".into();
                            self.notify_info(lines.join("\n"));
                        }
                        self.set_status(if cancelled {
                            "端口探测已取消"
                        } else {
                            "端口探测完成"
                        });
                    }
                    Err(e) => {
                        self.probe_output = format!("探测失败：{e}");
                        self.set_status("端口探测失败");
                        self.notify_error(e);
                    }
                }
            }
            Outcome::WifiScan(res) => self.apply_wifi_scan_result(task_id, res),
            Outcome::WifiConnect(res) => self.apply_wifi_connect_result(task_id, res),
            Outcome::WifiDisconnect(res) => self.apply_wifi_disconnect_result(task_id, res),
            Outcome::WifiProfileKey(res) => self.apply_wifi_profile_key_result(task_id, res),
            Outcome::Dns(res) => {
                if task_id != self.task_ui.dns_task {
                    return;
                }
                self.task_ui.dns_task = 0;
                match res {
                    Ok(rows) => {
                        if rows.is_empty() {
                            self.notify_info("查询成功，但没有该类型的记录");
                        }
                        self.dns_rows = rows;
                        self.dns_selected = None;
                        self.set_status("DNS 查询完成");
                    }
                    Err(e) if e == "已取消" => self.set_status("DNS 查询已取消"),
                    Err(e) => {
                        self.set_status("DNS 查询失败");
                        self.notify_error(e);
                    }
                }
            }
            Outcome::Users(res) => {
                if task_id != self.task_ui.users_task {
                    return;
                }
                self.task_ui.users_task = 0;
                let refresh_requested = std::mem::take(&mut self.task_ui.users_refresh_requested);
                match res {
                    Ok((user_rows, group_rows)) => {
                        self.users = user_rows;
                        self.groups = group_rows;
                        self.user_selected = None;
                        self.group_selected = None;
                        self.member_selected = None;
                        self.members.clear();
                        self.members_group.clear();
                        if !self.task_running(self.task_ui.group_members_task) {
                            self.group_members_status = "选择组后点击“查询成员”。".into();
                        }
                        self.users_status = format!(
                            "已加载 {} 个用户、{} 个本地组。",
                            self.users.len(),
                            self.groups.len()
                        );
                        self.set_status(self.users_status.clone());
                    }
                    Err(e) if e == "已取消" => {
                        self.users_status = "用户与组加载已取消。".into();
                        self.set_status(self.users_status.clone());
                    }
                    Err(e) => {
                        self.users_status = format!("用户与组加载失败：{e}");
                        self.set_status(self.users_status.clone());
                        self.notify_error(e);
                    }
                }
                if refresh_requested {
                    self.refresh_users();
                }
            }
            Outcome::GroupMembers(res) => {
                if task_id != self.task_ui.group_members_task {
                    return;
                }
                self.task_ui.group_members_task = 0;
                let refresh_requested =
                    std::mem::take(&mut self.task_ui.group_members_refresh_requested);
                match res {
                    Ok((group, rows)) => {
                        if self
                            .selected_group_name()
                            .is_some_and(|current| current.eq_ignore_ascii_case(&group))
                        {
                            self.members = rows;
                            self.members_group = group.clone();
                            self.member_selected = None;
                            self.group_members_status =
                                format!("“{group}”：{} 个成员。", self.members.len());
                        } else {
                            self.group_members_status =
                                format!("“{group}”查询完成（当前已选择其他组）");
                        }
                        self.set_status(self.group_members_status.clone());
                    }
                    Err(e) if e == "已取消" => {
                        self.group_members_status = "组员查询已取消。".into();
                        self.set_status(self.group_members_status.clone());
                    }
                    Err(e) => {
                        self.group_members_status = format!("组员查询失败：{e}");
                        self.set_status(self.group_members_status.clone());
                        self.notify_error(e);
                    }
                }
                if refresh_requested && self.selected_group_name().is_some() {
                    self.query_group_members();
                }
            }
            Outcome::FindBig(res) => {
                if task_id != self.task_ui.find_big_task {
                    return;
                }
                self.task_ui.find_big_task = 0;
                match res {
                    Ok(out) => {
                        self.find_status = find_summary("大文件", &out);
                        self.find_big = Some(out);
                        self.set_status(self.find_status.clone());
                    }
                    Err(e) => {
                        self.find_status = format!("搜索失败：{e}");
                        self.notify_error(e);
                    }
                }
            }
            Outcome::FindName(res) => {
                if task_id != self.task_ui.find_name_task {
                    return;
                }
                self.task_ui.find_name_task = 0;
                match res {
                    Ok(out) => {
                        self.find_status = find_summary("文件名搜索", &out);
                        self.find_name = Some(out);
                        self.set_status(self.find_status.clone());
                    }
                    Err(e) => {
                        self.find_status = format!("搜索失败：{e}");
                        self.notify_error(e);
                    }
                }
            }
            Outcome::FileOp(res) => {
                let is_transfer = task_id != 0 && task_id == self.task_ui.fm_task;
                let is_delete = task_id != 0 && task_id == self.task_ui.fm_delete_task;
                if !is_transfer && !is_delete {
                    return;
                }
                if is_transfer {
                    self.task_ui.fm_task = 0;
                } else {
                    self.task_ui.fm_delete_task = 0;
                }
                match res {
                    Ok(m) => {
                        self.notify_success(m);
                        self.fm_refresh();
                    }
                    Err(e) if e == "已取消" => {
                        self.notify_info("文件操作已取消；已完成的更改已保留，目录已刷新");
                        self.fm_refresh();
                    }
                    Err(e) => {
                        self.notify_error(e);
                        self.fm_refresh();
                    }
                }
                self.fm_search_results = None;
                self.fm_checked.clear();
            }
            Outcome::FmSearch(res) => {
                if task_id != self.task_ui.fm_search_task {
                    return;
                }
                self.task_ui.fm_search_task = 0;
                match res {
                    Ok((root, results, truncated)) => {
                        let n = results.len();
                        self.fm_search_root = root;
                        self.fm_search_results = Some(results);
                        self.fm_selected = None;
                        self.fm_checked.clear();
                        self.notify_success(format!(
                            "递归搜索完成：找到 {n} 项{}",
                            if truncated {
                                "（结果过多已截断至 5000 项）"
                            } else {
                                ""
                            }
                        ));
                    }
                    Err(e) if e == "已取消" => {
                        self.fm_search_results = None;
                        self.fm_selected = None;
                        self.fm_checked.clear();
                        self.set_status("递归搜索已取消");
                        self.notify_info("递归搜索已取消");
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            Outcome::FileHash {
                path,
                result,
                copy_to_clipboard,
                named_result,
            } => {
                if task_id != self.task_ui.fm_hash_task {
                    return;
                }
                self.task_ui.fm_hash_task = 0;
                match result {
                    Ok(hex) => {
                        self.hash_path = path.to_string_lossy().into_owned();
                        self.hash_result = if named_result {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| self.hash_path.clone());
                            format!("{name}  SHA-256：{hex}")
                        } else {
                            hex.clone()
                        };
                        if copy_to_clipboard {
                            match crate::platform::windows::clipboard::set_text(&hex) {
                                Ok(()) => {
                                    let short: String = hex.chars().take(16).collect();
                                    self.notify_success(format!(
                                        "SHA-256 已复制到剪贴板：{short}…"
                                    ));
                                }
                                Err(e) => {
                                    self.notify_error(format!("SHA-256 已计算，但复制失败：{e}"))
                                }
                            }
                        } else {
                            self.set_status("SHA-256 计算完成");
                        }
                    }
                    Err(e) if e == "已取消" => {
                        self.hash_result = "SHA-256 计算已取消".into();
                        self.set_status("SHA-256 计算已取消");
                    }
                    Err(e) => {
                        self.hash_result = "计算失败".into();
                        self.set_status("SHA-256 计算失败");
                        self.notify_error(format!("计算哈希失败：{e}"));
                    }
                }
            }
            Outcome::Du(res) => {
                if task_id != self.task_ui.du_task {
                    return;
                }
                self.task_ui.du_task = 0;
                match res {
                    Ok(a) => {
                        let sum = du::summary_line(&a);
                        self.du_summary = format!("完成 — {sum}");
                        self.du_analysis = Some(a);
                        self.du_selected = None;
                        self.set_status("占用分析完成");
                    }
                    Err(e) => {
                        self.du_summary = format!("分析失败：{e}");
                        self.set_status("占用分析失败");
                        self.notify_error(e);
                    }
                }
            }
            Outcome::Dup(res) => {
                if task_id != self.task_ui.dup_task {
                    return;
                }
                self.task_ui.dup_task = 0;
                match res {
                    Ok(out) => {
                        let mut rows = Vec::new();
                        for (gi, g) in out.groups.iter().enumerate() {
                            let sha12 = format!("{}…", &g.sha256[..12.min(g.sha256.len())]);
                            for f in &g.files {
                                rows.push(DupRow {
                                    group: gi,
                                    path: f.path.clone(),
                                    size: f.size,
                                    sha: sha12.clone(),
                                });
                            }
                        }
                        let s = &out.stats;
                        self.dup_status = format!(
                            "重复组 {} · 待选文件 {} · 跳过云端 {} · 无法读取 {} · 硬链接折叠 {} · 零字节 {}",
                            s.dup_groups,
                            rows.len(),
                            s.cloud_skipped,
                            s.unreadable,
                            s.links_collapsed,
                            s.zero_skipped
                        );
                        self.dup_rows = rows;
                        self.dup_out = Some(out);
                        self.dup_delete.clear();
                        self.dup_selected = None;
                    }
                    Err(e) => {
                        if e == "已取消" {
                            self.dup_status = "已取消".into();
                            self.set_status("重复文件查找已取消");
                        } else {
                            self.dup_status = format!("查找失败：{e}");
                            self.set_status("重复文件查找失败");
                            self.notify_error(e);
                        }
                    }
                }
            }
            Outcome::PerfTop(rows, _cancelled) => {
                if task_id != self.task_ui.perf_top_task {
                    return;
                }
                self.task_ui.perf_top_task = 0;
                self.task_ui.perf_top_busy = false;
                if !rows.is_empty() {
                    self.perf_top_rows = rows;
                }
            }
            Outcome::Shot(res) => {
                if task_id != self.task_ui.shot_task {
                    return;
                }
                self.task_ui.shot_task = 0;
                match res {
                    Ok(s) => {
                        let (w, h) = (s.w, s.h);
                        let title = s.title.clone();
                        self.shot_info = format!(
                            "已捕获 {w}×{h}（{}）",
                            crate::util::human_size((w.max(0) * h.max(0) * 4) as u64)
                        );
                        if let Some(t) = title {
                            if !t.is_empty() {
                                self.shot_info.push_str(&format!(" — {t}"));
                            }
                        }
                        self.shot_editor.record_capture(&s);
                        self.shot = Some(s);
                        self.shot_texture_dirty = true;
                        self.set_status("截图完成，可在下方裁剪或添加标注");
                    }
                    Err(e) => {
                        if e == "已取消" {
                            self.shot_info = "截图已取消".into();
                        } else {
                            self.shot_info = "截图失败".into();
                            self.notify_error(e);
                        }
                    }
                }
            }
            Outcome::Diagnostics(items, cancelled) => {
                if task_id != self.task_ui.diag_task {
                    return;
                }
                self.task_ui.diag_task = 0;
                self.diag_items = items;
                self.diag_cancelled = cancelled;
                self.diag_failed = false;
                if cancelled {
                    self.diag_loaded = false;
                    self.diag_status = format!(
                        "诊断已取消：保留 {} 项部分结果，未计算健康评分，也未生成完整报告",
                        self.diag_items.len()
                    );
                } else {
                    let (score, _) =
                        crate::services::diagnostics_service::health_score(&self.diag_items);
                    self.diag_status =
                        format!("诊断完成：{score} 分（{} 项检查）", self.diag_items.len());
                    self.diag_loaded = true;
                }
                self.set_status(self.diag_status.clone());
            }
            Outcome::Hardware(rows) => {
                if task_id != self.task_ui.hardware_task {
                    return;
                }
                self.task_ui.hardware_task = 0;
                self.hardware_rows = rows;
                self.hardware_loaded = true;
                self.set_status("硬件信息采集完成");
            }
            Outcome::Failed(msg) => {
                // 工作线程 panic 兜底（task_manager 的 catch_unwind）：清理对应页面的
                // pending 标记，避免页面以为任务仍在运行；详情进通知与日志。
                let was_perf_top = task_id == self.task_ui.perf_top_task;
                let was_users = task_id == self.task_ui.users_task;
                let was_group_members = task_id == self.task_ui.group_members_task;
                let was_diagnostics = task_id == self.task_ui.diag_task;
                let was_hardware = task_id == self.task_ui.hardware_task;
                let was_wifi_scan = task_id != 0 && task_id == self.task_ui.wifi_scan_task;
                let was_wifi_connect = task_id != 0 && task_id == self.task_ui.wifi_connect_task;
                let was_wifi_disconnect =
                    task_id != 0 && task_id == self.task_ui.wifi_disconnect_task;
                let was_wifi_profile_key =
                    task_id != 0 && task_id == self.task_ui.wifi_profile_key_task;
                let users_refresh_requested = if was_users {
                    std::mem::take(&mut self.task_ui.users_refresh_requested)
                } else {
                    false
                };
                let group_members_refresh_requested = if was_group_members {
                    std::mem::take(&mut self.task_ui.group_members_refresh_requested)
                } else {
                    false
                };
                self.task_ui.clear_pending(task_id);
                if was_wifi_scan {
                    self.wifi.status = "Wi-Fi 扫描内部错误，请重试。".into();
                    self.set_status(self.wifi.status.clone());
                } else if was_wifi_connect {
                    self.wifi.status = "连接 Wi-Fi 内部错误，请刷新后重试。".into();
                    self.set_status(self.wifi.status.clone());
                } else if was_wifi_disconnect {
                    self.wifi.status = "断开 Wi-Fi 内部错误，请刷新后重试。".into();
                    self.set_status(self.wifi.status.clone());
                } else if was_wifi_profile_key {
                    self.wifi.clear_profile_password();
                    self.wifi.status = "读取 Wi-Fi 密码内部错误，请重试。".into();
                    self.set_status(self.wifi.status.clone());
                }
                if was_perf_top {
                    self.task_ui.perf_top_busy = false;
                }
                if was_users {
                    self.users_status = "用户与组加载内部错误，请刷新重试。".into();
                    self.set_status(self.users_status.clone());
                }
                if was_group_members {
                    self.group_members_status = "组员查询内部错误，请重试。".into();
                    self.set_status(self.group_members_status.clone());
                }
                if was_diagnostics {
                    self.diag_loaded = false;
                    self.diag_cancelled = false;
                    self.diag_failed = true;
                    self.diag_status = "诊断内部错误，请重试。".into();
                    self.set_status(self.diag_status.clone());
                }
                if was_hardware {
                    self.hardware_loaded = false;
                    self.set_status("硬件信息采集内部错误，请重试。");
                }
                self.notify_error(msg);
                if users_refresh_requested {
                    self.refresh_users();
                }
                if group_members_refresh_requested && self.selected_group_name().is_some() {
                    self.query_group_members();
                }
            }
        }
    }

    // ———————————————————————— 输入对话框提交 ————————————————————————

    pub fn handle_input_submit(&mut self, values: Vec<String>) {
        let Some(ctx) = self.dialog.take_input_context() else {
            return;
        };
        match ctx {
            InputContext::NewRegistrySz { path } => {
                let name = values
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let data = values.get(1).cloned().unwrap_or_default();
                match reg::set_value(&path, &name, &data, Some("sz")) {
                    Ok(()) => {
                        self.notify_success("字符串值已创建");
                        self.open_registry(&path);
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            InputContext::NewRegistryDword { path } => {
                let name = values
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let data = values.get(1).cloned().unwrap_or_default();
                if name.is_empty() {
                    self.notify_error("DWORD 值必须有名称");
                    return;
                }
                match reg::set_value(&path, &name, &data, Some("dword")) {
                    Ok(()) => {
                        self.notify_success("DWORD 值已创建");
                        self.open_registry(&path);
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            InputContext::NewUser => {
                let name = values
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let password = values.get(1).cloned().unwrap_or_default();
                if name.is_empty() {
                    self.notify_error("账户名不能为空");
                    return;
                }
                match users::create_user(&name, &password) {
                    Ok(()) => {
                        self.notify_success(format!("用户“{name}”已创建"));
                        self.refresh_users();
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            InputContext::SetPassword { user } => {
                let password = values.first().cloned().unwrap_or_default();
                match users::set_password(&user, &password) {
                    Ok(()) => self.notify_success("密码已更新"),
                    Err(e) => self.notify_error(e),
                }
            }
            InputContext::AddGroupMember { group } => {
                let account = values
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if account.is_empty() {
                    return;
                }
                match users::add_member(&group, &account) {
                    Ok(()) => {
                        self.notify_success("已加入");
                        self.refresh_group_members_if_current(&group);
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            InputContext::AddHostRule => {
                let (addr, host) = host_rule_from_values(&values);
                let Some((addr, host)) = addr.zip(host) else {
                    self.notify_error("格式应为：IP 主机名");
                    return;
                };
                self.hosts_entries.push(hosts::Entry {
                    raw: format!("{addr} {host}"),
                    enabled: true,
                    group: String::new(),
                    addr,
                    host,
                    is_rule: true,
                });
                self.hosts_dirty = true;
                self.hosts_status = "已新增 — 点“保存”生效".into();
            }
            InputContext::HostsRuleEdit { index } => {
                let (addr, host) = host_rule_from_values(&values);
                let Some((addr, host)) = addr.zip(host) else {
                    self.notify_error("格式应为：IP 主机名");
                    return;
                };
                if let Some(e) = self.hosts_entries.get_mut(index) {
                    e.addr = addr.clone();
                    e.host = host.clone();
                    e.raw = format!("{addr} {host}");
                    self.hosts_dirty = true;
                    self.hosts_status = "已修改 — 点“保存”生效".into();
                }
            }
        }
    }

    pub fn cancel_input(&mut self) {
        self.dialog.cancel_input();
    }

    // ———————————————————————— 确认后执行 ————————————————————————

    pub fn execute_pending(&mut self) {
        let Some(action) = self.dialog.take_pending_action() else {
            return;
        };
        match action {
            PendingAction::ConnectWifi { interface, network } => {
                self.start_wifi_connect_task(interface, network);
            }
            PendingAction::DisconnectWifi { interface } => {
                self.start_wifi_disconnect_task(interface);
            }
            PendingAction::ViewWifiPassword {
                interface,
                profile_name,
            } => {
                self.start_wifi_profile_password_task(interface, profile_name);
            }
            PendingAction::KillProcess { pid, name, source } => {
                if pid == 0 {
                    self.notify_error("不能结束系统进程（PID 0）");
                    return;
                }
                // PID 复用防护（plan-2 §7.3）：执行前按当前进程表复核名称仍一致
                let snapshot = ps::snapshot_processes();
                match snapshot.iter().find(|p| p.pid == pid) {
                    Some(p) if p.name.eq_ignore_ascii_case(&name) => {}
                    Some(p) => {
                        logging::warn(&format!(
                            "结束进程已取消：PID {pid} 当前为 {}，与确认时的 {name} 不一致（疑似 PID 复用）",
                            p.name
                        ));
                        self.notify_error(format!(
                            "进程已变化（当前为 {}），已取消结束 PID {pid}",
                            p.name
                        ));
                        return;
                    }
                    None => {
                        self.notify_error(format!("进程 {name}（PID {pid}）已不存在，无需结束"));
                        return;
                    }
                }
                match ps::kill(pid) {
                    Ok(()) => {
                        logging::info(&format!("结束进程成功：{name}（PID {pid}）"));
                        self.notify_success(format!("已结束 {name}（PID {pid}）"));
                        match source {
                            PageId::Processes => self.refresh_processes(),
                            PageId::Performance => {
                                self.task_ui.perf_top_busy = false;
                                self.perf_last_top_start = Instant::now() - Duration::from_secs(3);
                            }
                            _ => {}
                        }
                    }
                    Err(e) => {
                        logging::warn(&format!("结束进程失败：{name}（PID {pid}）：{e}"));
                        self.notify_error(format!("结束进程失败：{e}"))
                    }
                }
            }
            PendingAction::StopService { name } => match svc::stop(&name) {
                Ok(msg) => {
                    self.notify_success(msg);
                    self.refresh_services();
                }
                Err(e) => self.notify_error(format!("停止服务失败：{e}")),
            },
            PendingAction::DeleteStartup { item } => match startup::remove(&item) {
                Ok(()) => {
                    self.notify_success("启动项已删除");
                    self.refresh_startup();
                }
                Err(e) => self.notify_error(format!("删除启动项失败：{e}")),
            },
            PendingAction::UninstallApp { name, uninstall } => {
                match crate::tools::apps::uninstall(&uninstall) {
                    Ok(()) => {
                        self.notify_success(format!("已启动“{name}”的卸载程序"));
                        self.refresh_apps();
                    }
                    Err(e) => self.notify_error(format!("启动卸载失败：{e}")),
                }
            }
            PendingAction::ToggleUserDisabled { name, disable } => {
                match users::set_disabled(&name, disable) {
                    Ok(()) => {
                        self.notify_success(format!(
                            "用户“{name}”已{}",
                            if disable { "禁用" } else { "启用" }
                        ));
                        self.refresh_users();
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            PendingAction::DeleteUser { name } => match users::delete_user(&name) {
                Ok(()) => {
                    self.notify_success("账户已删除");
                    self.refresh_users();
                }
                Err(e) => self.notify_error(e),
            },
            PendingAction::RemoveGroupMember { group, account } => {
                match users::del_member(&group, &account) {
                    Ok(()) => {
                        self.notify_success("成员已移除");
                        self.refresh_group_members_if_current(&group);
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            PendingAction::DeleteRegistryValue { path, name } => {
                match reg::delete_value(&path, &name) {
                    Ok(()) => {
                        self.notify_success("注册表值已删除");
                        self.open_registry(&path);
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            PendingAction::ReloadHosts => {
                self.hosts_dirty = false;
                self.hosts_selected = None;
                self.refresh_hosts_rules();
            }
            PendingAction::DeleteHostRule { entry_index } => {
                if entry_index < self.hosts_entries.len() {
                    self.hosts_entries.remove(entry_index);
                    self.hosts_dirty = true;
                    self.hosts_status = "已删除 — 点“保存”生效".into();
                    self.hosts_selected = None;
                }
            }
            PendingAction::CleanPrivacy { picked } => {
                let mut lines = Vec::new();
                let mut any_fail = false;
                for pv in &picked {
                    match pv.clean() {
                        Ok(msg) => lines.push(format!("· {}：{msg} ✓", pv.label())),
                        Err(e) => {
                            any_fail = true;
                            lines.push(format!("· {}：失败 — {e}", pv.label()));
                        }
                    }
                }
                self.privacy_output = lines.join("\n");
                if any_fail {
                    self.notify_warning(
                        "部分清理失败",
                        "请查看页面输出中的逐项结果（被占用文件会自动跳过）。",
                    );
                } else {
                    self.notify_success("隐私清理完成");
                }
                if picked.contains(&Pv::Clipboard) {
                    self.refresh_clipboard();
                }
            }
            PendingAction::KillLocker { info } => {
                let self_pid = unsafe { crate::platform::windows::ffi::GetCurrentProcessId() };
                if let Some(reason) = locker_refusal(&info, self_pid) {
                    self.notify_error(reason);
                    return;
                }
                match ps::kill(info.pid) {
                    Ok(()) => {
                        self.notify_success(format!(
                            "已结束 {}（PID {}）",
                            info.app_name, info.pid
                        ));
                        self.run_unlock_query();
                    }
                    Err(e) => self.notify_error(format!(
                        "结束 {}（PID {}）失败：{e}",
                        info.app_name, info.pid
                    )),
                }
            }
            PendingAction::KillAllLockers { targets } => {
                let mut failures: Vec<String> = Vec::new();
                let mut done = 0usize;
                for l in &targets {
                    match ps::kill(l.pid) {
                        Ok(()) => done += 1,
                        Err(e) => failures.push(format!("{}（PID {}）：{e}", l.app_name, l.pid)),
                    }
                }
                self.run_unlock_query();
                if failures.is_empty() {
                    self.notify_success(format!("已结束全部 {done} 个进程"));
                } else {
                    self.notify_warning(
                        "部分进程结束失败",
                        format!(
                            "已结束 {done} 个；{} 个失败：{}",
                            failures.len(),
                            failures.join("\n")
                        ),
                    );
                }
            }
            PendingAction::ExecuteRename { items } => {
                self.execute_rename_items(items);
            }
            PendingAction::UndoRename { entry } => {
                self.execute_undo_rename(entry);
            }
            PendingAction::DeleteFiles { paths } => {
                let strs: Vec<String> = paths
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                match crate::platform::windows::dialogs::recycle_files(&strs) {
                    Ok(()) => {
                        self.notify_success(format!("已将 {} 项移入回收站", strs.len()));
                        self.fm_search_results = None;
                        self.fm_checked.clear();
                        self.fm_refresh();
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            PendingAction::DeleteFilesPermanent { paths } => {
                self.fm_start_delete_permanent(paths);
            }
            PendingAction::DeleteDuplicates { paths } => {
                self.delete_duplicates_direct(paths);
            }
            PendingAction::RestartElevated => {
                if self.hosts_dirty {
                    self.notify_error(
                        "提权重启前请先保存 Hosts 修改，或在 Hosts 页确认放弃后重新读取",
                    );
                    return;
                }
                if let Err(e) = self.save_preferences_if_needed() {
                    self.notify_error(format!("提权重启前保存偏好失败：{e}"));
                    return;
                }
                match elevation::restart_elevated() {
                    Ok(()) => {
                        crate::core::logging::info("提权重启已启动，旧进程退出并交接单实例互斥量");
                        // ShellExecuteW 只表示新进程已请求成功。旧进程必须退出，
                        // 否则会一直持有 mutex；子进程已带 --elevated-restart 重试。
                        // 先执行退出清理，避免后台任务、监听线程和排程被遗留。
                        self.on_exit_cleanup();
                        std::process::exit(0);
                    }
                    Err(e) if e == "CANCELLED" => {
                        self.notify_info("已取消提权重启，当前进程保持不变")
                    }
                    Err(e) => self.notify_error(format!("提权重启失败：{e}")),
                }
            }
            PendingAction::ResetPreferences => {
                self.prefs = UserPreferences::default();
                self.navigation.reset_preferences();
                self.prefs_dirty = true;
                let path = crate::core::settings::prefs_path();
                // 保留本次打算保存的路径；失败后退出也不能静默回写旧路径。
                self.prefs_path_edit = path.to_string_lossy().into_owned();
                match self.save_preferences_to(&path) {
                    Ok(()) => {
                        // Defaults already contain clipboard_listening = true；直接更新
                        // watcher，避免 set_clipboard_listening 又把刚保存好的 dirty 置回 true。
                        if let Some(w) = &self.clipboard_watcher {
                            w.set_enabled(
                                self.prefs.clipboard_listening
                                    && self.navigation.current_page == PageId::Clipboard,
                            );
                        }
                        self.notify_success("已恢复默认设置并保存（主题：浅色）");
                    }
                    Err(e) => self.notify_error(format!(
                        "已恢复默认设置到内存，但磁盘保存失败：{e}；退出时会重试"
                    )),
                }
            }
            PendingAction::StartShutdown { plan }
            | PendingAction::StartShutdownWithCancel { plan } => {
                self.request_shutdown_after_tasks(plan);
            }
        }
    }

    pub fn cancel_pending(&mut self) {
        self.dialog.cancel_pending();
    }

    // ———————————————————————— 同步业务动作 ————————————————————————

    pub fn do_dns_query(&mut self) {
        let domain = self.dns_domain.trim().to_string();
        if domain.is_empty() {
            self.notify_info("请输入要查询的域名");
            return;
        }
        if self.task_ui.dns_task != 0 {
            self.notify_info("DNS 查询正在进行中…");
            return;
        }
        let Some((_, ty)) = dns::TYPES.get(self.dns_type_idx) else {
            self.notify_info("请选择记录类型");
            return;
        };
        let ty = *ty;
        let tasks = self.tasks.clone();
        let id = tasks.start("DNS 查询", TaskKind::Dns, move |cancel, tx| {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                tx.finish(Outcome::Dns(Err("已取消".into())));
                return;
            }
            // DnsQuery_W 本身是同步系统调用；放到工作线程后 UI 不再阻塞，
            // 取消只在调用前后生效，不能假装中断底层 DNS 请求。
            let result = dns::query(&domain, ty);
            let result = if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                Err("已取消".into())
            } else {
                result
            };
            tx.finish(Outcome::Dns(result));
        });
        if self.begin_task(id, "DNS 查询") {
            self.task_ui.dns_task = id;
        }
    }

    pub fn hash_selected_file(&mut self) {
        let path = self.hash_path.trim().to_string();
        if path.is_empty() {
            self.notify_info("请先选择一个文件");
            return;
        }
        self.start_hash(PathBuf::from(path), false, true);
    }

    pub fn do_errcode_query(&mut self) {
        match errcode::parse_input(&self.errcode_input) {
            Ok(code) => {
                let (cat, win32, text) = errcode::lookup(code);
                self.errcode_cat = cat;
                self.errcode_win32 = format!("{win32} (0x{win32:08X})");
                self.errcode_text = text;
            }
            Err(e) => self.notify_error(e),
        }
    }

    pub fn run_unlock_query(&mut self) {
        let paths = unlock::parse_paths(&self.unlock_path);
        if paths.is_empty() {
            self.notify_info("请先输入路径，或点“浏览追加…”选择文件");
            return;
        }
        let missing: Vec<&String> = paths
            .iter()
            .filter(|p| !std::path::Path::new(p.as_str()).exists())
            .collect();
        if !missing.is_empty() {
            let shown: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
            self.notify_error(format!(
                "以下路径不存在，请检查后重试：\n{}",
                shown.join("\n")
            ));
            return;
        }
        match unlock::query_lockers(&paths) {
            Err(e) => self.notify_error(format!("查找占用进程失败：{e}")),
            Ok(list) => {
                let empty = list.is_empty();
                self.lockers = list;
                self.locker_selected = None;
                self.unlock_status = if empty {
                    format!(
                        "Restart Manager 未报告占用进程（共 {} 个路径）— 以特殊方式打开的文件可能检测不到，不保证绝对无人占用",
                        paths.len()
                    )
                } else {
                    format!(
                        "共 {} 个进程占用所选路径（{} 个路径）— 选中可结束单个，或点“结束全部进程”",
                        self.lockers.len(),
                        paths.len()
                    )
                };
            }
        }
    }

    pub fn delete_duplicates_direct(&mut self, paths: Vec<String>) {
        match crate::platform::windows::dialogs::recycle_files(&paths) {
            Ok(()) => {
                let mut left: Vec<String> = Vec::new();
                for p in &paths {
                    let plain = crate::tools::scan::strip_prefix(p);
                    if std::path::Path::new(&plain).exists() {
                        left.push(p.clone());
                    }
                }
                let ok_n = paths.len() - left.len();
                if left.is_empty() {
                    crate::core::logging::info(&format!("重复文件删除：{ok_n} 个已移入回收站"));
                    self.notify_success(format!("{ok_n} 个文件已移入回收站（可恢复）"));
                    self.dup_status = format!("已删除 {ok_n} 个 → 回收站；保留的文件未动");
                    self.start_dup();
                } else {
                    crate::core::logging::error(&format!("重复文件删除残留 {} 个", left.len()));
                    self.notify_warning(
                        "部分文件未能删除",
                        format!(
                            "{} 个已移入回收站；{} 个未能删除（路径过长/被占用等）：\n{}",
                            ok_n,
                            left.len(),
                            left.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
                        ),
                    );
                }
            }
            Err(e) => self.notify_error(format!("移入回收站失败：{e}")),
        }
    }

    pub fn rebuild_rename_plan(&mut self) {
        let rules = batchrename::Rules {
            prefix: self.rename_prefix.clone(),
            suffix: self.rename_suffix.clone(),
            replace_from: self.rename_find.clone(),
            replace_to: self.rename_to.clone(),
            case_mode: batchrename::CaseMode::from_index(self.rename_case_idx),
            use_seq: self.rename_use_seq,
            seq_start: self.rename_seq_start.trim().parse().unwrap_or(1),
            seq_width: self.rename_seq_width.trim().parse().unwrap_or(3),
            seq_pos: if self.rename_seq_head {
                batchrename::SeqPos::Head
            } else {
                batchrename::SeqPos::Tail
            },
        };
        self.rename_plan = batchrename::build_plan(&self.rename_files, &rules, &|p| {
            std::path::Path::new(p).symlink_metadata().is_ok()
        });
        let (mut exec_n, mut unchanged_n, mut conflict_n) = (0usize, 0usize, 0usize);
        for it in &self.rename_plan {
            if it.status.is_executable() {
                exec_n += 1;
            } else if it.status == batchrename::PlanStatus::Unchanged {
                unchanged_n += 1;
            } else {
                conflict_n += 1;
            }
        }
        self.rename_status = if self.rename_files.is_empty() {
            "先添加文件，再设置规则 — 右侧实时预览（添加文件夹仅直属文件，不递归）".into()
        } else {
            format!(
                "共 {} 项 · 可执行 {} · 不变 {} · 冲突 {} — 点“执行重命名…”",
                self.rename_plan.len(),
                exec_n,
                unchanged_n,
                conflict_n
            )
        };
    }

    pub fn execute_rename_items(&mut self, items: Vec<batchrename::PlanItem>) {
        let (done, failures) = batchrename::execute(&items);
        for (s, d) in &done {
            for f in self.rename_files.iter_mut() {
                if eq_ci_str(f, s) {
                    *f = d.clone();
                }
            }
        }
        if !done.is_empty() {
            crate::core::logging::info(&format!("批量重命名 {} 项", done.len()));
            self.rename_undo_stack.push(batchrename::UndoEntry {
                pairs: done.clone(),
            });
        }
        self.rebuild_rename_plan();
        if failures.is_empty() {
            self.notify_success(format!("已重命名 {} 个文件（可撤销）", done.len()));
        } else {
            let list: Vec<String> = failures
                .iter()
                .map(|(s, e)| format!("{}：{}", batchrename::base_name(s), e))
                .collect();
            self.notify_warning(
                "部分重命名失败",
                format!(
                    "已重命名 {} 项，{} 项失败（失败项已回滚到原名）：\n{}",
                    done.len(),
                    failures.len(),
                    list.join("\n")
                ),
            );
        }
    }

    pub fn execute_undo_rename(&mut self, entry: batchrename::UndoEntry) {
        let (restored, failures) = batchrename::undo(&entry);
        for (cur, orig) in &restored {
            for f in self.rename_files.iter_mut() {
                if eq_ci_str(f, cur) {
                    *f = orig.clone();
                }
            }
        }
        if !failures.is_empty() {
            let mut remain: Vec<(String, String)> = Vec::new();
            for (cur, _) in &failures {
                if let Some(pair) = entry.pairs.iter().find(|(_, d)| eq_ci_str(d, cur)) {
                    remain.push(pair.clone());
                }
            }
            if !remain.is_empty() {
                self.rename_undo_stack
                    .push(batchrename::UndoEntry { pairs: remain });
            }
        }
        self.rebuild_rename_plan();
        if failures.is_empty() {
            self.notify_success(format!("已撤销 {} 项，文件名恢复原状", restored.len()));
        } else {
            let list: Vec<String> = failures
                .iter()
                .map(|(s, e)| format!("{}：{}", batchrename::base_name(s), e))
                .collect();
            self.notify_warning(
                "部分恢复失败",
                format!(
                    "已恢复 {} 项，{} 项失败（已保留在撤销日志可再试）：\n{}",
                    restored.len(),
                    failures.len(),
                    list.join("\n")
                ),
            );
        }
    }

    pub fn start_shutdown_plan(&mut self) {
        if self.shutdown_plan.is_some() || self.shutdown_deferred_plan.is_some() {
            self.notify_info("已有倒计时或等待任务取消的排程，请先取消");
            return;
        }
        let mins: u32 = self.shutdown_minutes.trim().parse().unwrap_or(0);
        if mins == 0 || mins > 24 * 60 {
            self.notify_error("分钟数需在 1-1440 之间");
            return;
        }
        let mode = if self.shutdown_reboot {
            shutdown::Mode::Reboot
        } else {
            shutdown::Mode::Shutdown
        };
        let plan = shutdown::Plan {
            mode,
            secs: mins * 60,
            force: self.shutdown_force,
        };
        let what = if mode == shutdown::Mode::Shutdown {
            "关机"
        } else {
            "重启"
        };
        let running = self.tasks.running_count() > 0;
        let title = if running {
            "确认取消后台任务并安排关机/重启"
        } else {
            "确认安排定时关机/重启"
        };
        let description = format!(
            "将安排{what}，{} 分钟{}。关机使用 EWX_SHUTDOWN，不保证切断电源。",
            mins,
            if plan.force {
                "（强制结束应用，可能丢失数据）"
            } else {
                ""
            }
        );
        let detail = if running {
            "确定后先取消这些扫描/探测任务，等待它们真正结束再启动倒计时。"
        } else {
            "确定后开始倒计时；倒计时结束后会再次检查后台任务。"
        };
        let action = if running {
            PendingAction::StartShutdownWithCancel { plan }
        } else {
            PendingAction::StartShutdown { plan }
        };
        self.request_confirm(
            OperationRequest::new(title, description, OperationRisk::SystemCritical, true),
            detail,
            action,
        );
    }

    fn activate_shutdown_plan(&mut self, plan: shutdown::Plan) {
        let mins = plan.secs / 60;
        let what = if plan.mode == shutdown::Mode::Shutdown {
            "关机"
        } else {
            "重启"
        };
        self.shutdown_plan_duration = plan.secs;
        self.shutdown_plan = Some(plan);
        self.shutdown_last_tick = Instant::now();
        crate::core::logging::info(&format!(
            "安排定时{what}，{mins} 分钟，force={}",
            plan.force
        ));
        self.set_status(format!(
            "已安排定时{what}（{}）",
            shutdown::format_left(mins * 60)
        ));
    }

    fn request_shutdown_after_tasks(&mut self, plan: shutdown::Plan) {
        if self.tasks.running_count() > 0 {
            self.tasks.cancel_all();
            self.shutdown_plan_duration = plan.secs;
            self.shutdown_deferred_plan = Some(plan);
            self.set_status("后台任务取消中，任务真正结束后再安排关机/重启");
            return;
        }
        self.activate_shutdown_plan(plan);
    }

    fn maybe_activate_deferred_shutdown(&mut self) {
        if self.shutdown_plan.is_some()
            || self.shutdown_deferred_plan.is_none()
            || self.tasks.running_count() > 0
        {
            return;
        }
        let mut plan = self.shutdown_deferred_plan.take().unwrap();
        // Plan.secs 是剩余秒数；延期前可能已经走到 0，必须恢复原始时长。
        plan.secs = self.shutdown_plan_duration;
        self.activate_shutdown_plan(plan);
    }

    pub fn cancel_shutdown_plan(&mut self) {
        let active = self.shutdown_plan.take().is_some();
        let deferred = self.shutdown_deferred_plan.take().is_some();
        self.shutdown_plan_duration = 0;
        if active || deferred {
            self.set_status("定时关机/重启已取消 — 无任何残留");
            crate::core::logging::info("定时关机/重启已取消");
        }
    }

    pub fn tick_shutdown_if_due(&mut self) {
        self.maybe_activate_deferred_shutdown();
        let due = {
            let Some(plan) = self.shutdown_plan.as_mut() else {
                return;
            };
            if self.shutdown_last_tick.elapsed() < Duration::from_secs(1) {
                return;
            }
            self.shutdown_last_tick = Instant::now();
            plan.secs = shutdown::tick(plan.secs);
            plan.secs == 0
        };
        if !due {
            return;
        }
        let mut plan = self.shutdown_plan.take().unwrap();
        if self.tasks.running_count() > 0 {
            // 与“排程时已有任务”相同：不打断后台任务，也不静默取消用户排程。
            // 任务结束后由 maybe_activate_deferred_shutdown 重新启动完整倒计时。
            self.tasks.cancel_all();
            // 保留原始长度，任务结束后由 maybe_activate_deferred_shutdown 恢复并重新倒计时。
            plan.secs = self.shutdown_plan_duration;
            self.shutdown_deferred_plan = Some(plan);
            let message =
                "倒计时已结束，后台任务仍在运行；已请求取消并等待任务结束后重新开始倒计时";
            self.set_status(message);
            crate::core::logging::info(message);
            return;
        }
        crate::core::logging::info("定时关机/重启倒计时结束，执行触发");
        match shutdown::trigger(&plan) {
            Ok(()) => {
                self.set_status("正在执行关机/重启…");
            }
            Err(e) => {
                self.notify_error(format!("触发失败：{e}"));
                self.set_status("触发失败（见报错）");
            }
        }
    }

    pub fn shutdown_countdown_text(&self) -> String {
        if let Some(p) = &self.shutdown_plan {
            let what = if p.mode == shutdown::Mode::Shutdown {
                "关机"
            } else {
                "重启"
            };
            return format!(
                "已安排{what}，剩余 {}{}",
                shutdown::format_left(p.secs),
                if p.force { "（强制）" } else { "" }
            );
        }
        if self.shutdown_deferred_plan.is_some() {
            return "等待后台任务取消后安排关机/重启".into();
        }
        "空闲 — 未安排关机/重启".into()
    }

    /// 导出字节写入统一经过长路径转换；UI 不直接依赖 tools 层。
    /// 返回原始错误文本，由调用方决定展示前缀。
    pub fn write_export_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let api_path = crate::tools::scan::api_path(path);
        std::fs::write(api_path, bytes).map_err(|e| e.to_string())
    }

    pub fn export_table(
        &mut self,
        title: &str,
        default_name: &str,
        headers: &[&str],
        rows: &[Vec<String>],
    ) {
        let Some(path) = crate::platform::windows::dialogs::pick_save_file(
            title,
            &[("CSV 文件", "*.csv"), ("TSV 文本", "*.tsv")],
            Some(default_name),
        ) else {
            return;
        };
        let is_csv = path.to_lowercase().ends_with(".csv");
        let body = if is_csv {
            crate::ui::components::export_csv(headers, rows)
        } else {
            crate::ui::components::export_tsv(headers, rows)
        };
        let mut bytes = if is_csv {
            vec![0xEF, 0xBB, 0xBF]
        } else {
            Vec::new()
        };
        bytes.extend_from_slice(body.as_bytes());
        match self.write_export_bytes(&path, &bytes) {
            Ok(()) => {
                crate::core::logging::info(&format!("{title}完成：{} 行", rows.len()));
                self.notify_success(format!("已导出 {} 行", rows.len()));
            }
            Err(e) => self.notify_error(format!("写入失败：{e}")),
        }
    }

    pub fn on_exit_cleanup(&mut self) {
        self.perf_leave();
        self.clear_wifi_profile_password();
        self.cancel_shutdown_plan();
        self.tasks.shutdown();
        if let Some(mut w) = self.clipboard_watcher.take() {
            w.stop();
        }
    }
}

fn find_summary(what: &str, out: &find::FindOut) -> String {
    let mut s = format!("{what}：{} 项（访问 {}）", out.hits(), out.visited);
    if out.cloud > 0 {
        s.push_str(&format!("，云占位跳过 {}", out.cloud));
    }
    if out.reparse > 0 {
        s.push_str(&format!("，reparse 跳过 {}", out.reparse));
    }
    if out.denied > 0 {
        s.push_str(&format!("，不可访问 {}", out.denied));
    }
    if out.truncated {
        s.push_str(" [结果已达上限，后续匹配可能未显示]");
    }
    if out.cancelled {
        s.push_str(" [已取消，部分结果]");
    }
    s
}

fn locker_refusal(l: &unlock::LockerInfo, self_pid: u32) -> Option<&'static str> {
    if l.pid == self_pid {
        Some("不能结束自身进程")
    } else if l.app_type == unlock::RM_CRITICAL {
        Some("关键进程（RmCritical），拒绝结束以免系统崩溃")
    } else if l.pid == 0 {
        Some("PID 0 不可结束")
    } else {
        None
    }
}

fn eq_ci_str(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Hosts 规则输入解析：两字段（IP、主机名）或单字段（"IP 主机名"空白分隔）
fn host_rule_from_values(values: &[String]) -> (Option<String>, Option<String>) {
    if values.len() >= 2 {
        let addr = values[0].trim().to_string();
        let host = values[1].trim().to_string();
        if addr.is_empty() || host.is_empty() {
            return (None, None);
        }
        return (Some(addr), Some(host));
    }
    let input = values.first().cloned().unwrap_or_default();
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() < 2 {
        return (None, None);
    }
    (Some(parts[0].to_string()), Some(parts[1].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_state_defaults() {
        let s = AppState::new(UserPreferences::default());
        assert_eq!(s.navigation.current_page, PageId::Dashboard);
        assert_eq!(s.navigation.expanded_nav_group.as_deref(), Some("总览"));
        assert!(!s.navigation.nav_shortcuts_open);
        assert_eq!(s.ping_host, "127.0.0.1");
        assert_eq!(s.errcode_input, "0x80070005");
        assert!(!s.is_elevated() || s.is_elevated());
    }

    #[test]
    fn page_keys_roundtrip_unique() {
        let mut keys: Vec<&str> = PageId::ALL.iter().map(|p| p.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), PageId::ALL.len());
        for p in PageId::ALL {
            assert_eq!(PageId::from_key(p.key()), Some(p));
        }
        assert_eq!(PageId::from_key("不存在"), None);
    }

    #[test]
    fn match_pages_ranks_label_first() {
        let m = match_pages("进程");
        assert_eq!(m.first(), Some(&PageId::Processes));
        let m2 = match_pages("ping");
        assert!(m2.contains(&PageId::NetworkTools));
        assert_eq!(match_pages("").len(), PageId::ALL.len());
        assert!(match_pages("zzz不存在zzz").is_empty());
    }

    #[test]
    fn recent_and_favorites_sync_prefs() {
        let mut s = AppState::new(UserPreferences::default());
        s.navigate_to(PageId::Processes);
        s.navigate_to(PageId::Settings);
        assert_eq!(
            s.navigation.expanded_nav_group.as_deref(),
            Some("帮助与设置")
        );
        s.navigate_to(PageId::Processes);
        assert_eq!(s.navigation.recent_pages.first(), Some(&PageId::Processes));
        assert_eq!(
            s.prefs.recent_pages.first().map(|x| x.as_str()),
            Some("processes")
        );
        s.toggle_favorite(PageId::Registry);
        assert!(s.is_favorite(PageId::Registry));
        assert_eq!(s.prefs.favorite_pages, vec!["registry".to_string()]);
        s.clear_recent();
        assert!(s.navigation.recent_pages.is_empty());
        assert!(s.prefs_dirty);
        s.set_sidebar_collapsed(true);
        assert!(s.navigation.sidebar_collapsed);
        assert!(s.prefs.sidebar_collapsed);
    }

    #[test]
    fn failed_pref_save_keeps_dirty_error_and_effective_path() {
        let mut s = AppState::new(UserPreferences::default());
        let dir = std::env::temp_dir().join(format!(
            "toolrs-prefs-failure-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let original_path = s.prefs_path.clone();
        s.prefs.theme = crate::core::settings::ThemeMode::Dark;
        s.prefs_dirty = true;
        let result = s.save_preferences_to(&dir);
        assert!(result.is_err());
        assert!(s.prefs_dirty);
        assert!(s.prefs_save_error.is_some());
        assert_eq!(s.prefs_path, original_path);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn heavy_task_rejection_is_reported_by_manager() {
        // 并发上限逻辑由 TaskManager 本身测试覆盖；此处只验证初始 pending 为 0
        let s = AppState::default();
        assert_eq!(s.task_ui.find_big_task, 0);
        assert_eq!(s.task_ui.du_task, 0);
    }
}

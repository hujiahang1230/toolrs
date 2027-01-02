//! 任务与剪贴板事件（plan.md §9.2）：后台线程只经此通道向 UI 汇报，
//! 不得直接访问任何 GUI 控件。`Outcome` 复用旧 `gui::task::Outcome` 的结果类型。

use crate::tools::{du, dup, filemgr, find, perf, shot, users, wifi};
use std::path::PathBuf;

/// 任务种类（任务中心展示与并发限制使用）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Ping,
    Port,
    Wifi,
    Dns,
    FindBig,
    FindName,
    DiskUsage,
    Duplicate,
    PerfTop,
    Shot,
    Diagnostics,
    Hardware,
    FileOp,
    FmSearch,
    FileHash,
    Users,
    GroupMembers,
}

impl TaskKind {
    pub fn label(self) -> &'static str {
        match self {
            TaskKind::Ping => "Ping 测试",
            TaskKind::Port => "端口探测",
            TaskKind::Wifi => "Wi-Fi 操作",
            TaskKind::Dns => "DNS 查询",
            TaskKind::FindBig => "搜索大文件",
            TaskKind::FindName => "文件名搜索",
            TaskKind::DiskUsage => "磁盘占用分析",
            TaskKind::Duplicate => "重复文件查找",
            TaskKind::PerfTop => "进程 CPU 采样",
            TaskKind::Shot => "截图",
            TaskKind::Diagnostics => "系统诊断",
            TaskKind::Hardware => "硬件信息采集",
            TaskKind::FileOp => "文件操作",
            TaskKind::FmSearch => "递归搜索",
            TaskKind::FileHash => "SHA-256 校验",
            TaskKind::Users => "用户与组采集",
            TaskKind::GroupMembers => "组员查询",
        }
    }

    /// 高资源消耗任务（并发上限 2，见 TaskManager）
    pub fn is_heavy(self) -> bool {
        matches!(
            self,
            TaskKind::FindBig
                | TaskKind::FindName
                | TaskKind::DiskUsage
                | TaskKind::Duplicate
                | TaskKind::Shot
                | TaskKind::Diagnostics
                | TaskKind::FileOp
                | TaskKind::FmSearch
                | TaskKind::FileHash
        )
    }
}

/// 任务完成结果（由工作线程经通道送达 UI 线程，TaskManager 过滤过期任务后分发页面）
pub enum Outcome {
    Ping(Result<Vec<String>, String>, bool), // (结果行, 是否取消)
    Port(Result<Vec<String>, String>, bool),
    WifiScan(Result<wifi::WifiScanOutcome, String>),
    WifiConnect(Result<wifi::WifiConnectOutcome, String>),
    WifiDisconnect(Result<wifi::WifiDisconnectOutcome, String>),
    /// 用户明确确认后读取的单个 Wi-Fi 密码；仅用于页面临时显示，任务历史不保存内容。
    WifiProfileKey(Result<wifi::WifiProfileKeyOutput, String>),
    Dns(Result<Vec<(String, String, String)>, String>),
    FindBig(Result<find::FindOut, String>),
    FindName(Result<find::FindOut, String>),
    Du(Result<du::Analysis, String>),
    Dup(Result<dup::DupOut, String>),
    /// 进程 CPU 采样；bool 表示是否被用户/页面离开取消。
    PerfTop(Vec<perf::TopRow>, bool),
    Shot(Result<shot::Shot, String>),
    /// 诊断结果及是否被取消；取消时只保留部分明细，不计算完整健康评分。
    Diagnostics(Vec<DiagnosticItem>, bool),
    Hardware(Vec<HardwareRow>),
    /// 文件管理器复制/移动/彻底删除完成（Ok 含处理项数摘要）
    FileOp(Result<String, String>),
    /// 文件管理器递归搜索完成（根目录, 结果, 是否截断）
    FmSearch(Result<(PathBuf, Vec<filemgr::Entry>, bool), String>),
    /// 异步 SHA-256 完成；完成上下文随结果携带，避免两个入口共用 UI 状态。
    FileHash {
        path: PathBuf,
        result: Result<String, String>,
        copy_to_clipboard: bool,
        named_result: bool,
    },
    /// 本地用户和本地组枚举完成。
    Users(Result<(Vec<users::UserRow>, Vec<users::GroupRow>), String>),
    /// 指定本地组的成员查询完成（组名, 成员账户）。
    GroupMembers(Result<(String, Vec<String>), String>),
    /// 任务兜底失败（工作线程 panic 被 catch_unwind 捕获后由 TaskManager 发送）
    Failed(String),
}

/// 任务通道事件
pub enum TaskEvent {
    Progress {
        task_id: u64,
        stage: String,
        percent: Option<f32>,
    },
    Finished {
        task_id: u64,
        outcome: Outcome,
    },
}

/// 剪贴板监听事件（独立监听线程 → UI 线程；内容读取仍由 cliphist 在 UI 线程执行，
/// 排除格式判定与隐私红线保持不变）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardEvent {
    Updated,
}

/// 操作风险等级（plan-2 §7.1 四级风险模型）：决定确认强度
/// L0 只读 / L1 可恢复 / L2 破坏（强确认）/ L3 系统关键（强确认）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationRisk {
    ReadOnly,
    Reversible,
    Destructive,
    SystemCritical,
}

impl OperationRisk {
    /// 风险等级编号 L0..L3
    pub fn level(self) -> u8 {
        match self {
            OperationRisk::ReadOnly => 0,
            OperationRisk::Reversible => 1,
            OperationRisk::Destructive => 2,
            OperationRisk::SystemCritical => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OperationRisk::ReadOnly => "只读操作",
            OperationRisk::Reversible => "可逆操作",
            OperationRisk::Destructive => "破坏性操作",
            OperationRisk::SystemCritical => "系统关键操作",
        }
    }

    /// L2/L3 需要强确认（展示影响范围 + 风险徽标 + 危险色按钮）
    pub fn needs_strong_confirm(self) -> bool {
        matches!(
            self,
            OperationRisk::Destructive | OperationRisk::SystemCritical
        )
    }
}

/// 一次操作的安全请求（权限检查 + 明示对象 + 风险）
#[derive(Debug, Clone)]
pub struct OperationRequest {
    pub title: String,
    pub description: String,
    pub risk: OperationRisk,
    pub requires_admin: bool,
}

impl OperationRequest {
    pub fn new(
        title: impl Into<String>,
        description: impl Into<String>,
        risk: OperationRisk,
        requires_admin: bool,
    ) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            risk,
            requires_admin,
        }
    }
}

/// 诊断结果等级（健康评分的扣分规则见 diagnostics_service::health_score）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Pass,
    Info,
    Warn,
    Critical,
    Unknown,
}

impl DiagnosticLevel {
    pub fn label(self) -> &'static str {
        match self {
            DiagnosticLevel::Pass => "通过",
            DiagnosticLevel::Info => "信息",
            DiagnosticLevel::Warn => "警告",
            DiagnosticLevel::Critical => "严重",
            DiagnosticLevel::Unknown => "未知",
        }
    }

    /// 健康评分扣分（可解释规则，见 health_score）
    pub fn deduction(self) -> i32 {
        match self {
            DiagnosticLevel::Critical => 15,
            DiagnosticLevel::Warn => 5,
            _ => 0,
        }
    }
}

/// 一项诊断检查结果：结论 + 级别 + 依据 + 可能原因 + 建议（不修改系统）
#[derive(Debug, Clone)]
pub struct DiagnosticItem {
    pub category: String,
    pub name: String,
    pub level: DiagnosticLevel,
    pub result: String,
    pub basis: String,
    pub suggestion: String,
}

/// 硬件信息行：无法获取时 value 为说明文本且 available=false（禁止虚构数值）
#[derive(Debug, Clone)]
pub struct HardwareRow {
    pub group: String,
    pub item: String,
    pub value: String,
    pub available: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_have_labels_and_heavy_flags() {
        assert_eq!(TaskKind::Ping.label(), "Ping 测试");
        assert!(TaskKind::DiskUsage.is_heavy());
        assert!(!TaskKind::Ping.is_heavy());
        assert!(!TaskKind::PerfTop.is_heavy());
    }

    #[test]
    fn diagnostic_deductions_are_rule_based() {
        assert_eq!(DiagnosticLevel::Critical.deduction(), 15);
        assert_eq!(DiagnosticLevel::Warn.deduction(), 5);
        assert_eq!(DiagnosticLevel::Pass.deduction(), 0);
        assert_eq!(DiagnosticLevel::Unknown.deduction(), 0);
    }

    #[test]
    fn risk_levels_match_plan() {
        assert_eq!(OperationRisk::ReadOnly.level(), 0);
        assert_eq!(OperationRisk::Reversible.level(), 1);
        assert_eq!(OperationRisk::Destructive.level(), 2);
        assert_eq!(OperationRisk::SystemCritical.level(), 3);
        assert!(OperationRisk::Destructive.needs_strong_confirm());
        assert!(OperationRisk::SystemCritical.needs_strong_confirm());
        assert!(!OperationRisk::Reversible.needs_strong_confirm());
        assert!(!OperationRisk::ReadOnly.needs_strong_confirm());
        assert_eq!(OperationRisk::SystemCritical.label(), "系统关键操作");
    }

    #[test]
    fn operation_request_construction() {
        let op = OperationRequest::new("删除", "值 X", OperationRisk::Destructive, false);
        assert_eq!(op.risk, OperationRisk::Destructive);
        assert!(!op.requires_admin);
    }
}

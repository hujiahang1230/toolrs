//! 总览页状态：系统摘要、磁盘摘要、内存、运行时间和加载标记。
//!
//! 采集仍由 `AppState::refresh_dashboard` 调用核心/工具层完成；此模块只保存
//! 已采集的数据，不生成或假设任何系统指标。

#[derive(Debug, Default)]
pub struct DashboardState {
    pub dash_sys: Vec<(String, String)>,
    pub dash_disks: Vec<Vec<String>>,
    pub dash_memory: Option<(u64, u64, u32)>,
    pub dash_uptime: u64,
    pub dash_loaded: bool,
}

impl DashboardState {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_do_not_fabricate_metrics() {
        let state = DashboardState::new();
        assert!(state.dash_sys.is_empty());
        assert!(state.dash_disks.is_empty());
        assert!(state.dash_memory.is_none());
        assert_eq!(state.dash_uptime, 0);
        assert!(!state.dash_loaded);
    }

    #[test]
    fn collected_values_and_unavailable_state_are_preserved() {
        let mut state = DashboardState::new();
        state.dash_sys = vec![("名称".into(), "ToolRS".into())];
        state.dash_disks = vec![vec!["C:".into(), "NTFS".into()]];
        state.dash_memory = Some((100, 25, 75));
        state.dash_uptime = 42;
        state.dash_loaded = true;

        assert_eq!(state.dash_sys.len(), 1);
        assert_eq!(state.dash_disks.len(), 1);
        assert_eq!(state.dash_memory, Some((100, 25, 75)));
        assert_eq!(state.dash_uptime, 42);
        assert!(state.dash_loaded);

        // 采集失败时保留“不可用”，而不是用模拟数值填充。
        state.dash_memory = None;
        assert!(state.dash_memory.is_none());
        assert_eq!(state.dash_uptime, 42);
    }
}

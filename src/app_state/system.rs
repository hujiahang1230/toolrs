//! 系统信息页状态：系统、磁盘和当前账户的只读数据及表格选择。
//!
//! 采集仍由 `AppState::refresh_system` 完成；总览页可以通过同一个
//! `SystemState` 共享系统/磁盘选择，避免出现两份独立选择状态。

#[derive(Debug, Default)]
pub struct SystemState {
    pub sys_rows: Vec<(String, String)>,
    pub disk_rows: Vec<Vec<String>>,
    pub who_rows: Vec<(String, String)>,
    pub sys_selected: Option<usize>,
    pub disk_selected: Option<usize>,
    pub who_selected: Option<usize>,
    pub sys_loaded: bool,
}

impl SystemState {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_empty_and_unloaded() {
        let state = SystemState::new();
        assert!(state.sys_rows.is_empty());
        assert!(state.disk_rows.is_empty());
        assert!(state.who_rows.is_empty());
        assert_eq!(state.sys_selected, None);
        assert_eq!(state.disk_selected, None);
        assert_eq!(state.who_selected, None);
        assert!(!state.sys_loaded);
    }

    #[test]
    fn selections_and_rows_are_independent() {
        let mut state = SystemState::new();
        state.sys_rows = vec![("系统".into(), "Windows".into())];
        state.disk_rows = vec![vec!["C:".into()]];
        state.who_rows = vec![("账户".into(), "测试账户".into())];
        state.sys_selected = Some(1);
        state.disk_selected = Some(2);
        state.who_selected = Some(3);
        state.sys_loaded = true;

        assert_eq!(state.sys_selected, Some(1));
        assert_eq!(state.disk_selected, Some(2));
        assert_eq!(state.who_selected, Some(3));
        assert_eq!(state.sys_rows.len(), 1);
        assert_eq!(state.disk_rows.len(), 1);
        assert_eq!(state.who_rows.len(), 1);
        assert!(state.sys_loaded);

        state.sys_selected = None;
        assert_eq!(state.disk_selected, Some(2));
        assert_eq!(state.who_selected, Some(3));
    }
}

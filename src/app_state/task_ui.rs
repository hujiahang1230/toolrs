//! 任务中心与页面后台任务的 UI 状态。
//!
//! `TaskManager` 仍负责任务执行、进度和事件通道；此模块只保存任务中心开关、
//! 页面 pending task ID 和结果回调所需的标志，不保存页面结果数据。

#[derive(Debug, Default)]
pub struct TaskUiState {
    pub show_task_center: bool,
    pub probe_task: u64,
    pub wifi_scan_task: u64,
    pub wifi_connect_task: u64,
    pub wifi_disconnect_task: u64,
    pub wifi_profile_key_task: u64,
    pub ping_task: u64,
    pub dns_task: u64,
    /// 复制/移动任务；彻底删除使用独立 ID，避免一个结果误清另一种操作。
    pub fm_task: u64,
    pub fm_delete_task: u64,
    pub fm_search_task: u64,
    pub fm_hash_task: u64,
    pub users_task: u64,
    pub group_members_task: u64,
    pub find_big_task: u64,
    pub find_name_task: u64,
    pub du_task: u64,
    pub dup_task: u64,
    pub perf_top_task: u64,
    pub shot_task: u64,
    pub hardware_task: u64,
    pub diag_task: u64,
    pub users_refresh_requested: bool,
    pub group_members_refresh_requested: bool,
    pub perf_top_busy: bool,
}

impl TaskUiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle_task_center(&mut self) {
        self.show_task_center = !self.show_task_center;
    }

    pub fn close_task_center(&mut self) {
        self.show_task_center = false;
    }

    fn pending_ids(&self) -> [u64; 21] {
        [
            self.ping_task,
            self.probe_task,
            self.wifi_scan_task,
            self.wifi_connect_task,
            self.wifi_disconnect_task,
            self.wifi_profile_key_task,
            self.dns_task,
            self.find_big_task,
            self.find_name_task,
            self.du_task,
            self.dup_task,
            self.shot_task,
            self.diag_task,
            self.hardware_task,
            self.perf_top_task,
            self.fm_task,
            self.fm_delete_task,
            self.fm_search_task,
            self.fm_hash_task,
            self.users_task,
            self.group_members_task,
        ]
    }

    pub fn is_current_pending(&self, task_id: u64) -> bool {
        task_id != 0 && self.pending_ids().contains(&task_id)
    }

    /// 复制/移动、永久删除和递归搜索都会改变文件列表或搜索结果，
    /// 必须互斥；独立 SHA-256 任务不参与这个互斥集合。
    pub fn file_operation_active(&self) -> bool {
        self.fm_task != 0 || self.fm_delete_task != 0 || self.fm_search_task != 0
    }

    /// 仅清除匹配的 pending ID；结果数据和回调标志由原 Outcome 分发逻辑处理。
    pub fn clear_pending(&mut self, task_id: u64) {
        let mut pending = [
            &mut self.ping_task,
            &mut self.probe_task,
            &mut self.wifi_scan_task,
            &mut self.wifi_connect_task,
            &mut self.wifi_disconnect_task,
            &mut self.wifi_profile_key_task,
            &mut self.dns_task,
            &mut self.find_big_task,
            &mut self.find_name_task,
            &mut self.du_task,
            &mut self.dup_task,
            &mut self.shot_task,
            &mut self.diag_task,
            &mut self.hardware_task,
            &mut self.perf_top_task,
            &mut self.fm_task,
            &mut self.fm_delete_task,
            &mut self.fm_search_task,
            &mut self.fm_hash_task,
            &mut self.users_task,
            &mut self.group_members_task,
        ];
        for id in &mut pending {
            if **id == task_id {
                **id = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_center_toggle_and_close_preserve_task_manager_independent_state() {
        let mut state = TaskUiState::new();
        assert!(!state.show_task_center);
        state.toggle_task_center();
        assert!(state.show_task_center);
        state.close_task_center();
        assert!(!state.show_task_center);
    }

    #[test]
    fn all_pending_ids_are_recognized_and_cleared_independently() {
        let mut state = TaskUiState::new();
        macro_rules! set_pending {
            ($($field:ident => $id:expr),* $(,)?) => {
                $(state.$field = $id;)*
            };
        }
        set_pending!(
            ping_task => 1,
            probe_task => 2,
            dns_task => 3,
            find_big_task => 4,
            find_name_task => 5,
            du_task => 6,
            dup_task => 7,
            shot_task => 8,
            diag_task => 9,
            hardware_task => 10,
            perf_top_task => 11,
            fm_task => 12,
            fm_delete_task => 17,
            fm_search_task => 13,
            fm_hash_task => 14,
            users_task => 15,
            group_members_task => 16,
            wifi_scan_task => 18,
            wifi_connect_task => 19,
            wifi_disconnect_task => 20,
            wifi_profile_key_task => 21,
        );

        for id in 1..=21 {
            assert!(state.is_current_pending(id), "missing pending ID {id}");
        }
        assert!(!state.is_current_pending(0));
        state.clear_pending(8);
        assert!(!state.is_current_pending(8));
        assert_eq!(state.pending_ids().iter().filter(|id| **id == 0).count(), 1);
        assert!(state.is_current_pending(1));
        assert!(state.is_current_pending(16));
        assert!(state.is_current_pending(18));
        assert!(state.is_current_pending(19));
        assert!(state.is_current_pending(20));
        assert!(state.is_current_pending(21));
    }

    #[test]
    fn result_callback_flags_have_independent_defaults() {
        let mut state = TaskUiState::new();
        assert!(!state.users_refresh_requested);
        assert!(!state.group_members_refresh_requested);
        assert!(!state.perf_top_busy);
        state.users_refresh_requested = true;
        state.group_members_refresh_requested = true;
        state.perf_top_busy = true;
        state.clear_pending(0);
        assert!(state.users_refresh_requested);
        assert!(state.group_members_refresh_requested);
        assert!(state.perf_top_busy);
    }
}

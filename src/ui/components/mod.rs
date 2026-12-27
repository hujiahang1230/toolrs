//! 通用 UI 组件（plan.md §7）：卡片、页面外壳、数据表格、搜索框、空状态、
//! 文本导出工具——页面只组合组件，不重复造控件。

pub mod card;
pub mod command_palette;
pub mod confirm_dialog;
pub mod data_table;
pub mod empty_state;
pub mod exit_dialog;
pub mod input_dialog;
pub mod metric_card;
pub mod mouse;
pub mod page_scaffold;
pub mod search_box;
pub mod state_views;
pub mod status_badge;
pub mod task_center;
pub mod toast;

pub use card::card;
pub use data_table::{export_csv, export_tsv};
pub use empty_state::empty_state;
pub use metric_card::metric_card;
pub use page_scaffold::page_scaffold;
pub use search_box::search_box;
pub use state_views::{error_state, loading_state};
pub use status_badge::{status_badge, BadgeKind};

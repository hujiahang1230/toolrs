//! 通用 UI 组件（plan.md §7）：卡片、页面外壳、数据表格、搜索框、空状态、
//! 文本导出工具——页面只组合组件，不重复造控件。

pub mod card;
pub mod confirm_dialog;
pub mod data_table;
pub mod empty_state;
pub mod input_dialog;
pub mod page_scaffold;
pub mod search_box;
pub mod toast;

pub use card::card;
pub use data_table::{export_csv, export_tsv};
pub use empty_state::empty_state;
pub use page_scaffold::page_scaffold;
pub use search_box::search_box;

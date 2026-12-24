//! 存储服务：磁盘空间、哈希校验、文件搜索、占用分析、重复查找、文件解锁、批量改名。

pub use crate::tools::batchrename::{
    base_name, build_plan, execute as execute_rename, split_ext, status_text as rename_status_text,
    transform_name, undo as undo_rename, validate_new_name, CaseMode, PlanItem, PlanStatus, Rules,
    SeqPos, UndoEntry,
};
pub use crate::tools::disk::collect as collect_disks;
pub use crate::tools::du::{
    analyze as analyze_usage, summary_line as usage_summary_line, Analysis,
};
pub use crate::tools::dup::{find as find_duplicates, DupOut};
pub use crate::tools::find::{find_large, search_files, FindOut};
pub use crate::tools::hash::hash_file;
pub use crate::tools::unlock::{
    app_type_text, is_killable, parse_paths, query_lockers, status_text as locker_status_text,
    LockerInfo,
};

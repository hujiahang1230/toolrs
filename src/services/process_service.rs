//! 进程服务：进程快照、结束进程、性能采样与 Top10（page_perf 使用）。

pub use crate::tools::perf::{process_times_map, top10, Collector, ProcTime, TopRow};
pub use crate::tools::ps::{kill as kill_process, snapshot_processes, ProcInfo};

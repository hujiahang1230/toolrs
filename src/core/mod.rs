//! core — 应用状态、任务、事件、通知、配置与日志（不依赖具体页面与 egui 绘制）。

pub mod atomic_write;
pub mod error;
pub mod events;
pub mod logging;
pub mod notification;
pub mod settings;
pub mod task_manager;

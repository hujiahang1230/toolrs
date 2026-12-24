//! 日志门面（转发 `tools::log`，保持既有实现与脱敏/轮转策略不变）。
//! 红线：不得把剪贴板内容、密码、hosts 内容写入日志（tools::log 已脱敏路径用户名）。

pub use crate::tools::log::{log_path, sanitize, set_context, should_rotate};

pub fn info(msg: &str) {
    crate::tools::log::write_line("INFO", msg);
}

pub fn warn(msg: &str) {
    crate::tools::log::write_line("WARN", msg);
}

pub fn error(msg: &str) {
    crate::tools::log::error(msg);
}

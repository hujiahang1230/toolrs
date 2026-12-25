//! 统一错误类型（2.0 §9.2/§17）：底层 `tools` 仍以 `Result<_, String>` 为主，
//! 新代码（core/services）使用 `ToolResult`，经 `From<String>` 无痛衔接旧接口。

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ToolError {
    /// 一般错误信息（旧 tools 接口直接透传的字符串）
    Message(String),
    /// Win32 错误码（附带上下文文本）
    Win32 { code: u32, context: String },
    /// 权限不足（附带操作上下文，见 user_text 的可操作提示）
    PermissionDenied(String),
    /// 对象不存在（文件/进程/服务/键值等，附带名称）
    NotFound(String),
    /// 输入不合法（附带说明）
    InvalidInput(String),
    /// 当前环境/目标不支持（附带说明）
    Unsupported(String),
    /// 操作被取消
    Cancelled,
}

pub type ToolResult<T> = Result<T, ToolError>;

impl ToolError {
    pub fn msg(message: impl Into<String>) -> Self {
        ToolError::Message(message.into())
    }

    pub fn win32(code: u32, context: impl Into<String>) -> Self {
        ToolError::Win32 {
            code,
            context: context.into(),
        }
    }

    pub fn permission_denied(context: impl Into<String>) -> Self {
        ToolError::PermissionDenied(context.into())
    }

    pub fn not_found(what: impl Into<String>) -> Self {
        ToolError::NotFound(what.into())
    }

    pub fn invalid_input(what: impl Into<String>) -> Self {
        ToolError::InvalidInput(what.into())
    }

    pub fn unsupported(what: impl Into<String>) -> Self {
        ToolError::Unsupported(what.into())
    }

    pub fn cancelled() -> Self {
        ToolError::Cancelled
    }

    /// 面向用户的可读文本（Win32 带码，Message 原样）
    pub fn user_text(&self) -> String {
        match self {
            ToolError::Message(m) => m.clone(),
            ToolError::Win32 { code, context } => {
                if context.is_empty() {
                    crate::util::os_error(*code)
                } else {
                    format!("{context}: {}", crate::util::os_error(*code))
                }
            }
            ToolError::PermissionDenied(ctx) => {
                if ctx.is_empty() {
                    "权限不足：请以管理员身份运行后重试".into()
                } else {
                    format!("权限不足（{ctx}）：请以管理员身份运行后重试")
                }
            }
            ToolError::NotFound(what) => format!("未找到：{what}"),
            ToolError::InvalidInput(what) => format!("输入不合法：{what}"),
            ToolError::Unsupported(what) => format!("不支持：{what}"),
            ToolError::Cancelled => "已取消".into(),
        }
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.user_text())
    }
}

impl std::error::Error for ToolError {}

impl From<String> for ToolError {
    fn from(s: String) -> Self {
        ToolError::Message(s)
    }
}

impl From<&str> for ToolError {
    fn from(s: &str) -> Self {
        ToolError::Message(s.to_string())
    }
}

impl From<std::io::Error> for ToolError {
    fn from(e: std::io::Error) -> Self {
        match e.raw_os_error() {
            Some(code) => ToolError::Win32 {
                code: code as u32,
                context: e.to_string(),
            },
            None => ToolError::Message(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_roundtrip() {
        let e = ToolError::from("失败了".to_string());
        assert_eq!(e.user_text(), "失败了");
        assert_eq!(e.to_string(), "失败了");
    }

    #[test]
    fn categorized_variants_have_friendly_text() {
        assert!(ToolError::permission_denied("打开服务")
            .user_text()
            .contains("打开服务"));
        assert!(ToolError::permission_denied("")
            .user_text()
            .contains("管理员"));
        assert_eq!(ToolError::not_found("文件 X").user_text(), "未找到：文件 X");
        assert_eq!(
            ToolError::invalid_input("PID").user_text(),
            "输入不合法：PID"
        );
        assert_eq!(ToolError::unsupported("ARM64").user_text(), "不支持：ARM64");
        assert_eq!(ToolError::cancelled().user_text(), "已取消");
    }

    #[test]
    fn win32_with_context() {
        let e = ToolError::win32(5, "打开服务");
        let t = e.user_text();
        assert!(t.starts_with("打开服务:"), "实际: {t}");
        assert!(t.contains("(错误码 5)"), "实际: {t}");
    }
}

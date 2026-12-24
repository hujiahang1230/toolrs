//! 统一错误类型（2.0 §9.2/§17）：底层 `tools` 仍以 `Result<_, String>` 为主，
//! 新代码（core/services）使用 `ToolResult`，经 `From<String>` 无痛衔接旧接口。

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ToolError {
    /// 一般错误信息（旧 tools 接口直接透传的字符串）
    Message(String),
    /// Win32 错误码（附带上下文文本）
    Win32 { code: u32, context: String },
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
    fn win32_with_context() {
        let e = ToolError::win32(5, "打开服务");
        let t = e.user_text();
        assert!(t.starts_with("打开服务:"), "实际: {t}");
        assert!(t.contains("(错误码 5)"), "实际: {t}");
    }
}

//! 统一通知中心（plan.md §8/§17）：替代旧 `MessageBox` 满屏弹窗。
//! 错误同步写日志（tools::log），通知本身只保留在内存（不落盘敏感内容）。

use std::collections::VecDeque;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl NotificationLevel {
    pub fn label(self) -> &'static str {
        match self {
            NotificationLevel::Info => "提示",
            NotificationLevel::Success => "成功",
            NotificationLevel::Warning => "警告",
            NotificationLevel::Error => "错误",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u64,
    pub level: NotificationLevel,
    pub title: String,
    pub message: String,
    pub created_at: Instant,
    pub seen: bool,
}

const MAX_HISTORY: usize = 50;

#[derive(Default)]
pub struct NotificationCenter {
    items: VecDeque<Notification>,
    next_id: u64,
}

impl NotificationCenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(
        &mut self,
        level: NotificationLevel,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.items.push_front(Notification {
            id,
            level,
            title: title.into(),
            message: message.into(),
            created_at: Instant::now(),
            seen: false,
        });
        while self.items.len() > MAX_HISTORY {
            self.items.pop_back();
        }
        id
    }

    pub fn info(&mut self, message: impl Into<String>) -> u64 {
        self.push(NotificationLevel::Info, "提示", message)
    }

    pub fn success(&mut self, message: impl Into<String>) -> u64 {
        self.push(NotificationLevel::Success, "完成", message)
    }

    pub fn warning(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> u64 {
        self.push(NotificationLevel::Warning, title, message)
    }

    /// 错误通知（同时写运行日志，沿用旧行为：报错同步落日志）
    pub fn error(&mut self, message: impl Into<String>) -> u64 {
        let text = message.into();
        crate::tools::log::error(&text);
        self.push(NotificationLevel::Error, "错误", text)
    }

    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|n| !n.seen).count()
    }

    pub fn mark_all_seen(&mut self) {
        for n in &mut self.items {
            n.seen = true;
        }
    }

    /// 最新在前
    pub fn items(&self) -> impl Iterator<Item = &Notification> {
        self.items.iter()
    }

    /// 最近一条未超时（>6 秒）的错误/警告优先展示在 Toast；UI 层取舍
    pub fn latest_toast(&self) -> Option<&Notification> {
        self.items.front()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_unread() {
        let mut c = NotificationCenter::new();
        let id1 = c.info("你好");
        let id2 = c.success("已完成");
        assert_ne!(id1, id2);
        assert_eq!(c.len(), 2);
        assert_eq!(c.unread_count(), 2);
        assert_eq!(c.latest_toast().unwrap().id, id2); // 最新在前
        c.mark_all_seen();
        assert_eq!(c.unread_count(), 0);
    }

    #[test]
    fn history_capped() {
        let mut c = NotificationCenter::new();
        for i in 0..(MAX_HISTORY + 10) {
            c.info(format!("消息 {i}"));
        }
        assert_eq!(c.len(), MAX_HISTORY);
    }
}

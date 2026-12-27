//! 统一的鼠标响应反馈。
//!
//! egui 已负责点击、拖动和右键事件；这里只统一可点击控件的指针反馈，
//! 避免每个页面重复维护相同的样板代码。

use eframe::egui::{self, Context, Id};

fn status_id() -> Id {
    Id::new("toolrs.mouse_status")
}

/// 在下一帧的 shell 中把轻量鼠标操作反馈写入全局状态栏。
pub fn queue_status(ctx: &Context, message: impl Into<String>) {
    let message = message.into();
    ctx.data_mut(|data| data.insert_temp(status_id(), message));
}

pub fn take_status(ctx: &Context) -> Option<String> {
    ctx.data_mut(|data| data.remove_temp::<String>(status_id()))
}

pub trait MouseResponseExt {
    /// 为可点击响应增加手型指针，保留原有点击语义。
    fn with_mouse(self) -> Self;
}

impl MouseResponseExt for egui::Response {
    fn with_mouse(self) -> Self {
        self.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

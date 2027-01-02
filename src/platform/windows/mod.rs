//! Windows 平台实现：FFI 声明与真实值常量、原生对话框、提权封装、
//! 独立剪贴板监听线程。全部 `unsafe` 集中于此目录（含 `tools/` 对系统 API 的调用）。

pub mod clipboard;
pub mod dialogs;
pub mod elevation;
pub mod ffi;
pub mod icons; // SHGetFileInfoW 文件图标提取（HICON → RGBA）
pub mod wlan; // Native Wi-Fi：接口、扫描、配置与连接通知

//! platform — 平台能力层：集中管理全部 `unsafe` Win32 代码。
//! UI 与 core 不得直接调用 Win32 API；`tools/` 经此层使用系统能力。

pub mod windows;

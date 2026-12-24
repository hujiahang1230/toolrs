//! services — 业务服务层：组织业务流程、聚合 tools 结果，不直接绘制 UI、不弹对话框。
//! 页面经 services 调用 tools（依赖方向：UI → Core/Services → Tools → Platform）。

pub mod diagnostics_service;
pub mod network_service;
pub mod process_service;
pub mod storage_service;
pub mod system_service;

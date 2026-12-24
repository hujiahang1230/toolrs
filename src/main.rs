//! ToolRS 2.0 入口：eframe/egui 应用（旧 Win32 GUI 已由 `src/ui` 取代，`src/gui` 不再引用）。

#![windows_subsystem = "windows"]

mod app;
mod app_state;
mod core;
mod platform;
mod png;
mod services;
mod tools;
mod ui;
mod util;

use platform::windows::ffi;

fn main() -> eframe::Result<()> {
    // 崩溃 → 对话框（GUI 子系统无控制台，不依赖 println）
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        let msg = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "未知错误".to_string());
        unsafe {
            let text = util::wide(&format!("内部错误:\n{msg}"));
            let title = util::wide("ToolRS - 错误");
            ffi::MessageBoxW(
                0,
                text.as_ptr(),
                title.as_ptr(),
                ffi::MB_OK | ffi::MB_ICONERROR | ffi::MB_TASKMODAL,
            );
        }
    }));

    // 逐监视器 DPI 感知 V2（必须在创建任何窗口前设置；-4 = PER_MONITOR_AWARE_V2）
    #[cfg(windows)]
    if unsafe { ffi::SetProcessDpiAwarenessContext(-4) } == 0 {
        crate::core::logging::error(&format!(
            "SetProcessDpiAwarenessContext(PMv2) 失败: {}",
            util::last_error()
        ));
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1000.0, 680.0])
            .with_title("ToolRS 2.0"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "ToolRS",
        options,
        Box::new(|cc| Ok(Box::new(app::ToolApp::new(cc)))),
    )
}

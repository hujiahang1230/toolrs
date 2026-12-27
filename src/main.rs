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
    // catch_unwind 会先执行 panic hook，再捕获 panic。若后台任务在工作线程
    // 里同步弹 MessageBox，UI 线程会一直等待任务事件，表现为卡死。
    // 只在主线程弹窗；工作线程 panic 由任务管理器转成失败通知。
    let main_thread_id = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let msg = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "未知错误".to_string());
        // 同步落日志（plan-3 P0-2：此前钩子只弹窗不写日志，与既有表述不符；
        // tools::log 仅短暂持有 context 锁，钩子内直接调用不会自锁）
        crate::core::logging::error(&format!("panic 崩溃：{msg}"));
        if std::thread::current().id() != main_thread_id {
            return;
        }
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

    // 单实例守卫（plan-3 P2）：命名互斥量随进程存活，第二个实例提示后退出，
    // 避免双开同时写注册表/服务/偏好。--allow-multi 可跳过（调试/多开场景）。
    // 句柄保存在本函数作用域内直至 GUI 退出，期间不主动关闭。
    let _instance_handle: isize = {
        #[cfg(windows)]
        {
            if std::env::args().any(|a| a == "--allow-multi") {
                0
            } else {
                let name = util::wide("Local\\ToolRS-SingleInstance");
                let handle = unsafe { ffi::CreateMutexW(std::ptr::null_mut(), 1, name.as_ptr()) };
                if handle == 0 || unsafe { ffi::GetLastError() } == ffi::ERROR_ALREADY_EXISTS {
                    unsafe {
                        let text =
                            util::wide("ToolRS 已在运行。\n如需多开，请使用 --allow-multi 启动。");
                        let title = util::wide("ToolRS");
                        ffi::MessageBoxW(
                            0,
                            text.as_ptr(),
                            title.as_ptr(),
                            ffi::MB_OK | ffi::MB_ICONINFORMATION | ffi::MB_TASKMODAL,
                        );
                    }
                    return Ok(());
                }
                handle
            }
        }
        #[cfg(not(windows))]
        {
            0
        }
    };
    let _ = _instance_handle;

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
            .with_title("ToolRS 2.0")
            .with_transparent(true),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "ToolRS",
        options,
        Box::new(|cc| Ok(Box::new(app::ToolApp::new(cc)))),
    )
}

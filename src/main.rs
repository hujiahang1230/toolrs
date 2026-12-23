//! ToolRS — 纯 Win32 GUI 工具集入口
#![windows_subsystem = "windows"]

mod ffi;
mod gui;
mod png;
mod tools;
mod util;

fn main() {
    // 崩溃 → 对话框 (GUI 子系统没有控制台, 不能依赖 println)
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

    // 初始化公共控件 (ListView / 工具栏等)
    let icc = ffi::INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<ffi::INITCOMMONCONTROLSEX>() as u32,
        dwICC: ffi::ICC_LISTVIEW_CLASSES
            | ffi::ICC_TREEVIEW_CLASSES
            | ffi::ICC_BAR_CLASSES
            | ffi::ICC_TAB_CLASSES
            | ffi::ICC_STANDARD_CLASSES,
    };
    unsafe { ffi::InitCommonControlsEx(&icc) };

    gui::run();
}

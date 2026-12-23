//! ToolRS — 纯 Win32 GUI 工具集入口
#![windows_subsystem = "windows"]

mod ffi;
mod gui;
mod png;
mod tools;
mod util;

use std::path::PathBuf;

/// v0.3 4.8: 运行时激活上下文守卫 (临时清单文件 → Common-Controls v6)
/// Drop 时逆序拆除: Deactivate → Release → 删除临时文件。
struct ActCtxGuard {
    handle: isize,
    cookie: usize,
    path: PathBuf,
}

impl Drop for ActCtxGuard {
    fn drop(&mut self) {
        unsafe {
            ffi::DeactivateActCtx(0, self.cookie);
            ffi::ReleaseActCtx(self.handle);
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

const MANIFEST_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="*" name="ToolRS" type="win32"/>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/PM</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
    </application>
  </compatibility>
</assembly>
"#;

/// 写临时清单并激活 (best-effort: 失败返回 None, 控件降级经典外观不崩溃)
fn activate_common_controls_v6() -> Option<ActCtxGuard> {
    let pid = unsafe { ffi::GetCurrentProcessId() };
    let path = std::env::temp_dir().join(format!("toolrs-actctx-{pid}.manifest"));
    if let Err(e) = std::fs::write(&path, MANIFEST_XML) {
        tools::log::error(&format!("写入临时清单失败: {e}"));
        return None;
    }
    let src = util::wide(&path.to_string_lossy());
    let mut act: ffi::ACTCTXW = unsafe { std::mem::zeroed() };
    act.cbSize = std::mem::size_of::<ffi::ACTCTXW>() as u32;
    act.lpSource = src.as_ptr();
    let handle = unsafe { ffi::CreateActCtxW(&act) };
    if handle == 0 || handle == ffi::INVALID_HANDLE_VALUE {
        tools::log::error(&format!(
            "CreateActCtxW 失败: {}",
            util::last_error()
        ));
        let _ = std::fs::remove_file(&path);
        return None;
    }
    let mut cookie: usize = 0;
    if unsafe { ffi::ActivateActCtx(handle, &mut cookie) } == 0 {
        tools::log::error(&format!(
            "ActivateActCtx 失败: {}",
            util::last_error()
        ));
        unsafe { ffi::ReleaseActCtx(handle) };
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(ActCtxGuard {
        handle,
        cookie,
        path,
    })
}

/// 动态加载 comctl32 并初始化公共控件。
/// 不可静态导入: 导入表在进程启动时即按默认上下文预加载系统 v5,
/// 会使上面激活的 v6 上下文对控件类注册失效; 动态加载确保绑定 v6。
fn init_common_controls() {
    type InitFn = unsafe extern "system" fn(*const ffi::INITCOMMONCONTROLSEX) -> ffi::BOOL;
    unsafe {
        let dll = util::wide("comctl32.dll");
        let h = ffi::LoadLibraryW(dll.as_ptr());
        if h == 0 {
            tools::log::error(&format!(
                "LoadLibraryW(comctl32) 失败: {}",
                util::last_error()
            ));
            return;
        }
        let name = b"InitCommonControlsEx\0";
        let addr = ffi::GetProcAddress(h, name.as_ptr() as *const ffi::CHAR);
        if addr.is_null() {
            tools::log::error("GetProcAddress(InitCommonControlsEx) 失败");
            return;
        }
        let f: InitFn = std::mem::transmute(addr);
        let icc = ffi::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<ffi::INITCOMMONCONTROLSEX>() as u32,
            dwICC: ffi::ICC_LISTVIEW_CLASSES
                | ffi::ICC_TREEVIEW_CLASSES
                | ffi::ICC_BAR_CLASSES
                | ffi::ICC_TAB_CLASSES
                | ffi::ICC_STANDARD_CLASSES,
        };
        f(&icc);
    }
}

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

    // v0.3 4.9: 逐监视器 DPI 感知 V2 (必须在创建任何窗口前设置;
    // -4 = DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2). 失败仅降级为系统感知。
    if unsafe { ffi::SetProcessDpiAwarenessContext(-4) } == 0 {
        tools::log::error(&format!(
            "SetProcessDpiAwarenessContext(PMv2) 失败: {}",
            util::last_error()
        ));
    }

    // v0.3 4.8: 临时清单激活 Common-Controls v6 (建窗前激活, 退出后拆除)
    let _actctx = activate_common_controls_v6();

    // 初始化公共控件 (ListView / 工具栏等, 动态绑定 v6)
    init_common_controls();

    gui::run();
    // _actctx 在此后作用域结束时 Drop: Deactivate + Release + 删除临时清单
}

//! 独立剪贴板监听线程（plan.md §10.1）：
//! - 专属线程创建隐藏（消息）窗口并 `AddClipboardFormatListener`，
//!   收到 `WM_CLIPBOARDUPDATE` 后经通道向 UI 线程投递 `ClipboardEvent::Updated`；
//! - 内容读取与排除格式判定仍走 `tools::cliphist`（隐私红线不变：只存内存、
//!   跳过密码管理器等排除格式、绝不写日志内容）；
//! - 提供暂停开关（enabled 原子量，线程侧检查）与清空联动（cliphist::clear_and_empty）。

use crate::core::events::ClipboardEvent;
use crate::platform::windows::ffi;
use crate::util::wide;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// HWND_MESSAGE（消息专用窗口父级）
const HWND_MESSAGE: isize = -3;

struct WatcherState {
    tx: Sender<ClipboardEvent>,
    enabled: Arc<AtomicBool>,
}

extern "system" fn watcher_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == ffi::WM_NCCREATE {
        // WM_NCCREATE 的 lparam 指向 CREATESTRUCTW；CreateWindowExW 传入的
        // lpParam 位于其首字段 lpCreateParams。不能把 lparam 本身当状态指针。
        if lparam == 0 {
            return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        let state = unsafe { *(lparam as *const *mut WatcherState) };
        if state.is_null() {
            return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        unsafe {
            ffi::SetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA, state as isize);
        }
        return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut WatcherState;
    if ptr.is_null() {
        return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &*ptr };
    match msg {
        ffi::WM_CLIPBOARDUPDATE => {
            if state.enabled.load(Ordering::SeqCst) {
                let _ = state.tx.send(ClipboardEvent::Updated);
            }
            0
        }
        ffi::WM_DESTROY => {
            unsafe { ffi::PostQuitMessage(0) };
            0
        }
        _ => unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 剪贴板监听器句柄：drop 前应显式 `stop()`（App::on_exit 调用）
pub struct ClipboardWatcher {
    enabled: Arc<AtomicBool>,
    stop_requested: Arc<AtomicBool>,
    hwnd: Arc<Mutex<isize>>,
    handle: Option<JoinHandle<()>>,
}

impl ClipboardWatcher {
    /// 启动监听线程，事件经 tx 送达。创建窗口失败时 handle 线程直接退出（事件通道关闭）。
    pub fn start(tx: Sender<ClipboardEvent>, initially_enabled: bool) -> Self {
        let enabled = Arc::new(AtomicBool::new(initially_enabled));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let hwnd_slot: Arc<Mutex<isize>> = Arc::new(Mutex::new(0));
        let enabled_thread = enabled.clone();
        let stop_thread = stop_requested.clone();
        let hwnd_thread = hwnd_slot.clone();
        let handle = std::thread::spawn(move || {
            let state = Box::new(WatcherState {
                tx,
                enabled: enabled_thread,
            });
            let state_ptr = Box::into_raw(state) as *mut c_void;
            unsafe {
                let class_name = wide("ToolRSClipboardWatcher");
                let hinst = ffi::GetModuleHandleW(std::ptr::null());
                let mut wc: ffi::WNDCLASSEXW = std::mem::zeroed();
                wc.cbSize = std::mem::size_of::<ffi::WNDCLASSEXW>() as u32;
                wc.lpFnWndProc = Some(watcher_proc);
                wc.hInstance = hinst;
                wc.lpszClassName = class_name.as_ptr();
                ffi::RegisterClassExW(&wc); // 已注册则失败，可忽略
                let hwnd = ffi::CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    0,
                    hinst,
                    state_ptr,
                );
                if hwnd == 0 {
                    let _ = Box::from_raw(state_ptr as *mut WatcherState);
                    return;
                }
                if let Ok(mut g) = hwnd_thread.lock() {
                    *g = hwnd;
                }
                if ffi::AddClipboardFormatListener(hwnd) == 0 {
                    let error = crate::util::last_error();
                    ffi::DestroyWindow(hwnd);
                    let _ = Box::from_raw(state_ptr as *mut WatcherState);
                    crate::core::logging::error(&format!(
                        "AddClipboardFormatListener 失败: {error}"
                    ));
                    return;
                }
                // stop() 可能在 HWND 发布前执行；此时它看不到 HWND 并直接 join，
                // 线程侧必须二次检查停止标志，否则就会永久卡在消息循环。
                if stop_thread.load(Ordering::SeqCst) {
                    ffi::PostMessageW(hwnd, ffi::WM_CLOSE, 0, 0);
                }
                let mut msg: ffi::MSG = std::mem::zeroed();
                let mut message_error = None;
                loop {
                    let ret = ffi::GetMessageW(&mut msg, 0, 0, 0);
                    if ret == 0 {
                        break;
                    }
                    if ret < 0 {
                        message_error = Some(crate::util::last_error());
                        break;
                    }
                    ffi::TranslateMessage(&msg);
                    ffi::DispatchMessageW(&msg);
                }
                // 窗口已销毁时系统会连 listener 一并移除，不能再对无效 HWND 操作。
                if ffi::IsWindow(hwnd) != 0 {
                    ffi::RemoveClipboardFormatListener(hwnd);
                    ffi::DestroyWindow(hwnd);
                }
                if let Some(error) = message_error {
                    crate::core::logging::error(&format!(
                        "剪贴板监听消息循环失败: {error}"
                    ));
                }
                let _ = Box::from_raw(state_ptr as *mut WatcherState);
            }
        });
        Self {
            enabled,
            stop_requested,
            hwnd: hwnd_slot,
            handle: Some(handle),
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// 停止监听线程（向隐藏窗口投递 WM_CLOSE 后等待退出）
    pub fn stop(&mut self) {
        self.stop_requested.store(true, Ordering::SeqCst);
        let hwnd = self.hwnd.lock().map(|g| *g).unwrap_or(0);
        if hwnd != 0 {
            unsafe {
                ffi::PostMessageW(hwnd, ffi::WM_CLOSE, 0, 0);
            }
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ClipboardWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

struct ClipboardGuard;
impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            ffi::CloseClipboard();
        }
    }
}

struct GlobalMemGuard(Option<ffi::HANDLE>);
impl Drop for GlobalMemGuard {
    fn drop(&mut self) {
        if let Some(mem) = self.0.take() {
            unsafe {
                ffi::GlobalFree(mem);
            }
        }
    }
}

/// 写文本到剪贴板（CF_UNICODETEXT；覆盖旧内容）。
/// 只有 SetClipboardData 成功后才登记 own-write；所有失败路径都由 guard 释放
/// clipboard/HGLOBAL，并且不会留下需要回滚的自我写入计数。
pub fn set_text(text: &str) -> Result<(), String> {
    let w = wide(text);
    unsafe {
        if ffi::OpenClipboard(0) == 0 {
            return Err(format!(
                "OpenClipboard 失败 ({})",
                crate::util::last_error()
            ));
        }
        let _clipboard = ClipboardGuard;
        if ffi::EmptyClipboard() == 0 {
            return Err(format!(
                "EmptyClipboard 失败 ({})",
                crate::util::last_error()
            ));
        }
        let bytes = w.len() * 2; // 含结尾 NUL（wide() 自带）
        let mem = ffi::GlobalAlloc(ffi::GMEM_MOVEABLE, bytes);
        if mem == 0 {
            return Err(format!("GlobalAlloc 失败 ({})", crate::util::last_error()));
        }
        let mut mem_guard = GlobalMemGuard(Some(mem));
        let p = ffi::GlobalLock(mem);
        if p.is_null() {
            return Err(format!("GlobalLock 失败 ({})", crate::util::last_error()));
        }
        std::ptr::copy_nonoverlapping(w.as_ptr(), p as *mut u16, w.len());
        ffi::GlobalUnlock(mem);
        if ffi::SetClipboardData(ffi::CF_UNICODETEXT, mem) == 0 {
            return Err(format!(
                "SetClipboardData 失败 ({})",
                crate::util::last_error()
            ));
        }
        // 系统已接管 mem，guard 不再释放；在 UI 处理更新事件前登记标记。
        mem_guard.0 = None;
        crate::tools::cliphist::mark_own_write();
        Ok(())
    }
}

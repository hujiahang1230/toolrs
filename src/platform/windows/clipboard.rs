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
        let state = unsafe { *(lparam as *const *mut WatcherState) };
        unsafe {
            ffi::SetWindowLongPtrW(
                hwnd,
                ffi::GWLP_USERDATA,
                state as *mut WatcherState as isize,
            );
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
    hwnd: Arc<Mutex<isize>>,
    handle: Option<JoinHandle<()>>,
}

impl ClipboardWatcher {
    /// 启动监听线程，事件经 tx 送达。创建窗口失败时 handle 线程直接退出（事件通道关闭）。
    pub fn start(tx: Sender<ClipboardEvent>, initially_enabled: bool) -> Self {
        let enabled = Arc::new(AtomicBool::new(initially_enabled));
        let hwnd_slot: Arc<Mutex<isize>> = Arc::new(Mutex::new(0));
        let enabled_thread = enabled.clone();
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
                ffi::AddClipboardFormatListener(hwnd);
                let mut msg: ffi::MSG = std::mem::zeroed();
                while ffi::GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    ffi::TranslateMessage(&msg);
                    ffi::DispatchMessageW(&msg);
                }
                ffi::RemoveClipboardFormatListener(hwnd);
                let _ = Box::from_raw(state_ptr as *mut WatcherState);
            }
        });
        Self {
            enabled,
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

/// 写文本到剪贴板（CF_UNICODETEXT；覆盖旧内容）。
/// 自旧 `gui::ctl::clipboard_set_text` 迁移：写入前标记 own-write，防自身历史循环。
pub fn set_text(text: &str) -> Result<(), String> {
    crate::tools::cliphist::mark_own_write();
    let w = wide(text);
    unsafe {
        if ffi::OpenClipboard(0) == 0 {
            return Err(format!(
                "OpenClipboard 失败 ({})",
                crate::util::last_error()
            ));
        }
        let _ = ffi::EmptyClipboard();
        let bytes = w.len() * 2; // 含结尾 NUL（wide() 自带）
        let mem = ffi::GlobalAlloc(ffi::GMEM_MOVEABLE, bytes);
        if mem == 0 {
            let e = crate::util::last_error();
            ffi::CloseClipboard();
            return Err(format!("GlobalAlloc 失败 ({e})"));
        }
        let p = ffi::GlobalLock(mem);
        if p.is_null() {
            ffi::CloseClipboard();
            return Err("GlobalLock 失败".into());
        }
        std::ptr::copy_nonoverlapping(w.as_ptr(), p as *mut u16, w.len());
        ffi::GlobalUnlock(mem);
        if ffi::SetClipboardData(ffi::CF_UNICODETEXT, mem) == 0 {
            let e = crate::util::last_error();
            ffi::CloseClipboard();
            return Err(format!("SetClipboardData 失败 ({e})"));
        }
        ffi::CloseClipboard();
        Ok(())
    }
}

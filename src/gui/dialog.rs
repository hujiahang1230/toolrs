//! 模态输入对话框 (通用 N 字段输入)

use crate::ffi;
use crate::util::wide;

struct DlgState {
    edits: Vec<isize>,
    result: Option<Vec<String>>,
}

const IDOK_BTN: i32 = 1;
const IDCANCEL_BTN: i32 = 2;
const FIELD_ID_BASE: i32 = 100;

extern "system" fn dlg_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == ffi::WM_NCCREATE {
        let state = unsafe { *(lparam as *const *mut DlgState) };
        unsafe {
            ffi::SetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA, state as isize);
        }
        return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut DlgState;
    if ptr.is_null() {
        return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let st = unsafe { &mut *ptr };

    match msg {
        ffi::WM_COMMAND => {
            let id = (wparam as u32) & 0xFFFF;
            let code = ((wparam as u32) >> 16) as i32;
            if code == ffi::BN_CLICKED {
                if id == IDOK_BTN as u32 {
                    st.result = Some(st.edits.iter().map(|&h| crate::gui::ctl::get_text(h)).collect());
                    unsafe { ffi::DestroyWindow(hwnd) };
                } else if id == IDCANCEL_BTN as u32 {
                    st.result = None;
                    unsafe { ffi::DestroyWindow(hwnd) };
                }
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

/// 弹出模态输入对话框。fields: [(标签, 默认值), …]
/// 返回 Some(values) (点确定) 或 None (取消/关闭)
pub fn input_dialog(parent: isize, title: &str, fields: &[(&str, &str)]) -> Option<Vec<String>> {
    use crate::gui::ctl;

    let n = fields.len() as i32;
    let client_w = 400i32;
    let client_h = 74 + n * 58;
    let style = ffi::WS_OVERLAPPED | ffi::WS_CAPTION | ffi::WS_SYSMENU;

    let mut rc = ffi::RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    unsafe {
        ffi::AdjustWindowRectEx(&mut rc, style, ffi::FALSE, 0);
    }
    let outer_w = rc.right - rc.left;
    let outer_h = rc.bottom - rc.top;

    // 居中于父窗口
    let mut prc: ffi::RECT = unsafe { std::mem::zeroed() };
    unsafe { ffi::GetWindowRect(parent, &mut prc) };
    let x = prc.left + ((prc.right - prc.left) - outer_w) / 2;
    let y = prc.top + ((prc.bottom - prc.top) - outer_h) / 2;

    let state = Box::new(DlgState {
        edits: Vec::new(),
        result: None,
    });

    let class = wide("ToolRSInputDialog");
    let title_w = wide(title);
    let hwnd = unsafe {
        ffi::RegisterClassExW(&{
            let mut wc: ffi::WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<ffi::WNDCLASSEXW>() as u32;
            wc.lpFnWndProc = Some(dlg_proc);
            wc.hInstance = ffi::GetModuleHandleW(std::ptr::null());
            wc.hCursor = ffi::LoadCursorW(0, ffi::IDC_ARROW_RES as *const usize);
            wc.hbrBackground = ffi::GetStockObject(0); // WHITE_BRUSH
            wc.lpszClassName = class.as_ptr();
            wc
        });
        ffi::CreateWindowExW(
            0,
            class.as_ptr(),
            title_w.as_ptr(),
            style,
            x,
            y,
            outer_w,
            outer_h,
            parent,
            0,
            ffi::GetModuleHandleW(std::ptr::null()),
            Box::into_raw(state) as *mut std::os::raw::c_void,
        )
    };
    if hwnd == 0 {
        return None;
    }

    // 创建子控件 (state 指针已固定在 Box 中)
    let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut DlgState;
    let st = unsafe { &mut *ptr };
    for (i, (label, default)) in fields.iter().enumerate() {
        let fy = 14 + i as i32 * 58;
        ctl::label(hwnd, label, 16, fy, client_w - 32, 18);
        let e = ctl::edit_line(hwnd, FIELD_ID_BASE + i as i32, 16, fy + 20, client_w - 32, 24, false);
        if !default.is_empty() {
            ctl::set_text(e, default);
        }
        st.edits.push(e);
    }
    let by = client_h - 40;
    let ok = ctl::button(hwnd, "确定", IDOK_BTN, client_w - 190, by, 84, 28);
    let cancel = ctl::button(hwnd, "取消", IDCANCEL_BTN, client_w - 98, by, 84, 28);
    let _ = (ok, cancel);

    // 禁用父窗口 → 模态
    unsafe {
        ffi::EnableWindow(parent, ffi::FALSE);
        ffi::ShowWindow(hwnd, ffi::SW_SHOW);
        ffi::SetFocus(hwnd);

        let mut msg: ffi::MSG = std::mem::zeroed();
        while ffi::GetMessageW(&mut msg, 0, 0, 0) > 0 {
            ffi::TranslateMessage(&msg);
            ffi::DispatchMessageW(&msg);
        }
        ffi::EnableWindow(parent, ffi::TRUE);
        ffi::SetForegroundWindow(parent);
    }

    // 对话框已销毁，回收 state
    let st = unsafe { Box::from_raw(ptr) };
    st.result
}

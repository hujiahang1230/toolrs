//! shot — 多功能截图工具
//!
//! 支持: 全屏(虚拟屏幕) / 活动窗口 / 交互式框选 / 指定区域 / 单显示器，
//! 延迟拍摄、PNG/BMP 输出、剪贴板复制、包含鼠标指针。
//! 坐标约定 (v0.3 4.9): 全部为物理像素 — 进程为逐监视器 V2 DPI 感知
//! (main 设置), GetSystemMetrics/GetWindowRect/GetCursorPos/屏幕 DC
//! 返回的即物理值, 四种模式在高 DPI 下无需额外换算。

use crate::platform::windows::ffi;
use crate::png;
use crate::util::*;
use std::os::raw::c_void;

// ---------------------------------------------------------------------------
// 数据结构
// ---------------------------------------------------------------------------

/// 采集到的图像: top-down,每像素4字节 BGRA
#[derive(Clone)]
pub struct Shot {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
    pub title: Option<String>, // 活动窗口标题 (仅 active 模式)
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn dib_info(w: i32, h: i32) -> ffi::BITMAPINFO {
    ffi::BITMAPINFO {
        bmiHeader: ffi::BITMAPINFOHEADER {
            biSize: 40,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: ffi::BI_RGB,
            biSizeImage: (w * h * 4) as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [0],
    }
}

// ---------------------------------------------------------------------------
// 屏幕采集 (DIB Section + BitBlt)
// ---------------------------------------------------------------------------

struct Capture {
    w: i32,
    h: i32,
    screen_dc: isize,
    mem_dc: isize,
    dib: isize,
    old_obj: isize,
    bits: *mut u8,
}

impl Capture {
    /// 采集屏幕矩形区域 (x,y 可为负 — 虚拟屏幕坐标)
    fn new(x: i32, y: i32, w: i32, h: i32) -> Result<Self, String> {
        if w <= 0 || h <= 0 {
            return Err(format!("无效的采集尺寸 {w}×{h}"));
        }
        unsafe {
            let screen_dc = ffi::GetDC(0);
            if screen_dc == 0 {
                return Err("获取屏幕 DC 失败".into());
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let info = dib_info(w, h);
            let dib = ffi::CreateDIBSection(screen_dc, &info, ffi::DIB_RGB_COLORS, &mut bits, 0, 0);
            if dib == 0 || bits.is_null() {
                ffi::ReleaseDC(0, screen_dc);
                return Err("创建 DIB Section 失败".into());
            }
            let mem_dc = ffi::CreateCompatibleDC(screen_dc);
            if mem_dc == 0 {
                ffi::DeleteObject(dib);
                ffi::ReleaseDC(0, screen_dc);
                return Err("创建兼容 DC 失败".into());
            }
            let old_obj = ffi::SelectObject(mem_dc, dib);
            if ffi::BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, ffi::SRCCOPY) == 0 {
                ffi::SelectObject(mem_dc, old_obj);
                ffi::DeleteObject(dib);
                ffi::DeleteDC(mem_dc);
                ffi::ReleaseDC(0, screen_dc);
                return Err("屏幕截取 (BitBlt) 失败".into());
            }
            Ok(Capture {
                w,
                h,
                screen_dc,
                mem_dc,
                dib,
                old_obj,
                bits: bits as *mut u8,
            })
        }
    }

    /// 用屏幕内容覆盖当前位图 (PrintWindow 失败时的回退)
    fn refill_from_screen(&self, x: i32, y: i32) {
        unsafe {
            ffi::BitBlt(
                self.mem_dc,
                0,
                0,
                self.w,
                self.h,
                self.screen_dc,
                x,
                y,
                ffi::SRCCOPY,
            );
        }
    }

    fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }

    fn is_all_black(&self) -> bool {
        self.pixels()
            .chunks_exact(4)
            .all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0)
    }

    /// 将鼠标指针绘制到位图 (origin = 采集区域的屏幕坐标)
    fn draw_cursor(&mut self, origin_x: i32, origin_y: i32) {
        unsafe {
            let mut ci: ffi::CURSORINFO = std::mem::zeroed();
            ci.cbSize = std::mem::size_of::<ffi::CURSORINFO>() as u32;
            if ffi::GetCursorInfo(&mut ci) == 0
                || ci.flags & ffi::CURSOR_SHOWING == 0
                || ci.hCursor == 0
            {
                return;
            }
            let mut ii: ffi::ICONINFO = std::mem::zeroed();
            if ffi::GetIconInfo(ci.hCursor, &mut ii) == 0 {
                return;
            }
            let x = ci.ptScreenPos.x - origin_x - ii.xHotspot as i32;
            let y = ci.ptScreenPos.y - origin_y - ii.yHotspot as i32;
            ffi::DrawIconEx(self.mem_dc, x, y, ci.hCursor, 0, 0, 0, 0, ffi::DI_NORMAL);
            if ii.hbmColor != 0 {
                ffi::DeleteObject(ii.hbmColor);
            }
            if ii.hbmMask != 0 {
                ffi::DeleteObject(ii.hbmMask);
            }
        }
    }

    fn to_shot(&self, title: Option<String>) -> Shot {
        Shot {
            w: self.w,
            h: self.h,
            bgra: self.pixels().to_vec(),
            title,
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            ffi::SelectObject(self.mem_dc, self.old_obj);
            ffi::DeleteObject(self.dib);
            ffi::DeleteDC(self.mem_dc);
            ffi::ReleaseDC(0, self.screen_dc);
        }
    }
}

// ---------------------------------------------------------------------------
// 显示器枚举
// ---------------------------------------------------------------------------

pub struct Monitor {
    pub rect: ffi::RECT,
    pub device: String,
    pub primary: bool,
}

extern "system" fn enum_monitor_proc(
    hmon: isize,
    _hdc: isize,
    _rc: *const ffi::RECT,
    data: isize,
) -> ffi::BOOL {
    let out = unsafe { &mut *(data as *mut Vec<Monitor>) };
    let mut mi: ffi::MONITORINFOEXW = unsafe { std::mem::zeroed() };
    mi.cbSize = std::mem::size_of::<ffi::MONITORINFOEXW>() as u32;
    if unsafe { ffi::GetMonitorInfoW(hmon, &mut mi) } != 0 {
        out.push(Monitor {
            rect: mi.rcMonitor,
            device: wbuf(&mi.szDevice),
            primary: mi.dwFlags & 0x1 != 0,
        });
    }
    ffi::TRUE
}

pub fn monitors() -> Vec<Monitor> {
    let mut out: Vec<Monitor> = Vec::new();
    unsafe {
        ffi::EnumDisplayMonitors(
            0,
            std::ptr::null(),
            Some(enum_monitor_proc),
            &mut out as *mut Vec<Monitor> as isize,
        );
    }
    out
}

pub fn virtual_rect() -> ffi::RECT {
    unsafe {
        ffi::RECT {
            left: ffi::GetSystemMetrics(ffi::SM_XVIRTUALSCREEN),
            top: ffi::GetSystemMetrics(ffi::SM_YVIRTUALSCREEN),
            right: ffi::GetSystemMetrics(ffi::SM_XVIRTUALSCREEN)
                + ffi::GetSystemMetrics(ffi::SM_CXVIRTUALSCREEN),
            bottom: ffi::GetSystemMetrics(ffi::SM_YVIRTUALSCREEN)
                + ffi::GetSystemMetrics(ffi::SM_CYVIRTUALSCREEN),
        }
    }
}

// ---------------------------------------------------------------------------
// 活动窗口采集
// ---------------------------------------------------------------------------

fn window_title(hwnd: isize) -> String {
    unsafe {
        let len = ffi::GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = ffi::GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return String::new();
        }
        wbuf(&buf[..n as usize])
    }
}

struct ActiveWindowSearch {
    own_pid: u32,
    found: isize,
}

extern "system" fn enum_active_window_proc(hwnd: isize, data: isize) -> ffi::BOOL {
    let search = unsafe { &mut *(data as *mut ActiveWindowSearch) };
    if search.found != 0 || hwnd == 0 {
        return if search.found != 0 {
            ffi::FALSE
        } else {
            ffi::TRUE
        };
    }
    unsafe {
        if ffi::IsWindowVisible(hwnd) == 0 || ffi::IsIconic(hwnd) != 0 {
            return ffi::TRUE;
        }
        let mut pid = 0u32;
        ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == search.own_pid || ffi::GetWindowTextLengthW(hwnd) <= 0 {
            return ffi::TRUE;
        }
        let mut rect: ffi::RECT = std::mem::zeroed();
        if ffi::GetWindowRect(hwnd, &mut rect) == 0
            || rect.right - rect.left <= 0
            || rect.bottom - rect.top <= 0
        {
            return ffi::TRUE;
        }
        search.found = hwnd;
        // EnumWindows遇到 FALSE 会停止枚举。
        ffi::FALSE
    }
}

/// 点击“活动窗口”后 ToolRS 自己可能已经是前台窗口，因此显式排除本进程。
fn active_window() -> isize {
    unsafe {
        let foreground = ffi::GetForegroundWindow();
        if foreground != 0 {
            let mut pid = 0u32;
            ffi::GetWindowThreadProcessId(foreground, &mut pid);
            if pid != ffi::GetCurrentProcessId() {
                return foreground;
            }
        }
        let mut search = ActiveWindowSearch {
            own_pid: ffi::GetCurrentProcessId(),
            found: 0,
        };
        ffi::EnumWindows(
            Some(enum_active_window_proc),
            &mut search as *mut ActiveWindowSearch as isize,
        );
        search.found
    }
}

/// 截取整块虚拟屏幕 (所有显示器)
pub fn capture_full(with_cursor: bool) -> Result<Shot, String> {
    let v = virtual_rect();
    capture_rect(
        v.left,
        v.top,
        v.right - v.left,
        v.bottom - v.top,
        with_cursor,
    )
}

/// 截取屏幕任意矩形区域 (虚拟桌面坐标, 可为负)
pub fn capture_rect(x: i32, y: i32, w: i32, h: i32, with_cursor: bool) -> Result<Shot, String> {
    let mut cap = Capture::new(x, y, w, h)?;
    if with_cursor {
        cap.draw_cursor(x, y);
    }
    Ok(cap.to_shot(None))
}

pub fn capture_active(with_cursor: bool) -> Result<Shot, String> {
    unsafe {
        let hwnd = active_window();
        if hwnd == 0 {
            return Err("无法获取其他应用的前台窗口，请先切换到目标窗口".into());
        }
        if ffi::IsWindowVisible(hwnd) == 0 {
            return Err("前台窗口不可见".into());
        }
        if ffi::IsIconic(hwnd) != 0 {
            return Err("前台窗口已最小化，请先还原窗口".into());
        }
        let title = window_title(hwnd);

        // 优先使用 DWM 可见边界 (排除 Win10+ 的隐形边框)
        let mut rc: ffi::RECT = std::mem::zeroed();
        let hr = ffi::DwmGetWindowAttribute(
            hwnd,
            ffi::DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rc as *mut ffi::RECT as *mut c_void,
            std::mem::size_of::<ffi::RECT>() as u32,
        );
        if hr < 0 && ffi::GetWindowRect(hwnd, &mut rc) == 0 {
            return Err(format!("获取窗口位置失败: {}", last_error()));
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w <= 0 || h <= 0 {
            return Err("窗口尺寸无效".into());
        }

        let mut cap = Capture::new(rc.left, rc.top, w, h)?;

        // PrintWindow 可捕获被遮挡的窗口；失败或全黑则保留屏幕截取
        let printed = ffi::PrintWindow(hwnd, cap.mem_dc, ffi::PW_RENDERFULLCONTENT);
        if printed == 0 || cap.is_all_black() {
            cap.refill_from_screen(rc.left, rc.top);
        }

        if with_cursor {
            cap.draw_cursor(rc.left, rc.top);
        }
        Ok(cap.to_shot(Some(title)))
    }
}

// ---------------------------------------------------------------------------
// 交互式框选 (全屏覆盖窗口 + 冻结画面)
// ---------------------------------------------------------------------------

struct OverlayState {
    cap: Capture,
    origin: (i32, i32), // 覆盖窗口在虚拟屏幕中的位置
    w: i32,
    h: i32,
    drag: bool,
    start: ffi::POINT,
    cur: ffi::POINT,
    result: Option<ffi::RECT>,
    cancelled: bool,
}

fn mouse_point(lp: isize) -> ffi::POINT {
    ffi::POINT {
        x: (lp as u32 & 0xFFFF) as u16 as i16 as i32,
        y: ((lp as u32 >> 16) & 0xFFFF) as u16 as i16 as i32,
    }
}

fn normalize_rect(a: ffi::POINT, b: ffi::POINT) -> ffi::RECT {
    ffi::RECT {
        left: a.x.min(b.x),
        top: a.y.min(b.y),
        right: a.x.max(b.x),
        bottom: a.y.max(b.y),
    }
}

fn text_out_shadowed(hdc: isize, x: i32, y: i32, text: &str) {
    let t = wide(text);
    let n = (t.len() - 1) as i32;
    unsafe {
        // 黑色阴影
        ffi::SetTextColor(hdc, rgb(0, 0, 0));
        ffi::TextOutW(hdc, x + 1, y + 1, t.as_ptr(), n);
        // 白色主体
        ffi::SetTextColor(hdc, rgb(255, 255, 255));
        ffi::TextOutW(hdc, x, y, t.as_ptr(), n);
    }
}

fn paint_overlay(hwnd: isize, st: &mut OverlayState) {
    unsafe {
        let mut ps: ffi::PAINTSTRUCT = std::mem::zeroed();
        let hdc = ffi::BeginPaint(hwnd, &mut ps);
        if hdc == 0 {
            return;
        }
        // 冻结的屏幕画面
        ffi::BitBlt(hdc, 0, 0, st.w, st.h, st.cap.mem_dc, 0, 0, ffi::SRCCOPY);
        ffi::SetBkMode(hdc, ffi::TRANSPARENT);
        let old_font = ffi::SelectObject(hdc, ffi::GetStockObject(ffi::DEFAULT_GUI_FONT));
        text_out_shadowed(hdc, 12, 10, "拖拽框选截图区域  |  Esc 或右键取消");

        // 当前选择框
        let sel = if st.drag {
            Some(normalize_rect(st.start, st.cur))
        } else {
            None
        };
        if let Some(r) = sel {
            let pen = ffi::CreatePen(ffi::PS_SOLID, 2, rgb(255, 255, 255));
            let old_pen = ffi::SelectObject(hdc, pen);
            let old_brush = ffi::SelectObject(hdc, ffi::GetStockObject(ffi::NULL_BRUSH));
            ffi::Rectangle(hdc, r.left, r.top, r.right, r.bottom);
            ffi::SelectObject(hdc, old_brush);
            ffi::SelectObject(hdc, old_pen);
            ffi::DeleteObject(pen);

            let label = format!("{} × {}", r.right - r.left, r.bottom - r.top);
            let ly = if r.bottom + 24 < st.h {
                r.bottom + 8
            } else {
                (r.top - 24).max(4)
            };
            text_out_shadowed(hdc, r.left + 8, ly, &label);
        }

        ffi::SelectObject(hdc, old_font);
        ffi::EndPaint(hwnd, &mut ps);
    }
}

extern "system" fn overlay_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == ffi::WM_NCCREATE {
        // CREATESTRUCTW.lpCreateParams 位于首字段；lparam 本身不是状态指针。
        if lparam == 0 {
            return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        let state = unsafe { *(lparam as *const *mut OverlayState) };
        if state.is_null() {
            return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        unsafe {
            ffi::SetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA, state as isize);
        }
        return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let state_ptr =
        unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut OverlayState;
    if state_ptr.is_null() {
        return unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let st = unsafe { &mut *state_ptr };

    match msg {
        ffi::WM_PAINT => {
            paint_overlay(hwnd, st);
            0
        }
        ffi::WM_LBUTTONDOWN => {
            st.drag = true;
            st.start = mouse_point(lparam);
            st.cur = st.start;
            unsafe {
                ffi::SetCapture(hwnd);
                ffi::InvalidateRect(hwnd, std::ptr::null(), ffi::FALSE);
                ffi::UpdateWindow(hwnd);
            }
            0
        }
        ffi::WM_MOUSEMOVE => {
            if st.drag {
                st.cur = mouse_point(lparam);
                unsafe {
                    ffi::InvalidateRect(hwnd, std::ptr::null(), ffi::FALSE);
                    ffi::UpdateWindow(hwnd);
                }
            }
            0
        }
        ffi::WM_LBUTTONUP => {
            if st.drag {
                st.drag = false;
                st.cur = mouse_point(lparam);
                unsafe { ffi::ReleaseCapture() };
                let r = normalize_rect(st.start, st.cur);
                if r.right - r.left >= 2 && r.bottom - r.top >= 2 {
                    st.result = Some(r);
                    unsafe { ffi::DestroyWindow(hwnd) };
                } else {
                    // 太小的框选视为无效，继续等待
                    unsafe {
                        ffi::InvalidateRect(hwnd, std::ptr::null(), ffi::FALSE);
                        ffi::UpdateWindow(hwnd);
                    }
                }
            }
            0
        }
        ffi::WM_RBUTTONDOWN => {
            st.cancelled = true;
            unsafe { ffi::DestroyWindow(hwnd) };
            0
        }
        ffi::WM_KEYDOWN => {
            if wparam == ffi::VK_ESCAPE {
                st.cancelled = true;
                unsafe { ffi::DestroyWindow(hwnd) };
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

pub fn capture_region_interactive(with_cursor: bool) -> Result<Shot, String> {
    let v = virtual_rect();
    let mut state = Box::new(OverlayState {
        cap: Capture::new(v.left, v.top, v.right - v.left, v.bottom - v.top)?,
        origin: (v.left, v.top),
        w: v.right - v.left,
        h: v.bottom - v.top,
        drag: false,
        start: ffi::POINT { x: 0, y: 0 },
        cur: ffi::POINT { x: 0, y: 0 },
        result: None,
        cancelled: false,
    });

    unsafe {
        let class = wide("toolrs.shot.overlay");
        let hinst = ffi::GetModuleHandleW(std::ptr::null());
        let mut wc: ffi::WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<ffi::WNDCLASSEXW>() as u32;
        wc.lpFnWndProc = Some(overlay_proc);
        wc.hInstance = hinst;
        wc.hCursor = ffi::LoadCursorW(0, ffi::IDC_CROSS as *const usize);
        wc.lpszClassName = class.as_ptr();
        ffi::RegisterClassExW(&wc); // 若已注册则失败，可忽略

        let hwnd = ffi::CreateWindowExW(
            ffi::WS_EX_TOPMOST | ffi::WS_EX_TOOLWINDOW,
            class.as_ptr(),
            std::ptr::null(),
            ffi::WS_POPUP,
            state.origin.0,
            state.origin.1,
            state.w,
            state.h,
            0,
            0,
            hinst,
            &mut *state as *mut OverlayState as *mut c_void,
        );
        if hwnd == 0 {
            return Err(format!("创建覆盖窗口失败: {}", last_error()));
        }
        // 显示并激活窗口 — 激活后才能接收 ESC 按键
        ffi::ShowWindow(hwnd, ffi::SW_SHOW);
        ffi::SetForegroundWindow(hwnd);

        let mut msg: ffi::MSG = std::mem::zeroed();
        let mut message_error = None;
        loop {
            let ret = ffi::GetMessageW(&mut msg, 0, 0, 0);
            if ret == 0 {
                break;
            }
            if ret < 0 {
                // GetMessageW 返回 -1 是消息循环错误，不能把它误报为用户取消。
                message_error = Some(format!("获取截图覆盖窗口消息失败: {}", last_error()));
                if ffi::IsWindow(hwnd) != 0 {
                    ffi::DestroyWindow(hwnd);
                }
                break;
            }
            ffi::TranslateMessage(&msg);
            ffi::DispatchMessageW(&msg);
        }
        if let Some(error) = message_error {
            return Err(error);
        }
    }

    if state.cancelled || state.result.is_none() {
        return Err("已取消".into());
    }
    let r = state.result.unwrap();
    let sx = state.origin.0 + r.left;
    let sy = state.origin.1 + r.top;
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    drop(state); // 释放冻结位图

    let mut cap = Capture::new(sx, sy, w, h)?;
    if with_cursor {
        cap.draw_cursor(sx, sy);
    }
    Ok(cap.to_shot(None))
}

// ---------------------------------------------------------------------------
// 编码输出
// ---------------------------------------------------------------------------

pub fn shot_to_png(shot: &Shot) -> Vec<u8> {
    let mut rgb_buf = Vec::with_capacity((shot.w * shot.h * 3) as usize);
    for p in shot.bgra.chunks_exact(4) {
        rgb_buf.push(p[2]); // R
        rgb_buf.push(p[1]); // G
        rgb_buf.push(p[0]); // B
    }
    png::encode_png(shot.w as u32, shot.h as u32, &rgb_buf)
}

pub fn shot_to_bmp(shot: &Shot) -> Vec<u8> {
    let w = shot.w as usize;
    let h = shot.h as usize;
    let row_out = (w * 3 + 3) & !3; //24bpp 行按4字节对齐
    let img_size = row_out * h;
    let file_size = 14 + 40 + img_size;
    let mut out = Vec::with_capacity(file_size);

    // BITMAPFILEHEADER (14字节)
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());

    // BITMAPINFOHEADER (40字节, bottom-up)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes()); // bpp
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(img_size as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes()); //72 DPI
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    // 像素: 自下而上, BGR + 行填充
    let pad = row_out - w * 3;
    for y in (0..h).rev() {
        let row = &shot.bgra[y * w * 4..(y + 1) * w * 4];
        for p in row.chunks_exact(4) {
            out.push(p[0]); // B
            out.push(p[1]); // G
            out.push(p[2]); // R
        }
        out.resize(out.len() + pad, 0);
    }
    out
}

pub fn copy_to_clipboard(shot: &Shot) -> Result<(), String> {
    let w = shot.w as usize;
    let h = shot.h as usize;
    let stride = w.checked_mul(4).ok_or_else(|| "截图尺寸过大".to_string())?;
    let image_size = stride
        .checked_mul(h)
        .ok_or_else(|| "截图尺寸过大".to_string())?;
    if image_size > u32::MAX as usize {
        return Err("截图尺寸超过 CF_DIB 支持范围".into());
    }
    let size = 40usize
        .checked_add(image_size)
        .ok_or_else(|| "截图尺寸过大".to_string())?;

    unsafe {
        let hmem = ffi::GlobalAlloc(ffi::GMEM_MOVEABLE, size);
        if hmem == 0 {
            return Err("分配剪贴板内存失败".into());
        }
        let p = ffi::GlobalLock(hmem);
        if p.is_null() {
            ffi::GlobalFree(hmem);
            return Err("锁定剪贴板内存失败".into());
        }
        let dst = std::slice::from_raw_parts_mut(p as *mut u8, size);

        // BITMAPINFOHEADER — bottom-up (正高度, 最大兼容性)
        let hdr = ffi::BITMAPINFOHEADER {
            biSize: 40,
            biWidth: shot.w,
            biHeight: shot.h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: ffi::BI_RGB,
            biSizeImage: image_size as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let hdr_bytes =
            std::slice::from_raw_parts(&hdr as *const ffi::BITMAPINFOHEADER as *const u8, 40);
        dst[..40].copy_from_slice(hdr_bytes);

        // 像素自下而上复制, alpha 置255
        for row in 0..h {
            let src_y = h - 1 - row;
            for (i, px) in shot.bgra[src_y * stride..(src_y + 1) * stride]
                .chunks_exact(4)
                .enumerate()
            {
                let o = 40 + row * stride + i * 4;
                dst[o] = px[0];
                dst[o + 1] = px[1];
                dst[o + 2] = px[2];
                dst[o + 3] = 255;
            }
        }
        ffi::GlobalUnlock(hmem);

        if ffi::OpenClipboard(0) == 0 {
            let error = last_error();
            ffi::GlobalFree(hmem);
            return Err(format!("打开剪贴板失败: {error}"));
        }
        if ffi::EmptyClipboard() == 0 {
            let error = last_error();
            ffi::CloseClipboard();
            ffi::GlobalFree(hmem);
            return Err(format!("清空剪贴板失败: {error}"));
        }
        if ffi::SetClipboardData(ffi::CF_DIB, hmem) == 0 {
            let error = last_error();
            ffi::CloseClipboard();
            ffi::GlobalFree(hmem);
            return Err(format!("设置剪贴板数据失败: {error}"));
        }
        // 成功后系统接管 hmem, 不可再 Free
        ffi::CloseClipboard();
    }
    Ok(())
}

pub fn default_filename(bmp: bool) -> String {
    let stamp = local_time_string(unix_now());
    let digits: String = stamp.chars().filter(|c| c.is_ascii_digit()).collect();
    // "20261220" + "113000" (本地日期时间)
    let name = if digits.len() >= 14 {
        format!("shot_{}_{}", &digits[..8], &digits[8..14])
    } else {
        format!("shot_{}", unix_now())
    };
    if bmp {
        format!("{name}.bmp")
    } else {
        format!("{name}.png")
    }
}

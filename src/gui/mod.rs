//! ToolRS GUI 主框架: 主窗口 / 侧边导航 / 页面切换 / 消息分发

pub mod ctl;
pub mod dialog;
mod page_files;
mod page_help;
mod page_net;
mod page_proc;
mod page_reg;
mod page_svc;
mod page_shot;
mod page_sys;

use crate::ffi;
use crate::util::wide;

// ---------------------------------------------------------------------------
// 布局与控制 ID
// ---------------------------------------------------------------------------

pub const CLIENT_W: i32 = 1040;
pub const CLIENT_H: i32 = 700;
pub const CX: i32 = 128; // 内容区 x (侧边栏8 + 宽112 + 间距8)
pub const CY: i32 = 8;
pub const CW: i32 = 904; // 内容区宽 = 1040 - 128 - 8
pub const CH: i32 = 684; // 内容区高 = 700 - 16

const NAV_X: i32 = 8;
const NAV_Y: i32 = 8;
const NAV_W: i32 = 112;
const NAV_H: i32 = 34;
const NAV_GAP: i32 = 6;

const NAV_LABELS: [&str; 8] = ["系统", "进程", "服务", "网络", "注册表", "截图", "文件", "帮助"];

const ID_NAV_BASE: u32 = 100;

// 系统页
const ID_SYS_REFRESH: i32 = 110;
// 进程页
const ID_PS_REFRESH: i32 = 120;
const ID_PS_KILL: i32 = 121;
const ID_PS_FILTER: i32 = 122;
// 服务页
const ID_SVC_REFRESH: i32 = 130;
const ID_SVC_QUERY: i32 = 131;
const ID_SVC_START: i32 = 132;
const ID_SVC_STOP: i32 = 133;
const ID_SVC_FILTER: i32 = 134;
// 网络页
const ID_NET_REFRESH: i32 = 140;
const ID_NET_PROBE: i32 = 141;
const ID_NET_HOST: i32 = 142;
const ID_NET_PORT: i32 = 143;
// 注册表页
const ID_REG_OPEN: i32 = 150;
const ID_REG_UP: i32 = 151;
const ID_REG_REFRESH: i32 = 152;
const ID_REG_DELVAL: i32 = 153;
const ID_REG_NEWSZ: i32 = 154;
const ID_REG_NEWDW: i32 = 155;
const ID_REG_PATH: i32 = 156;
// 截图页
const ID_SHOT_FULL: i32 = 160;
const ID_SHOT_ACTIVE: i32 = 161;
const ID_SHOT_REGION: i32 = 162;
const ID_SHOT_MON: i32 = 163;
const ID_SHOT_MONCOMBO: i32 = 164;
const ID_SHOT_DELAY: i32 = 165;
const ID_SHOT_CURSOR: i32 = 166;
const ID_SHOT_SAVE: i32 = 167;
const ID_SHOT_CLIP: i32 = 168;
const ID_SHOT_PREVIEW: i32 = 169;
// 文件页
const ID_F_HASHBROWSE: i32 = 170;
const ID_F_HASH: i32 = 171;
const ID_F_HASHFILE: i32 = 172;
const ID_F_HASHRESULT: i32 = 173;
const ID_F_HOSTREFRESH: i32 = 174;
const ID_F_HOSTS: i32 = 175;
const ID_F_ENVREFRESH: i32 = 176;
const ID_F_ENV: i32 = 177;
// 列表视图
const ID_LV_SYS: i32 = 180;
const ID_LV_DISK: i32 = 181;
const ID_LV_WHO: i32 = 182;
const ID_LV_PS: i32 = 183;
const ID_LV_SVC: i32 = 184;
const ID_LV_AD: i32 = 185;
const ID_LV_TCP: i32 = 186;
const ID_LV_REG_SUB: i32 = 187;
const ID_LV_REG_VAL: i32 = 188;

// ---------------------------------------------------------------------------
// App 状态
// ---------------------------------------------------------------------------

pub struct App {
    pub active: usize,
    sys: page_sys::Page,
    ps: page_proc::Page,
    svc: page_svc::Page,
    net: page_net::Page,
    reg: page_reg::Page,
    shot: page_shot::Page,
    files: page_files::Page,
    help: page_help::Page,
}

impl App {
    fn new(main: isize) -> Self {
        // 侧边导航 (句柄仅创建时使用, 无需保存)
        for (i, label) in NAV_LABELS.iter().enumerate() {
            let y = NAV_Y + i as i32 * (NAV_H + NAV_GAP);
            ctl::button(main, label, (ID_NAV_BASE + i as u32) as i32, NAV_X, y, NAV_W, NAV_H);
        }

        // 页面 (控件先全部创建, 随后隐藏非活动页)
        let mut app = Self {
            active: 0,
            sys: page_sys::Page::create(main),
            ps: page_proc::Page::create(main),
            svc: page_svc::Page::create(main),
            net: page_net::Page::create(main),
            reg: page_reg::Page::create(main),
            shot: page_shot::Page::create(main),
            files: page_files::Page::create(main),
            help: page_help::Page::create(main),
        };
        app.show_page(0);
        app
    }

    fn page_ctrls(&self) -> [&Vec<isize>; 8] {
        [
            &self.sys.ctrls,
            &self.ps.ctrls,
            &self.svc.ctrls,
            &self.net.ctrls,
            &self.reg.ctrls,
            &self.shot.ctrls,
            &self.files.ctrls,
            &self.help.ctrls,
        ]
    }

    fn show_page(&mut self, idx: usize) {
        let lists = self.page_ctrls();
        for (i, list) in lists.iter().enumerate() {
            for &h in list.iter() {
                ctl::show(h, i == idx);
            }
        }
        // 导航按钮高亮态 (选中项加粗不可行 — 保持平面)
        self.active = idx;
        match idx {
            0 => self.sys.refresh(),
            1 => self.ps.refresh(),
            2 => self.svc.refresh(),
            3 => self.net.refresh(),
            4 => self.reg.refresh(),
            7 => {}
            _ => {}
        }
    }

    fn command(&mut self, id: u32, code: i32) {
        if (ID_NAV_BASE..ID_NAV_BASE + 8).contains(&id) {
            self.show_page((id - ID_NAV_BASE) as usize);
            return;
        }
        match id as i32 {
            ID_SYS_REFRESH => self.sys.refresh(),
            ID_PS_REFRESH => self.ps.refresh(),
            ID_PS_KILL => self.ps.kill(),
            ID_SVC_REFRESH => self.svc.refresh(),
            ID_SVC_QUERY => self.svc.query(),
            ID_SVC_START => self.svc.start(),
            ID_SVC_STOP => self.svc.stop(),
            ID_NET_REFRESH => self.net.refresh(),
            ID_NET_PROBE => self.net.probe(),
            ID_REG_OPEN => self.reg.open_from_edit(),
            ID_REG_UP => self.reg.go_up(),
            ID_REG_REFRESH => self.reg.refresh(),
            ID_REG_DELVAL => self.reg.delete_value(),
            ID_REG_NEWSZ => self.reg.new_sz(),
            ID_REG_NEWDW => self.reg.new_dword(),
            ID_SHOT_FULL => self.shot.capture_full(),
            ID_SHOT_ACTIVE => self.shot.capture_active(),
            ID_SHOT_REGION => self.shot.capture_region(),
            ID_SHOT_MON => self.shot.capture_mon(),
            ID_SHOT_SAVE => self.shot.save(),
            ID_SHOT_CLIP => self.shot.copy(),
            ID_F_HASHBROWSE => self.files.browse_hash(),
            ID_F_HASH => self.files.hash_file(),
            ID_F_HOSTREFRESH => self.files.refresh_hosts(),
            ID_F_ENVREFRESH => self.files.refresh_env(),
            _ => {
                let _ = code;
            }
        }
    }

    fn notify(&mut self, id: i32, code: i32) {
        // 注册表: 双击子键进入
        if id == ID_LV_REG_SUB && (code == ffi::NM_DBLCLK || code == ffi::LVN_ITEMACTIVATE) {
            self.reg.enter_subkey();
        }
    }
}

// ---------------------------------------------------------------------------
// 主窗口过程
// ---------------------------------------------------------------------------

extern "system" fn main_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        ffi::WM_COMMAND => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                let id = (wparam as u32) & 0xFFFF;
                let code = ((wparam as u32) >> 16) as i32;
                unsafe { &mut *ptr }.command(id, code);
            }
            0
        }
        ffi::WM_NOTIFY => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() && lparam != 0 {
                let hdr = unsafe { &*(lparam as *const ffi::NMHDR) };
                unsafe { &mut *ptr }.notify(hdr.idFrom as i32, hdr.code);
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

// ---------------------------------------------------------------------------
// 入口
// ---------------------------------------------------------------------------

pub fn run() {
    let class = wide("ToolRSMainClass");
    let hinst = unsafe { ffi::GetModuleHandleW(std::ptr::null()) };

    unsafe {
        let mut wc: ffi::WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<ffi::WNDCLASSEXW>() as u32;
        wc.lpFnWndProc = Some(main_proc);
        wc.hInstance = hinst;
        wc.hIcon = ffi::LoadIconW(0, ffi::IDI_APPLICATION_RES as *const usize);
        wc.hCursor = ffi::LoadCursorW(0, ffi::IDC_ARROW_RES as *const usize);
        wc.hbrBackground = ffi::GetStockObject(0); // WHITE_BRUSH
        wc.lpszClassName = class.as_ptr();
        ffi::RegisterClassExW(&wc);
    }

    let style = ffi::WS_OVERLAPPED | ffi::WS_CAPTION | ffi::WS_SYSMENU | ffi::WS_MINIMIZEBOX;
    let mut rc = ffi::RECT {
        left: 0,
        top: 0,
        right: CLIENT_W,
        bottom: CLIENT_H,
    };
    unsafe { ffi::AdjustWindowRectEx(&mut rc, style, ffi::FALSE, 0) };
    let outer_w = rc.right - rc.left;
    let outer_h = rc.bottom - rc.top;
    let cw_default = 0x8000_0000u32 as i32; // CW_USEDEFAULT

    let title = wide("ToolRS 工具集");
    let hwnd = unsafe {
        ffi::CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
            cw_default,
            cw_default,
            outer_w,
            outer_h,
            0,
            0,
            hinst,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return;
    }

    // 初始化应用状态与控件
    let app = Box::new(App::new(hwnd));
    let raw = Box::into_raw(app);
    unsafe { ffi::SetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA, raw as isize) };
    let _ = raw; // App::new 已完成初始化

    unsafe {
        ffi::ShowWindow(hwnd, ffi::SW_SHOW);
        ffi::UpdateWindow(hwnd);
    }

    // 消息循环
    unsafe {
        let mut msg: ffi::MSG = std::mem::zeroed();
        while ffi::GetMessageW(&mut msg, 0, 0, 0) > 0 {
            ffi::TranslateMessage(&msg);
            ffi::DispatchMessageW(&msg);
        }
        // 回收 App (窗口已销毁)
        let _ = Box::from_raw(raw);
    }
}

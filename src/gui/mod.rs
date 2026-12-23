//! ToolRS GUI 主框架: 主窗口 / 侧边导航 / 页面切换 / 消息分发

pub mod ctl;
pub mod dialog;
pub mod task;
mod page_apps;
mod page_files;
mod page_finder;
mod page_help;
mod page_net;
mod page_netkit;
mod page_privacy;
mod page_proc;
mod page_reg;
mod page_svc;
mod page_shot;
mod page_startup;
mod page_users;
mod page_cliphist;
mod page_errcode;
mod page_hosts;
mod page_shutdown;
mod page_du;
mod page_dup;
mod page_perf;
mod page_unlock;
mod page_rename;
mod page_sys;
mod page_texttool;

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
pub const MIN_CLIENT_W: i32 = 800; // 可缩放最小客户区 (逻辑像素; 导航在该尺寸下仍容纳全部项)
pub const MIN_CLIENT_H: i32 = 580;

const NAV_X: i32 = 8;
const NAV_Y: i32 = 8;
const NAV_W: i32 = 112;
const NAV_H: i32 = 22; // v0.3: 23→24 项再压缩 (24 项末底=559px, 状态区 580 起; 4.9 将统一重排)
const NAV_GAP: i32 = 1;

const NAV_LABELS: [&str; 24] = [
    "系统", "进程", "服务", "网络", "注册表", "截图", "文件", "启动项", "已安装", "网络工具", "文件搜索", "用户账户",
    "隐私清理", "帮助", "错误代码", "文本工具", "剪贴板", "Hosts规则", "定时关机",
    "占用分析",
    "重复查找",
    "性能",
    "解锁器",
    "批量改名",
];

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
const ID_F_HOSTEDIT: i32 = 178;
// 启动项页
const ID_SU_REFRESH: i32 = 190;
const ID_SU_DELETE: i32 = 191;
const ID_LV_SU: i32 = 192;
const ID_SU_CAT: i32 = 193;
const ID_SU_TOGGLE: i32 = 194;
// 用户账户页
const ID_LV_USERS: i32 = 240;
const ID_U_NEW: i32 = 241;
const ID_U_TOGGLE: i32 = 242;
const ID_U_PASS: i32 = 243;
const ID_U_DELETE: i32 = 244;
const ID_U_REFRESH: i32 = 245;
const ID_LV_GROUPS: i32 = 246;
const ID_LV_MEMBERS: i32 = 247;
const ID_G_QUERY: i32 = 248;
const ID_G_ADD: i32 = 249;
const ID_G_DEL: i32 = 250;
const ID_G_REFRESH: i32 = 251;
// 隐私清理页
const ID_PV_CLEAN: i32 = 260;
const ID_PV_SCAN: i32 = 261;
// 262..=271 = 10 个类别复选框 (ID_PV_SCAN + 2 + i)
// 已安装页
const ID_APPS_REFRESH: i32 = 200;
const ID_APPS_UNINSTALL: i32 = 201;
const ID_LV_APPS: i32 = 202;
// 网络工具页
const ID_NETKIT_PING: i32 = 210;
const ID_NETKIT_DNS: i32 = 211;
const ID_NETKIT_HOST: i32 = 212;
const ID_NETKIT_DOMAIN: i32 = 213;
const ID_NETKIT_TYPE: i32 = 214;
const ID_LV_DNS: i32 = 215;
// 文件搜索页
const ID_FIND_DIR: i32 = 220;
const ID_FIND_BROWSE: i32 = 221;
const ID_FIND_BIG: i32 = 222;
const ID_FIND_MB: i32 = 223;
const ID_FIND_LIMIT: i32 = 224;
const ID_FIND_NAME: i32 = 225;
const ID_FIND_PATTERN: i32 = 226;
const ID_LV_BIG: i32 = 228;
const ID_LV_FOUND: i32 = 229;
// v0.2: 侧栏底部 / 提权 / 导出菜单
const ID_TASK_CANCEL: i32 = 340; // 侧栏取消按钮
const ID_ELEV: i32 = 341; // 侧栏提权按钮
// 错误代码页
const ID_EC_QUERY: i32 = 280;
const ID_EC_EDIT: i32 = 281;
// 文本工具页
const ID_TT_SHA: i32 = 285;
const ID_TT_B64E: i32 = 286;
const ID_TT_B64D: i32 = 287;
const ID_TT_UUID: i32 = 288;
const ID_TT_PW: i32 = 289;
const ID_TT_IN: i32 = 290;
const ID_TT_OUT: i32 = 291;
const ID_TT_FULL: i32 = 292;
// 剪贴板历史页
const ID_CH_CLEAR: i32 = 293;
const ID_CH_LV: i32 = 294;
const ID_CH_REFRESH: i32 = 295;
const ID_CH_EMPTY: i32 = 296;
// Hosts 规则页
const ID_HS_LV: i32 = 300;
const ID_HS_REFRESH: i32 = 301;
const ID_HS_TOGGLE: i32 = 302;
const ID_HS_ADD: i32 = 303;
const ID_HS_DEL: i32 = 304;
const ID_HS_SAVE: i32 = 305;
// 定时关机页
const ID_SD_SHUTDOWN: i32 = 310;
const ID_SD_REBOOT: i32 = 311;
const ID_SD_MIN: i32 = 312;
const ID_SD_FORCE: i32 = 313;
const ID_SD_START: i32 = 314;
const ID_SD_CANCEL: i32 = 315;
const ID_SD_TIMER: u32 = 325; // 页面级 1s 定时器 id

// 占用分析页 (4.2) — 360 段
const ID_DU_DIR: i32 = 360;
const ID_DU_RUN: i32 = 361;
const ID_DU_BROWSE: i32 = 362;
const ID_DU_TREE: i32 = 363;
const ID_DU_EXPORT: i32 = 364;

// 重复查找页 (4.3) — 370 段
const ID_DP_DIR: i32 = 370;
const ID_DP_RUN: i32 = 371;
const ID_DP_BROWSE: i32 = 372;
const ID_DP_LV: i32 = 373;
const ID_DP_KEEP: i32 = 374;
const ID_DP_DEL: i32 = 375;

// 性能页 (4.4/4.5) — 380 段
const ID_PF_PAUSE: i32 = 380;
const ID_PF_KILL: i32 = 381;
const ID_PF_LV: i32 = 382;
const ID_PF_TIMER: u32 = 383; // 页面级 1s 定时器 id

// 文件解锁页 (4.6) — 390 段
const ID_UL_PATH: i32 = 390;
const ID_UL_BROWSE: i32 = 391;
const ID_UL_RUN: i32 = 392;
const ID_UL_LV: i32 = 393;
const ID_UL_KILL: i32 = 394;
const ID_UL_KILLALL: i32 = 395;

// 批量重命名页 (4.7) — 400 段
const ID_RN_LV: i32 = 400;
const ID_RN_ADD: i32 = 401;
const ID_RN_ADDDIR: i32 = 402;
const ID_RN_REMOVE: i32 = 403;
const ID_RN_CLEAR: i32 = 404;
const ID_RN_PREFIX: i32 = 405;
const ID_RN_SUFFIX: i32 = 406;
const ID_RN_FIND: i32 = 407;
const ID_RN_TO: i32 = 408;
const ID_RN_SEQ: i32 = 409;
const ID_RN_SEQSTART: i32 = 410;
const ID_RN_SEQLEN: i32 = 411;
const ID_RN_SEQHEAD: i32 = 412;
const ID_RN_CASE: i32 = 413;
const ID_RN_APPLY: i32 = 414;
const ID_RN_UNDO: i32 = 415;
const ID_RN_LOG: i32 = 416;
const ID_MENU_COPY_TSV: i32 = 350; // 导出菜单: 复制
const ID_MENU_SAVE_CSV: i32 = 351; // 导出菜单: 另存 CSV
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

/// 设计坐标快照 (4.9): 控件在 1040x700 设计空间中的客户区相对矩形,
/// 重排时按当前客户区尺寸比例缩放 (幂等, 任意次调用结果一致)
struct LayoutEntry {
    hwnd: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// v * num / den 四舍五入 (坐标/尺寸缩放)
fn scale_round(v: i32, num: i32, den: i32) -> i32 {
    if den <= 0 {
        return v;
    }
    let prod = v as i64 * num as i64;
    let off = if prod >= 0 { (den as i64) / 2 } else { -((den as i64) / 2) };
    ((prod + off) / den as i64) as i32
}

/// 取子控件相对主窗口客户区的矩形 (设计快照用)
fn design_rect(main: isize, h: isize) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut wr: ffi::RECT = std::mem::zeroed();
        if ffi::GetWindowRect(h, &mut wr) == 0 {
            return None;
        }
        let mut pt = ffi::POINT { x: wr.left, y: wr.top };
        if ffi::ScreenToClient(main, &mut pt) == 0 {
            return None;
        }
        let (w, hh) = (wr.right - wr.left, wr.bottom - wr.top);
        if w <= 0 || hh <= 0 {
            return None;
        }
        Some((pt.x, pt.y, w, hh))
    }
}

pub struct App {
    pub active: usize,
    /// 主窗口句柄
    main: isize,
    /// 长操作运行器 (2.1 线程框架)
    tasks: task::Runner,
    sys: page_sys::Page,
    ps: page_proc::Page,
    svc: page_svc::Page,
    net: page_net::Page,
    reg: page_reg::Page,
    shot: page_shot::Page,
    files: page_files::Page,
    startup: page_startup::Page,
    apps: page_apps::Page,
    netkit: page_netkit::Page,
    finder: page_finder::Page,
    users: page_users::Page,
    privacy: page_privacy::Page,
    help: page_help::Page,
    errcode: page_errcode::Page,
    texttool: page_texttool::Page,
    cliphist: page_cliphist::Page,
    hosts: page_hosts::Page,
    shutdown: page_shutdown::Page,
    du: page_du::Page,
    dup: page_dup::Page,
    perf: page_perf::Page,
    unlock: page_unlock::Page,
    renamer: page_rename::Page,
    /// 4.9 设计布局快照 (全部页面控件 + 导航/状态区)
    layout: Vec<LayoutEntry>,
    /// 上次重排时的客户区尺寸 (未变化则跳过, 拖动缩放时防重复SetWindowPos风暴)
    last_client: (i32, i32),
}

impl App {
    fn new(main: isize) -> Self {
        // 侧边导航 (句柄仅创建时使用, 无需保存)
        let mut sidebar: Vec<isize> = Vec::new();
        for (i, label) in NAV_LABELS.iter().enumerate() {
            let y = NAV_Y + i as i32 * (NAV_H + NAV_GAP);
            sidebar.push(ctl::button(main, label, (ID_NAV_BASE + i as u32) as i32, NAV_X, y, NAV_W, NAV_H));
        }

        // v0.2 侧栏底部: 状态区 + 取消 + 提权 (常驻, 不随页面隐藏)
        let lbl_status = ctl::create(
            main,
            "EDIT",
            "",
            ffi::WS_CHILD | ffi::WS_VISIBLE | ffi::ES_MULTILINE | ffi::ES_READONLY | ffi::WS_VSCROLL,
            0,
            NAV_X,
            580,
            NAV_W,
            44,
            0,
        );
        sidebar.push(lbl_status);
        sidebar.push(ctl::button(main, "取消任务", ID_TASK_CANCEL, NAV_X, 628, NAV_W, 26));
        sidebar.push(ctl::button(main, "以管理员运行", ID_ELEV, NAV_X, 658, NAV_W, 26));

        // 页面 (控件先全部创建, 随后隐藏非活动页)
        let mut app = Self {
            active: 0,
            main,
            tasks: task::Runner::new(main),
            sys: page_sys::Page::create(main),
            ps: page_proc::Page::create(main),
            svc: page_svc::Page::create(main),
            net: page_net::Page::create(main),
            reg: page_reg::Page::create(main),
            shot: page_shot::Page::create(main),
            files: page_files::Page::create(main),
            startup: page_startup::Page::create(main),
            apps: page_apps::Page::create(main),
            netkit: page_netkit::Page::create(main),
            finder: page_finder::Page::create(main),
            users: page_users::Page::create(main),
            privacy: page_privacy::Page::create(main),
            help: page_help::Page::create(main),
            errcode: page_errcode::Page::create(main),
            texttool: page_texttool::Page::create(main),
            cliphist: page_cliphist::Page::create(main),
            hosts: page_hosts::Page::create(main),
            shutdown: page_shutdown::Page::create(main),
            du: page_du::Page::create(main),
            dup: page_dup::Page::create(main),
            perf: page_perf::Page::create(main),
            unlock: page_unlock::Page::create(main),
            renamer: page_rename::Page::create(main),
            layout: Vec::new(),
            last_client: (0, 0),
        };
        app.tasks.bind_status(lbl_status);
        unsafe { ffi::AddClipboardFormatListener(main) }; // 3.9: WM_CLIPBOARDUPDATE
        app.apply_elevation_state(); // 2.2: 非提权时需管理员的按钮置灰
        app.snapshot_layout(&sidebar); // 4.9: 记录设计坐标 (缩放/ DPI 重排基线)
        app.show_page(0);
        app
    }

    /// 2.2: 需提权操作在非提权状态下置灰 (进程内状态不变, 只需一次)
    fn apply_elevation_state(&self) {
        if crate::tools::admin::is_elevated() {
            return;
        }
        // 明确需要管理员的按钮: 服务启停 / 用户增删改 / Hosts 保存
        for id in [
            ID_SVC_START,
            ID_SVC_STOP,
            ID_SU_DELETE,
            ID_U_NEW,
            ID_U_TOGGLE,
            ID_U_PASS,
            ID_U_DELETE,
            ID_HS_SAVE,
        ] {
            let h = unsafe { ffi::GetDlgItem(self.main, id) };
            if h != 0 {
                ctl::enable(h, false);
            }
        }
    }

    /// 3.9: 剪贴板更新 (UI 线程) — 记录/刷新历史页
    /// 4.9: 快照全部控件设计矩形 (侧栏按钮 + 各页 ctrls, 去重保序)
    fn snapshot_layout(&mut self, extra: &[isize]) {
        let mut hs: Vec<isize> = extra.to_vec();
        for list in self.page_ctrls() {
            hs.extend(list.iter().copied());
        }
        let mut seen = std::collections::HashSet::new();
        hs.retain(|h| *h != 0 && seen.insert(*h));
        self.layout = hs
            .iter()
            .filter_map(|&h| {
                design_rect(self.main, h).map(|(x, y, w, hh)| LayoutEntry {
                    hwnd: h,
                    x,
                    y,
                    w,
                    h: hh,
                })
            })
            .collect();
    }

    /// 4.9: 按当前客户区尺寸比例重排全部控件 (从设计快照计算, 幂等)
    pub fn relayout(&mut self) {
        let mut rc: ffi::RECT = unsafe { std::mem::zeroed() };
        unsafe { ffi::GetClientRect(self.main, &mut rc) };
        let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
        if cw < 160 || ch < 120 {
            return; // 最小化等异常尺寸跳过 (恢复时 WM_SIZE 会再触发)
        }
        if (cw, ch) == self.last_client {
            return;
        }
        self.last_client = (cw, ch);
        for e in &self.layout {
            let nx = scale_round(e.x, cw, CLIENT_W);
            let ny = scale_round(e.y, ch, CLIENT_H);
            let nw = scale_round(e.w, cw, CLIENT_W).max(1);
            let nh = scale_round(e.h, ch, CLIENT_H).max(1);
            unsafe {
                ffi::SetWindowPos(
                    e.hwnd,
                    0,
                    nx,
                    ny,
                    nw,
                    nh,
                    ffi::SWP_NOZORDER | ffi::SWP_NOACTIVATE | ffi::SWP_NOCOPYBITS,
                );
            }
        }
    }

    fn tick_perf(&mut self) {
        self.perf.tick(&self.tasks);
    }

    fn on_clipboard_update(&mut self) {
        crate::tools::cliphist::on_update();
        if self.active == 16 {
            self.cliphist.refresh();
        }
    }

    fn page_ctrls(&self) -> [&Vec<isize>; 24] {
        [
            &self.sys.ctrls,
            &self.ps.ctrls,
            &self.svc.ctrls,
            &self.net.ctrls,
            &self.reg.ctrls,
            &self.shot.ctrls,
            &self.files.ctrls,
            &self.startup.ctrls,
            &self.apps.ctrls,
            &self.netkit.ctrls,
            &self.finder.ctrls,
            &self.users.ctrls,
            &self.privacy.ctrls,
            &self.help.ctrls,
            &self.errcode.ctrls,
            &self.texttool.ctrls,
            &self.cliphist.ctrls,
            &self.hosts.ctrls,
            &self.shutdown.ctrls,
            &self.du.ctrls,
            &self.dup.ctrls,
            &self.perf.ctrls,
            &self.unlock.ctrls,
            &self.renamer.ctrls,
        ]
    }

    fn show_page(&mut self, idx: usize) {
        // 2.1: 页面切换 → 取消旧任务并丢弃其结果; 2.3: 日志带页面上下文
        let prev = self.active;
        self.tasks.invalidate();
        crate::tools::log::set_context(NAV_LABELS[idx]);
        let lists = self.page_ctrls();
        for (i, list) in lists.iter().enumerate() {
            for &h in list.iter() {
                ctl::show(h, i == idx);
            }
        }
        // 导航按钮高亮态 (选中项加粗不可行 — 保持平面)
        self.active = idx;
        // 4.4: 离开性能页停表/关 PDH; 进入性能页开 PDH 并立即采样
        if prev == 21 && idx != 21 {
            self.perf.on_hide();
        }
        match idx {
            0 => self.sys.refresh(),
            1 => self.ps.refresh(),
            2 => self.svc.refresh(),
            3 => self.net.refresh(),
            4 => self.reg.refresh(),
            7 => self.startup.refresh(),
            8 => self.apps.refresh(),
            11 => self.users.refresh(),
            21 => self.perf.on_show(&self.tasks),
            16 => self.cliphist.refresh(),
            17 => self.hosts.refresh(),
            9 | 10 | 12 | 13 | 14 | 15 | 18 | 19 | 20 | 22 | 23 => {}
            _ => {}
        }
    }

    /// 任务结果到达 (UI 线程): 分发到当前页面, 当前代之外直接丢弃
    fn on_task_done(&mut self, done: task::Done) {
        if !self.tasks.claim(done.gen) {
            return; // 旧代结果 (页面已切换/新任务已启动)
        }
        let summary = match done.outcome {
            task::Outcome::Ping(res, cancelled) => {
                self.netkit.on_ping(res, cancelled);
                None
            }
            task::Outcome::Port(res, cancelled) => {
                self.net.on_probe(res, cancelled);
                None
            }
            task::Outcome::FindBig(res) => self.finder.on_find_big(res),
            task::Outcome::FindName(res) => self.finder.on_find_name(res),
            task::Outcome::Du(res) => self.du.on_du(res),
            task::Outcome::Dup(res) => self.dup.on_dup(res),
            task::Outcome::Perf(rows) => {
                self.perf.on_perf(rows);
                None
            }
        };
        self.tasks.finish();
        if let Some(s) = summary {
            self.tasks.set_status(&s); // 页面汇总文案留在侧栏状态区
        }
    }

    /// 2.2: 以管理员身份重启 (ShellExecuteW runas; 提示状态将丢失)
    fn do_elevate(&mut self) {
        if crate::tools::admin::is_elevated() {
            ctl::info(self.main, "当前已是管理员权限");
            return;
        }
        if !ctl::confirm(
            self.main,
            "将以管理员身份重启 ToolRS。\n\n未保存的设置/筛选状态将丢失, 重启后自动恢复默认视图。\n继续?",
        ) {
            return;
        }
        match crate::tools::admin::restart_elevated() {
            Ok(()) => {
                crate::tools::log::info("用户请求提权重启, 关闭当前进程");
                unsafe { ffi::PostMessageW(self.main, ffi::WM_CLOSE, 0, 0) };
            }
            Err(e) if e == "CANCELLED" => {} // UAC 选了"否": 静默
            Err(e) => ctl::error(self.main, &format!("提权重启失败: {e}")),
        }
    }

    fn command(&mut self, id: u32, code: i32) {
        if (ID_NAV_BASE..ID_NAV_BASE + NAV_LABELS.len() as u32).contains(&id) {
            self.show_page((id - ID_NAV_BASE) as usize);
            return;
        }
        // 4.7: 规则控件变化 → 实时刷新预览 (编辑框 EN_CHANGE / 复选框/下拉任意通知)
        if matches!(
            id as i32,
            ID_RN_PREFIX | ID_RN_SUFFIX | ID_RN_FIND | ID_RN_TO | ID_RN_SEQSTART | ID_RN_SEQLEN
        ) && code == ffi::EN_CHANGE as i32
        {
            self.renamer.refresh_preview();
            return;
        }
        if matches!(id as i32, ID_RN_SEQ | ID_RN_SEQHEAD | ID_RN_CASE) {
            self.renamer.refresh_preview();
            return;
        }
        match id as i32 {
            ID_TASK_CANCEL => self.tasks.cancel(),
            ID_ELEV => self.do_elevate(),
            ID_EC_QUERY => self.errcode.query(),
            ID_TT_SHA => self.texttool.sha256(),
            ID_TT_B64E => self.texttool.b64_encode(),
            ID_TT_B64D => self.texttool.b64_decode(),
            ID_TT_UUID => self.texttool.uuid(),
            ID_TT_PW => self.texttool.password(),
            ID_CH_REFRESH => self.cliphist.refresh(),
            ID_CH_CLEAR => self.cliphist.clear(),
            ID_CH_EMPTY => self.cliphist.clear_all(),
            ID_HS_REFRESH => self.hosts.refresh(),
            ID_HS_TOGGLE => self.hosts.toggle(),
            ID_HS_ADD => self.hosts.add(),
            ID_HS_DEL => self.hosts.del(),
            ID_HS_SAVE => self.hosts.save(),
            ID_SD_START => {
                let running = self.tasks.is_running();
                self.shutdown.start(running)
            }
            ID_SD_CANCEL => self.shutdown.cancel(),

            ID_DU_RUN => self.du.run(&self.tasks),
            ID_DU_BROWSE => self.du.browse(),
            ID_DU_EXPORT => self.du.export(),

            ID_DP_RUN => self.dup.run(&self.tasks),
            ID_DP_BROWSE => self.dup.browse(),
            ID_DP_KEEP => self.dup.keep_one(),
            ID_DP_DEL => self.dup.del_checked(),

            ID_PF_PAUSE => self.perf.toggle_pause(&self.tasks),
            ID_PF_KILL => self.perf.kill_selected(),

            ID_UL_BROWSE => self.unlock.browse(),
            ID_UL_RUN => self.unlock.run(),
            ID_UL_KILL => self.unlock.kill_selected(),
            ID_UL_KILLALL => self.unlock.kill_all(),

            ID_RN_ADD => self.renamer.add_files(),
            ID_RN_ADDDIR => self.renamer.add_dir(),
            ID_RN_REMOVE => self.renamer.remove_selected(),
            ID_RN_CLEAR => self.renamer.clear_files(),
            ID_RN_APPLY => self.renamer.apply(),
            ID_RN_UNDO => self.renamer.undo_last(),

            ID_SYS_REFRESH => self.sys.refresh(),
            ID_PS_REFRESH => self.ps.refresh(),
            ID_PS_KILL => self.ps.kill(),
            ID_SVC_REFRESH => self.svc.refresh(),
            ID_SVC_QUERY => self.svc.query(),
            ID_SVC_START => self.svc.start(),
            ID_SVC_STOP => self.svc.stop(),
            ID_NET_REFRESH => self.net.refresh(),
            ID_NET_PROBE => self.net.probe(&self.tasks),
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
            ID_F_HOSTEDIT => self.files.edit_hosts(),
            ID_F_ENVREFRESH => self.files.refresh_env(),
            ID_SU_REFRESH => self.startup.refresh(),
            ID_SU_DELETE => self.startup.delete(),
            ID_SU_TOGGLE => self.startup.toggle(),
            ID_SU_CAT => self.startup.rebuild(),
            ID_U_NEW => self.users.new_user(),
            ID_U_TOGGLE => self.users.toggle_disable(),
            ID_U_PASS => self.users.set_password(),
            ID_U_DELETE => self.users.delete_user(),
            ID_U_REFRESH => self.users.refresh(),
            ID_G_QUERY => self.users.query_members(),
            ID_G_ADD => self.users.add_member(),
            ID_G_DEL => self.users.del_member(),
            ID_G_REFRESH => self.users.refresh(),
            ID_PV_SCAN => self.privacy.scan(),
            ID_PV_CLEAN => self.privacy.clean(),
            ID_APPS_REFRESH => self.apps.refresh(),
            ID_APPS_UNINSTALL => self.apps.uninstall(),
            ID_NETKIT_PING => self.netkit.do_ping(&self.tasks),
            ID_NETKIT_DNS => self.netkit.do_dns(),
            ID_FIND_BROWSE => self.finder.browse_dir(),
            ID_FIND_BIG => self.finder.search_big(&self.tasks),
            ID_FIND_NAME => self.finder.search_name(&self.tasks),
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
        // 大文件双击 → 资源管理器定位到该文件
        if id == ID_LV_BIG && (code == ffi::NM_DBLCLK || code == ffi::LVN_ITEMACTIVATE) {
            self.finder.reveal_selected();
        }
        // 剪贴板历史: 双击一条 → 复制回剪贴板
        if id == ID_CH_LV && (code == ffi::NM_DBLCLK || code == ffi::LVN_ITEMACTIVATE) {
            self.cliphist.copy_back();
        }
        // 2.4: 所有已注册 ListView 的右键 → 导出菜单 (复制 TSV / 另存 CSV)
        if code == ffi::NM_RCLICK && ctl::lv_by_id(id).is_some() {
            self.export_menu(id);
        }
    }

    /// 结果导出右键菜单 (2.4): 一次开发, 全列表页受益
    fn export_menu(&mut self, lv_id: i32) {
        let Some((lv, _headers)) = ctl::lv_by_id(lv_id) else {
            return;
        };
        if ctl::lv_count(lv) == 0 {
            ctl::info(self.main, "列表为空, 没有可导出的内容");
            return;
        }
        unsafe {
            let menu = ffi::CreatePopupMenu();
            if menu == 0 {
                return;
            }
            let t1 = wide("复制为 TSV (可粘贴到 Excel)");
            let t2 = wide("另存为 CSV (UTF-8 BOM)…");
            ffi::AppendMenuW(menu, ffi::MF_STRING, ID_MENU_COPY_TSV as usize, t1.as_ptr());
            ffi::AppendMenuW(menu, ffi::MF_SEPARATOR, 0, std::ptr::null());
            ffi::AppendMenuW(menu, ffi::MF_STRING, ID_MENU_SAVE_CSV as usize, t2.as_ptr());
            let mut pt: ffi::POINT = std::mem::zeroed();
            ffi::GetCursorPos(&mut pt);
            // 弹出前激活窗口, 否则菜单立即失去焦点
            ffi::SetForegroundWindow(self.main);
            let cmd = ffi::TrackPopupMenu(
                menu,
                ffi::TPM_RETURNCMD | ffi::TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.main,
                std::ptr::null(),
            ) as i32;
            ffi::DestroyMenu(menu);
            match cmd {
                ID_MENU_COPY_TSV => self.export_copy_tsv(lv_id),
                ID_MENU_SAVE_CSV => self.export_save_csv(lv_id),
                _ => {}
            }
        }
    }

    fn export_copy_tsv(&self, lv_id: i32) {
        let Some((lv, headers)) = ctl::lv_by_id(lv_id) else {
            return;
        };
        let cols = headers.len();
        let rows = ctl::lv_all_rows(lv, cols);
        let text = ctl::tsv(&headers, &rows);
        match ctl::clipboard_set_text(self.main, &text) {
            Ok(()) => ctl::info(self.main, &format!("已复制 {} 行 (TSV) 到剪贴板", rows.len())),
            Err(e) => ctl::error(self.main, &format!("复制失败: {e}")),
        }
    }

    fn export_save_csv(&self, lv_id: i32) {
        let Some((lv, headers)) = ctl::lv_by_id(lv_id) else {
            return;
        };
        let cols = headers.len();
        let rows = ctl::lv_all_rows(lv, cols);
        let Some(path) = ctl::file_dialog(
            self.main,
            "另存结果为 CSV",
            &[("CSV 文件", "*.csv")],
            Some("toolrs-export.csv"),
            true,
        ) else {
            return;
        };
        let body = ctl::csv(&headers, &rows);
        let mut bytes = vec![0xEF, 0xBB, 0xBF]; // UTF-8 BOM (Excel 中文兼容)
        bytes.extend_from_slice(body.as_bytes());
        match std::fs::write(&path, &bytes) {
            Ok(()) => crate::tools::log::info("导出 CSV 完成"),
            Err(e) => ctl::error(self.main, &format!("写入失败: {e}")),
        }
    }
}

// ---------------------------------------------------------------------------
// 主窗口过程
// ---------------------------------------------------------------------------

extern "system" fn main_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        ffi::WM_APP_TASK_DONE => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                let d = unsafe { Box::from_raw(lparam as *mut task::Done) };
                unsafe { &mut *ptr }.on_task_done(*d);
            }
            0
        }
        ffi::WM_APP_TASK_PROGRESS => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                let p = unsafe { Box::from_raw(lparam as *mut task::Progress) };
                unsafe { &mut *ptr }.tasks.on_progress(p);
            }
            0
        }
        ffi::WM_CLIPBOARDUPDATE => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                unsafe { &mut *ptr }.on_clipboard_update();
            }
            0
        }
        ffi::WM_TIMER => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                if wparam == ID_SD_TIMER as usize {
                    unsafe { &mut *ptr }.shutdown.tick();
                } else if wparam == ID_PF_TIMER as usize {
                    let app = unsafe { &mut *ptr };
                    if app.active == 21 {
                        app.tick_perf();
                    }
                }
            }
            0
        }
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
                let app = unsafe { &mut *ptr };
                // 占用分析 TreeView 自绘 (占比条): 应答直接返回
                if hdr.code == ffi::NM_CUSTOMDRAW && hdr.idFrom as i32 == ID_DU_TREE {
                    return app.du.custom_draw(lparam);
                }
                app.notify(hdr.idFrom as i32, hdr.code);
            }
            0
        }
        ffi::WM_SIZE => {
            // 4.9: 窗口缩放/ DPI 建议尺寸落地后按比例重排 (relayout 自身去重)
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                let app = unsafe { &mut *ptr };
                app.relayout();
            }
            0
        }
        ffi::WM_DPICHANGED => {
            // 4.9: 跨显示器拖动 — 先接受系统建议窗口矩形, 再重排控件
            if lparam != 0 {
                let r = unsafe { &*(lparam as *const ffi::RECT) };
                unsafe {
                    ffi::SetWindowPos(
                        hwnd,
                        0,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        ffi::SWP_NOZORDER | ffi::SWP_NOACTIVATE,
                    );
                }
                let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
                if !ptr.is_null() {
                    let app = unsafe { &mut *ptr };
                    app.relayout();
                }
            }
            0
        }
        ffi::WM_GETMINMAXINFO => {
            // 4.9: 最小跟踪尺寸 = 最小逻辑客户区按当前 DPI 换算 + 窗口边框差
            if lparam != 0 {
                let mm = unsafe { &mut *(lparam as *mut ffi::MINMAXINFO) };
                let dpi = unsafe { ffi::GetDpiForWindow(hwnd) };
                let s = if dpi == 0 { 96 } else { dpi } as i64;
                let min_cw = ((MIN_CLIENT_W as i64 * s + 48) / 96) as i32;
                let min_ch = ((MIN_CLIENT_H as i64 * s + 48) / 96) as i32;
                let (mut wr, mut cr): (ffi::RECT, ffi::RECT) =
                    unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
                unsafe {
                    ffi::GetWindowRect(hwnd, &mut wr);
                    ffi::GetClientRect(hwnd, &mut cr);
                }
                let dw = (wr.right - wr.left) - (cr.right - cr.left);
                let dh = (wr.bottom - wr.top) - (cr.bottom - cr.top);
                mm.ptMinTrackSize.x = min_cw + dw;
                mm.ptMinTrackSize.y = min_ch + dh;
            }
            0
        }
        ffi::WM_DESTROY => {
            let ptr = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) } as *mut App;
            if !ptr.is_null() {
                let app = unsafe { &mut *ptr };
                app.tasks.shutdown(); // 2.1: 关窗先停工作线程
                app.shutdown.shutdown_cleanup(); // 3.11: 停掉倒计时, 不触发
                app.perf.cleanup(); // 4.4: 停表 + 关闭 PDH 查询
                unsafe { ffi::RemoveClipboardFormatListener(hwnd) };
            }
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

    // 4.9: 可缩放窗口 (边框拖动 + 最大化); 最小尺寸见 WM_GETMINMAXINFO
    let style = ffi::WS_OVERLAPPED
        | ffi::WS_CAPTION
        | ffi::WS_SYSMENU
        | ffi::WS_MINIMIZEBOX
        | ffi::WS_MAXIMIZEBOX
        | ffi::WS_THICKFRAME;
    // 初始客户区按系统 DPI 比例放大 (设计 1040x700 → 物理像素)
    let dpi0 = unsafe { ffi::GetDpiForSystem() };
    let dpi0 = if dpi0 == 0 { 96 } else { dpi0 } as i64;
    let mut rc = ffi::RECT {
        left: 0,
        top: 0,
        right: ((CLIENT_W as i64 * dpi0 + 48) / 96) as i32,
        bottom: ((CLIENT_H as i64 * dpi0 + 48) / 96) as i32,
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
    let mut app = Box::new(App::new(hwnd));
    app.relayout(); // 4.9: 显示前按所在显示器 DPI 缩放至设计布局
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

#[cfg(test)]
mod tests {
    use super::scale_round;

    #[test]
    fn scale_round_cases() {
        assert_eq!(scale_round(100, 150, 100), 150);
        assert_eq!(scale_round(904, 1560, 1040), 1356); // 150% 下内容区宽
        assert_eq!(scale_round(0, 200, 100), 0);
        assert_eq!(scale_round(3, 50, 100), 2); // 1.5 四舍五入为 2
        assert_eq!(scale_round(-10, 150, 100), -15);
        assert_eq!(scale_round(7, 100, 0), 7); // den 非法 → 原值
    }
}

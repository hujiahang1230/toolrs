//! 页面22：实时性能 (v0.3 4.4) + 电池 (4.5)
//!
//! - 四象限自绘曲线 (CPU / 内存 / 网络 / 磁盘), 60 点环形缓冲, 1s 定时器刷新
//! - PDH 生命周期: 显示时 OpenQuery 一次 → 每秒 Collect → 隐藏/关窗 CloseQuery
//! - 进程 Top10: 工作线程两快照差分 (Outcome::Perf), 打不开的标"无权限"
//! - 图表为自绘子控件 (类 ToolRSPerfChart): 图表 userdata = 索引 0..3,
//!   App 经父窗口 (主窗口) GWLP_USERDATA 取回; 双缓冲绘制防闪烁

use super::ctl;
use super::task::{Outcome, Runner};
use crate::ffi;
use crate::tools::perf;
use crate::tools::ps;
use crate::util::{human_size, wide};

const COL_RED: u32 = 0x0000_00FF; // COLORREF 0x00BBGGRR: 纯红
const COL_GREEN: u32 = 0x0000_C000; // 深绿
const COL_BLUE: u32 = 0x00FF_0000; // 纯蓝
const COL_ORANGE: u32 = 0x0000_8CFF; // RGB(255,140,0)
const COL_PURPLE: u32 = 0x00C0_00C0; // RGB(192,0,192)
const COL_GRAY: u32 = 0x0080_8080;
const COL_GRID: u32 = 0x00D8_D8D8;
const COL_BORDER: u32 = 0x00B0_B0B0;

pub struct Page {
    pub ctrls: Vec<isize>,
    main: isize,
    charts: [isize; 4],
    lbl_cpu: isize,
    lbl_mem: isize,
    lbl_net: isize,
    lbl_disk: isize,
    lbl_cores: isize,
    lbl_batt: isize,
    btn_pause: isize,
    lv: isize,
    collector: perf::Collector,
    timer_on: bool,
    paused: bool,
    top_busy: bool,
}

impl Page {
    pub fn create(m: isize) -> Self {
        // 注册图表子控件类 (仅一次; 重复注册返回 0 忽略)
        unsafe {
            let cls = wide("ToolRSPerfChart");
            let mut wc: ffi::WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<ffi::WNDCLASSEXW>() as u32;
            wc.lpFnWndProc = Some(chart_proc);
            wc.hInstance = ffi::GetModuleHandleW(std::ptr::null());
            wc.hbrBackground = ffi::GetStockObject(0); // WHITE_BRUSH
            wc.lpszClassName = cls.as_ptr();
            ffi::RegisterClassExW(&wc);
        };

        let (x, y, w) = (super::CX, super::CY, super::CW);
        let cell_w = (w - 8) / 2;
        let rx = x + cell_w + 8;
        let mut ctrls = Vec::new();

        let mk_title = |ctrls: &mut Vec<isize>, cx: i32, ty: i32, title: &str| -> isize {
            ctrls.push(ctl::label(m, title, cx, ty + 2, 150, 18));
            let v = ctl::label(m, "", cx + 154, ty + 2, cell_w - 154, 18);
            ctrls.push(v);
            v
        };
        let mk_chart = |ctrls: &mut Vec<isize>, cx: i32, cy: i32, idx: usize| -> isize {
            let c = ctl::create(
                m,
                "ToolRSPerfChart",
                "",
                ffi::WS_CHILD | ffi::WS_VISIBLE,
                0,
                0,
                cx,
                cy,
                cell_w,
                118,
            );
            if c != 0 {
                unsafe { ffi::SetWindowLongPtrW(c, ffi::GWLP_USERDATA, idx as isize) };
            }
            ctrls.push(c);
            c
        };

        // 第 1 行: CPU / 内存
        let lbl_cpu = mk_title(&mut ctrls, x, y, "CPU 使用率");
        let ch0 = mk_chart(&mut ctrls, x, y + 22, 0);
        let lbl_mem = mk_title(&mut ctrls, rx, y, "内存");
        let ch1 = mk_chart(&mut ctrls, rx, y + 22, 1);
        // 第 2 行: 网络 / 磁盘
        let lbl_net = mk_title(&mut ctrls, x, y + 148, "网络");
        let ch2 = mk_chart(&mut ctrls, x, y + 170, 2);
        let lbl_disk = mk_title(&mut ctrls, rx, y + 148, "磁盘");
        let ch3 = mk_chart(&mut ctrls, rx, y + 170, 3);

        let lbl_cores = ctl::label(m, "分核: 采样中…", x, y + 296, w, 18);
        ctrls.push(lbl_cores);
        let lbl_batt = ctl::label(m, "电池: …", x, y + 318, w, 18);
        ctrls.push(lbl_batt);

        ctrls.push(ctl::label(m, "进程 CPU Top 10 (每 3 秒刷新)", x, y + 342, 320, 18));
        let lv = ctl::listview(m, super::ID_PF_LV, x, y + 364, w, 272);
        ctl::lv_columns(
            lv,
            &[
                ("进程", 520, false),
                ("PID", 80, true),
                ("CPU", 90, true),
                ("内存", 130, true),
                ("状态", 160, false),
            ],
        );
        ctrls.push(lv);

        let btn_pause = ctl::button(m, "暂停", super::ID_PF_PAUSE, x, y + 646, 110, 26);
        ctrls.push(btn_pause);
        let btn_kill = ctl::button(m, "结束选中进程", super::ID_PF_KILL, x + 118, y + 646, 140, 26);
        ctrls.push(btn_kill);
        let lbl_hint = ctl::label(
            m,
            "每秒采样 · 进程榜每 3 秒刷新 · 离开本页自动停表并关闭 PDH 查询",
            x + 270,
            y + 650,
            w - 270,
            18,
        );
        ctrls.push(lbl_hint);

        Self {
            ctrls,
            main: m,
            charts: [ch0, ch1, ch2, ch3],
            lbl_cpu,
            lbl_mem,
            lbl_net,
            lbl_disk,
            lbl_cores,
            lbl_batt,
            btn_pause,
            lv,
            collector: perf::Collector::new(),
            timer_on: false,
            paused: false,
            top_busy: false,
        }
    }

    /// 页面显示: 开 PDH + 起定时器 + 立即采样
    pub fn on_show(&mut self, tasks: &Runner) {
        if !self.timer_on {
            unsafe { ffi::SetTimer(self.main, super::ID_PF_TIMER as usize, 1000, 0) };
            self.timer_on = true;
        }
        self.collector.open_pdh();
        self.tick(tasks);
    }

    /// 页面隐藏 / 关窗: 停定时器 + 关 PDH (幂等)
    pub fn on_hide(&mut self) {
        if self.timer_on {
            unsafe { ffi::KillTimer(self.main, super::ID_PF_TIMER as usize) };
            self.timer_on = false;
        }
        self.collector.close_pdh();
        self.top_busy = false;
    }

    pub fn cleanup(&mut self) {
        self.on_hide();
    }

    pub fn toggle_pause(&mut self, tasks: &Runner) {
        self.paused = !self.paused;
        ctl::set_text(&self.btn_pause, if self.paused { "继续" } else { "暂停" });
        if !self.paused {
            self.tick(tasks);
        }
    }

    /// 每秒一拍 (已暂停则跳过采样; 进程榜走工作线程)
    pub fn tick(&mut self, tasks: &Runner) {
        if self.paused {
            return;
        }
        let s = self.collector.collect();
        ctl::set_text(&self.lbl_cpu, &format!("CPU {:.1}%", s.cpu));
        ctl::set_text(
            &self.lbl_mem,
            &format!(
                "已用 {:.1}% · {} / {}",
                s.mem,
                human_size(self.collector.mem_used),
                human_size(self.collector.mem_total)
            ),
        );
        ctl::set_text(
            &self.lbl_net,
            &format!(
                "下行 {} · 上行 {}",
                perf::fmt_rate(s.down_bps),
                perf::fmt_rate(s.up_bps)
            ),
        );
        let disk_text = if s.disk_ok {
            format!(
                "读 {} · 写 {}",
                perf::fmt_rate(s.disk_read_bps),
                perf::fmt_rate(s.disk_write_bps)
            )
        } else if self.collector.disk_ever_ok {
            "磁盘计数器读取中…".into()
        } else {
            "磁盘性能计数器不可用".into()
        };
        ctl::set_text(&self.lbl_disk, &disk_text);

        let cores_text = if self.collector.cores_ok && !self.collector.last_cores.is_empty() {
            let vals: Vec<String> = self
                .collector
                .last_cores
                .iter()
                .map(|v| format!("{:.0}%", v))
                .collect();
            format!(
                "分核 ({} 核): {} · 句柄 {} · 进程 {} · 线程 {}",
                self.collector.cores_n,
                vals.join(" "),
                self.collector.handles,
                self.collector.processes,
                self.collector.threads
            )
        } else {
            format!(
                "分核: 不可用 · 句柄 {} · 进程 {} · 线程 {}",
                self.collector.handles, self.collector.processes, self.collector.threads
            )
        };
        ctl::set_text(&self.lbl_cores, &cores_text);

        let b = self.collector.battery();
        let batt_text = if !b.present {
            "电池: 无 (不适用)".to_string()
        } else {
            let mut parts: Vec<String> = vec!["电池".into()];
            parts.push(match b.pct {
                Some(p) => format!("{}%", p),
                None => "电量未知".into(),
            });
            parts.push(match b.ac {
                Some(true) => "交流电源".into(),
                Some(false) => "电池供电".into(),
                None => "电源未知".into(),
            });
            if b.charging {
                parts.push("充电中".into());
            }
            if b.ac == Some(false) {
                if let Some(sec) = b.life_secs {
                    parts.push(format!("剩余约 {} 分钟", sec / 60));
                }
            }
            if b.ac == Some(true) {
                if let Some(sec) = b.full_life_secs {
                    if b.charging {
                        parts.push(format!("充满约 {} 分钟", sec / 60));
                    }
                }
            }
            parts.push(b.health_text());
            if let Some(c) = b.cycles {
                parts.push(format!("循环 {} 次", c));
            }
            parts.join(" · ")
        };
        ctl::set_text(&self.lbl_batt, &batt_text);

        for &c in &self.charts {
            if c != 0 {
                unsafe { ffi::InvalidateRect(c, std::ptr::null(), 1) };
            }
        }

        if !self.top_busy {
            self.top_busy = true;
            self.start_top(tasks);
        }
    }

    fn start_top(&self, tasks: &Runner) {
        let cores = self.collector.cores_n.max(1);
        tasks.start(0, "性能页: 采样进程 CPU…", move |cancel, tx| {
            let a = perf::process_times_map();
            let t0 = unsafe { ffi::GetTickCount64() };
            let mut waited_ms: u64 = 0;
            while waited_ms < 3000 {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
                waited_ms += 100;
            }
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                tx.finish(Outcome::Perf(Vec::new()));
                return;
            }
            let b = perf::process_times_map();
            let dt100 = unsafe { ffi::GetTickCount64() }
                .saturating_sub(t0)
                .saturating_mul(10_000);
            let rows = perf::top10(&a, &b, dt100, cores);
            tx.finish(Outcome::Perf(rows));
        });
    }

    /// 工作线程结果到达 (UI 线程)
    pub fn on_perf(&mut self, rows: Vec<perf::TopRow>) {
        self.top_busy = false;
        if rows.is_empty() {
            return; // 被取消的空结果: 保持旧榜
        }
        ctl::lv_clear(self.lv);
        for r in &rows {
            let cpu = match r.cpu_pct {
                Some(v) => format!("{:.1}%", v),
                None => "—".into(),
            };
            let status = if r.denied { "无权限" } else { "" };
            ctl::lv_add_row(
                self.lv,
                &[
                    r.name.clone(),
                    r.pid.to_string(),
                    cpu,
                    human_size(r.ws),
                    status.to_string(),
                ],
            );
        }
    }

    /// 结束选中进程 (复用 ps; 二次确认; 禁止结束自身)
    pub fn kill_selected(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "先选中一行进程");
            return;
        };
        let cells = ctl::lv_row(self.lv, row, 5);
        if cells.len() < 2 {
            return;
        }
        let Ok(pid) = cells[1].trim().parse::<u32>() else {
            return;
        };
        let name = &cells[0];
        if pid == unsafe { ffi::GetCurrentProcessId() } {
            ctl::error(self.main, "不能结束自身进程");
            return;
        }
        if !ctl::confirm(
            self.main,
            &format!("结束进程 {name} (PID {pid})?\n\n未保存的工作将丢失, 此操作不可恢复。"),
        ) {
            return;
        }
        match ps::kill(pid) {
            Ok(()) => {
                ctl::info(self.main, &format!("已结束 {name} (PID {pid})"));
                self.top_busy = false; // 下一拍立即刷新榜单
            }
            Err(e) => ctl::error(self.main, &format!("结束进程 {name} (PID {pid}) 失败: {e}")),
        }
    }
}

// =====================================================================
// 图表自绘 (双缓冲)
// =====================================================================

extern "system" fn chart_proc(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg {
        ffi::WM_PAINT => {
            paint_chart(hwnd);
            0
        }
        ffi::WM_ERASEBKGND => 1, // 双缓冲自理背景, 禁系统擦除
        ffi::WM_SIZE => {
            unsafe { ffi::InvalidateRect(hwnd, std::ptr::null(), 1) };
            0
        }
        _ => unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn chart_text(hdc: isize, x: i32, y: i32, text: &str, color: u32) {
    let t = wide(text);
    unsafe {
        ffi::SetTextColor(hdc, color);
        ffi::TextOutW(hdc, x, y, t.as_ptr(), t.len() as i32);
    }
}

fn draw_series<F: Fn(&perf::Sample) -> f64>(
    hdc: isize,
    samples: &[perf::Sample],
    get: F,
    max_v: f64,
    color: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) {
    if samples.is_empty() || max_v <= 0.0 {
        return;
    }
    let pen = unsafe { ffi::CreatePen(ffi::PS_SOLID, 1, color) };
    if pen == 0 {
        return;
    }
    let old = unsafe { ffi::SelectObject(hdc, pen) };
    let n = samples.len() as i32;
    let span_x = (x1 - x0).max(1);
    let denom = (perf::HISTORY_LEN as i32 - 1).max(1);
    for (i, s) in samples.iter().enumerate() {
        // 右对齐滚动: 最新点贴右边缘
        let x = x1 - (n - 1 - i as i32) * span_x / denom;
        let frac = (get(s) / max_v).clamp(0.0, 1.0);
        let y = y1 - (frac * (y1 - y0) as f64) as i32;
        unsafe {
            if i == 0 {
                ffi::MoveToEx(hdc, x, y, std::ptr::null_mut());
            } else {
                ffi::LineTo(hdc, x, y);
            }
        }
    }
    unsafe {
        ffi::SelectObject(hdc, old);
        ffi::DeleteObject(pen);
    }
}

fn paint_chart(hwnd: isize) {
    // 先 BeginPaint 再判空读取: 任何路径都必须 EndPaint 配对,
    // 否则更新区域不清会反复重绘 (含 USERDATA 设置前的早期绘制)
    let mut rc: ffi::RECT = unsafe { std::mem::zeroed() };
    unsafe { ffi::GetClientRect(hwnd, &mut rc) };
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    if w <= 8 || h <= 8 {
        return;
    }
    let mut ps: ffi::PAINTSTRUCT = unsafe { std::mem::zeroed() };
    let hdc = unsafe { ffi::BeginPaint(hwnd, &mut ps) };
    if hdc == 0 {
        return;
    }
    // 取数: 父窗口 → App → perf.collector; 索引在自身 GWLP_USERDATA
    let parent = unsafe { ffi::GetParent(hwnd) };
    let app_ptr = if parent == 0 {
        std::ptr::null()
    } else {
        (unsafe { ffi::GetWindowLongPtrW(parent, ffi::GWLP_USERDATA) }) as *const super::App
    };
    let idx = unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWLP_USERDATA) };
    if app_ptr.is_null() || !(0..=3).contains(&idx) {
        unsafe { ffi::EndPaint(hwnd, &ps) };
        return;
    }
    let (samples, disk_ever_ok): (Vec<perf::Sample>, bool) = unsafe {
        let c = &(*app_ptr).perf.collector;
        (c.history.iter().copied().collect(), c.disk_ever_ok)
    };

    unsafe {
        // 双缓冲
        let memdc = ffi::CreateCompatibleDC(hdc);
        let bmp = if memdc != 0 {
            ffi::CreateCompatibleBitmap(hdc, w, h)
        } else {
            0
        };
        if memdc == 0 || bmp == 0 {
            if bmp != 0 {
                ffi::DeleteObject(bmp);
            }
            if memdc != 0 {
                ffi::DeleteDC(memdc);
            }
            ffi::EndPaint(hwnd, &ps);
            return;
        }
        let oldbmp = ffi::SelectObject(memdc, bmp);
        let white = ffi::GetStockObject(0); // WHITE_BRUSH
        ffi::FillRect(memdc, &rc, white);

        let (x0, y0, x1, y1) = (6, 18, w - 6, h - 6);
        // 网格 (25/50/75%)
        let grid_pen = ffi::CreatePen(ffi::PS_SOLID, 1, COL_GRID);
        let oldpen = ffi::SelectObject(memdc, grid_pen);
        for f in [0.25f64, 0.5, 0.75] {
            let gy = y1 - (f * (y1 - y0) as f64) as i32;
            ffi::MoveToEx(memdc, x0, gy, std::ptr::null_mut());
            ffi::LineTo(memdc, x1, gy);
        }
        ffi::SelectObject(memdc, oldpen);
        ffi::DeleteObject(grid_pen);

        if samples.len() < 2 {
            chart_text(memdc, x0 + 4, y0 + 10, "采样中…", COL_GRAY);
        } else {
            match idx {
                0 => {
                    draw_series(memdc, &samples, |s| s.cpu, 100.0, COL_RED, x0, y0, x1, y1);
                    chart_text(memdc, x0 + 2, 3, "CPU %", COL_RED);
                }
                1 => {
                    draw_series(memdc, &samples, |s| s.mem, 100.0, COL_GREEN, x0, y0, x1, y1);
                    chart_text(memdc, x0 + 2, 3, "内存 %", COL_GREEN);
                }
                2 => {
                    let mv = samples
                        .iter()
                        .map(|s| s.down_bps.max(s.up_bps))
                        .fold(0.0f64, f64::max);
                    let max_v = (mv * 1.25).max(10.0 * 1024.0);
                    draw_series(memdc, &samples, |s| s.down_bps, max_v, COL_GREEN, x0, y0, x1, y1);
                    draw_series(memdc, &samples, |s| s.up_bps, max_v, COL_PURPLE, x0, y0, x1, y1);
                    chart_text(memdc, x0 + 2, 3, "下行", COL_GREEN);
                    chart_text(memdc, x0 + 40, 3, "上行", COL_PURPLE);
                }
                _ => {
                    if samples.iter().any(|s| s.disk_ok) {
                        let mv = samples
                            .iter()
                            .map(|s| s.disk_read_bps.max(s.disk_write_bps))
                            .fold(0.0f64, f64::max);
                        let max_v = (mv * 1.25).max(100.0 * 1024.0);
                        draw_series(
                            memdc,
                            &samples,
                            |s| s.disk_read_bps,
                            max_v,
                            COL_ORANGE,
                            x0,
                            y0,
                            x1,
                            y1,
                        );
                        draw_series(
                            memdc,
                            &samples,
                            |s| s.disk_write_bps,
                            max_v,
                            COL_BLUE,
                            x0,
                            y0,
                            x1,
                            y1,
                        );
                        chart_text(memdc, x0 + 2, 3, "读", COL_ORANGE);
                        chart_text(memdc, x0 + 24, 3, "写", COL_BLUE);
                    } else if disk_ever_ok {
                        chart_text(memdc, x0 + 4, y0 + 10, "磁盘计数器读取中…", COL_GRAY);
                    } else {
                        chart_text(memdc, x0 + 4, y0 + 10, "磁盘性能计数器不可用", COL_GRAY);
                        chart_text(
                            memdc,
                            x0 + 4,
                            y0 + 28,
                            "(PhysicalDisk 计数器未启用, 其余指标不受影响)",
                            COL_GRAY,
                        );
                    }
                }
            }
        }

        // 边框
        let border_pen = ffi::CreatePen(ffi::PS_SOLID, 1, COL_BORDER);
        let oldpen2 = ffi::SelectObject(memdc, border_pen);
        ffi::Rectangle(memdc, 0, 0, w - 1, h - 1);
        ffi::SelectObject(memdc, oldpen2);
        ffi::DeleteObject(border_pen);

        ffi::BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, ffi::SRCCOPY);
        ffi::SelectObject(memdc, oldbmp);
        ffi::DeleteObject(bmp);
        ffi::DeleteDC(memdc);
        ffi::EndPaint(hwnd, &ps);
    }
}

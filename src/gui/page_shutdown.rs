//! 页面19：定时关机/重启 (3.11) — 自行计时 + 可取消 + 无系统残留

use super::ctl;
use crate::tools::shutdown::{self, Mode, Plan};

pub struct Page {
    pub ctrls: Vec<isize>,
    radio_re: isize,
    edit_min: isize,
    chk_force: isize,
    lbl_left: isize,
    btn_start: isize,
    btn_cancel: isize,
    main: isize,
    /// 进行中的计划 (None = 空闲)
    plan: Option<Plan>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w) = (super::CX, super::CY, super::CW);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "动作:", x, y + 8, 44, 18));
        let radio_sd = ctl::radio(m, "关机", super::ID_SD_SHUTDOWN, x + 50, y + 4, 80, 24, true);
        ctrls.push(radio_sd); // 仅入 ctrls (显示切换), 不存字段
        let radio_re = ctl::radio(m, "重启", super::ID_SD_REBOOT, x + 138, y + 4, 80, 24, false);
        ctrls.push(radio_re);

        ctrls.push(ctl::label(m, "倒计时 (分钟):", x + 240, y + 8, 100, 18));
        let edit_min = ctl::edit_line(m, super::ID_SD_MIN, x + 346, y + 5, 70, 24, false);
        ctl::set_text(&edit_min, "5");
        ctrls.push(edit_min);

        let chk_force = ctl::checkbox(m, "强制结束无响应程序 (EWX_FORCE, 需明示)", super::ID_SD_FORCE, x + 434, y + 6, 320, 20);
        ctrls.push(chk_force);

        let btn_start = ctl::button(m, "开始倒计时", super::ID_SD_START, x + w - 220, y + 2, 108, 26);
        ctrls.push(btn_start);
        let btn_cancel = ctl::button(m, "取消", super::ID_SD_CANCEL, x + w - 104, y + 2, 104, 26);
        ctrls.push(btn_cancel);
        ctl::enable(btn_cancel, false);

        let lbl_left = ctl::label(m, "空闲 — 未安排关机/重启", x, y + 44, w, 20);
        ctrls.push(lbl_left);

        ctrls.push(ctl::label(
            m,
            "说明: 本页自行每秒计时, 到点才调用 ExitWindowsExW; 取消=停止自己的计时器, 不产生系统任务残留。\
             触发前会启用 SeShutdownPrivilege; 若有进行中的扫描任务会先询问。",
            x,
            y + 76,
            w,
            40,
        ));

        Self {
            ctrls,
            radio_re,
            edit_min,
            chk_force,
            lbl_left,
            btn_start,
            btn_cancel,
            main: m,
            plan: None,
        }
    }

    pub fn start(&mut self, tasks_running: bool) {
        if self.plan.is_some() {
            ctl::info(self.main, "已有倒计时在进行中, 请先取消");
            return;
        }
        let mins: u32 = ctl::get_text(&self.edit_min).trim().parse().unwrap_or(0);
        if mins == 0 || mins > 24 * 60 {
            ctl::error(self.main, "分钟数需在 1-1440 之间");
            return;
        }
        if tasks_running
            && !ctl::confirm(
                self.main,
                "仍有进行中的扫描/探测任务。\n\n继续将先取消这些任务再安排关机。继续?",
            )
        {
            return;
        }
        let mode = if ctl::is_checked(self.radio_re) {
            Mode::Reboot
        } else {
            Mode::Shutdown
        };
        let force = ctl::is_checked(self.chk_force);
        self.plan = Some(Plan {
            mode,
            secs: mins * 60,
            force,
        });
        ctl::enable(self.btn_start, false);
        ctl::enable(self.btn_cancel, true);
        let what = match mode {
            Mode::Shutdown => "关机",
            Mode::Reboot => "重启",
        };
        ctl::set_text(
            &self.lbl_left,
            &format!(
                "已安排{what}, 剩余 {} — 到点执行{}",
                shutdown::format_left(mins * 60),
                if force { " (强制 EWX_FORCE)" } else { "" }
            ),
        );
        crate::tools::log::info(&format!("安排定时{what}, {mins} 分钟, force={force}"));
        // 启动页面级 1s 定时器 (id = ID_SD_TIMER)
        unsafe {
            crate::ffi::SetTimer(self.main, super::ID_SD_TIMER as usize, 1000, 0);
        }
    }

    pub fn cancel(&mut self) {
        if self.plan.take().is_some() {
            unsafe {
                crate::ffi::KillTimer(self.main, super::ID_SD_TIMER as usize);
            }
            ctl::enable(self.btn_start, true);
            ctl::enable(self.btn_cancel, false);
            ctl::set_text(&self.lbl_left, "已取消 — 无任何残留");
            crate::tools::log::info("定时关机已取消");
        }
    }

    /// WM_TIMER 每秒滴答; 返回 true 表示已触发执行
    pub fn tick(&mut self) -> bool {
        let Some(plan) = self.plan.as_mut() else {
            return false;
        };
        plan.secs = shutdown::tick(plan.secs);
        if plan.secs == 0 {
            let plan = self.plan.take().unwrap();
            unsafe {
                crate::ffi::KillTimer(self.main, super::ID_SD_TIMER as usize);
            }
            ctl::enable(self.btn_start, true);
            ctl::enable(self.btn_cancel, false);
            ctl::set_text(&self.lbl_left, "时间到, 正在执行…");
            crate::tools::log::info("定时关机倒计时结束, 执行触发");
            if let Err(e) = shutdown::trigger(&plan) {
                ctl::error(self.main, &format!("触发失败: {e}"));
                ctl::set_text(&self.lbl_left, "触发失败 (见弹窗)");
            }
            return true;
        }
        let what = match plan.mode {
            Mode::Shutdown => "关机",
            Mode::Reboot => "重启",
        };
        ctl::set_text(
            &self.lbl_left,
            &format!(
                "已安排{what}, 剩余 {}{}",
                shutdown::format_left(plan.secs),
                if plan.force { " (强制)" } else { "" }
            ),
        );
        false
    }

    /// 关窗时兜底: 取消计时器 (不触发)
    pub fn shutdown_cleanup(&mut self) {
        if self.plan.is_some() {
            self.cancel();
        }
    }
}

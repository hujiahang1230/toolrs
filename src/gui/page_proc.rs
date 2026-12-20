//! 页面1：进程 (ps — 列表 / 过滤 / 结束)

use super::ctl;
use crate::tools::ps;

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    edit_filter: isize,
    lbl_count: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "过滤:", x, y + 6, 40, 18));
        let edit_filter = ctl::edit_line(m, super::ID_PS_FILTER, x + 42, y + 4, 160, 22, false);
        ctrls.push(edit_filter);
        let lbl_count = ctl::label(m, "", x + 214, y + 6, 300, 18);
        ctrls.push(lbl_count);

        let btn_refresh = ctl::button(m, "刷新", super::ID_PS_REFRESH, x + w - 186, y + 2, 88, 26);
        let btn_kill = ctl::button(m, "结束进程", super::ID_PS_KILL, x + w - 92, y + 2, 92, 26);
        ctrls.push(btn_refresh);
        ctrls.push(btn_kill);

        let lv = ctl::listview(m, super::ID_LV_PS, x, y + 32, w, h - 32);
        ctl::lv_columns(
            lv,
            &[
                ("PID", 80, true),
                ("父PID", 80, true),
                ("线程", 70, true),
                ("工作集", 110, true),
                ("名称", w - 340 - 2, false),
            ],
        );
        ctrls.push(lv);

        Self {
            ctrls,
            lv,
            edit_filter,
            lbl_count,
            main: m,
        }
    }

    pub fn refresh(&mut self) {
        let filter = ctl::get_text(self.edit_filter).to_lowercase();
        let mut procs = ps::snapshot_processes();
        procs.sort_by(|a, b| b.ws.cmp(&a.ws));

        ctl::lv_clear(self.lv);
        let mut shown = 0usize;
        for p in &procs {
            if !filter.is_empty()
                && !p.name.to_lowercase().contains(&filter)
                && !p.pid.to_string().contains(&filter)
            {
                continue;
            }
            ctl::lv_add_row(
                self.lv,
                &[
                    p.pid.to_string(),
                    p.ppid.to_string(),
                    p.threads.to_string(),
                    crate::util::human_size(p.ws),
                    p.name.clone(),
                ],
            );
            shown += 1;
        }
        ctl::set_text(
            &self.lbl_count,
            &format!("共 {shown} 个进程 (按内存排序, 总数 {})", procs.len()),
        );
    }

    pub fn kill(&mut self) {
        let pid: u32 = match ctl::lv_selected(self.lv) {
            Some(row) => match ctl::lv_row(self.lv, row, 1)[0].parse() {
                Ok(v) => v,
                Err(_) => return,
            },
            None => {
                ctl::info(self.main, "请先在列表中选中一个进程");
                return;
            }
        };
        if pid == 0 {
            ctl::error(self.main, "不能结束系统进程 (PID 0)");
            return;
        }
        if !ctl::confirm(
            self.main,
            &format!("确定要结束进程 PID {pid} 吗?\n未保存的数据可能丢失。"),
        ) {
            return;
        }
        match ps::kill(pid) {
            Ok(()) => self.refresh(),
            Err(e) => ctl::error(self.main, &format!("结束进程失败: {e}")),
        }
    }
}

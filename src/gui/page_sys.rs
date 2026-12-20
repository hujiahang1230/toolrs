//! 页面0：系统信息 (sysinfo + disk + whoami)

use super::ctl;
use crate::tools::{disk, sysinfo, whoami};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv_sys: isize,
    lv_disk: isize,
    lv_who: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, _h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        let btn = ctl::button(m, "刷新", super::ID_SYS_REFRESH, x + w - 88, y, 88, 26);
        ctrls.push(btn);
        ctrls.push(ctl::label(m, "系统信息", x, y + 4, 300, 18));
        let lv_sys = ctl::listview(m, super::ID_LV_SYS, x, y + 24, w, 196);
        ctl::lv_columns(lv_sys, &[("项目", 180, false), ("值", w - 180 - 2, false)]);
        ctrls.push(lv_sys);

        ctrls.push(ctl::label(m, "磁盘空间", x, y + 226, 300, 18));
        let lv_disk = ctl::listview(m, super::ID_LV_DISK, x, y + 246, w, 170);
        ctl::lv_columns(
            lv_disk,
            &[
                ("盘符", 60, false),
                ("卷标", 180, false),
                ("文件系统", 80, false),
                ("总容量", 100, true),
                ("可用", 100, true),
                ("可用率", 80, true),
                ("可用空间", 100, true),
            ],
        );
        ctrls.push(lv_disk);

        ctrls.push(ctl::label(m, "当前账户", x, y + 422, 300, 18));
        let lv_who = ctl::listview(m, super::ID_LV_WHO, x, y + 442, w, 130);
        ctl::lv_columns(lv_who, &[("项目", 200, false), ("值", w - 200 - 2, false)]);
        ctrls.push(lv_who);

        Self {
            ctrls,
            lv_sys,
            lv_disk,
            lv_who,
        }
    }

    pub fn refresh(&mut self) {
        ctl::lv_clear(self.lv_sys);
        for (k, v) in sysinfo::collect() {
            ctl::lv_add_row(self.lv_sys, &[k, v]);
        }

        ctl::lv_clear(self.lv_disk);
        for row in disk::collect() {
            let mut cells = row;
            cells.resize(7, String::new());
            ctl::lv_add_row(self.lv_disk, &cells);
        }

        ctl::lv_clear(self.lv_who);
        for (k, v) in whoami::collect() {
            ctl::lv_add_row(self.lv_who, &[k, v]);
        }
    }
}

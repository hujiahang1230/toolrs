//! 页面8：启动项 (注册表 Run/RunOnce + 启动文件夹)

use super::ctl;
use crate::tools::startup::{self, Item, Kind};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    main: isize,
    rows: Vec<Item>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "启动项 — 注册表 Run/RunOnce 与启动文件夹", x, y + 4, 460, 18));
        let btn_del = ctl::button(m, "删除所选", super::ID_SU_DELETE, x + w - 184, y + 2, 96, 26);
        let btn_refresh = ctl::button(m, "刷新", super::ID_SU_REFRESH, x + w - 84, y + 2, 84, 26);
        ctrls.push(btn_del);
        ctrls.push(btn_refresh);

        let lv = ctl::listview(m, super::ID_LV_SU, x, y + 32, w, h - 32);
        ctl::lv_columns(
            lv,
            &[
                ("名称", 190, false),
                ("类型", 110, false),
                ("来源", 150, false),
                ("命令", w - 190 - 110 - 150 - 2, false),
            ],
        );
        ctrls.push(lv);

        Self {
            ctrls,
            lv,
            main: m,
            rows: Vec::new(),
        }
    }

    pub fn refresh(&mut self) {
        match startup::collect() {
            Ok(items) => {
                ctl::lv_clear(self.lv);
                self.rows.clear();
                for it in &items {
                    let kind = match it.kind {
                        Kind::Reg { .. } => "注册表",
                        Kind::File { .. } => "启动文件夹",
                    };
                    ctl::lv_add_row(
                        self.lv,
                        &[it.name.clone(), kind.to_string(), it.source.clone(), it.cmd.clone()],
                    );
                }
                self.rows = items;
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn delete(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "请先选中一个启动项");
            return;
        };
        let Some(item) = self.rows.get(row as usize) else {
            return;
        };
        if !ctl::confirm(
            self.main,
            &format!(
                "确定删除启动项 “{}” 吗?\n\n{}\n\n该操作只删除这一条记录。",
                item.name, item.cmd
            ),
        ) {
            return;
        }
        match startup::remove(item) {
            Ok(()) => self.refresh(),
            Err(e) => ctl::error(self.main, &format!("删除启动项失败: {e}")),
        }
    }
}

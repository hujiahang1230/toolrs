//! 页面9：已安装程序 (卸载注册表项枚举 / 触发卸载)

use super::ctl;
use crate::tools::apps::{self, AppRow};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    main: isize,
    rows: Vec<AppRow>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "已安装程序 — 卸载注册表项 (64/32 位)", x, y + 4, 420, 18));
        let btn_un = ctl::button(m, "卸载所选", super::ID_APPS_UNINSTALL, x + w - 184, y + 2, 96, 26);
        let btn_refresh = ctl::button(m, "刷新", super::ID_APPS_REFRESH, x + w - 84, y + 2, 84, 26);
        ctrls.push(btn_un);
        ctrls.push(btn_refresh);

        let lv = ctl::listview(m, super::ID_LV_APPS, x, y + 32, w, h - 32);
        ctl::lv_columns(
            lv,
            &[
                ("名称", 260, false),
                ("版本", 80, false),
                ("发布者", 180, false),
                ("大小", 80, true),
                ("卸载命令", w - 260 - 80 - 180 - 80 - 2, false),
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
        match apps::collect() {
            Ok(rows) => {
                ctl::lv_clear(self.lv);
                self.rows.clear();
                for a in &rows {
                    ctl::lv_add_row(
                        self.lv,
                        &[a.name.clone(), a.version.clone(), a.publisher.clone(), a.size.clone(), a.uninstall.clone()],
                    );
                }
                self.rows = rows;
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn uninstall(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "请先选中一个程序");
            return;
        };
        let Some(app) = self.rows.get(row as usize) else {
            return;
        };
        if !ctl::confirm(
            self.main,
            &format!(
                "确定要卸载 “{}” 吗?\n\n将启动其卸载程序, 请按提示完成操作。",
                app.name
            ),
        ) {
            return;
        }
        match apps::uninstall(&app.uninstall) {
            Ok(()) => {
                ctl::info(self.main, "已启动卸载程序");
                self.refresh();
            }
            Err(e) => ctl::error(self.main, &format!("启动卸载失败: {e}")),
        }
    }
}

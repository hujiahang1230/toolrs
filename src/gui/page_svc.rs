//! 页面2：服务 (svc — 列表 / 查询 / 启动 / 停止)

use super::ctl;
use crate::tools::svc::{self, SvcRow};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    edit_filter: isize,
    main: isize,
    rows: Vec<SvcRow>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "过滤:", x, y + 6, 40, 18));
        let edit_filter = ctl::edit_line(m, super::ID_SVC_FILTER, x + 42, y + 4, 150, 22, false);
        ctrls.push(edit_filter);

        let btn_refresh = ctl::button(m, "刷新", super::ID_SVC_REFRESH, x + w - 340, y + 2, 78, 26);
        let btn_query = ctl::button(m, "查询详情", super::ID_SVC_QUERY, x + w - 256, y + 2, 84, 26);
        let btn_start = ctl::button(m, "启动", super::ID_SVC_START, x + w - 166, y + 2, 78, 26);
        let btn_stop = ctl::button(m, "停止", super::ID_SVC_STOP, x + w - 80, y + 2, 80, 26);
        ctrls.push(btn_refresh);
        ctrls.push(btn_query);
        ctrls.push(btn_start);
        ctrls.push(btn_stop);

        let lv = ctl::listview(m, super::ID_LV_SVC, x, y + 32, w, h - 32);
        ctl::lv_columns(
            lv,
            &[
                ("服务名", 240, false),
                ("显示名称", w - 240 - 90 - 110 - 2, false),
                ("状态", 90, false),
                ("类型", 110, false),
            ],
        );
        ctrls.push(lv);

        Self {
            ctrls,
            lv,
            edit_filter,
            main: m,
            rows: Vec::new(),
        }
    }

    fn selected_name(&self) -> Option<String> {
        let row = ctl::lv_selected(self.lv)?;
        let cells = ctl::lv_row(self.lv, row, 1);
        Some(cells[0].clone())
    }

    pub fn refresh(&mut self) {
        match svc::collect_services(None) {
            Ok(services) => {
                let filter = ctl::get_text(self.edit_filter).to_lowercase();
                ctl::lv_clear(self.lv);
                self.rows.clear();
                for s in services {
                    let match_name = s.name.to_lowercase().contains(&filter);
                    let match_disp = s.display.to_lowercase().contains(&filter);
                    if !filter.is_empty() && !match_name && !match_disp {
                        continue;
                    }
                    ctl::lv_add_row(
                        self.lv,
                        &[s.name.clone(), s.display.clone(), s.state.clone(), s.ty.clone()],
                    );
                    self.rows.push(s);
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn query(&self) {
        let Some(name) = self.selected_name() else {
            ctl::info(self.main, "请先选中一个服务");
            return;
        };
        match svc::query(&name) {
            Ok(pairs) => {
                let text: String = pairs.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
                ctl::info(self.main, &text);
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn start(&mut self) {
        let Some(name) = self.selected_name() else {
            ctl::info(self.main, "请先选中一个服务");
            return;
        };
        match svc::start(&name) {
            Ok(msg) => {
                ctl::info(self.main, &msg);
                self.refresh();
            }
            Err(e) => ctl::error(self.main, &format!("启动服务失败: {e}")),
        }
    }

    pub fn stop(&mut self) {
        let Some(name) = self.selected_name() else {
            ctl::info(self.main, "请先选中一个服务");
            return;
        };
        if !ctl::confirm(self.main, &format!("确定要停止服务 “{name}” 吗?")) {
            return;
        }
        match svc::stop(&name) {
            Ok(msg) => {
                ctl::info(self.main, &msg);
                self.refresh();
            }
            Err(e) => ctl::error(self.main, &format!("停止服务失败: {e}")),
        }
    }
}

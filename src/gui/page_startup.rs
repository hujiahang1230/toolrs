//! 页面8：启动项 (Autoruns 风格: 注册表/启动文件夹/计划任务/服务/浏览器扩展)

use super::ctl;
use crate::tools::startup::{self, Cat, Item};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    cat_combo: isize,
    main: isize,
    all: Vec<Item>,
    rows: Vec<Item>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "启动项 — 注册表/文件夹/计划任务/服务/扩展", x, y + 6, 320, 18));
        ctrls.push(ctl::label(m, "类别", x + 330, y + 6, 36, 18));
        let cat_combo = ctl::combo(m, super::ID_SU_CAT, x + 368, y + 2, 150, 24);
        ctl::combo_add(&cat_combo, "全部类别");
        for c in [Cat::Reg, Cat::Folder, Cat::Task, Cat::Svc, Cat::Ext] {
            ctl::combo_add(&cat_combo, c.label());
        }
        ctrls.push(cat_combo);

        let btn_toggle = ctl::button(m, "启用/禁用", super::ID_SU_TOGGLE, x + w - 284, y + 2, 96, 26);
        let btn_del = ctl::button(m, "删除所选", super::ID_SU_DELETE, x + w - 184, y + 2, 96, 26);
        let btn_refresh = ctl::button(m, "刷新", super::ID_SU_REFRESH, x + w - 84, y + 2, 84, 26);
        ctrls.push(btn_toggle);
        ctrls.push(btn_del);
        ctrls.push(btn_refresh);

        let lv = ctl::listview(m, super::ID_LV_SU, x, y + 32, w, h - 32);
        ctl::lv_columns(
            lv,
            &[
                ("名称", 180, false),
                ("类别", 96, false),
                ("状态", 74, false),
                ("位置", 180, false),
                ("详情 (命令/触发器/版本)", w - 180 - 96 - 74 - 180 - 2, false),
            ],
        );
        ctrls.push(lv);

        Self {
            ctrls,
            lv,
            cat_combo,
            main: m,
            all: Vec::new(),
            rows: Vec::new(),
        }
    }

    pub fn refresh(&mut self) {
        self.all = startup::collect();
        self.rebuild();
    }

    /// 按类别下拉重建列表 (CBN_SELCHANGE 时也可直接调用)
    pub fn rebuild(&mut self) {
        let sel = ctl::combo_selected(&self.cat_combo).unwrap_or(0);
        ctl::lv_clear(self.lv);
        self.rows.clear();
        for it in &self.all {
            if sel > 0 {
                let want = match sel {
                    1 => Cat::Reg,
                    2 => Cat::Folder,
                    3 => Cat::Task,
                    4 => Cat::Svc,
                    _ => Cat::Ext,
                };
                if it.cat != want {
                    continue;
                }
            }
            let state = if it.cat == Cat::Ext {
                "浏览器管理".to_string()
            } else if it.enabled {
                "启用".to_string()
            } else {
                "已禁用".to_string()
            };
            ctl::lv_add_row(
                self.lv,
                &[
                    it.name.clone(),
                    it.cat.label().to_string(),
                    state,
                    it.location.clone(),
                    it.detail.clone(),
                ],
            );
            self.rows.push(it.clone());
        }
    }

    pub fn toggle(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "请先选中一个启动项");
            return;
        };
        let Some(item) = self.rows.get(row as usize) else {
            return;
        };
        if item.cat == Cat::Ext {
            ctl::error(self.main, "浏览器扩展的启用/禁用需在浏览器中管理");
            return;
        }
        let action = if item.enabled { "禁用" } else { "启用" };
        match startup::set_enabled(item, !item.enabled) {
            Ok(()) => self.refresh(),
            Err(e) => ctl::error(self.main, &format!("{action} “{}” 失败: {e}", item.name)),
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
                item.name, item.detail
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

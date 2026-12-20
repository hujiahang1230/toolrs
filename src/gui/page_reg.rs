//! 页面4：注册表 (reg — 浏览 / 写入 / 删除)

use super::ctl;
use crate::gui::dialog::input_dialog;
use crate::tools::reg;

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_path: isize,
    lv_sub: isize,
    lv_val: isize,
    main: isize,
    path: String,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "路径:", x, y + 6, 34, 18));
        let edit_path = ctl::edit_line(m, super::ID_REG_PATH, x + 38, y + 4, w - 258, 22, false);
        ctrls.push(edit_path);
        let btn_open = ctl::button(m, "打开", super::ID_REG_OPEN, x + w - 214, y + 2, 66, 26);
        let btn_up = ctl::button(m, "上级", super::ID_REG_UP, x + w - 142, y + 2, 66, 26);
        let btn_refresh = ctl::button(m, "刷新", super::ID_REG_REFRESH, x + w - 70, y + 2, 70, 26);
        ctrls.push(btn_open);
        ctrls.push(btn_up);
        ctrls.push(btn_refresh);

        ctrls.push(ctl::label(m, "子键 (双击进入)", x, y + 34, 300, 18));
        let lv_sub = ctl::listview(m, super::ID_LV_REG_SUB, x, y + 54, w, 168);
        ctl::lv_columns(lv_sub, &[("名称", w - 4, false)]);
        ctrls.push(lv_sub);

        ctrls.push(ctl::label(m, "值 (名称 / 类型 / 数据)", x, y + 230, 300, 18));
        let lv_val = ctl::listview(m, super::ID_LV_REG_VAL, x, y + 250, w, h - 250 - 46);
        ctl::lv_columns(
            lv_val,
            &[
                ("名称", 220, false),
                ("类型", 90, false),
                ("数据", w - 310 - 2, false),
            ],
        );
        ctrls.push(lv_val);

        // 底部操作行
        let by = y + h - 38;
        let btn_delval = ctl::button(m, "删除选中值", super::ID_REG_DELVAL, x, by, 104, 28);
        let btn_newsz = ctl::button(m, "新建字符串值", super::ID_REG_NEWSZ, x + 112, by, 120, 28);
        let btn_newdw = ctl::button(m, "新建 DWORD 值", super::ID_REG_NEWDW, x + 240, by, 130, 28);
        ctrls.push(btn_delval);
        ctrls.push(btn_newsz);
        ctrls.push(btn_newdw);

        let page = Self {
            ctrls,
            edit_path,
            lv_sub,
            lv_val,
            main: m,
            path: String::new(),
        };
        page
    }

    /// 打开当前路径 (从编辑框读取)
    pub fn open_from_edit(&mut self) {
        let p = ctl::get_text(self.edit_path);
        self.open(&p);
    }

    pub fn open(&mut self, path: &str) {
        let path = path.trim();
        if path.is_empty() {
            ctl::info(self.main, "请输入注册表路径，例如:\nHKEY_LOCAL_MACHINE\\SOFTWARE");
            return;
        }
        match reg::browse(path) {
            Ok(view) => {
                self.path = reg::normalize_path(path).unwrap_or_else(|_| path.to_string());
                ctl::set_text(&self.edit_path, &self.path);

                ctl::lv_clear(self.lv_sub);
                for k in &view.subkeys {
                    ctl::lv_add_row(self.lv_sub, &[k.clone()]);
                }
                ctl::lv_clear(self.lv_val);
                for (name, ty, data) in &view.values {
                    ctl::lv_add_row(self.lv_val, &[name.clone(), ty.clone(), data.clone()]);
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn refresh(&mut self) {
        if self.path.is_empty() {
            self.open("HKEY_LOCAL_MACHINE\\SOFTWARE");
        } else {
            let p = self.path.clone();
            self.open(&p);
        }
    }

    pub fn go_up(&mut self) {
        if self.path.is_empty() {
            return;
        }
        let next = match self.path.rfind('\\') {
            Some(i) if i > 0 => self.path[..i].to_string(),
            _ => self.path.clone(),
        };
        if next != self.path {
            let p = next;
            self.open(&p);
        }
    }

    /// 双击子键进入
    pub fn enter_subkey(&mut self) {
        if let Some(row) = ctl::lv_selected(self.lv_sub) {
            let name = ctl::lv_row(self.lv_sub, row, 1)[0].clone();
            if self.path.is_empty() {
                self.open(&name);
            } else {
                let p = format!("{}\\{}", self.path, name);
                self.open(&p);
            }
        }
    }

    fn selected_value_name(&self) -> Option<String> {
        let row = ctl::lv_selected(self.lv_val)?;
        let name = ctl::lv_row(self.lv_val, row, 1)[0].clone();
        if name == "(默认)" {
            Some(String::new())
        } else {
            Some(name)
        }
    }

    pub fn delete_value(&mut self) {
        let Some(name) = self.selected_value_name() else {
            ctl::info(self.main, "请先在值列表中选中一项");
            return;
        };
        let display = if name.is_empty() { "(默认)" } else { &name };
        if !ctl::confirm(self.main, &format!("确定要删除值 “{display}” 吗?")) {
            return;
        }
        match reg::delete_value(&self.path, &name) {
            Ok(()) => self.refresh(),
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn new_sz(&mut self) {
        let fields = [("值名称 (留空 = 默认值)", ""), ("字符串数据", "")];
        let Some(values) = input_dialog(self.main, "新建字符串值", &fields) else {
            return;
        };
        let name = values[0].trim().to_string();
        let data = values[1].clone();
        if let Err(e) = reg::set_value(&self.path, &name, &data, Some("sz")) {
            ctl::error(self.main, &e);
            return;
        }
        self.refresh();
    }

    pub fn new_dword(&mut self) {
        let fields = [("值名称", ""), ("数据 (十进制或 0x 十六进制)", "0")];
        let Some(values) = input_dialog(self.main, "新建 DWORD 值", &fields) else {
            return;
        };
        let name = values[0].trim().to_string();
        if name.is_empty() {
            ctl::error(self.main, "DWORD 值必须有名称");
            return;
        }
        let data = values[1].trim().to_string();
        if let Err(e) = reg::set_value(&self.path, &name, &data, Some("dword")) {
            ctl::error(self.main, &e);
            return;
        }
        self.refresh();
    }
}

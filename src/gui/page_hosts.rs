//! 页面18：Hosts 规则管理 (3.10)

use super::ctl;
use crate::tools::hosts::{self, Entry};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    lbl: isize,
    main: isize,
    entries: Vec<Entry>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "规则 (行首 # = 停用; 分组: # [group:名称])", x, y + 4, 340, 18));
        let mut bx = x + w;
        for (label, id) in [
            ("保存+刷新DNS", super::ID_HS_SAVE),
            ("删除选中", super::ID_HS_DEL),
            ("新增", super::ID_HS_ADD),
            ("启用/停用", super::ID_HS_TOGGLE),
            ("刷新", super::ID_HS_REFRESH),
        ] {
            let bw = match id {
                super::ID_HS_SAVE => 124,
                super::ID_HS_DEL => 92,
                super::ID_HS_ADD => 68,
                super::ID_HS_TOGGLE => 96,
                _ => 72,
            };
            bx -= bw;
            ctrls.push(ctl::button(m, label, id, bx, y, bw, 26));
            bx -= 6;
        }

        let lv = ctl::listview(m, super::ID_HS_LV, x, y + 32, w, h - 64);
        ctl::lv_columns(
            lv,
            &[
                ("状态", 60, false),
                ("IP", 140, false),
                ("主机名", 220, false),
                ("分组", 110, false),
                ("原始行", w - 60 - 140 - 220 - 110 - 2, false),
            ],
        );
        ctrls.push(lv);

        let lbl = ctl::label(m, "", x, y + h - 26, w, 18);
        ctrls.push(lbl);

        Self {
            ctrls,
            lv,
            lbl,
            main: m,
            entries: Vec::new(),
        }
    }

    pub fn refresh(&mut self) {
        match hosts::read_hosts() {
            Ok(text) => {
                self.entries = hosts::parse(&text);
                self.fill();
                let rules = self.entries.iter().filter(|e| e.is_rule).count();
                let off = self.entries.iter().filter(|e| e.is_rule && !e.enabled).count();
                ctl::set_text(
                    &self.lbl,
                    &format!(
                        "规则 {rules} 条 (停用 {off}) — 写入需管理员{}",
                        if hosts::can_write() { " [当前已提权]" } else { "" }
                    ),
                );
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    fn fill(&self) {
        ctl::lv_clear(self.lv);
        for e in &self.entries {
            if !e.is_rule {
                continue; // 注释/空行不进列表 (raw 仍保留, 保存时原样输出)
            }
            ctl::lv_add_row(
                self.lv,
                &[
                    if e.enabled { "启用" } else { "停用" }.into(),
                    e.addr.clone(),
                    e.host.clone(),
                    e.group.clone(),
                    e.raw.clone(),
                ],
            );
        }
    }

    /// 列表行号 → entries 下标 (只算规则行)
    fn entry_index(&self, row: i32) -> Option<usize> {
        if row < 0 {
            return None;
        }
        let mut rule_i = 0usize;
        for (i, e) in self.entries.iter().enumerate() {
            if e.is_rule {
                if rule_i == row as usize {
                    return Some(i);
                }
                rule_i += 1;
            }
        }
        None
    }

    pub fn toggle(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "请先选中一条规则");
            return;
        };
        let Some(idx) = self.entry_index(row) else {
            return;
        };
        self.entries = hosts::toggle(&self.entries, idx);
        self.fill();
        ctl::set_text(&self.lbl, "已切换启停 — 点“保存+刷新DNS”生效");
    }

    pub fn add(&mut self) {
        let Some(vals) = crate::gui::dialog::input_dialog(
            self.main,
            "新增 Hosts 规则",
            &[("IP 主机名 (空格分隔)", "127.0.0.1 example.local")],
        ) else {
            return;
        };
        let input = vals.first().cloned().unwrap_or_default();
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.len() < 2 {
            ctl::error(self.main, "格式应为: IP 主机名");
            return;
        }
        self.entries.push(Entry {
            raw: format!("{} {}", parts[0], parts[1]),
            enabled: true,
            group: String::new(),
            addr: parts[0].to_string(),
            host: parts[1].to_string(),
            is_rule: true,
        });
        self.fill();
        ctl::set_text(&self.lbl, "已新增 — 点“保存+刷新DNS”生效");
    }

    pub fn del(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "请先选中一条规则");
            return;
        };
        let Some(idx) = self.entry_index(row) else {
            return;
        };
        if !crate::gui::ctl::confirm(self.main, &format!("删除规则 {} ?", self.entries[idx].host)) {
            return;
        }
        self.entries.remove(idx);
        self.fill();
        ctl::set_text(&self.lbl, "已删除 — 点“保存+刷新DNS”生效");
    }

    pub fn save(&self) {
        if !hosts::can_write() {
            ctl::error(self.main, "写入 Hosts 需要管理员权限 — 请先点侧栏“以管理员运行”");
            return;
        }
        let text = hosts::render(&self.entries);
        match hosts::save_hosts(&text) {
            Ok(()) => ctl::info(self.main, "Hosts 已保存, DNS 解析缓存已刷新"),
            Err(e) => ctl::error(self.main, &format!(
                "{e}\n提示: 若被 Defender “HostsFileHijack” 规则拦截, 请查看帮助页说明"
            )),
        }
    }
}

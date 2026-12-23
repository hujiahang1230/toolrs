//! 页面17：剪贴板历史 (3.9) — 仅内存 50×4KB, 绝不落盘

use super::ctl;
use crate::tools::cliphist;

pub struct Page {
    pub ctrls: Vec<isize>,
    lv: isize,
    lbl: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "仅存内存 (50 条 × 4KB), 关闭程序即消失; 跳过密码等排除格式", x, y + 4, w - 320, 18));
        let btn_refresh = ctl::button(m, "刷新", super::ID_CH_REFRESH, x + w - 316, y, 76, 26);
        ctrls.push(btn_refresh);
        let btn_clear = ctl::button(m, "清空历史", super::ID_CH_CLEAR, x + w - 232, y, 100, 26);
        ctrls.push(btn_clear);
        let btn_empty = ctl::button(m, "清空剪贴板+历史", super::ID_CH_EMPTY, x + w - 124, y, 124, 26);
        ctrls.push(btn_empty);

        let lv = ctl::listview(m, super::ID_CH_LV, x, y + 32, w, h - 60);
        ctl::lv_columns(
            lv,
            &[
                ("#", 44, true),
                ("内容 (前 200 字)", w - 46, false),
            ],
        );
        ctrls.push(lv);

        let lbl = ctl::label(m, "历史 0 条", x, y + h - 24, w, 18);
        ctrls.push(lbl);

        Self {
            ctrls,
            lv,
            lbl,
            main: m,
        }
    }

    /// 重建列表 (WM_CLIPBOARDUPDATE / 按钮)
    pub fn refresh(&self) {
        let items = cliphist::items();
        ctl::lv_clear(self.lv);
        for (i, t) in items.iter().enumerate() {
            let short: String = t.chars().take(200).collect();
            let one_line = short.replace(['\r', '\n'], " ⏎ ");
            ctl::lv_add_row(self.lv, &[(i + 1).to_string(), one_line]);
        }
        ctl::set_text(&self.lbl, &format!("历史 {} 条 (上限 {})", items.len(), cliphist::MAX_ITEMS));
    }

    pub fn clear(&self) {
        cliphist::clear();
        self.refresh();
        crate::tools::log::info("剪贴板历史已清空");
    }

    /// 隐私清理: 清历史 + 清空系统剪贴板
    pub fn clear_all(&self) {
        cliphist::clear_and_empty();
        self.refresh();
        ctl::info(self.main, "剪贴板与历史已清空");
    }

    /// 双击某条 → 复制回剪贴板 (方便粘贴)
    pub fn copy_back(&self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            return;
        };
        let items = cliphist::items();
        if let Some(t) = items.get(row as usize) {
            match ctl::clipboard_set_text(self.main, t) { // 内部已 mark_own_write
                Ok(()) => {}
                Err(e) => ctl::error(self.main, &e),
            }
        }
    }
}

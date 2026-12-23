//! 页面15：错误代码查询 (3.7)

use super::ctl;
use crate::tools::errcode;

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_code: isize,
    lbl_cat: isize,
    lbl_win32: isize,
    lbl_text: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w) = (super::CX, super::CY, super::CW);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "错误代码", x, y + 6, 60, 18));
        let edit_code = ctl::edit_line(m, super::ID_EC_EDIT, x + 64, y + 3, 220, 24, false);
        ctl::set_text(&edit_code, "0x80070005");
        ctrls.push(edit_code);
        let btn = ctl::button(m, "查询", super::ID_EC_QUERY, x + 292, y + 2, 88, 26);
        ctrls.push(btn);
        ctrls.push(
            ctl::label(m, "支持: 5 / 0x80070005 / 0xC0000022 (NTSTATUS 经 ntdll 转换, 待真机实测)", x + 392, y + 6, w - 392, 18),
        );

        let ly = y + 44;
        ctrls.push(ctl::label(m, "类别:", x, ly, 50, 18));
        let lbl_cat = ctl::label(m, "-", x + 54, ly, 400, 18);
        ctrls.push(lbl_cat);
        ctrls.push(ctl::label(m, "生效 Win32 码:", x, ly + 30, 100, 18));
        let lbl_win32 = ctl::label(m, "-", x + 106, ly + 30, 300, 18);
        ctrls.push(lbl_win32);
        ctrls.push(ctl::label(m, "说明:", x, ly + 60, 50, 18));
        let lbl_text = ctl::label(m, "-", x + 54, ly + 60, w - 60, 18);
        ctrls.push(lbl_text);

        ctrls.push(ctl::label(
            m,
            "提示: FormatMessage 文本为系统语言 (中文系统为中文); 小表内代码优先显示中文说明。",
            x,
            ly + 96,
            w,
            18,
        ));

        Self {
            ctrls,
            edit_code,
            lbl_cat,
            lbl_win32,
            lbl_text,
            main: m,
        }
    }

    pub fn query(&self) {
        let input = ctl::get_text(&self.edit_code);
        let code = match errcode::parse_input(&input) {
            Ok(c) => c,
            Err(e) => {
                ctl::error(self.main, &e);
                return;
            }
        };
        let (cat, win32, text) = errcode::lookup(code);
        ctl::set_text(&self.lbl_cat, &cat);
        ctl::set_text(&self.lbl_win32, &format!("{win32} (0x{win32:08X})"));
        ctl::set_text(&self.lbl_text, &text);
    }
}

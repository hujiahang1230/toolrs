//! 页面16：文本工具 (3.8) — SHA-256 / Base64 / UUID v4 / 密码生成

use super::ctl;
use crate::tools::{hash::Sha256, texttool};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_in: isize,
    edit_out: isize,
    chk_full: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "输入文本 (UTF-8)", x, y + 4, 120, 18));
        let edit_in = ctl::edit_multi(m, super::ID_TT_IN, x, y + 24, w, 140, false);
        ctl::set_text(&edit_in, "Hello, ToolRS!");
        ctrls.push(edit_in);

        let by = y + 176;
        let mut bx = x;
        for (label, id) in [
            ("文本 SHA-256", super::ID_TT_SHA),
            ("Base64 编码", super::ID_TT_B64E),
            ("Base64 解码", super::ID_TT_B64D),
            ("UUID v4", super::ID_TT_UUID),
            ("生成密码", super::ID_TT_PW),
        ] {
            let bw = if label == "文本 SHA-256" { 128 } else { 116 };
            ctrls.push(ctl::button(m, label, id, bx, by, bw, 26));
            bx += bw + 8;
        }
        let chk_full = ctl::checkbox(m, "密码含特殊符号", super::ID_TT_FULL, bx + 4, by + 4, 160, 20);
        ctrls.push(chk_full);

        ctrls.push(ctl::label(m, "结果", x, by + 36, 60, 18));
        let edit_out = ctl::edit_multi(m, super::ID_TT_OUT, x, by + 56, w, h - (by + 56 - y) - 4, true);
        ctrls.push(edit_out);

        Self {
            ctrls,
            edit_in,
            edit_out,
            chk_full,
            main: m,
        }
    }

    fn input(&self) -> String {
        ctl::get_text(&self.edit_in)
    }

    fn out(&self, s: &str) {
        ctl::set_text(&self.edit_out, s);
    }

    pub fn sha256(&self) {
        let text = self.input();
        let mut h = Sha256::new();
        h.update(text.as_bytes());
        let d = h.finalize();
        let hex: String = d.iter().map(|b| format!("{b:02x}")).collect();
        self.out(&format!(
            "{hex}\n\n字节数: {} (UTF-8)\n字符数: {}",
            text.len(),
            text.chars().count()
        ));
    }

    pub fn b64_encode(&self) {
        let enc = texttool::b64_encode(self.input().as_bytes());
        self.out(&enc);
    }

    pub fn b64_decode(&self) {
        match texttool::b64_decode(&self.input()) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(s) => self.out(&s),
                Err(e) => self.out(&format!("解码成功, 但不是合法 UTF-8 文本:\n{e}")),
            },
            Err(e) => ctl::error(self.main, &format!("Base64 解码失败: {e}")),
        }
    }

    pub fn uuid(&self) {
        match texttool::uuid_v4() {
            Ok(u) => self.out(&u),
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn password(&self) {
        let full = ctl::is_checked(self.chk_full);
        match texttool::password(20, full) {
            Ok(pw) => self.out(&format!(
                "{pw}\n\n长度: 20\n随机源: BCryptGenRandom (拒绝采样, 无偏)\n注意: 仅显示一次, 不写入日志/剪贴板历史"
            )),
            Err(e) => ctl::error(self.main, &e),
        }
    }
}

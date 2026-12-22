//! 页面12：隐私清理 (注册表 MRU + 临时文件 + 剪贴板/回收站/DNS)

use super::ctl;
use crate::tools::privacy::Pv;

pub struct Page {
    pub ctrls: Vec<isize>,
    checks: Vec<isize>,
    out: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "隐私痕迹清理 — 勾选要清理的类别", x, y + 6, 320, 18));

        // 10 个复选框: 2 列 × 5 行
        let mut checks = Vec::new();
        let all = Pv::ALL;
        for (i, pv) in all.iter().enumerate() {
            let col = i / 5;
            let row = i % 5;
            let cx = x + col as i32 * 452;
            let cy = y + 32 + row as i32 * 26;
            let cb = ctl::checkbox(m, pv.label(), super::ID_PV_SCAN + 2 + i as i32, cx, cy, 440, 22);
            ctl::set_checked(&cb, true);
            checks.push(cb);
            ctrls.push(cb);
        }

        let btn_y = y + 32 + 5 * 26 + 8;
        let btn_scan = ctl::button(m, "扫描所选", super::ID_PV_SCAN, x, btn_y, 110, 28);
        let btn_clean = ctl::button(m, "立即清理", super::ID_PV_CLEAN, x + 120, btn_y, 110, 28);
        ctrls.push(btn_scan);
        ctrls.push(btn_clean);
        ctrls.push(ctl::label(
            m,
            "清理前会二次确认; 文件类只删内容保留目录, 被占用项自动跳过",
            x + 244,
            btn_y + 6,
            560,
            18,
        ));

        let out = ctl::edit_multi(m, 0, x, btn_y + 36, w, h - (btn_y + 36 - y), true);
        ctrls.push(out);

        Self {
            ctrls,
            checks,
            out,
            main: m,
        }
    }

    fn picked(&self) -> Vec<Pv> {
        let mut out = Vec::new();
        for (i, h) in self.checks.iter().enumerate() {
            if ctl::checked(h) {
                if let Some(pv) = Pv::ALL.get(i) {
                    out.push(*pv);
                }
            }
        }
        out
    }

    pub fn scan(&mut self) {
        let picked = self.picked();
        if picked.is_empty() {
            ctl::info(self.main, "请至少勾选一个类别");
            return;
        }
        let mut lines = Vec::new();
        for pv in picked {
            match pv.scan() {
                Ok(Some((n, bytes))) => {
                    let size = if bytes > 0 {
                        format!("{:.1} MB", bytes as f64 / 1048576.0)
                    } else {
                        "—".to_string()
                    };
                    lines.push(format!("· {}: {} 项, {}", pv.label(), n, size));
                }
                Ok(None) => lines.push(format!("· {}: 无法预估 (清理时直接执行)", pv.label())),
                Err(e) => lines.push(format!("· {}: 扫描失败 — {e}", pv.label())),
            }
        }
        ctl::set_text(&self.out, &lines.join("\r\n"));
    }

    pub fn clean(&mut self) {
        let picked = self.picked();
        if picked.is_empty() {
            ctl::info(self.main, "请至少勾选一个类别");
            return;
        }
        let names: Vec<&str> = picked.iter().map(|p| p.label()).collect();
        if !ctl::confirm(
            self.main,
            &format!(
                "确定清理以下 {} 项吗?\n\n{}\n\n清理后无法恢复。",
                picked.len(),
                names.join("、")
            ),
        ) {
            return;
        }
        let mut lines = Vec::new();
        for pv in picked {
            match pv.clean() {
                Ok(msg) => lines.push(format!("· {}: {msg} ✓", pv.label())),
                Err(e) => lines.push(format!("· {}: 失败 — {e}", pv.label())),
            }
        }
        ctl::set_text(&self.out, &lines.join("\r\n"));
    }
}
